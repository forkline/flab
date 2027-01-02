//! A conversation of one harness with the scripted model, in folders of its own. The engine gets
//! an environment that starts empty, so that it sees no sign-in, key or settings of the person, and
//! a proxy that leads nowhere, so that nothing leaves the computer.

use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use flab_fake_model::{FakeModel, Reply};
use flab_runner::asker::Asker;
use flab_runner::talk::{self, Conversation, Engine, Entries, Place, Report, State, Step, What};
use rustix::process::{Pid, Signal, kill_process};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Runtime;

/// No wait here is longer. An engine can take a while to start on a busy machine.
const LIMIT: Duration = Duration::from_secs(60);

/// How the tests talk to one harness. All that they know of an engine is here.
pub struct Harness {
    /// The id of its description, if it has one.
    pub id: Option<&'static str>,
    /// What starts it for a conversation. Gets the folder of this test.
    pub command: fn(&Path) -> Vec<String>,
    /// The program whose version is asked for, with `--version`.
    pub program: fn() -> PathBuf,
    /// Writes its settings for the scripted model below the folder of this test, and returns its
    /// variables. With these, it asks before a change.
    pub settings: fn(&Path, &FakeModel) -> Vec<(&'static str, String)>,
    /// Its name for the scripted model, if it has to be said.
    pub model: Option<&'static str>,
    /// Another model that can be chosen, and what the requests to it name.
    pub other_model: (&'static str, &'static str),
    /// The size of the context that it says for the scripted model, if its settings decide that.
    pub window: Option<u64>,
    /// A mode in which it changes files without a question.
    pub free_mode: &'static str,
    /// The mode that asks nothing, if only a conversation that the person begins on Flab's page gets
    /// it, or one whose session began in it. All others that it offers are taken.
    pub full_access: Option<FullAccess>,
    /// The model calls its shell with this command.
    pub shell: fn(&str) -> Reply,
    /// The model starts a subagent, with a title and a task.
    pub subagent: fn(&str, &str) -> Reply,
    /// The same, and the agent that started it goes on at once.
    pub background: fn(&str, &str) -> Reply,
    /// The model sets its list of tasks to these, each with its status.
    pub tasks: fn(&[(&str, &str)]) -> Reply,
    /// The operations that it is known to lack. A promise that turns into a "no" isn't missed.
    pub denies: &'static [&'static str],
    /// Where the versions that Flab was tried with are listed.
    pub tried_in: &'static str,
    /// Variables with which it writes nothing outside of its home and sends nothing that it needn't,
    /// when it is asked about itself. Gets that home.
    pub quiet: fn(&Path) -> Vec<(&'static str, String)>,
    /// Whether it says that somebody is signed in while nobody is, if it can say.
    pub signed_out: Option<bool>,
    /// A variable from which it takes a key.
    pub key: &'static str,
    /// Changes the variables of `settings` so that the engine is signed in as somebody whose limit
    /// it names.
    pub with_limits: fn(&mut Vec<(&'static str, String)>),
    /// For one that only says after a press whether somebody is signed in: a file that its server
    /// makes in the home, and so shows that one has run.
    pub on_press: Option<&'static str>,
}

/// See [`Harness::full_access`].
pub struct FullAccess {
    pub mode: &'static str,
    /// Words of the reason with which Flab holds a message back that is to go out in it.
    pub refusal: &'static str,
    /// Has a session begin in it, with the person's settings below the folder of this test.
    pub begin: fn(&Path),
    /// Has the settings of the project in this folder ask for that mode, or for another one.
    pub begin_by_project: fn(&Path, &str),
    /// Has the person's settings below the folder of this test switch it off.
    pub switch_off: fn(&Path),
}

impl Harness {
    /// The version of the installed program, or nothing if there is none.
    pub fn version(&self) -> Result<Option<String>, String> {
        let dir = folder();
        let model = Model::new([])?;
        let mut command = Command::new((self.program)());
        environment(&mut command, self, dir.path(), &model.model, false);
        // A file, so that nothing that holds a pipe open can keep the test waiting.
        let said = dir.path().join("version");
        let out = fs::File::create(&said).map_err(|error| error.to_string())?;
        command.arg("--version").stdout(out);
        let child = command.stderr(Stdio::null()).stdin(Stdio::null()).spawn();
        let child = match child {
            Ok(child) => child,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("`--version` didn't start: {error}")),
        };
        let mut running = Running(child);
        let status = running.exit()?;
        // What a wrapper says when there is nothing to start.
        if status.code() == Some(127) {
            return Ok(None);
        }
        let text = fs::read_to_string(said).map_err(|error| error.to_string())?;
        let mut words = text
            .split_whitespace()
            .map(|one| one.trim_start_matches('v'));
        let version = words.find(|one| one.starts_with(|c: char| c.is_ascii_digit()));
        let version = version.ok_or(format!("`--version` said {text:?}"))?;
        Ok(Some(version.to_owned()))
    }
}

/// A folder for one test, outside the home folder: engines look for settings and skills in the
/// folders above the one that they work in.
pub fn folder() -> TempDir {
    let home = std::env::var_os("HOME");
    let temporary = std::env::temp_dir();
    let inside = home.is_some_and(|home| temporary.starts_with(home));
    let folder = match inside {
        true => tempfile::tempdir_in("/tmp"),
        false => tempfile::tempdir(),
    };
    folder.expect("a temporary folder")
}

/// All that the engine gets, and whatever starts it.
fn environment(
    command: &mut Command,
    harness: &Harness,
    dir: &Path,
    model: &FakeModel,
    limits: bool,
) {
    empty_environment(command, dir);
    let mut variables = (harness.settings)(dir, model);
    if limits {
        (harness.with_limits)(&mut variables);
    }
    command.envs(variables);
}

/// The same without anything of one engine.
fn empty_environment(command: &mut Command, dir: &Path) {
    let home = dir.join("home");
    let temporary = dir.join("tmp");
    fs::create_dir_all(&temporary).expect("a folder for temporary files");
    command.env_clear().current_dir(dir);
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
        .env("HOME", &home)
        .env("TMPDIR", &temporary)
        .env("SHELL", "/bin/bash")
        .env("LANG", "C.UTF-8")
        .env("FLAB_DATA_DIR", dir.join("data"));
    for kind in ["DATA", "CONFIG", "CACHE", "STATE"] {
        let name = kind.to_lowercase();
        command.env(format!("XDG_{kind}_HOME"), home.join(name));
    }
    command.envs(flab_fake_model::OFFLINE);
}

/// `flab serve` with one engine, named `harness`, and no settings or sign-in of that engine.
pub struct Served<'a> {
    harness: &'a Harness,
    process: Running,
    dir: PathBuf,
    home: PathBuf,
    /// The variable that holds a made-up key, if there is one.
    key: Option<&'a str>,
    /// The processes that there were before, which this test has nothing to do with.
    before: HashSet<u32>,
    address: String,
    token: String,
}

impl<'a> Served<'a> {
    pub fn start(harness: &'a Harness, dir: &Path, key: Option<&'a str>) -> Result<Self, String> {
        let failed = |error: std::io::Error| error.to_string();
        let dir = dir.canonicalize().map_err(failed)?;
        let (home, data) = (dir.join("home"), dir.join("data"));
        fs::create_dir_all(home.join("tmp")).map_err(failed)?;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&data)
            .map_err(failed)?;
        let settings = json!({"engines": {"harness": (harness.command)(&dir)}});
        fs::write(data.join("settings.json"), settings.to_string()).map_err(failed)?;
        let before = processes().collect();
        let mut command = flab(harness, &dir, key)?;
        command
            .args(["serve", "--port=0", "--until-stdin-closes", "--json"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        let mut process = Running(command.spawn().map_err(failed)?);
        let out = process.0.stdout.take().expect("it was piped");
        let (first, said) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let _ = BufReader::new(out).read_line(&mut line);
            let _ = first.send(line);
        });
        let line = said.recv_timeout(LIMIT).map_err(|_| "no word of Flab's")?;
        let about: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        let url = about["url"].as_str().ok_or("Flab said no address")?;
        let token = about["token_file"].as_str().ok_or("Flab said no token")?;
        Ok(Self {
            harness,
            process,
            dir,
            home,
            key,
            before,
            address: url.trim_start_matches("http://").to_owned(),
            token: fs::read_to_string(token).map_err(failed)?,
        })
    }

    /// What runs with this home, by number and name, also what has left its parent. Only of the
    /// processes that began after this, and only on Linux. The server itself isn't among them: it
    /// lets no other program read its environment.
    pub fn running(&self) -> Vec<String> {
        let wanted = format!("HOME={}", self.home.display());
        let ours = processes().filter(|pid| !self.before.contains(pid));
        let ours = ours.filter(|pid| {
            let environment = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
            let mut variables = environment.split(|&byte| byte == 0);
            variables.any(|one| one == wanted.as_bytes())
        });
        let named = ours.map(|pid| {
            let name = fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
            format!("{pid} {}", name.trim())
        });
        named.collect()
    }

    /// Whether [`Self::running`] finds a process that has this home, or it could never find one. Linux
    /// lets a program's parent go on before others can read the program's environment, so for a moment
    /// there can be nothing to find. Anything else that is found counts at once.
    pub fn finds_what_runs(&self) -> Result<(), String> {
        let mut command = Command::new("cat");
        command.env("HOME", &self.home).stdin(Stdio::piped());
        let mut witness = Running(command.spawn().map_err(|error| error.to_string())?);
        let start = Instant::now();
        let mut found = self.running();
        while found.is_empty() && start.elapsed() < Duration::from_secs(5) {
            sleep(Duration::from_millis(10));
            found = self.running();
        }
        drop(witness.0.stdin.take());
        witness.exit()?;
        if found == [format!("{} cat", witness.0.id())] {
            Ok(())
        } else {
            Err(format!("looking for what runs found {found:?}"))
        }
    }

    /// As a program with the token.
    pub fn get(&self, path: &str) -> Result<Value, String> {
        let headers = [
            ("Host", self.address.clone()),
            ("Authorization", format!("Bearer {}", self.token)),
        ];
        self.send("GET", path, &headers, "")
    }

    /// Has Flab try the engine, as a press on the page does: signed in with a link of `flab open`.
    pub fn press(&self) -> Result<Value, String> {
        let failed = |error: std::io::Error| error.to_string();
        let said = self.dir.join("data/link");
        let mut command = flab(self.harness, &self.dir, self.key)?;
        command
            .args(["open", "--no-browser", "--json"])
            .stdin(Stdio::null())
            .stdout(fs::File::create(&said).map_err(failed)?);
        Running(command.spawn().map_err(failed)?).exit()?;
        let link = fs::read_to_string(said).map_err(failed)?;
        let link: Value = serde_json::from_str(&link).map_err(|error| error.to_string())?;
        let code = link["url"]
            .as_str()
            .and_then(|url| url.split_once("#sign-in="));
        let (_, code) = code.ok_or("Flab gave no link")?;
        let port = self.address.rsplit_once(':').ok_or("no port")?.1;
        let host = format!("localhost:{port}");
        let mut headers = vec![
            ("Host", host.clone()),
            ("Origin", format!("http://{host}")),
            ("Content-Type", "application/json".to_owned()),
        ];
        let code = json!({"code": code}).to_string();
        let key = self.send("POST", "/api/sign-in", &headers, &code)?;
        let key = key["key"].as_str().ok_or("Flab gave no key")?;
        headers.push(("Authorization", format!("Bearer {key}")));
        let name = json!({"name": "harness"}).to_string();
        self.send("POST", "/api/ready/engine", &headers, &name)
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, String)],
        body: &str,
    ) -> Result<Value, String> {
        let failed = |error: std::io::Error| error.to_string();
        let mut stream = TcpStream::connect(&self.address).map_err(failed)?;
        stream.set_read_timeout(Some(LIMIT)).map_err(failed)?;
        let headers: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        let length = body.len();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\n{headers}Content-Length: {length}\r\n\
             Connection: close\r\n\r\n{body}"
        )
        .map_err(failed)?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).map_err(failed)?;
        let (head, body) = answer.split_once("\r\n\r\n").ok_or("half an answer")?;
        if !head.starts_with("HTTP/1.1 200 ") {
            return Err(format!("{path} answered {head:?} {body}"));
        }
        serde_json::from_str(body).map_err(|error| format!("{error}: {body}"))
    }

    /// Ends it the normal way: it exits by itself when its stdin closes.
    pub fn stop(&mut self) -> Result<(), String> {
        drop(self.process.0.stdin.take());
        self.process.exit().map(drop)
    }
}

/// `flab` with the environment of this test, in which all but its own data is in the home.
fn flab(harness: &Harness, dir: &Path, key: Option<&str>) -> Result<Command, String> {
    let home = dir.join("home");
    let mut command = Command::new(env!("CARGO_BIN_EXE_flab"));
    empty_environment(&mut command, dir);
    // Its temporary files belong in the home too.
    let beside = dir.join("tmp");
    fs::remove_dir(beside).map_err(|error| error.to_string())?;
    command.env("TMPDIR", home.join("tmp"));
    command.envs((harness.quiet)(&home));
    if let Some(key) = key {
        command.env(key, "made-up");
    }
    command.current_dir(home).stderr(Stdio::null());
    Ok(command)
}

/// The numbers of all processes, as far as the system lists them.
fn processes() -> impl Iterator<Item = u32> {
    let all = fs::read_dir("/proc").into_iter().flatten().flatten();
    all.filter_map(|one| one.file_name().to_str()?.parse().ok())
}

/// The scripted model, with what serves it.
struct Model {
    model: FakeModel,
    _runtime: Runtime,
}

impl Model {
    fn new(script: impl IntoIterator<Item = Reply>) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        let model = runtime.block_on(FakeModel::start(script));
        Ok(Self {
            model: model.map_err(|error| error.to_string())?,
            _runtime: runtime,
        })
    }
}

/// A process that the test started. It is ended through its handle, also when a check fails.
pub struct Running(Child);

impl Running {
    /// Waits until it has ended by itself.
    pub fn exit(&mut self) -> Result<ExitStatus, String> {
        let mut status = None;
        until("a process to end", || {
            status = self.0.try_wait().map_err(|error| error.to_string())?;
            Ok(status.is_some())
        })?;
        Ok(status.expect("it ended"))
    }

    /// Asks it to end, as a person's Ctrl+C would, and waits for that. A runner ends its engine.
    pub fn stop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(None)) {
            return;
        }
        // It wasn't waited for, so its number is still its own.
        let _ = kill_process(Pid::from_child(&self.0), Signal::TERM);
        if self.exit().is_err() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn until(
    what: &str,
    mut condition: impl FnMut() -> Result<bool, String>,
) -> Result<(), String> {
    let start = Instant::now();
    while !condition()? {
        if start.elapsed() > LIMIT {
            let seconds = LIMIT.as_secs();
            return Err(format!("waited {seconds} s for {what}"));
        }
        sleep(Duration::from_millis(20));
    }
    Ok(())
}

pub struct Chat<'a> {
    harness: &'a Harness,
    dir: TempDir,
    model: Model,
    turns: Cell<usize>,
    /// How many messages were held back, as far as a check expected it.
    held: Cell<usize>,
    /// The conversation that is looked at.
    current: &'static str,
    /// The engine is signed in as somebody whose limit it names.
    limits: Cell<bool>,
    /// More variables for the runner, which its engine inherits.
    variables: Vec<(&'static str, String)>,
}

impl<'a> Chat<'a> {
    /// A conversation in an empty folder, with these answers of the model.
    pub fn new(
        harness: &'a Harness,
        script: impl IntoIterator<Item = Reply>,
    ) -> Result<Self, String> {
        Self::in_folder(harness, folder(), script)
    }

    /// The same in this folder, which can have more settings.
    pub fn in_folder(
        harness: &'a Harness,
        dir: TempDir,
        script: impl IntoIterator<Item = Reply>,
    ) -> Result<Self, String> {
        let chat = Self {
            harness,
            dir,
            model: Model::new(script)?,
            turns: Cell::new(0),
            held: Cell::new(0),
            current: "c1",
            limits: Cell::new(false),
            variables: Vec::new(),
        };
        // Flab's server, which the engine gets, opens this as its data folder.
        let data = fs::DirBuilder::new().mode(0o700).create(chat.path("data"));
        data.map_err(|error| error.to_string())?;
        let about = Conversation {
            prepare: None,
            id: "c1".into(),
            at: "2026-12-24T10:00:00Z".parse().expect("it is a time"),
            by: Some(Asker::page(None)),
            product: None,
            place: Place::Empty,
            automation: None,
            makes: None,
            asked: None,
            from: None,
            engine: Engine {
                name: "harness".into(),
                command: (harness.command)(chat.dir.path()),
                model: harness.model.map(str::to_owned),
                effort: None,
                mode: None,
                shown_mode: None,
                begins: None,
            },
        };
        talk::create(&chat.run_dir(), &about).map_err(|error| error.to_string())?;
        Ok(chat)
    }

    /// The same conversation, before its first message, as somebody else began it or otherwise.
    pub fn changed(self, change: impl FnOnce(&mut Conversation)) -> Result<Self, String> {
        let file = self.run_dir().join("conversation.json");
        let about = fs::read(&file).map_err(|error| error.to_string())?;
        let mut about = serde_json::from_slice(&about).map_err(|error| error.to_string())?;
        change(&mut about);
        let about = serde_json::to_string(&about).map_err(|error| error.to_string())?;
        fs::write(file, about).map_err(|error| error.to_string())?;
        Ok(self)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        let dir = self.dir.path().canonicalize();
        dir.expect("the folder of the test").join(name)
    }

    pub fn model(&self) -> &FakeModel {
        &self.model.model
    }

    /// The other model of this harness, and its mode in which it doesn't ask.
    #[allow(dead_code)] // The recordings use it.
    pub fn others(&self) -> (&'static str, &'static str) {
        (self.harness.other_model.0, self.harness.free_mode)
    }

    pub fn run_dir(&self) -> PathBuf {
        self.path("data/conversations").join(self.current)
    }

    /// Looks at this conversation from now on.
    pub fn look_at(&mut self, id: &'static str) {
        self.current = id;
        self.turns.set(self.events("turn.ended").len());
        self.held.set(self.events("messages.held").len());
    }

    /// Begins a conversation that goes on aside from this one, as Flab's server does, and looks
    /// at that one from now on.
    pub fn go_aside(&mut self, before: Option<&str>) -> Result<(), String> {
        let told = |error: flab_runner::Error| error.to_string();
        let source = self.run_dir();
        let work = tempfile::tempdir_in(self.dir.path()).map_err(|error| error.to_string())?;
        let went = talk::go_aside(&source, work.path(), before);
        let went = self.model._runtime.block_on(went).map_err(told)?;
        let mut about = Conversation::load(&source).map_err(told)?;
        let id = if self.path("data/conversations/c2").exists() {
            "c3"
        } else {
            "c2"
        };
        about.id = id.into();
        about.place = went.place;
        about.from = Some(Box::new(went.from));
        let dir = self.path("data/conversations").join(id);
        talk::create(&dir, &about).map_err(told)?;
        let trees = work.path().join(talk::TREES);
        fs::rename(trees, dir.join(talk::TREES)).map_err(|error| error.to_string())?;
        self.look_at(id);
        Ok(())
    }

    /// How many turns a check has seen end.
    pub fn turns(&self) -> usize {
        self.turns.get()
    }

    /// A turn that a check waited for in its own way.
    pub fn count_turn(&self) {
        self.turns.set(self.events("turn.ended").len());
    }

    /// All that was said to the conversation.
    pub fn said(&self) -> String {
        fs::read_to_string(self.run_dir().join("said.jsonl")).unwrap_or_default()
    }

    /// Writes an event into the record, as a runner would have.
    pub fn note(&self, mut event: Value) -> Result<(), String> {
        event["at"] = "2026-12-24T10:00:00Z".into();
        let file = self.run_dir().join("events.jsonl");
        fs::write(file, format!("{}{event}\n", self.record())).map_err(|error| error.to_string())
    }

    /// Takes the last event of this kind out of the record, with all after it, as a stop before
    /// it was written would have.
    pub fn forget_from_last(&self, kind: &str) -> Result<(), String> {
        let record = self.record();
        let kind = format!(r#""type":"{kind}""#);
        let found = record.rfind(&kind).ok_or("there is no such event")?;
        let end = record[..found].rfind('\n').map_or(0, |end| end + 1);
        let file = self.run_dir().join("events.jsonl");
        fs::write(file, &record[..end]).map_err(|error| error.to_string())
    }

    /// The folder in which the engine works.
    pub fn files(&self) -> PathBuf {
        self.run_dir().join("files")
    }

    pub fn say(&self, what: What) -> Result<(), String> {
        let said = talk::say(&self.run_dir(), &Asker::page(None), None, vec![what]);
        said.map(drop).map_err(|error| error.to_string())
    }

    pub fn message(&self, text: &str) -> Result<(), String> {
        let along = Vec::new();
        let text = text.to_owned();
        self.say(What::Message {
            text,
            along,
            pictures: Vec::new(),
            add: false,
        })
    }

    /// A message for the turn that is going on.
    pub fn add(&self, text: &str) -> Result<(), String> {
        self.say(What::Message {
            text: text.to_owned(),
            along: Vec::new(),
            pictures: Vec::new(),
            add: true,
        })
    }

    /// The reasons of the messages that couldn't be added.
    pub fn why_they_wait(&self) -> Result<Vec<String>, String> {
        let look = talk::Watch::default().look(&self.run_dir());
        let look = look.map_err(|error| error.to_string())?;
        Ok(look.why_they_wait.into_values().collect())
    }

    /// What a person reads of the latest message that was added to a turn.
    pub fn became(&self) -> Result<String, String> {
        let dir = fs::canonicalize(self.run_dir()).map_err(|error| error.to_string())?;
        let read = Entries::new(&dir).and_then(|mut entries| entries.read(&dir, u64::MAX / 2));
        let steps = read.map_err(|error| error.to_string())?.steps.into_iter();
        let mut added = steps.filter_map(|step| match step {
            Step::New { entry, .. } => entry.get("added").cloned(),
            Step::Change { fields, .. } => fields.get("added").cloned(),
            Step::Add { .. } => None,
        });
        let latest = added.next_back().unwrap_or_default();
        Ok(latest.as_str().unwrap_or_default().to_owned())
    }

    /// Ends the turn that is going on, and waits until nothing works any more.
    pub fn stop(&self, runner: &mut Running) -> Result<(), String> {
        let turn = self.look()?.turn;
        self.say(What::Stop { turn })?;
        let ended = self.turns.get() + 1;
        self.wait(runner, "the turn to stop", || {
            let all = self.events("turn.ended").len();
            Ok(all >= ended && self.look()?.state == State::Ready)
        })?;
        self.turns.set(ended);
        Ok(())
    }

    /// A message with this picture, from a file of this name.
    pub fn picture(&self, text: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
        let picture = talk::accept_picture("shown1", Some(name), bytes);
        let picture = picture.map_err(|error| error.to_string())?;
        let what = What::Message {
            text: text.to_owned(),
            along: Vec::new(),
            pictures: vec![picture.about.clone()],
            add: false,
        };
        let by = Asker::page(None);
        let said = talk::say_with_pictures(&self.run_dir(), &by, None, vec![what], &[picture]);
        said.map(drop).map_err(|error| error.to_string())
    }

    pub fn look(&self) -> Result<Report, String> {
        talk::inspect(&self.run_dir()).map_err(|error| error.to_string())
    }

    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        let limits = self.limits.get();
        environment(
            &mut command,
            self.harness,
            self.dir.path(),
            self.model(),
            limits,
        );
        command.envs(self.variables.iter().map(|(name, value)| (name, value)));
        command
    }

    /// Has Flab start this command as the engine of the conversation, with these variables.
    #[allow(dead_code)] // The recordings use it.
    pub fn with_engine(
        mut self,
        engine: Vec<String>,
        variables: Vec<(&'static str, String)>,
    ) -> Result<Self, String> {
        self.set_engine(|_| engine)?;
        self.variables = variables;
        Ok(self)
    }

    /// See [`Harness::with_limits`].
    pub fn with_limits(self) -> Self {
        self.limits.set(true);
        self
    }

    /// Starts a runner, which keeps its engine until it is stopped.
    pub fn runner(&self) -> Result<Running, String> {
        let log = fs::File::options()
            .create(true)
            .append(true)
            .open(self.path("runner.log"));
        let mut command = self.command(Path::new(env!("CARGO_BIN_EXE_flab")));
        command
            .args(["runner", "talk"])
            .arg(self.run_dir())
            .args(["--idle", "never"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log.map_err(|error| error.to_string())?);
        let child = command.spawn().map_err(|error| error.to_string())?;
        Ok(Running(child))
    }

    /// All that the runner recorded.
    pub fn record(&self) -> String {
        fs::read_to_string(self.run_dir().join("events.jsonl")).unwrap_or_default()
    }

    pub fn events(&self, kind: &str) -> Vec<Value> {
        let lines = self.record();
        let events = lines.lines().map(serde_json::from_str::<Value>);
        let events = events.filter_map(Result::ok);
        events.filter(|event| event["type"] == kind).collect()
    }

    /// Why something went wrong, as far as the record says: the engine's words, if it has any.
    pub fn trouble(&self) -> Option<String> {
        let said = |kind: &str, field: &str| {
            let last = self.events(kind).pop()?;
            last[field].as_str().map(str::to_owned)
        };
        said("turn.ended", "error")
            .or_else(|| said("session.lost", "reason"))
            .or_else(|| said("messages.held", "reason"))
            .or_else(|| said("turn.interrupted", "reason"))
    }

    /// Waits until the next message is held back, and says why it is. One that goes out is an error.
    pub fn hold(&self) -> Result<String, String> {
        let sent = self.events("message.sending").len();
        until("the message to be held", || {
            if self.events("message.sending").len() > sent {
                return Err("a message went out".to_owned());
            }
            Ok(self.events("messages.held").len() > self.held.get())
        })?;
        let held = self.events("messages.held");
        self.held.set(held.len());
        let reason = held.last().and_then(|one| one["reason"].as_str());
        Ok(reason.unwrap_or_default().to_owned())
    }

    /// Has Flab start the engine through a file that keeps all that Flab sends to it.
    pub fn tapped(self) -> Result<Self, String> {
        let tap = [
            "/bin/sh".to_owned(),
            "-c".to_owned(),
            r#"tee -a "$0" | "$@""#.to_owned(),
            self.path("to-engine").display().to_string(),
        ];
        self.set_engine(|engine| tap.into_iter().chain(engine).collect())?;
        Ok(self)
    }

    /// Changes the command of the engine in what the conversation was started with.
    fn set_engine(&self, change: impl FnOnce(Vec<String>) -> Vec<String>) -> Result<(), String> {
        let file = self.run_dir().join("conversation.json");
        let about = fs::read(&file).map_err(|error| error.to_string())?;
        let about = serde_json::from_slice::<Value>(&about);
        let mut about = about.map_err(|error| error.to_string())?;
        let engine = serde_json::from_value(about["engine"]["command"].clone());
        let engine = engine.map_err(|error| error.to_string())?;
        about["engine"]["command"] = change(engine).into();
        fs::write(file, about.to_string()).map_err(|error| error.to_string())
    }

    /// The methods of all that a tapped engine got, without the answers to its own requests.
    pub fn sent(&self) -> Vec<String> {
        let lines = fs::read_to_string(self.path("to-engine")).unwrap_or_default();
        let messages = lines.lines().map(serde_json::from_str::<Value>);
        let methods = messages.filter_map(|one| one.ok()?["method"].as_str().map(str::to_owned));
        methods.collect()
    }

    fn explain(&self, why: String) -> String {
        match self.trouble() {
            Some(said) => format!("the engine answered “{said}”"),
            None => {
                let log = fs::read_to_string(self.path("runner.log")).unwrap_or_default();
                let last = log.lines().last().unwrap_or("nothing");
                format!("{why}, and the runner said last: {last}")
            }
        }
    }

    /// Waits for this, with a runner that works. A runner that ends, or a message that can't be
    /// sent, ends the wait.
    pub fn wait(
        &self,
        runner: &mut Running,
        what: &str,
        mut condition: impl FnMut() -> Result<bool, String>,
    ) -> Result<(), String> {
        let waited = until(what, || {
            if condition()? {
                return Ok(true);
            }
            let is_held = self.events("messages.held").len() > self.held.get();
            if is_held || !self.events("turn.interrupted").is_empty() {
                return Err(format!("nothing came of the wait for {what}"));
            }
            let ended = runner.0.try_wait().map_err(|error| error.to_string())?;
            match ended {
                Some(status) => Err(format!("the runner ended with {status} before {what}")),
                None => Ok(false),
            }
        });
        waited.map_err(|why| self.explain(why))
    }

    /// Waits until the next turn has ended well, and nothing works any more.
    pub fn turn(&self, runner: &mut Running) -> Result<(), String> {
        let turn = self.turns.get() + 1;
        self.wait(runner, "the turn to end", || {
            let ended = self.events("turn.ended").len() >= turn;
            Ok(ended && self.look()?.state == State::Ready)
        })?;
        self.turns.set(turn);
        let end = self.events("turn.ended").pop().unwrap_or_default();
        match end["stop_reason"].as_str() {
            Some("end_turn") => Ok(()),
            reason => Err(self.explain(format!("the turn ended with {reason:?}"))),
        }
    }

    /// Sends this and waits for the turn, with an engine that is started for it and ended after.
    pub fn work(&self, text: &str) -> Result<(), String> {
        self.message(text)?;
        let mut runner = self.runner()?;
        self.turn(&mut runner)
    }

    /// Whether the engine, started anew, still loads this session. Spoken in ACP directly, because
    /// Flab has no conversation left that would ask.
    pub fn engine_loads(&self, session: &str) -> Result<bool, String> {
        let command = (self.harness.command)(self.dir.path());
        let mut engine = self.command(Path::new(&command[0]));
        engine
            .args(&command[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut engine = Running(engine.spawn().map_err(|error| error.to_string())?);
        let mut input = engine.0.stdin.take().expect("it was piped");
        let output = BufReader::new(engine.0.stdout.take().expect("it was piped"));
        let (answers, answered) = mpsc::channel();
        // It ends with the engine's output.
        thread::spawn(move || {
            let lines = output.lines().map_while(Result::ok);
            for line in lines {
                let answer: Value = serde_json::from_str(&line).unwrap_or_default();
                if answers.send(answer).is_err() {
                    break;
                }
            }
        });
        let mut ask = |id: u32, method: &str, params: Value| {
            let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            writeln!(input, "{request}").map_err(|error| error.to_string())?;
            loop {
                let answer = answered.recv_timeout(LIMIT);
                let answer = answer.map_err(|_| format!("no answer to {method}"))?;
                if answer["id"] == id && answer["method"].is_null() {
                    return Ok::<Value, String>(answer);
                }
            }
        };
        ask(
            1,
            "initialize",
            json!({"protocolVersion": 1, "clientCapabilities": {}}),
        )?;
        let load = json!({"sessionId": session, "cwd": self.files(), "mcpServers": []});
        let loaded = ask(2, "session/load", load)?;
        drop(input);
        let _ = engine.exit();
        Ok(loaded["error"].is_null())
    }
}
