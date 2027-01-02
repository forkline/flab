//! A message that somebody sends while the agent works goes into the turn that is going on, once,
//! and the record says what became of it.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use flab_runner::asker::Asker;
use flab_runner::talk::{self, Choice, Entries, Kind, Look, Place, Said, State, Step, What};
use serde_json::{Map, Value, json};

use crate::bench::{Bench, report, wait_until};
use crate::talk::Chat;

/// Long enough for a runner to do something that it must not do.
const A_WHILE: Duration = Duration::from_millis(300);

fn message(text: &str, add: bool) -> What {
    What::Message {
        text: text.to_owned(),
        along: Vec::new(),
        pictures: Vec::new(),
        add,
    }
}

/// An engine that takes messages into a turn, and a file for which a turn or an answer waits.
fn chat(script: impl Fn(&Value) -> Value) -> (Chat, PathBuf) {
    let bench = Bench::new();
    let go = bench.path("go");
    let command = bench.engine(&script(&json!(go)));
    (Chat::with(bench, command, None, Place::Empty), go)
}

fn look(chat: &Chat) -> Look {
    talk::Watch::default().look(&chat.dir()).unwrap()
}

fn add(chat: &Chat, text: &str) -> String {
    chat.try_say(message(text, true)).unwrap().id
}

fn added(chat: &Chat) -> Vec<String> {
    serde_json::from_value(chat.engine()["added"].clone()).unwrap()
}

/// What the record says of each message, in order.
fn became(chat: &Chat) -> Vec<String> {
    let events = chat.bench.events_of("message.added").into_iter();
    let said = events.map(|event| {
        let word = |name: &str| event[name].as_str().unwrap().to_owned();
        format!("{} {}", word("message"), word("became"))
    });
    said.collect()
}

/// The entries of the messages as a page has them in the end, each with what became of it.
fn entries(chat: &Chat) -> Vec<String> {
    let dir = fs::canonicalize(chat.dir()).unwrap();
    let mut all: BTreeMap<u64, Map<String, Value>> = BTreeMap::new();
    let steps = Entries::new(&dir).unwrap().read(&dir, u64::MAX / 2);
    for step in steps.unwrap().steps {
        match step {
            Step::New { n, entry } => drop(all.insert(n, entry)),
            Step::Change { n, fields } => all.get_mut(&n).unwrap().extend(fields),
            Step::Add { .. } => {}
        }
    }
    let messages = all.into_values().filter(|one| one["type"] == "message");
    let messages = messages.map(|one| {
        let added = one.get("added").and_then(Value::as_str).unwrap_or("-");
        format!("{} {} {added}", one["id"].as_str().unwrap(), one["turn"])
    });
    messages.collect()
}

/// As Flab's core stops a turn: what waits or is on its way is taken back in the same step.
fn stop(chat: &Chat) {
    let look = look(chat);
    let turn = look.report.turn;
    let back = look.waiting.into_iter().chain(look.adding);
    let back = back.map(|one| What::TakeBack { message: one.id });
    let all = std::iter::once(What::Stop { turn }).chain(back);
    talk::say(&chat.dir(), &Asker::page(None), None, all.collect()).unwrap();
}

#[test]
fn messages_go_into_the_turn_in_their_order_and_overtake_one_that_waits() {
    let (chat, _) = chat(|_| {
        json!([
            [{"busy": true}, {"say": "Let me see"}, {"until_added": 3}, {"say": "all"}],
            [{"say": "two"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    chat.say("Later");
    for text in ["a", "b", "c"] {
        add(&chat, text);
    }
    let report = report(runner);

    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["turn"], 2);
    assert_eq!(added(&chat), ["a", "b", "c"]);
    assert_eq!(chat.arrived().0, ["First", "Later"]);
    assert_eq!(became(&chat), ["m3 added", "m4 added", "m5 added"]);
    let expected = ["m1 1 -", "m3 1 added", "m4 1 added", "m5 1 added", "m2 2 -"];
    assert_eq!(entries(&chat), expected);
    // No tree belongs to what was added: before the first turn, between the two, and at the end.
    assert_eq!(chat.bench.events_of("tree.kept").len(), 3);
    assert_eq!(report["unsure"], json!([]));
}

#[test]
fn a_picture_goes_into_the_turn_too() {
    const GIF: &[u8] =
        b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff,\x00\x00\x00\x00\
        \x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
    let (chat, _) = chat(|_| {
        json!([[
            {"busy": true}, {"say": "takes_pictures"}, {"until_added": 2}, {"say": "both"},
        ]])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    let picture = talk::accept_picture("p1", None, GIF).unwrap();
    let what = What::Message {
        text: "Like this".into(),
        along: Vec::new(),
        pictures: vec![picture.about.clone()],
        add: true,
    };
    let by = Asker::page(None);
    talk::say_with_pictures(&chat.dir(), &by, None, vec![what], &[picture]).unwrap();
    add(&chat, "And quickly");
    report(runner);
    assert_eq!(added(&chat), ["Like this", "And quickly"]);
    let pictures = chat.engine()["pictures"].clone();
    assert_eq!(pictures.as_array().unwrap().len(), 1);
    assert_eq!(pictures[0]["mimeType"], "image/gif");
}

/// The engine answers only after its turn ended, so the runner hears both in the wrong order.
#[test]
fn a_turn_that_ends_in_the_same_moment_neither_loses_a_message_nor_gets_it_twice() {
    for takes in [true, false] {
        let (chat, go) = chat(|go| {
            json!([
                [{"busy": true}, {"adds": {"takes": takes, "until": go}}, {"say": "one"},
                    {"until_exists": format!("{}-end", go.as_str().unwrap())}],
                [{"say": "two"}],
                [{"say": "three"}],
            ])
        });
        chat.say("First");
        let runner = chat.runner("0.5");
        chat.wait_for_event("engine.notified", 1);
        add(&chat, "Second");
        chat.wait_for_event("message.adding", 1);
        // It isn't said to wait, and nobody can take it back alone.
        let now = look(&chat);
        assert_eq!((now.waiting.len(), now.adding.len()), (0, 1));
        let message = "m2".to_owned();
        let error = chat.try_say(What::TakeBack { message }).unwrap_err();
        assert!(error.to_string().contains("doesn't wait"), "{error}");

        chat.say("Third");
        fs::write(chat.bench.path("go-end"), "").unwrap();
        chat.wait_for_event("turn.ended", 1);
        sleep(A_WHILE);
        // Until it is known, nothing overtakes it.
        assert_eq!(chat.arrived().0, ["First"]);
        assert_eq!(look(&chat).report.state, State::Working);
        fs::write(go, "").unwrap();
        let report = report(runner);

        assert_eq!(report["state"], "ready", "{report:#}");
        assert_eq!(report["unsure"], json!([]));
        if takes {
            assert_eq!(added(&chat), ["Second"]);
            assert_eq!(chat.arrived().0, ["First", "Third"]);
            assert_eq!(became(&chat), ["m2 added"]);
            assert_eq!(entries(&chat), ["m1 1 -", "m2 1 added", "m3 2 -"]);
        } else {
            assert!(added(&chat).is_empty());
            assert_eq!(chat.arrived().0, ["First", "Second", "Third"]);
            assert_eq!(became(&chat), ["m2 waits"]);
            assert_eq!(entries(&chat), ["m1 1 -", "m2 2 -", "m3 3 -"]);
        }
    }
}

#[test]
fn stop_in_the_same_moment_takes_it_back_or_says_that_the_engine_has_it() {
    for takes in [true, false] {
        let (chat, go) = chat(|go| {
            json!([
                [{"busy": true}, {"adds": {"takes": takes, "until": go}}, {"say": "one"},
                    "until_cancelled"],
                [{"say": "two"}],
            ])
        });
        chat.say("First");
        let runner = chat.runner("0.5");
        chat.wait_for_event("engine.notified", 1);
        add(&chat, "Second");
        chat.wait_for_event("message.adding", 1);
        stop(&chat);
        chat.wait_for_event("stopped", 1);
        fs::write(go, "").unwrap();
        chat.wait_for(State::Ready);
        sleep(A_WHILE);
        // It begins no turn after the "Stop".
        assert_eq!(chat.arrived().0, ["First"]);
        chat.say("Third");
        let report = report(runner);
        assert_eq!(report["state"], "ready", "{report:#}");
        assert_eq!(chat.arrived().0, ["First", "Third"]);
        if takes {
            // This engine takes nothing back.
            assert_eq!(became(&chat), ["m2 added", "m2 kept"]);
            assert_eq!(entries(&chat), ["m1 1 -", "m2 1 kept", "m3 2 -"]);
        } else {
            assert_eq!(became(&chat), ["m2 taken_back"]);
            assert_eq!(entries(&chat), ["m1 1 -", "m2 1 taken_back", "m3 2 -"]);
        }
    }
}

#[test]
fn after_stop_a_message_begins_the_next_turn() {
    let (chat, _) = chat(|_| {
        json!([
            // It takes a while to end, as engines do.
            [{"busy": true}, {"say": "one"}, "until_cancelled", {"think": 400}],
            [{"say": "two"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.3");
    chat.wait_for_event("engine.notified", 1);
    chat.stop();
    add(&chat, "Second");
    report(runner);
    assert!(added(&chat).is_empty());
    assert_eq!(chat.arrived().0, ["First", "Second"]);
    assert_eq!(entries(&chat), ["m1 1 -", "m2 2 -"]);
}

#[test]
fn an_engine_that_dies_with_a_message_on_its_way_never_gets_it_again() {
    let (chat, _) = chat(|_| {
        json!([
            [{"busy": true}, {"adds": {"exit": 3}}, {"say": "one"}, "hang"],
            [{"say": "two"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    add(&chat, "Second");
    let interrupted = report(runner);
    assert_eq!(interrupted["state"], "interrupted", "{interrupted:#}");
    assert_eq!(interrupted["unsure"], json!(["m2"]));
    assert_eq!(interrupted["waiting"], json!([]));
    assert_eq!(entries(&chat), ["m1 1 -", "m2 1 unsure"]);

    chat.say("Third");
    chat.work();
    assert_eq!(chat.arrived().0, ["First", "Third"]);
    assert_eq!(added(&chat), ["Second"]);
}

/// The record as a runner leaves it that went away in this moment.
#[test]
fn a_new_runner_does_not_send_again_what_was_on_its_way_or_in_the_turn() {
    let (chat, _) = chat(|_| json!([[{"busy": false}, {"say": "one"}], [{"say": "two"}]]));
    chat.say("First");
    chat.work();
    for (text, adds) in [("Second", false), ("Third", true), ("Fourth", true)] {
        chat.try_say(message(text, adds)).unwrap();
    }
    let path = chat.dir().join("events.jsonl");
    let mut events = OpenOptions::new().append(true).open(path).unwrap();
    for event in [
        json!({"type": "message.sending", "message": "m2", "turn": 2}),
        json!({"type": "message.adding", "message": "m3", "turn": 2}),
        json!({"type": "message.added", "message": "m3", "turn": 2, "became": "added"}),
        json!({"type": "message.adding", "message": "m4", "turn": 2}),
    ] {
        let mut event = event;
        event["at"] = json!("2026-12-24T11:00:00Z");
        writeln!(events, "{event}").unwrap();
    }
    let interrupted = look(&chat).report;
    assert_eq!(interrupted.state, State::Interrupted);
    assert_eq!(interrupted.unsure, ["m2", "m3", "m4"]);
    assert!(interrupted.waiting.is_empty());

    chat.say("Fifth");
    chat.work();
    assert_eq!(chat.arrived().0, ["First", "Fifth"]);
    assert!(added(&chat).is_empty());
    let expected = ["m1 1 -", "m2 2 -", "m3 2 unsure", "m4 2 unsure", "m5 3 -"];
    assert_eq!(entries(&chat), expected);
}

#[test]
fn a_message_answers_no_open_question() {
    let call = json!({"toolCallId": "1", "kind": "execute", "title": "Push",
        "rawInput": {"command": "git push"}});
    let (chat, go) = chat(|go| {
        json!([[
            {"busy": true}, {"request": call}, {"form": {"q0": {"type": "string"}}},
            {"until_added": 1}, {"say": "got it"}, {"until_exists": go}, "answered", "answered",
        ]])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    wait_until("both questions", || chat.look().open.len() == 2);
    add(&chat, "yes");
    chat.wait_for_event("message.added", 1);
    sleep(A_WHILE);
    let open = chat.look().open;
    let kinds: Vec<_> = open.iter().map(|one| one.kind).collect();
    assert_eq!(kinds, [Kind::Permission, Kind::Form]);
    assert!(chat.bench.events_of("permission.answering").is_empty());
    assert!(chat.bench.events_of("form.answering").is_empty());

    chat.answer("r1", Choice::No).unwrap();
    wait_until("the no", || chat.look().open.len() == 1);
    let (request, values) = ("r2".to_owned(), None);
    chat.try_say(What::Form { request, values }).unwrap();
    wait_until("the form", || chat.look().open.is_empty());
    fs::write(go, "").unwrap();
    report(runner);
    let expected = ["got it", "q1 reject_once", r#"q2 {"action":"decline"}"#];
    assert_eq!(chat.words(), expected);
    assert_eq!(added(&chat), ["yes"]);
}

#[test]
fn the_same_message_said_again_is_one() {
    let (chat, _) =
        chat(|_| json!([[{"busy": true}, {"say": "one"}, {"until_added": 1}, {"think": 300}], []]));
    chat.say("First");
    let runner = chat.runner("0.3");
    chat.wait_for_event("engine.notified", 1);
    let say = || -> Vec<Said> {
        let all = vec![message("Once", true)];
        talk::say(&chat.dir(), &Asker::page(None), Some("k"), all).unwrap()
    };
    let first = say();
    assert_eq!(say(), first);
    chat.wait_for_event("message.added", 1);
    assert_eq!(say(), first);
    report(runner);
    assert_eq!(say(), first);
    assert_eq!(added(&chat), ["Once"]);
    assert_eq!(chat.arrived().0, ["First"]);
}

#[test]
fn an_engine_that_cannot_add_lets_it_wait_and_says_why() {
    let (chat, go) = chat(|go| json!([[{"say": "one"}, {"until_exists": go}], [{"say": "two"}]]));
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    add(&chat, "Second");
    chat.say("Third");
    sleep(A_WHILE);
    let now = look(&chat);
    assert_eq!(now.report.waiting, ["m2", "m3"]);
    let why = &now.why_they_wait;
    assert!(why["m2"].contains("running turn"), "{why:?}");
    // Nobody asked for the other one to be added.
    assert_eq!(why.len(), 1);
    assert!(chat.bench.events_of("message.adding").is_empty());
    stop(&chat);
    fs::write(go, "").unwrap();
    report(runner);
    assert_eq!(chat.arrived().0, ["First"]);
}

#[test]
fn what_begins_a_turn_of_its_own_waits_and_so_does_what_comes_after_it() {
    let (chat, go) = chat(|go| {
        json!([
            [{"busy": true}, {"say": "one"}, {"until_exists": go}],
            [{"busy": true}, {"say": "two"}, {"until_added": 1}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    add(&chat, "/review");
    add(&chat, "Briefly");
    sleep(A_WHILE);
    let why = look(&chat).why_they_wait;
    assert!(why["m2"].contains("command"), "{why:?}");
    assert!(why["m3"].contains("after another"), "{why:?}");
    fs::write(go, "").unwrap();
    report(runner);
    assert_eq!(chat.arrived().0, ["First", "/review"]);
    assert_eq!(added(&chat), ["Briefly"]);
}

#[test]
fn another_mode_counts_from_the_next_turn_on_and_so_does_the_message() {
    let (chat, go) = chat(|go| {
        json!([
            [{"busy": true}, {"say": "one"}, {"until_exists": go}],
            [{"say": "two"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    let mode = "plan".to_owned();
    chat.try_say(What::Mode { mode }).unwrap();
    add(&chat, "Second");
    sleep(A_WHILE);
    let why = look(&chat).why_they_wait;
    assert!(why["m2"].contains("mode"), "{why:?}");
    fs::write(go, "").unwrap();
    report(runner);
    assert_eq!(chat.arrived().0, ["First", "Second"]);
}

/// The same with a level of effort, which is chosen alone.
#[test]
fn another_effort_counts_from_the_next_turn_on_and_so_does_the_message() {
    let bench = Bench::new();
    let (go, models) = (bench.path("go"), bench.path("models.json"));
    let about = json!({
        "current": "maker/large",
        "choices": [{"value": "maker/large", "name": "Large"}],
        "efforts": {"maker/large": ["low", "medium", "high"]},
    });
    fs::write(&models, about.to_string()).unwrap();
    let mut command = bench.engine(&json!([
        [{"busy": true}, {"say": "one"}, {"until_exists": go}],
        [{"say": "two"}],
    ]));
    command.push(format!("models={}", models.display()));
    let chat = Chat::with(bench, command, None, Place::Empty);
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    let effort = "high".to_owned();
    chat.try_say(What::Effort { effort }).unwrap();
    add(&chat, "Second");
    sleep(A_WHILE);
    let why = look(&chat).why_they_wait;
    assert!(why["m2"].contains("effort"), "{why:?}");
    fs::write(go, "").unwrap();
    report(runner);
    assert_eq!(chat.arrived().0, ["First", "Second"]);
}

/// OpenCode says in the first moment of a turn that none is running.
#[test]
fn an_engine_that_refuses_before_it_works_is_asked_once_more() {
    let (chat, go) = chat(|go| {
        json!([
            [{"busy": true}, {"adds": {"takes": false}}, {"until_exists": go}, {"adds": {}},
                {"say": "one"}, {"until_added": 1}],
            [{"busy": true}, {"adds": {"takes": false}}, {"say": "two"}, {"think": 400}],
            [{"say": "three"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("message.sending", 1);
    sleep(A_WHILE);
    add(&chat, "Second");
    chat.wait_for_event("message.added", 1);
    sleep(A_WHILE);
    assert_eq!(became(&chat), ["m2 waits"]);
    fs::write(go, "").unwrap();
    chat.wait_for_event("message.added", 2);
    assert_eq!(became(&chat), ["m2 waits", "m2 added"]);

    // And never more often than that.
    chat.say("Third");
    chat.wait_for_event("message.sending", 2);
    chat.wait_for_event("engine.notified", 2);
    add(&chat, "Fourth");
    report(runner);
    assert_eq!(became(&chat)[2..], ["m4 waits"]);
    assert_eq!(chat.arrived().0, ["First", "Third", "Fourth"]);
    assert_eq!(added(&chat), ["Second"]);
}

/// As Flab's adapter for Claude Code says it.
#[test]
fn the_record_says_what_the_engine_hears_of_it_later() {
    let says = |message: &str, state: &str| {
        json!({"send": ["session/update", {"sessionId": "s1", "update": {
            "sessionUpdate": "session_info_update",
            "_meta": {"flab/steered": {"message": message, "state": state}},
        }}]})
    };
    let (chat, _) = chat(|_| {
        json!([
            [{"busy": true}, {"say": "one"}, {"until_added": 3}, {"think": 200},
                says("m2", "read"), says("m3", "next"), says("m4", "taken_back"),
                // Nobody sent this one.
                says("m9", "read"), {"say": "two"}],
            [{"say": "three"}],
        ])
    });
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    for text in ["a", "b", "c"] {
        add(&chat, text);
    }
    chat.wait_for_event("turn.ended", 1);
    chat.say("Last");
    report(runner);
    // What was taken back isn't sent after all.
    assert_eq!(chat.arrived().0, ["First", "Last"]);
    let expected = [
        "m1 1 -",
        "m2 1 read",
        "m3 1 next",
        "m4 1 taken_back",
        "m5 2 -",
    ];
    assert_eq!(entries(&chat), expected);
}
