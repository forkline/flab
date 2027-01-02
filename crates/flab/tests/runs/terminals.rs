//! A terminal in the folder of a conversation, over HTTP and with a real `/bin/sh`.
//!
//! Nothing here stops a process. What stays behind ignores the hang-up, and ends by itself once the
//! test writes a file, or after a minute.

use std::fs;
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};

const VARIABLES: [(&str, &str); 7] = [
    ("SHELL", "/bin/sh"),
    // What `sh` reads when it starts. The person's own isn't for a test.
    ("ENV", ""),
    ("FLAB_AGENT_KEY", "leaked"),
    ("FLAB_AGENT_NOTE", "leaked"),
    ("CLAUDECODE", "leaked"),
    ("GIT_NAMESPACE", "leaked"),
    ("MINE", "kept"),
];

struct World {
    bench: Bench,
    server: Server,
    key: String,
    conversation: String,
}

impl World {
    /// A signed-in page and a conversation in a private copy whose turn has ended.
    fn new() -> Self {
        let bench = Bench::talking(&json!([[{"say": "Done."}]]));
        Self::on(bench, |bench| bench.serve_in(&[], &VARIABLES))
    }

    fn on(bench: Bench, serve: impl FnOnce(&Bench) -> Server) -> Self {
        let server = serve(&bench);
        let (status, key) = server.sign_in(&bench.code());
        assert_eq!(status, 200);
        let new = json!({"text": "Go", "key": "first", "product": "shop"});
        let conversation = id(&server.post("/api/conversations", &new));
        let path = format!("/api/conversations/{conversation}");
        wait_until("the end of the turn", || {
            let now = server.get(&path);
            now["state"] == "ready" && now["turn"] != 0
        });
        Self {
            bench,
            server,
            key: key["key"].as_str().unwrap().to_owned(),
            conversation,
        }
    }

    fn page(&self) -> Page<'_> {
        Page::signed_in(&self.server, &self.key)
    }

    fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        self.page().post(path, None, body)
    }

    fn open_answer(&self) -> (u16, Value) {
        let path = format!("/api/conversations/{}/terminals", self.conversation);
        self.post(&path, &json!({"columns": 80, "rows": 24}))
    }

    fn open(&self) -> String {
        let (status, terminal) = self.open_answer();
        assert_eq!(status, 200, "{terminal}");
        terminal["id"].as_str().unwrap().to_owned()
    }

    fn list(&self) -> Vec<Value> {
        let path = format!("/api/conversations/{}/terminals", self.conversation);
        let (status, list) = self.page().get(&path, None);
        assert_eq!(status, 200, "{list}");
        assert_eq!(list["most"], 8);
        list["terminals"].as_array().unwrap().clone()
    }

    fn enter(&self, terminal: &str, line: &str) {
        let path = format!("/api/terminals/{terminal}/input");
        let (status, answer) = self.post(&path, &json!({"data": format!("{line}\r")}));
        assert_eq!(status, 200, "{answer}");
    }

    fn close(&self, terminal: &str) -> Vec<Value> {
        let path = format!("/api/terminals/{terminal}/close");
        let (status, answer) = self.post(&path, &json!({}));
        assert_eq!(status, 200, "{answer}");
        answer["running"].as_array().unwrap().clone()
    }

    fn follow(&self, terminal: &str, from: u64) -> Stream {
        let path = format!("/api/terminals/{terminal}/output?from={from}");
        Stream {
            lines: BufReader::new(self.page().stream(&path)),
            text: String::new(),
            last: Value::Null,
        }
    }

    /// The shell's own id, as it says it.
    fn shell(&self, terminal: &str, stream: &mut Stream) -> u32 {
        self.enter(terminal, "echo shell-$$.");
        stream.number("shell-")
    }

    /// Leaves something in the background that ignores the hang-up, and returns its id.
    fn background(&self, terminal: &str, stream: &mut Stream) -> u32 {
        self.enter(
            terminal,
            "nohup sh -c 'i=0; while [ ! -e \"$HOME/stop\" ] && [ $i -lt 600 ]; do sleep 0.1; \
             i=$((i+1)); done' >/dev/null 2>&1 & echo behind-$!.",
        );
        stream.number("behind-")
    }

    fn let_it_end(&self, behind: u32) {
        fs::write(self.bench.path("home/stop"), "").unwrap();
        wait_until("it to end by itself", || !runs(behind));
    }
}

/// Whether a process with this id is there and not over. It only looks.
fn runs(pid: u32) -> bool {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let state = stat.rsplit_once(") ").map(|(_, rest)| rest);
    state.is_some_and(|rest| !rest.starts_with('Z'))
}

struct Stream {
    lines: BufReader<TcpStream>,
    /// All that it was given so far.
    text: String,
    /// The latest piece.
    last: Value,
}

impl Stream {
    /// The next piece, or nothing once the stream has ended.
    fn next(&mut self) -> Option<Value> {
        loop {
            let mut line = String::new();
            if self.lines.read_line(&mut line).unwrap() == 0 {
                return None;
            }
            let line = line.trim_end();
            // The end of the HTTP encoding.
            if line == "0" {
                return None;
            }
            if let Some(data) = line.strip_prefix("data: ") {
                let piece: Value = serde_json::from_str(data).unwrap();
                let bytes = STANDARD.decode(piece["data"].as_str().unwrap()).unwrap();
                self.text += &String::from_utf8_lossy(&bytes);
                self.last = piece.clone();
                return Some(piece);
            }
        }
    }

    fn until(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !there(self) {
            let read = self.next().is_some();
            assert!(
                read && start.elapsed() < Duration::from_secs(30),
                "waited for {what}, and got: {}",
                self.text
            );
        }
    }

    fn text(&mut self, wanted: &str) {
        self.until(wanted, |stream| stream.text.contains(wanted));
    }

    /// The number after `before`, which a `.` ends.
    fn number(&mut self, before: &str) -> u32 {
        let found = |text: &str| {
            text.split(before).skip(1).find_map(|rest| {
                let (number, _) = rest.split_once('.')?;
                number.parse().ok()
            })
        };
        self.until(before, |stream| found(&stream.text).is_some());
        found(&self.text).unwrap()
    }
}

/// The files below `folder` that have these letters.
fn files_with(folder: &Path, wanted: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_with(&path, wanted));
        } else {
            let bytes = fs::read(&path).unwrap_or_default();
            if bytes
                .windows(wanted.len())
                .any(|at| at == wanted.as_bytes())
            {
                found.push(path);
            }
        }
    }
    found
}

#[test]
fn the_persons_shell_works_in_the_private_copy() {
    let world = World::new();
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);

    let copy = world.bench.talk_dir(&world.conversation);
    let copy = fs::canonicalize(copy).unwrap();
    world.enter(&terminal, "echo \"in=$(pwd -P).\"");
    stream.text(&format!("in={}/", copy.display()));
    let about = &world.list()[0];
    assert_eq!(about["shell"], "/bin/sh");
    assert_eq!(about["title"], "sh");
    assert!(Path::new(about["folder"].as_str().unwrap()).starts_with(&copy));

    // The person's variables, without Flab's and an agent's.
    world.enter(
        &terminal,
        "echo \"got=$MINE,$TERM,$FLAB_AGENT_KEY$FLAB_AGENT_NOTE$CLAUDECODE$GIT_NAMESPACE.\"",
    );
    stream.text("got=kept,xterm-256color,.");

    // It is the child that Flab started, and has nothing of Flab's side of the terminal.
    let shell = world.shell(&terminal, &mut stream);
    let stat = fs::read_to_string(format!("/proc/{shell}/stat")).unwrap();
    let parent = stat.rsplit_once(") ").unwrap().1.split(' ').nth(1).unwrap();
    let flab = world.server.about("stat");
    let flab = flab.parent().unwrap().file_name().unwrap();
    assert_eq!(parent, flab.to_str().unwrap());
    world.enter(
        &terminal,
        "echo \"masters=$(ls -l /proc/$$/fd | grep -c ptmx).\"",
    );
    stream.text("masters=0.");

    world.enter(&terminal, "echo size=$(stty size).");
    stream.text("size=24 80.");
    let size = format!("/api/terminals/{terminal}/size");
    assert_eq!(
        world.post(&size, &json!({"columns": 100, "rows": 30})).0,
        200
    );
    stream.until("the new size", |stream| stream.last["columns"] == 100);
    world.enter(&terminal, "echo size=$(stty size).");
    stream.text("size=30 100.");

    world.enter(&terminal, "printf '\\033]0;my %s\\007' title");
    stream.until("the title", |stream| stream.last["title"] == "my title");
    assert_eq!(world.list()[0]["title"], "my title");

    // Nothing of it is written anywhere, so no conversation and no agent gets it. The history is
    // the shell's own.
    world.enter(&terminal, "unset HISTFILE; echo zqx-$((6*7))-jkw");
    stream.text("zqx-42-jkw");
    assert_eq!(
        files_with(&world.bench.data(), "zqx-42-jkw"),
        [""; 0].map(PathBuf::from)
    );

    assert_eq!(world.close(&terminal), [] as [Value; 0]);
    assert!(!runs(shell));
    assert_eq!(world.list(), [] as [Value; 0]);
}

#[test]
fn a_reload_and_a_second_window_show_the_same() {
    let world = World::new();
    let terminal = world.open();
    let mut first = world.follow(&terminal, 0);
    world.enter(&terminal, "echo one-$((1+1))");
    first.text("one-2");

    let mut second = world.follow(&terminal, 0);
    second.text("one-2");
    assert_eq!(second.last["replay"], true);
    world.enter(&terminal, "echo two-$((2+2))");
    first.text("two-4");
    second.text("two-4");
    assert_eq!(second.last.get("replay"), None);

    // From where it was, only what is new comes.
    let from = first.last["next"].as_u64().unwrap();
    let mut again = world.follow(&terminal, from);
    world.enter(&terminal, "echo three-$((3+3))");
    again.text("three-6");
    assert!(!again.text.contains("one-2"), "{}", again.text);

    // The other window learns that it was closed, and its stream ends.
    assert_eq!(world.close(&terminal), [] as [Value; 0]);
    second.until("the close", |stream| stream.last["closed"] != Value::Null);
    assert_eq!(second.last["closed"], json!({"running": []}));
    assert_eq!(second.next(), None);
    let path = format!("/api/terminals/{terminal}/output?from=0");
    assert_eq!(world.page().get(&path, None).0, 404);
}

#[test]
fn output_without_end_fills_no_memory_and_holds_nothing_up() {
    let world = World::new();
    let terminal = world.open();
    // Somebody who follows and never reads doesn't hold it up.
    let _asleep = world.follow(&terminal, 0);
    let memory = || {
        let status = fs::read_to_string(world.server.about("status")).unwrap();
        let line = status.lines().find(|line| line.starts_with("VmRSS:"));
        let kib = line.unwrap().split_whitespace().nth(1).unwrap();
        kib.parse::<u64>().unwrap() * 1024
    };
    let before = memory();
    let start = Instant::now();
    // The shell becomes `yes`, so it is the one that Flab started, and closing ends it.
    world.enter(&terminal, "exec yes");
    sleep(Duration::from_secs(3));

    let mut stream = world.follow(&terminal, 0);
    let first = stream.next().unwrap();
    let skipped = first["skipped"].as_u64().unwrap();
    assert!(skipped > 0, "{skipped}");
    let mut pieces = 1;
    let mut most = stream.text.len();
    let followed = Instant::now();
    while followed.elapsed() < Duration::from_secs(2) {
        let held = stream.text.len();
        stream.next().unwrap();
        most = most.max(stream.text.len() - held);
        pieces += 1;
    }
    let seconds = start.elapsed().as_secs_f64();
    let printed = stream.last["next"].as_u64().unwrap() as f64;
    let grown = memory().saturating_sub(before);
    let asked = Instant::now();
    assert_eq!(world.list().len(), 1);
    let answered = asked.elapsed();
    eprintln!(
        "endless output: {:.1} MiB/s printed, {pieces} pieces in 2 s, the largest of {most} bytes, \
         {:.1} MiB more memory, another request answered in {answered:?}",
        printed / seconds / (1 << 20) as f64,
        grown as f64 / (1 << 20) as f64,
    );
    assert!(printed / seconds < 10.0 * (1 << 20) as f64);
    assert!(most <= 256 * 1024);
    assert!(pieces <= 2 * 34 + 2);
    assert!(grown < 16 << 20);
    assert!(answered < Duration::from_secs(1));

    assert_eq!(world.close(&terminal), [] as [Value; 0]);
}

#[test]
fn closing_ends_the_shell_and_names_what_still_runs() {
    let world = World::new();
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);
    let shell = world.shell(&terminal, &mut stream);
    let behind = world.background(&terminal, &mut stream);

    let running = world.close(&terminal);
    let named = running.iter().find(|one| one["pid"] == behind);
    let named = named.unwrap_or_else(|| panic!("{behind} isn't in {running:?}"));
    let command = named["command"].as_str().unwrap();
    assert!(command.starts_with("sh -c "), "{command}");
    assert!(!running.iter().any(|one| one["pid"] == shell));
    assert!(!runs(shell), "the shell is still there");
    assert!(runs(behind), "what the shell left behind was stopped");
    world.let_it_end(behind);
}

#[test]
fn flab_closes_its_terminals_as_it_stops() {
    let world = World::new();
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);
    let shell = world.shell(&terminal, &mut stream);
    let behind = world.background(&terminal, &mut stream);

    let World { bench, server, .. } = world;
    server.stop();
    wait_until("the shell to be gone", || !runs(shell));
    assert!(runs(behind), "what the shell left behind was stopped");
    fs::write(bench.path("home/stop"), "").unwrap();
    wait_until("it to end by itself", || !runs(behind));
}

#[test]
fn deleting_the_conversation_closes_its_terminals() {
    let world = World::new();
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);
    let shell = world.shell(&terminal, &mut stream);
    let path = format!("/api/conversations/{}/delete", world.conversation);
    // Only looking at what would go closes nothing.
    let (status, look) = world.post(&path, &json!({}));
    assert_eq!(status, 200, "{look}");
    assert!(runs(shell));
    let (status, done) = world.post(&path, &json!({"sure": look["sure"]}));
    assert_eq!((status, &done["done"]), (200, &json!(true)), "{done}");
    assert!(!runs(shell));
    stream.until("the close", |stream| stream.last["closed"] != Value::Null);
    assert_eq!(world.list(), [] as [Value; 0]);
}

#[test]
fn there_is_a_limit_and_a_shell_that_ended_stays_until_it_is_closed() {
    let world = World::new();
    let all: Vec<_> = (0..8).map(|_| world.open()).collect();
    let (status, refused) = world.open_answer();
    assert_eq!(status, 409, "{refused}");
    assert!(refused["error"].as_str().unwrap().contains("8 terminals"));

    let terminal = &all[0];
    let mut stream = world.follow(terminal, 0);
    world.enter(terminal, "echo bye-$((1+1)); exit 3");
    stream.until("the end", |stream| stream.last["ended"] != Value::Null);
    assert!(stream.text.contains("bye-2"), "{}", stream.text);
    assert_eq!(stream.last["ended"], json!({"code": 3}));
    assert_eq!(world.list()[0]["ended"], json!({"code": 3}));
    let input = format!("/api/terminals/{terminal}/input");
    let (status, answer) = world.post(&input, &json!({"data": "ls\r"}));
    assert_eq!(status, 409, "{answer}");
    assert_eq!(world.close(terminal), [] as [Value; 0]);
    world.open();

    let long = "x".repeat(64 * 1024 + 1);
    let path = format!("/api/terminals/{}/input", all[1]);
    assert_eq!(world.post(&path, &json!({"data": long})).0, 400);
    let path = format!("/api/terminals/{}/size", all[1]);
    assert_eq!(world.post(&path, &json!({"columns": 0, "rows": 24})).0, 400);
    let path = "/api/conversations/none/terminals";
    assert_eq!(world.post(path, &json!({"columns": 80, "rows": 24})).0, 404);
}

#[test]
fn the_shell_heeds_signals_that_flab_ignores() {
    let bench = Bench::talking(&json!([[{"say": "Done."}]]));
    // As `nohup` or a script that starts it in the background leaves them.
    let mut command = bench.command("sh");
    command.args(["-c", "trap '' HUP QUIT; exec \"$0\" \"$@\""]);
    command.arg(env!("CARGO_BIN_EXE_flab")).envs(VARIABLES);
    let world = World::on(bench, |bench| bench.serve_as(command));
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);
    world.enter(
        &terminal,
        "echo ignored=$(( 0x$(awk '/^SigIgn/ {print $2}' /proc/self/status) & 7 )).",
    );
    stream.text("ignored=0.");
    assert_eq!(world.close(&terminal), [] as [Value; 0]);
}

/// Whoever can do one of these runs commands with the person's account, or reads what they typed.
#[test]
fn only_flabs_own_page_has_terminals() {
    let world = World::new();
    let terminal = world.open();
    let mut stream = world.follow(&terminal, 0);
    let shell = world.shell(&terminal, &mut stream);

    let list = format!("/api/conversations/{}/terminals", world.conversation);
    let of = |what: &str| format!("/api/terminals/{terminal}/{what}");
    let ways = [
        ("GET", list.clone(), Value::Null),
        ("POST", list, json!({"columns": 80, "rows": 24})),
        ("GET", of("output?from=0"), Value::Null),
        ("POST", of("input"), json!({"data": "echo in-$((1+1))\r"})),
        ("POST", of("size"), json!({"columns": 10, "rows": 10})),
        ("POST", of("close"), json!({})),
    ];
    let host = format!("localhost:{}", world.server.port());
    let origin = format!("http://{host}");
    let key = format!("Bearer {}", world.key);
    let token = format!("Bearer {}", world.server.token);
    let agent = crate::agents::Held::new();
    let agents_server = agent.bench.serve();
    let agents_key = format!("Bearer {}", agent.key());
    for (method, path, body) in &ways {
        let body = (!body.is_null()).then_some(body);
        let refused = |headers: &[(&str, &str)], expected: u16| {
            let (status, answer) = world.server.send(method, path, headers, body);
            assert_eq!(status, expected, "{method} {path} {headers:?}: {answer}");
        };
        // A tool, also one of Flab's own.
        for tool in ["acme/evil", "flab/conversation", "flab"] {
            let headers = [
                ("Host", host.as_str()),
                ("Origin", &origin),
                ("Authorization", &key),
                ("Flab-Claimed-Tool", tool),
            ];
            refused(&headers, 403);
        }
        // A program with the token, such as a script or a command.
        refused(&[("Host", &host), ("Authorization", &token)], 403);
        // Another web page, and a name that was made to point here.
        let headers = [
            ("Host", host.as_str()),
            ("Origin", "http://evil.example"),
            ("Authorization", &key),
        ];
        refused(&headers, 403);
        let headers = [("Host", "evil.example"), ("Authorization", key.as_str())];
        refused(&headers, 403);
        refused(&[("Host", &host)], 401);
        // The key of an agent that works in a run right now, where it counts.
        let headers = [
            ("Host", agents_server.address.as_str()),
            ("Authorization", &agents_key),
        ];
        let (status, answer) = agents_server.send(method, path, &headers, body);
        assert_eq!(status, 403, "{method} {path}: {answer}");
    }

    // None of it did anything.
    let about = &world.list();
    assert_eq!((about.len(), &about[0]["columns"]), (1, &json!(80)));
    world.enter(&terminal, "echo after-$((2+2))");
    stream.text("after-4");
    assert!(!stream.text.contains("in-2"), "{}", stream.text);
    assert!(runs(shell));
}
