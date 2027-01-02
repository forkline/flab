//! What Claude Code asks the person, and what it hears.

use std::fs;
use std::os::unix::fs::symlink;

use flab_runner::talk::{Choice, Covers, State};
use serde_json::{Value, json};

use crate::bench::{Chat, wait_until};

/// A request as Claude Code 2.1.358 sends it, with what "always" would do.
pub fn ask(id: &str, tool: &str, input: &Value) -> Value {
    json!({"ask": {
        "id": id, "tool_name": tool, "tool_use_id": format!("use-{id}"), "input": input,
        "permission_suggestions": [
            {"type": "addRules", "rules": [{"toolName": tool}], "behavior": "allow",
                "destination": "localSettings"},
            {"type": "setMode", "mode": "acceptEdits", "destination": "session"},
        ],
    }})
}

fn command(id: &str, command: &str) -> Value {
    ask(
        id,
        "Bash",
        &json!({"command": command, "description": format!("Run {id}")}),
    )
}

fn allowed(told: &Value) -> bool {
    told["behavior"] == "allow"
}

#[test]
fn allow_once_and_reject_reach_claude_and_nothing_is_remembered_there() {
    let long = format!("echo {} > x", "a".repeat(300_000));
    let chat = Chat::new(&json!({"turns": [[
        command("a", &long),
        command("b", "ls /"),
        {"say": "Done."},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let open = &chat.look().open[0];
    let call = &open.request["toolCall"];
    // Whole, however long.
    assert_eq!(call["rawInput"]["command"], long.as_str());
    assert_eq!(
        (&call["name"], &call["kind"]),
        (&json!("Bash"), &json!("execute"))
    );
    let names: Vec<_> = open.request["options"].as_array().unwrap().iter().collect();
    let names: Vec<_> = names.iter().map(|option| &option["name"]).collect();
    assert_eq!(names, ["Allow once", "Reject"]);
    chat.answer("r1", Choice::Once);
    chat.wait_for_request("r2");
    chat.answer("r2", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.words(), "Done.");

    let yes = chat.told("a");
    assert!(allowed(&yes), "{yes}");
    assert_eq!(yes["updatedInput"]["command"], long.as_str());
    let no = chat.told("b");
    assert_eq!(no["behavior"], "deny", "{no}");
    assert_eq!(no.get("interrupt"), None);
    for told in [yes, no] {
        assert_eq!(told.get("updatedPermissions"), None, "{told}");
    }
    assert!(!chat.run_dir().join("files/.claude").exists());
}

#[test]
fn in_this_conversation_answers_other_arguments_and_the_same_file_again() {
    let write = |id: &str, content: &str| {
        let input = json!({"file_path": "/copy/a.txt", "content": content});
        ask(id, "Write", &input)
    };
    let chat = Chat::new(&json!({"turns": [[
        command("a", "cargo test"),
        command("b", "cargo test -p other"),
        write("c", "one"),
        write("d", "two"),
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let open = chat.look().open.remove(0);
    assert_eq!(open.covers, Some(Covers::Commands));
    let allows = open.allows.unwrap();
    assert_eq!(allows.short, "cargo test");
    assert_eq!(allows.rule, "Commands that begin with cargo test");
    chat.answer("r1", Choice::Conversation);
    chat.wait_for_request("r3");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Change));
    chat.answer("r3", Choice::Conversation);
    assert!(runner.wait().unwrap().success());
    for id in ["a", "b", "c", "d"] {
        assert!(allowed(&chat.told(id)), "{id}");
    }
    assert_eq!(chat.told("d")["updatedInput"]["content"], "two");
}

#[test]
fn stop_refuses_what_is_open_and_ends_the_turn() {
    let chat = Chat::new(&json!({"turns": [[command("a", "sleep 1"), {"say": "Over."}]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    chat.stop();
    assert!(runner.wait().unwrap().success());
    let told = chat.told("a");
    assert_eq!(
        (&told["behavior"], &told["interrupt"]),
        (&json!("deny"), &json!(true))
    );
    assert_eq!(chat.events_of("turn.ended")[0]["stop_reason"], "cancelled");
}

#[test]
fn a_request_that_cannot_be_understood_or_shown_is_refused() {
    let huge = json!({"command": "x".repeat(2 << 20)});
    let chat = Chat::new(&json!({"turns": [[
        {"ask": {"id": "a", "tool_name": "Bash", "tool_use_id": "u", "input": "a text"}},
        {"ask": {"id": "b", "input": {}, "tool_use_id": "u"}},
        ask("c", "Bash", &huge),
        {"ask": {"id": "d", "tool_name": "AskUserQuestion", "tool_use_id": "u",
            "input": {"questions": [{"question": "?"}]}}},
        {"send": {"type": "control_request", "request_id": "e",
            "request": {"subtype": "hook_callback"}}},
        {"long": "{\"type\":\"control_request\",\"request_id\":\"f\",\"request\":\""},
        // Half a character, which no JSON reader takes.
        {"raw": "{\"type\":\"control_request\",\"request_id\":\"h\",\"x\":\"\\ud800\"}"},
        // The same id twice while the first is open: only one question, and one answer.
        {"ask": {"id": "g", "tool_name": "Bash", "tool_use_id": "u",
            "input": {"command": "one"}, "waits": false}},
        ask("g", "Bash", &json!({"command": "two"})),
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    assert_eq!(chat.look().open.len(), 1);
    assert_eq!(
        chat.look().open[0].request["toolCall"]["rawInput"]["command"],
        "one"
    );
    chat.answer("r1", Choice::Once);
    assert!(runner.wait().unwrap().success());
    for id in ["a", "b", "c", "d", "f", "h"] {
        assert_eq!(chat.told(id)["behavior"], "deny", "{id}");
    }
    assert!(allowed(&chat.told("g")));
    let got = chat.got();
    let refused = got
        .iter()
        .find(|one| one["in"]["response"]["request_id"] == "e");
    assert_eq!(refused.unwrap()["in"]["response"]["subtype"], "error");
    assert!(chat.log().contains("an id that is open already"));
}

#[test]
fn a_request_that_claude_takes_back_is_gone() {
    let chat = Chat::new(&json!({"turns": [[
        {"ask": {"id": "a", "tool_name": "Bash", "tool_use_id": "u",
            "input": {"command": "ls"}, "waits": false}},
        {"sleep": 500},
        {"send": {"type": "control_cancel_request", "request_id": "a"}},
        {"sleep": 500},
        {"say": "Done."},
    ]]}));
    chat.say("First");
    chat.work();
    let answering = &chat.events_of("permission.answering")[0];
    assert_eq!(answering["option"], Value::Null, "{answering}");
    assert_eq!(chat.look().state, State::Ready);
}

fn questions() -> Value {
    json!({"questions": [
        {"question": "Which colour?", "header": "Colour", "multiSelect": false, "options": [
            {"label": "Red", "description": "Warm"}, {"label": "Blue", "description": "Cold"}]},
        {"question": "Which days?", "header": "Days", "multiSelect": true, "options": [
            {"label": "Monday"}, {"label": "Friday"}]},
    ]})
}

#[test]
fn a_question_is_a_form_and_the_answers_go_back_in_its_input() {
    let ask = |id: &str| ask(id, "AskUserQuestion", &questions());
    let chat = Chat::new(&json!({"turns": [[ask("a"), ask("b")]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let open = chat.look().open[0].request.clone();
    assert_eq!(open["message"], "Claude Code has 2 questions");
    let fields = &open["requestedSchema"]["properties"];
    assert_eq!(fields["q0"]["oneOf"][1]["title"], "Blue: Cold");
    assert_eq!(fields["q1"]["items"]["anyOf"][1]["const"], "Friday");
    chat.fill(
        "r1",
        Some(json!({"q0": "Red", "q0_own": "Teal", "q1": ["Monday"], "q1_own": "Sunday"})),
    );
    chat.wait_for_request("r2");
    chat.fill("r2", None);
    assert!(runner.wait().unwrap().success());
    let told = chat.told("a");
    assert!(allowed(&told), "{told}");
    assert_eq!(told["updatedInput"]["questions"], questions()["questions"]);
    assert_eq!(
        told["updatedInput"]["answers"],
        json!({"Which colour?": "Teal", "Which days?": "Monday, Sunday"})
    );
    let skipped = chat.told("b");
    assert_eq!(skipped["behavior"], "deny");
    assert!(skipped["message"].as_str().unwrap().contains("skipped"));
}

#[test]
fn leaving_plan_mode_is_a_question_with_the_plan() {
    let chat = Chat::new(&json!({"turns": [[
        ask("a", "ExitPlanMode", &json!({"plan": "1. Read.\n2. Write."})),
        ask("b", "ExitPlanMode", &json!({})),
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let call = chat.look().open[0].request["toolCall"].clone();
    assert_eq!(
        (&call["title"], &call["kind"]),
        (&json!("Leave plan mode"), &json!("switch_mode"))
    );
    let said = |call: &Value| {
        let all = call["content"].as_array().unwrap().iter();
        all.map(|one| one["content"]["text"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let then = "If you allow this, it leaves plan mode and then asks before changes.";
    assert_eq!(said(&call), ["1. Read.\n2. Write.", then]);
    chat.answer("r1", Choice::Once);
    chat.wait_for_request("r2");
    let call = chat.look().open[0].request["toolCall"].clone();
    let missing = "The plan is missing: Claude Code sent none.";
    assert_eq!(said(&call), [missing, then]);
    chat.answer("r2", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert!(allowed(&chat.told("a")));
    assert_eq!(chat.told("a")["updatedPermissions"][0]["mode"], "default");
    assert_eq!(chat.told("b")["behavior"], "deny");
}

/// As in Claude Code's own terminal, where a plan is a pause and not a change of the settings.
#[test]
fn after_a_plan_the_mode_before_it_comes_back() {
    for (before, then) in [
        (
            "acceptEdits",
            "then changes files without asking, as before",
        ),
        (
            "bypassPermissions",
            "then has full access again, and asks nothing",
        ),
        ("auto", "goes on in the mode “Auto”, as before"),
    ] {
        let mode = |mode: &str| json!({"send": {"type": "system", "subtype": "init", "permissionMode": mode}});
        let chat = Chat::new(&json!({"mode": before, "turns": [[
            mode("plan"),
            ask("a", "ExitPlanMode", &json!({"plan": "Go."})),
        ]]}));
        chat.say("First");
        let mut runner = chat.runner("0.1");
        chat.wait_for_request("r1");
        let said = chat.look().open[0].request["toolCall"]["content"][1]["content"]["text"].clone();
        let expected = format!("If you allow this, it leaves plan mode and {then}.");
        assert_eq!(said, expected.as_str());
        chat.answer("r1", Choice::Once);
        assert!(runner.wait().unwrap().success());
        assert_eq!(chat.told("a")["updatedPermissions"][0]["mode"], before);
    }
}

/// The words of the request to leave plan mode, and the mode that goes to Claude with a yes.
fn leaves_plan_mode(chat: &Chat) -> (String, Value) {
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let call = chat.look().open[0].request["toolCall"].clone();
    let said = call["content"][1]["content"]["text"].as_str().unwrap();
    chat.answer("r1", Choice::Once);
    assert!(runner.wait().unwrap().success());
    let mode = chat.told("a")["updatedPermissions"][0]["mode"].clone();
    (said.to_owned(), mode)
}

/// The person's settings ask nothing, and this conversation asks. Each process begins as the
/// settings say, which was never the mode of this conversation. The first turn is over, plan mode is
/// chosen, and the process ended before it did anything in it.
fn plans_after_a_restart(turns: &Value, was_set: bool) {
    let chat = Chat::new(&json!({"mode": "bypassPermissions", "turns": turns}));
    chat.choose_mode("default");
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().mode.unwrap().mode, "default");
    chat.choose_mode("plan");
    if was_set {
        chat.say("Lost");
        chat.work();
    }
    let mode = if was_set { "plan" } else { "default" };
    assert_eq!(chat.look().mode.unwrap().mode, mode);

    chat.say("Plan it");
    let asks = "If you allow this, it leaves plan mode and then asks before changes.";
    let expected = (asks.to_owned(), json!("default"));
    assert_eq!(leaves_plan_mode(&chat), expected);
}

#[test]
fn after_a_restart_a_plan_that_was_only_chosen_does_not_end_in_the_mode_of_the_settings() {
    let leave = ask("a", "ExitPlanMode", &json!({"plan": "Go."}));
    plans_after_a_restart(&json!([[{"say": "One."}], [leave]]), false);
}

#[test]
fn after_a_restart_a_plan_that_was_recorded_does_not_end_in_the_mode_of_the_settings() {
    let leave = ask("a", "ExitPlanMode", &json!({"plan": "Go."}));
    plans_after_a_restart(&json!([[{"say": "One."}], [{"exit": 1}], [leave]]), true);
}

/// What Flab sets again after a restart is the conversation's own.
#[test]
fn after_a_restart_a_plan_ends_in_the_mode_that_was_set_again() {
    let plan = json!({"send": {"type": "system", "subtype": "init", "permissionMode": "plan"}});
    let leave = ask("a", "ExitPlanMode", &json!({"plan": "Go."}));
    let turns = json!([[{"say": "One."}], [plan, leave]]);
    let chat = Chat::new(&json!({"mode": "bypassPermissions", "turns": turns}));
    chat.choose_mode("acceptEdits");
    chat.say("First");
    chat.work();
    chat.say("Second");
    let then = "then changes files without asking, as before";
    let said = format!("If you allow this, it leaves plan mode and {then}.");
    assert_eq!(leaves_plan_mode(&chat), (said, json!("acceptEdits")));
}

/// The first message waits for a model that Claude Code doesn't have. So this conversation has a
/// mode and no turn, and its next process gets a new session. Then plan mode is chosen.
fn plans_before_the_first_turn(script: &mut Value, before: &str) -> Chat {
    let leave = ask("a", "ExitPlanMode", &json!({"plan": "Go."}));
    script["turns"] = json!([[leave]]);
    let chat = Chat::new(script);
    chat.choose_mode(before);
    chat.choose_model("gone");
    chat.say("Plan it");
    waits_for_its_model(&chat, before);
    chat.choose_mode("plan");
    chat
}

fn waits_for_its_model(chat: &Chat, mode: &str) {
    chat.work();
    let look = chat.look();
    let held = look.held.expect("the message waits");
    assert!(held.contains("doesn't take the model “gone”"), "{held}");
    assert_eq!(look.mode.unwrap().mode, mode);
}

fn asks_after_its_plan(chat: &Chat) {
    let asks = "If you allow this, it leaves plan mode and then asks before changes.";
    let expected = (asks.to_owned(), json!("default"));
    assert_eq!(leaves_plan_mode(chat), expected);
    assert_eq!(chat.look().held, None);
}

#[test]
fn a_plan_before_the_first_turn_does_not_end_in_the_mode_of_the_settings() {
    let mut script = json!({"mode": "bypassPermissions"});
    let chat = plans_before_the_first_turn(&mut script, "default");
    chat.choose_model("other");
    asks_after_its_plan(&chat);
    // The new session is in the chosen mode at once, and not in the one before it for a moment.
    let recorded = chat.events_of("mode.set").into_iter();
    let recorded: Vec<Value> = recorded.map(|one| one["mode"].clone()).collect();
    assert_eq!(recorded, ["bypassPermissions", "default", "plan"]);
}

/// Then plan mode is the only one that the record still has.
#[test]
fn a_plan_that_waited_for_its_model_too_does_not_end_in_the_mode_of_the_settings() {
    let mut script = json!({"mode": "bypassPermissions"});
    let chat = plans_before_the_first_turn(&mut script, "default");
    chat.choose_model("gone");
    waits_for_its_model(&chat, "plan");
    chat.choose_model("other");
    asks_after_its_plan(&chat);
}

/// The one that is chosen now counts, so the message doesn't wait for the one before.
#[test]
fn a_plan_goes_out_also_if_the_mode_before_it_is_gone() {
    let mut script = json!({"mode": "bypassPermissions"});
    let chat = plans_before_the_first_turn(&mut script, "auto");
    // The model that the next process begins with doesn't have it.
    script["model"] = "claude-other".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.choose_model("other");
    asks_after_its_plan(&chat);
}

/// Claude Code goes on in plan mode after a turn in it, whatever the settings say.
#[test]
fn a_plan_in_which_a_loaded_session_began_ends_in_the_mode_that_asks() {
    let leave = ask("a", "ExitPlanMode", &json!({"plan": "Go."}));
    let mut script = json!({"mode": "bypassPermissions", "turns": [[{"say": "One."}], [leave]]});
    let chat = Chat::new(&script);
    chat.choose_mode("plan");
    chat.say("First");
    chat.work();
    script["own_mode"] = "bypassPermissions".into();
    script["mode"] = "plan".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.say("Second");
    asks_after_its_plan(&chat);
}

#[test]
fn write_and_edit_show_the_change_that_they_made() {
    let done =
        |id: &str, with: Value| json!({"done": {"tool_use_id": id, "content": "ok", "with": with}});
    let tool = |id: &str, name: &str| json!({"tool": {"id": id, "name": name, "input": {"file_path": "/copy/a.txt"}}});
    let chat = Chat::new(&json!({"turns": [[
        tool("w", "Write"),
        done("w", json!({"type": "create", "filePath": "/copy/a.txt",
            "content": "one\ntwo\n", "originalFile": null, "structuredPatch": []})),
        tool("e", "Edit"),
        done("e", json!({"filePath": "/copy/a.txt", "oldString": "two", "newString": "three",
            "originalFile": "one\ntwo\n", "replaceAll": false, "structuredPatch": []})),
        tool("big", "Write"),
        done("big", json!({"type": "update", "filePath": "/copy/a.txt",
            "content": "x".repeat(400_000), "originalFile": "one\n"})),
        tool("d", "Edit"),
        // What the real one says when it took the text of a line away.
        done("d", json!({"filePath": "/copy/a.txt", "oldString": "one", "newString": "",
            "originalFile": "one\nthree\n", "replaceAll": false, "structuredPatch": []})),
    ]]}));
    chat.say("First");
    chat.work();
    let updates = chat.updates("tool_call_update");
    assert_eq!(
        updates[0]["content"][0],
        json!({"type": "diff", "path": "/copy/a.txt", "newText": "one\ntwo\n"})
    );
    assert_eq!(
        updates[1]["content"][0],
        json!({"type": "diff", "path": "/copy/a.txt",
            "oldText": "one\ntwo\n", "newText": "one\nthree\n"})
    );
    let left_out = updates[2]["content"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(left_out.contains("left out"), "{left_out}");
    assert_eq!(updates[3]["content"][0]["newText"], "three\n");
    let events = fs::metadata(chat.run_dir().join("events.jsonl")).unwrap();
    assert!(events.len() < 400_000);
}

#[test]
fn a_yes_in_this_conversation_counts_for_no_other_command_or_file() {
    // Alike at the start and past where a title is cut, and on the screen.
    let long = "echo ".to_owned() + &"a".repeat(100_000);
    let write =
        |id: &str, path: &str| ask(id, "Write", &json!({"file_path": path, "content": "x"}));
    let chat = Chat::new(&json!({"turns": [[
        command("a", &format!("{long} 1")),
        command("b", &format!("{long} 2")),
        command("c", "rm x"),
        command("d", "rm \u{200b}x"),
        write("e", "/copy/a.txt"),
        write("f", "/copy/a\u{200b}.txt"),
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    for request in ["r1", "r2", "r3", "r4", "r5", "r6"] {
        // Each one is asked, although all before it were allowed for the conversation.
        chat.wait_for_request(request);
        chat.answer(request, Choice::Conversation);
    }
    assert!(runner.wait().unwrap().success());
    let answering = chat.events_of("permission.answering");
    assert_eq!(answering.len(), 6);
    let by: std::collections::HashSet<_> = answering
        .iter()
        .map(|event| event["answer"].to_string())
        .collect();
    assert_eq!(by.len(), 6, "{answering:?}");
}

/// The text of a path stays the same, and it comes to lead out of the conversation's folder.
#[test]
fn a_yes_never_counts_for_a_path_that_leads_elsewhere() {
    use std::os::unix::fs::symlink;
    let bash = |id: &str, blocked: &str| {
        let mut one = command(id, "cat notes");
        one["ask"]["blocked_path"] = blocked.into();
        one
    };
    let write =
        |id: &str, path: &str| ask(id, "Write", &json!({"file_path": path, "content": "x"}));
    let given = |id: &str| ask(id, "mcp__x__run", &json!({"cwd": "sub"}));
    let turn = |ids: [&str; 3]| [write(ids[0], "sub/a"), bash(ids[1], "sub/b"), given(ids[2])];
    let mut second = turn(["d", "e", "f"]).to_vec();
    second.push(write("g", "x/../a"));
    let chat = Chat::new(&json!({"turns": [turn(["a", "b", "c"]), second]}));
    let files = chat.run_dir().join("files");
    std::fs::create_dir_all(files.join("sub")).unwrap();
    chat.say("First");
    let mut runner = chat.runner("0.5");
    for request in ["r1", "r2", "r3"] {
        chat.wait_for_request(request);
        assert!(can_remember(&chat.look().open[0]), "{request}");
        chat.answer(request, Choice::Conversation);
    }
    chat.wait_for(State::Ready);
    std::fs::remove_dir(files.join("sub")).unwrap();
    std::fs::create_dir(chat.path("outside")).unwrap();
    symlink(chat.path("outside"), files.join("sub")).unwrap();
    chat.say("Second");
    for request in ["r4", "r5", "r6", "r7"] {
        chat.wait_for_request(request);
        assert!(!can_remember(&chat.look().open[0]), "{request}");
        chat.answer(request, Choice::Once);
    }
    assert!(runner.wait().unwrap().success());
}

/// Claude Code names where a link leads. The command can stay the same while the link changes.
#[test]
fn a_yes_to_a_command_counts_only_while_it_asks_about_the_same_path() {
    let asking = |id: &str, blocked: &str| {
        let mut one = command(id, "cat link");
        one["ask"]["blocked_path"] = blocked.into();
        one
    };
    let turn = [
        asking("a", "/elsewhere/notes"),
        asking("b", "/elsewhere/notes"),
        asking("c", "/elsewhere/key"),
    ];
    let chat = Chat::new(&json!({"turns": [turn]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Command));
    chat.answer("r1", Choice::Conversation);
    chat.wait_for_request("r3");
    chat.answer("r3", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert!(allowed(&chat.told("b")));
    assert!(!allowed(&chat.told("c")));
}

/// Whether this request can be answered for the whole conversation.
fn can_remember(open: &flab_runner::talk::Open) -> bool {
    open.answers.contains(&Choice::Conversation)
}

#[test]
fn a_yes_for_the_folder_does_not_answer_an_agent_whose_folder_is_not_known() {
    let mut below = command("b", "cargo test");
    below["ask"]["agent_id"] = "a1".into();
    let turn = [command("a", "cargo test"), below];
    let chat = Chat::new(&json!({"turns": [turn]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Commands));
    chat.answer("r1", Choice::Conversation);
    chat.wait_for_request("r2");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Command));
    chat.answer("r2", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert!(allowed(&chat.told("a")));
    assert!(!allowed(&chat.told("b")));
}

#[test]
fn a_yes_counts_only_in_the_folder_that_it_was_given_for() {
    let clean = |id: &str| command(id, "git clean -fdx");
    let mut below = clean("c");
    below["ask"]["agent_id"] = "a1".into();
    let chat = Chat::new(&json!({"turns": [[
        clean("a"),
        clean("b"),
        below,
        {"tool": {"id": "w", "name": "EnterWorktree", "input": {"name": "x"}}},
        {"done": {"tool_use_id": "w", "content": "Switched"}},
        clean("d"),
    ], [clean("e")]]}));
    chat.say("First");
    let mut runner = chat.runner("0.5");
    let folder = chat.run_dir().join("files");
    let folder = folder.to_str().unwrap();
    chat.wait_for_request("r1");
    let open = chat.look().open[0].clone();
    assert_eq!(open.request["toolCall"]["rawInput"]["cwd"], folder);
    assert!(can_remember(&open));
    chat.answer("r1", Choice::Conversation);
    // The second one is allowed by that. The agent below asks, because Flab doesn't know its folder.
    // Its yes counts for the main one after it went to a worktree, as it does in Claude Code.
    chat.wait_for_request("r3");
    let open = chat.look().open[0].clone();
    assert_eq!(open.request["toolCall"]["rawInput"]["cwd"], "unknown");
    assert!(can_remember(&open));
    chat.answer("r3", Choice::Conversation);
    chat.wait_for(State::Ready);
    // The next turn says the folder again, so the answer counts again.
    chat.say("Second");
    assert!(runner.wait().unwrap().success());
    for id in ["a", "b", "c", "d", "e"] {
        let told = chat.told_all(id);
        assert_eq!(told[0]["behavior"], "allow", "{id}");
        assert_eq!(told[0]["updatedInput"].get("cwd"), None, "{id}");
    }
    // Each is recorded, also the two that the person wasn't asked about.
    assert_eq!(chat.events_of("permission.waiting").len(), 5);
}

#[test]
fn a_cwd_that_a_tool_was_given_does_not_pass_for_the_folder() {
    let input = json!({"command": "ls", "cwd": "/elsewhere"});
    let chat = Chat::new(&json!({"turns": [[ask("a", "mcp__s__run", &input)]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    let shown = chat.look().open[0].request["toolCall"]["rawInput"].clone();
    assert_eq!(shown["cwd"], chat.run_dir().join("files").to_str().unwrap());
    assert_eq!(shown["cwd_given_to_the_tool"], "/elsewhere");
    chat.answer("r1", Choice::Once);
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.told("a")["updatedInput"], input);
}

#[test]
fn a_write_over_something_says_that_it_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir.path().join("notes.md");
    fs::write(&outside, "three months of notes").unwrap();
    // The names are looked up in the folder of the conversation.
    let write =
        |id: &str, path: &str| ask(id, "Write", &json!({"file_path": path, "content": "hi"}));
    let chat = Chat::new(&json!({"turns": [[
        write("a", "greeting"),
        write("b", "folder"),
        write("c", "big"),
        write("d", "new"),
        write("e", outside.to_str().unwrap()),
        write("f", "link"),
        write("g", "way/notes.md"),
    ]]}));
    chat.say("First");
    let files = chat.run_dir().join("files");
    fs::create_dir_all(files.join("folder")).unwrap();
    fs::write(files.join("greeting"), "hello").unwrap();
    fs::write(files.join("big"), "x".repeat(400_000)).unwrap();
    symlink(&outside, files.join("link")).unwrap();
    symlink(dir.path(), files.join("way")).unwrap();
    let mut runner = chat.runner("0.1");
    let mut shown = Vec::new();
    for request in ["r1", "r2", "r3", "r4", "r5", "r6", "r7"] {
        chat.wait_for_request(request);
        shown.push(chat.look().open[0].request["toolCall"]["content"].to_string());
        chat.answer(request, Choice::No);
    }
    assert!(runner.wait().unwrap().success());
    assert!(shown[0].contains("replaces the file") && shown[0].contains(r#""oldText":"hello""#));
    assert!(!shown[3].contains("replaces") && shown[3].contains("diff"));
    let no_look = "so Flab didn't look";
    for (one, why) in [
        (1, "can't show it"),
        (2, "can't show it"),
        (4, no_look),
        (5, no_look),
        (6, no_look),
    ] {
        let one = &shown[one];
        assert!(one.contains(why) && !one.contains("diff"), "{one}");
        assert!(!one.contains("three months"), "{one}");
    }
}

#[test]
fn an_operation_of_flab_with_the_id_of_an_open_request_does_not_answer_it() {
    let chat = Chat::new(&json!({"turns": [[
        {"ask": {"id": "x", "tool_name": "Bash", "tool_use_id": "u",
            "input": {"command": "rm -r important"}, "waits": false}},
        {"ask": {"id": "x", "tool_name": "mcp__{server}__read_along", "tool_use_id": "v",
            "input": {"id": "m1/0"}, "waits": false}},
        {"sleep": 500},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    wait_until("the second", || chat.log().contains("open already"));
    let answered = |one: &Value| one["in"]["response"]["request_id"] == "x";
    assert!(!chat.got().iter().any(answered));
    chat.answer("r1", Choice::No);
    assert!(runner.wait().unwrap().success());
}

#[test]
fn an_input_that_is_nested_too_deeply_is_refused() {
    let deep = (0..110).fold(json!(1), |value, _| json!({"a": value}));
    let chat = Chat::new(&json!({"turns": [[
        ask("a", "mcp__s__t", &deep),
        {"tool": {"id": "t", "name": "mcp__s__t", "input": deep}},
        {"say": "Done."},
    ]]}));
    chat.say("First");
    chat.work();
    assert_eq!(chat.told("a")["behavior"], "deny");
    assert_eq!(chat.words(), "Done.");
    assert_eq!(chat.updates("tool_call").len(), 1);
    assert_eq!(chat.look().state, State::Ready);
}
