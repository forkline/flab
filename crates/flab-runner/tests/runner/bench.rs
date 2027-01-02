//! A user with a repository, and a runner to try on it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

pub struct Bench {
    dir: TempDir,
    /// A home folder that isn't in `dir`.
    home: Option<TempDir>,
}

impl Bench {
    /// The repository has one commit, with `greeting.txt`.
    pub fn new() -> Self {
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
            home: None,
        };
        fs::create_dir(bench.repository()).unwrap();
        bench.git(&["init", "--quiet", "--initial-branch=main"]);
        // Git would do this in the background after a commit, while a test compares the files.
        bench.git(&["config", "maintenance.auto", "false"]);
        fs::write(bench.repository().join("greeting.txt"), "hello\n").unwrap();
        bench.git(&["add", "."]);
        bench.git(&["commit", "--quiet", "--message=First"]);
        bench
    }

    pub fn path(&self, name: &str) -> PathBuf {
        // Temporary folders are behind a symbolic link on some systems.
        self.dir.path().canonicalize().unwrap().join(name)
    }

    /// Gives it a home folder outside of all its other folders.
    pub fn move_home_away(&mut self) {
        self.home = Some(tempfile::tempdir().unwrap());
    }

    pub fn repository(&self) -> PathBuf {
        self.path("repository")
    }

    pub fn run_dir(&self) -> PathBuf {
        self.path("run")
    }

    /// What git says about the repository.
    pub fn ask_git(&self, args: &[&str]) -> String {
        let output = self.command("git").args(args).output().unwrap();
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    pub fn git(&self, args: &[&str]) {
        let status = self.command("git").args(args).status().unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// Runs in the repository, without the settings of whoever runs the tests.
    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.repository())
            .env(
                "HOME",
                self.home
                    .as_ref()
                    .map_or_else(|| self.path("home"), |home| home.path().to_owned()),
            )
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            // Nothing that a test starts reaches another computer.
            .envs(flab_fake_model::OFFLINE);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("OPENCODE") {
                command.env_remove(name);
            }
        }
        for role in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{role}_NAME"), "Someone");
            command.env(format!("GIT_{role}_EMAIL"), "someone@example.com");
        }
        command.env("XDG_RUNTIME_DIR", self.path("home/runtime"));
        for kind in ["DATA", "CONFIG", "CACHE", "STATE"] {
            let name = kind.to_lowercase();
            command.env(format!("XDG_{kind}_HOME"), self.path("home").join(name));
        }
        command
    }

    /// The command that starts the scripted engine.
    pub fn engine(&self, script: &Value) -> Vec<String> {
        let session = self.path("session.json").display().to_string();
        let agent = env!("CARGO_BIN_EXE_fake-acp-agent").to_owned();
        vec![agent, session, script.to_string()]
    }

    /// A stage for the scripted engine. `script` is a list of turns.
    pub fn stage(&self, script: Value, checks: Value) -> Value {
        json!({
            "repository": self.repository(),
            "commit": "main",
            "engine": self.engine(&script),
            "model": "fake/model",
            "prompt": "Do the task",
            "timeout_seconds": 20,
            "checks": checks,
        })
    }

    pub fn spawn(&self, stage: &Value) -> Child {
        let mut runner = self.runner(&["start"]).spawn().unwrap();
        let mut stdin = runner.stdin.take().unwrap();
        stdin.write_all(stage.to_string().as_bytes()).unwrap();
        runner
    }

    pub fn start(&self, stage: &Value) -> Value {
        report(self.spawn(stage))
    }

    pub fn resume(&self, args: &[&str]) -> Value {
        report(self.runner(&[&["resume"], args].concat()).spawn().unwrap())
    }

    pub fn show(&self) -> Value {
        report(self.runner(&["show"]).spawn().unwrap())
    }

    fn runner(&self, args: &[&str]) -> Command {
        let mut command = self.command(env!("CARGO_BIN_EXE_flab-runner"));
        command
            .args(args)
            .arg(self.run_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        command
    }

    pub fn read(&self, name: impl AsRef<Path>) -> String {
        fs::read_to_string(self.run_dir().join(name)).unwrap()
    }

    /// Skips lines that were cut short.
    pub fn events(&self) -> Vec<Value> {
        let lines = self.read("events.jsonl");
        let events = lines.lines().map(serde_json::from_str);
        events.filter_map(Result::ok).collect()
    }

    pub fn events_of(&self, kind: &str) -> Vec<Value> {
        let events = self.events().into_iter();
        events.filter(|event| event["type"] == kind).collect()
    }

    /// Every process that carries this run's marker.
    pub fn processes(&self) -> Vec<String> {
        let run_dir = self.run_dir();
        let marker = [b"FLAB_RUN_DIR=", run_dir.as_os_str().as_bytes(), b"\0"].concat();
        let mut found = Vec::new();
        for entry in fs::read_dir("/proc").unwrap().flatten() {
            let environment = fs::read(entry.path().join("environ")).unwrap_or_default();
            if environment.windows(marker.len()).any(|part| part == marker) {
                let command = fs::read(entry.path().join("cmdline")).unwrap_or_default();
                found.push(String::from_utf8_lossy(&command).replace('\0', " "));
            }
        }
        found
    }
}

/// Also when a test fails half way.
impl Drop for Bench {
    fn drop(&mut self) {
        if !self.processes().is_empty() {
            eprintln!("still running: {:?}", self.processes());
        }
    }
}

pub fn report(runner: Child) -> Value {
    let output = runner.wait_with_output().unwrap();
    assert!(output.status.success(), "the runner failed");
    serde_json::from_slice(&output.stdout).unwrap()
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

pub type Snapshot = BTreeMap<PathBuf, (Vec<u8>, u32, i64, i64)>;

/// Every file below a folder: its content, permissions and modification time.
pub fn snapshot(dir: &Path) -> Snapshot {
    let mut files = BTreeMap::new();
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let about = fs::symlink_metadata(&path).unwrap();
            let content = if about.is_dir() {
                folders.push(path.clone());
                Vec::new()
            } else if about.is_symlink() {
                fs::read_link(&path).unwrap().into_os_string().into_vec()
            } else {
                fs::read(&path).unwrap()
            };
            files.insert(
                path,
                (content, about.mode(), about.mtime(), about.mtime_nsec()),
            );
        }
    }
    files
}

/// The files and folders that aren't the same in both.
pub fn changed(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let differ = paths
        .into_iter()
        .filter(|path| before.get(*path) != after.get(*path));
    differ.map(|path| path.display().to_string()).collect()
}
