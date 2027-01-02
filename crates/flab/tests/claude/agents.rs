//! Subagents on the map, and when a turn with them is over.

use flab_runner::run::StopState;
use flab_runner::talk::{Choice, State, What};
use serde_json::{Value, json};

use crate::bench::{Chat, wait_until};

fn line(message: &Value) -> Value {
    json!({"raw": message.to_string()})
}

fn started(id: &str, call: &str, title: &str) -> Value {
    line(
        &json!({"type": "system", "subtype": "task_started", "task_type": "local_agent",
        "task_id": id, "tool_use_id": call, "description": title}),
    )
}

fn ended(id: &str, status: &str) -> Value {
    line(
        &json!({"type": "system", "subtype": "task_notification", "task_id": id,
        "status": status}),
    )
}

/// A tool call of an agent, and its words.
fn does(call: &str, words: &str) -> Value {
    line(
        &json!({"type": "assistant", "parent_tool_use_id": call, "message": {"id": "m",
        "content": [{"type": "text", "text": words},
            {"type": "tool_use", "id": format!("use-{words}"), "name": "Bash",
                "input": {"command": "ls"}}]}}),
    )
}

fn asks(id: &str, agent: &str) -> Value {
    json!({"ask": {"id": id, "tool_name": "Bash", "tool_use_id": format!("use-{id}"),
        "agent_id": agent, "input": {"command": "sleep 9"}}})
}

fn agents(chat: &Chat) -> Vec<(String, String)> {
    let agents = chat.look().agents;
    let below = agents.iter().skip(1);
    below
        .map(|one| {
            let state = serde_json::to_value(one.state).unwrap();
            let title = one.title.clone().unwrap_or_default();
            (title, state.as_str().unwrap().to_owned())
        })
        .collect()
}

#[test]
fn agents_are_on_the_map_and_a_turn_ends_when_claude_says_that_nothing_works() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        // One in Claude's cloud isn't a local agent, and isn't shown as one.
        line(&json!({"type": "system", "subtype": "task_started", "task_type": "remote_agent",
            "task_id": "cloud", "tool_use_id": "call-c", "description": "In the cloud"})),
        started("front", "call-f", "Count the files"),
        does("call-f", "Seven."),
        ended("front", "completed"),
        started("back", "call-b", "Run the slow one"),
        {"say": "Launched."},
        // The main agent is done, and one works on in the background.
        {"result": true},
        asks("r", "back"),
        does("call-b", "Printed."),
        ended("back", "completed"),
        {"say": "It printed 7."},
        {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let open = chat.look().open[0].clone();
    assert_eq!(open.request["sessionId"], "back");
    assert_eq!(open.request["toolCall"]["rawInput"]["cwd"], "unknown");
    // It isn't a folder of that name in the one of the conversation.
    let folder = open.shows.as_ref().unwrap().folder.as_ref().unwrap();
    assert!(folder.unsure && folder.short.is_none(), "{folder:?}");
    let both = [("Count the files", "done"), ("Run the slow one", "asking")];
    let both = both.map(|(title, state)| (title.to_owned(), state.to_owned()));
    assert_eq!(agents(&chat), both);
    assert!(chat.events_of("turn.ended").is_empty());
    let start = std::time::Instant::now();
    chat.answer("r1", Choice::Once);
    assert!(runner.wait().unwrap().success());
    // Far less than the silence that the runner waits for where nobody says it.
    assert!(start.elapsed().as_secs() < 8, "{:?}", start.elapsed());
    assert_eq!(chat.events_of("turn.ended").len(), 1);
    assert_eq!(chat.events_of("agents.settled")[0]["by"], "engine");
    assert!(agents(&chat).iter().all(|(_, state)| state == "done"));
    assert_eq!(chat.look().state, State::Ready);
    // What an agent says and does is its own.
    let said = |session: &str| {
        let all = chat.events_of("engine.notified").into_iter();
        all.filter(|one| one["params"]["sessionId"] == session)
            .map(|one| one["params"]["update"]["sessionUpdate"].clone())
            .collect::<Vec<_>>()
    };
    let kinds = ["agent_message_chunk", "tool_call"];
    for agent in ["front", "back"] {
        assert!(
            said(agent).starts_with(&kinds.map(Value::from)),
            "{:?}",
            said(agent)
        );
    }
}

#[test]
fn stopping_while_only_an_agent_in_the_background_works_ends_the_turn() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        started("back", "call-b", "Slow"),
        {"say": "Launched."},
        {"result": true},
        {"until_interrupted": true},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("the agent", || agents(&chat).len() == 1);
    wait_until("the words", || chat.words() == "Launched.");
    chat.stop();
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.events_of("turn.ended")[0]["stop_reason"], "cancelled");
}

/// The list of what runs in the background, which Claude Code sends whole each time.
fn background(commands: &[&str]) -> Value {
    let tasks: Vec<_> = commands
        .iter()
        .map(|what| json!({"task_id": what, "task_type": "local_bash", "description": what}))
        .collect();
    line(&json!({"type": "system", "subtype": "background_tasks_changed", "tasks": tasks}))
}

fn commands(chat: &Chat) -> Vec<String> {
    let runs_on = chat.look().runs_on;
    runs_on.map(|one| one.commands).unwrap_or_default()
}

/// As the real program does it: a command in the background doesn't hold `idle` back, and Claude
/// Code begins a turn of its own when the command ends.
#[test]
fn a_command_in_the_background_is_said_and_the_turn_that_claude_begins_can_ask() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        background(&["Sleep"]),
        {"say": "started"},
        {"result": true},
        {"state": "idle"},
        {"sleep": 3000},
        background(&[]),
        {"state": "running"},
        {"ask": {"id": "late", "tool_name": "Bash", "tool_use_id": "use-late",
            "input": {"command": "cat log"}}},
        {"say": "It has finished."},
        {"result": true},
        {"state": "idle"},
    ]]}));
    chat.say("First");
    // Longer than the engine would be left alone with nothing to do.
    let mut runner = chat.runner("1");
    wait_until("the command after the turn", || {
        commands(&chat) == ["Sleep"] && !chat.events_of("turn.ended").is_empty()
    });
    assert_eq!(chat.look().state, State::Working);
    chat.wait_for_request("r1");
    chat.answer("r1", Choice::Once);
    wait_until("its words", || chat.words().contains("It has finished."));
    wait_until("the end of it", || chat.look().state == State::Ready);
    assert_eq!(chat.look().runs_on, None);
    assert!(runner.wait().unwrap().success());
}

#[test]
fn stop_ends_the_engine_while_a_command_runs_in_the_background() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        background(&["Serve"]),
        {"say": "started"},
        {"result": true},
        {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("1");
    wait_until("the command after the turn", || {
        commands(&chat) == ["Serve"] && !chat.events_of("turn.ended").is_empty()
    });
    // The page says since when, because Claude Code can fail to say that it ended.
    assert!(chat.look().runs_on.is_some_and(|one| one.since.is_some()));
    chat.stop();
    assert!(runner.wait().unwrap().success());
    let look = chat.look();
    assert_eq!((look.state, look.runs_on), (State::Ready, None));
    assert_eq!(chat.events_of("engine.exited").len(), 1);
}

#[test]
fn a_message_waits_until_claude_has_ended_what_it_does_by_itself() {
    let chat = Chat::new(&json!({"turns": [
        [
            {"state": "running"},
            {"say": "started"},
            {"result": true},
            {"state": "idle"},
            {"sleep": 300},
            {"state": "running"},
            {"sleep": 2000},
            {"say": "By itself."},
            {"result": true},
            {"state": "idle"},
        ],
        [{"state": "running"}, {"say": "Second."}, {"result": true}, {"state": "idle"}],
    ]}));
    chat.say("First");
    let mut runner = chat.runner("1");
    wait_until("its own turn", || {
        chat.look().runs_on.is_some_and(|one| one.by_itself)
    });
    let before = chat.events_of("usage").len();
    chat.say("Again");
    wait_until("the answer", || chat.words().contains("Second."));
    wait_until("the end", || chat.look().state == State::Ready);
    // The first turn's, the one by itself, and the second turn's.
    wait_until("what it used", || chat.events_of("usage").len() > before);
    let tokens = chat.look().usage.tokens.unwrap();
    let counted: u64 = chat
        .events_of("usage")
        .iter()
        .filter_map(|one| one["tokens"]["total"].as_u64())
        .sum();
    assert!(tokens.total > counted, "{tokens:?} {counted}");
    assert!(runner.wait().unwrap().success());
}

#[test]
fn a_message_that_waits_is_not_sent_by_stop_but_by_the_next_engine() {
    let chat = Chat::new(&json!({"turns": [
        [
            {"state": "running"},
            {"say": "started"},
            {"result": true},
            {"state": "idle"},
            {"sleep": 300},
            {"state": "running"},
            {"sleep": 20000},
        ],
        [{"state": "running"}, {"say": "Second."}, {"result": true}, {"state": "idle"}],
    ]}));
    chat.say("First");
    let mut runner = chat.runner("1");
    wait_until("its own turn", || {
        chat.look().runs_on.is_some_and(|one| one.by_itself)
    });
    chat.say("Again");
    std::thread::sleep(std::time::Duration::from_secs(1));
    // It isn't sent into what Claude Code does by itself.
    assert_eq!(chat.look().turn, 1);
    assert_eq!(chat.events_of("message.sending").len(), 1);
    chat.stop();
    wait_until("the answer", || chat.words().contains("Second."));
    wait_until("the end", || chat.look().state == State::Ready);
    assert_eq!(chat.events_of("engine.starting").len(), 2);
    assert!(runner.wait().unwrap().success());
}

/// As `started`, by an agent of its own.
fn started_below(id: &str, call: &str, title: &str, parent: &str) -> Value {
    line(
        &json!({"type": "system", "subtype": "task_started", "task_type": "local_agent",
        "task_id": id, "tool_use_id": call, "description": title, "parent_task_id": parent}),
    )
}

fn stop_agent(chat: &Chat, agent: &str) {
    chat.say_it(What::StopAgent {
        agent: agent.to_owned(),
    });
}

/// What `claude` was asked to stop, in order.
fn asked_to_stop(chat: &Chat) -> Vec<String> {
    let got = chat.got().into_iter().map(|one| one["in"].clone());
    let stops = got.filter(|one| one["request"]["subtype"] == "stop_task");
    stops
        .map(|one| one["request"]["task_id"].as_str().unwrap().to_owned())
        .collect()
}

/// `claude` stops only the task that it is asked to, and one below it goes on. So Flab stops that
/// one first, and the others work on. The question of a stopped one is asked no more.
#[test]
fn one_agent_is_stopped_with_the_one_below_it_and_the_others_go_on() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        started("outer", "call-o", "Look at the tests"),
        started_below("inner", "call-i", "Read one", "outer"),
        started("other", "call-x", "Look at the docs"),
        {"say": "Started three."},
        {"result": true},
        {"ask": {"id": "r", "tool_name": "Bash", "tool_use_id": "use-r", "agent_id": "inner",
            "input": {"command": "sleep 9"}, "waits": false}},
        {"until_stopped": 2},
        ended("other", "completed"),
        {"say": "I heard."},
        {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    stop_agent(&chat, "outer");
    assert!(runner.wait().unwrap().success());
    assert_eq!(asked_to_stop(&chat), ["inner", "outer"]);
    let all = [
        ("Look at the tests", "stopped"),
        ("Read one", "stopped"),
        ("Look at the docs", "done"),
    ];
    assert_eq!(
        agents(&chat),
        all.map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    let report = chat.look();
    assert!(report.open.is_empty(), "{:?}", report.open);
    let stop = report.agents.iter().find(|one| one.id == "outer");
    assert_eq!(
        stop.unwrap().stop.as_ref().unwrap().state,
        StopState::Stopped
    );
    let ends = chat.events_of("agent.stop_ended");
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0]["came"], "stopped");
    assert_eq!(report.state, State::Ready);
    assert!(chat.words().ends_with("I heard."), "{}", chat.words());
}

/// A refusal is said, and nothing claims that the agent stopped.
#[test]
fn a_claude_code_that_refuses_to_stop_one_is_said_so() {
    let chat = Chat::new(&json!({"stop": "refused", "turns": [[
        {"state": "running"},
        started("a", "call-a", "Look"),
        {"say": "Started."},
        {"result": true},
        {"until_stopped": 1},
        {"until": "go"},
        ended("a", "completed"),
        {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("the agent", || !agents(&chat).is_empty());
    stop_agent(&chat, "a");
    wait_until("the refusal", || {
        !chat.events_of("agent.stop_ended").is_empty()
    });
    let came = chat.events_of("agent.stop_ended").pop().unwrap();
    assert_eq!(came["came"], "refused");
    assert_eq!(came["why"], "not this one");
    assert_eq!(agents(&chat), [("Look".to_owned(), "working".to_owned())]);
    // It is looked for in the folder in which it works.
    std::fs::write(chat.run_dir().join("files/go"), "").unwrap();
    assert!(runner.wait().unwrap().success());
}
