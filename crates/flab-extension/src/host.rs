//! Flab's side of an extension: starts its process, answers what it asks, and ends it at a limit.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hyper::Method;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::sync::{Mutex as AsyncMutex, Semaphore, oneshot};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until};
use url::Url;

use crate::clean::clean;
use crate::contract::{
    self, CODE, Cause, Ended, Failed, First, LONGEST_FROM_FLAB, LONGEST_KEPT, LONGEST_LINE, Load,
    Question, RESERVED, Reason, Said, Told, VERSION, cut, line_of, name_of,
};
use crate::network::Network;
use crate::process::{Lines, Next, hear};
use crate::reach::Reach;
use crate::recorded::Recorded;
use crate::run::Programs;
use crate::sandbox::PROCESS_MEMORY;
use crate::secret::{Secret, hide_all, hide_text};
use crate::settings::Settings;
use crate::source_map::SourceMap;
use crate::web::{Sent, Web, Write};

/// So many questions are worked on at the same time. The others wait for their turn.
const AT_ONCE: usize = 4;
/// So many can be open, with those that wait.
const MOST_OPEN: usize = 1_000;
/// How long to wait for the rest of the output after the process has ended. What it left in the
/// background can hold the output open for ever.
const REST: Duration = Duration::from_millis(300);
/// What Flab's own process is told after its other words if the code is WebAssembly.
pub const WASM: &str = "wasm";
/// The name of the one module in Flab's own process.
pub const MAIN: &str = "main.js";
/// In bytes. With all of its packages, one in ten connectors that we built was over 2 MB.
const LONGEST_CODE: usize = 16_000_000;
/// What is handed on instead of a line that has a name twice. It isn't JSON, so it's counted as one that
/// can't be read.
const TWICE: &[u8] = b"a line with a name twice";
/// Of a message from a stranger.
const LONGEST_MESSAGE: usize = 1_000;
/// Of what a mistake says about where it was. The code can write that itself.
const LONGEST_STACK: usize = 10_000;
const MOST_PLACES: usize = 20;
/// In bytes. A larger map isn't read.
const LONGEST_MAP: usize = 40_000_000;
/// Flab's own process ends itself a minute later, also if Flab isn't there any more.
pub const LONGEST_TIME: Duration = Duration::from_secs(600);

const TELL_AUTHOR: &str = "This is a mistake in the extension. Tell its author.";

/// Runs extensions, each in a process of its own.
#[derive(Clone, Debug)]
pub struct Host {
    /// Starts a process that calls [`crate::run_here`].
    sandbox: Vec<OsString>,
    network: Network,
    /// Instead of the network and of programs.
    recorded: Option<Arc<dyn Recorded>>,
}

/// One question to an extension.
#[derive(Clone, Debug)]
pub struct Job {
    pub code: Code,
    /// The kind of thing that is asked for, such as `flab/ticket`.
    pub give: String,
    /// The extension gets them, without those that a [`Secret`] is for.
    pub settings: Settings,
    pub reach: Reach,
    pub secrets: Vec<Secret>,
    /// Its file says that it changes things. Else it can only read.
    pub changes: bool,
    /// The programs that its file names, and that a person allowed it to start.
    pub programs: Programs,
    pub limits: Limits,
    /// What it asked Flab to keep the last time.
    pub kept: Option<String>,
    /// A person pressed a button. Then this is all that the run is for, and `give` and `changes`
    /// don't count.
    pub change: Option<Change>,
    /// Only about the one thing with this id: what was said and done there, as `talk` and `entry`
    /// lines instead of the things of the kind.
    pub about: Option<String>,
    /// Ids that are looked for, besides what the extension finds by itself.
    pub find: Vec<String>,
}

/// What a person changes with one press. The core makes it, from the file of the extension and from
/// what the person saw and wrote.
#[derive(Clone, Debug)]
pub struct Change {
    /// What the extension is told in its first line.
    pub told: serde_json::Value,
    /// The one request. The extension can only have it sent, once.
    pub method: String,
    /// One of the servers that the extension names, without a path.
    pub server: String,
    /// Already encoded, from the first `/`.
    pub path: String,
    pub body: Option<serde_json::Value>,
}

impl Change {
    fn request(&self, reach: &Reach) -> Result<Write, Trouble> {
        let cant = || {
            Trouble::refused(
                format!(
                    "“{} {}” can’t be sent.",
                    cut(&self.method, 20),
                    cut(&self.path, 200)
                ),
                TELL_AUTHOR,
            )
        };
        let url = Url::parse(&self.server).ok().filter(|url| reach.has(url));
        let mut url = url.ok_or_else(cant)?;
        url.set_path(&self.path);
        url.set_query(None);
        url.set_fragment(None);
        // A path that means another one, such as with `..` in it, isn't the one that was shown.
        if url.path() != self.path {
            return Err(cant());
        }
        let method = Method::from_bytes(self.method.as_bytes()).ok();
        let changes = [Method::POST, Method::PUT, Method::PATCH, Method::DELETE];
        let method = method.filter(|method| changes.contains(method));
        let body = self.body.as_ref().map(|body| body.to_string().into());
        Ok(Write {
            method: method.ok_or_else(cant)?,
            url,
            body: body.unwrap_or_default(),
        })
    }
}

#[derive(Clone, Debug)]
pub enum Code {
    /// Runs in Flab's own process, which is locked: it has no files, no network and no environment.
    TypeScript {
        /// The module that was built from it, in JavaScript.
        code: String,
        /// Where each part of it comes from, as JSON.
        map: Option<Vec<u8>>,
    },
    /// A component, as its `.wasm` file has it. It runs in Flab's own process too, which compiles it
    /// after it is locked.
    WebAssembly(Vec<u8>),
    /// Can do whatever you can, so a person has to have allowed it.
    Program(Program),
}

#[derive(Clone, Debug)]
pub struct Program {
    /// The program, and what it gets.
    pub words: Vec<String>,
    pub folder: PathBuf,
    /// All of its environment.
    pub environment: Vec<(OsString, OsString)>,
    /// The version of the contract that its file names. Without one it only prints lines, and its
    /// input is empty.
    pub contract: Option<u64>,
}

/// What an extension has to get by with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// For all of it. What isn't a program gets at most ten minutes.
    pub time: Duration,
    /// Without a pause. Not for a program.
    pub busy: Duration,
    /// In bytes, for the code and its data. Not for a program.
    pub memory: usize,
    /// In bytes, for everything that it writes.
    pub output: usize,
    /// Without its questions.
    pub lines: usize,
    /// In bytes, for one answer of a server.
    pub answer: usize,
    /// For one request, with its redirects.
    pub request: Duration,
    /// How many requests, also those for redirects.
    pub requests: usize,
    /// How many programs it starts.
    pub runs: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(30),
            busy: Duration::from_secs(5),
            memory: 128 << 20,
            output: 16_000_000,
            lines: 10_000,
            answer: 16_000_000,
            request: Duration::from_secs(30),
            requests: 2_000,
            runs: 100,
        }
    }
}

/// How it went. The lines that it gave were handed over as they came.
#[derive(Debug)]
pub struct Finished {
    pub end: Result<(), Trouble>,
    /// A server said that it was asked too often, and wants to be left alone this long.
    pub wait: Option<Duration>,
    /// How far the clock of a server was ahead of this one, from the `Date` of its last answer.
    pub clock: Option<jiff::SignedDuration>,
    /// What it wants back the next time. Only of one that gave all there is.
    pub keep: Option<String>,
    /// What became of the request of a [`Change`], whatever the extension says about it.
    pub sent: Sent,
    /// The end of what it wrote for its author. The words are those of a stranger, but nothing in them
    /// can do anything to a terminal or a page.
    pub log: String,
}

/// Why it isn't all there, for a person. A part can be the words of a stranger, but nothing in them can
/// do anything to a terminal or a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub why: Why,
    pub problem: String,
    pub todo: String,
    pub place: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The words of the extension itself.
    Said,
    /// The extension has a mistake.
    Mistake,
    /// It met one of the [`Limits`].
    Limit,
    /// It isn't allowed, or something of the connection can't be used.
    Refused,
    /// Flab couldn't run it.
    Flab,
}

/// A line of the source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: usize,
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.problem, self.todo)
    }
}

impl std::error::Error for Trouble {}

impl Trouble {
    fn new(why: Why, problem: impl Into<String>, todo: impl Into<String>) -> Self {
        Self {
            why,
            problem: clean(&problem.into(), false),
            todo: clean(&todo.into(), false),
            place: None,
        }
    }

    pub(crate) fn refused(problem: impl Into<String>, todo: impl Into<String>) -> Self {
        Self::new(Why::Refused, problem, todo)
    }

    fn mistake(problem: impl Into<String>) -> Self {
        Self::new(Why::Mistake, problem, TELL_AUTHOR)
    }

    fn flab(problem: impl Into<String>) -> Self {
        Self::new(
            Why::Flab,
            problem,
            "Look again. If it stays like this, tell us.",
        )
    }
}

impl Code {
    /// Whether it runs in Flab's own process.
    fn is_locked_in(&self) -> bool {
        !matches!(self, Self::Program(_))
    }
}

impl Job {
    fn time(&self) -> Duration {
        if self.code.is_locked_in() {
            self.limits.time.min(LONGEST_TIME)
        } else {
            self.limits.time
        }
    }
}

impl Host {
    /// `sandbox` are the words that start a process which calls [`crate::run_here`]. With one more,
    /// [`WASM`], it has to call [`crate::run_wasm_here`].
    pub fn new(sandbox: Vec<OsString>) -> Self {
        Self {
            sandbox,
            network: Network::default(),
            recorded: None,
        }
    }

    /// Another network than the real one.
    #[doc(hidden)]
    pub fn with_network(self, network: Network) -> Self {
        Self { network, ..self }
    }

    /// Answers every question from what was written down, so nothing leaves this computer and no
    /// program starts.
    pub fn with_recorded(self, recorded: Arc<dyn Recorded>) -> Self {
        Self {
            recorded: Some(recorded),
            ..self
        }
    }

    /// Asks an extension, and hands over each line that it gives, as it comes and without its end.
    /// The lines come from a stranger: they can be anything, also no JSON. But if it's one that speaks
    /// the contract, no line of JSON has a name on top twice.
    ///
    /// Dropping this ends the process and its requests. Only the process itself is ever ended,
    /// through the handle that starting it gave.
    pub async fn ask(&self, job: &Job, heard: impl FnMut(&[u8])) -> Finished {
        self.talk(job, false, heard).await
    }

    /// Compiles a component in Flab's own process, locked as when it runs, and runs nothing of it.
    /// The error says why it can't run.
    pub async fn compile(&self, component: Vec<u8>) -> Result<(), Trouble> {
        let job = Job {
            code: Code::WebAssembly(component),
            give: "flab/ticket".to_owned(),
            settings: Settings::default(),
            reach: Reach::default(),
            secrets: Vec::new(),
            changes: false,
            programs: Programs::default(),
            limits: Limits::default(),
            kept: None,
            change: None,
            about: None,
            find: Vec::new(),
        };
        self.talk(&job, true, |_| ()).await.end
    }

    async fn talk(&self, job: &Job, only_compile: bool, heard: impl FnMut(&[u8])) -> Finished {
        let mut talk = match self.begin(job, only_compile) {
            Ok(talk) => talk,
            Err(trouble) => {
                return Finished {
                    end: Err(trouble),
                    wait: None,
                    clock: None,
                    keep: None,
                    sent: Sent::No,
                    log: String::new(),
                };
            }
        };
        let stopped = talk.go_on(heard).await;
        let status = match stopped {
            Ok(status) => Ok(status),
            Err(trouble) => {
                // It can only fail for a process that has ended by itself meanwhile.
                let _ = talk.child.start_kill();
                let _ = talk.child.wait().await;
                Err(trouble)
            }
        };
        let log = hide_text(&job.secrets, &String::from_utf8_lossy(&talk.errors));
        let end = status.and_then(|status| talk.judge(status, &log));
        let hidden = |text: String| cut(&hide_text(&job.secrets, &text), LONGEST_MESSAGE);
        let end = end.map_err(|trouble| Trouble {
            problem: hidden(trouble.problem),
            todo: hidden(trouble.todo),
            ..trouble
        });
        Finished {
            keep: talk.keep.take().filter(|_| end.is_ok()),
            end,
            wait: talk.web.wait(),
            clock: talk.web.clock(),
            sent: *(talk.web.sent_how.lock()).unwrap_or_else(PoisonError::into_inner),
            log: clean(&log, true),
        }
    }

    fn begin<'a>(&self, job: &'a Job, only_compile: bool) -> Result<Talk<'a>, Trouble> {
        if RESERVED.contains(&name_of(&job.give)) {
            let problem = format!("No extension can give `{}`.", job.give);
            return Err(Trouble::refused(problem, "A kind needs another name."));
        }
        for (at, secret) in job.secrets.iter().enumerate() {
            let same = |other: &Secret| other.overlaps(secret);
            if job.secrets[..at].iter().any(same) {
                return Err(Trouble::refused(
                    "Two tokens would be in the same header for the same server.",
                    TELL_AUTHOR,
                ));
            }
        }
        let sent = job.secrets.iter().filter(|secret| secret.is_sent());
        let secrets: Vec<_> = sent.map(Secret::name).collect();
        let change = job.change.as_ref();
        let write = change
            .map(|change| change.request(&job.reach))
            .transpose()?;
        let first = First {
            flab: VERSION,
            give: change.is_none().then_some(&*job.give),
            change: change.map(|change| &change.told),
            about: change.is_none().then_some(job.about.as_deref()).flatten(),
            find: if change.is_none() { &job.find } else { &[] },
            settings: job.settings.without(&secrets),
            secrets,
            kept: job.kept.as_deref(),
            limits: Told {
                seconds: job.time().as_secs(),
                megabytes: job.limits.output / 1_000_000,
                lines: job.limits.lines,
                line: LONGEST_LINE,
                at_once: AT_ONCE,
            },
        };
        let mut first = line_of(&first);
        if first.len() > LONGEST_FROM_FLAB {
            return Err(Trouble::refused(
                "The settings of the connection are too long.",
                "Write less into the connection.",
            ));
        }
        let (mut command, reads) = match &job.code {
            Code::TypeScript { code, .. } => {
                first = with_code(code.len(), || code.clone(), &job.limits, false, first)?;
                (self.own_process()?, true)
            }
            Code::WebAssembly(component) => {
                let packed = || BASE64.encode(component);
                first = with_code(component.len(), packed, &job.limits, only_compile, first)?;
                let mut command = self.own_process()?;
                command.arg(WASM);
                (command, true)
            }
            Code::Program(program) => {
                if let Some(version) = program.contract.filter(|version| *version != VERSION) {
                    return Err(Trouble::refused(
                        format!(
                            "This extension speaks version {version} of Flab’s contract, and this Flab only version {VERSION}."
                        ),
                        "Update Flab, or use an older version of the extension.",
                    ));
                }
                (program.command()?, program.contract.is_some())
            }
        };
        let input = if reads { Stdio::piped() } else { Stdio::null() };
        let child = command
            .stdin(input)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let mut child = child.map_err(|error| {
            let program = command.as_std().get_program().display().to_string();
            Trouble::new(
                Why::Flab,
                format!("“{program}” can’t be started: {error}."),
                "Look whether it is installed.",
            )
        })?;
        let input = child.stdin.take().map(|stdin| Input {
            stdin: Arc::new(AsyncMutex::new(stdin)),
            open: Arc::default(),
        });
        let mut work = JoinSet::new();
        // Flab's own process first has to say that it's locked.
        let is_flab = job.code.is_locked_in();
        let (locked, is_locked) = oneshot::channel();
        let locked = is_flab.then_some(locked);
        if let Some(input) = &input {
            // It is there before any answer, because this one waits for its turn first.
            let mut stdin = input.stdin.clone().try_lock_owned().ok();
            work.spawn(async move {
                if is_flab && is_locked.await.is_err() {
                    return;
                }
                if let Some(stdin) = &mut stdin {
                    // One that ended already says why by itself.
                    let _ = stdin.write_all(&first).await;
                }
            });
        }
        let stdout = child.stdout.take();
        Ok(Talk {
            job,
            lines: stdout.map(|stdout| Lines::new(stdout, job.limits.output, LONGEST_LINE)),
            stderr: child.stderr.take(),
            child,
            errors: Vec::new(),
            input,
            work,
            web: Arc::new(Web {
                network: self.network.clone(),
                recorded: self.recorded.clone(),
                reach: job.reach.clone(),
                secrets: job.secrets.clone(),
                changes: job.changes && job.change.is_none(),
                write,
                was_sent: false.into(),
                sent_how: Mutex::default(),
                longest: job.limits.request,
                largest: job.limits.answer,
                sent: 0.into(),
                wait_seconds: 0.into(),
                clock: Mutex::default(),
                open: crate::web::Connections::default(),
            }),
            room: Arc::new(Semaphore::new(AT_ONCE)),
            given: 0,
            ran: 0,
            locked,
            said: None,
            ended: None,
            keep: None,
        })
    }

    fn own_process(&self) -> Result<Command, Trouble> {
        let (program, args) = self
            .sandbox
            .split_first()
            .ok_or_else(|| Trouble::flab("Flab doesn’t know how to start its own process."))?;
        let mut command = Command::new(program);
        // Nothing about this computer or its user is needed, so nothing is passed on. The time zone
        // has to be the one of Flab, or dates without a zone would be wrong.
        command.args(args).env_clear().current_dir("/");
        if let Some(zone) = std::env::var_os("TZ") {
            command.env("TZ", zone);
        }
        Ok(command)
    }
}

/// The lines that Flab's own process gets: the code, and then the first line of the contract.
fn with_code(
    length: usize,
    code: impl FnOnce() -> String,
    limits: &Limits,
    only_compile: bool,
    mut first: Vec<u8>,
) -> Result<Vec<u8>, Trouble> {
    if length > LONGEST_CODE {
        return Err(Trouble::new(
            Why::Limit,
            format!(
                "The code of the extension is larger than {} MB, so Flab didn’t run it.",
                LONGEST_CODE / 1_000_000
            ),
            TELL_AUTHOR,
        ));
    }
    let load = Load {
        code: code(),
        busy_ms: u64::try_from(limits.busy.as_millis()).unwrap_or(u64::MAX),
        memory: limits.memory,
        only_compile,
    };
    let mut lines = line_of(&BTreeMap::from([(CODE, load)]));
    lines.append(&mut first);
    Ok(lines)
}

impl Program {
    fn command(&self) -> Result<Command, Trouble> {
        let (program, args) = self
            .words
            .split_first()
            .ok_or_else(|| Trouble::mistake("The extension names no program."))?;
        // A path is one in the folder. A name alone is looked up in `PATH`.
        let program = if program.contains('/') {
            self.folder.join(program).into()
        } else {
            OsString::from(program)
        };
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .envs(self.environment.iter().map(|(name, value)| (name, value)))
            .current_dir(&self.folder);
        Ok(command)
    }
}

/// An extension that runs.
struct Talk<'a> {
    job: &'a Job,
    child: Child,
    lines: Option<Lines<ChildStdout>>,
    stderr: Option<ChildStderr>,
    errors: Vec<u8>,
    /// Nothing for a program that doesn't read.
    input: Option<Input>,
    /// What is written to it. All of it ends with this.
    work: JoinSet<()>,
    web: Arc<Web>,
    room: Arc<Semaphore>,
    /// Lines that aren't questions.
    given: usize,
    /// Programs that it asked to start.
    ran: usize,
    /// While Flab's own process hasn't said that it's locked.
    locked: Option<oneshot::Sender<()>>,
    /// The problem in its own words, and what to do.
    said: Option<(String, String)>,
    ended: Option<Ended>,
    keep: Option<String>,
}

#[derive(Clone)]
struct Input {
    stdin: Arc<AsyncMutex<ChildStdin>>,
    /// Questions without an answer.
    open: Arc<Mutex<HashSet<u64>>>,
}

impl Input {
    fn with_open<T>(&self, change: impl FnOnce(&mut HashSet<u64>) -> T) -> T {
        change(&mut self.open.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Talk<'_> {
    /// Until the process has ended by itself. A trouble is a reason to end it.
    async fn go_on(&mut self, mut heard: impl FnMut(&[u8])) -> Result<ExitStatus, Trouble> {
        let deadline = Instant::now() + self.job.time();
        let mut exited: Option<(ExitStatus, Instant)> = None;
        loop {
            let until = match exited {
                Some((status, _)) if self.lines.is_none() && self.stderr.is_none() => {
                    return Ok(status);
                }
                Some((_, ended)) => ended + REST,
                None => deadline,
            };
            // Here too, because one that never stops writing would always be heard first.
            if Instant::now() >= until {
                return exited.map_or_else(|| Err(self.too_late()), |(status, _)| Ok(status));
            }
            tokio::select! {
                // What it wrote comes before its end.
                biased;
                next = next(&mut self.lines), if self.lines.is_some() => match next {
                    Ok(Next::Line(line)) => self.hear(&line, &mut heard)?,
                    Ok(Next::TooMuch) => return Err(self.too_much()),
                    Ok(Next::TooLong) => return Err(self.too_long()),
                    Ok(Next::End) | Err(_) => self.lines = None,
                },
                more = more(&mut self.stderr, &mut self.errors), if self.stderr.is_some() => {
                    if !more {
                        self.stderr = None;
                    }
                }
                Some(_) = self.work.join_next(), if !self.work.is_empty() => {
                    self.check_requests()?;
                }
                status = self.child.wait(), if exited.is_none() => {
                    let status = status.map_err(|error| Trouble::flab(error.to_string()))?;
                    exited = Some((status, Instant::now()));
                }
                () = sleep_until(until) => {}
            }
        }
    }

    fn hear(&mut self, mut line: &[u8], heard: &mut impl FnMut(&[u8])) -> Result<(), Trouble> {
        let is_flab = self.job.code.is_locked_in();
        if let Some(locked) = self.locked.take() {
            return match contract::read(line, is_flab, false) {
                Said::Locked => {
                    // One that ended already says why by itself.
                    let _ = locked.send(());
                    Ok(())
                }
                Said::Ended(ended) if ended.why == Cause::Unlocked => Err(Trouble::new(
                    Why::Flab,
                    format!(
                        "Flab can’t lock the process of the extension, so it didn’t run it: {}.",
                        ended.message
                    ),
                    "This works on Linux, with x86-64 or arm64. In a container, seccomp has to be allowed.",
                )),
                _ => Err(Trouble::flab(
                    "The process of the extension didn’t say that it’s locked, so Flab didn’t run it.",
                )),
            };
        }
        // One that only prints is read as it always was.
        let only_prints = self.input.is_none();
        match (
            contract::read(line, is_flab, only_prints),
            self.input.clone(),
        ) {
            (Said::Ask { id, question }, Some(input)) => return self.answer(id, question, input),
            (Said::Broken(why), Some(_)) => {
                let problem =
                    format!("The extension asked something that can’t be answered. {why}");
                return Err(Trouble::mistake(problem));
            }
            // Whoever got out of the engine can write these too. So they never come with words that
            // would be Flab's.
            (Said::Locked, _) => return Err(Self::nonsense()),
            (Said::Ended(ended), _) if ended.why == Cause::Unlocked => {
                return Err(Self::nonsense());
            }
            (Said::Ended(ended), _) => {
                self.ended.get_or_insert(ended);
                return Ok(());
            }
            (Said::Problem { problem, todo }, _) => self.said = Some((problem, todo)),
            // The next reader would take one of the two, and nobody would know.
            (Said::Unclear, _) => line = TWICE,
            // One that doesn't read can't wait for an answer.
            (Said::Other | Said::Ask { .. } | Said::Broken(_), _) => {}
        }
        self.given += 1;
        if self.given > self.job.limits.lines {
            return Err(self.too_much());
        }
        // Also if a server hands out the token in a way that the extension could turn around.
        heard(&hide_all(&self.job.secrets, line));
        Ok(())
    }

    fn nonsense() -> Trouble {
        Trouble::mistake(
            "The process of the extension wrote something that only Flab could, so Flab stopped it.",
        )
    }

    fn answer(
        &mut self,
        id: u64,
        question: Result<Question, Failed>,
        input: Input,
    ) -> Result<(), Trouble> {
        let (is_new, open) = input.with_open(|open| (open.insert(id), open.len()));
        if !is_new {
            return Err(Trouble::mistake(format!(
                "The extension asked something that can’t be answered. The question {id} is still open."
            )));
        }
        if open > MOST_OPEN {
            return Err(Trouble::new(
                Why::Limit,
                format!(
                    "The extension asked more than {MOST_OPEN} things at once, so Flab stopped it."
                ),
                TELL_AUTHOR,
            ));
        }
        let most = self.job.limits.runs;
        if matches!(question, Ok(Question::Run(_))) {
            self.ran += 1;
            if self.ran > most {
                return Err(Trouble::new(
                    Why::Limit,
                    format!("The extension started more than {most} programs, so Flab stopped it."),
                    TELL_AUTHOR,
                ));
            }
        }
        // Here, so that the last of several counts.
        let question = match question {
            Ok(Question::Keep(keep)) if keep.text.len() > LONGEST_KEPT => Err(Failed::new(
                Reason::Large,
                "The text is too long for Flab to keep.",
            )),
            question => question,
        };
        if let Ok(Question::Keep(keep)) = &question {
            self.keep = Some(keep.text.clone());
        }
        let (web, room) = (self.web.clone(), self.room.clone());
        let (programs, largest) = (self.job.programs.clone(), self.job.limits.answer);
        let secrets = self.job.secrets.clone();
        self.work.spawn(async move {
            // Until the answer is written, so that answers don't pile up in Flab.
            let _room = room.acquire_owned().await;
            let mut line = match &question {
                Ok(Question::Fetch(fetch)) => contract::answer(id, &web.fetch(fetch).await),
                Ok(Question::Run(run)) => {
                    let ran = match &web.recorded {
                        Some(recorded) if programs.found.contains_key(&run.program) => {
                            recorded.run(run)
                        }
                        _ => programs.run(run, largest).await,
                    };
                    // What a program wrote is treated like what a server said.
                    let ran = ran.map(|mut ran| {
                        ran.output = hide_all(&secrets, &ran.output).into_owned();
                        ran.errors = hide_all(&secrets, &ran.errors).into_owned();
                        ran
                    });
                    let ran = ran.map_err(|failed| {
                        Failed::new(failed.why, cut(&hide_text(&secrets, &failed.message), 500))
                    });
                    contract::answer_run(id, &ran)
                }
                Ok(Question::Keep(_)) => contract::answer_keep(id),
                Ok(Question::Send(_)) => contract::answer_send(id, &web.send_write().await),
                Err(failed) => contract::answer(id, &Err(failed.clone())),
            };
            if line.len() > LONGEST_FROM_FLAB {
                let large = Failed::new(Reason::Large, "The answer is too large to hand it over.");
                line = contract::answer(id, &Err(large));
            }
            let mut stdin = input.stdin.lock().await;
            // From here on it can use the number again.
            input.with_open(|open| open.remove(&id));
            // One that ended already says why by itself.
            let _ = stdin.write_all(&line).await;
        });
        Ok(())
    }

    fn check_requests(&self) -> Result<(), Trouble> {
        let most = self.job.limits.requests;
        if self.web.sent.load(Ordering::Relaxed) <= most {
            return Ok(());
        }
        Err(Trouble::new(
            Why::Limit,
            format!("The extension sent more than {most} requests, so Flab stopped it."),
            "Choose fewer things in the connection, or tell its author.",
        ))
    }

    fn too_much(&self) -> Trouble {
        let limits = &self.job.limits;
        let most = if self.given > limits.lines {
            format!("{} lines", limits.lines)
        } else {
            format!("{} MB", limits.output as f64 / 1e6)
        };
        Trouble::new(
            Why::Limit,
            format!("The extension gave more than {most}, so Flab stopped it."),
            "Choose fewer things in the connection, or tell its author.",
        )
    }

    fn too_long(&self) -> Trouble {
        let most = LONGEST_LINE / 1_000_000;
        Trouble::new(
            Why::Limit,
            format!("The extension gave a line of more than {most} MB, so Flab stopped it."),
            TELL_AUTHOR,
        )
    }

    fn too_late(&self) -> Trouble {
        let open = |input: &Input| input.with_open(|open| !open.is_empty());
        let todo = if self.input.as_ref().is_some_and(open) {
            "A server may be slow. Look again later, or choose fewer things in the connection."
        } else {
            TELL_AUTHOR
        };
        let seconds = self.job.time().as_secs_f32();
        let problem =
            format!("The extension wasn’t ready after {seconds} seconds, so Flab stopped it.");
        Trouble::new(Why::Limit, problem, todo)
    }

    /// What its end means.
    fn judge(&mut self, status: ExitStatus, log: &str) -> Result<(), Trouble> {
        // A component can't end by itself. One that said its problem and then stops, as after a
        // panic in Rust, means what it said.
        let is_component = matches!(self.job.code, Code::WebAssembly(_));
        let ended = self.ended.take();
        let trapped = |it: &Ended| is_component && it.why == Cause::Threw && self.said.is_some();
        if let Some(ended) = ended.filter(|it| !trapped(it)) {
            return Err(self.explain(&ended));
        }
        if let Some((problem, todo)) = self.said.take() {
            return Err(Trouble::new(Why::Said, problem, todo));
        }
        if status.success() && self.locked.is_none() {
            return Ok(());
        }
        // A component that ends with an error says so like a program, with its exit code.
        let own = self.job.code.is_locked_in();
        let is_error = matches!(self.job.code, Code::WebAssembly(_)) && status.code() == Some(1);
        if own && !is_error {
            return Err(self.crashed(status, log));
        }
        let last = log.lines().rev().find(|line| !line.trim().is_empty());
        let last = last.map_or(String::new(), |line| {
            format!(" It last said: {}", line.trim())
        });
        Err(Trouble::mistake(format!(
            "The extension failed ({status}) and didn’t say why.{last}"
        )))
    }

    /// Flab's own process ended without a word.
    fn crashed(&self, status: ExitStatus, log: &str) -> Trouble {
        match status.signal() {
            Some(libc::SIGSYS) => Trouble::new(
                Why::Refused,
                "The extension tried to start a program or to open a connection by itself, so the \
                 system ended it.",
                "No extension can do that by accident. Don’t use it, and tell us.",
            ),
            Some(libc::SIGXCPU) => self.explain(&Ended {
                why: Cause::Busy,
                ..Ended::default()
            }),
            // The limit of a component's own memory ends it with a reason, so this is all of the
            // process.
            _ if log.contains("memory allocation of") => self.explain(&Ended {
                why: match self.job.code {
                    Code::WebAssembly(_) => Cause::Process,
                    _ => Cause::Memory,
                },
                ..Ended::default()
            }),
            _ => Trouble::flab(format!(
                "The process of the extension ended without a reason ({status})."
            )),
        }
    }

    fn explain(&self, ended: &Ended) -> Trouble {
        let limits = &self.job.limits;
        match ended.why {
            Cause::Unlocked => Self::nonsense(),
            Cause::Busy => Trouble::new(
                Why::Limit,
                format!(
                    "The extension calculated for more than {} seconds without a pause, so Flab stopped it.",
                    limits.busy.as_secs_f32()
                ),
                TELL_AUTHOR,
            ),
            Cause::Memory => Trouble::new(
                Why::Limit,
                format!(
                    "The extension needed more than {} MB of memory, so Flab stopped it.",
                    limits.memory >> 20
                ),
                "Choose fewer things in the connection, or tell its author.",
            ),
            Cause::Process => Trouble::new(
                Why::Limit,
                format!(
                    "The extension needed more than {} MB of memory to be compiled and run, so Flab \
                     stopped it.",
                    PROCESS_MEMORY >> 20
                ),
                TELL_AUTHOR,
            ),
            Cause::Stuck => Trouble::mistake("The extension waits for something that never comes."),
            Cause::Threw => {
                let place = self.place(&ended.stack);
                let name = if ended.name.is_empty() {
                    "Error"
                } else {
                    &ended.name
                };
                let at = place.as_ref();
                let at = at.map_or(String::new(), |at| format!(" ({}:{})", at.file, at.line));
                let message = cut(&ended.message, LONGEST_MESSAGE / 2);
                Trouble {
                    place,
                    ..Trouble::mistake(format!("The extension failed: {name}: {message}{at}"))
                }
            }
        }
    }

    /// The first place of a stack that is in the code of the author, and not in Flab's.
    fn place(&self, stack: &str) -> Option<Place> {
        let Code::TypeScript { map, .. } = &self.job.code else {
            return None;
        };
        let map = map.as_deref().filter(|map| map.len() <= LONGEST_MAP);
        let map = map.and_then(SourceMap::parse);
        let stack = cut(stack, LONGEST_STACK);
        let places = stack.lines().filter_map(|line| {
            let (_, place) = line.split_once(&format!("{MAIN}:"))?;
            let mut numbers = place.split(|c: char| !c.is_ascii_digit());
            let line = numbers.next()?.parse().ok()?;
            let column = numbers.next().and_then(|column| column.parse().ok());
            Some((line, column.unwrap_or(1)))
        });
        // This is after the time is over, so it mustn't grow with what the code wrote.
        let places: Vec<(usize, usize)> = places.take(MOST_PLACES).collect();
        let (file, line) = match &map {
            Some(map) => map.first(&places)?,
            None => (MAIN, places.first()?.0),
        };
        let file = clean(&cut(file, 200), false);
        Some(Place { file, line })
    }
}

async fn next(lines: &mut Option<Lines<ChildStdout>>) -> std::io::Result<Next> {
    match lines {
        Some(lines) => lines.next().await,
        None => Ok(Next::End),
    }
}

async fn more(stderr: &mut Option<ChildStderr>, errors: &mut Vec<u8>) -> bool {
    match stderr {
        Some(stderr) => hear(stderr, errors).await,
        None => false,
    }
}
