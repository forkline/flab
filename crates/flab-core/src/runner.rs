//! Starts the process that works on a run or a conversation.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use flab_runner::{Event, run};
use tokio::sync::oneshot;

use crate::error::at;
use crate::folder::LOG;
use crate::{Error, Result};

const POLL: Duration = Duration::from_millis(5);
/// How long a runner may take to begin. It only has to read the record.
const PATIENCE: Duration = Duration::from_secs(10);

/// Starts a runner, and returns once it took over the folder or ended.
///
/// Nothing ties it to this process afterwards. It has no pipes to it, and because it leads a process
/// group of its own, pressing Ctrl-C or closing the terminal doesn't reach it. Flab never signals that
/// group.
pub async fn launch(program: &[OsString], dir: &Path, args: &[&str], input: &str) -> Result<()> {
    let path = dir.join(LOG);
    let mut options = OpenOptions::new();
    let log = options.create(true).append(true).open(&path);
    let log = log.map_err(at(&path))?;
    let said = log.metadata().map_err(at(&path))?.len();
    let events = dir.join("events.jsonl");
    // A new conversation has none until its first runner begins.
    let recorded = fs::metadata(&events).map_or(0, |about| about.len());

    let mut child = Command::new(&program[0])
        .args(&program[1..])
        .args([args[0].as_ref(), dir.as_os_str()])
        .args(&args[1..])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()
        .map_err(at(Path::new(&program[0])))?;
    if let Some(mut stdin) = child.stdin.take() {
        // If it ended before reading this, its exit says more.
        let _ = stdin.write_all(input.as_bytes());
    }
    let pid = child.id();
    let (sender, mut ended) = oneshot::channel();
    // Waits for the runner as long as this process lives, so that it doesn't stay as a zombie.
    std::thread::spawn(move || sender.send(child.wait()));

    let start = Instant::now();
    loop {
        if let Ok(status) = ended.try_recv() {
            return match status {
                Ok(status) if status.success() => Ok(()),
                _ => Err(Error::Conflict(complaint(&path, said))),
            };
        }
        let took_over = |event: &Event| matches!(event, Event::RunnerStarted { runner_pid, .. } if *runner_pid == pid);
        // In this order, because the runner can make the file at any moment.
        let new = if events.exists() {
            run::events(dir, recorded)?.events
        } else {
            Vec::new()
        };
        if new.iter().any(|(_, event)| took_over(event)) {
            return Ok(());
        }
        if start.elapsed() > PATIENCE {
            let message = format!("the runner (process {pid}) started, but isn't working yet");
            return Err(Error::Failed(message));
        }
        tokio::time::sleep(POLL).await;
    }
}

/// What a runner wrote in the log, from this byte on.
fn complaint(log: &Path, start: u64) -> String {
    let bytes = fs::read(log).unwrap_or_default();
    let new = bytes.get(start as usize..).unwrap_or_default();
    let text = String::from_utf8_lossy(new);
    let text = text.trim();
    if text.is_empty() {
        "the runner ended without saying why".to_owned()
    } else {
        text.to_owned()
    }
}
