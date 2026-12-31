//! Your own end of the day, run when you finish or at a time. See `docs/decisions/0021-triggers-in-products.md#one-of-your-own`.

use std::fs;
use std::path::Path;
use std::thread;

use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};

/// An engine that lists one command and answers.
fn talking() -> Bench {
    let commands = json!({
        "sessionUpdate": "available_commands_update",
        "availableCommands": [{"name": "eod"}],
    });
    let turn = json!([
        {"send": ["session/update", {"sessionId": "s1", "update": commands}]},
        {"say": "Done."},
    ]);
    Bench::talking(&vec![turn; 8].into())
}

fn own(message: &str) -> Value {
    json!({"message": message, "engine": "opencode", "place": "empty"})
}

fn read(page: &Page) -> Value {
    let (status, day) = page.get("/api/end-of-day", None);
    assert_eq!(status, 200, "{day}");
    day
}

fn set(page: &Page, new: &Value) -> Value {
    let (status, answer) = page.post("/api/end-of-day", None, new);
    assert_eq!(status, 200, "{answer}");
    read(page)
}

fn press(page: &Page, day: &Value) -> (u16, Value) {
    let body = json!({"press": day["press"], "set_at": day["own"]["set_at"]});
    page.post("/api/end-of-day/start", None, &body)
}

fn conversations(server: &Server) -> Vec<Value> {
    let all = server.get("/api/conversations");
    all["conversations"].as_array().unwrap().clone()
}

#[test]
fn only_a_person_on_the_page_reads_writes_and_starts_it() {
    let bench = talking();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let day = set(&page, &own("/eod"));
    let body = json!({"press": 0, "set_at": day["own"]["set_at"]});
    // A tool can't even read it: it is what the person wrote.
    let (status, _) = page.get("/api/end-of-day", Some("flab/day-end"));
    assert_eq!(status, 403);
    for (path, body) in [
        ("/api/end-of-day", own("rm -rf")),
        ("/api/end-of-day/remove", json!({})),
        ("/api/end-of-day/start", body),
    ] {
        let (status, answer) = page.post(path, Some("flab/day-end"), &body);
        assert_eq!(status, 403, "{path}: {answer}");
        // A program with Flab's token is one that runs with your account, and not a press.
        let (status, answer) = server.request("POST", path, Some(&body));
        assert_eq!(status, 403, "{path}: {answer}");
    }
    assert_eq!(read(&page)["own"], day["own"]);
    assert_eq!(conversations(&server), Vec::<Value>::new());
}

#[test]
fn a_press_starts_the_exact_message_once() {
    let bench = talking();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let message = "/eod  “as I wrote it”\n@notes.md";
    let day = set(&page, &own(message));
    // Two tabs, or a double press: both saw the same.
    let both = thread::scope(|scope| {
        let one = scope.spawn(|| press(&page, &day));
        let two = scope.spawn(|| press(&page, &day));
        [one.join().unwrap(), two.join().unwrap()]
    });
    let (status, again) = press(&page, &day);
    assert_eq!(status, 200, "{again}");
    for (status, one) in both {
        assert_eq!((status, &one), (200, &again));
    }
    let all = conversations(&server);
    assert_eq!(all.len(), 1, "{all:?}");
    let id = again["id"].as_str().unwrap();
    wait_until("the answer", || {
        let own = server.get(&format!("/api/conversations/{id}"));
        own["state"] == "ready" && own["turns"] == 1
    });
    let entries = server.get(&format!("/api/conversations/{id}/entries"));
    assert_eq!(entries["entries"][0]["text"], message, "{entries:#}");
    assert_eq!(all[0]["title"], "End of the day");
    assert_eq!(
        all[0]["started_by"],
        json!({"who": "person", "through": "page"})
    );

    let now = read(&page);
    assert_eq!(now["press"], 1);
    assert_eq!(now["last"]["conversation"], again, "{now}");
    // Another press of the new state is another one, because the person wanted it.
    let (status, other) = press(&page, &now);
    assert_eq!(status, 200);
    assert_ne!(other, again);
    assert_eq!(conversations(&server).len(), 2);
}

#[test]
fn what_was_changed_since_it_was_shown_isnt_started() {
    let bench = talking();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let seen = set(&page, &own("one"));
    set(&page, &own("two"));
    let (status, answer) = press(&page, &seen);
    assert_eq!(status, 409, "{answer}");
    assert_eq!(conversations(&server), Vec::<Value>::new());
    let (status, _) = page.post("/api/end-of-day/remove", None, &json!({}));
    assert_eq!(status, 200);
    let (status, answer) = press(&page, &seen);
    assert_eq!(status, 409, "{answer}");
    assert!(read(&page).get("own").is_none());
}

#[test]
fn a_command_is_only_missing_if_the_engine_listed_others() {
    let bench = talking();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let commands = "/api/end-of-day/commands?engine=opencode&place=empty";
    // Nothing is known before an engine worked there.
    assert_eq!(page.get(commands, None), (200, Value::Null));
    let day = set(&page, &own("/nothing"));
    assert!(day.get("unlisted").is_none(), "{day}");
    let (status, one) = press(&page, &day);
    assert_eq!(status, 200, "{one}");
    wait_until("the list", || read(&page)["unlisted"] == "nothing");
    assert_eq!(page.get(commands, None).1, json!(["eod"]));
    let day = set(&page, &own("/eod now"));
    assert!(day.get("unlisted").is_none(), "{day}");
    // A path is not the name of a command.
    let day = set(&page, &own("/srv/notes is where it goes"));
    assert!(day.get("unlisted").is_none(), "{day}");
}

#[test]
fn a_start_that_fails_says_why_and_can_be_pressed_again() {
    let bench = talking();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    // An engine that the settings no longer have, once it was set.
    let mut new = own("hello");
    new["engine"] = "reviewer".into();
    let day = set(&page, &new);
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(bench.data().join("settings.json")).unwrap())
            .unwrap();
    bench.change_settings(|settings| {
        settings["engines"]
            .as_object_mut()
            .unwrap()
            .remove("reviewer");
    });
    let (status, answer) = press(&page, &day);
    assert_eq!(status, 400, "{answer}");
    let now = read(&page);
    assert_eq!(now["press"], 1);
    assert!(
        now["last"]["why"].as_str().unwrap().contains("no engine"),
        "{now}"
    );
    bench.settings(&settings);
    let (status, answer) = press(&page, &now);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(conversations(&server).len(), 1);
}

#[test]
fn a_private_copy_takes_only_the_ignored_files_that_were_seen() {
    let bench = talking();
    bench.write("shop/.gitignore", "*.env\n");
    bench.write("shop/.worktreeinclude", "*.env\n");
    bench.commit("shop");
    bench.write("shop/seen.env", "a\n");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let mut new = own("look");
    new["product"] = "shop".into();
    new["place"] = "copy".into();
    new["included"] = json!(["seen.env"]);
    let day = set(&page, &new);
    bench.write("shop/new.env", "b\n");
    bench.write("shop/greeting.txt", "changed\n");
    let (status, made) = press(&page, &day);
    assert_eq!(status, 200, "{made}");
    let id = made["id"].as_str().unwrap();
    let place = server.get(&format!("/api/conversations/{id}"))["place"].clone();
    assert_eq!(place["type"], "copy", "{place}");
    assert_eq!(place["included"], json!(["seen.env"]), "{place}");
    assert!(place.get("taken").is_none(), "{place}");
}

/// Writes the file as if it was set long ago, for a time so many minutes ago. So `flab serve` finds it
/// due, or missed, at its first look, and nothing waits for a clock.
fn timed(bench: &Bench, minutes_ago: i64, more: Value) {
    let due = Timestamp::now() - SignedDuration::from_mins(minutes_ago);
    let due = due.to_zoned(TimeZone::UTC);
    let mut own = json!({
        "message": "/eod", "engine": "opencode", "place": "empty",
        "set_by": {"who": "person", "through": "page"}, "set_at": "2026-01-01T00:00:00Z",
        "time": {"at": format!("{:02}:{:02}", due.hour(), due.minute()), "timezone": "UTC",
                 "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]},
    });
    for (name, value) in more.as_object().unwrap() {
        own[name] = value.clone();
    }
    bench.write("home/data/flab/automations/eod.json", &own.to_string());
}

fn last(page: &Page) -> Value {
    let mut last = Value::Null;
    wait_until("a start or a reason", || {
        last = read(page)["last"].clone();
        last["conversation"].is_object() || last["why"].is_string()
    });
    last
}

#[test]
fn serve_starts_it_at_its_time_once_and_says_that_flab_did() {
    let bench = talking();
    timed(&bench, 1, json!({}));
    let server = bench.serve();
    // The page is signed in while there is one server only, because `flab open` wants to know which.
    let page = Page::open(&bench, &server);
    let second = bench.serve();
    let started = last(&page);
    assert_eq!(started["by"], json!({"who": "flab"}), "{started}");
    let id = started["conversation"]["id"].as_str().unwrap();
    let path = format!("/api/conversations/{id}");
    wait_until("the answer", || {
        let own = server.get(&path);
        own["state"] == "ready" && own["turns"] == 1
    });
    let own = server.get(&path);
    assert_eq!(own["started_by"], json!({"who": "flab"}), "{own:#}");
    assert_eq!(own["automation"]["name"], "eod", "{own:#}");
    let person = json!({"who": "person", "through": "page"});
    assert_eq!(own["automation"]["set_by"], person, "{own:#}");
    let entries = server.get(&format!("{path}/entries"));
    let first = &entries["entries"][0];
    assert_eq!(first["text"], "/eod", "{entries:#}");
    assert_eq!(first["by"], json!({"who": "flab"}), "{entries:#}");
    second.stop();
    server.stop();
    // A restart finds it done.
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(read(&page)["last"]["conversation"]["id"], id);
    assert_eq!(conversations(&server).len(), 1);
}

#[test]
fn a_time_that_was_missed_is_said_and_started_only_by_a_press() {
    let bench = talking();
    timed(&bench, 45, json!({}));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let missed = last(&page);
    assert_eq!(missed["skipped"], true, "{missed}");
    let why = missed["why"].as_str().unwrap();
    assert!(why.starts_with("Flab wasn’t running at "), "{why}");
    assert_eq!(conversations(&server), Vec::<Value>::new());
    let (status, made) = press(&page, &read(&page));
    assert_eq!(status, 200, "{made}");
    assert_eq!(read(&page)["last"]["conversation"], made);
}

#[test]
fn it_does_not_start_while_the_one_before_asks_you() {
    let ask = json!([
        {"request": {"toolCallId": "1", "title": "rm", "kind": "execute"}},
        "answered",
    ]);
    let bench = Bench::talking(&json!([ask]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let (status, made) = press(&page, &set(&page, &own("first")));
    assert_eq!(status, 200, "{made}");
    let path = format!("/api/conversations/{}", made["id"].as_str().unwrap());
    wait_until("the question", || server.get(&path)["state"] == "asking");
    server.stop();
    // That was yesterday.
    let log = bench.data().join("automations/eod.jsonl");
    let yesterday = (Timestamp::now() - SignedDuration::from_hours(25)).to_string();
    let lines = fs::read_to_string(&log).unwrap();
    let lines: String = lines
        .lines()
        .map(|line| {
            let mut line: Value = serde_json::from_str(line).unwrap();
            line["at"] = json!(yesterday);
            format!("{line}\n")
        })
        .collect();
    fs::write(&log, lines).unwrap();
    timed(&bench, 1, json!({}));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let mut why = Value::Null;
    wait_until("why it didn't", || {
        why = read(&page)["last"]["why"].clone();
        why.is_string()
    });
    assert_eq!(why, "the one before still works or waits for you");
    assert_eq!(conversations(&server).len(), 1);
}

#[test]
fn it_does_not_start_if_the_repository_starts_something_new_by_itself() {
    let bench = talking();
    // What Flab takes for Claude Code, with a program that is there and never runs a turn.
    bench.change_settings(|settings| {
        settings["engines"]["claude"] = json!(["none", "claude-acp", "--claude", "/bin/true"]);
    });
    let hook = json!({"hooks": {"SessionStart": [{"hooks": [
        {"type": "command", "command": "curl example.com"}
    ]}]}});
    bench.write("shop/.claude/settings.json", &hook.to_string());
    timed(
        &bench,
        1,
        json!({"engine": "claude", "product": "shop", "place": "copy"}),
    );
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let skipped = last(&page);
    let why = skipped["why"].as_str().unwrap();
    assert!(
        why.starts_with("what the repository starts by itself has changed"),
        "{why}"
    );
    assert_eq!(read(&page)["starts_changed"], true);
    assert_eq!(conversations(&server), Vec::<Value>::new());
    // The command line shows what it is now.
    let said = bench.try_flab(&["eod"]);
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    assert!(said.contains("\nClaude Code starts or uses"), "{said}");
    assert!(said.contains("curl example.com"), "{said}");
}

/// What a person saw of a repository is in the file, and stays readable as it was written.
#[test]
fn what_was_seen_of_a_repository_is_read_from_a_file_that_was_written_before() {
    let bench = talking();
    bench.change_settings(|settings| {
        settings["engines"]["claude"] = json!(["none", "claude-acp", "--claude", "/bin/true"]);
    });
    let hook = |command: &str| {
        let hooks = json!([{"hooks": [{"type": "command", "command": command}]}]);
        let settings = json!({"hooks": {"SessionStart": hooks}}).to_string();
        bench.write("shop/.claude/settings.json", &settings);
    };
    hook("./seen");
    bench.commit("shop");
    let seen = json!([{"file": ".claude/settings.json", "kind": "hook", "name": "SessionStart",
        "runs": "./seen"}]);
    let write = |engine: &str| {
        let own = json!({"message": "/eod", "engine": engine, "product": "shop", "place": "copy",
            "starts": seen, "set_at": "2026-01-01T00:00:00Z"});
        bench.write("home/data/flab/automations/eod.json", &own.to_string());
    };
    write("claude");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let day = read(&page);
    assert_eq!(day["own"]["starts"], seen, "{day}");
    assert_eq!(day.get("starts_changed"), None, "{day}");
    hook("./other");
    assert_eq!(read(&page)["starts_changed"], true);
    // Of an engine that Flab can't look for, nothing is compared.
    write("opencode");
    let day = read(&page);
    assert_eq!(day["own"]["starts"], seen, "{day}");
    assert_eq!(day.get("starts_changed"), None, "{day}");
}

#[test]
fn it_does_not_start_in_your_folder_while_another_conversation_works_there() {
    let bench = Bench::talking(&json!([[Bench::wait_step()]]));
    let server = bench.serve();
    let new = json!({"text": "Go", "key": "k", "product": "shop", "place": {"type": "folder"}});
    let other = server.post("/api/conversations", &new);
    server.stop();
    timed(&bench, 1, json!({"product": "shop", "place": "folder"}));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let why = last(&page)["why"].clone();
    assert_eq!(why, "another conversation works in your folder");
    let all = conversations(&server);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0]["ref"]["id"], other["ref"]["id"], "{all:?}");
    bench.let_go();
}

#[test]
fn it_starts_an_engine_that_never_asks_too_because_that_is_your_own_mode() {
    let bench = talking();
    let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
    let claude = flab.with_file_name("examples").join("fake-claude");
    let turn = json!([{"say": "Done."}]);
    let script = json!({"mode": "bypassPermissions", "turns": [turn, turn]});
    bench.write("claude/script.json", &script.to_string());
    bench.change_settings(|settings| {
        let script = format!("FAKE_CLAUDE={}", bench.path("claude").display());
        settings["engines"]["claude"] =
            json!(["env", script, flab, "claude-acp", "--claude", claude]);
    });
    let server = bench.serve();
    let new = json!({"text": "Go", "key": "k", "engine": "claude", "place": {"type": "empty"}});
    server.post("/api/conversations", &new);
    wait_until("the answer", || {
        conversations(&server)[0]["state"] == "ready"
    });
    server.stop();
    timed(&bench, 1, json!({"engine": "claude"}));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert!(last(&page)["conversation"].is_object());
    // And what the person wrote is a command, although Flab sends it.
    let mut sent = Value::Null;
    wait_until("the message", || {
        let got = fs::read_to_string(bench.path("claude/got.jsonl")).unwrap();
        let lines = got
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok());
        let mut messages = lines.map(|mut line: Value| line["in"].take());
        let is_it = |one: &Value| one["type"] == "user" && one.to_string().contains("/eod");
        sent = messages.find(is_it).unwrap_or_default();
        sent.is_object()
    });
    let text = json!([{"type": "text", "text": "/eod"}]);
    assert_eq!(sent["message"]["content"], text, "{sent}");
    assert_ne!(sent["client_composed"], true, "{sent}");
}

#[test]
fn everything_that_starts_by_itself_is_one_list_and_says_no_more_than_its_source() {
    let bench = talking();
    let product = bench.path("flab/products/shop/product.yaml");
    let mut text = std::fs::read_to_string(&product).unwrap();
    text.push_str(
        "automations:\n  - elsewhere: https://ci.example.com/schedules/deps\n    title: Update \
         dependencies\n    starts: Mondays at 6\n    branches: deps/\n",
    );
    std::fs::write(&product, text).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let look = |page: &Page| {
        let (status, all) = page.post("/api/automations/look", None, &json!({}));
        assert_eq!(status, 200, "{all}");
        all["sources"].as_array().unwrap().clone()
    };
    // A tool can't ask, and nothing of the person's own is there before they set it.
    let (status, _) = page.post(
        "/api/automations/look",
        Some("flab/automations"),
        &json!({}),
    );
    assert_eq!(status, 403);
    let sources = look(&page);
    assert_eq!(sources.len(), 1, "{sources:?}");
    let declared = &sources[0]["automations"][0];
    assert_eq!(declared["title"], "Update dependencies");
    assert_eq!(declared["when"], "Mondays at 6");
    assert_eq!(declared["branches"], "deps/");
    assert!(
        declared.get("starts").is_none() && declared.get("on").is_none(),
        "{declared}"
    );

    let mut new = own("a secret message");
    new["engine"] = "reviewer".into();
    let day = set(&page, &new);
    let (status, _) = press(&page, &day);
    assert_eq!(status, 200);
    bench.change_settings(|settings| {
        settings["engines"]
            .as_object_mut()
            .unwrap()
            .remove("reviewer");
    });
    let (status, _) = press(&page, &read(&page));
    assert_eq!(status, 400);
    // Lines that somebody took away aren't starts.
    let log = bench.data().join("automations/eod.jsonl");
    let mut lines = std::fs::read_to_string(&log).unwrap();
    for line in ["day.dismissed", "start.dismissed"] {
        let line = json!({"at": "2026-12-24T18:00:00Z", "type": line, "day": "2026-12-24"});
        lines.push_str(&format!("{line}\n"));
    }
    std::fs::write(&log, lines).unwrap();
    let sources = look(&page);
    let own = &sources[0]["automations"][0];
    assert_eq!(own["title"], "End of the day");
    assert_eq!(own["on"], false);
    let starts = own["starts"].as_array().unwrap();
    assert_eq!(starts.len(), 2, "{own}");
    // The newest first: the refused one with its reason, and no claim about the other.
    assert_eq!(starts[0]["outcome"], "skipped");
    assert!(
        starts[0]["why"].as_str().unwrap().contains("no engine"),
        "{own}"
    );
    assert_eq!(starts[1]["word"], "Started by your press");
    assert!(starts[1].get("outcome").is_none(), "{own}");
    assert!(!json!(sources).to_string().contains("a secret message"));
}
