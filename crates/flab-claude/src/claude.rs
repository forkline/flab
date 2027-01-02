//! The one `claude` that the adapter starts, and ends through the handle it got then.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process};
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdout, Command};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::lines::Lines;
use crate::program::ask_about_itself;

/// The longest line that is read. A tool result carries a whole file, and twice for an edit.
const LINE: usize = 16 << 20;
/// How long it may take to end once its input is closed, and then once it was told to. The runner
/// gives the adapter 3 s.
const EOF: Duration = Duration::from_secs(1);
const TERM: Duration = Duration::from_millis(1500);
/// How long `claude` may take to say something about itself, such as its version.
const ASK: Duration = Duration::from_secs(2);
/// As much of its answer to `--version` is read.
const VERSION: usize = 4 << 10;
/// For the log, when `claude` can't have tidied up.
pub const LEFT: &str = "Commands and servers that it started may still run.";

/// What a Claude Code session sets for the programs that it starts. A `claude` that sees them takes
/// itself for a part of that session. The person's own settings, such as `CLAUDE_CONFIG_DIR` and
/// those for signing in, stay as they are.
pub const NESTED: [&str; 13] = [
    "AI_AGENT",
    "CLAUDECODE",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_SESSION_ID",
    "CLAUDE_EFFORT",
    "CLAUDE_PID",
];

/// The variables that it is started with, for the adapter alone.
pub const SET_FOR_IT: [(&str, &str); 3] = [
    // So that the same command of its shell always means the same folder, which "Allow in this
    // conversation" counts on.
    ("CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR", "1"),
    // So that it says when nothing of it works any more, also no agent in the background.
    ("CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS", "1"),
    ("CLAUDE_CODE_BG_TASKS_REPORT_RUNNING", "1"),
];

pub struct Claude {
    child: Child,
    pub lines: Lines<BufReader<ChildStdout>>,
    /// Lines to its input. Writing them apart keeps the two programs from waiting for each other.
    pub input: UnboundedSender<String>,
}

fn command(program: &OsStr, folder: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(folder)
        .env("PWD", folder)
        .envs(SET_FOR_IT)
        .kill_on_drop(true);
    for name in NESTED {
        command.env_remove(name);
    }
    command
}

impl Claude {
    /// Its stderr is the adapter's.
    pub fn start(program: &OsStr, args: &[&str], folder: &Path) -> io::Result<Self> {
        let mut command = command(program, folder);
        command
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut child = command.spawn()?;
        let mut stdin = child.stdin.take().expect("it was piped");
        let stdout = child.stdout.take().expect("it was piped");
        let (input, mut queued) = unbounded_channel::<String>();
        tokio::spawn(async move {
            // It closes the input when the sender is dropped.
            while let Some(line) = queued.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let lines = Lines::new(BufReader::new(stdout), LINE);
        Ok(Self {
            child,
            lines,
            input,
        })
    }

    /// Its output, and the process to wait for.
    pub fn parts(&mut self) -> (&mut Lines<BufReader<ChildStdout>>, &mut Child) {
        (&mut self.lines, &mut self.child)
    }

    /// Closes its input and gives it a moment. Then it gets `SIGTERM`, on which it ends the
    /// commands that run, and if it is still there after that it is killed.
    pub async fn end(self) -> Option<ExitStatus> {
        let Self {
            mut child,
            input,
            mut lines,
        } = self;
        drop(input);
        if let Some(status) = gone(&mut child, &mut lines, EOF).await {
            return Some(status);
        }
        // The child wasn't waited for, so its number is still its own.
        let pid = child.id().and_then(|id| Pid::from_raw(id.cast_signed()));
        if let Some(pid) = pid {
            let _ = kill_process(pid, Signal::TERM);
        }
        if let Some(status) = gone(&mut child, &mut lines, TERM).await {
            return Some(status);
        }
        eprintln!("flab claude-acp: Claude Code didn't end and is killed. {LEFT}");
        let _ = child.start_kill();
        child.wait().await.ok()
    }
}

/// What it said before it ended is read, so that it isn't stuck writing it.
async fn gone(
    child: &mut Child,
    lines: &mut Lines<BufReader<ChildStdout>>,
    within: Duration,
) -> Option<ExitStatus> {
    let ended = async {
        tokio::select! {
            status = child.wait() => status,
            // Something that it started may hold its output open, or close it early.
            () = async {
                while matches!(lines.next().await, Ok(Some(_))) {}
                std::future::pending().await
            } => unreachable!("it waits for ever"),
        }
    };
    tokio::time::timeout(within, ended).await.ok()?.ok()
}

/// What `claude --version` says.
pub async fn version(program: &OsStr, folder: &Path) -> Option<String> {
    let mut command = command(program, folder);
    command.arg("--version");
    let said = ask_about_itself(command, folder, ASK, VERSION).await?;
    if !said.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&said.out);
    let version = text.split_whitespace().next()?;
    Some(version.chars().take(40).collect())
}

/// Whether it says that somebody is signed in. Only its exit code is read, so that nothing about
/// the sign-in gets here.
pub async fn signed_in(program: &OsStr, folder: &Path) -> Option<bool> {
    let mut command = command(program, folder);
    command.args(["auth", "status"]);
    let said = ask_about_itself(command, folder, ASK, 0).await?;
    match said.status.code()? {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}
