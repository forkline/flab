//! What an engine is told about `flab` blocks, with the setting off and on.

use std::fs;

use serde_json::{Value, json};

use crate::agents::{MODERN, call, request, speak, text_of};
use crate::bench::{Bench, Server, id, wait_until};

const WHOLE: &str = include_str!("../../../flab-core/src/blocks/whole.md").trim_ascii_end();
const FEW: &str = include_str!("../../../flab-core/src/blocks/few.md").trim_ascii_end();
/// The operations without the one for blocks.
const OPERATIONS: [&str; 10] = [
    "read_along",
    "read_notes",
    "write_notes",
    "add_below",
    "read_note",
    "tool_guide",
    "show_tool",
    "read_workspace",
    "show_workspace",
    "look_at_page",
];

fn read_along() -> Value {
    json!({
        "name": "read_along",
        "description": "Read all of something that the person added to a message, if the message \
            has only its beginning and end.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "id": {"type": "string", "description": "As the message names it, such as `m3/0`."},
                "offset": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "Where to start, in bytes. A part that isn't the last one says \
                        how to go on.",
                },
            },
            "required": ["id"],
            "additionalProperties": false,
        },
        "annotations": {"readOnlyHint": true, "openWorldHint": false},
    })
}

fn names(listed: &Value) -> Vec<&str> {
    let tools = listed["tools"].as_array().unwrap().iter();
    tools.map(|tool| tool["name"].as_str().unwrap()).collect()
}

/// A turn in which the engine keeps how to start Flab's server, and waits for a file.
fn turn(bench_file: &str, go: &str) -> Value {
    let wait =
        format!("for i in $(seq 3000); do test -e \"$HOME/../{go}\" && break; sleep 0.02; done");
    json!([{"keep_server": bench_file}, {"run": wait}])
}

fn talking() -> Bench {
    let bench = Bench::talking(&json!([]));
    let [first, second] = ["first.json", "second.json"].map(|name| bench.path(name));
    bench.change_settings(|settings| {
        let script = json!([
            turn(first.to_str().unwrap(), "go"),
            turn(second.to_str().unwrap(), "go2"),
        ]);
        settings["engines"]["opencode"][2] = script.to_string().into();
    });
    bench
}

fn kept(bench: &Bench, name: &str) -> Value {
    let file = bench.path(name);
    let read = || serde_json::from_slice::<Value>(&fs::read(&file).ok()?).ok();
    wait_until("the server", || read().is_some());
    read().unwrap()
}

fn ask(bench: &Bench, mcp: &Value, method: &str) -> Value {
    speak(bench, mcp, &[request(method, json!({}), MODERN)]).remove(0)["result"].take()
}

fn instructions(bench: &Bench, mcp: &Value) -> String {
    // It ends with an error if this is all that it was asked.
    let both = [
        request("server/discover", json!({}), MODERN),
        request("tools/list", json!({}), MODERN),
    ];
    let about = speak(bench, mcp, &both).remove(0);
    about["result"]["instructions"].as_str().unwrap().to_owned()
}

fn starts(bench: &Bench, conversation: &str) -> Vec<Value> {
    let events = bench.talk_dir(conversation).join("events.jsonl");
    let events = fs::read_to_string(events).unwrap();
    let events = events
        .lines()
        // The runner may be writing the last one.
        .filter_map(|line| serde_json::from_str(line).ok());
    events
        .filter(|event: &Value| event["type"] == "engine.starting")
        .collect()
}

fn tell(server: &Server, on: bool) {
    server.post("/api/agent-blocks", &json!({"tell": on}));
}

#[test]
fn an_engine_is_told_only_with_the_setting_and_from_its_next_start() {
    let bench = talking();
    let server = bench.serve();
    let about = server.get("/api/agent-blocks");
    assert_eq!(about["tell"], true, "{about}");
    assert!(
        about["instruction"]
            .as_str()
            .unwrap()
            .contains("\"show\": \"plan\""),
        "{about}"
    );

    tell(&server, false);
    let message = json!({"text": "Hello", "key": "a"});
    let own = id(&server.post("/api/conversations", &message));
    let off = kept(&bench, "first.json");
    // Off: nothing is said about blocks. What is said then is all that stays the same.
    let without = instructions(&bench, &off);
    assert!(!without.contains("block"), "{without}");
    assert!(!without.contains(FEW), "{without}");
    let listed = ask(&bench, &off, "tools/list");
    assert_eq!(listed["tools"][0], read_along());
    assert_eq!(names(&listed), OPERATIONS);
    let answer = call(&bench, &off, "blocks_in_answers", json!({}));
    assert_eq!(answer["error"]["code"], -32602, "{answer}");
    let env: Vec<_> = off["env"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["name"])
        .collect();
    // The bench names no browser to look at pages with, and Flab hands that on.
    let expected = [
        "FLAB_DATA_DIR",
        "FLAB_LOOK_BROWSER",
        "FLAB_AGENT_KEY",
        "FLAB_AGENT_NOTE",
    ];
    assert_eq!(env, expected);

    // Turned on while that engine runs, it changes nothing for it.
    tell(&server, true);
    assert_eq!(server.get("/api/agent-blocks")["tell"], true);
    assert_eq!(instructions(&bench, &off), without);
    assert!(starts(&bench, &own)[0].get("blocks").is_none());

    bench.let_go();
    wait_until("the end of the engine", || {
        bench.flab_json(&["show", &own])["runner"] == false
    });
    server.post(
        &format!("/api/conversations/{own}/messages"),
        &json!({"text": "And now?", "key": "b"}),
    );
    let on = kept(&bench, "second.json");
    let with = instructions(&bench, &on);
    assert_eq!(with, format!("{without}\n\n{FEW}"));
    // Claude Code cuts what is longer.
    assert!(with.chars().count() < 2_048, "{}", with.len());
    let listed = ask(&bench, &on, "tools/list");
    let tools = listed["tools"].as_array().unwrap();
    assert_eq!(tools[0], read_along());
    assert_eq!(names(&listed)[..OPERATIONS.len()], OPERATIONS);
    assert_eq!(tools[OPERATIONS.len()]["name"], "blocks_in_answers");
    assert_eq!(tools[OPERATIONS.len()]["annotations"]["readOnlyHint"], true);
    assert_eq!(tools.len(), OPERATIONS.len() + 1);
    assert_eq!(starts(&bench, &own)[1]["blocks"], true);

    let answer = call(&bench, &on, "blocks_in_answers", json!({}));
    assert_eq!(text_of(&answer), WHOLE);
    let answer = call(&bench, &on, "blocks_in_answers", json!({"path": "/etc"}));
    assert!(answer["error"].is_object(), "{answer}");
    let operations = bench.talk_dir(&own).join("operations.jsonl");
    let operations = fs::read_to_string(operations).unwrap();
    assert_eq!(operations.lines().count(), 1, "{operations}");
    assert!(operations.contains("\"blocks_in_answers\""), "{operations}");
    // Sizes for the report.
    println!(
        "off {} on {} tool {} whole {}",
        instructions(&bench, &off).len(),
        instructions(&bench, &on).len(),
        tools[1].to_string().len(),
        WHOLE.len()
    );
    bench.write("go2", "");
    wait_until("the end of the engine", || {
        bench.flab_json(&["show", &own])["runner"] == false
    });
}

#[test]
fn an_agent_in_a_run_is_told_nothing() {
    let bench = Bench::held();
    let kept_at = bench.path("server.json");
    bench.change_settings(|settings| {
        let script = json!([[{"keep_server": kept_at}, Bench::wait_step()]]);
        settings["engines"]["builder"][2] = script.to_string().into();
    });
    let server = bench.serve();
    tell(&server, true);
    let run = bench.start();
    let mcp = kept(&bench, "server.json");
    let instructions = instructions(&bench, &mcp);
    assert!(!instructions.contains("`flab` block"), "{instructions}");
    let listed = ask(&bench, &mcp, "tools/list").to_string();
    assert!(!listed.contains("blocks_in_answers"), "{listed}");
    let answer = call(&bench, &mcp, "blocks_in_answers", json!({}));
    assert!(answer["error"].is_object(), "{answer}");
    bench.let_go();
    bench.wait_for(&run, "waiting");
}
