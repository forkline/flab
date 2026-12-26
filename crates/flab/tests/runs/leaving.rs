//! Running your end of the day when you finish: `flab eod`, how far it is, what `flab serve` asks on
//! Ctrl+C, and the line about a day that ended without it.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::process::{Child, ChildStdout, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use rustix::process::{Pid, Signal, kill_process};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};

const DONE: &str = "Done. You can close your laptop.";

/// A person who talks to an engine that follows these turns, with eod set up.
fn set_up(turns: &Value) -> Bench {
    let bench = Bench::talking(turns);
    let own = json!({
        "message": "/eod", "engine": "opencode", "place": "empty",
        "set_by": {"who": "person", "through": "page"}, "set_at": "2026-01-01T00:00:00Z",
    });
    bench.write("home/data/flab/automations/eod.json", &own.to_string());
    bench
}

fn say_done() -> Value {
    json!([[{"say": "Summed up."}], [{"say": "Again."}]])
}

fn conversations(bench: &Bench) -> Vec<Value> {
    let all = bench.flab_json(&["conversations"]);
    all["conversations"].as_array().unwrap().clone()
}

#[test]
fn flab_eod_runs_it_once_a_day_and_follows_it_to_its_end() {
    let bench = set_up(&say_done());
    let said = bench.flab(&["eod"]);
    for part in [
        "eod sends this to opencode, in an empty folder:\n> /eod\n",
        "Summed up.",
        DONE,
    ] {
        assert!(said.contains(part), "{part} is not in {said}");
    }
    let again = bench.flab(&["eod"]);
    assert!(again.contains("eod was started today at "), "{again}");
    assert!(again.contains(DONE), "{again}");
    assert!(!again.contains("eod sends"), "{again}");
    let all = conversations(&bench);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["title"], "End of the day");
    assert_eq!(
        all[0]["started_by"],
        json!({"who": "account", "through": "command"})
    );
}

#[test]
fn flab_eod_is_refused_where_a_conversation_cant_be_begun() {
    let bench = set_up(&say_done());
    let run = bench.path("home/data/flab/runs/inside");
    fs::create_dir_all(&run).unwrap();
    for (name, value) in [
        ("FLAB_IN_TOOL", "yes"),
        ("FLAB_RUN_DIR", run.to_str().unwrap()),
    ] {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        let output = command.arg("eod").env(name, value).output().unwrap();
        assert!(!output.status.success(), "{name}");
        let why = String::from_utf8(output.stderr).unwrap();
        assert!(why.contains("a person") || why.contains("inside"), "{why}");
    }
    assert_eq!(conversations(&bench), Vec::<Value>::new());
}

#[test]
fn flab_eod_says_that_it_isnt_set_up() {
    let bench = Bench::talking(&say_done());
    let why = bench.refusal(&["eod"]);
    assert!(why.contains("eod isn't set up"), "{why}");
    assert_eq!(conversations(&bench), Vec::<Value>::new());
}

/// `flab eod`, read line by line as it goes.
struct Following {
    process: Child,
    lines: BufReader<ChildStdout>,
    said: String,
}

impl Following {
    fn start(bench: &Bench) -> Self {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        let mut process = command.arg("eod").stdout(Stdio::piped()).spawn().unwrap();
        let lines = BufReader::new(process.stdout.take().unwrap());
        Self {
            process,
            lines,
            said: String::new(),
        }
    }

    fn until(&mut self, text: &str) {
        while !self.said.contains(text) {
            let read = self.lines.read_line(&mut self.said).unwrap();
            assert!(read > 0, "{text} never came: {}", self.said);
        }
    }
}

#[test]
fn what_it_asks_is_answered_from_another_terminal() {
    let bench = set_up(&json!([[
        {"request": {"toolCallId": "1", "title": "rm notes", "kind": "execute"}},
        "answered",
    ]]));
    let mut eod = Following::start(&bench);
    eod.until(" once\n");
    assert!(
        eod.said.contains("Don't close your laptop yet."),
        "{}",
        eod.said
    );
    assert!(eod.said.contains("It asks (r1): rm notes"), "{}", eod.said);
    let id = conversations(&bench)[0]["ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    bench.flab(&["allow", &id, "once"]);
    eod.until(DONE);
    assert!(eod.process.wait().unwrap().success());
}

#[test]
fn flab_eod_fails_if_the_engine_does() {
    let bench = set_up(&json!([[{"fail": "no more money"}]]));
    let output = bench.try_flab(&["eod"]);
    assert!(!output.status.success());
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(said.contains("It failed: "), "{said}");
    assert!(said.contains("no more money"), "{said}");
    assert!(!said.contains(DONE), "{said}");
}

fn today(server: &Server, page: &Page) -> Value {
    let _ = server;
    let (status, day) = page.get("/api/end-of-day", None);
    assert_eq!(status, 200, "{day}");
    day["today"].clone()
}

fn press(page: &Page) {
    let (_, day) = page.get("/api/end-of-day", None);
    let body = json!({"press": day["press"], "set_at": day["own"]["set_at"]});
    let (status, answer) = page.post("/api/end-of-day/start", None, &body);
    assert_eq!(status, 200, "{answer}");
}

#[test]
fn it_is_done_only_when_nothing_of_it_works_any_more() {
    let bench = set_up(&json!([]));
    let agent = |status: &str| {
        json!({"send": ["opencode/session/child_update", {
            "rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
            "title": "a", "type": "status", "status": status,
        }]})
    };
    let commands = |commands: &[&str]| {
        json!({"send": ["session/update", {"sessionId": "s1", "update": {
            "sessionUpdate": "session_info_update",
            "_meta": {"flab/running": {"by_itself": false, "commands": commands}},
        }}]})
    };
    let wait = |name: &str| json!({"until_exists": bench.path(name)});
    let turns = json!([
        [
            {"say": "Started one."},
            agent("running"),
            "end_turn",
            // It can be asked whether anything still works, as OpenCode can.
            {"busy": true},
            wait("agent"),
            commands(&["sleep 1"]),
            agent("completed"),
            wait("command"),
            commands(&[]),
            {"busy": false},
        ],
    ]);
    // Somebody else's conversation, which stays at work.
    let other = json!([[wait("other")]]);
    bench.change_settings(|settings| {
        let mut engine = settings["engines"]["opencode"].clone();
        engine[2] = turns.to_string().into();
        let mut second = engine.clone();
        second[1] = json!(bench.path("second.json"));
        second[2] = other.to_string().into();
        settings["engines"]["opencode"] = engine;
        settings["engines"]["second"] = second;
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    server.post(
        "/api/conversations",
        &json!({"text": "Look", "engine": "second", "key": "other"}),
    );
    press(&page);
    wait_until("the turn to end while its agent works", || {
        let now = today(&server, &page);
        let id = now["conversation"]["id"].as_str().unwrap();
        let own = server.get(&format!("/api/conversations/{id}"));
        own["answered"].is_string()
    });
    let now = today(&server, &page);
    assert_eq!(now["state"], "working", "{now}");
    assert_eq!(now["others"], 1, "{now}");
    fs::write(bench.path("agent"), "").unwrap();
    let id = now["conversation"]["id"].as_str().unwrap();
    wait_until("the agent to end while a command runs", || {
        let own = server.get(&format!("/api/conversations/{id}"));
        own["runs_on"]["commands"] == json!(["sleep 1"]) && own["agents"][1]["state"] == "done"
    });
    assert_eq!(today(&server, &page)["state"], "working");
    fs::write(bench.path("command"), "").unwrap();
    wait_until("done", || today(&server, &page)["state"] == "done");
    fs::write(bench.path("other"), "").unwrap();
    wait_until("the other one", || today(&server, &page)["others"] == 0);
}

#[test]
fn an_engine_that_cant_be_asked_about_its_agents_doesnt_leave_it_at_working() {
    let bench = set_up(&json!([]));
    let turns = json!([[
        {"say": "Started one."},
        {"send": ["opencode/session/child_update", {
            "rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
            "title": "a", "type": "status", "status": "running",
        }]},
    ]]);
    bench.change_settings(|settings| {
        settings["engines"]["opencode"][2] = turns.to_string().into();
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    press(&page);
    wait_until("the answer", || {
        today(&server, &page)["state"] == "answered"
    });
}

/// `flab serve` in a terminal of its own, as a person starts it. It is stopped through this handle
/// if a test leaves it.
struct Terminal {
    process: Child,
    master: File,
    said: Arc<Mutex<String>>,
}

impl Terminal {
    fn serve(bench: &Bench) -> Self {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap();
        let slave = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(rustix::fs::OFlags::NOCTTY.bits().cast_signed())
            .open(name.to_str().unwrap())
            .unwrap();
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        command.args(["serve", "--port=0"]);
        command.stdin(slave.try_clone().unwrap());
        command.stdout(slave.try_clone().unwrap());
        command.stderr(slave);
        let process = command.spawn().unwrap();
        // It holds the other end open, and reading would never end.
        drop(command);
        let master = File::from(master);
        let said = Arc::new(Mutex::new(String::new()));
        let (mut from, into) = (master.try_clone().unwrap(), said.clone());
        thread::spawn(move || {
            let mut part = [0; 1024];
            while let Ok(read @ 1..) = from.read(&mut part) {
                let text = String::from_utf8_lossy(&part[..read]).replace('\r', "");
                into.lock().unwrap().push_str(&text);
            }
        });
        let terminal = Self {
            process,
            master,
            said,
        };
        terminal.until("Programs need the token");
        terminal
    }

    fn said(&self) -> String {
        self.said.lock().unwrap().clone()
    }

    fn until(&self, text: &str) {
        wait_until(text, || self.said().contains(text));
    }

    /// What Ctrl+C sends, only to the process that this test started.
    fn signal(&self, signal: Signal) {
        kill_process(Pid::from_child(&self.process), signal).unwrap();
    }

    fn answer(&mut self, line: &str) {
        writeln!(self.master, "{line}").unwrap();
    }

    fn ended(mut self) -> String {
        wait_until("flab serve to stop", || {
            self.process.try_wait().unwrap().is_some()
        });
        assert!(self.process.wait().unwrap().success(), "{}", self.said());
        self.said()
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // As a service manager stops it, which never asks.
        if let Ok(None) = self.process.try_wait() {
            self.signal(Signal::TERM);
            let _ = self.process.wait();
        }
    }
}

const QUESTION: &str = "eod hasn't run today. Run it before Flab stops? [Y/n] ";

/// Something was done in Flab today.
fn worked(bench: &Bench) {
    bench.flab(&["add", "Look at the totals"]);
}

#[test]
fn ctrl_c_asks_and_yes_runs_it_before_flab_stops() {
    for yes in ["y", ""] {
        let bench = set_up(&say_done());
        worked(&bench);
        let mut serve = Terminal::serve(&bench);
        serve.signal(Signal::INT);
        serve.until(QUESTION);
        serve.answer(yes);
        let said = serve.ended();
        assert!(said.contains(DONE), "{said}");
        assert_eq!(conversations(&bench).len(), 1);
        // It ran today, so nothing is asked any more.
        let serve = Terminal::serve(&bench);
        serve.signal(Signal::INT);
        let said = serve.ended();
        assert!(!said.contains(QUESTION), "{said}");
    }
}

#[test]
fn ctrl_c_with_no_stops_without_it() {
    let bench = set_up(&say_done());
    worked(&bench);
    let mut serve = Terminal::serve(&bench);
    serve.signal(Signal::INT);
    serve.until(QUESTION);
    serve.answer("n");
    serve.ended();
    assert_eq!(conversations(&bench), Vec::<Value>::new());
}

#[test]
fn a_second_ctrl_c_stops_at_once_and_what_runs_goes_on() {
    let bench = set_up(&json!([[Bench::wait_step(), {"say": "Summed up."}]]));
    worked(&bench);
    let serve = Terminal::serve(&bench);
    serve.signal(Signal::INT);
    serve.until(QUESTION);
    serve.signal(Signal::INT);
    serve.ended();
    assert_eq!(conversations(&bench), Vec::<Value>::new());

    let mut serve = Terminal::serve(&bench);
    serve.signal(Signal::INT);
    serve.until(QUESTION);
    serve.answer("y");
    serve.until("Working. Don't close your laptop yet.");
    serve.signal(Signal::INT);
    let said = serve.ended();
    assert!(!said.contains(DONE), "{said}");
    // Its runner doesn't belong to `flab serve`.
    bench.let_go();
    wait_until("its end", || conversations(&bench)[0]["state"] == "ready");
    assert!(conversations(&bench)[0]["answered"].is_string());
}

#[test]
fn nothing_is_asked_without_a_terminal_on_sigterm_or_on_a_day_without_work() {
    let bench = set_up(&say_done());
    // Nothing was done today.
    let serve = Terminal::serve(&bench);
    serve.signal(Signal::INT);
    assert!(!serve.ended().contains(QUESTION));

    worked(&bench);
    let serve = Terminal::serve(&bench);
    serve.signal(Signal::TERM);
    assert!(!serve.ended().contains(QUESTION));

    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command.args(["serve", "--port=0"]).stdout(Stdio::piped());
    let mut process = command.spawn().unwrap();
    let mut out = BufReader::new(process.stdout.take().unwrap());
    let mut said = String::new();
    while !said.contains("Programs need the token") {
        assert!(out.read_line(&mut said).unwrap() > 0, "{said}");
    }
    kill_process(Pid::from_child(&process), Signal::INT).unwrap();
    out.read_to_string(&mut said).unwrap();
    assert!(process.wait().unwrap().success());
    assert!(!said.contains(QUESTION), "{said}");
    assert_eq!(conversations(&bench), Vec::<Value>::new());
}

#[test]
fn the_day_that_ended_without_it_is_said_until_dismissed() {
    let bench = set_up(&say_done());
    worked(&bench);
    // As if that was yesterday.
    let yesterday = Timestamp::now() - SignedDuration::from_hours(24);
    let index = rusqlite::Connection::open(bench.data().join("flab.db")).unwrap();
    let at = serde_json::to_string(&yesterday).unwrap();
    index.execute("UPDATE change SET at = ?", [at]).unwrap();
    drop(index);
    let day = yesterday.to_zoned(TimeZone::system()).date().to_string();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let missed = |page: &Page| page.get("/api/end-of-day", None).1["missed"].clone();
    assert_eq!(missed(&page), day.as_str());
    let body = json!({"day": day});
    let (status, answer) = page.post("/api/end-of-day/dismiss", Some("flab/day-end"), &body);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = server.request("POST", "/api/end-of-day/dismiss", Some(&body));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post("/api/end-of-day/dismiss", None, &body);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(missed(&page), Value::Null);
    server.stop();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(missed(&page), Value::Null);
}

/// Sets it through the page, with a time so many minutes ago, which had passed by then. In a time
/// zone where it is about midday now, so that this is a time of today at any hour.
fn set_passed(page: &Page, minutes_ago: i64) {
    let now = Timestamp::now();
    let ahead = 12 - now.to_zoned(TimeZone::UTC).hour();
    // The sign in these names is the other way round.
    let zone = format!("Etc/GMT{:+}", -ahead);
    let due = now - SignedDuration::from_mins(minutes_ago);
    let due = due.to_zoned(TimeZone::get(&zone).unwrap());
    let new = json!({
        "message": "/eod", "engine": "opencode", "place": "empty",
        "time": {"at": format!("{:02}:{:02}", due.hour(), due.minute()), "timezone": zone,
                 "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]},
    });
    let (status, answer) = page.post("/api/end-of-day", None, &new);
    assert_eq!(status, 200, "{answer}");
}

#[test]
fn a_time_that_had_passed_at_saving_is_said() {
    let bench = set_up(&say_done());
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    set_passed(&page, 2);
    let (_, day) = page.get("/api/end-of-day", None);
    assert!(day["passed"].is_string(), "{day}");
    assert!(day.get("refused").is_none(), "{day}");
    press(&page);
    let (_, day) = page.get("/api/end-of-day", None);
    assert!(day.get("passed").is_none(), "{day}");
}

#[test]
fn a_start_that_came_to_nothing_stays_until_it_runs_or_is_put_away() {
    let bench = set_up(&say_done());
    // An engine that the settings no longer have, once it was set.
    let file = bench.data().join("automations/eod.json");
    let own = fs::read_to_string(&file).unwrap();
    fs::write(&file, own.replace("\"opencode\"", "\"reviewer\"")).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    bench.change_settings(|settings| {
        settings["engines"]
            .as_object_mut()
            .unwrap()
            .remove("reviewer");
    });
    let body = |page: &Page| {
        let (_, day) = page.get("/api/end-of-day", None);
        json!({"press": day["press"], "set_at": day["own"]["set_at"]})
    };
    let refused = |page: &Page| page.get("/api/end-of-day", None).1["refused"].clone();
    let fail = |page: &Page| {
        let (status, _) = page.post("/api/end-of-day/start", None, &body(page));
        assert_ne!(status, 200);
    };
    fail(&page);
    assert!(refused(&page)["why"].is_string(), "{}", refused(&page));
    let (status, _) = page.post(
        "/api/end-of-day/dismiss-start",
        Some("flab/day-end"),
        &json!({}),
    );
    assert_eq!(status, 403);
    let (status, answer) = page.post("/api/end-of-day/dismiss-start", None, &json!({}));
    assert_eq!(status, 200, "{answer}");
    assert_eq!(refused(&page), Value::Null);
    // Another one is another reason to say it.
    fail(&page);
    assert!(refused(&page).is_object());
}

#[test]
fn it_does_not_start_by_time_an_engine_that_stopped_asking() {
    let bench = set_up(&say_done());
    let flab = std::path::Path::new(env!("CARGO_BIN_EXE_flab"));
    let claude = flab.with_file_name("examples").join("fake-claude");
    let turn = json!([{"say": "Done."}]);
    let script = json!({"mode": "acceptEdits", "turns": [turn, turn]});
    bench.write("claude/script.json", &script.to_string());
    bench.change_settings(|settings| {
        let script = format!("FAKE_CLAUDE={}", bench.path("claude").display());
        settings["engines"]["claude"] =
            json!(["env", script, flab, "claude-acp", "--claude", claude]);
    });
    bench.flab(&["talk", "Go", "--engine", "claude"]);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let due = (Timestamp::now() - SignedDuration::from_mins(1)).to_zoned(TimeZone::UTC);
    let own = json!({
        "message": "/eod", "engine": "claude", "place": "empty",
        "set_at": "2026-01-01T00:00:00Z", "asked_before_changes": true,
        "time": {"at": format!("{:02}:{:02}", due.hour(), due.minute()), "timezone": "UTC",
                 "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]},
    });
    bench.write("home/data/flab/automations/eod.json", &own.to_string());
    let mut why = Value::Null;
    wait_until("why it didn't", || {
        why = page.get("/api/end-of-day", None).1["last"]["why"].clone();
        why.is_string()
    });
    assert!(
        why.as_str()
            .unwrap()
            .contains("changed files without asking"),
        "{why}"
    );
    let (_, day) = page.get("/api/end-of-day", None);
    assert_eq!(day["last_mode"]["asks"], "files", "{day}");
    assert_eq!(day["refused"]["why"], why);
    // By hand it starts, and says the same as where a conversation is begun.
    let said = bench.flab(&["eod"]);
    assert!(
        said.contains("Last time: Changes files without asking."),
        "{said}"
    );
}
