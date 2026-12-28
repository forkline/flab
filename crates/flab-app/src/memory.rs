//! How much memory a tool may take. WebKit runs a page and all its tools in one process, and a tool
//! that floods it with messages in a loop makes it grow by half a gigabyte each second. Some of what a
//! tool does makes the app itself grow, because WebKit tells it.
//!
//! WebKit has a limit of its own for a page. A timer of the main thread looks at it, and that is the
//! thread that the tool keeps busy, so it never looks. So the app looks from outside, on threads of
//! its own. What was measured is in `docs/experiments/0085-a-tool-that-takes-all-the-memory.md`.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

const MB: u64 = 1 << 20;
/// Between two looks a process can grow by a few hundred megabytes.
const LOOK: Duration = Duration::from_millis(100);
/// A page that can't be looked at for so long may have taken anything meanwhile.
const UNSEEN: Duration = Duration::from_secs(5);

/// A process of WebKit that runs a page. Another one that gets its number later isn't it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    pub started: u64,
}

/// The app needs less than a tenth of it.
const APP: u64 = 1024 * MB;

/// A limit for the tests, which don't fill the computer. A build for others has none of these names.
pub fn given(name: &str) -> Option<u64> {
    if !cfg!(feature = "automation") {
        return None;
    }
    std::env::var(name).ok()?.parse().ok()
}

/// The same for each window: 2 GB, or a quarter of a small computer.
fn limit() -> u64 {
    if let Some(limit) = given("FLAB_APP_MEMORY_MB") {
        return limit * MB;
    }
    let about = fs::read_to_string("/proc/meminfo").unwrap_or_default();
    limit_with(field(&about, "MemTotal:").unwrap_or(u64::MAX))
}

fn limit_with(all: u64) -> u64 {
    (all / 4).clamp(1024 * MB, 2048 * MB)
}

/// What a look at a process shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seen {
    Size(u64),
    Ended,
    /// The system didn't tell. That says nothing about the process.
    Nothing,
}

/// Calls `too_much` once if the process of a page grows over the limit, or if nobody can tell. Ends
/// with the process.
pub fn watch(process: Process, too_much: impl FnOnce() + Send + 'static) {
    let limit = limit();
    thread::spawn(move || {
        if is_too_much(limit, UNSEEN, || process.with_graphics()) {
            too_much();
        }
    });
}

/// Looks until the process has ended, or has too much.
fn is_too_much(limit: u64, unseen: Duration, look: impl Fn() -> Seen) -> bool {
    let mut seen = Instant::now();
    loop {
        match look() {
            Seen::Ended => return false,
            Seen::Size(size) if size > limit => return true,
            Seen::Size(_) => seen = Instant::now(),
            Seen::Nothing if seen.elapsed() >= unseen => return true,
            Seen::Nothing => {}
        }
        thread::sleep(LOOK);
    }
}

/// Calls `too_much` with the page that keeps the app busy, whenever the app grows over its limit.
pub fn watch_app(
    pages: impl Fn() -> Vec<Process> + Send + 'static,
    too_much: impl Fn(Process) + Send + 'static,
) {
    let limit = given("FLAB_APP_OWN_MB").map_or(APP, |limit| limit * MB);
    let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let app = Process {
        pid: std::process::id(),
        started: started(&stat).unwrap_or_default(),
    };
    thread::spawn(move || {
        // It is this process, so it never ends before the thread does.
        loop {
            if let Seen::Size(size) = app.size()
                && size > limit
                && let Some(page) = busiest(&pages())
            {
                too_much(page);
                thread::sleep(10 * LOOK);
            }
            thread::sleep(LOOK);
        }
    });
}

/// The page that is at work most, if one is for more than half of the time.
fn busiest(pages: &[Process]) -> Option<Process> {
    let before: Vec<_> = pages.iter().map(|page| page.worked()).collect();
    thread::sleep(2 * LOOK);
    let after = pages.iter().map(|page| page.worked());
    let worked = after
        .zip(before)
        .map(|(after, before)| after?.checked_sub(before?));
    let (worked, page) = worked.zip(pages).max_by_key(|(worked, _)| *worked)?;
    // Hundredths of a second.
    (worked? > 10).then_some(*page)
}

impl Process {
    pub fn runs(self) -> bool {
        matches!(self.size(), Seen::Size(_))
    }

    /// For how long it has been at work, in hundredths of a second.
    fn worked(self) -> Option<u64> {
        let stat = fs::read_to_string(format!("/proc/{}/stat", self.pid)).ok()?;
        let (_, rest) = stat.rsplit_once(") ")?;
        let mut fields = rest.split(' ').skip(11).map(str::parse::<u64>);
        Some(fields.next()?.ok()? + fields.next()?.ok()?)
    }

    /// What it has for itself, also what is swapped out. Without the files that it reads.
    fn size(self) -> Seen {
        let read = |name: &str| fs::read_to_string(format!("/proc/{}/{name}", self.pid));
        self.seen(read("status"), read("stat"))
    }

    /// The memory of the graphics card's driver is in none of the numbers of `size`. A chip without
    /// memory of its own takes it from the computer's.
    fn with_graphics(self) -> Seen {
        match self.size() {
            Seen::Size(size) => Seen::Size(size.saturating_add(self.graphics())),
            other => other,
        }
    }

    /// Nothing if the driver doesn't tell, as that of NVIDIA.
    fn graphics(self) -> u64 {
        let files = fs::read_dir(format!("/proc/{}/fdinfo", self.pid));
        let files = files.into_iter().flatten().flatten();
        graphics(files.filter_map(|file| fs::read_to_string(file.path()).ok()))
    }

    fn seen(self, status: io::Result<String>, stat: io::Result<String>) -> Seen {
        let (status, stat) = match (status, stat) {
            (Ok(status), Ok(stat)) => (status, stat),
            (Err(error), _) | (_, Err(error)) => {
                // The second is what a file says that was open already.
                let has_ended = error.kind() == io::ErrorKind::NotFound
                    || error.raw_os_error() == Some(rustix::io::Errno::SRCH.raw_os_error());
                return if has_ended {
                    Seen::Ended
                } else {
                    Seen::Nothing
                };
            }
        };
        let Some(started) = started(&stat) else {
            return Seen::Nothing;
        };
        if !status.contains("\nState:") {
            return Seen::Nothing;
        }
        let sizes = ["RssAnon:", "RssShmem:", "VmSwap:"].map(|name| field(&status, name));
        // One that has ended has no such line, even if nobody has taken note of its end.
        if started != self.started || sizes.iter().all(Option::is_none) {
            return Seen::Ended;
        }
        Seen::Size(sizes.iter().flatten().sum())
    }
}

/// What the graphics driver holds for a process, from what the system says about its open files. The
/// same connection to the driver can be open in several of them.
fn graphics(files: impl Iterator<Item = String>) -> u64 {
    let mut connections = HashMap::new();
    for about in files {
        let value = |name: &str| about.lines().find_map(|line| line.strip_prefix(name));
        let Some(client) = value("drm-client-id:") else {
            continue;
        };
        let device = value("drm-pdev:").or_else(|| value("drm-driver:"));
        let connection = (device.unwrap_or_default().to_owned(), client.to_owned());
        connections.insert(connection, held(&about));
    }
    connections.into_values().fold(0, u64::saturating_add)
}

/// The sum over the kinds of memory that a driver has. Which numbers it gives depends on its age.
/// The first of them has also what is swapped out.
fn held(about: &str) -> u64 {
    let mut kinds = HashMap::new();
    for prefix in ["drm-total-", "drm-resident-", "drm-memory-"] {
        for line in about.lines() {
            let Some((kind, size)) = line.strip_prefix(prefix).and_then(|it| it.split_once(':'))
            else {
                continue;
            };
            // Intel's newer driver counts the clock of its engines under such a name.
            if kind.starts_with("cycles-") {
                continue;
            }
            let mut size = size.split_whitespace();
            let number = size.next().and_then(|number| number.parse::<u64>().ok());
            let unit = match size.next() {
                None => 1,
                Some("KiB") => 1024,
                Some("MiB") => MB,
                Some(_) => continue,
            };
            if let Some(number) = number {
                kinds.entry(kind).or_insert(number.saturating_mul(unit));
            }
        }
    }
    kinds.into_values().fold(0, u64::saturating_add)
}

/// When a process started, from its `stat`. Its name is in parentheses and can have any character.
pub fn started(stat: &str) -> Option<u64> {
    let (_, rest) = stat.rsplit_once(") ")?;
    rest.split(' ').nth(19)?.parse().ok()
}

fn field(about: &str, name: &str) -> Option<u64> {
    let line = about.lines().find_map(|line| line.strip_prefix(name))?;
    let size: u64 = line.trim().strip_suffix(" kB")?.parse().ok()?;
    Some(size * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_computer_has_a_lower_limit() {
        for (all, limit) in [(2, 1024), (4, 1024), (6, 1536), (8, 2048), (64, 2048)] {
            assert_eq!(limit_with(all * 1024 * MB), limit * MB, "{all} GB");
        }
    }

    #[test]
    fn it_sees_what_a_process_has_for_itself() {
        let pid = std::process::id();
        let stat = fs::read_to_string("/proc/self/stat").unwrap();
        let started = started(&stat).unwrap();
        let process = Process { pid, started };
        let size = || match process.size() {
            Seen::Size(size) => size,
            other => panic!("{other:?}"),
        };
        let before = size();
        let much = std::hint::black_box(vec![1_u8; 64 << 20]);
        assert!(size() >= before + (60 << 20));
        drop(much);
    }

    #[test]
    fn only_a_process_that_is_not_there_has_ended() {
        let pid = std::process::id();
        let read = |name: &str| fs::read_to_string(format!("/proc/{pid}/{name}"));
        let started = started(&read("stat").unwrap()).unwrap();
        let process = Process { pid, started };
        let later = Process {
            pid,
            started: started + 1,
        };
        assert_eq!(later.size(), Seen::Ended);
        let failed = |error| Err(io::Error::from_raw_os_error(error));
        let (no_entry, no_process, too_many_files, no_memory, denied) = (2, 3, 24, 12, 13);
        for error in [no_entry, no_process] {
            assert_eq!(process.seen(failed(error), read("stat")), Seen::Ended);
            assert_eq!(process.seen(read("status"), failed(error)), Seen::Ended);
        }
        for error in [too_many_files, no_memory, denied] {
            assert_eq!(process.seen(failed(error), read("stat")), Seen::Nothing);
            assert_eq!(process.seen(read("status"), failed(error)), Seen::Nothing);
        }
        assert_eq!(process.seen(Ok(String::new()), read("stat")), Seen::Nothing);
        let over = "Name:\tx\nState:\tZ (zombie)\n".to_owned();
        assert_eq!(process.seen(Ok(over), read("stat")), Seen::Ended);
    }

    #[test]
    fn a_failed_look_does_not_end_the_watch() {
        let after = |looks: &[Seen], unseen| {
            let left = std::cell::RefCell::new(looks.iter());
            is_too_much(1, unseen, || *left.borrow_mut().next().unwrap())
        };
        let long = Duration::from_secs(60);
        let grows = [Seen::Size(1), Seen::Nothing, Seen::Size(2)];
        assert!(after(&grows, long));
        assert!(!after(&[Seen::Nothing, Seen::Ended], long));
        // And one that nobody can look at isn't left alone.
        assert!(is_too_much(1, 3 * LOOK, || Seen::Nothing));
    }

    #[test]
    fn the_memory_of_each_connection_to_a_graphics_driver_counts_once() {
        let older = "pos:\t0\ndrm-driver:\tamdgpu\ndrm-client-id:\t7\ndrm-pdev:\t0000:04:00.0\n\
            drm-memory-vram:\t1024 KiB\ndrm-memory-gtt: \t2048 KiB\ndrm-engine-gfx:\t5 ns\n";
        let newer = "drm-driver:\ti915\ndrm-client-id:\t7\ndrm-pdev:\t0000:00:02.0\n\
            drm-total-system0:\t3 MiB\ndrm-shared-system0:\t1 MiB\n\
            drm-resident-system0:\t2 MiB\ndrm-total-stolen-system0:\t0\n\
            drm-total-cycles-rcs:\t7655183225\n";
        let other = "pos:\t0\nflags:\t02\n";
        let all = [older, newer, older, other, newer].map(str::to_owned);
        assert_eq!(graphics(all.into_iter()), 6 * MB);
        let another = newer.replace("client-id:\t7", "client-id:\t8");
        assert_eq!(graphics([newer.to_owned(), another].into_iter()), 6 * MB);
    }
}
