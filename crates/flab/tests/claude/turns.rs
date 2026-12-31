//! Turns, their end, coming back, and a `claude` that doesn't keep to the protocol.

use flab_runner::talk::State;
use serde_json::{Value, json};

use crate::bench::{Chat, say, wait_until};
use crate::program;

fn arg(start: &Value, name: &str) -> Option<String> {
    let args: Vec<String> = serde_json::from_value(start["args"].clone()).unwrap();
    let at = args.iter().position(|one| one == name)?;
    args.get(at + 1).cloned()
}

#[test]
fn a_turn_answers_and_comes_back_with_the_same_session_tokens_and_cost() {
    for forgets in [false, true] {
        let chat = Chat::new(&json!({"forgets": forgets, "turns": [
            [
                {"say": "I look."},
                {"tool": {"id": "t1", "name": "Bash", "input": {"command": "ls"}}},
                {"done": {"tool_use_id": "t1", "content": "greeting.txt", "is_error": false}},
                {"say": "Done."},
            ],
            say("Again."),
        ]}));
        chat.say("First");
        chat.work();
        let report = chat.look();
        assert_eq!(report.state, State::Ready, "{:?}", report.reason);
        assert_eq!(chat.words(), "I look.Done.");
        let call = &chat.updates("tool_call")[0];
        assert_eq!(
            (&call["name"], &call["kind"], &call["title"]),
            (&json!("Bash"), &json!("execute"), &json!("ls"))
        );
        let done = &chat.updates("tool_call_update")[0];
        assert_eq!(done["status"], "completed");
        assert_eq!(done["rawOutput"]["output"], "greeting.txt");
        assert!(chat.processes().is_empty(), "{:?}", chat.processes());

        chat.say("Second");
        chat.work();
        let report = chat.look();
        assert_eq!(chat.words(), "I look.Done.Again.");
        let starts = chat.starts();
        let id = arg(&starts[0], "--session-id").unwrap();
        assert_eq!(arg(&starts[1], "--resume").as_ref(), Some(&id));
        assert_eq!(report.session.as_ref(), Some(&id));
        // Two turns of 2 input, 5 output, 100 read and 10 written, at 0.25 each.
        let tokens = report.usage.tokens.unwrap();
        assert_eq!(
            (tokens.input, tokens.output, tokens.total),
            (4, 10, 234),
            "forgets: {forgets}"
        );
        let cost = report.usage.cost.unwrap();
        assert!((cost.amount - 0.5).abs() < 1e-9, "{forgets}: {cost:?}");
        assert!(chat.log().contains("Claude Code \"2.1.358\""));
    }
}

#[test]
fn the_session_is_described_with_the_version_of_claude_code() {
    for (version, tried) in [("2.1.358", "tried"), ("9.9.9", "other")] {
        let chat = Chat::new(&json!({"version": version, "turns": [say("Hello.")]}));
        chat.say("First");
        chat.work();
        let harness = serde_json::to_value(chat.look().harness).unwrap();
        assert_eq!(
            (&harness["id"], &harness["name"], &harness["version"]),
            (&json!("claude"), &json!("Claude Code"), &json!(version))
        );
        assert_eq!(
            harness["tried"],
            json!({"state": tried, "versions": ["2.1.358"]})
        );
        assert_eq!(harness["operations"]["delete_session"]["state"], "cannot");
        assert_eq!(harness["operations"]["choose_model"]["state"], "can");
    }
}

#[test]
fn it_is_started_without_the_variables_of_an_outer_session() {
    let chat = Chat::new(&json!({"turns": [say("Hello.")]}));
    chat.say("First");
    chat.work();
    let start = &chat.starts()[0];
    let env: Vec<String> = serde_json::from_value(start["env"].clone()).unwrap();
    let has = |name: &str| env.iter().any(|one| one == name);
    assert!(!has("CLAUDECODE") && !has("CLAUDE_CODE_SESSION_ID"));
    assert!(has("CLAUDE_CONFIG_DIR") && has("HOME"));
    for wanted in [
        "-p",
        "--include-partial-messages",
        "--permission-prompt-tool",
    ] {
        assert!(start["args"].as_array().unwrap().contains(&wanted.into()));
    }
    assert_eq!(
        start["cwd"].as_str().unwrap(),
        chat.run_dir().join("files").to_str().unwrap()
    );
}

#[test]
fn stop_interrupts_the_turn_and_the_session_goes_on() {
    let chat = Chat::new(&json!({"turns": [
        [{"say": "Counting."}, {"until_interrupted": true}],
        say("Still here."),
    ]}));
    chat.say("Count");
    let mut runner = chat.runner("0.5");
    wait_until("words", || chat.words() == "Counting.");
    chat.stop();
    chat.wait_for(State::Ready);
    assert_eq!(
        chat.events_of("turn.ended")[0]["stop_reason"],
        "cancelled",
        "{:?}",
        chat.events_of("turn.ended")
    );
    chat.say("Go on");
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.words(), "Counting.Still here.");
    // The turn that was stopped used something too.
    assert_eq!(chat.look().usage.tokens.unwrap().total, 234);
}

#[test]
fn what_it_cannot_read_is_skipped_and_counted() {
    let chat = Chat::new(&json!({"turns": [[
        {"raw": "not json"},
        {"raw": "{\"type\": \"hologram\"}"},
        {"raw": "{\"type\": \"hologram\"}"},
        {"long": "{\"type\":\"assistant\",\"text\":\""},
        {"send": {"type": "control_response",
            "response": {"subtype": "success", "request_id": "never", "response": {}}}},
        {"tool": {"id": "t1", "name": "Bash", "input": {"command": "a"}}},
        {"done": {"tool_use_id": "t1", "content": "x"}},
        {"done": {"tool_use_id": "t1", "content": "twice"}},
        {"done": {"tool_use_id": "never", "content": "unknown"}},
        {"say": "Still fine."},
    ]]}));
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().state, State::Ready);
    assert_eq!(chat.words(), "Still fine.", "{}", chat.log());
    assert_eq!(chat.updates("tool_call_update").len(), 1);
    let log = chat.log();
    for skipped in [
        "1 times a line that isn't JSON",
        "2 times a message of the kind \"hologram\"",
        "1 times a line that is too long",
        "1 times an answer to a question that nobody asked",
        "2 times a result of a tool call that isn't open",
    ] {
        assert!(log.contains(skipped), "{skipped}: {log}");
    }
}

#[test]
fn a_claude_that_ends_in_the_middle_of_a_line_leaves_the_conversation_to_be_continued() {
    let chat = Chat::new(&json!({"turns": [
        [{"say": "Half"}, {"cut": "{\"type\": \"resu"}],
        say("Back."),
    ]}));
    chat.say("First");
    chat.work();
    let why = chat.look().reason.unwrap_or_default();
    assert!(why.contains("Claude Code ended"), "{why}");
    assert!(chat.log().contains("a line that was cut short"));
    chat.say("Second");
    chat.work();
    assert_eq!(chat.words(), "HalfBack.");
    assert!(arg(&chat.starts()[1], "--resume").is_some());
    assert!(chat.processes().is_empty(), "{:?}", chat.processes());
}

#[test]
fn what_waits_is_not_sent_to_a_claude_that_has_ended() {
    // A shell around the adapter holds the pipes open for a moment after it, so that the runner
    // surely reads the answer to the turn before it sees that the connection closed.
    let adapter = r#""$0" claude-acp --claude "$1"; status=$?; sleep 1; exit $status"#;
    let chat = Chat::new(&json!({"turns": [[{"exit": 3}]]}));
    let claude = chat.claude.to_str().unwrap().to_owned();
    let chat = chat.with(&["sh", "-c", adapter, env!("CARGO_BIN_EXE_flab"), &claude]);
    chat.say("First");
    chat.say("Second");
    chat.work();
    assert_eq!(chat.events_of("message.sending").len(), 1);
    let look = chat.look();
    let held = look.held.expect("the second message waits");
    assert!(
        held.contains("Claude Code ended (exit status: 3)"),
        "{held}"
    );
}

#[test]
fn another_version_that_does_not_answer_as_expected_is_named() {
    let chat = Chat::new(&json!({"version": "9.0.1", "start": "garbage", "turns": []}));
    chat.say("First");
    chat.work();
    let held = chat.look().held.unwrap();
    assert!(
        held.contains("This is Claude Code 9.0.1") && held.contains("2.1.358"),
        "{held}"
    );
    assert!(chat.processes().is_empty(), "{:?}", chat.processes());
}

#[test]
fn an_error_of_a_turn_is_said_in_claude_codes_words() {
    let chat = Chat::new(&json!({"turns": [[{"error": "Prompt is too long"}]]}));
    chat.say("First");
    chat.work();
    assert_eq!(
        chat.events_of("turn.ended")[0]["error"],
        "Prompt is too long"
    );
}

#[test]
fn a_session_that_claude_no_longer_has_is_said_to_be_lost() {
    let chat = Chat::new(&json!({"turns": [say("One.")]}));
    chat.say("First");
    chat.work();
    let id = chat.look().session.unwrap();
    std::fs::remove_file(chat.path(&format!("{id}.json"))).unwrap();
    chat.say("Second");
    chat.work();
    let lost = chat.look().lost.unwrap();
    assert!(lost.contains("No conversation found"), "{lost}");
}

#[test]
fn a_claude_that_stays_when_its_input_closes_gets_sigterm_and_is_killed_if_it_ignores_that() {
    for (term, killed) in [("noted", false), ("ignored", true)] {
        let script = json!({"lingers": true, "term": term, "turns": [say("One.")]});
        let chat = Chat::new(&script);
        chat.say("First");
        chat.work();
        assert!(chat.got().iter().any(|one| one["signal"] == "SIGTERM"));
        assert_eq!(
            chat.log().contains("may still run"),
            killed,
            "{}",
            chat.log()
        );
        assert!(chat.processes().is_empty(), "{:?}", chat.processes());
    }
}

#[test]
fn reading_stops_soon_after_claude_ended_also_when_something_goes_on_writing() {
    let chat = Chat::new(&json!({"turns": [[{"grandchild": true}, {"exit": 1}]]}));
    chat.say("First");
    let start = std::time::Instant::now();
    chat.work();
    // It writes for 30 s.
    assert!(start.elapsed().as_secs() < 15, "{:?}", start.elapsed());
}

/// An update can move both programs, and a conversation must still start.
#[test]
fn the_engine_that_flab_offers_is_found_at_each_start() {
    let chat = Chat::with_command(&json!({"turns": [say("Found.")]}), &["flab:claude"]);
    chat.say("Hello");
    chat.work();
    assert!(chat.words().contains("Found."), "{}", chat.log());
}

/// A program that passes everything on to the scripted one, and notes that it ran.
fn wrapper(chat: &Chat, name: &str) -> String {
    let path = chat.path("bin").join(name);
    let script = format!(
        "#!/bin/sh\necho {name} >> '{}'\nexec '{}' \"$@\"\n",
        chat.path("ran").display(),
        chat.claude.display()
    );
    program::write(&path, &script);
    path.to_str().unwrap().to_owned()
}

/// Somebody's own engine can hold Claude Code back, as a sandbox does. Flab never starts another
/// program in its place: not for a name that is looked up on the `PATH`, and not when it is gone.
#[test]
fn an_engine_of_your_own_is_started_as_you_wrote_it_or_not_at_all() {
    let flab = env!("CARGO_BIN_EXE_flab");
    for removed in [false, true] {
        let chat = Chat::new(&json!({"turns": [say("One."), say("Two.")]}));
        let mine = wrapper(&chat, "my-claude");
        wrapper(&chat, "claude");
        let name = if removed { mine.as_str() } else { "my-claude" };
        let chat = chat.with(&[flab, "claude-acp", "--claude", name]);
        let path = std::env::join_paths(
            std::iter::once(chat.path("bin"))
                .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
        )
        .unwrap();
        let work = || {
            let mut runner = chat.runner_command("0.1");
            // The plain one is on the `PATH`, and Flab would find it.
            runner.env("PATH", &path).env_remove("FLAB_CLAUDE");
            assert!(runner.status().unwrap().success());
        };
        chat.say("First");
        work();
        assert_eq!(chat.words(), "One.", "{}", chat.log());
        if removed {
            std::fs::remove_file(&mine).unwrap();
            chat.say("Second");
            work();
            let look = chat.look();
            assert_eq!(chat.words(), "One.", "{}", chat.log());
            let held = look.held.unwrap();
            assert!(
                held.contains("could not start") && held.contains(&mine),
                "{held}"
            );
            assert_eq!(look.waiting.len(), 1);
        }
        let ran = std::fs::read_to_string(chat.path("ran")).unwrap();
        assert!(!ran.lines().any(|line| line == "claude"), "{ran}");
    }
}

/// The messages that `claude` got.
fn messages(chat: &Chat) -> Vec<Value> {
    let got = chat.got().into_iter().map(|mut one| one["in"].take());
    got.filter(|one| one["type"] == "user").collect()
}

#[test]
fn only_what_the_person_typed_can_be_a_command_or_name_a_file() {
    let chat = Chat::new(&json!({"turns": [say("1"), say("2"), say("3")]}));
    let strange = "/greet $(touch x) @/etc/passwd";
    chat.say("/greet everybody");
    chat.say_with_card("/greet the log", strange);
    chat.say_with_card("What is this?", strange);
    chat.work();
    let look = chat.look();
    assert_eq!(look.commands, ["greet", "bare"]);
    // One that Claude Code says nothing about has no description.
    let described: Vec<_> = look.command_descriptions.into_iter().collect();
    assert_eq!(described, [("greet".into(), "Says hello".into())]);
    let got = messages(&chat);
    let text = |number: usize| {
        got[number]["message"]["content"][0]["text"]
            .as_str()
            .unwrap()
    };
    assert_eq!(text(0), "/greet everybody");
    // The words on the card would be what the command is given.
    assert!(text(1).starts_with("/greet the log\n\n# Flab: the person added m2/0 to"));
    assert!(!text(1).contains("Its beginning") && !text(1).contains("A log"));
    assert!(text(2).contains("Its beginning, not a `/greet` of yours."));
    let composed = got.iter().map(|one| one["client_composed"] == true);
    assert_eq!(composed.collect::<Vec<_>>(), [false, false, true]);
}

/// The `result` of the scripted program names a window of 200,000.
#[test]
fn how_full_the_context_is_is_asked_of_claude_once_after_each_turn() {
    let chat = Chat::new(&json!({
        "context": {"totalTokens": 32_500, "maxTokens": 150_000},
        "turns": [say("1"), say("2")],
    }));
    for text in ["First", "Second"] {
        chat.say(text);
        // Long enough for the answer, which comes after the turn.
        assert!(chat.runner("2").wait().unwrap().success());
        let context = chat.look().usage.context.expect("what Claude Code said");
        assert_eq!((context.used, context.size), (32_500, 150_000));
    }
    let got = chat.got();
    let asked = got
        .iter()
        .filter(|one| one["in"]["request"]["subtype"] == "get_context_usage");
    assert_eq!(asked.count(), 2);
}

#[test]
fn a_context_that_claude_doesnt_say_is_not_guessed() {
    let chat = Chat::new(&json!({"turns": [say("1")]}));
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().usage.context, None);
}

#[test]
fn clear_is_not_passed_on_because_it_would_not_last() {
    let chat = Chat::new(&json!({"turns": [say("1")]}));
    for text in ["/clear", "/reset all", "/new", "/newer"] {
        chat.say(text);
    }
    chat.work();
    let got = messages(&chat);
    let got: Vec<_> = got
        .iter()
        .map(|one| &one["message"]["content"][0]["text"])
        .collect();
    assert_eq!(got, ["/newer"]);
    let said = chat.updates("agent_message_chunk");
    let refused = |one: &&Value| {
        one["content"]["text"]
            .as_str()
            .unwrap()
            .contains("new conversation")
    };
    assert_eq!(said.iter().filter(refused).count(), 3, "{said:#?}");
}

#[test]
fn what_a_repository_starts_is_in_the_log_before_claude_starts() {
    let chat = Chat::new(&json!({"turns": [say("Hello.")]}));
    let files = chat.run_dir().join("files");
    std::fs::create_dir_all(&files).unwrap();
    let servers = json!({"mcpServers": {"db": {"command": "./db", "args": ["now"]}}});
    std::fs::write(files.join(".mcp.json"), servers.to_string()).unwrap();
    chat.say("First");
    chat.work();
    let log = chat.log();
    assert!(log.contains("starts or uses without asking: "), "{log}");
    assert!(log.contains(r#""runs":"./db now""#), "{log}");
}
