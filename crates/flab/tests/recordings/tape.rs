//! Stands where an engine stands, between Flab and it. It keeps what a real engine says, and says it
//! again later without that engine. The tests in `main.rs` use it.
//!
//! It gets the arguments of the engine, and these variables:
//!
//! - `FLAB_TAPE`: the file of the recording.
//! - `FLAB_TAPE_ENGINE`: the real engine. With it, that one is started, and each line of both sides
//!   is added to the file, with `>` for what Flab said and `<` for what the engine said. Without it,
//!   the file is played.
//! - `FLAB_TAPE_ROOT`: the folder of the test, which a recording calls `{dir}`.

#[path = "lines.rs"]
mod lines;

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio, exit};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use std::{env, io};

use serde_json::{Value, json};

use lines::{Entry, kind};

/// How long it waits for what Flab said at this point of the recording. Shorter than a test waits,
/// so that the test can say what was missing.
const LIMIT: Duration = Duration::from_secs(20);

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let file = env::var("FLAB_TAPE").expect("the file of the recording");
    match env::var_os("FLAB_TAPE_ENGINE") {
        Some(engine) => record(&engine, &args, &file),
        None => play(&args, &file),
    }
}

/// Passes everything on, and keeps a copy. The engine ends when its input closes, as it does when
/// Flab talks to it itself.
fn record(engine: &std::ffi::OsStr, args: &[String], file: &str) {
    let tape = OpenOptions::new().create(true).append(true).open(file);
    let tape = Arc::new(Mutex::new(tape.expect("the file of the recording")));
    let mut child = Command::new(engine)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the engine starts");
    let mut input = child.stdin.take().expect("it was piped");
    let output = BufReader::new(child.stdout.take().expect("it was piped"));
    let kept = tape.clone();
    // It is kept before it is passed on, so that what the other side says then comes after it.
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            keep(&kept, '>', &line);
            if writeln!(input, "{line}").is_err() {
                break;
            }
        }
    });
    for line in output.lines().map_while(Result::ok) {
        keep(&tape, '<', &line);
        let mut out = io::stdout().lock();
        if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
    let status = child.wait().expect("the engine is its child");
    exit(status.code().unwrap_or(1));
}

fn keep(tape: &Mutex<File>, side: char, line: &str) {
    let mut tape = tape.lock().expect("no panic while locked");
    writeln!(tape, "{side}{line}").expect("the recording can be written");
}

/// Says what the engine said, each time after Flab said what it had said by then.
fn play(args: &[String], file: &str) {
    let text = fs::read_to_string(file).expect("the file of the recording");
    let mut all = text.lines().map(serde_json::from_str::<Entry>);
    let first = all.next().expect("a first line").expect("the first line");
    let Entry::Of { version, .. } = first else {
        panic!("the first line of {file} doesn't say what it is of");
    };
    if args == ["--version"] {
        println!("{version}");
        return;
    }
    let after = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).cloned()
    };
    // Claude Code gets the id of its session from whoever starts it.
    let session = after("--session-id").or_else(|| after("--resume"));
    let root = env::var("FLAB_TAPE_ROOT").expect("the folder of the test");
    let filled = |line: &Value| {
        let mut text = line.to_string().replace("{dir}", &root);
        if let Some(session) = &session {
            text = text.replace("{session}", session);
            text = text.replace("{short}", &session[..8]);
        }
        serde_json::from_str::<Value>(&text).expect("it is JSON with these words too")
    };
    let said = reading();
    let mut waiting = VecDeque::new();
    // The ids that Flab gave its requests, by those that the recording has.
    let mut ids = HashMap::new();
    for entry in all {
        match entry.expect("a line of a recording") {
            Entry::Of { .. } => panic!("{file} has two beginnings"),
            Entry::Flab { flab, id } => {
                let got = wait(&flab, &mut waiting, &said);
                if let Some(id) = id {
                    ids.insert(id.to_string(), got["id"].clone());
                }
                if got["method"] == "session/new" {
                    connect(&got["params"]["mcpServers"]);
                }
            }
            Entry::Engine { mut engine } => {
                let theirs = answers(&engine).and_then(|id| ids.get(&id.to_string()));
                if let Some(id) = theirs {
                    engine["id"] = id.clone();
                }
                let mut out = io::stdout().lock();
                writeln!(out, "{}", filled(&engine)).expect("Flab reads");
                out.flush().expect("Flab reads");
            }
        }
    }
    // Like an engine, it stays until its input closes.
    while said.recv().is_ok() {}
}

/// The id of the request of Flab's that this line of an engine answers.
fn answers(line: &Value) -> Option<&Value> {
    let is_answer = line["method"].is_null() && line["type"].is_null();
    (is_answer && !line["id"].is_null()).then(|| &line["id"])
}

/// What Flab says, as it comes.
fn reading() -> Receiver<Value> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let value = serde_json::from_str(&line).unwrap_or(Value::Null);
            if sender.send(value).is_err() {
                break;
            }
        }
    });
    receiver
}

/// The next of this kind. What came before it waits for its place in the recording.
fn wait(wanted: &str, waiting: &mut VecDeque<Value>, said: &Receiver<Value>) -> Value {
    if let Some(at) = waiting.iter().position(|one| kind(one) == wanted) {
        return waiting.remove(at).expect("it is there");
    }
    loop {
        let Ok(got) = said.recv_timeout(LIMIT) else {
            let others: Vec<_> = waiting.iter().map(kind).collect();
            eprintln!("tape: Flab didn't say {wanted:?}, and said {others:?} instead");
            exit(1);
        };
        if kind(&got) == wanted {
            return got;
        }
        waiting.push_back(got);
    }
}

/// Lists Flab's operations, as the engine did, so that Flab doesn't wait for it.
fn connect(servers: &Value) {
    let server = &servers[0];
    let Some(command) = server["command"].as_str() else {
        return;
    };
    let mut command = Command::new(command);
    let args = server["args"].as_array().into_iter().flatten();
    command.args(args.filter_map(Value::as_str));
    for variable in server["env"].as_array().into_iter().flatten() {
        let text = |name: &str| variable[name].as_str().unwrap_or_default();
        command.env(text("name"), text("value"));
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut process = command.spawn().expect("Flab's server starts");
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "tape", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let request =
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {"_meta": meta}});
    let mut input = process.stdin.take().expect("it was piped");
    writeln!(input, "{request}").expect("it reads");
    let mut answer = String::new();
    let mut output = BufReader::new(process.stdout.take().expect("it was piped"));
    output.read_line(&mut answer).expect("it answers");
    // It ends by itself then.
    drop(input);
    let _ = process.wait();
}
