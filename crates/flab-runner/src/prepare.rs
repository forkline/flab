//! The commands that a product names to prepare a private copy, such as installing its packages.
//! Each runs in the copy as the person, with `sh`, before an agent works there, and has a time
//! limit. Flab ends only the child that it started. Whoever asks for a run or a conversation has
//! seen to it that a person allowed the commands. See
//! `docs/decisions/0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Stopped, at, process};

/// So much of the end of what a command printed is in the record.
const END: u64 = 8 * 1024;
/// As many of its last lines are in the reason of a run that failed.
const LAST_LINES: usize = 10;

/// What prepares a private copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preparation {
    pub commands: Vec<String>,
    /// How long each may take.
    pub timeout_seconds: u64,
    /// Why a person is asked once more before they run, although they are allowed. Only in a
    /// conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

/// How one command ended.
pub(crate) struct Ran {
    pub exit_code: Option<i32>,
    pub stopped: Option<Stopped>,
    /// The end of what it printed.
    pub end: String,
}

impl Ran {
    /// Why it didn't go well. Nothing if it did.
    pub fn failure(&self, command: &str, limit: u64) -> Option<String> {
        let why = match (self.stopped, self.exit_code) {
            (Some(Stopped::Timeout), _) => format!("took more than {limit} s"),
            (Some(Stopped::Cancelled), _) => "was stopped".to_owned(),
            (None, Some(0)) => return None,
            (None, Some(code)) => format!("ended with code {code}"),
            (None, None) => "was ended by a signal".to_owned(),
        };
        Some(format!("`{command}` {why}"))
    }

    pub fn last_lines(&self) -> String {
        let lines: Vec<_> = self.end.trim_end().lines().collect();
        lines[lines.len().saturating_sub(LAST_LINES)..].join("\n")
    }
}

/// Runs one command at the top of the copy in `folder`, and writes what it prints into `output`.
/// Ends it after `limit` seconds, or when `stop` is done, and then returns what that said.
pub(crate) async fn run<T>(
    command: &str,
    run_dir: &Path,
    folder: &Path,
    output: &Path,
    limit: u64,
    stop: impl Future<Output = T>,
) -> Result<(Ran, Option<T>)> {
    let log = File::create_new(output).map_err(at(output))?;
    let log_too = log.try_clone().map_err(at(output))?;
    let mut child = process::command("sh", run_dir, folder);
    child.args(["-c", command]).stdout(log).stderr(log_too);
    let mut child = match process::Process::spawn(child) {
        Ok(child) => child,
        Err(error) => {
            let ran = Ran {
                exit_code: None,
                stopped: None,
                end: format!("could not start it: {error}"),
            };
            return Ok((ran, None));
        }
    };
    let (stopped, said) = tokio::select! {
        _ = child.wait() => (None, None),
        () = tokio::time::sleep(Duration::from_secs(limit)) => (Some(Stopped::Timeout), None),
        said = stop => (Some(Stopped::Cancelled), Some(said)),
    };
    let id = child.id();
    let status = child
        .stop(Duration::ZERO)
        .await
        .map_err(|source| Error::Unstoppable { id, source })?;
    let ran = Ran {
        exit_code: status.code(),
        stopped,
        end: end_of(output)?,
    };
    Ok((ran, said))
}

fn end_of(output: &Path) -> Result<String> {
    // Not through a link that the command put in its place.
    if !std::fs::symlink_metadata(output).is_ok_and(|about| about.is_file()) {
        return Ok(String::new());
    }
    let mut file = File::open(output).map_err(at(output))?;
    let size = file.metadata().map_err(at(output))?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(END)))
        .map_err(at(output))?;
    let mut end = Vec::new();
    file.take(END).read_to_end(&mut end).map_err(at(output))?;
    Ok(String::from_utf8_lossy(&end).into_owned())
}
