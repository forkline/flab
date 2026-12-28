//! The Flab that the window shows: one that runs already, or one of the app's own.

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use flab_local::app::{CACHE, Place};
use flab_local::serving;

use crate::log::Log;

const USUAL_PORT: u16 = 7373;
/// A first start makes the data folder and builds the tools of the Flab repository.
const TO_START: Duration = Duration::from_secs(30);
/// Flab ends within a moment once its stdin is closed.
const TO_END: Duration = Duration::from_secs(10);

/// The program `flab` and the data folder that it works on.
#[derive(Clone)]
pub struct Flab {
    pub program: PathBuf,
    pub data: PathBuf,
    pub place: Place,
    pub log: Log,
    /// See [`Self::for_others`].
    pub cache: Option<OsString>,
}

/// A Flab that this app started. It ends when its stdin closes, also if the app crashes.
pub struct Own {
    child: Child,
    stdin: Option<ChildStdin>,
    /// It could still print something.
    _stdout: BufReader<ChildStdout>,
    complaints: JoinHandle<String>,
}

pub struct Server {
    pub port: u16,
    /// Missing if somebody else started it. Then the app never stops it.
    pub own: Option<Own>,
}

impl Flab {
    /// A program that isn't part of the window. It gets the cache folder of the user, not the one that
    /// a tool could write into.
    pub fn for_others(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = Command::new(program);
        match &self.cache {
            Some(cache) => command.env(CACHE, cache),
            None => command.env_remove(CACHE),
        };
        command
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = self.for_others(&self.program);
        command.args(args).env("FLAB_DATA_DIR", &self.data);
        command.stdin(Stdio::null()).stderr(Stdio::null());
        command
    }

    /// The Flab that serves this data folder, or a new one.
    pub fn find_or_start(&self, port: Option<u16>) -> Result<Server, String> {
        let running = || {
            let ports = serving::ports(&self.data).map_err(|error| error.to_string())?;
            let ours = match port {
                Some(port) => ports.contains(&port).then_some(port),
                None => ports.first().copied(),
            };
            Ok::<_, String>(ours.map(|port| Server { port, own: None }))
        };
        if let Some(server) = running()? {
            return Ok(server);
        }
        match self.start(port) {
            Ok(server) => Ok(server),
            // Somebody may have been faster.
            Err(why) => running()?.ok_or(why),
        }
    }

    /// Without a port, it is the one of the last time or the usual one, or else the next free one.
    pub fn start(&self, port: Option<u16>) -> Result<Server, String> {
        let wanted = port.or_else(|| self.place.port()).unwrap_or(USUAL_PORT);
        let wanted = format!("--port={wanted}");
        let mut args = vec!["serve", "--until-stdin-closes", "--json", &wanted];
        if port.is_none() {
            args.push("--or-next-port");
        }
        let (writer, complaints) = self.log.pipe().map_err(|error| error.to_string())?;
        let mut command = self.command(&args);
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let child = command.stderr(writer).spawn();
        // It holds an end of the pipe too.
        drop(command);
        let mut child = child.map_err(|error| format!("{}: {error}", self.program.display()))?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        let mut stdout = BufReader::new(stdout.ok_or("Flab has no output")?);
        let (sender, said) = mpsc::channel();
        let reading = thread::spawn(move || {
            let mut line = String::new();
            let read = Read::take(&mut stdout, 64 * 1024).read_line(&mut line);
            let _ = sender.send(());
            read.map(|_| (line, stdout))
        });
        if said.recv_timeout(TO_START).is_err() {
            // The thread has its output, and reads to its end once it is gone.
            child.kill().and_then(|()| child.wait()).ok();
            return Err("Flab didn't start in time".to_owned());
        }
        let (line, stdout) = match reading.join() {
            Ok(Ok(read)) => read,
            _ => return Err("Flab's output can't be read".to_owned()),
        };
        let about: Option<serde_json::Value> = serde_json::from_str(&line).ok();
        let url = about.and_then(|about| tauri::Url::parse(about["url"].as_str()?).ok());
        let own = Own {
            child,
            stdin,
            _stdout: stdout,
            complaints,
        };
        let Some(port) = url.and_then(|url| url.port_or_known_default()) else {
            return Err(own.stop());
        };
        // Only a help for the next time.
        let _ = self.place.keep_port(port);
        Ok(Server {
            port,
            own: Some(own),
        })
    }

    /// The code of a new link, which signs in one page. `flab` makes it only for a port that Flab
    /// really is on. It comes through a pipe, so nobody else can see it.
    pub fn code(&self, port: u16) -> Result<String, String> {
        let port = format!("--port={port}");
        let mut command = self.command(&["open", "--no-browser", "--json", &port]);
        let output = command.stderr(Stdio::piped()).output();
        let output = output.map_err(|error| error.to_string())?;
        let link: Option<serde_json::Value> = serde_json::from_slice(&output.stdout).ok();
        let code = link.as_ref().and_then(|link| {
            let (_, code) = link["url"].as_str()?.split_once("#sign-in=")?;
            Some(code.to_owned())
        });
        code.ok_or_else(|| {
            let why = String::from_utf8_lossy(&output.stderr);
            why.trim().trim_start_matches("Error: ").to_owned()
        })
    }

    /// Whether to ask about the end of the day before Flab stops. Not if nobody can tell.
    pub fn end_of_day_is_due(&self) -> bool {
        let output = self.command(&["leaving"]).output();
        let about = output
            .ok()
            .and_then(|output| serde_json::from_slice::<serde_json::Value>(&output.stdout).ok());
        about.is_some_and(|about| about["end_of_day_is_due"] == true)
    }

    /// Runs the end of the day and waits until it is over, or until `stops`. Its conversation goes on
    /// then.
    pub fn run_end_of_day(&self, stops: &AtomicBool) -> Result<(), String> {
        let (writer, complaints) = self.log.pipe().map_err(|error| error.to_string())?;
        let mut command = self.command(&["eod"]);
        let child = command.stdout(Stdio::null()).stderr(writer).spawn();
        drop(command);
        let mut child = child.map_err(|error| error.to_string())?;
        let ended = loop {
            if let Some(ended) = child.try_wait().map_err(|error| error.to_string())? {
                break ended;
            }
            if stops.load(Ordering::Relaxed) {
                child.kill().and_then(|()| child.wait()).ok();
                return Err("it was left".to_owned());
            }
            thread::sleep(Duration::from_millis(50));
        };
        if ended.success() {
            return Ok(());
        }
        let last = complaints.join().unwrap_or_default();
        Err(last.trim_start_matches("Error: ").to_owned())
    }
}

impl Own {
    /// Ends it, and gives back the last thing that it complained about.
    pub fn stop(mut self) -> String {
        drop(self.stdin.take());
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) && start.elapsed() < TO_END {
            thread::sleep(Duration::from_millis(10));
        }
        if matches!(self.child.try_wait(), Ok(None)) {
            // Only this child, through the handle from starting it.
            self.child.kill().and_then(|()| self.child.wait()).ok();
        }
        // Something that it started can still hold the other end.
        let start = Instant::now();
        while !self.complaints.is_finished() && start.elapsed() < Duration::from_secs(1) {
            thread::sleep(Duration::from_millis(10));
        }
        if !self.complaints.is_finished() {
            return "Flab ended".to_owned();
        }
        let last = self.complaints.join().unwrap_or_default();
        match last.trim_start_matches("Error: ") {
            "" => "Flab ended".to_owned(),
            last => last.to_owned(),
        }
    }
}
