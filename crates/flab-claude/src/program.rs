//! A program that is only asked about itself, such as for its version.

use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::process::Command;

/// What such a program answered.
pub struct Said {
    pub status: ExitStatus,
    pub out: Vec<u8>,
}

/// Runs `command` in `folder`, without a terminal or input. As many as `most` bytes of what it
/// prints are read, and with 0 it prints into nothing. Nothing if it can't be started, prints more,
/// or isn't done within `limit`. It is ended only through its own handle, also if nobody waits any
/// more.
pub async fn ask_about_itself(
    mut command: Command,
    folder: &Path,
    limit: Duration,
    most: usize,
) -> Option<Said> {
    let stdout = if most == 0 {
        Stdio::null()
    } else {
        Stdio::piped()
    };
    command
        .current_dir(folder)
        .env("PWD", folder)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = command.spawn().ok()?;
    let out = child.stdout.take();
    let answer = async {
        let mut said = Vec::new();
        if let Some(out) = out {
            let mut out = out.take(most as u64 + 1);
            out.read_to_end(&mut said).await.ok()?;
        }
        if said.len() > most {
            return None;
        }
        let status = child.wait().await.ok()?;
        Some(Said { status, out: said })
    };
    let answer = tokio::time::timeout(limit, answer).await.ok().flatten();
    if answer.is_none() {
        // It may still run.
        let _ = child.kill().await;
    }
    answer
}
