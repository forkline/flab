//! Flab's own "Full access", for an engine that has no mode which asks nothing. See
//! `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.

use std::fs;
use std::process::Child;

use flab_runner::FULL_ACCESS;
use flab_runner::asker::Asker;
use flab_runner::talk::{self, BeginsIn, Choice, Conversation, Place, What};
use serde_json::{Value, json};

use crate::bench::{Bench, report, wait_until};
use crate::talk::Chat;

fn command(command: &str) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "execute", "title": "Run it",
        "rawInput": {"command": command},
    }})
}

/// A conversation that a person begins in the field without choosing a mode, unless this changes it.
fn begin(turns: impl Fn(&Bench) -> Value, change: impl Fn(&mut Conversation)) -> Chat {
    let bench = Bench::new();
    let command = bench.engine(&turns(&bench));
    let mut about = Chat::about(command, None, Place::Empty);
    about.engine.begins = Some(BeginsIn::Usual {});
    change(&mut about);
    talk::create(&bench.run_dir(), &about).unwrap();
    Chat { bench }
}

fn choose(chat: &Chat, mode: &str) {
    chat.try_say(What::Mode { mode: mode.into() }).unwrap();
}

fn mode(chat: &Chat) -> String {
    chat.look().mode.unwrap().mode
}

fn wait_for(chat: &Chat, request: &str) {
    wait_until(request, || {
        chat.look().open.iter().any(|one| one.id == request)
    });
}

fn count(chat: &Chat, kind: &str) -> usize {
    chat.bench.events_of(kind).len()
}

/// Lets the engine go on that waits for this file.
fn go_on(chat: &Chat, file: &str) {
    fs::write(chat.bench.path(file), "").unwrap();
}

fn until(bench: &Bench, file: &str) -> Value {
    json!({"until_exists": bench.path(file)})
}

#[test]
fn what_the_engine_asks_is_allowed_once_and_the_record_says_by_whom() {
    let edit = json!({"request": {"toolCallId": "2", "kind": "edit", "title": "a.rs"}});
    let turns = json!([[command("make"), "answered", edit, "answered"]]);
    let chat = begin(|_| turns.clone(), |_| {});
    chat.say("First");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    // Never the engine's own "always", which it would keep.
    assert_eq!(chat.words(), ["q1 allow_once", "q2 allow_once"]);
    let allowed = chat.bench.events_of("permission.allowed");
    assert_eq!(allowed.len(), 2);
    assert_eq!(allowed[0]["option"], "allow_once");
    let call = &allowed[0]["request"]["toolCall"];
    assert_eq!(call["rawInput"]["command"], "make");
    // It was never open, and no person answered.
    for kind in ["permission.asked", "permission.answering"] {
        assert_eq!(count(&chat, kind), 0, "{kind}");
    }
    assert_eq!(report["allowed"], json!([]));
    let set = chat.bench.events_of("mode.set").pop().unwrap();
    assert_eq!(set["mode"], FULL_ACCESS);
    assert_eq!(set["within"], "build");
    let offered = set["modes"].as_array().unwrap().iter();
    let offered: Vec<_> = offered.map(|one| one["mode"].clone()).collect();
    assert_eq!(offered, ["build", "plan", FULL_ACCESS]);
}

#[test]
fn an_engine_without_modes_has_it_too() {
    // The scripted engine has no modes if its script says so.
    let turns = json!([[{"say": "no_modes"}, command("make"), "answered"]]);
    let chat = begin(|_| turns.clone(), |_| {});
    chat.say("First");
    chat.work();
    assert_eq!(chat.words(), ["no_modes", "q1 allow_once"]);
    assert_eq!(mode(&chat), FULL_ACCESS);
}

#[test]
fn everything_else_is_still_for_the_person() {
    let fields = json!({"q0": {"type": "string"}});
    let options = |options: &[&str]| json!({"request_with": [{"toolCallId": "1", "kind": "execute"}, options]});
    let turns = json!([[
        {"form": fields}, "answered",
        // A plan that wants to go on in another mode.
        {"request": {"toolCallId": "1", "kind": "switch_mode", "title": "The plan"}}, "answered",
        // Nobody knows what the difference between two ways to say yes is.
        options(&["allow_once", "allow_once", "reject_once"]), "answered",
        options(&["allow_always", "reject_once"]), "answered",
        // No approval, but a choice without a no.
        options(&["allow_once"]), "answered",
        command("make"), "answered",
    ]]);
    let chat = begin(|_| turns.clone(), |_| {});
    chat.say("First");
    let runner = chat.runner("0.1");
    wait_for(&chat, "r1");
    let request = "r1".into();
    chat.try_say(What::Form {
        request,
        values: None,
    })
    .unwrap();
    for request in ["r2", "r3", "r4", "r5"] {
        wait_for(&chat, request);
        assert_eq!(count(&chat, "permission.allowed"), 0);
        chat.answer(request, Choice::No).unwrap();
    }
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(chat.words().pop().unwrap(), "q6 allow_once");
    assert_eq!(count(&chat, "permission.allowed"), 1);
}

#[test]
fn another_mode_counts_for_the_next_request_of_the_same_turn() {
    let chat = begin(
        |bench| {
            json!([[
                command("one"),
                "answered",
                until(bench, "asks"),
                command("two"),
                "answered",
                until(bench, "free"),
                command("three"),
                "answered",
            ]])
        },
        |_| {},
    );
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("permission.allowed", 1);
    choose(&chat, "build");
    go_on(&chat, "asks");
    wait_for(&chat, "r1");
    assert_eq!(mode(&chat), "build");
    chat.answer("r1", Choice::No).unwrap();
    choose(&chat, FULL_ACCESS);
    go_on(&chat, "free");
    report(runner);
    let said = ["q1 allow_once", "q2 reject_once", "q3 allow_once"];
    assert_eq!(chat.words(), said);
    assert_eq!(mode(&chat), FULL_ACCESS);
}

#[test]
fn a_plan_allows_nothing_by_itself_and_full_access_leaves_it() {
    let turn = json!([command("make"), "answered"]);
    let chat = begin(|_| json!([turn, turn]), |_| {});
    choose(&chat, "plan");
    chat.say("First");
    let runner = chat.runner("0.1");
    wait_for(&chat, "r1");
    assert_eq!(mode(&chat), "plan");
    // In the middle of the turn the engine still only plans.
    choose(&chat, FULL_ACCESS);
    chat.answer("r1", Choice::No).unwrap();
    chat.say("Second");
    report(runner);
    assert_eq!(chat.words(), ["q1 reject_once", "q2 allow_once"]);
    let set = chat.bench.events_of("mode.set").pop().unwrap();
    assert_eq!(set["mode"], FULL_ACCESS);
    assert_eq!(set["within"], "build");
}

#[test]
fn it_ends_when_the_engine_leaves_its_mode() {
    let now = |mode: &str| {
        let options = ["build", "plan"].map(|one| json!({"value": one, "name": one}));
        json!({"send": ["session/update", {"sessionId": "s1", "update": {
            "sessionUpdate": "config_option_update", "configOptions": [{
                "id": "mode", "name": "mode", "type": "select",
                "currentValue": mode, "options": options,
            }],
        }}]})
    };
    let turns = json!([[
        now("build"),
        command("one"),
        "answered",
        now("plan"),
        command("two"),
        "answered",
        now("build"),
        command("three"),
        "answered",
    ]]);
    let chat = begin(|_| turns.clone(), |_| {});
    chat.say("First");
    let runner = chat.runner("0.1");
    wait_for(&chat, "r1");
    assert_eq!(mode(&chat), "plan");
    assert_eq!(count(&chat, "permission.allowed"), 1);
    chat.answer("r1", Choice::No).unwrap();
    // Only the person gives it again.
    wait_for(&chat, "r2");
    assert_eq!(mode(&chat), "build");
    chat.answer("r2", Choice::No).unwrap();
    report(runner);
}

#[test]
fn it_stays_over_a_restart_and_so_does_any_other_choice() {
    let turn = json!([command("make"), "answered"]);
    for (chosen, answers) in [(FULL_ACCESS, 2), ("build", 0)] {
        let chat = begin(|_| json!([turn, turn]), |_| {});
        choose(&chat, chosen);
        for (number, text) in ["First", "Second"].into_iter().enumerate() {
            chat.say(text);
            let runner: Child = chat.runner("0.1");
            if chosen != FULL_ACCESS {
                let request = format!("r{}", number + 1);
                wait_for(&chat, &request);
                chat.answer(&request, Choice::No).unwrap();
            }
            assert_eq!(report(runner)["state"], "ready");
            assert_eq!(mode(&chat), chosen);
        }
        assert_eq!(chat.arrived().1, 1, "the session was loaded");
        assert_eq!(count(&chat, "permission.allowed"), answers);
    }
}

#[test]
fn nothing_is_allowed_after_stop() {
    let turns = json!([["until_cancelled", command("make"), "answered"]]);
    let chat = begin(|_| turns.clone(), |_| {});
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("message.sending", 1);
    chat.stop();
    report(runner);
    assert_eq!(count(&chat, "permission.allowed"), 0);
    assert!(!chat.words().contains(&"q1 allow_once".to_owned()));
}

/// The core refuses it too. Here it is a conversation that has the word for it all the same.
#[test]
fn nobody_but_a_person_on_the_page_gets_it() {
    let change: [&dyn Fn(&mut Conversation); 4] = [
        &|about| about.by = Some(Asker::api()),
        &|about| about.by = Some(Asker::command()),
        &|about| about.by = Some(Asker::conversation("c0")),
        &|about| about.by = Some(Asker::page(Some("board".into()))),
    ];
    for change in change {
        let turns = json!([[command("make"), "answered"]]);
        let chat = begin(|_| turns.clone(), change);
        chat.say("First");
        let runner = chat.runner("0.1");
        wait_for(&chat, "r1");
        assert_eq!(mode(&chat), "build");
        let set = chat.bench.events_of("mode.set").pop().unwrap();
        assert_eq!(set["modes"].as_array().unwrap().len(), 2);
        chat.answer("r1", Choice::No).unwrap();
        report(runner);

        let chat = begin(
            |_| turns.clone(),
            |about| {
                change(about);
                about.engine.begins = None;
                about.engine.mode = Some(FULL_ACCESS.into());
            },
        );
        chat.say("First");
        chat.work();
        let failed = chat.bench.events_of("message.failed");
        assert_eq!(chat.words(), [""; 0], "{failed:?}");
    }
}
