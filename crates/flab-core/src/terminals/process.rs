//! The processes of a terminal: how its shell is started, with which variables, and what still runs
//! from it. Nothing here signals a process.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use flab_runner::GIT_VARIABLES;
use flab_runner::run::{AGENT_KEY, AGENT_NOTE, RUN_DIR};
use rustix::fs::OFlags;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};
use serde::Serialize;
use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
use tokio::net::unix::pipe;
use tokio::process::Child;
use tokio::time::{Instant, sleep};

use super::Size;
use crate::tools::IN_TOOL;

/// How long what is about to end after the hang-up has, before it is named.
const SETTLE: Duration = Duration::from_millis(500);
/// As many are named.
const MOST_NAMED: usize = 50;
const LONGEST_COMMAND: usize = 200;

/// Of Flab's own: what an agent's server is given, and the marks of what a run or a tool starts.
const FLABS: [&str; 4] = [AGENT_KEY, AGENT_NOTE, RUN_DIR, IN_TOOL];
/// What describes the terminal or the press that Flab was started with, and not this one.
const OF_ANOTHER_TERMINAL: [&str; 10] = [
    "COLUMNS",
    "LINES",
    "TERMCAP",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TMUX",
    "TMUX_PANE",
    "STY",
    "XDG_ACTIVATION_TOKEN",
    "DESKTOP_STARTUP_ID",
];

/// Flab's side of a pseudo terminal.
pub(super) struct Tty {
    pub reader: pipe::Receiver,
    pub writer: pipe::Sender,
}

impl Tty {
    pub fn resize(&self, size: Size) -> io::Result<()> {
        Ok(tcsetwinsize(&self.reader, winsize(size))?)
    }
}

fn winsize(size: Size) -> Winsize {
    Winsize {
        ws_row: size.rows,
        ws_col: size.columns,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

/// Starts `shell` in a new pseudo terminal, through `program`.
///
/// Every side of the terminal is closed on exec from the moment it is open, so no other process that
/// Flab starts meanwhile, such as a runner with its agent, ever has it.
pub(super) fn start(
    program: &[OsString],
    shell: &Path,
    folder: &Path,
    size: Size,
) -> io::Result<(Tty, Child)> {
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
    grantpt(&master)?;
    unlockpt(&master)?;
    let name = ptsname(&master, Vec::new())?;
    // The standard library closes it on exec too.
    let other = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(OFlags::NOCTTY.bits() as i32)
        .open(OsStr::from_bytes(name.as_bytes()))?;
    tcsetwinsize(&master, winsize(size))?;
    rustix::io::ioctl_fionbio(&master, true)?;
    let writer = master.try_clone()?;

    let mut command = tokio::process::Command::new(&program[0]);
    command
        .args(&program[1..])
        .arg(shell)
        .current_dir(folder)
        .env_clear()
        .envs(environment(env::vars_os(), folder))
        .stdin(other.try_clone()?)
        .stdout(other.try_clone()?)
        .stderr(other)
        .kill_on_drop(true);
    let tty = Tty {
        reader: pipe::Receiver::from_owned_fd_unchecked(master)?,
        writer: pipe::Sender::from_owned_fd_unchecked(writer)?,
    };
    // The command goes at the end of this function, and with it Flab's last hold of the other side.
    let child = command.spawn()?;
    Ok((tty, child))
}

/// Takes the terminal on stdin as this process's own, and becomes the shell. The process keeps its
/// id, so the shell is the child that Flab started. Returns only why that failed.
pub fn become_shell(shell: &OsStr) -> io::Error {
    let own = rustix::process::setsid()
        .and_then(|_| rustix::process::ioctl_tiocsctty(io::stdin()))
        .map_err(io::Error::from)
        .and_then(|()| heed_signals());
    match own {
        Ok(()) => Command::new(shell).exec(),
        Err(error) => error,
    }
}

/// A Flab that was started with `nohup` or in the background ignores some signals, and the shell
/// would too: Ctrl+\ wouldn't work, and closing the terminal wouldn't end it. What is caught here is
/// as usual again in the shell.
fn heed_signals() -> io::Result<()> {
    // The only safe way: something of its own that does what the system does without it.
    let always = Arc::new(AtomicBool::new(true));
    for signal in [SIGHUP, SIGINT, SIGQUIT, SIGTERM] {
        signal_hook::flag::register_conditional_default(signal, always.clone())?;
    }
    Ok(())
}

/// The person's shell, as `SHELL` names it, or else `/bin/sh`.
pub(super) fn shell() -> PathBuf {
    let named = env::var_os("SHELL").map(PathBuf::from);
    let usable = named.filter(|shell| {
        let about = fs::metadata(shell);
        shell.is_absolute()
            && about.is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
    });
    usable.unwrap_or_else(|| PathBuf::from("/bin/sh"))
}

/// The person's variables: all that Flab has, without what belongs to Flab, to Git's or an agent's
/// session, or to the terminal that Flab was started in.
fn environment(
    all: impl IntoIterator<Item = (OsString, OsString)>,
    folder: &Path,
) -> Vec<(OsString, OsString)> {
    let removed = |name: &str| {
        FLABS.contains(&name)
            || OF_ANOTHER_TERMINAL.contains(&name)
            || GIT_VARIABLES.contains(&name)
            || flab_claude::NESTED.contains(&name)
            || flab_claude::SET_FOR_IT.iter().any(|(set, _)| *set == name)
    };
    let ours = [
        ("PWD", folder.as_os_str()),
        ("TERM", OsStr::new("xterm-256color")),
        ("COLORTERM", OsStr::new("truecolor")),
    ];
    let kept = all.into_iter().filter(|(name, _)| {
        !name
            .to_str()
            .is_some_and(|name| removed(name) || ours.iter().any(|(own, _)| *own == name))
    });
    let ours = ours.map(|(name, value)| (name.into(), value.to_owned()));
    kept.chain(ours).collect()
}

/// A process that still runs after its terminal was closed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Running {
    pub pid: u32,
    /// Its command line, shortened.
    pub command: String,
}

/// Those of the session that a shell led, which are all that were started in its terminal, but for
/// what made a session of its own. It only reads.
pub(super) fn of_session(session: u32) -> Vec<Running> {
    let processes = fs::read_dir("/proc").into_iter().flatten().flatten();
    let mut found: Vec<_> = processes
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let stat = fs::read(entry.path().join("stat")).ok()?;
            let (name, its) = parse_stat(&stat)?;
            if pid == session || its != session {
                return None;
            }
            let line = fs::read(entry.path().join("cmdline")).unwrap_or_default();
            Some(Running {
                pid,
                command: command_of(&line, &name),
            })
        })
        .collect();
    found.sort_by_key(|running| running.pid);
    found.truncate(MOST_NAMED);
    found
}

/// The name and the session of a process that isn't over, from its `stat` file.
fn parse_stat(stat: &[u8]) -> Option<(String, u32)> {
    // The name is in parentheses, and can have some of its own and spaces.
    let open = stat.iter().position(|byte| *byte == b'(')?;
    let close = stat.iter().rposition(|byte| *byte == b')')?;
    let name = String::from_utf8_lossy(stat.get(open + 1..close)?).into_owned();
    let rest = std::str::from_utf8(stat.get(close + 1..)?).ok()?;
    let mut fields = rest.split_ascii_whitespace();
    let state = fields.next()?;
    if matches!(state, "Z" | "X") {
        return None;
    }
    // After the state: the parent, the group and then the session.
    Some((name, fields.nth(2)?.parse().ok()?))
}

fn command_of(line: &[u8], name: &str) -> String {
    let words = line
        .split(|byte| *byte == 0)
        .filter(|word| !word.is_empty());
    let words: Vec<_> = words.map(String::from_utf8_lossy).collect();
    let command = match words.is_empty() {
        true => name.to_owned(),
        false => words.join(" "),
    };
    let shown = command
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c });
    shown.take(LONGEST_COMMAND).collect()
}

/// Whether anything of a session is there.
pub(super) async fn anything_left(session: u32) -> bool {
    let found = tokio::task::spawn_blocking(move || of_session(session)).await;
    found.map_or(true, |found| !found.is_empty())
}

/// What still runs of a session once what ends after a hang-up had a moment for it.
pub(super) async fn still_running(session: u32) -> Vec<Running> {
    let until = Instant::now() + SETTLE;
    loop {
        sleep(Duration::from_millis(50)).await;
        let found = tokio::task::spawn_blocking(move || of_session(session)).await;
        let found = found.unwrap_or_default();
        if found.is_empty() || Instant::now() >= until {
            return found;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shell_gets_the_persons_variables_without_flabs() {
        let own = ["HOME", "EDITOR", "FLAB_DATA_DIR", "SSH_AUTH_SOCK"];
        let removed = [
            "FLAB_AGENT_KEY",
            "FLAB_AGENT_NOTE",
            "FLAB_RUN_DIR",
            "FLAB_IN_TOOL",
            "CLAUDECODE",
            "CLAUDE_CODE_SESSION_ID",
            "CLAUDE_CODE_MESSAGING_TOKEN",
            "CLAUDE_CODE_EMIT_SESSION_STATE_EVENTS",
            "GIT_DIR",
            "TMUX",
            "COLUMNS",
        ];
        let all = own.iter().chain(&removed).chain(&["TERM", "PWD"]);
        let all = all.map(|name| (OsString::from(name), OsString::from("was")));
        let got = environment(all, Path::new("/work"));
        let mut got: Vec<_> = got
            .into_iter()
            .map(|(name, value)| format!("{}={}", name.display(), value.display()))
            .collect();
        got.sort();
        let mut expected: Vec<_> = own.iter().map(|name| format!("{name}=was")).collect();
        expected
            .extend(["PWD=/work", "TERM=xterm-256color", "COLORTERM=truecolor"].map(str::to_owned));
        expected.sort();
        assert_eq!(got, expected);
    }

    #[test]
    fn a_name_with_parentheses_is_read_past() {
        let stat = b"12 (a) b (c) S 1 12 7 34816 12 0";
        assert_eq!(parse_stat(stat), Some(("a) b (c".to_owned(), 7)));
        assert_eq!(parse_stat(b"12 (gone) Z 1 12 7 0"), None);
    }
}
