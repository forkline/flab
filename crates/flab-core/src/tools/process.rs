//! One command of a tool, from its start to its end. See `docs/decisions/0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits`.

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::mpsc::Sender;
use tokio::time::{Instant, sleep, sleep_until};

/// How long to wait for the rest of the output after the command has ended. What it left in the
/// background can hold the output open for ever.
const REST: Duration = Duration::from_millis(300);
/// Of what a command writes as errors while it's followed. The reason for its end is at the end.
const LAST_ERRORS: usize = 16 * 1024;
/// Variables that every command gets, besides those that begin with `LC_` or `XDG_`.
const USUAL: [&str; 9] = [
    "HOME", "USER", "LOGNAME", "SHELL", "PATH", "TMPDIR", "TZ", "LANG", "LANGUAGE",
];

/// Says that a tool started this, for `flab` itself: what only a person may do isn't for tools.
pub const IN_TOOL: &str = "FLAB_IN_TOOL";

pub struct Limits {
    pub time: Duration,
    /// For everything it prints.
    pub bytes: usize,
}

pub struct Finished {
    pub end: End,
    pub output: Vec<u8>,
    pub errors: Vec<u8>,
}

#[derive(Debug)]
pub enum End {
    Exited(ExitStatus),
    /// Flab ended it, because its time was over.
    Time,
    /// Flab ended it, because it printed too much.
    Output,
}

/// Runs a program in `folder` until it ends or meets a limit. Dropping this ends the program.
///
/// Only the program itself is ever ended, through the handle that starting it gave. `heard` gets
/// everything that it has printed until then, each time that there is more.
pub async fn run(
    words: &[String],
    folder: &Path,
    more_variables: &[String],
    limits: &Limits,
    mut heard: impl FnMut(&[u8]),
) -> io::Result<Finished> {
    let mut child = begin(words, folder, more_variables).await?;
    let mut finished = Finished {
        end: End::Time,
        output: Vec::new(),
        errors: Vec::new(),
    };
    finished.end = follow(&mut child, limits, &mut finished, &mut heard).await?;
    if !matches!(finished.end, End::Exited(_)) {
        // It can only fail for a program that has ended by itself meanwhile.
        let _ = child.start_kill();
        child.wait().await?;
    }
    Ok(finished)
}

/// Runs a program that shows its output as it comes, without a limit. Dropping this ends the program.
///
/// If this program is killed, nobody ends the other one. It then ends when it prints again, because
/// nobody can read that.
///
/// `to` has little room. While it's full, nothing is read, so a program that prints faster than
/// somebody can look waits, like in a terminal. Of what it writes as errors only the end is kept.
pub async fn stream(
    words: &[String],
    folder: &Path,
    more_variables: &[String],
    to: Sender<Vec<u8>>,
) -> io::Result<Finished> {
    let mut child = begin(words, folder, more_variables).await?;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let (mut some, mut more) = ([0; 16 * 1024], [0; 16 * 1024]);
    let mut errors = Vec::new();
    // With the last time that there was something to read. What is left after the end can be a lot, and
    // nobody has to take it quickly.
    let mut exited: Option<(ExitStatus, Instant)> = None;
    let status = loop {
        if let Some((status, _)) = exited
            && stdout.is_none()
            && stderr.is_none()
        {
            break status;
        }
        let rest = async {
            match exited {
                Some((status, last)) => {
                    sleep_until(last + REST).await;
                    status
                }
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            // What it printed comes before its end.
            biased;
            count = read(&mut stdout, &mut some), if stdout.is_some() => match count? {
                0 => stdout = None,
                count => {
                    // Without a receiver, this is about to be dropped.
                    let _ = to.send(some[..count].to_vec()).await;
                    exited = exited.map(|(status, _)| (status, Instant::now()));
                }
            },
            count = read(&mut stderr, &mut more), if stderr.is_some() => match count? {
                0 => stderr = None,
                count => {
                    errors.extend_from_slice(&more[..count]);
                    let too_many = errors.len().saturating_sub(LAST_ERRORS);
                    errors.drain(..too_many);
                }
            },
            status = child.wait(), if exited.is_none() => {
                exited = Some((status?, Instant::now()));
            }
            status = rest => break status,
        }
    };
    Ok(Finished {
        end: End::Exited(status),
        output: Vec::new(),
        errors,
    })
}

async fn begin(words: &[String], folder: &Path, more_variables: &[String]) -> io::Result<Child> {
    let (program, arguments) = words.split_first().ok_or(io::ErrorKind::NotFound)?;
    // A path is one in the folder. A name alone is looked up in `PATH`.
    let program = if program.contains('/') {
        folder.join(program).into()
    } else {
        OsString::from(program)
    };
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env_clear()
        .envs(environment(folder, more_variables))
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    start(&mut command).await
}

/// All variables that a program gets which starts in `folder`.
pub(super) fn environment(folder: &Path, more_variables: &[String]) -> Vec<(OsString, OsString)> {
    let mut all: Vec<_> = env::vars_os()
        .filter(|(name, _)| gets(name.to_str(), more_variables))
        .collect();
    all.push(("PWD".into(), folder.into()));
    all.push((IN_TOOL.into(), "yes".into()));
    all
}

fn gets(name: Option<&str>, more: &[String]) -> bool {
    name.is_some_and(|name| {
        USUAL.contains(&name)
            || name.starts_with("LC_")
            || name.starts_with("XDG_")
            || more.iter().any(|one| one == name)
    })
}

/// A script that was just written can't be started while another new process still has it open, which
/// lasts a moment.
async fn start(command: &mut Command) -> io::Result<Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                tries += 1;
                sleep(Duration::from_millis(10)).await;
            }
            started => return started,
        }
    }
}

/// Collects what it prints, up to the limit, and says how it ended or which limit it met.
async fn follow(
    child: &mut Child,
    limits: &Limits,
    into: &mut Finished,
    heard: &mut impl FnMut(&[u8]),
) -> io::Result<End> {
    let deadline = Instant::now() + limits.time;
    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();
    let (mut some, mut more) = ([0; 16 * 1024], [0; 16 * 1024]);
    let mut exited: Option<(ExitStatus, Instant)> = None;
    loop {
        if let Some((status, _)) = exited
            && stdout.is_none()
            && stderr.is_none()
        {
            return Ok(End::Exited(status));
        }
        let until = exited.map_or(deadline, |(_, ended)| ended + REST);
        let room = limits.bytes - into.output.len() - into.errors.len();
        let fits = tokio::select! {
            count = read(&mut stdout, &mut some), if stdout.is_some() => {
                let fits = keep(count?, &some, room, &mut into.output, &mut stdout);
                heard(&into.output);
                fits
            }
            count = read(&mut stderr, &mut more), if stderr.is_some() => {
                keep(count?, &more, room, &mut into.errors, &mut stderr)
            }
            status = child.wait(), if exited.is_none() => {
                exited = Some((status?, Instant::now()));
                true
            }
            () = sleep_until(until) => {
                return Ok(exited.map_or(End::Time, |(status, _)| End::Exited(status)));
            }
        };
        if !fits {
            return Ok(End::Output);
        }
    }
}

async fn read(from: &mut Option<impl AsyncRead + Unpin>, into: &mut [u8]) -> io::Result<usize> {
    match from {
        Some(from) => from.read(into).await,
        None => Ok(0),
    }
}

/// Adds what was read, as far as there is room. Returns whether all of it fitted.
fn keep<T>(
    count: usize,
    read: &[u8],
    room: usize,
    into: &mut Vec<u8>,
    from: &mut Option<T>,
) -> bool {
    if count == 0 {
        *from = None;
    }
    into.extend_from_slice(&read[..count.min(room)]);
    count <= room
}
