//! How much memory a tool may take. WebKit runs a page and all its tools in one process, and a tool
//! that floods it with messages in a loop makes it grow by half a gigabyte each second. Some of what a
//! tool does makes the app itself grow, because WebKit tells it.
//!
//! WebKit has a limit of its own for a page. A timer of the main thread looks at it, and that is the
//! thread that the tool keeps busy, so it never looks. So the app looks from outside, on threads of
//! its own. What was measured is in `docs/experiments/0085-a-tool-that-takes-all-the-memory.md`.

use std::fs;
use std::thread;
use std::time::Duration;

const MB: u64 = 1 << 20;
/// Between two looks a process can grow by a few hundred megabytes.
const LOOK: Duration = Duration::from_millis(100);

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

/// Calls `too_much` once if the process of a page grows over the limit. Ends with the process.
pub fn watch(process: Process, too_much: impl FnOnce() + Send + 'static) {
    let limit = limit();
    thread::spawn(move || {
        while let Some(size) = process.size() {
            if size > limit {
                return too_much();
            }
            thread::sleep(LOOK);
        }
    });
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
        while let Some(size) = app.size() {
            if size > limit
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
        self.size().is_some()
    }

    /// For how long it has been at work, in hundredths of a second.
    fn worked(self) -> Option<u64> {
        let stat = fs::read_to_string(format!("/proc/{}/stat", self.pid)).ok()?;
        let (_, rest) = stat.rsplit_once(") ")?;
        let mut fields = rest.split(' ').skip(11).map(str::parse::<u64>);
        Some(fields.next()?.ok()? + fields.next()?.ok()?)
    }

    /// What it has for itself, also what is swapped out. Without the files that it reads.
    fn size(self) -> Option<u64> {
        let read = |name: &str| fs::read_to_string(format!("/proc/{}/{name}", self.pid)).ok();
        let about = read("status")?;
        let size = ["RssAnon:", "RssShmem:", "VmSwap:"].map(|name| field(&about, name));
        // One that has ended has no memory, even if nobody has taken note of its end.
        let size = size.into_iter().flatten().sum();
        (size > 0 && started(&read("stat")?) == Some(self.started)).then_some(size)
    }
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
        let before = process.size().unwrap();
        let much = std::hint::black_box(vec![1_u8; 64 << 20]);
        assert!(process.size().unwrap() >= before + (60 << 20));
        drop(much);
        let later = started + 1;
        assert_eq!(
            Process {
                pid,
                started: later
            }
            .size(),
            None
        );
    }
}
