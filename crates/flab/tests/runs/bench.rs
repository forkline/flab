//! A user with a product, a Flab repository and a home folder of their own.

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

/// The page of a tool as Flab serves it.
pub fn with_first(page: &str) -> String {
    format!("<!doctype html><script src=\"flab-first.js\"></script>{page}")
}

pub const FACTORY: &str = "name: feature
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
";

pub struct Bench {
    dir: TempDir,
}

impl Bench {
    /// The builder and the reviewer each follow their own script, a list of turns.
    pub fn new(builder: Value, reviewer: Value) -> Self {
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        bench.write("shop/greeting.txt", "hello\n");
        bench.git_init("shop");
        bench.write("flab/factories/feature/factory.yaml", FACTORY);
        for worker in ["builder", "reviewer"] {
            let text =
                format!("---\nengine: {worker}\nmodel: fake/m\n---\nYou are the {worker}.\n");
            bench.write(
                &format!("flab/factories/feature/workers/{worker}.md"),
                &text,
            );
        }
        let commit = bench.git_init("flab");
        bench.write(
            "flab/products/shop/product.yaml",
            &format!(
                "name: shop\nrepositories: [example.com/shop]\nfactory: feature@{commit}\n\
                 checks: {{ test: 'cat answer; grep -q right answer' }}\n"
            ),
        );

        // Cargo builds the examples of a package before it runs its tests.
        let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
        let engine = flab.with_file_name("examples").join("fake-engine");
        assert!(
            engine.exists(),
            "build it with: cargo build -p flab --examples"
        );
        let command = |worker: &str, script: Value| {
            let session = bench.path(&format!("{worker}.json"));
            json!([engine, session, script.to_string()])
        };
        bench.settings(&json!({
            "flab_repository": bench.path("flab"),
            "repositories": {"example.com/shop": bench.path("shop")},
            "engines": {
                "builder": command("builder", builder),
                "reviewer": command("reviewer", reviewer),
            },
        }));
        bench
    }

    /// The builder writes the right answer and the reviewer approves, once.
    pub fn simple() -> Self {
        Self::new(json!([[write("right")]]), approve(1))
    }

    /// Like [`Self::simple`], but the builder waits for [`Self::let_go`] first.
    pub fn held() -> Self {
        // The script needs the path, so the settings are written again.
        let bench = Self::simple();
        let file = bench.data().join("settings.json");
        let gate = bench.path("go");
        // It ends by itself, so nothing is left behind if a test fails. Late enough for a test that
        // searches all files of the bench on a busy machine.
        let wait = format!(
            "for i in $(seq 3000); do test -e {} && break; sleep 0.02; done; echo right > answer",
            gate.display()
        );
        let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        settings["engines"]["builder"][2] = json!([[{"run": wait}]]).to_string().into();
        bench.settings(&settings);
        bench
    }

    /// A person who talks to the engine `opencode`, which follows this list of turns.
    pub fn talking(script: &Value) -> Self {
        let bench = Self::simple();
        bench.change_settings(|settings| {
            let mut engine = settings["engines"]["builder"].clone();
            engine[1] = json!(bench.path("talk.json"));
            engine[2] = script.to_string().into();
            settings["engines"]["opencode"] = engine;
            // It ends soon, so that no test waits for it.
            settings["idle_minutes"] = json!(0.005);
        });
        bench
    }

    /// A step that waits for [`Self::let_go`], and ends by itself after a while.
    pub fn wait_step() -> Value {
        json!({"run": "for i in $(seq 3000); do test -e \"$HOME/../go\" && break; sleep 0.02; done"})
    }

    pub fn change_settings(&self, change: impl FnOnce(&mut Value)) {
        let file = self.data().join("settings.json");
        let mut settings = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        change(&mut settings);
        self.settings(&settings);
    }

    pub fn talk_dir(&self, conversation: &str) -> PathBuf {
        self.data().join("conversations").join(conversation)
    }

    pub fn let_go(&self) {
        fs::write(self.path("go"), "").unwrap();
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join(name)
    }

    pub fn data(&self) -> PathBuf {
        self.path("home/data/flab")
    }

    pub fn run_dir(&self, run: &str) -> PathBuf {
        self.data().join("runs").join(run)
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A page, and the real library that tools are built with. Its one package has a stand-in, so that
    /// no test needs Node.
    pub fn ui(&self) -> String {
        self.write("ui/shell/dist/index.html", "<title>Flab</title>");
        self.write(
            "ui/tools/runs/extension.yaml",
            "{ kind: tool, title: Runs }",
        );
        self.write("ui/tools/runs/dist/index.html", "<title>Runs</title>");
        self.write(
            "ui/tool/node_modules/marked/lib/marked.esm.js",
            "export class Lexer {}\n",
        );
        let real = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/tool");
        for part in ["", "src", "src/blocks"] {
            for entry in fs::read_dir(real.join(part)).unwrap() {
                let entry = entry.unwrap();
                if entry.file_type().unwrap().is_file() {
                    let name = entry.file_name().into_string().unwrap();
                    let text = fs::read_to_string(entry.path()).unwrap();
                    self.write(&format!("ui/tool/{part}/{name}"), &text);
                }
            }
        }
        self.path("ui").to_str().unwrap().to_owned()
    }

    /// The command of an engine that follows this script and keeps its session in this file.
    pub fn engine_command(session: &Path, script: &Value) -> Value {
        let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
        let engine = flab.with_file_name("examples").join("fake-engine");
        json!([engine, session, script.to_string()])
    }

    pub fn settings(&self, settings: &Value) {
        let mut private = fs::DirBuilder::new();
        private.recursive(true).mode(0o700);
        private.create(self.data()).unwrap();
        fs::write(self.data().join("settings.json"), settings.to_string()).unwrap();
    }

    /// Commits everything in a new repository and returns the commit.
    pub fn git_init(&self, name: &str) -> String {
        self.git(name, &["init", "--quiet", "--initial-branch=main"]);
        self.commit(name)
    }

    pub fn commit(&self, name: &str) -> String {
        self.git(name, &["add", "."]);
        self.git(name, &["commit", "--quiet", "--message=Work"]);
        self.git(name, &["rev-parse", "HEAD"])
    }

    pub fn git(&self, name: &str, args: &[&str]) -> String {
        let mut command = self.command("git");
        let output = command.current_dir(self.path(name)).args(args).output();
        text(&succeeded(output.unwrap()).stdout).trim().to_owned()
    }

    /// Without the settings of whoever runs the tests.
    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        for (name, _) in std::env::vars_os() {
            let name = name.to_string_lossy().into_owned();
            if ["FLAB_", "OPENCODE", "GIT_"]
                .iter()
                .any(|prefix| name.starts_with(prefix))
            {
                command.env_remove(name);
            }
        }
        command
            .env("HOME", self.path("home"))
            // No test ever opens a real browser. There is no program with this name.
            .env("FLAB_BROWSER", self.path("no-browser"))
            // Nor does an agent look at a page with one.
            .env("FLAB_LOOK_BROWSER", "")
            // Nor a window or a dialog, unless a test names a stand-in for its program.
            .env("FLAB_APP", "")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            // Nor does a notification reach somebody's desktop.
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent")
            // Nor a real Claude Code.
            .env("FLAB_CLAUDE", "")
            // Empty, unless a test writes it.
            .env("GIT_CONFIG_GLOBAL", self.path("home/gitconfig"))
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("XDG_RUNTIME_DIR", self.path("home/runtime"));
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "Someone");
            command.env(format!("GIT_{role}_EMAIL"), "someone@example.com");
        }
        for kind in ["DATA", "CONFIG", "CACHE", "STATE"] {
            let name = kind.to_lowercase();
            command.env(format!("XDG_{kind}_HOME"), self.path("home").join(name));
        }
        // Nothing that a test starts reaches another computer.
        command.envs(flab_fake_model::OFFLINE);
        command.current_dir(self.path("home")).stdin(Stdio::null());
        command
    }

    pub fn try_flab(&self, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_flab"));
        command.args(args).output().unwrap()
    }

    pub fn flab(&self, args: &[&str]) -> String {
        text(&succeeded(self.try_flab(args)).stdout)
    }

    pub fn flab_json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.flab(&[args, &["--json"]].concat())).unwrap()
    }

    /// What `flab` says when it refuses.
    pub fn refusal(&self, args: &[&str]) -> String {
        let output = self.try_flab(args);
        assert!(!output.status.success(), "{args:?} was not refused");
        text(&output.stderr)
    }

    /// Starts a run with `flab run` and returns its id.
    pub fn start(&self) -> String {
        id(&self.flab_json(&["run", "shop", "Answer right"]))
    }

    /// Waits until a run is in this state, or finished with this result.
    pub fn wait_for(&self, run: &str, state: &str) -> Value {
        let mut last = Value::Null;
        wait_until(&format!("{run} to be {state}"), || {
            last = self.flab_json(&["show", run]);
            last["state"] == state || last["result"] == state
        });
        last
    }

    /// A runner that is still about to leave would read a record that a test shortens, and go on.
    pub fn wait_until_gone(&self, run: &str) {
        wait_until("the runner to be gone", || {
            !flab_runner::run::has_runner(&self.run_dir(run)).unwrap()
        });
    }

    pub fn serve(&self) -> Server {
        self.serve_with(&[])
    }

    pub fn serve_with(&self, args: &[&str]) -> Server {
        Server::start(self, args, &[])
    }

    /// Served as `command` starts it, which has to be a `flab` with no arguments of its own.
    pub fn serve_as(&self, mut command: Command) -> Server {
        command.args(Server::SERVE);
        Server::started(command)
    }

    /// With more variables than usual.
    pub fn serve_in(&self, args: &[&str], variables: &[(&str, &str)]) -> Server {
        Server::start(self, args, variables)
    }

    /// The code in a new link from `flab open`.
    pub fn code(&self) -> String {
        let link = self.flab_json(&["open", "--no-browser"]);
        let (_, code) = link["url"]
            .as_str()
            .unwrap()
            .split_once("#sign-in=")
            .unwrap();
        code.to_owned()
    }
}

/// Lets everything end by itself before the folder goes away.
impl Drop for Bench {
    fn drop(&mut self) {
        self.let_go();
        let folders = ["runs", "conversations"].map(|name| fs::read_dir(self.data().join(name)));
        for run in folders.into_iter().flatten().flatten().flatten() {
            let start = Instant::now();
            while flab_runner::run::has_runner(&run.path()).unwrap_or(false) {
                if start.elapsed() > Duration::from_secs(5) {
                    eprintln!("still running: {}", run.path().display());
                    break;
                }
                sleep(Duration::from_millis(10));
            }
        }
    }
}

/// `flab serve` on a free port. It ends when this is dropped.
pub struct Server {
    process: Child,
    pub address: String,
    pub token: String,
}

impl Server {
    fn start(bench: &Bench, args: &[&str], variables: &[(&str, &str)]) -> Self {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        command.args(Self::SERVE).args(args);
        command.envs(variables.iter().copied());
        Self::started(command)
    }

    const SERVE: [&str; 4] = ["serve", "--port=0", "--until-stdin-closes", "--json"];

    fn started(mut command: Command) -> Self {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut process = command.spawn().unwrap();
        let mut line = String::new();
        let mut stdout = BufReader::new(process.stdout.take().unwrap());
        stdout.read_line(&mut line).unwrap();
        let about: Value = serde_json::from_str(&line).unwrap();
        let url = about["url"].as_str().unwrap();
        Self {
            process,
            address: url.strip_prefix("http://").unwrap().to_owned(),
            token: fs::read_to_string(about["token_file"].as_str().unwrap()).unwrap(),
        }
    }

    /// `flab` without a command, as `command` starts it, and what it prints. It has to be told to
    /// stop when its stdin closes.
    pub fn alone(bench: &Bench, mut command: Command) -> (Self, BufReader<ChildStdout>) {
        command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut process = command.spawn().unwrap();
        let mut stdout = BufReader::new(process.stdout.take().unwrap());
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        let url = line.trim_end().strip_prefix("Flab is running at http://");
        let url = url.unwrap_or_else(|| panic!("it began with {line:?}"));
        let token = fs::read_to_string(bench.data().join("token")).unwrap();
        let server = Self {
            process,
            address: url.to_owned(),
            token,
        };
        (server, stdout)
    }

    /// What the system knows about its process.
    pub fn about(&self, name: &str) -> PathBuf {
        format!("/proc/{}/{name}", self.process.id()).into()
    }

    pub fn port(&self) -> &str {
        self.address.rsplit_once(':').unwrap().1
    }

    /// Asks for a file without any secret, as a browser does.
    pub fn file(&self, host: &str, path: &str) -> Answer {
        self.ask("GET", path, &[("Host", host)], None)
    }

    /// Exchanges the code of a link, as Flab's page does.
    pub fn sign_in(&self, code: &str) -> (u16, Value) {
        let host = format!("localhost:{}", self.port());
        let origin = format!("http://{host}");
        let headers = [("Host", host.as_str()), ("Origin", &origin)];
        let body = json!({"code": code});
        self.send("POST", "/api/sign-in", &headers, Some(&body))
    }

    /// Ends it the normal way: it exits by itself when its stdin closes.
    pub fn stop(mut self) {
        drop(self.process.stdin.take());
        assert!(self.process.wait().unwrap().success());
    }

    pub fn get(&self, path: &str) -> Value {
        let (status, body) = self.request("GET", path, None);
        assert_eq!(status, 200, "{path}: {body}");
        body
    }

    pub fn post(&self, path: &str, body: &Value) -> Value {
        let (status, answer) = self.request("POST", path, Some(body));
        assert_eq!(status, 200, "{path}: {answer}");
        answer
    }

    pub fn request(&self, method: &str, path: &str, body: Option<&Value>) -> (u16, Value) {
        let token = format!("Bearer {}", self.token);
        let headers = [("Host", self.address.as_str()), ("Authorization", &token)];
        self.send(method, path, &headers, body)
    }

    /// Sends exactly these headers.
    pub fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&Value>,
    ) -> (u16, Value) {
        let answer = self.ask(method, path, headers, body);
        let body = serde_json::from_str(&answer.body);
        (
            answer.status,
            body.unwrap_or_else(|_| panic!("not JSON: {answer:?}")),
        )
    }

    pub fn ask(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&Value>,
    ) -> Answer {
        let mut answer = Vec::new();
        let mut stream = self.open(method, path, headers, body);
        stream.read_to_end(&mut answer).unwrap();
        // A picture isn't text.
        let answer = String::from_utf8_lossy(&answer);
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        let (first, headers) = head.split_once("\r\n").unwrap();
        let headers = headers.lines().map(|line| line.split_once(": ").unwrap());
        Answer {
            status: first.split(' ').nth(1).unwrap().parse().unwrap(),
            headers: headers
                .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
                .collect(),
            body: body.to_owned(),
        }
    }

    /// Sends a request and doesn't wait for the answer. Dropping what it returns goes away.
    pub fn open(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: Option<&Value>,
    ) -> TcpStream {
        let body = body.map(Value::to_string).unwrap_or_default();
        self.open_with(method, path, headers, &body)
    }

    /// Sends exactly this text.
    pub fn open_with(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> TcpStream {
        let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
        for (name, value) in headers {
            request += &format!("{name}: {value}\r\n");
        }
        request += "Content-Type: application/json\r\n";
        request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let mut stream = TcpStream::connect(&self.address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        stream
    }

    /// Listens for events after a cursor.
    pub fn events(&self, last: Option<&str>) -> Events {
        self.events_with(&format!("Bearer {}", self.token), last)
    }

    /// The same for whoever sends this to say who they are.
    pub fn events_with(&self, authorization: &str, last: Option<&str>) -> Events {
        let mut headers = vec![
            ("Host", self.address.as_str()),
            ("Authorization", authorization),
        ];
        headers.extend(last.map(|last| ("Last-Event-ID", last)));
        let stream = self.open("GET", "/api/events", &headers, None);
        Events {
            lines: BufReader::new(stream),
        }
    }
}

#[derive(Debug)]
pub struct Answer {
    pub status: u16,
    /// With names in small letters.
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

/// Also when a test fails half way.
impl Drop for Server {
    fn drop(&mut self) {
        drop(self.process.stdin.take());
        let _ = self.process.wait();
    }
}

pub struct Events {
    lines: BufReader<TcpStream>,
}

#[derive(Debug, PartialEq)]
pub struct Event {
    pub kind: String,
    pub cursor: String,
    /// The id of what changed.
    pub about: String,
}

impl Events {
    /// Whether a comment, which says nothing, arrives within this time. WebKit needs one after the
    /// last event of a burst, or it holds that one back.
    pub fn comment_within(&mut self, time: Duration) -> bool {
        self.lines.get_ref().set_read_timeout(Some(time)).unwrap();
        let start = Instant::now();
        let mut line = String::new();
        let found = loop {
            line.clear();
            match self.lines.read_line(&mut line) {
                Ok(0) | Err(_) => break false,
                Ok(_) if line.starts_with(':') => break true,
                Ok(_) if start.elapsed() > time => break false,
                Ok(_) => {}
            }
        };
        let usual = Some(Duration::from_secs(30));
        self.lines.get_ref().set_read_timeout(usual).unwrap();
        found
    }

    /// The next one of this kind.
    pub fn next_of(&mut self, kind: &str) -> Event {
        loop {
            let event = self.next();
            if event.kind == kind {
                return event;
            }
        }
    }

    pub fn next(&mut self) -> Event {
        let (mut kind, mut cursor) = (String::new(), String::new());
        loop {
            let mut line = String::new();
            assert_ne!(self.lines.read_line(&mut line).unwrap(), 0, "it ended");
            // Anything else is part of the HTTP encoding.
            match line.trim_end().split_once(": ") {
                Some(("event", value)) => value.clone_into(&mut kind),
                Some(("id", value)) => value.clone_into(&mut cursor),
                Some(("data", value)) => {
                    let data: Value = serde_json::from_str(value).unwrap();
                    let about = data["ref"]["id"].as_str().unwrap_or_default();
                    // The fields can come in any order, but the data is the last one here.
                    return Event {
                        kind,
                        cursor,
                        about: about.to_owned(),
                    };
                }
                _ => {}
            }
        }
    }
}

pub fn write(text: &str) -> Value {
    json!({"run": format!("echo {text} > answer")})
}

/// A reviewer who approves this many times.
pub fn approve(times: usize) -> Value {
    vec![json!([{"say": "Looks good.\n\nOutcome: approved"}]); times].into()
}

pub fn id(thing: &Value) -> String {
    thing["ref"]["id"].as_str().unwrap().to_owned()
}

pub fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn succeeded(output: Output) -> Output {
    assert!(output.status.success(), "{}", text(&output.stderr));
    output
}

pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        let waited = start.elapsed();
        assert!(
            waited < Duration::from_secs(30),
            "waited too long for {what}"
        );
        sleep(Duration::from_millis(20));
    }
}
