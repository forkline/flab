//! Conversations with a scripted engine: messages, "Stop", other agents and a runner that comes and
//! goes.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use flab_runner::CancellationToken;
use flab_runner::asker::Asker;
use flab_runner::talk::{self, Choice, Conversation, Engine, Place, Report, Said, State, What};
use serde_json::{Value, json};

use crate::agents::{child, status};
use crate::bench::{Bench, report, wait_until};

/// A person who talks to an engine.
pub struct Chat {
    pub bench: Bench,
}

impl Chat {
    /// With a list of turns for the scripted engine, in an empty folder.
    pub fn new(script: &Value) -> Self {
        let bench = Bench::new();
        let command = bench.engine(script);
        Self::with(bench, command, None, Place::Empty)
    }

    pub fn with(bench: Bench, command: Vec<String>, model: Option<&str>, place: Place) -> Self {
        let about = Self::about(command, model, place);
        talk::create(&bench.run_dir(), &about).unwrap();
        Self { bench }
    }

    /// What a person begins.
    pub fn about(command: Vec<String>, model: Option<&str>, place: Place) -> Conversation {
        Conversation {
            prepare: None,
            id: "c1".into(),
            at: "2026-12-24T10:00:00Z".parse().unwrap(),
            by: Some(Asker::page(None)),
            product: None,
            place,
            automation: None,
            makes: None,
            asked: None,
            from: None,
            engine: Engine {
                name: "test".into(),
                command,
                model: model.map(str::to_owned),
                effort: None,
                mode: None,
                shown_mode: None,
                begins: None,
            },
        }
    }

    pub fn dir(&self) -> PathBuf {
        self.bench.run_dir()
    }

    pub fn try_say(&self, what: What) -> flab_runner::Result<Said> {
        let said = talk::say(&self.dir(), &Asker::page(None), None, vec![what])?;
        Ok(said.into_iter().next().unwrap())
    }

    pub fn answer(&self, request: &str, answer: Choice) -> flab_runner::Result<Said> {
        let request = request.to_owned();
        self.try_say(What::Answer { request, answer })
    }

    /// Returns the id of the message.
    pub fn say(&self, text: &str) -> String {
        let along = Vec::new();
        let text = text.to_owned();
        let pictures = Vec::new();
        let what = What::Message {
            text,
            along,
            pictures,
            add: false,
        };
        self.try_say(what).unwrap().id
    }

    pub fn stop(&self) {
        let turn = self.look().turn;
        self.try_say(What::Stop { turn }).unwrap();
    }

    pub fn look(&self) -> Report {
        talk::inspect(&self.dir()).unwrap()
    }

    /// Starts a runner, whose engine ends after so many seconds without use.
    pub fn runner(&self, idle: &str) -> Child {
        let mut command = self.bench.command(env!("CARGO_BIN_EXE_flab-runner"));
        command.arg("talk").arg(self.dir()).args(["--idle", idle]);
        command.stdout(Stdio::piped()).spawn().unwrap()
    }

    /// Lets a runner work until nobody uses the engine any more.
    pub fn work(&self) -> Value {
        report(self.runner("0.1"))
    }

    pub fn wait_for(&self, state: State) {
        wait_until(&format!("{state:?}"), || self.look().state == state);
    }

    pub fn wait_for_event(&self, kind: &str, count: usize) {
        wait_until(kind, || {
            let events = fs::read_to_string(self.dir().join("events.jsonl"));
            let kind = format!(r#""type":"{kind}""#);
            events.is_ok_and(|events| events.matches(&kind).count() >= count)
        });
    }

    /// What survives in the scripted engine.
    pub fn engine(&self) -> Value {
        let session = fs::read(self.bench.path("session.json")).unwrap();
        serde_json::from_slice(&session).unwrap()
    }

    /// The prompts that arrived, and how often the session was loaded.
    pub fn arrived(&self) -> (Vec<String>, u64) {
        let engine = self.engine();
        let prompts = serde_json::from_value(engine["prompts"].clone()).unwrap();
        (prompts, engine["loads"].as_u64().unwrap())
    }

    /// What the engine said in all turns, one piece after the other.
    pub fn words(&self) -> Vec<String> {
        words_in(&self.bench.events_of("engine.notified"))
    }

    /// Looks only at what the engine said. The record also has its command, with the whole script.
    fn assert_said_before_the_last_message(&self, words: &str) {
        let events = self.bench.events();
        let said = events.iter().position(|event| {
            event["type"] == "engine.notified"
                && event["params"]["update"]["content"]["text"] == words
        });
        let sent = events
            .iter()
            .rposition(|event| event["type"] == "message.sending");
        assert!(said.is_some() && said < sent, "{:?}", self.kinds());
    }

    /// The kinds of all events, without the engine's messages.
    pub fn kinds(&self) -> Vec<String> {
        let events = self.bench.events().into_iter();
        let kinds = events.map(|event| event["type"].as_str().unwrap().to_owned());
        kinds.filter(|kind| kind != "engine.notified").collect()
    }
}

/// The words in these messages of an engine, whether as it wrote them or as the record has them.
pub fn words_in(messages: &[Value]) -> Vec<String> {
    let words = messages.iter().filter_map(|message| {
        let update = &message["params"]["update"];
        let is_words = update["sessionUpdate"] == "agent_message_chunk";
        let text = update["content"]["text"].as_str()?;
        is_words.then(|| text.to_owned())
    });
    words.collect()
}

fn says(text: &str) -> Value {
    json!([{ "say": text }])
}

#[test]
fn two_messages_are_two_turns_of_one_engine() {
    let chat = Chat::new(&json!([says("one"), says("two")]));
    assert_eq!(chat.look().state, State::Ready);
    chat.say("First\nwith more");
    chat.say("Second");
    assert_eq!(chat.look().waiting, ["m1", "m2"]);
    let report = chat.work();

    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["title"], "First with more");
    assert_eq!(report["turn"], 2);
    assert_eq!(report["waiting"], json!([]));
    assert_eq!(report["unsure"], json!([]));
    assert_eq!(report["usage"]["tokens"]["total"], 30);
    assert_eq!(report["agents"][0]["id"], "main");
    assert_eq!(report["agents"][0]["state"], "done");
    let prompts = ["First\nwith more", "Second"].map(str::to_owned).to_vec();
    assert_eq!(chat.arrived(), (prompts, 0));
    assert_eq!(
        chat.kinds(),
        [
            "runner.started",
            "engine.starting",
            "engine.started",
            "session.creating",
            "session.opened",
            "session.described",
            "mode.set",
            "model.set",
            "tree.kept",
            "message.sending",
            "turn.ended",
            "usage",
            // One tree, for the end of the first turn and the start of the second.
            "tree.kept",
            "message.sending",
            "turn.ended",
            "usage",
            "tree.kept",
            "engine.idle",
            "engine.stopping",
            "engine.exited",
        ]
    );
}

#[test]
fn each_session_is_described_in_the_record_and_the_report() {
    let turn = |text| json!([{"busy": false}, {"say": text}]);
    let chat = Chat::new(&json!([turn("one"), turn("two")]));
    chat.say("First");
    chat.work();
    chat.say("Second");
    let report = chat.work();

    let kinds = chat.kinds();
    let after_opening = kinds.windows(2).filter(|two| two[0] == "session.opened");
    let after_opening: Vec<_> = after_opening.map(|two| two[1].as_str()).collect();
    assert_eq!(after_opening, ["session.described"; 2]);
    let events = chat.bench.events_of("session.described");
    assert_eq!(events.len(), 2);
    let harness = &report["harness"];
    assert_eq!(*harness, events[1]["harness"], "{report:#}");
    assert_eq!(
        (&harness["id"], &harness["version"], &harness["mode_holder"]),
        (&json!("opencode"), &json!("0"), &json!("engine"))
    );
    assert_eq!(harness["tried"]["state"], "other");
    for operation in [
        "continue_session",
        "delete_session",
        "say_if_working",
        "choose_mode",
    ] {
        assert_eq!(
            harness["operations"][operation]["state"], "can",
            "{operation}"
        );
    }
}

#[test]
fn stop_ends_the_turn_and_the_same_engine_goes_on() {
    let chat = Chat::new(&json!([[{"say": "Let me see"}, "until_cancelled"], says("two")]));
    chat.say("First");
    let runner = chat.runner("0.5");
    chat.wait_for_event("engine.notified", 1);
    // A click that comes too late can't stop the next turn, and one for no turn does nothing.
    let error = chat.try_say(What::Stop { turn: 0 }).unwrap_err();
    assert!(error.to_string().contains("already ended"), "{error}");
    chat.stop();
    chat.wait_for(State::Ready);
    let error = chat.try_say(What::Stop { turn: 1 }).unwrap_err();
    assert!(error.to_string().contains("nothing to stop"), "{error}");
    chat.say("Second");
    let report = report(runner);

    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(chat.arrived().1, 0);
    let ended = chat.bench.events_of("turn.ended");
    let reasons: Vec<_> = ended.iter().map(|event| &event["stop_reason"]).collect();
    assert_eq!(reasons, ["cancelled", "end_turn"]);
    assert_eq!(chat.bench.events_of("stopped")[0]["stop"], "s1");
}

#[test]
fn stop_ends_the_engine_if_other_agents_work() {
    // Once during the turn, and once while only the other agent works.
    for first in [
        json!([
            status("a", "s1", "running"),
            "until_cancelled",
            "end_turn",
            "hang"
        ]),
        json!([status("a", "s1", "running"), "end_turn", "hang"]),
    ] {
        let chat = Chat::new(&json!([first, says("two")]));
        chat.say("First");
        let runner = chat.runner("0.3");
        wait_until("the agent", || chat.look().agents.len() == 2);
        sleep(Duration::from_millis(200));
        let working = chat.look();
        assert_eq!(working.state, State::Working);
        chat.stop();
        chat.wait_for(State::Ready);
        let stopped = serde_json::to_value(chat.look()).unwrap();
        assert_eq!(stopped["agents"][1]["state"], "unknown", "{stopped:#}");
        assert_eq!(stopped.get("reason"), None);

        // The next message loads the same session, in the same runner or in a new one.
        chat.say("Second");
        report(runner);
        if !chat.look().waiting.is_empty() {
            chat.work();
        }
        let prompts = ["First", "Second"].map(str::to_owned).to_vec();
        assert_eq!(chat.arrived(), (prompts, 1));
        assert_eq!(chat.look().state, State::Ready);
    }
}

#[test]
fn an_engine_that_does_not_end_the_turn_after_stop_is_ended() {
    let chat = Chat::new(&json!([[{"say": "x"}, "hang"], says("two")]));
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    chat.stop();
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["agents"][0]["state"], "stopped");
    assert_eq!(chat.bench.events_of("turn.interrupted").len(), 1);
}

#[test]
fn an_engine_that_ends_between_two_turns_is_started_again() {
    let chat = Chat::new(&json!([
        [{"say": "one"}, "end_turn", {"think": 100}, {"exit": 3}],
        says("two"),
    ]));
    chat.say("First");
    let runner = chat.runner("never");
    // The runner ends too, because there is nothing left to do for it.
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    chat.say("Second");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    let prompts = ["First", "Second"].map(str::to_owned).to_vec();
    assert_eq!(chat.arrived(), (prompts, 1));
}

/// An engine can keep a message until what it does by itself has ended, and says so. If it is gone
/// before it answers, the runner only sees the connection close.
#[test]
fn a_message_that_the_engine_still_kept_is_said_to_be_not_sent_when_the_engine_ends() {
    let keeps = json!({"send": ["session/update", {"sessionId": "s1", "update": {
        "sessionUpdate": "session_info_update", "_meta": {"flab/queued": true},
    }}]});
    let chat = Chat::new(&json!([[keeps, {"say": "of its own"}, {"think": 300}, {"exit": 3}]]));
    chat.say("First");
    let interrupted = report(chat.runner("never"));
    assert_eq!(interrupted["state"], "interrupted", "{interrupted:#}");
    let reason = interrupted["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("Your message wasn't sent: ") && reason.contains("exit status: 3"),
        "{reason}"
    );
    // Nobody has to wonder whether it arrived.
    assert_eq!(interrupted["unsure"], json!([]));
}

/// Flab's adapter for Claude Code answers when its `claude` is gone. The runner can read that
/// before the connection closes, and must not send what waits into it.
#[test]
fn what_waits_is_not_sent_to_an_engine_that_answered_that_it_has_ended() {
    let chat = Chat::new(&json!([[{"think": 300}, {"gone": "the program ended"}], says("two")]));
    chat.say("First");
    // The runner ends once idle, so that this fails, and doesn't wait, if what waits is sent.
    let runner = chat.runner("0.1");
    chat.wait_for_event("message.sending", 1);
    chat.say("And then commit it");
    let interrupted = report(runner);
    assert_eq!(interrupted["state"], "interrupted", "{interrupted:#}");
    assert_eq!(interrupted["waiting"], json!(["m2"]));
    assert_eq!(interrupted["held"], "the program ended");
    assert_eq!(chat.arrived().0, ["First"]);

    // Also with a message that it still kept, in words that say so once.
    let keeps = json!({"send": ["session/update", {"sessionId": "s1", "update": {
        "sessionUpdate": "session_info_update", "_meta": {"flab/queued": true},
    }}]});
    let gone = json!({"gone": "Your message wasn't sent: the program ended"});
    let chat = Chat::new(&json!([[keeps, gone]]));
    chat.say("First");
    let interrupted = report(chat.runner("0.1"));
    assert_eq!(
        interrupted["reason"],
        "Your message wasn't sent: the program ended"
    );
    assert_eq!(interrupted["unsure"], json!([]));
}

/// The engine passed it on, or somebody ended the runner, who may have missed that it did.
#[test]
fn a_message_that_may_have_arrived_is_never_said_to_be_not_sent() {
    let queued = |queued: bool| {
        json!({"send": ["session/update", {"sessionId": "s1", "update": {
            "sessionUpdate": "session_info_update", "_meta": {"flab/queued": queued},
        }}]})
    };
    let passed_on = json!([[queued(true), queued(false), {"think": 300}, {"exit": 3}]]);
    // What it started holds its output open, so its last words may still come.
    let held_open = json!([[queued(true), {"run": "sleep 2 &"}, {"exit": 3}]]);
    for script in [passed_on, held_open] {
        let chat = Chat::new(&script);
        chat.say("First");
        let interrupted = report(chat.runner("never"));
        assert_eq!(interrupted["state"], "interrupted", "{interrupted:#}");
        let reason = interrupted["reason"].as_str().unwrap();
        assert!(!reason.contains("wasn't sent"), "{reason}");
        assert_eq!(interrupted["unsure"], json!(["m1"]), "{interrupted:#}");
    }
}

#[test]
fn an_engine_that_ends_in_a_turn_interrupts_it_and_what_waits_stays() {
    let chat = Chat::new(&json!([
        [{"say": "one"}, {"think": 300}, {"exit": 3}],
        says("two"),
        says("three"),
    ]));
    chat.say("First");
    let runner = chat.runner("never");
    chat.wait_for_event("message.sending", 1);
    chat.say("And then commit it");
    let interrupted = report(runner);
    assert_eq!(interrupted["state"], "interrupted", "{interrupted:#}");
    let reason = interrupted["reason"].as_str().unwrap();
    assert!(reason.contains("exit status: 3"), "{reason}");
    // The engine answered, so the message did arrive.
    assert_eq!(interrupted["unsure"], json!([]));
    assert_eq!(interrupted["waiting"], json!(["m2"]));
    assert_eq!(interrupted["held"], interrupted["reason"]);

    // Whoever says something new goes on, and then what waited goes first.
    chat.say("Go on");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    let prompts = ["First", "And then commit it", "Go on"];
    assert_eq!(chat.arrived().0, prompts.map(str::to_owned));
}

#[test]
fn what_the_engine_writes_between_two_turns_counts_as_work() {
    let first = json!([
        {"say": "one"}, "end_turn", {"think": 300},
        {"busy": true}, {"say": "By the way"}, {"think": 300}, {"busy": false},
    ]);
    let chat = Chat::new(&json!([first]));
    chat.say("First");
    let runner = chat.runner("0.6");
    chat.wait_for_event("agents.waiting", 1);
    assert_eq!(chat.look().state, State::Working);
    assert_eq!(report(runner)["state"], "ready");
    // The time without use began again.
    let kinds = chat.kinds();
    let place = |kind: &str| kinds.iter().position(|one| one == kind).unwrap();
    assert!(place("turn.ended") < place("agents.waiting"));
    assert!(place("agents.settled") < place("engine.idle"));
}

/// The most dangerous moment: the runner ends because nobody used it, and just then a message comes.
/// Whoever writes it starts a runner only if there is none, as the core does.
#[test]
fn a_message_that_comes_while_the_runner_ends_arrives_once() {
    const MESSAGES: usize = 25;
    let turns: Vec<_> = (0..MESSAGES).map(|_| says("ok")).collect();
    let chat = Chat::new(&json!(turns));
    let mut runners = Vec::new();
    for number in 0..MESSAGES {
        chat.say(&format!("Message {number}"));
        if !talk::has_runner(&chat.dir()).unwrap() {
            runners.push(chat.runner("0.03"));
        }
        // From long before the end to well after it.
        chat.wait_for_event("turn.ended", number + 1);
        sleep(Duration::from_millis(number as u64 * 6));
    }
    let started = runners.len();
    for runner in runners {
        report(runner);
    }
    let prompts: Vec<_> = (0..MESSAGES).map(|n| format!("Message {n}")).collect();
    assert_eq!(chat.arrived().0, prompts, "with {started} runners");
    assert!(chat.look().waiting.is_empty() && chat.look().unsure.is_empty());
}

#[test]
fn many_runners_that_want_one_conversation_send_each_message_once() {
    let turns: Vec<_> = (0..12).map(|_| json!([{"think": 20}])).collect();
    let chat = Chat::new(&json!(turns));
    let mut runners = Vec::new();
    std::thread::scope(|scope| {
        for writer in 0..4 {
            let chat = &chat;
            scope.spawn(move || {
                for number in 0..3 {
                    chat.say(&format!("{writer} {number}"));
                }
            });
        }
        // They don't even look whether there is one.
        runners = (0..5).map(|_| chat.runner("0.2")).collect();
    });
    for runner in runners {
        report(runner);
    }
    if !chat.look().waiting.is_empty() {
        chat.work();
    }
    let (mut prompts, _) = chat.arrived();
    assert_eq!(prompts.len(), 12, "{prompts:?}");
    for writer in 0..4 {
        let own: Vec<_> = prompts
            .iter()
            .filter(|text| text.starts_with(&writer.to_string()))
            .collect();
        assert!(own.is_sorted(), "{own:?}");
    }
    prompts.sort();
    prompts.dedup();
    assert_eq!(prompts.len(), 12);
}

#[test]
fn messages_during_a_turn_wait_and_one_can_be_taken_back() {
    let chat = Chat::new(&json!([
        [{"say": "one"}, {"think": 500}],
        says("two"),
    ]));
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("message.sending", 1);
    let wrong = chat.say("Wrong");
    chat.say("Second");
    assert_eq!(chat.look().waiting, ["m2", "m3"]);
    let take_back = |message: &str| {
        let message = message.to_owned();
        chat.try_say(What::TakeBack { message })
    };
    take_back(&wrong).unwrap();
    assert_eq!(chat.look().waiting, ["m3"]);
    // The first one went out, the second one is gone, and there is no ninth.
    for (message, expected) in [
        ("m1", "doesn't wait"),
        ("m2", "doesn't wait"),
        ("m9", "no message"),
    ] {
        let error = take_back(message).unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
    }
    report(runner);
    let prompts = ["First", "Second"].map(str::to_owned).to_vec();
    assert_eq!(chat.arrived(), (prompts, 0));
}

#[test]
fn a_second_runner_leaves_the_first_one_alone() {
    let chat = Chat::new(&json!([[{"think": 600}]]));
    chat.say("First");
    let first = chat.runner("0.1");
    chat.wait_for_event("message.sending", 1);
    let start = Instant::now();
    let second = report(chat.runner("0.1"));
    assert_eq!(second["state"], "working", "{second:#}");
    assert!(start.elapsed() < Duration::from_millis(500));
    assert_eq!(report(first)["state"], "ready");
    assert_eq!(chat.bench.events_of("runner.started").len(), 1);
}

/// The record of a runner that ended in the middle of a turn. No process is stopped for it.
fn interrupted(chat: &Chat, more: &[Value]) {
    let mut events = vec![
        json!({"type": "runner.started", "runner_pid": 1}),
        json!({"type": "session.opened", "session": "s1"}),
        json!({"type": "message.sending", "message": "m1", "turn": 1}),
    ];
    events.extend(more.iter().cloned());
    let mut text = String::new();
    for mut event in events {
        event["at"] = json!("2026-12-24T10:00:01Z");
        text += &format!("{event}\n");
    }
    // Its last line was cut short.
    text += r#"{"at":"2026-12-24T10:00:02Z","type":"turn.en"#;
    fs::write(chat.dir().join("events.jsonl"), text).unwrap();
    let session = json!({"number": 1, "turns": 0, "calls": []}).to_string();
    fs::write(chat.bench.path("session.json"), session).unwrap();
}

#[test]
fn a_turn_whose_runner_went_away_is_interrupted_and_not_sent_again() {
    let chat = Chat::new(&json!([says("two")]));
    chat.say("First");
    let call = json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "Task a: ls"});
    let of = |step: Value| {
        let [method, params] = [&step["send"][0], &step["send"][1]];
        json!({"type": "engine.notified", "method": method, "params": params})
    };
    interrupted(
        &chat,
        &[
            of(status("a", "s1", "running")),
            of(child("a", "s1", json!({"type": "update", "update": call}))),
        ],
    );
    let before = serde_json::to_value(chat.look()).unwrap();
    assert_eq!(before["state"], "interrupted", "{before:#}");
    assert_eq!(before["reason"], "the runner went away");
    assert_eq!(before["unsure"], json!(["m1"]));
    // A record from before sessions were described says nothing about the engine.
    assert_eq!(before["session"], "s1");
    assert_eq!(before.get("harness"), None);
    assert_eq!(before["waiting"], json!([]));
    let states = ["unknown", "unknown"];
    assert_eq!(before["agents"][0]["state"], states[0]);
    assert_eq!(before["agents"][1]["state"], states[1]);

    // A runner that finds nothing to do sends nothing, and the state stays.
    let same = chat.work();
    assert_eq!(same["state"], "interrupted", "{same:#}");
    assert_eq!(chat.engine()["turns"], 0);

    chat.say("Second");
    let after = chat.work();
    assert_eq!(after["state"], "ready", "{after:#}");
    // Still nobody knows about the first one.
    assert_eq!(after["unsure"], json!(["m1"]));
    assert_eq!(chat.arrived(), (vec!["Second".to_owned()], 1));
}

#[test]
fn a_session_that_the_engine_cannot_load_is_never_replaced() {
    let chat = Chat::new(&json!([says("one"), says("two")]));
    chat.say("First");
    chat.work();
    let session = fs::read_to_string(chat.bench.path("session.json")).unwrap();
    let other = session.replace(r#""number":1"#, r#""number":7"#);
    fs::write(chat.bench.path("session.json"), &other).unwrap();

    chat.say("Second");
    let lost = chat.work();
    assert_eq!(lost["state"], "ready", "{lost:#}");
    assert_eq!(lost["lost"], "there is no such session");
    assert_eq!(lost["session"], "s1");
    assert_eq!(lost["waiting"], json!(["m2"]));
    let held = lost["held"].as_str().unwrap();
    assert!(held.contains("can't load"), "{held}");
    assert_eq!(chat.arrived().0, ["First"]);
    assert_eq!(chat.bench.events_of("session.creating").len(), 1);

    // It was only gone for a while. A new runner tries again.
    fs::write(chat.bench.path("session.json"), session).unwrap();
    let back = chat.work();
    assert_eq!(back.get("lost"), None, "{back:#}");
    assert_eq!(chat.arrived().0, ["First", "Second"]);
}

#[test]
fn time_without_use_counts_only_when_nothing_works() {
    let first = json!([
        status("a", "s1", "running"), {"say": "I wait"}, "end_turn", {"think": 1200},
        status("a", "s1", "completed"), {"busy": true}, {"think": 300},
        {"say": "It is done"}, {"busy": false},
    ]);
    let chat = Chat::new(&json!([first]));
    chat.say("First");
    let runner = chat.runner("0.2");
    chat.wait_for_event("agents.waiting", 1);
    let waiting = serde_json::to_value(chat.look()).unwrap();
    assert_eq!(waiting["state"], "working", "{waiting:#}");
    let agents = &waiting["agents"];
    assert_eq!(
        [&agents[0]["state"], &agents[1]["state"]],
        ["waiting", "working"]
    );
    assert_eq!(agents[0]["waits_for"], 1);
    assert_eq!(agents[1]["parent"], "main");
    let report = report(runner);
    assert_eq!(report["agents"][1]["state"], "done", "{report:#}");
    assert_eq!(report["usage"]["without_agents"], 1);
    let events = chat.bench.events();
    let place = |kind: &str| {
        events
            .iter()
            .position(|event| event["type"] == kind)
            .unwrap()
    };
    let last = events
        .iter()
        .rposition(|event| event["type"] == "engine.notified");
    assert!(last.unwrap() < place("agents.settled"));
    assert!(place("agents.settled") < place("engine.idle"));
    // What the map draws: the turn, the wait for the other one, and what it then did by itself.
    let spans = report["agents"][0]["spans"].as_array().unwrap();
    let states: Vec<_> = spans.iter().map(|span| &span["state"]).collect();
    assert_eq!(
        states,
        ["working", "waiting", "working", "waiting"],
        "{report:#}"
    );
    assert!(
        spans.iter().all(|span| span["to"].is_string()),
        "{report:#}"
    );
    assert_eq!(report["agents"][1]["spans"][0]["state"], "there");
}

/// OpenCode loses the main agent's words if a message comes in that time.
#[test]
fn a_message_waits_while_the_main_agent_goes_on_by_itself() {
    let first = json!([
        status("a", "s1", "running"), "end_turn", status("a", "s1", "completed"),
        {"think": 500}, {"busy": true}, {"think": 800}, {"say": "By itself"}, {"busy": false},
    ]);
    let chat = Chat::new(&json!([first, says("two")]));
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("agents.waiting", 1);
    chat.say("Second");
    sleep(Duration::from_millis(200));
    assert_eq!(chat.look().waiting, ["m2"]);
    report(runner);
    chat.assert_said_before_the_last_message("By itself");
    assert_eq!(chat.arrived().0, ["First", "Second"]);
}

#[test]
fn a_message_waits_for_an_engine_that_is_slow_to_say_whether_it_works() {
    let first = json!([
        status("a", "s1", "running"), {"slow_to_answer": 7000}, "end_turn", {"busy": true},
        status("a", "s1", "completed"), {"think": 8000}, {"say": "By itself"}, {"busy": false},
    ]);
    let chat = Chat::new(&json!([first, [{"busy": false}, {"say": "two"}]]));
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("agents.waiting", 1);
    chat.say("Second");
    report(runner);
    chat.assert_said_before_the_last_message("By itself");
    assert_eq!(chat.arrived().0, ["First", "Second"]);
}

#[test]
fn a_message_does_not_wait_for_agents_in_the_background() {
    let bench = Bench::new();
    // The agents work until the test has looked.
    let looked = bench.path("looked");
    let first = json!([
        status("a", "s1", "running"), status("b", "a", "running"), "end_turn",
        {"until_exists": looked},
        status("b", "a", "completed"), status("a", "s1", "completed"),
    ]);
    let script = json!([first, [{"busy": false}, {"say": "two"}]]);
    let command = bench.engine(&script);
    let chat = Chat::with(bench, command, None, Place::Empty);
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("agents.waiting", 1);
    chat.say("Second");
    chat.wait_for_event("turn.ended", 2);
    let between = serde_json::to_value(chat.look()).unwrap();
    assert_eq!(between["state"], "working", "{between:#}");
    let agents = &between["agents"];
    assert_eq!(agents[1]["parent"], "main");
    assert_eq!(agents[2]["parent"], "a");
    assert_eq!(agents[2]["state"], "working");
    fs::write(looked, "").unwrap();
    let report = report(runner);
    assert_eq!(report["agents"][2]["state"], "done", "{report:#}");
}

#[test]
fn an_engine_that_cannot_start_holds_the_message() {
    let chat = Chat::with(
        Bench::new(),
        vec!["no-such-engine".into()],
        None,
        Place::Empty,
    );
    chat.say("First");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    let held = report["held"].as_str().unwrap();
    assert!(held.contains("could not start no-such-engine"), "{held}");
    assert_eq!(report["waiting"], json!(["m1"]));
    assert_eq!(chat.bench.events_of("engine.starting").len(), 1);
    // It can still be taken back.
    let message = "m1".to_owned();
    chat.try_say(What::TakeBack { message }).unwrap();
    assert_eq!(chat.work()["held"], json!(null));
    assert_eq!(chat.bench.events_of("engine.starting").len(), 1);
}

#[test]
fn an_error_ends_the_turn_and_not_the_engine() {
    let chat = Chat::new(&json!([[{"fail": "no money"}], says("two")]));
    chat.say("First");
    chat.say("Second");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    let ended = &chat.bench.events_of("turn.ended")[0];
    assert_eq!(ended["stop_reason"], "error");
    assert_eq!(ended["error"], "no money");
    assert_eq!(chat.arrived().1, 0);
}

#[test]
fn a_chosen_model_counts_from_the_next_message() {
    let chat = Chat::new(&json!([says("one"), says("two")]));
    chat.say("First");
    let runner = chat.runner("0.3");
    chat.wait_for_event("turn.ended", 1);
    let model = Some("fake/large".to_owned());
    chat.try_say(What::Model { model }).unwrap();
    chat.say("Second");
    let report = report(runner);
    assert_eq!(report["model"], "fake/large", "{report:#}");
    let kinds = chat.kinds();
    let set = kinds.iter().rposition(|kind| kind == "model.set").unwrap();
    assert_eq!(kinds[set + 1], "message.sending");
}

#[test]
fn a_model_that_the_engine_denies_is_not_asked_of_it_and_the_refusal_has_the_reason() {
    let bench = Bench::new();
    let models = bench.path("models.json");
    fs::write(&models, "null").unwrap();
    let mut command = bench.engine(&json!([says("one")]));
    command.push(format!("models={}", models.display()));
    let chat = Chat::with(bench, command, Some("fake/large"), Place::Empty);
    chat.say("First");
    let report = chat.work();
    // The message waits, with the reason of the description.
    let held = report["held"].as_str().unwrap_or_default();
    assert!(
        held.contains("this engine doesn't offer a choice of models"),
        "{report:#}"
    );
    assert_eq!(chat.bench.events_of("model.setting").len(), 0);
    assert_eq!(chat.bench.events_of("message.sending").len(), 0);
}

/// An engine that leaves all settings out when it opens a session denies nothing.
#[test]
fn a_model_is_still_asked_of_an_engine_that_says_nothing_about_models() {
    let bench = Bench::new();
    let command = bench.engine(&json!([[{"say": "one"}, {"run": ": no_settings"}]]));
    let chat = Chat::with(bench, command, Some("fake/large"), Place::Empty);
    chat.say("First");
    let report = chat.work();
    assert_eq!(report["model"], "fake/large", "{report:#}");
    assert_eq!(chat.bench.events_of("model.setting").len(), 1);
}

#[test]
fn a_line_from_a_newer_flab_is_ignored_and_the_same_key_counts_once() {
    let chat = Chat::new(&json!([says("one"), says("two")]));
    let say = || {
        let text = "First".to_owned();
        let along = Vec::new();
        let what = vec![What::Message {
            text,
            along,
            pictures: Vec::new(),
            add: false,
        }];
        talk::say(&chat.dir(), &Asker::command(), Some("k1"), what).unwrap()
    };
    let first = say();
    assert_eq!(say(), first);
    let file = chat.dir().join("said.jsonl");
    let mut said = fs::read_to_string(&file).unwrap();
    said +=
        "{\"id\":\"x1\",\"at\":\"2026-12-24T10:00:00Z\",\"type\":\"dance\"}\n{\"id\":\"m2\",\"a";
    fs::write(&file, &said).unwrap();
    // The one that was cut short doesn't take the next one with it.
    assert_eq!(chat.say("Second"), "m2");
    chat.work();
    assert_eq!(chat.arrived().0, ["First", "Second"]);
    assert!(fs::read_to_string(&file).unwrap().starts_with(&said));
    let empty = What::Message {
        text: " \n".into(),
        along: Vec::new(),
        pictures: Vec::new(),
        add: false,
    };
    assert!(chat.try_say(empty).is_err());
}

#[test]
fn a_runner_that_is_told_to_stop_interrupts_the_turn() {
    let chat = Chat::new(&json!([["hang"]]));
    chat.say("First");
    let context = talk::Context {
        look: talk::LOOK,
        shutdown: CancellationToken::new(),
        idle: None,
        server: None,
        lists: true,
    };
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let shutdown = async {
            while !chat.dir().join("events.jsonl").exists()
                || chat.bench.events_of("message.sending").is_empty()
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            context.shutdown.cancel();
        };
        let dir = chat.dir();
        let (worked, ()) = tokio::join!(talk::work(&dir, &context), shutdown);
        worked.unwrap();
    });
    let report = chat.look();
    assert_eq!(report.state, State::Interrupted);
    assert_eq!(
        report.reason.as_deref(),
        Some("the runner was told to stop")
    );
    assert_eq!(report.unsure, ["m1"]);
    assert!(!report.runner);
}

/// What the engine was asked to delete.
fn deleted(chat: &Chat) -> Value {
    chat.engine()["deleted"].clone()
}

#[test]
fn a_delete_has_the_engine_delete_the_sessions_of_this_conversation_and_no_other() {
    let chat = Chat::new(&json!([says("fine")]));
    // The engine has sessions that other conversations made.
    let other = json!({"number": 7, "turns": 0, "calls": []});
    fs::write(chat.bench.path("session.json"), other.to_string()).unwrap();
    chat.say("First");
    chat.work();
    assert_eq!(deleted(&chat), json!([]));
    chat.try_say(What::Delete {}).unwrap();
    // Nothing comes after it.
    let title = What::Title {
        title: "Late".into(),
    };
    let message = What::Message {
        text: "Late".into(),
        along: Vec::new(),
        pictures: Vec::new(),
        add: false,
    };
    for what in [title, message, What::Delete {}] {
        let error = chat.try_say(what).unwrap_err().to_string();
        assert!(error.contains("being deleted"), "{error}");
    }
    chat.work();
    assert_eq!(deleted(&chat), json!(["s8"]));
    assert_eq!(chat.bench.events_of("session.deleted").len(), 1);
    assert_eq!(talk::forgetting(&chat.dir()).unwrap(), Default::default());
    // A second look doesn't ask again.
    chat.work();
    assert_eq!(deleted(&chat), json!(["s8"]));
    assert_eq!(chat.arrived().0, ["First"]);
}

#[test]
fn an_engine_that_cannot_delete_a_session_is_said_to_have_kept_it() {
    let chat = Chat::new(&json!([[{"say": "fine"}, {"run": ": keeps_sessions"}]]));
    chat.say("First");
    chat.work();
    chat.try_say(What::Delete {}).unwrap();
    chat.work();
    let engine = talk::forgetting(&chat.dir()).unwrap();
    assert!(!engine.pending && !engine.unknown);
    assert!(engine.kept.unwrap().contains("doesn't offer"));
    assert_eq!(deleted(&chat), json!([]));
}

#[test]
fn a_runner_that_holds_the_engine_deletes_the_session_and_ends() {
    let chat = Chat::new(&json!([says("fine")]));
    chat.say("First");
    let mut runner = chat.runner("never");
    chat.wait_for_event("turn.ended", 1);
    chat.wait_for(State::Ready);
    chat.try_say(What::Delete {}).unwrap();
    wait_until("the runner to end", || runner.try_wait().unwrap().is_some());
    assert_eq!(deleted(&chat), json!(["s1"]));
    assert_eq!(chat.bench.events_of("engine.starting").len(), 1);
}

#[test]
fn nothing_is_removed_while_something_works() {
    let chat = Chat::new(&json!([["hang"]]));
    chat.say("First");
    let mut runner = chat.runner("never");
    chat.wait_for_event("message.sending", 1);
    for what in [What::Delete {}, What::RemoveCopy {}] {
        let error = chat.try_say(what).unwrap_err().to_string();
        assert!(error.contains("stop it first"), "{error}");
    }
    chat.stop();
    wait_until("the turn to end", || chat.look().state == State::Ready);
    // There is no copy, only an empty folder.
    let error = chat.try_say(What::RemoveCopy {}).unwrap_err().to_string();
    assert!(error.contains("no private copy"), "{error}");
    chat.try_say(What::Delete {}).unwrap();
    wait_until("the runner to end", || runner.try_wait().unwrap().is_some());
}

/// The one of a test is over when its folder is, and no runner may outlive that.
#[test]
fn a_runner_whose_folder_is_gone_or_another_one_ends_its_engine_and_itself() {
    for replace in [false, true] {
        let chat = Chat::new(&json!([says("fine")]));
        chat.say("First");
        let context = talk::Context {
            look: Duration::from_millis(50),
            shutdown: CancellationToken::new(),
            idle: None,
            server: None,
            lists: true,
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async {
            let dir = chat.dir();
            let away = async {
                while chat.look().state != State::Ready || chat.look().session.is_none() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                fs::rename(&dir, dir.with_extension("away")).unwrap();
                if replace {
                    fs::create_dir(&dir).unwrap();
                    fs::write(dir.join("lock"), "").unwrap();
                }
            };
            let worked = tokio::time::timeout(Duration::from_secs(20), async {
                tokio::join!(talk::work(&dir, &context), away).0
            });
            worked.await.expect("the runner ends by itself").unwrap();
        });
        // It didn't make the folder again, and wrote nothing into another one.
        let dir = chat.dir();
        if replace {
            let names = fs::read_dir(&dir).unwrap().count();
            assert_eq!(names, 1);
        } else {
            assert!(!dir.exists());
        }
        let kept = fs::read_to_string(dir.with_extension("away").join("events.jsonl")).unwrap();
        assert!(kept.contains(r#""type":"engine.exited""#), "{kept}");
    }
}

#[test]
fn an_engine_that_was_asked_and_never_heard_from_is_not_said_to_have_kept_anything() {
    let chat = Chat::new(&json!([says("fine")]));
    chat.say("First");
    chat.work();
    chat.try_say(What::Delete {}).unwrap();
    // As a runner leaves it that asked and died before it wrote down the answer.
    let record = chat.dir().join("events.jsonl");
    let line = json!({"at": "2026-12-24T10:00:00Z", "type": "session.deleting", "session": "s1"});
    let mut all = fs::read_to_string(&record).unwrap();
    all.push_str(&format!("{line}\n"));
    fs::write(&record, all).unwrap();
    assert!(talk::forgetting(&chat.dir()).unwrap().unknown);
    // And nobody can ask again.
    let about = chat.dir().join("conversation.json");
    let mut changed: Value = serde_json::from_slice(&fs::read(&about).unwrap()).unwrap();
    changed["engine"]["command"] = json!(["/nowhere/engine"]);
    fs::write(&about, changed.to_string()).unwrap();
    chat.work();
    let engine = talk::forgetting(&chat.dir()).unwrap();
    assert_eq!(
        (engine.pending, engine.unknown, engine.kept),
        (false, true, None)
    );
}

#[test]
fn a_read_that_fails_for_a_moment_does_not_end_the_engine() {
    let chat = Chat::new(&json!([says("fine")]));
    chat.say("First");
    let mut runner = chat.runner("never");
    chat.wait_for_event("turn.ended", 1);
    chat.wait_for(State::Ready);
    let said = chat.dir().join("said.jsonl");
    let mode = |mode| fs::set_permissions(&said, fs::Permissions::from_mode(mode));
    // As a disk that doesn't answer for a moment.
    mode(0o000).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    mode(0o600).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    let ended = runner.try_wait().unwrap();
    chat.try_say(What::Delete {}).unwrap();
    wait_until("the runner to end", || runner.try_wait().unwrap().is_some());
    assert_eq!(ended, None);
    assert_eq!(chat.bench.events_of("engine.starting").len(), 1);
}
