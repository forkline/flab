//! What a list says of each conversation, and what the person did with it.

use std::fs;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};

fn start(server: &Server, text: &str, more: Value) -> String {
    // Any text that is short and differs from the others.
    let key: String = text.chars().take(20).collect();
    let mut new = json!({"text": text, "key": key});
    let more = more.as_object().unwrap().clone();
    new.as_object_mut().unwrap().extend(more);
    id(&server.post("/api/conversations", &new))
}

fn read(server: &Server, conversation: &str) -> Value {
    server.get(&format!("/api/conversations/{conversation}"))
}

/// Waits until it is so, and returns it as `read` gives it.
fn wait_for(server: &Server, conversation: &str, what: &str, is: fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{conversation} to {what}"), || {
        last = read(server, conversation);
        is(&last)
    });
    last
}

fn listed(server: &Server, conversation: &str) -> Value {
    let all = server.get("/api/conversations");
    let all = all["conversations"].as_array().unwrap();
    let one = all.iter().find(|one| one["ref"]["id"] == conversation);
    one.unwrap_or_else(|| panic!("{conversation} isn't listed"))
        .clone()
}

/// The facts, as the list has them.
fn facts(server: &Server, conversation: &str) -> Value {
    let one = listed(server, conversation);
    let names = ["state", "since", "wanted", "came", "failed", "held", "mark"];
    let facts = names.map(|name| (name.to_owned(), one[name].clone()));
    Value::Object(facts.into_iter().collect())
}

fn mark(server: &Server, conversation: &str) -> u64 {
    listed(server, conversation)["mark"].as_u64().unwrap()
}

/// When the record says that it did this for the first or the latest time.
fn recorded(bench: &Bench, conversation: &str, kind: &str) -> Value {
    let record = fs::read_to_string(bench.talk_dir(conversation).join("events.jsonl")).unwrap();
    let lines = record
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let mut of_kind = lines.filter(|line| line["type"] == kind);
    of_kind.next_back().unwrap()["at"].clone()
}

fn asks(command: &str) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "execute", "title": "Run it",
        "locations": [{"path": "/copy"}],
        "rawInput": {"command": command, "cwd": "/copy"},
    }})
}

#[test]
fn a_list_says_since_when_and_what_of_each_state_also_from_the_files_alone() {
    // Longer than a list has of either, in characters of more than one byte.
    let message = format!("Why is a cent missing? {}", "é".repeat(400));
    let answer = format!("{}The cent is in the tax.", "ü".repeat(1_200));
    let question = format!("make {}", "ö".repeat(1_200));
    let bench = Bench::talking(&json!([
        [{"say": "First I look."}, {"run": "true"}, {"say": answer}],
        [{"say": "I have to run it."}, asks(&question), "answered"],
        [{"say": "I began"}, {"fail": "the model is overloaded"}],
        [{"say": "Half way"}, {"exit": 1}],
        [{"say": "On it."}, "until_cancelled"],
    ]));
    bench.change_settings(|settings| {
        settings["engines"]["broken"] = json!(["/nonexistent/engine"]);
    });
    let server = bench.serve();

    let ready = start(&server, &message, json!({}));
    wait_for(&server, &ready, "answer", |now| now["answered"].is_string());
    let asking = start(&server, "Make it", json!({}));
    let asked = wait_for(&server, &asking, "ask", |now| now["state"] == "asking");
    let failed = start(&server, "Try it", json!({}));
    wait_for(&server, &failed, "fail", |now| now["failed"].is_string());
    let interrupted = start(&server, "Go on", json!({}));
    wait_for(&server, &interrupted, "be interrupted", |now| {
        now["state"] == "interrupted" && now["runner"] == false
    });
    let held = start(&server, "Are you there?", json!({"engine": "broken"}));
    wait_for(&server, &held, "be held", |now| now["held"].is_string());
    let working = start(&server, "Keep at it", json!({}));
    wait_for(&server, &working, "work", |now| {
        now["state"] == "working" && now["turns"] == 1
    });

    let all = [&ready, &asking, &failed, &interrupted, &held, &working];
    // The runners of the finished ones have ended.
    for one in [&ready, &failed, &held] {
        wait_for(&server, one, "be left", |now| now["runner"] == false);
    }

    let cut: String = message.chars().take(300).collect();
    let end: String = answer
        .chars()
        .skip(answer.chars().count() - 1_000)
        .collect();
    let one = listed(&server, &ready);
    assert_eq!(
        (&one["wanted"], &one["came"]),
        (&json!(cut), &json!(end)),
        "{one}"
    );
    assert_eq!(one["since"], recorded(&bench, &ready, "turn.ended"));
    assert_eq!(one["since"], one["answered"]);
    assert_eq!((&one["failed"], &one["held"]), (&Value::Null, &Value::Null));
    // `read` has the same facts.
    let shown = read(&server, &ready);
    for name in ["since", "wanted", "came"] {
        assert_eq!(shown[name], one[name], "{name}");
    }

    let one = listed(&server, &asking);
    let cut: String = question.chars().take(1_000).collect();
    assert_eq!(
        (&one["wanted"], &one["came"]),
        (&json!("Make it"), &json!(cut)),
        "{one}"
    );
    assert_eq!(one["since"], asked["open"][0]["at"], "{one}");

    let one = listed(&server, &failed);
    assert_eq!(one["came"], "I began", "{one}");
    let why = one["failed"].as_str().unwrap();
    assert!(why.contains("the model is overloaded"), "{one}");
    assert_eq!(one["held"], Value::Null, "{one}");
    assert_eq!(one["since"], recorded(&bench, &failed, "turn.ended"));

    let one = listed(&server, &interrupted);
    assert_eq!(one["came"], "Half way", "{one}");
    assert!(one["failed"].is_string(), "{one}");
    assert!(one["since"].is_string(), "{one}");

    let one = listed(&server, &held);
    let why = one["held"].as_str().unwrap();
    assert!(!why.is_empty(), "{one}");
    assert_eq!(one["wanted"], "Are you there?", "{one}");
    assert_eq!(
        (&one["came"], &one["failed"]),
        (&Value::Null, &Value::Null),
        "{one}"
    );
    assert_eq!(one["since"], recorded(&bench, &held, "messages.held"));

    let one = listed(&server, &working);
    assert_eq!(one["wanted"], "Keep at it", "{one}");
    assert_eq!(one["came"], Value::Null, "{one}");
    assert_eq!(one["since"], recorded(&bench, &working, "message.sending"));

    // Something came for the person from each but the one that works.
    for one in [&ready, &asking, &failed, &interrupted, &held] {
        assert!(listed(&server, one)["mark"].as_u64() > Some(0), "{one}");
    }
    assert_eq!(listed(&server, &working)["mark"], 0);

    // Again from the files alone, with lines that this version can't read.
    let before = all.map(|one| facts(&server, one));
    server.stop();
    for one in all {
        for file in ["events.jsonl", "said.jsonl"] {
            let path = bench.talk_dir(one).join(file);
            let mut text = fs::read_to_string(&path).unwrap();
            text += "{\"type\":\"from_a_newer_flab\",\"at\":\"2030-01-01T00:00:00Z\"}\nnot json\n";
            fs::write(&path, text).unwrap();
        }
    }
    for name in ["flab.db", "flab.db-wal", "flab.db-shm"] {
        let _ = fs::remove_file(bench.data().join(name));
    }
    let server = bench.serve();
    let after = all.map(|one| facts(&server, one));
    assert_eq!(after, before);
    // They were there.
    assert_eq!(read(&server, &ready)["unread"], 2);

    // The question is answered, and the one that works is stopped.
    let path = format!("/api/conversations/{asking}/answer");
    let yes = json!({"request": asked["open"][0]["id"], "answer": "once"});
    let (status, answer) = Page::open(&bench, &server).post(&path, None, &yes);
    assert_eq!(status, 200, "{answer}");
    let now = wait_for(&server, &asking, "be done", |now| now["state"] == "ready");
    assert_ne!(now["came"], before[1]["came"]);
    assert!(mark(&server, &asking) > before[1]["mark"].as_u64().unwrap());
    let path = format!("/api/conversations/{working}/stop");
    server.post(&path, &json!({"turn": 1}));
    let now = wait_for(&server, &working, "stop", |now| now["state"] == "ready");
    // "Stop" is no failure, and nothing that came for the person.
    assert_eq!(now["failed"], Value::Null, "{now}");
    assert_eq!(mark(&server, &working), 0);
    assert_eq!(now["came"], "On it.", "{now}");
    assert_ne!(now["since"], before[5]["since"]);
}

/// Three conversations: two with an answer, and one that asks.
struct Three {
    bench: Bench,
    server: Server,
    answered: [String; 2],
    asking: String,
}

fn three() -> Three {
    let bench = Bench::talking(&json!([
        [{"say": "Yes."}],
        [{"say": "No."}],
        [asks("make"), "answered"],
        [{"say": "On it."}, "until_cancelled"],
        [{"say": "Later."}],
    ]));
    let server = bench.serve();
    let answered = ["One", "Two"].map(|text| {
        let one = start(&server, text, json!({}));
        wait_for(&server, &one, "answer", |now| now["answered"].is_string());
        one
    });
    let asking = start(&server, "Three", json!({}));
    wait_for(&server, &asking, "ask", |now| now["state"] == "asking");
    Three {
        bench,
        server,
        answered,
        asking,
    }
}

impl Three {
    fn page(&self) -> Page<'_> {
        Page::open(&self.bench, &self.server)
    }

    fn kept(&self) -> std::path::PathBuf {
        self.bench.data().join("attention.json")
    }
}

fn path(conversation: &str) -> String {
    format!("/api/conversations/{conversation}/attention")
}

fn attention(page: &Page) -> Value {
    let (status, all) = page.get("/api/attention", None);
    assert_eq!(status, 200, "{all}");
    all["conversations"].clone()
}

fn write(page: &Page, conversation: &str, fact: Value) -> Value {
    let (status, entry) = page.post(&path(conversation), None, &fact);
    assert_eq!(status, 200, "{fact}: {entry}");
    entry
}

#[test]
fn the_page_writes_one_fact_at_a_time_and_others_hear_of_it() {
    let three = three();
    let [first, second] = &three.answered;
    let page = three.page();
    assert_eq!(attention(&page), json!({}));
    let mut events = page.events(None);
    let start = events.next().cursor;

    let seen = mark(&three.server, first);
    let done = write(&page, first, json!({"done": {"seen": seen}}));
    assert_eq!(done, json!({"done": {"seen": seen}}));
    assert_eq!(events.next_of("attention.changed").about, *first);
    // A program with the token doesn't hear of it: the next thing that both hear of is this.
    let change = format!("/api/conversations/{first}/change");
    three.server.post(&change, &json!({"title": "Mine"}));
    let both = events.next_of("conversation.changed").cursor;
    let mut others = three.server.events(Some(&start));
    loop {
        let event = others.next();
        assert_ne!(event.kind, "attention.changed");
        if event.cursor == both {
            break;
        }
    }

    let later = json!({"seen": seen, "until": "2030-01-02T03:04:05Z"});
    write(&page, first, json!({"later": later}));
    let pinned = write(&page, first, json!({"pinned": true}));
    assert_eq!(pinned["done"], json!({"seen": seen}), "{pinned}");
    assert_eq!(pinned["later"], later, "{pinned}");
    let since = pinned["pinned"].clone();
    assert!(since.is_string(), "{pinned}");
    // Pinning again doesn't move it.
    let again = write(&page, first, json!({"pinned": true}));
    assert_eq!(again["pinned"], since);
    // A tab that saw less takes nothing back.
    let older = write(&page, first, json!({"done": {"seen": seen - 1}}));
    assert_eq!(older["done"], json!({"seen": seen}), "{older}");
    let older = write(&page, first, json!({"later": {"seen": seen - 1}}));
    assert_eq!(older["later"], json!({"seen": seen}), "{older}");

    // What waits for an answer can be dealt with too.
    let asked = mark(&three.server, &three.asking);
    write(&page, &three.asking, json!({"done": {"seen": asked}}));
    // Until something new happens.
    let seen = mark(&three.server, second);
    write(&page, second, json!({"later": {"seen": seen}}));
    let all = attention(&page);
    assert_eq!(all[first.as_str()], older);
    assert_eq!(all[&three.asking], json!({"done": {"seen": asked}}));
    assert_eq!(all[second.as_str()], json!({"later": {"seen": seen}}));

    // Each is taken back by itself.
    for fact in [
        json!({"done": null}),
        json!({"later": null}),
        json!({"pinned": false}),
    ] {
        write(&page, first, fact);
    }
    assert_eq!(attention(&page).get(first.as_str()), None);
    // No list has it, so no other reader learns of it.
    let all = three.server.get("/api/conversations").to_string();
    assert!(!all.contains("pinned") && !all.contains("later"), "{all}");
}

#[test]
fn what_is_wrong_is_not_written() {
    let three = three();
    let [first, _] = &three.answered;
    let page = three.page();
    let refused = |conversation: &str, fact: Value, expected: u16| {
        let (status, answer) = page.post(&path(conversation), None, &fact);
        assert_eq!(status, expected, "{fact}: {answer}");
    };
    let more = mark(&three.server, first) + 1;
    refused("nothing", json!({"pinned": true}), 404);
    refused(first, json!({"done": {"seen": more}}), 400);
    refused(first, json!({"later": {"seen": more}}), 400);
    refused(first, json!({"later": {"seen": 1, "till": "2030"}}), 400);
    refused(first, json!({"done": {"seen": 1, "turn": 1}}), 400);
    for two_or_none in [json!({"pinned": true, "done": null}), json!({})] {
        let (status, _) = page.post(&path(first), None, &two_or_none);
        assert!((400..500).contains(&status), "{two_or_none}: {status}");
    }
    assert!(!three.kept().exists());
}

/// A press can cross with the start of a turn. It covers what was there, and not what comes.
#[test]
fn one_that_works_is_done_with_up_to_what_was_seen() {
    let bench = Bench::talking(&json!([]));
    let script = json!([
        [{"say": "Yes."}],
        [{"until_exists": bench.path("go")}, {"say": "And this."}],
    ]);
    bench.change_settings(|settings| {
        settings["engines"]["opencode"][2] = script.to_string().into();
    });
    let server = bench.serve();
    let one = &start(&server, "One", json!({}));
    wait_for(&server, one, "answer", |now| now["answered"].is_string());
    let page = Page::open(&bench, &server);
    let seen = mark(&server, one);
    let messages = format!("/api/conversations/{one}/messages");
    server.post(&messages, &json!({"text": "Go on", "key": "Go on"}));
    wait_for(&server, one, "work", |now| {
        now["state"] == "working" && now["turns"] == 2
    });
    for fact in ["done", "later"] {
        let entry = write(&page, one, json!({ fact: {"seen": seen} }));
        assert_eq!(entry[fact], json!({"seen": seen}));
    }
    // More than was there is refused, as always.
    let (status, answer) = page.post(&path(one), None, &json!({"done": {"seen": seen + 1}}));
    assert_eq!(status, 400, "{answer}");
    // The answer of this turn is new.
    bench.let_go();
    wait_for(&server, one, "answer", |now| {
        now["turns"] == 2 && now["state"] == "ready"
    });
    assert!(mark(&server, one) > seen);
    assert_eq!(attention(&page)[one.as_str()]["done"]["seen"], seen);
}

#[test]
fn only_the_page_reads_and_writes_it() {
    let three = three();
    let [first, _] = &three.answered;
    let page = three.page();
    write(&page, first, json!({"pinned": true}));
    let kept = fs::read_to_string(three.kept()).unwrap();
    let fact = json!({"pinned": false});

    // A tool on the page.
    let (status, answer) = page.post(&path(first), Some("local/sorter"), &fact);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.get("/api/attention", Some("local/sorter"));
    assert_eq!(status, 403, "{answer}");
    // The command line and every program with the token.
    let (status, answer) = three.server.request("POST", &path(first), Some(&fact));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = three.server.request("GET", "/api/attention", None);
    assert_eq!(status, 403, "{answer}");
    // An agent that works right now.
    let held = crate::agents::Held::new();
    let http = held.bench.serve();
    let key = format!("Bearer {}", held.key());
    let headers = [("Host", http.address.as_str()), ("Authorization", &key)];
    let (status, answer) = http.send("POST", &path(first), &headers, Some(&fact));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = http.send("GET", "/api/attention", &headers, None);
    assert_eq!(status, 403, "{answer}");

    assert_eq!(fs::read_to_string(three.kept()).unwrap(), kept);
}

#[test]
fn those_who_write_at_once_lose_nothing_of_each_other() {
    let three = three();
    let [first, second] = &three.answered;
    let all = [first, second, &three.asking];
    // A writer for each fact of each conversation, so nobody else changes what it wrote.
    let writers: Vec<_> = all
        .iter()
        .flat_map(|conversation| {
            let seen = mark(&three.server, conversation);
            [
                ("pinned", json!(true), json!(false)),
                ("done", json!({"seen": seen}), Value::Null),
                ("later", json!({"seen": seen}), Value::Null),
            ]
            .map(|fact| (three.page(), conversation.as_str(), fact))
        })
        .collect();
    std::thread::scope(|scope| {
        for (page, conversation, (name, set, unset)) in &writers {
            scope.spawn(move || {
                for round in 0..10 {
                    let is_set = round % 2 == 0;
                    let value = if is_set { set } else { unset };
                    write(page, conversation, json!({ *name: value }));
                    let kept = &attention(page)[*conversation][*name];
                    assert_eq!(!kept.is_null(), is_set, "{conversation} {name} {round}");
                }
            });
        }
    });
}

#[test]
fn a_file_that_cant_be_read_is_put_aside_and_everything_is_shown_again() {
    let three = three();
    let [first, _] = &three.answered;
    let page = three.page();
    let aside = || {
        let names = fs::read_dir(three.bench.data()).unwrap();
        let mut names: Vec<_> = names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with("attention."))
            .filter(|name| name != "attention.json")
            .collect();
        names.sort();
        names
    };

    fs::write(three.kept(), "{\"conversations\": {").unwrap();
    assert_eq!(attention(&page), json!({}));
    let names = aside();
    assert_eq!(names.len(), 1, "{names:?}");
    let left = fs::read_to_string(three.bench.data().join(&names[0])).unwrap();
    assert_eq!(left, "{\"conversations\": {");

    // Also when somebody writes first, and again within the same second.
    fs::write(three.kept(), "[]").unwrap();
    let entry = write(&page, first, json!({"done": {"seen": 1}}));
    assert_eq!(attention(&page)[first.as_str()], entry);
    assert_eq!(aside().len(), 2, "{:?}", aside());

    // What a newer version wrote stays.
    let newer = json!({
        "runs": {"r1": {"pinned": "2026-01-01T00:00:00Z"}},
        "conversations": {first.as_str(): {
            "muted": true,
            "done": {"seen": 1, "how": "swiped"},
            "later": {"seen": 1, "why": "a meeting"},
        }},
    });
    fs::write(three.kept(), newer.to_string()).unwrap();
    let seen = mark(&three.server, first);
    for fact in [
        json!({"pinned": true}),
        json!({"done": {"seen": seen}}),
        json!({"later": {"seen": seen}}),
    ] {
        write(&page, first, fact);
    }
    let now: Value = serde_json::from_slice(&fs::read(three.kept()).unwrap()).unwrap();
    assert_eq!(now["runs"], newer["runs"], "{now}");
    let entry = &now["conversations"][first.as_str()];
    assert_eq!(entry["muted"], true, "{now}");
    assert_eq!(
        entry["done"],
        json!({"seen": seen, "how": "swiped"}),
        "{now}"
    );
    let later = json!({"seen": seen, "why": "a meeting"});
    assert_eq!(entry["later"], later, "{now}");
    assert_eq!(aside().len(), 2, "{:?}", aside());
}

#[test]
fn a_deleted_conversation_takes_its_entry_with_it() {
    let three = three();
    let [first, second] = &three.answered;
    let page = three.page();
    for one in [first, second] {
        write(&page, one, json!({"pinned": true}));
    }
    wait_for(&three.server, first, "be left", |now| {
        now["runner"] == false
    });
    let delete = format!("/api/conversations/{first}/delete");
    let look = three.server.post(&delete, &json!({}));
    let done = three.server.post(&delete, &json!({"sure": look["sure"]}));
    assert_eq!(done["done"], true, "{done}");

    let all = attention(&page);
    assert_eq!(all.get(first.as_str()), None, "{all}");
    assert!(all[second.as_str()]["pinned"].is_string(), "{all}");
    let kept = fs::read_to_string(three.kept()).unwrap();
    assert!(!kept.contains(first.as_str()), "{kept}");
    let (status, answer) = page.post(&path(first), None, &json!({"pinned": true}));
    assert_eq!(status, 404, "{answer}");
}

#[test]
fn the_engines_title_is_the_one_of_the_list_and_changes_no_order() {
    let names = json!({"send": ["session/update", {"sessionId": "s1", "update": {
        "sessionUpdate": "session_info_update", "title": "Round the totals",
    }}]});
    let bench = Bench::talking(&json!([[{"say": "Done."}, names], [{"say": "Yes."}]]));
    let server = bench.serve();
    let turn_ended = |one: &Value| one["state"] == "ready" && one["turn"] == 1;
    let first = start(&server, "Why is a cent\nmissing?", json!({}));
    wait_for(&server, &first, "answer", turn_ended);
    let second = start(&server, "Another", json!({}));
    wait_for(&server, &second, "answer", turn_ended);

    let order = |server: &Server| {
        let all = server.get("/api/conversations");
        let all = all["conversations"].as_array().unwrap().iter();
        all.map(|one| one["title"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(order(&server), ["Another", "Round the totals"]);
    // Words of the first message find it still, and words of the title do too, in the search and
    // in a list that looks for them.
    let found_by = |words: &str| {
        for path in ["conversations/search", "conversations"] {
            let found = server.get(&format!("/api/{path}?text={words}"));
            let all = found["conversations"].as_array().unwrap();
            assert_eq!(all.len(), 1, "{path} {words}: {found}");
            assert_eq!(all[0]["ref"]["id"], first, "{found}");
        }
    };
    found_by("missing");
    found_by("totals");
    // Nobody is shown the words that it is also found by.
    assert_eq!(listed(&server, &first)["beginning"], Value::Null);

    let change = format!("/api/conversations/{first}/change");
    let mine = server.post(&change, &json!({"title": "Mine"}));
    assert_eq!(mine["title"], "Mine");
    assert_eq!(order(&server), ["Another", "Mine"]);
    let emptied = server.post(&change, &json!({"title": ""}));
    assert_eq!(emptied["title"], "Round the totals");
}

#[test]
fn a_title_that_comes_after_the_turn_and_alone_is_in_the_list() {
    let bench = Bench::talking(&json!([]));
    let wait = |name: &str| json!({"until_exists": bench.path(name)});
    let names = json!({"send": ["session/update", {"sessionId": "s1", "update": {
        "sessionUpdate": "session_info_update", "title": "Round the totals",
    }}]});
    // A command that runs on keeps the engine after the turn.
    let runs = |commands: &[&str]| {
        json!({"send": ["session/update", {"sessionId": "s1", "update": {
            "sessionUpdate": "session_info_update",
            "_meta": {"flab/running": {"by_itself": false, "commands": commands}},
        }}]})
    };
    let script = json!([[
        {"say": "Done."}, "end_turn", runs(&["sleep 1"]), wait("go"), names, wait("seen"),
        runs(&[]),
    ]]);
    bench.change_settings(|settings| {
        settings["engines"]["opencode"][2] = script.to_string().into();
    });
    let server = bench.serve();
    let conversation = start(&server, "Why is a cent missing?", json!({}));
    let record = bench.talk_dir(&conversation).join("events.jsonl");
    wait_until("the turn to end, with its command", || {
        fs::read_to_string(&record)
            .is_ok_and(|record| record.contains("turn.ended") && record.contains("flab/running"))
    });
    // The list has read all there is, so the title is all that is new.
    let title = |server: &Server| listed(server, &conversation)["title"].clone();
    assert_eq!(title(&server), "Why is a cent missing?");
    bench.let_go();
    wait_until("the engine’s title", || {
        title(&server) == "Round the totals"
    });
    fs::write(bench.path("seen"), "").unwrap();
}
