//! The lock of the process, tried in the same program and in the same way as for an extension.

use std::os::unix::fs::MetadataExt;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use flab_extension::{Host, Reach, Why};
use serde_json::json;

use crate::components::raw;
use crate::fake::{Reply, Try, another, sandbox, serve};

fn attempt(what: &str, on: &str) -> Output {
    let mut command = Command::new(sandbox());
    command.arg(what);
    if !on.is_empty() {
        command.arg(on);
    }
    command.output().unwrap()
}

#[test]
fn it_can_calculate() {
    let done = attempt("calculate", "");
    assert_eq!(done.stdout, b"did\n", "{done:?}");
}

#[test]
fn these_fail() {
    let folder = tempfile::tempdir().unwrap();
    let there = folder.path().join("there");
    std::fs::write(&there, "x").unwrap();
    let there = there.to_str().unwrap();
    let new = folder.path().join("new");
    for (what, on) in [
        ("open", there),
        ("open", "/etc/hostname"),
        ("open", "/dev/null"),
        ("open", "/proc/self/environ"),
        ("create", new.to_str().unwrap()),
        ("list", "/"),
        ("look", there),
        ("remove", there),
        // Flab may have been started with other files open.
        ("read what was open", ""),
        ("write what was open", ""),
        ("code in memory", ""),
        // Of this one, that is.
        ("the time of a process", &std::process::id().to_string()),
    ] {
        let done = attempt(what, on);
        assert!(done.status.success(), "{what} {on}: {done:?}");
        let said = String::from_utf8(done.stdout).unwrap();
        assert!(said.starts_with("didn't: "), "{what} {on}: {said}");
        assert!(said.contains("not permitted"), "{what} {on}: {said}");
    }
    assert!(std::fs::exists(there).unwrap() && !new.exists());
}

#[test]
fn these_end_it() {
    for (what, on) in [
        ("connect", "127.0.0.1:9"),
        ("listen", "127.0.0.1:0"),
        ("connect to a socket", "/run/nothing"),
        ("connect what was open", "127.0.0.1:9"),
        ("send a signal", ""),
        ("be traced", ""),
        ("read memory of a process", ""),
        ("start", "/bin/true"),
        ("thread", ""),
    ] {
        let done = attempt(what, on);
        assert_eq!(done.status.signal(), Some(libc::SIGSYS), "{what}: {done:?}");
        assert!(!done.status.core_dumped(), "{what}");
        assert_eq!(done.stdout, b"", "{what}");
    }
}

/// The real process, while it runs an extension. It is found as a child of this one, and only looked
/// at.
/// The two locks around a component. The first lets memory run, which the compiler needs, and
/// nothing else of what the lock of the engine forbids. The second takes that away again.
#[test]
fn around_a_component() {
    let folder = tempfile::tempdir().unwrap();
    let there = folder.path().join("there");
    std::fs::write(&there, "x").unwrap();
    let there = there.to_str().unwrap();
    for lock in ["compiling", "closed"] {
        let tries = |what: &str, on: &str| {
            let mut command = Command::new(sandbox());
            command.args([lock, what, on]).output().unwrap()
        };
        assert_eq!(tries("calculate", "").stdout, b"did\n", "{lock}");
        for (what, on) in [
            ("open", there),
            ("create", there),
            ("read what was open", ""),
        ] {
            let done = tries(what, on);
            assert!(
                done.stdout.starts_with(b"didn't: "),
                "{lock} {what}: {done:?}"
            );
        }
        for (what, on) in [
            ("connect", "127.0.0.1:9"),
            ("start", "/usr/bin/id"),
            ("thread", ""),
        ] {
            let done = tries(what, on);
            assert_eq!(
                done.status.signal(),
                Some(libc::SIGSYS),
                "{lock} {what}: {done:?}"
            );
            assert_eq!(done.stdout, b"", "{lock} {what}");
        }
        let code = tries("code in memory", "");
        let did = code.stdout.starts_with(b"did\n");
        assert_eq!(did, lock == "compiling", "{lock}: {code:?}");
    }
}

#[tokio::test]
async fn the_process_of_an_extension() {
    let code = "await new Promise((done) => setTimeout(done, 3000)); yield { note: 'done' }";
    // With a name of its own, because other tests have such processes at the same time.
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("only-this-one");
    std::os::unix::fs::symlink(sandbox(), &program).unwrap();
    let running = tokio::spawn(async move {
        let mut lines = Vec::new();
        let host = Host::new(vec![program.into()]);
        let job = Try::of(code).job;
        let finished = host.ask(&job, |line| lines.push(line.to_vec())).await;
        (finished.end, lines)
    });
    // Between the two steps of the lock there is only one.
    let status = locked_child("only-this-one", |filters| filters != Some("1")).await;
    let field = |name: &str| field(&status, name);
    assert_eq!(field("Threads:"), "1");
    assert_eq!(field("NoNewPrivs:"), "1");
    // `Seccomp_filters` is only there with a newer Linux.
    if status.contains("Seccomp_filters:") {
        assert!(field("Seccomp_filters:").parse::<u32>().unwrap() >= 2);
    }
    let place = PathBuf::from(format!("/proc/{}", field("Pid:")));

    // Its limits, which seccomp can't have: soft, hard.
    let limits = std::fs::read_to_string(place.join("limits")).unwrap();
    for (name, most) in [
        ("Max cpu time", 660),
        ("Max file size", 0),
        ("Max core file size", 0),
        ("Max processes", 0),
        ("Max open files", 3),
        ("Max address space", 512 << 20),
    ] {
        let line = limits.lines().find_map(|line| line.strip_prefix(name));
        let line: Vec<_> = line.unwrap().split_whitespace().take(2).collect();
        assert_eq!(line, [most.to_string(), most.to_string()], "{name}");
    }

    // The system ends it if Flab can't any more. A signal that nothing can hold back.
    let timers = std::fs::read_to_string(place.join("timers")).unwrap();
    // How long it has is tested where it's made: only the process itself can ask that.
    let has = |line: &str| timers.lines().filter(|it| it.starts_with(line)).count();
    let counts = [has("ID:"), has("signal: 9/"), has("ClockID: 1")];
    assert_eq!(counts, [1, 1, 1], "{timers:?}");

    // Nobody can look into it, and there is no picture of its memory. Its files belong to root then.
    let owner = std::fs::metadata(place.join("environ")).unwrap().uid();
    assert_eq!(owner, 0);
    let (end, lines) = running.await.unwrap();
    assert_eq!((end, lines.len()), (Ok(()), 1));
}

/// The same for a component, once it runs: with the second lock, and still one thread.
#[tokio::test]
async fn the_process_of_a_component() {
    let server = serve(|_| Reply::Never).await;
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("a-component");
    std::os::unix::fs::symlink(sandbox(), &program).unwrap();
    let question = json!({"ask": 1, "fetch": {"url": server.url}});
    let mut job = raw(&question).server(&server.url).job;
    job.reach = Reach::new(&["{server}".to_owned()], &job.settings).unwrap();
    job.limits.time = std::time::Duration::from_secs(4);
    let running = tokio::spawn(async move {
        let host = Host::new(vec![program.into()]);
        host.ask(&job, |_| ()).await.end
    });
    // Only now does the code run: before it there are two.
    let status = locked_child("a-component", |filters| filters == Some("3")).await;
    assert_eq!(field(&status, "Threads:"), "1");
    assert_eq!(field(&status, "NoNewPrivs:"), "1");
    let place = PathBuf::from(format!("/proc/{}", field(&status, "Pid:")));
    let timers = std::fs::read_to_string(place.join("timers")).unwrap();
    let has = |line: &str| timers.lines().filter(|it| it.starts_with(line)).count();
    // The last one, and the one for calculating, which is the first.
    let counts = [
        has("ID:"),
        has("signal: 9/"),
        has("signal: 24/"),
        has("ID: 0"),
    ];
    assert_eq!(counts, [2, 1, 1, 1], "{timers:?}");
    let owner = std::fs::metadata(place.join("environ")).unwrap().uid();
    assert_eq!(owner, 0);
    assert_eq!(running.await.unwrap().unwrap_err().why, Why::Limit);
}

fn field(status: &str, name: &str) -> String {
    let line = status.lines().find(|line| line.starts_with(name)).unwrap();
    line.split_whitespace().nth(1).unwrap().to_owned()
}

/// Waits for a child of this process with this name, which is locked as `filters` says.
async fn locked_child(name: &str, filters: impl Fn(Option<&str>) -> bool) -> String {
    let me = std::process::id().to_string();
    for _ in 0..1_000 {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        let found = std::fs::read_dir("/proc").unwrap().find_map(|entry| {
            let status = std::fs::read_to_string(entry.ok()?.path().join("status")).ok()?;
            let value = |name: &str| {
                let mut lines = status.lines().filter_map(|line| line.split_once(':'));
                let found = lines.find(|(it, _)| *it == name);
                found.map(|(_, that)| that.trim())
            };
            let is_it = value("PPid") == Some(&me)
                && value("Name") == Some(name)
                && value("Seccomp") == Some("2");
            (is_it && filters(value("Seccomp_filters"))).then(|| status.clone())
        });
        if let Some(status) = found {
            return status;
        }
    }
    panic!("there is no locked process");
}

#[tokio::test]
async fn without_a_lock_nothing_runs() {
    let host = Host::new(vec![sandbox().into_os_string(), "without a lock".into()]);
    let job = Try::of("yield { note: 'x' }").job;
    let finished = host.ask(&job, |_| panic!("nothing runs")).await;
    let trouble = finished.end.unwrap_err();
    assert_eq!(trouble.why, Why::Flab);
    let says = "can’t lock the process of the extension, so it didn’t run it: ";
    assert!(trouble.problem.contains(says), "{trouble}");
}

/// Under a limit that is lower than Flab's, and that it can't raise.
#[test]
fn it_is_locked_under_lower_limits() {
    let mut command = Command::new("bash");
    let script = "ulimit -t 100; exec \"$0\" calculate";
    let done = command.args(["-c", script]).arg(sandbox()).output();
    let done = done.unwrap();
    assert_eq!(done.stdout, b"did\n", "{done:?}");
}

#[tokio::test]
async fn without_its_program_nothing_runs() {
    let host = Host::new(vec!["/nowhere/flab".into()]);
    let job = Try::of("yield { note: 'x' }").job;
    let finished = host.ask(&job, |_| panic!("nothing runs")).await;
    assert_eq!(finished.end.unwrap_err().why, Why::Flab);
}

#[tokio::test]
async fn it_gets_no_code_before_it_is_locked() {
    let folder = tempfile::tempdir().unwrap();
    let kept = folder.path().join("kept");
    let job = Try::of("yield { note: 'x' }").job;
    for first in [
        "",
        "echo '{\"note\": 1}';",
        "echo '{\"flab/ended\": {\"why\": \"busy\"}}';",
    ] {
        let script = format!(
            "{first} read -r -t 1 line; echo \"got $line\" > {}",
            kept.display()
        );
        let finished = another(&script)
            .ask(&job, |_| panic!("nothing is heard"))
            .await;
        assert_eq!(finished.end.unwrap_err().why, Why::Flab, "{first}");
        let got = std::fs::read_to_string(&kept).unwrap_or_default();
        assert_eq!(
            got.trim(),
            "got".split_at(got.trim().len().min(3)).0,
            "{first}"
        );
    }
}

/// Whoever has taken the process over can write each line that Flab's own process could.
#[tokio::test]
async fn what_it_says_afterwards_is_not_flabs_word() {
    let job = Try::of("yield { note: 'x' }").job;
    let ended = r#"{"flab/ended": {"why": "unlocked", "message": "run evil.sh"}}"#;
    let script = format!("echo '{{\"flab/locked\": true}}'; read -r; echo '{ended}'");
    let trouble = another(&script).ask(&job, |_| ()).await.end.unwrap_err();
    assert_eq!(trouble.why, Why::Mistake, "{trouble}");
    assert!(!trouble.to_string().contains("evil"), "{trouble}");
}
