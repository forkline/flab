//! A conversation whose engine is `flab claude-acp` over the scripted program, with a home folder
//! of its own.

use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread::{panicking, sleep};
use std::time::{Duration, Instant};

use flab_runner::asker::Asker;
use flab_runner::talk::{
    self, BeginsIn, Card, Choice, Conversation, Engine, Place, Report, ShownMode, State, What,
};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The scripted program in place of `claude`.
fn scripted() -> PathBuf {
    // Cargo builds the examples of a package before it runs its tests.
    let flab = PathBuf::from(env!("CARGO_BIN_EXE_flab"));
    let claude = flab.with_file_name("examples").join("fake-claude");
    assert!(
        claude.exists(),
        "build it with: cargo build -p flab --examples"
    );
    claude
}

pub struct Chat {
    dir: TempDir,
    pub claude: PathBuf,
}

impl Chat {
    pub fn new(script: &Value) -> Self {
        Self::build(script, scripted(), None)
    }

    pub fn with_model(script: &Value, model: Option<&str>) -> Self {
        Self::build(script, scripted(), model)
    }

    /// With another command for the engine than the usual one.
    pub fn with_command(script: &Value, command: &[&str]) -> Self {
        Self::new(script).with(command)
    }

    /// The same conversation, with this as the command of its engine.
    pub fn with(self, command: &[&str]) -> Self {
        let file = self.run_dir().join("conversation.json");
        let mut about: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        about["engine"]["command"] = command.into();
        fs::write(file, about.to_string()).unwrap();
        self
    }

    /// The same conversation, as somebody else began it.
    pub fn by(self, by: Asker) -> Self {
        self.changed(|about| about.by = Some(by))
    }

    /// The same conversation, as the core begins one that the person sends from Flab's field without
    /// choosing a mode there.
    pub fn begins(self, begins: BeginsIn) -> Self {
        self.changed(|about| about.engine.begins = Some(begins))
    }

    /// The same conversation, and the person read this about its mode.
    pub fn shown(self, shown: ShownMode) -> Self {
        self.changed(|about| about.engine.shown_mode = Some(shown))
    }

    pub fn changed(self, change: impl FnOnce(&mut Conversation)) -> Self {
        let file = self.run_dir().join("conversation.json");
        let mut about: Conversation = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        change(&mut about);
        fs::write(file, serde_json::to_string(&about).unwrap()).unwrap();
        self
    }

    fn build(script: &Value, claude: PathBuf, model: Option<&str>) -> Self {
        let chat = Self {
            dir: tempfile::tempdir().unwrap(),
            claude,
        };
        fs::create_dir(chat.path("home")).unwrap();
        // Flab's server, which the engine gets, opens this as its data folder.
        fs::DirBuilder::new()
            .mode(0o700)
            .create(chat.path("data"))
            .unwrap();
        fs::write(chat.path("script.json"), script.to_string()).unwrap();
        let command = [
            env!("CARGO_BIN_EXE_flab"),
            "claude-acp",
            "--claude",
            chat.claude.to_str().unwrap(),
        ];
        let about = Conversation {
            prepare: None,
            id: "c1".into(),
            at: "2026-12-24T10:00:00Z".parse().unwrap(),
            by: Some(Asker::page(None)),
            product: None,
            place: Place::Empty,
            automation: None,
            makes: None,
            asked: None,
            from: None,
            engine: Engine {
                name: "claude".into(),
                command: command.map(str::to_owned).to_vec(),
                model: model.map(str::to_owned),
                effort: None,
                mode: None,
                shown_mode: None,
                begins: None,
            },
        };
        talk::create(&chat.run_dir(), &about).unwrap();
        chat
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join(name)
    }

    pub fn run_dir(&self) -> PathBuf {
        self.path("data/conversations/c1")
    }

    pub fn say_it(&self, what: What) -> String {
        let said = talk::say(&self.run_dir(), &Asker::page(None), None, vec![what]).unwrap();
        said.into_iter().next().unwrap().id
    }

    pub fn say(&self, text: &str) {
        let along = Vec::new();
        let text = text.to_owned();
        self.say_it(What::Message {
            text,
            along,
            pictures: Vec::new(),
            add: false,
        });
    }

    pub fn choose_mode(&self, mode: &str) {
        let mode = mode.to_owned();
        self.say_it(What::Mode { mode });
    }

    pub fn choose_model(&self, model: &str) {
        let model = Some(model.to_owned());
        self.say_it(What::Model { model });
    }

    /// With a card whose whole text only Flab's operations can give.
    pub fn say_with_card(&self, text: &str, whole: &str) {
        let card = Card {
            about: None,
            url: None,
            title: "A log".into(),
            text: "Its beginning, not a /greet of yours.".into(),
            whole: Some(whole.into()),
            lost: None,
            comment: None,
        };
        let text = text.to_owned();
        self.say_it(What::Message {
            text,
            along: vec![card],
            pictures: Vec::new(),
            add: false,
        });
    }

    pub fn stop(&self) {
        let turn = self.look().turn;
        self.say_it(What::Stop { turn });
    }

    pub fn answer(&self, request: &str, answer: Choice) {
        let request = request.to_owned();
        self.say_it(What::Answer { request, answer });
    }

    pub fn fill(&self, request: &str, values: Option<Value>) {
        let request = request.to_owned();
        let values = values.map(|values| values.as_object().unwrap().clone());
        self.say_it(What::Form { request, values });
    }

    /// Waits until this question is open.
    pub fn wait_for_request(&self, id: &str) {
        wait_until(id, || self.look().open.iter().any(|one| one.id == id));
    }

    pub fn look(&self) -> Report {
        talk::inspect(&self.run_dir()).unwrap()
    }

    /// Starts a runner, whose engine ends after so many seconds without use. It has variables of a
    /// Claude Code session, as when Flab is started from one.
    pub fn runner(&self, idle: &str) -> Child {
        self.runner_command(idle).spawn().unwrap()
    }

    /// The same, for a test that changes what the runner finds.
    pub fn runner_command(&self, idle: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_flab"));
        command
            .args(["runner", "talk"])
            .arg(self.run_dir())
            .args(["--idle", idle])
            .env("HOME", self.path("home"))
            .env("FLAB_DATA_DIR", self.path("data"))
            .env("FAKE_CLAUDE", self.path(""))
            // What `flab:claude` starts. Never a real one.
            .env("FLAB_CLAUDE", &self.claude)
            .env("CLAUDECODE", "1")
            .env("CLAUDE_CODE_SESSION_ID", "outer")
            .env("CLAUDE_CONFIG_DIR", self.path("home/claude"))
            .stdout(Stdio::null());
        for kind in ["DATA", "CONFIG", "CACHE", "STATE"] {
            let name = kind.to_lowercase();
            command.env(format!("XDG_{kind}_HOME"), self.path("home").join(name));
        }
        command
    }

    /// Lets a runner work until nobody uses the engine any more.
    pub fn work(&self) {
        assert!(self.runner("0.1").wait().unwrap().success());
    }

    pub fn events(&self) -> Vec<Value> {
        let lines = fs::read_to_string(self.run_dir().join("events.jsonl")).unwrap_or_default();
        let events = lines.lines().map(serde_json::from_str);
        events.filter_map(Result::ok).collect()
    }

    pub fn events_of(&self, kind: &str) -> Vec<Value> {
        let events = self.events().into_iter();
        events.filter(|event| event["type"] == kind).collect()
    }

    /// The updates of the engine, of this kind.
    pub fn updates(&self, kind: &str) -> Vec<Value> {
        let notified = self.events_of("engine.notified").into_iter();
        let updates = notified.map(|event| event["params"]["update"].clone());
        updates
            .filter(|update| update["sessionUpdate"] == kind)
            .collect()
    }

    pub fn words(&self) -> String {
        let chunks = self.updates("agent_message_chunk").into_iter();
        chunks
            .map(|chunk| chunk["content"]["text"].as_str().unwrap().to_owned())
            .collect()
    }

    /// What the scripted program got, in all its processes.
    pub fn got(&self) -> Vec<Value> {
        let lines = fs::read_to_string(self.path("got.jsonl")).unwrap_or_default();
        lines
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The starts of it.
    pub fn starts(&self) -> Vec<Value> {
        let got = self.got().into_iter();
        got.filter(|one| one["args"].is_array()).collect()
    }

    /// What `claude` was told about its requests, under the id of each.
    pub fn told(&self, request: &str) -> Value {
        let mut all = self.told_all(request);
        assert_eq!(all.len(), 1, "answers to {request}: {all:?}");
        all.remove(0)
    }

    /// All answers to the requests with this id, one from each process.
    pub fn told_all(&self, request: &str) -> Vec<Value> {
        let got = self.got().into_iter();
        got.filter_map(|one| {
            let response = &one["in"]["response"];
            (response["request_id"] == request).then(|| response["response"].clone())
        })
        .collect()
    }

    /// What the adapters wrote to stderr.
    pub fn log(&self) -> String {
        let mut log = String::new();
        let mut folders = vec![self.run_dir()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|one| one == "log") {
                    log += &fs::read_to_string(path).unwrap();
                }
            }
        }
        log
    }

    pub fn wait_for(&self, state: State) {
        wait_until(&format!("{state:?}"), || self.look().state == state);
    }

    /// The processes that have this conversation's marker.
    pub fn processes(&self) -> Vec<String> {
        let marker = format!("FLAB_RUN_DIR={}\0", self.run_dir().display());
        let mut found = Vec::new();
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let environment = fs::read(entry.path().join("environ")).unwrap_or_default();
            if environment
                .windows(marker.len())
                .any(|part| part == marker.as_bytes())
            {
                let command = fs::read(entry.path().join("cmdline")).unwrap_or_default();
                found.push(String::from_utf8_lossy(&command).replace('\0', " "));
            }
        }
        found
    }
}

/// A scripted program that panics ends its turn with an error, which a test about something else
/// doesn't see. It panics for a script that it can't follow.
impl Drop for Chat {
    fn drop(&mut self) {
        if panicking() {
            return;
        }
        let log = self.log();
        assert!(!log.contains("panicked at"), "{log}");
    }
}

pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "waited too long for {what}"
        );
        sleep(Duration::from_millis(10));
    }
}

/// A turn in which `claude` says this.
pub fn say(text: &str) -> Value {
    json!([{"say": text}])
}
