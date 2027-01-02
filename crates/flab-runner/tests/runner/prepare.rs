//! The commands that prepare a private copy, in a conversation and in a stage.

use std::fs;

use flab_runner::Preparation;
use flab_runner::asker::Asker;
use flab_runner::talk::{self, Conversation, Engine, Place, State, What};
use serde_json::{Value, json};

use crate::bench::{Bench, wait_until};
use crate::talk::Chat;

fn preparation(commands: &[&str]) -> Preparation {
    Preparation {
        commands: commands.iter().map(|one| (*one).to_owned()).collect(),
        timeout_seconds: 60,
        ask: None,
    }
}

/// A conversation in a private copy, whose agent notes in `seen` what is in `prepared`.
fn chat(prepare: Preparation) -> Chat {
    let bench = Bench::new();
    let place = Place::Copy {
        repository: bench.repository(),
        commit: bench.ask_git(&["rev-parse", "HEAD"]),
        taken: Vec::new(),
        included: Vec::new(),
    };
    let turn = json!([{"run": "cat prepared > seen 2>/dev/null || echo unprepared > seen"}]);
    let script = json!([turn.clone(), turn]);
    let about = Conversation {
        prepare: Some(prepare),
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
            command: bench.engine(&script),
            model: None,
            effort: None,
            mode: None,
            shown_mode: None,
            begins: None,
        },
    };
    talk::create(&bench.run_dir(), &about).unwrap();
    Chat { bench }
}

/// What the agent saw in its latest turn.
fn seen(chat: &Chat) -> String {
    fs::read_to_string(chat.dir().join("worktree/seen")).unwrap()
}

fn kinds(bench: &Bench) -> Vec<String> {
    let events = bench.events();
    let kinds = events.iter().filter_map(|event| event["type"].as_str());
    let kinds = kinds.filter(|kind| kind.starts_with("prepare.") || *kind == "message.sending");
    kinds.map(str::to_owned).collect()
}

/// The one step that shows it in the conversation, as its entry is after all changes.
fn step(chat: &Chat) -> Value {
    let dir = chat.dir();
    let mut entries = talk::Entries::new(&dir).unwrap();
    let mut step = None;
    for change in entries.read(&dir, u64::MAX / 2).unwrap().steps {
        match change {
            talk::Step::New { n, entry }
                if entry.get("title") == Some(&json!("Prepare the copy")) =>
            {
                step = Some((n, entry));
            }
            talk::Step::Change { n, fields } => {
                if let Some((of, entry)) = &mut step
                    && *of == n
                {
                    talk::change(entry, fields);
                }
            }
            _ => {}
        }
    }
    Value::Object(step.expect("there is a step").1)
}

#[test]
fn commands_run_in_the_copy_in_their_order_before_the_first_turn() {
    let chat = chat(preparation(&[
        "echo one > prepared; echo first-said",
        "echo two >> prepared",
    ]));
    chat.say("Go");
    chat.work();

    assert_eq!(
        kinds(&chat.bench),
        [
            "prepare.starting",
            "prepare.finished",
            "prepare.starting",
            "prepare.finished",
            "prepare.done",
            "message.sending"
        ]
    );
    assert_eq!(seen(&chat), "one\ntwo\n");
    // Not in the person's own folder.
    assert!(!chat.bench.repository().join("prepared").exists());
    let step = step(&chat);
    assert_eq!(step["state"], "completed");
    assert!(step["output"].as_str().unwrap().contains("first-said"));
    assert!(chat.look().unprepared.is_none());

    // Once for a copy, and not for each turn or runner.
    chat.say("Again");
    chat.work();
    assert_eq!(chat.bench.events_of("prepare.starting").len(), 2);
}

#[test]
fn after_a_failure_no_agent_starts_until_the_person_says_how_to_go_on() {
    // It goes well once the file is beside the copy.
    let chat = chat(preparation(&["echo nearly; cat ../fixed", "echo after"]));
    chat.say("Go");
    chat.work();

    let unprepared = chat.look().unprepared.expect("it waits");
    assert_eq!(
        unprepared.command.as_deref(),
        Some("echo nearly; cat ../fixed")
    );
    assert!(
        unprepared.reason.contains("ended with code 1"),
        "{}",
        unprepared.reason
    );
    assert!(
        unprepared.output.contains("nearly"),
        "{}",
        unprepared.output
    );
    assert_eq!(unprepared.commands.len(), 2);
    assert_eq!(step(&chat)["state"], "failed");
    assert_eq!(chat.bench.events_of("message.sending"), Vec::<Value>::new());
    assert_eq!(chat.look().waiting.len(), 1);

    // Another message doesn't try it again, and doesn't start an agent.
    chat.say("And this");
    chat.work();
    assert_eq!(chat.bench.events_of("prepare.starting").len(), 1);
    assert_eq!(chat.bench.events_of("message.sending"), Vec::<Value>::new());
    assert!(chat.look().held.unwrap().contains("isn't prepared"));

    fs::write(chat.dir().join("fixed"), "now\n").unwrap();
    let run = Some(chat.look().unprepared.unwrap().commands);
    let run = run.map(|commands| Preparation {
        commands,
        timeout_seconds: 60,
        ask: None,
    });
    chat.try_say(What::Prepare { run }).unwrap();
    assert!(chat.look().unprepared.is_none());
    chat.work();
    assert_eq!(chat.bench.events_of("prepare.done").len(), 1);
    assert_eq!(chat.look().waiting.len(), 0);
    assert!(!chat.bench.events_of("message.sending").is_empty());
}

#[test]
fn going_on_without_them_starts_the_agent_and_says_so() {
    let chat = chat(preparation(&["exit 3"]));
    chat.say("Go");
    chat.work();
    assert!(chat.look().unprepared.is_some());

    chat.try_say(What::Prepare { run: None }).unwrap();
    chat.work();

    assert_eq!(seen(&chat), "unprepared\n");
    assert_eq!(chat.bench.events_of("prepare.done")[0]["skipped"], true);
    assert_eq!(chat.bench.events_of("prepare.starting").len(), 1);
    // There is nothing to choose any more.
    assert!(chat.try_say(What::Prepare { run: None }).is_err());
}

#[test]
fn a_command_that_takes_too_long_is_ended() {
    let mut prepare = preparation(&["exec sleep 30"]);
    prepare.timeout_seconds = 1;
    let chat = chat(prepare);
    chat.say("Go");
    chat.work();

    let unprepared = chat.look().unprepared.unwrap();
    assert!(
        unprepared.reason.contains("took more than 1 s"),
        "{}",
        unprepared.reason
    );
    assert_eq!(
        chat.bench.events_of("prepare.finished")[0]["stopped"],
        "timeout"
    );
    assert_eq!(chat.bench.events_of("message.sending"), Vec::<Value>::new());
}

#[test]
fn a_stop_ends_the_command_and_no_agent_starts() {
    let chat = chat(preparation(&["exec sleep 30"]));
    chat.say("Go");
    let runner = chat.runner("0.1");
    chat.wait_for_event("prepare.starting", 1);
    assert_eq!(chat.look().state, State::Working);

    // As the page does it: what waits is taken back with the stop.
    let turn = chat.look().turn;
    let message = chat.look().waiting[0].clone();
    let all = vec![What::Stop { turn }, What::TakeBack { message }];
    talk::say(&chat.dir(), &Asker::page(None), None, all).unwrap();
    crate::bench::report(runner);

    let unprepared = chat.look().unprepared.unwrap();
    assert!(
        unprepared.reason.starts_with("you stopped"),
        "{}",
        unprepared.reason
    );
    assert_eq!(chat.bench.events_of("message.sending"), Vec::<Value>::new());
    wait_until("the command is gone", || chat.bench.processes().is_empty());
}

#[test]
fn where_there_is_a_reason_to_ask_nothing_runs_by_itself() {
    let mut prepare = preparation(&["echo ran > prepared"]);
    prepare.ask = Some("somebody else wrote it".to_owned());
    let chat = chat(prepare.clone());
    chat.say("Go");
    chat.work();

    let unprepared = chat.look().unprepared.unwrap();
    assert_eq!(unprepared.command, None);
    assert_eq!(unprepared.reason, "somebody else wrote it");
    assert_eq!(
        chat.bench.events_of("prepare.starting"),
        Vec::<Value>::new()
    );
    assert_eq!(chat.bench.events_of("message.sending"), Vec::<Value>::new());

    prepare.ask = None;
    chat.try_say(What::Prepare { run: Some(prepare) }).unwrap();
    chat.work();
    assert_eq!(seen(&chat), "ran\n");
}

#[test]
fn a_stage_prepares_its_copy_and_ends_if_that_fails() {
    let bench = Bench::new();
    let script = json!([[{"run": "cat prepared > seen"}]]);
    let mut stage = bench.stage(script, json!([]));
    stage["prepare"] = json!({
        "commands": ["seq 1 40; test -e ../fixed", "echo ready > prepared"],
        "timeout_seconds": 60,
    });

    let report = bench.start(&stage);

    assert_eq!(report["outcome"], "error", "{report}");
    let reason = report["reason"].as_str().unwrap();
    assert!(reason.contains("`seq 1 40; test -e ../fixed`"), "{reason}");
    assert!(reason.ends_with("\n39\n40"), "{reason}");
    assert_eq!(bench.events_of("message.sending"), Vec::<Value>::new());

    // The copy is made again, and prepared from the beginning.
    fs::write(bench.run_dir().join("fixed"), "").unwrap();
    let report = bench.resume(&[]);
    assert_eq!(report["outcome"], "unchecked", "{report}");
    assert_eq!(bench.events_of("prepare.done").len(), 1);
    assert_eq!(bench.events_of("prompt.sending").len(), 1);
}
