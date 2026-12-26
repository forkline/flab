//! Locks this process, so that it can only calculate, get memory, and read and write what Flab gave it.
//! See `docs/decisions/0075-where-typescript-runs.md`.

/// Locks all of this process, for ever. An error means that it isn't locked, and that nothing of
/// somebody else may run in it.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub fn lock() -> Result<(), String> {
    Err("Flab can do that only on Linux, with x86-64 or arm64".to_owned())
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub use linux::{Busy, Compiling, lock, lock_compiling};

/// The first of the two locks around a component. Where there is no lock, there is none.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub fn lock_compiling() -> Result<Compiling, String> {
    lock().and_then(|()| Err("there is no lock here".to_owned()))
}

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub struct Compiling;

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
impl Compiling {
    pub fn close(self) -> Result<Busy, String> {
        Ok(Busy)
    }
}

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
pub struct Busy;

#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
impl Busy {
    pub fn begin(&mut self, _: std::time::Duration) {}
    pub fn pause(&mut self) {}
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux {
    use std::collections::BTreeMap;
    use std::env::consts::ARCH;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use nix::sys::signal::{SigEvent, SigSet, SigevNotify, Signal};
    use nix::sys::timer::{Expiration, Timer, TimerSetTimeFlags};
    use nix::time::ClockId;
    use rustix::fs::{Mode, OFlags};
    use rustix::io::Errno;
    use rustix::process::{
        DumpableBehavior, Resource, Rlimit, getrlimit, set_dumpable_behavior, setrlimit,
    };
    use seccompiler::SeccompCmpArgLen::Dword;
    use seccompiler::SeccompCmpOp::{Eq, MaskedEq};
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCondition, SeccompFilter, SeccompRule,
        apply_filter_all_threads,
    };

    const MEMORY: u64 = crate::sandbox::PROCESS_MEMORY;
    /// In seconds, if nobody is there any more to end it: of calculating, and of being there at all.
    /// More than [`crate::host::LONGEST_TIME`].
    const LAST: u32 = 660;

    type Rules = BTreeMap<i64, Vec<SeccompRule>>;

    pub fn lock() -> Result<(), String> {
        limits().map_err(|error| format!("its limits can’t be set ({error})"))?;
        end_by_itself().map_err(|error| format!("its last hour can’t be set ({error})"))?;
        // First the smaller one: with the other, nothing can be locked any more.
        apply([ends()?, fails(None)?])?;
        no_file()
    }

    fn apply<const N: usize>(filters: [BpfProgram; N]) -> Result<(), String> {
        let wrong = |error: seccompiler::Error| format!("seccomp doesn’t work ({error})");
        for filter in filters {
            apply_filter_all_threads(&filter).map_err(wrong)?;
        }
        Ok(())
    }

    /// A look at what counts, and not only at what the system says about it.
    fn no_file() -> Result<(), String> {
        match rustix::fs::open("/", OFlags::RDONLY, Mode::empty()) {
            Err(Errno::PERM) => Ok(()),
            _ => Err("it could still open a file afterwards".to_owned()),
        }
    }

    /// The kernel numbers the timers of a process from 0, and this one is made first.
    const BUSY_TIMER: u64 = 0;

    /// The first lock of the process that runs a component. It is the lock of [`lock`], but memory
    /// can still be made so that code runs in it, because the compiler has to do that with what it
    /// makes. [`Compiling::close`] takes that away before any of the code runs. And it can set one
    /// timer, the one for code that calculates for too long.
    pub fn lock_compiling() -> Result<Compiling, String> {
        limits().map_err(|error| format!("its limits can’t be set ({error})"))?;
        let set = |error: nix::Error| format!("its timers can’t be set ({error})");
        heed(Signal::SIGXCPU)?;
        // The system ends the process with this one. Flab knows the signal.
        let mut busy = Busy(timer(Signal::SIGXCPU).map_err(set)?);
        let mut last = last_timer().map_err(set)?;
        apply([ends()?, fails(Some(BUSY_TIMER))?])?;
        no_file()?;
        // Not even somebody who got out of the compiler can take back the last timer. And the
        // other one can be set: a kernel could number them in another way.
        let never = Expiration::OneShot(std::time::Duration::from_secs(LAST.into()).into());
        if last.set(never, TimerSetTimeFlags::empty()) != Err(nix::Error::EPERM) {
            return Err("it could still set its last timer afterwards".to_owned());
        }
        // Dropping it takes it back.
        std::mem::forget(last);
        busy.set(std::time::Duration::ZERO).map_err(set)?;
        Ok(Compiling(busy))
    }

    pub struct Compiling(Busy);

    impl Compiling {
        /// The second lock: from here on no memory can be made so that code runs in it, and nothing
        /// more can be loaded into the system.
        pub fn close(self) -> Result<Busy, String> {
            apply([no_more_code()?])?;
            let memory = memmap2::MmapMut::map_anon(1);
            let memory = memory.map_err(|error| format!("it gets no memory ({error})"))?;
            match memory.make_exec() {
                Err(error) if error.raw_os_error() == Some(libc::EPERM) => Ok(self.0),
                _ => Err("it could still make code afterwards".to_owned()),
            }
        }
    }

    /// Ends the process if code calculates for too long without a pause.
    pub struct Busy(Timer);

    impl Busy {
        /// Zero takes it back.
        fn set(&mut self, after: std::time::Duration) -> nix::Result<()> {
            let when = Expiration::OneShot(after.into());
            self.0.set(when, TimerSetTimeFlags::empty())
        }

        /// The code gets the word, for so long.
        pub fn begin(&mut self, longest: std::time::Duration) {
            let longest = longest.max(std::time::Duration::from_nanos(1));
            if self.set(longest).is_err() {
                std::process::abort();
            }
        }

        /// It waits, which isn't calculating.
        pub fn pause(&mut self) {
            if self.set(std::time::Duration::ZERO).is_err() {
                std::process::abort();
            }
        }
    }

    /// A second wall where there is one, and what seccomp can't do.
    fn limits() -> rustix::io::Result<()> {
        // Nothing of its memory lands in a file, and other programs can't look into it.
        set_dumpable_behavior(DumpableBehavior::NotDumpable)?;
        for (what, most) in [
            (Resource::Core, 0),
            (Resource::As, MEMORY),
            (Resource::Cpu, LAST.into()),
            // Input, output and errors.
            (Resource::Nofile, 3),
            (Resource::Nproc, 0),
            (Resource::Fsize, 0),
        ] {
            // Whoever started Flab may have set a lower one, which can't be raised.
            let most = getrlimit(what).maximum.map_or(most, |is| most.min(is));
            let limit = Rlimit {
                current: Some(most),
                maximum: Some(most),
            };
            setrlimit(what, limit)?;
        }
        Ok(())
    }

    /// If Flab ends without a word, one that only sleeps would stay for ever. This is a timer of the
    /// system with a signal that nothing can hold back, and later nobody can take it back. A signal
    /// at the end of Flab would come with the end of the thread that started this.
    fn end_by_itself() -> nix::Result<()> {
        // Dropping it takes it back.
        std::mem::forget(last_timer()?);
        Ok(())
    }

    /// An ignored signal is inherited, and a held back one too. Then the timer would do nothing.
    fn heed(signal: Signal) -> Result<(), String> {
        let wrong = |error| format!("its signals can’t be set ({error})");
        // The only safe way: something of its own that does what the system does without it.
        let always = Arc::new(AtomicBool::new(true));
        signal_hook::flag::register_conditional_default(signal as i32, always)
            .map_err(|error| wrong(error.to_string()))?;
        let mut set = SigSet::empty();
        set.add(signal);
        set.thread_unblock()
            .map_err(|error| wrong(error.to_string()))
    }

    fn timer(signal: Signal) -> nix::Result<Timer> {
        let how = SigevNotify::SigevSignal {
            signal,
            si_value: 0,
        };
        Timer::new(ClockId::CLOCK_MONOTONIC, SigEvent::new(how))
    }

    fn last_timer() -> nix::Result<Timer> {
        let mut timer = timer(Signal::SIGKILL)?;
        let last = std::time::Duration::from_secs(LAST.into());
        timer.set(Expiration::OneShot(last.into()), TimerSetTimeFlags::empty())?;
        Ok(timer)
    }

    /// What nothing in this process ever does, so whoever tries it has taken it over. The system ends
    /// the process, and Flab says so.
    fn ends() -> Result<BpfProgram, String> {
        let calls = [
            libc::SYS_execve,
            libc::SYS_execveat,
            libc::SYS_clone,
            libc::SYS_clone3,
            libc::SYS_socket,
            libc::SYS_socketpair,
            libc::SYS_connect,
            libc::SYS_ptrace,
            libc::SYS_process_vm_readv,
            libc::SYS_process_vm_writev,
            libc::SYS_kill,
            libc::SYS_io_uring_setup,
            libc::SYS_bpf,
            #[cfg(target_arch = "x86_64")]
            libc::SYS_fork,
            #[cfg(target_arch = "x86_64")]
            libc::SYS_vfork,
        ];
        let rules = calls.map(|call| (call, Vec::new())).into();
        filter(rules, SeccompAction::Allow, SeccompAction::KillProcess)
    }

    /// All that is allowed. Everything else fails, also what a library tries by itself, such as
    /// looking for a file.
    ///
    /// With the number of a timer it's the first lock around a component: see [`lock_compiling`].
    fn fails(timer: Option<u64>) -> Result<BpfProgram, String> {
        let mut rules: Rules = [
            libc::SYS_munmap,
            libc::SYS_mremap,
            libc::SYS_brk,
            libc::SYS_ppoll,
            libc::SYS_getrandom,
            // For an end with a reason: without these, and `futex` below, a panic and an abort say
            // nothing, and go round in circles.
            libc::SYS_getpid,
            libc::SYS_gettid,
            libc::SYS_rt_sigaction,
            libc::SYS_rt_sigprocmask,
            libc::SYS_rt_sigreturn,
            libc::SYS_exit,
            libc::SYS_exit_group,
        ]
        .map(|call| (call, Vec::new()))
        .into();
        #[cfg(target_arch = "x86_64")]
        rules.insert(libc::SYS_poll, Vec::new());
        // Only the input, the output and the errors: Flab may have been started with other files open.
        rules.insert(libc::SYS_read, vec![rule([is(0, 0)?])?]);
        for call in [libc::SYS_write, libc::SYS_writev] {
            rules.insert(call, vec![rule([is(0, 1)?])?, rule([is(0, 2)?])?]);
        }
        let itself = u64::from(std::process::id());
        rules.insert(libc::SYS_tgkill, vec![rule([is(0, itself)?])?]);
        // The others are the time that a process has worked, also of another one.
        let clocks = [libc::CLOCK_REALTIME, libc::CLOCK_MONOTONIC].map(i32::unsigned_abs);
        let clocks = clocks.map(|clock| rule([is(0, clock.into())?]));
        rules.insert(
            libc::SYS_clock_gettime,
            clocks.into_iter().collect::<Result<_, _>>()?,
        );
        // Waking nobody, because there is only one thread. And giving memory back.
        let wake = (libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG).unsigned_abs();
        rules.insert(libc::SYS_futex, vec![rule([is(1, wake.into())?])?]);
        let give_back = libc::MADV_DONTNEED.unsigned_abs();
        rules.insert(libc::SYS_madvise, vec![rule([is(2, give_back.into())?])?]);
        // Memory that nothing can run in, and that isn't a file.
        let anonymous = has(3, libc::MAP_ANONYMOUS, libc::MAP_ANONYMOUS)?;
        if let Some(timer) = timer {
            rules.insert(libc::SYS_mmap, vec![rule([anonymous])?]);
            rules.insert(libc::SYS_mprotect, Vec::new());
            // The processor has to see the compiled code, which arm64 does with this. The second lock
            // takes it away again, and the two for that lock too.
            rules.insert(libc::SYS_membarrier, Vec::new());
            // Wasmtime gives its thread a stack for signals before the first call, also without any.
            rules.insert(libc::SYS_sigaltstack, Vec::new());
            rules.insert(libc::SYS_timer_settime, vec![rule([is(0, timer)?])?]);
            // For the second lock. A lock can only take away, but the system makes machine code of
            // it, so the last one refuses these two.
            let no_new = libc::PR_SET_NO_NEW_PRIVS.unsigned_abs();
            rules.insert(libc::SYS_prctl, vec![rule([is(0, no_new.into())?])?]);
            let filter = libc::SECCOMP_SET_MODE_FILTER;
            rules.insert(libc::SYS_seccomp, vec![rule([is(0, filter.into())?])?]);
        } else {
            rules.insert(libc::SYS_mmap, vec![rule([no_code()?, anonymous])?]);
            rules.insert(libc::SYS_mprotect, vec![rule([no_code()?])?]);
        }
        let refused = SeccompAction::Errno(libc::EPERM.unsigned_abs());
        filter(rules, refused, SeccompAction::Allow)
    }

    /// What the second lock takes away.
    fn no_more_code() -> Result<BpfProgram, String> {
        let exec = || has(2, libc::PROT_EXEC, libc::PROT_EXEC);
        let mut rules = [libc::SYS_mmap, libc::SYS_mprotect]
            .into_iter()
            .map(|call| Ok((call, vec![rule([exec()?])?])))
            .collect::<Result<Rules, String>>()?;
        // What only the compiler and this lock needed. Without `seccomp`, nobody can load a filter,
        // which the system would make machine code of, inside itself.
        for call in [libc::SYS_seccomp, libc::SYS_prctl, libc::SYS_membarrier] {
            rules.insert(call, Vec::new());
        }
        let refused = SeccompAction::Errno(libc::EPERM.unsigned_abs());
        filter(rules, SeccompAction::Allow, refused)
    }

    fn filter(
        rules: Rules,
        others: SeccompAction,
        these: SeccompAction,
    ) -> Result<BpfProgram, String> {
        let arch = ARCH.try_into().map_err(wrong)?;
        let filter = SeccompFilter::new(rules, others, these, arch).map_err(wrong)?;
        filter.try_into().map_err(wrong)
    }

    fn rule<const N: usize>(conditions: [SeccompCondition; N]) -> Result<SeccompRule, String> {
        SeccompRule::new(conditions.into()).map_err(wrong)
    }

    fn is(argument: u8, value: u64) -> Result<SeccompCondition, String> {
        SeccompCondition::new(argument, Dword, Eq, value).map_err(wrong)
    }

    /// Of an argument, the bits in `mask` are those of `value`.
    fn has(argument: u8, mask: i32, value: i32) -> Result<SeccompCondition, String> {
        let [mask, value] = [mask, value].map(|bits| u64::from(bits.unsigned_abs()));
        SeccompCondition::new(argument, Dword, MaskedEq(mask), value).map_err(wrong)
    }

    fn no_code() -> Result<SeccompCondition, String> {
        has(2, libc::PROT_EXEC, 0)
    }

    fn wrong(error: seccompiler::BackendError) -> String {
        format!("its rules are wrong ({error})")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// It's taken back at once.
        #[test]
        fn it_ends_after_eleven_minutes() {
            let left = last_timer().unwrap().get().unwrap();
            let Some(Expiration::OneShot(left)) = left else {
                panic!("{left:?}");
            };
            let left = std::time::Duration::from(left).as_secs();
            assert!((600..=660).contains(&left), "{left}");
            assert!(u64::from(LAST) > crate::host::LONGEST_TIME.as_secs());
        }

        /// What the system does with a call: these are the programs that it runs for each one, and
        /// the strictest answer counts.
        fn answer(call: i64, arguments: [i64; 6]) -> &'static str {
            let programs = [ends().unwrap(), fails(None).unwrap()];
            strictest(&programs, call, arguments)
        }

        fn strictest(programs: &[BpfProgram], call: i64, arguments: [i64; 6]) -> &'static str {
            let arch: u32 = if cfg!(target_arch = "x86_64") {
                0xc000_003e
            } else {
                0xc000_00b7
            };
            let mut data = Vec::new();
            data.extend_from_slice(&i32::try_from(call).unwrap().to_ne_bytes());
            data.extend_from_slice(&arch.to_ne_bytes());
            data.extend_from_slice(&[0; 8]);
            for argument in arguments {
                data.extend_from_slice(&argument.to_ne_bytes());
            }
            let answers: Vec<_> = programs.iter().map(|one| run(one, &data)).collect();
            let known = [0x7fff_0000, 0x5_0000 | 1, 0x8000_0000];
            assert!(answers.iter().all(|it| known.contains(it)), "{answers:x?}");
            if answers.contains(&0x8000_0000) {
                "ends"
            } else if answers.contains(&(0x5_0000 | 1)) {
                "fails"
            } else {
                "allowed"
            }
        }

        fn run(program: &BpfProgram, data: &[u8]) -> u32 {
            let (mut at, mut it) = (0, 0_u32);
            loop {
                let step = &program[at];
                let skip = |is: bool| usize::from(if is { step.jt } else { step.jf });
                at += 1;
                match step.code {
                    0x20 => {
                        let from = step.k as usize;
                        it = u32::from_ne_bytes(data[from..from + 4].try_into().unwrap());
                    }
                    0x54 => it &= step.k,
                    0x05 => at += step.k as usize,
                    0x15 => at += skip(it == step.k),
                    0x25 => at += skip(it > step.k),
                    0x35 => at += skip(it >= step.k),
                    0x06 => return step.k,
                    other => panic!("{other:x}"),
                }
            }
        }

        #[test]
        fn every_call_that_there_is() {
            let ends = [
                libc::SYS_execve,
                libc::SYS_execveat,
                libc::SYS_clone,
                libc::SYS_clone3,
                libc::SYS_socket,
                libc::SYS_socketpair,
                libc::SYS_connect,
                libc::SYS_ptrace,
                libc::SYS_process_vm_readv,
                libc::SYS_process_vm_writev,
                libc::SYS_kill,
                libc::SYS_io_uring_setup,
                libc::SYS_bpf,
                #[cfg(target_arch = "x86_64")]
                libc::SYS_fork,
                #[cfg(target_arch = "x86_64")]
                libc::SYS_vfork,
            ];
            let allowed = [
                libc::SYS_munmap,
                libc::SYS_mremap,
                libc::SYS_brk,
                #[cfg(target_arch = "x86_64")]
                libc::SYS_poll,
                libc::SYS_ppoll,
                libc::SYS_getrandom,
                libc::SYS_getpid,
                libc::SYS_gettid,
                libc::SYS_rt_sigaction,
                libc::SYS_rt_sigprocmask,
                libc::SYS_rt_sigreturn,
                libc::SYS_exit,
                libc::SYS_exit_group,
            ];
            // More than any Linux has. The others depend on what they get, and nothing allows this.
            for call in 0..1_000 {
                let expected = match call {
                    call if ends.contains(&call) => "ends",
                    call if allowed.contains(&call) => "allowed",
                    _ => "fails",
                };
                assert_eq!(answer(call, [-1; 6]), expected, "{call}");
            }
            // The same calls by their other names, from programs for 32 bits.
            assert_eq!(answer(0x4000_0000 | libc::SYS_exit, [0; 6]), "fails");
        }

        #[test]
        fn calls_that_depend_on_what_they_get() {
            let (read, write) = (libc::PROT_READ, libc::PROT_READ | libc::PROT_WRITE);
            let run = write | libc::PROT_EXEC;
            let (own, file) = (libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, libc::MAP_PRIVATE);
            let map = |how: i32, what: i32| [0, 4096, how.into(), what.into(), -1, 0];
            let me = i64::from(std::process::id());
            let wake = i64::from(libc::FUTEX_WAKE | libc::FUTEX_PRIVATE_FLAG);
            let one = |it: i32| [it.into(), 0, 0, 0, 0, 0];
            for (call, arguments, expected) in [
                (libc::SYS_mmap, map(write, own), "allowed"),
                (libc::SYS_mmap, map(run, own), "fails"),
                (libc::SYS_mmap, map(read | libc::PROT_EXEC, own), "fails"),
                (libc::SYS_mmap, map(read, file), "fails"),
                (libc::SYS_mprotect, map(write, 0), "allowed"),
                (libc::SYS_mprotect, map(run, 0), "fails"),
                (libc::SYS_mprotect, map(libc::PROT_EXEC, 0), "fails"),
                (libc::SYS_read, one(0), "allowed"),
                (libc::SYS_read, one(1), "fails"),
                (libc::SYS_read, one(3), "fails"),
                (libc::SYS_write, one(0), "fails"),
                (libc::SYS_write, one(1), "allowed"),
                (libc::SYS_write, one(2), "allowed"),
                (libc::SYS_write, one(3), "fails"),
                (libc::SYS_writev, one(3), "fails"),
                (libc::SYS_tgkill, [me, me, 6, 0, 0, 0], "allowed"),
                (libc::SYS_tgkill, [me + 1, me + 1, 0, 0, 0, 0], "fails"),
                (libc::SYS_tgkill, [-1, 1, 9, 0, 0, 0], "fails"),
                (
                    libc::SYS_clock_gettime,
                    one(libc::CLOCK_REALTIME),
                    "allowed",
                ),
                (
                    libc::SYS_clock_gettime,
                    one(libc::CLOCK_MONOTONIC),
                    "allowed",
                ),
                (
                    libc::SYS_clock_gettime,
                    one(libc::CLOCK_PROCESS_CPUTIME_ID),
                    "fails",
                ),
                // How the system counts the clock of process 1.
                (libc::SYS_clock_gettime, one((!1 << 3) | 2), "fails"),
                (
                    libc::SYS_madvise,
                    [0, 4096, libc::MADV_DONTNEED.into(), 0, 0, 0],
                    "allowed",
                ),
                (
                    libc::SYS_madvise,
                    [0, 4096, libc::MADV_MERGEABLE.into(), 0, 0, 0],
                    "fails",
                ),
                (libc::SYS_futex, [0, wake, 1, 0, 0, 0], "allowed"),
                (
                    libc::SYS_futex,
                    [0, libc::FUTEX_WAIT.into(), 1, 0, 0, 0],
                    "fails",
                ),
                (
                    libc::SYS_futex,
                    [0, libc::FUTEX_LOCK_PI.into(), 1, 0, 0, 0],
                    "fails",
                ),
            ] {
                assert_eq!(answer(call, arguments), expected, "{call} {arguments:?}");
            }
        }

        /// Around a component there are two locks. The first one only adds what the compiler needs,
        /// and the second one takes away what runs code.
        #[test]
        fn the_locks_around_a_component() {
            let first = [ends().unwrap(), fails(Some(0)).unwrap()];
            let both = [first[0].clone(), first[1].clone(), no_more_code().unwrap()];
            let plain = [ends().unwrap(), fails(None).unwrap()];
            let more = [
                libc::SYS_mmap,
                libc::SYS_mprotect,
                libc::SYS_membarrier,
                libc::SYS_sigaltstack,
                libc::SYS_timer_settime,
                libc::SYS_prctl,
                libc::SYS_seccomp,
            ];
            for call in 0..1_000 {
                for arguments in [[-1; 6], [0; 6]] {
                    let before = strictest(&plain, call, arguments);
                    if !more.contains(&call) {
                        assert_eq!(strictest(&first, call, arguments), before, "{call}");
                        assert_eq!(strictest(&both, call, arguments), before, "{call}");
                    }
                }
            }
            let run = i64::from(libc::PROT_READ | libc::PROT_EXEC);
            let own = i64::from(libc::MAP_PRIVATE | libc::MAP_ANONYMOUS);
            let file = i64::from(libc::MAP_PRIVATE);
            let code = [0, 4096, run, own, -1, 0];
            for call in [libc::SYS_mmap, libc::SYS_mprotect] {
                assert_eq!(strictest(&first, call, code), "allowed");
                assert_eq!(strictest(&both, call, code), "fails");
                let data = [0, 4096, libc::PROT_READ.into(), own, -1, 0];
                assert_eq!(strictest(&both, call, data), "allowed");
            }
            // Never from a file.
            let from_file = [0, 4096, run, file, 3, 0];
            assert_eq!(strictest(&first, libc::SYS_mmap, from_file), "fails");
            // Nothing more can be loaded into the system, and nothing else is left of what only the
            // compiler needed.
            let no_new = [libc::PR_SET_NO_NEW_PRIVS.into(), 1, 0, 0, 0, 0];
            let load = [libc::SECCOMP_SET_MODE_FILTER.into(), 0, 0, 0, 0, 0];
            for (call, arguments) in [
                (libc::SYS_seccomp, load),
                (libc::SYS_prctl, no_new),
                (libc::SYS_membarrier, [0; 6]),
            ] {
                assert_eq!(strictest(&first, call, arguments), "allowed", "{call}");
                assert_eq!(strictest(&both, call, arguments), "fails", "{call}");
            }
            assert_eq!(strictest(&both, libc::SYS_sigaltstack, [0; 6]), "allowed");
            let timer = |id: i64| [id, 0, 0, 0, 0, 0];
            assert_eq!(
                strictest(&both, libc::SYS_timer_settime, timer(0)),
                "allowed"
            );
            assert_eq!(strictest(&both, libc::SYS_timer_settime, timer(1)), "fails");
            for call in [libc::SYS_timer_create, libc::SYS_timer_delete] {
                assert_eq!(strictest(&both, call, [0; 6]), "fails");
            }
        }
    }
}
