//! The programs that an extension names, started for it. They can do whatever the person can, so
//! whoever builds a [`crate::Job`] with them has to have asked the person.
//!
//! There is no shell: a program gets its arguments as a list. Only the process that was started is
//! ever ended, through the handle that starting it gave.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::time::{sleep, timeout};

use crate::contract::{Failed, Ran, Reason, Run, cut};

/// How long to wait for the rest of the output after a program has ended. What it left in the
/// background can hold the output open for ever.
const REST: Duration = Duration::from_millis(300);
const MOST_ARGUMENTS: usize = 1_000;
/// All arguments together, in bytes.
const LONGEST_ARGUMENTS: usize = 100_000;
/// Of what a program writes as errors.
const LAST_ERRORS: usize = 16 * 1024;

/// The programs that one extension may start, and how.
#[derive(Clone, Debug, Default)]
pub struct Programs {
    /// Where each one is, by the name that the file of the extension gives it.
    pub found: BTreeMap<String, PathBuf>,
    /// Where they start: the folder with the files of the extension.
    pub folder: PathBuf,
    /// All of their environment.
    pub environment: Vec<(OsString, OsString)>,
}

impl Programs {
    /// Runs one until it ends, and gives at most `largest` bytes of what it wrote. Dropping this
    /// ends it.
    pub(crate) async fn run(&self, ask: &Run, largest: usize) -> Result<Ran, Failed> {
        let name = cut(&ask.program, 100);
        let Some(program) = self.found.get(&ask.program) else {
            let message = format!(
                "“{name}” isn’t a program that the extension names. Its file has to say `runs`."
            );
            return Err(Failed::new(Reason::Refused, message));
        };
        let length: usize = ask.args.iter().map(String::len).sum();
        if ask.args.len() > MOST_ARGUMENTS
            || length > LONGEST_ARGUMENTS
            || ask.args.iter().any(|arg| arg.contains('\0'))
        {
            return Err(Failed::new(
                Reason::Refused,
                "These arguments are too many, too long, or have a character that no program can \
                 get.",
            ));
        }
        let mut command = Command::new(program);
        command
            .args(&ask.args)
            .env_clear()
            .envs(self.environment.iter().map(|(name, value)| (name, value)))
            .current_dir(&self.folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let cant = |error: io::Error| {
            let message = format!("“{name}” can’t be started: {error}.");
            Failed::new(Reason::Refused, message)
        };
        let mut child = start(&mut command).await.map_err(cant)?;
        finish(&mut child, largest).await.map_err(|why| match why {
            Why::TooMuch => {
                let most = largest / 1_000_000;
                let message = format!("“{name}” wrote more than {most} MB.");
                Failed::new(Reason::Large, message)
            }
            Why::Io(error) => cant(error),
        })
    }
}

/// A script that was just written can't be started while another new process still has it open,
/// which lasts a moment.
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

enum Why {
    TooMuch,
    Io(io::Error),
}

async fn finish(child: &mut Child, largest: usize) -> Result<Ran, Why> {
    let (mut stdout, mut stderr) = (child.stdout.take(), child.stderr.take());
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    let mut status = None;
    loop {
        if status.is_some() && stdout.is_none() && stderr.is_none() {
            break;
        }
        let (mut some, mut more) = ([0; 16 * 1024], [0; 4 * 1024]);
        let rest = async {
            match status {
                Some(_) => sleep(REST).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            // What it wrote comes before its end.
            biased;
            count = read(&mut stdout, &mut some), if stdout.is_some() => {
                match count.map_err(Why::Io)? {
                    0 => stdout = None,
                    count if output.len() + count > largest => {
                        // It can only fail for a program that has ended by itself meanwhile.
                        let _ = child.start_kill();
                        let _ = timeout(REST, child.wait()).await;
                        return Err(Why::TooMuch);
                    }
                    count => output.extend_from_slice(&some[..count]),
                }
            }
            count = read(&mut stderr, &mut more), if stderr.is_some() => {
                match count.map_err(Why::Io)? {
                    0 => stderr = None,
                    count => {
                        errors.extend_from_slice(&more[..count]);
                        let too_many = errors.len().saturating_sub(LAST_ERRORS);
                        errors.drain(..too_many);
                    }
                }
            }
            ended = child.wait(), if status.is_none() => status = Some(ended.map_err(Why::Io)?),
            () = rest => break,
        }
    }
    Ok(Ran {
        code: status.and_then(|status| status.code()),
        output,
        errors,
    })
}

async fn read(from: &mut Option<impl AsyncRead + Unpin>, into: &mut [u8]) -> io::Result<usize> {
    match from {
        Some(from) => from.read(into).await,
        None => Ok(0),
    }
}
