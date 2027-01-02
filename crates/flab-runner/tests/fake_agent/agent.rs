//! An engine that follows a script, for tests that don't need a real one.
//!
//! It writes ACP by hand instead of using the library that the runner uses, so that the tests
//! check the protocol and not only that the library agrees with itself. Like OpenCode, it exits
//! when its stdin closes, losing the running command, and it still lists that command as running
//! when the session is loaded.
//!
//! Usage: `fake-acp-agent <session file> <script>`. The script is a JSON list of turns, and each
//! turn a list of steps. For `models=<file>` and `modes=<file>` after them, see `main`.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio, exit};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use std::{env, fs, thread};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    Say(String),
    /// Runs a shell command as a tool call.
    Run(String),
    /// Asks for permission and says which option was chosen.
    Ask,
    /// The same, and a no ends the turn, as in OpenCode.
    AskOrStop,
    /// Asks for permission to do this tool call, and doesn't wait. The options are ACP's three
    /// kinds, or those that are given.
    Request(Value),
    RequestWith(Value, Vec<String>),
    /// Asks to fill in a form with these fields, and doesn't wait.
    Form(Value),
    /// The same, with these words as the question.
    Question(String, Value),
    /// Waits for the answer to one of them, and says what it was.
    Answered,
    /// Doesn't want an answer any more to the one with this number.
    TakeBack(usize),
    /// Calls an operation of the MCP server that came with the session, and says what it returned.
    Flab(String, Value),
    /// The same, and says nothing about it.
    FlabQuietly(String, Value),
    /// The same as a tool call, as an engine shows it that passes on pictures too.
    FlabShown(String, Value),
    /// Writes down how to start that server, for a test that misuses it.
    KeepServer(String),
    /// Reports this session cost.
    Cost(f64),
    /// Sends any notification: its method and its parameters.
    Send(String, Value),
    /// Works for so many milliseconds without a sign.
    Think(u64),
    /// Works without a sign until this file is there, so that a test decides when it goes on.
    UntilExists(String),
    /// Works until the turn is cancelled, and says so.
    UntilCancelled,
    /// Answers the prompt with an error: with these words, or with all of it, as an engine sends
    /// one that says in fields what it is.
    Fail(Value),
    /// Answers it as Flab's adapter for Claude Code does when its `claude` is gone, and stays, so
    /// that the answer is surely read before the connection closes.
    Gone(String),
    /// Ends the turn, and goes on with the next steps in the background.
    EndTurn,
    /// Whether the main agent works, when the runner asks. An engine whose script has such a step
    /// can be asked like OpenCode.
    Busy(bool),
    /// Takes so many milliseconds to answer the next time the runner asks that.
    SlowToAnswer(u64),
    /// What it does from now on with a message for the running turn.
    Adds(Adds),
    /// Works until it has so many of them, of all turns.
    UntilAdded(usize),
    /// What it does from now on when a session of a subagent is closed. With this word in the
    /// script, it says that it is OpenCode, which can be asked that.
    Closes(Closes),
    /// Works until it was asked to close so many of them, of all turns.
    UntilClosed(usize),
    Exit(i32),
    Hang,
}

/// Without any of these, it takes one while a turn works, and answers at once.
#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Adds {
    /// Whether it takes one, whatever works.
    takes: Option<bool>,
    /// It answers only when this file is there.
    until: Option<String>,
    /// It ends instead of an answer.
    exit: Option<i32>,
}

/// Without any of these, it stops the agent, says so, and answers.
#[derive(Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Closes {
    /// Says nothing at all.
    ignores: bool,
    /// Says no with these words.
    refuses: Option<String>,
    /// Says first that the agent completed by itself.
    completed: bool,
}

/// From `session/new` or `session/load`.
static SERVERS: OnceLock<Value> = OnceLock::new();
static SESSION: OnceLock<String> = OnceLock::new();
static FORMS: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicUsize = AtomicUsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);
static SLOW: AtomicU64 = AtomicU64::new(0);
static LISTED: AtomicBool = AtomicBool::new(false);
static ADDS: Mutex<Option<Adds>> = Mutex::new(None);
/// How many calls it showed.
static SHOWN: AtomicUsize = AtomicUsize::new(0);
static ADDED: AtomicUsize = AtomicUsize::new(0);
static CLOSES: Mutex<Option<Closes>> = Mutex::new(None);
static CLOSED: AtomicUsize = AtomicUsize::new(0);

/// What survives a restart. A new session starts without calls, but goes on with the script.
#[derive(Default, Serialize, Deserialize)]
struct Session {
    /// How many sessions there were, which also names the latest one: `s1`, `s2`...
    number: usize,
    turns: usize,
    calls: Vec<Value>,
    /// What the prompts said, and how often a process was started for them.
    #[serde(default)]
    prompts: Vec<String>,
    #[serde(default)]
    loads: usize,
    /// What the messages said that it took into a turn that was going on.
    #[serde(default)]
    added: Vec<String>,
    /// The pictures that the prompts had, as they came.
    #[serde(default)]
    pictures: Vec<Value>,
    /// For each prompt, whether the operations had been listed when it came.
    #[serde(default)]
    listed: Vec<bool>,
    /// The sessions of subagents that somebody had it close, in order.
    #[serde(default)]
    closed: Vec<String>,
    /// The sessions that somebody had it delete.
    #[serde(default)]
    deleted: Vec<String>,
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let file = args[1].clone();
    // With this, it takes in the server as OpenCode can: after it has opened the session. It lists
    // the operations after `list:<ms>`, `never`, or ends after `exit:<ms>` instead.
    // One that says it is OpenCode for another reason lists them at once.
    // With `models=<file>`, it has the models that the file says, read each time: `current` and
    // `choices`, as ACP has them, or `null` for an engine without a choice. It refuses any other.
    // `efforts` in it has the levels of some of the models. Like Claude Code, it says yes to another
    // level, and changes nothing. Until one is chosen, it uses the second.
    // `modes=<file>` is the same for its modes, with the one that some models bring in `with`. A folder that has this file too has modes of its own.
    let named = |prefix: &str| {
        let mut more = args.iter().skip(3);
        more.find_map(|one| one.strip_prefix(prefix).map(str::to_owned))
    };
    let (models, modes) = (named("models="), named("modes="));
    let mut more = args.iter().skip(3);
    let takes_in = more.find(|one| !one.starts_with("models=") && !one.starts_with("modes="));
    let takes_in = takes_in.cloned();
    let lists = takes_in.clone();
    let lists = lists.or_else(|| args[2].contains(r#""busy""#).then(|| "list:0".to_owned()));
    // `@` and the name of a file, for one that is too long for an argument.
    let script = match args[2].strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file).expect("the file of the script"),
        None => args[2].clone(),
    };
    let script: Vec<Vec<Step>> = serde_json::from_str(&script).expect("a valid script");
    let listed = move || -> Option<Value> {
        let file = models.as_ref()?;
        Some(serde_json::from_slice(&fs::read(file).unwrap()).unwrap())
    };
    let levels_of = |chosen: &Value| {
        let model = chosen["model"].as_str()?;
        listed()?["efforts"][model].as_array().cloned()
    };
    let current = listed().map_or_else(|| json!("default"), |all| all["current"].clone());
    let modes = modes.map(|file| {
        let own = std::path::Path::new(&file).file_name().unwrap();
        let file = if fs::exists(own).unwrap() {
            own
        } else {
            file.as_ref()
        };
        serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap()
    });
    let mode = modes
        .as_ref()
        .map_or_else(|| json!("build"), |all| all["current"].clone());
    let mut chosen = json!({"mode": mode, "model": current});
    let (answers, permission) = channel();
    let permission = Arc::new(Mutex::new(permission));

    for line in std::io::stdin().lock().lines() {
        let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let (id, params) = (&message["id"], &message["params"]);
        let options = |chosen: &Value| {
            let option = |id: &str, values: &[&Value]| {
                let values = values
                    .iter()
                    .map(|value| json!({"value": value, "name": value}));
                json!({
                    "id": id, "name": id, "type": "select", "currentValue": chosen[id],
                    "options": values.collect::<Vec<_>>(),
                })
            };
            let mut all = Vec::new();
            match &modes {
                Some(Value::Null) => {}
                Some(modes) => all.push(json!({
                    "id": "mode", "name": "mode", "type": "select",
                    "currentValue": chosen["mode"], "options": modes["choices"],
                })),
                None if args[2].contains("no_modes") => {}
                None => all.push(option("mode", &[&json!("build"), &json!("plan")])),
            }
            match listed() {
                None => all.push(option("model", &[&chosen["model"]])),
                Some(Value::Null) => {}
                Some(listed) => all.push(json!({
                    "id": "model", "name": "model", "type": "select",
                    "currentValue": chosen["model"], "options": listed["choices"],
                })),
            }
            if let Some(levels) = levels_of(chosen) {
                let current = match &chosen["effort"] {
                    Value::Null => &levels[1],
                    effort => effort,
                };
                let choices = levels.iter().map(|one| json!({"value": one, "name": one}));
                all.push(json!({
                    "id": "effort", "name": "effort", "category": "thought_level",
                    "type": "select", "currentValue": current,
                    "options": choices.collect::<Vec<_>>(),
                }));
            }
            Value::from(all)
        };
        // With this word in the script, opening a session says nothing about settings.
        let opened = |chosen: &Value| match args[2].contains("no_settings") {
            true => Value::Null,
            false => options(chosen),
        };
        if let Some(servers) = params.get("mcpServers") {
            SERVERS
                .set(servers.clone())
                .expect("one session per process");
        }
        match message["method"].as_str() {
            Some("initialize") => {
                // To delete a session, Flab says nothing about itself.
                let asked = &params["clientCapabilities"];
                if !asked["subagents"].is_null() {
                    assert_eq!(asked["_meta"]["opencode/child-session-updates"], true);
                    assert_eq!(asked["subagents"], json!({}));
                }
                FORMS.store(asked["elicitation"]["form"].is_object(), Ordering::SeqCst);
                let mut about =
                    json!({"protocolVersion": 1, "agentCapabilities": {"loadSession": true}});
                // Not every engine can delete a session.
                if !args[2].contains("keeps_sessions") {
                    about["agentCapabilities"]["sessionCapabilities"] = json!({"delete": {}});
                }
                // With this word in the script, it says that it takes pictures.
                if args[2].contains("takes_pictures") {
                    about["agentCapabilities"]["promptCapabilities"] = json!({"image": true});
                }
                if args[2].contains(r#""busy""#) {
                    about["agentInfo"] = json!({"name": "OpenCode", "version": "0"});
                    about["_meta"] = json!({"steering": {"supported": true}});
                }
                if takes_in.is_some() {
                    about["agentInfo"] = json!({"name": "OpenCode", "version": "0"});
                }
                if args[2].contains(r#""closes""#) {
                    about["agentInfo"] = json!({"name": "OpenCode", "version": "0"});
                    about["agentCapabilities"]["_meta"] =
                        json!({"opencode/child-session-updates": true});
                }
                if listed().is_some() && !args[2].contains(r#""busy""#) {
                    about["agentInfo"] = json!({"name": "Fake", "version": "1.0"});
                }
                reply(id, about);
            }
            Some("_session/steering") if params["prompt"][0]["data"] != "" => {
                let adds = ADDS.lock().unwrap().clone().unwrap_or_default();
                let takes = adds.takes.unwrap_or_else(|| BUSY.load(Ordering::SeqCst));
                if takes {
                    let mut session = load(&file);
                    let parts = params["prompt"].as_array().unwrap();
                    let text = parts.iter().find_map(|part| part["text"].as_str());
                    session.added.push(text.unwrap_or_default().to_owned());
                    let pictures = parts.iter().filter(|part| part["type"] == "image");
                    session.pictures.extend(pictures.cloned());
                    save(&file, &session);
                    ADDED.store(session.added.len(), Ordering::SeqCst);
                }
                if let Some(code) = adds.exit {
                    exit(code);
                }
                let id = id.clone();
                thread::spawn(move || {
                    if let Some(path) = adds.until {
                        until_exists(&path);
                    }
                    reply(
                        &id,
                        match takes {
                            true => json!({"outcome": "injected"}),
                            false => {
                                json!({"outcome": "promptRequired", "reason": "noRunningTurn"})
                            }
                        },
                    );
                });
            }
            // Something that nobody could add, so the answer says only whether it works.
            Some("_session/steering") => {
                // It said that it can be asked, and then it can't.
                if args[2].contains("refuses_to_say") {
                    refuse(id, "nobody knows");
                    continue;
                }
                thread::sleep(Duration::from_millis(SLOW.swap(0, Ordering::SeqCst)));
                if BUSY.load(Ordering::SeqCst) {
                    let error = json!({
                        "code": -32602, "message": "Invalid params", "data": {"field": "prompt"},
                    });
                    send(json!({"jsonrpc": "2.0", "id": id, "error": error}));
                } else {
                    let reason = "noRunningTurn";
                    reply(id, json!({"outcome": "promptRequired", "reason": reason}));
                }
            }
            Some("session/new") => {
                let mut session = if fs::exists(&file).unwrap() {
                    load(&file)
                } else {
                    Session::default()
                };
                session.number += 1;
                session.calls.clear();
                save(&file, &session);
                let session = format!("s{}", session.number);
                SESSION.set(session.clone()).unwrap();
                reply(
                    id,
                    json!({"sessionId": session, "configOptions": opened(&chosen)}),
                );
                take_in(lists.as_deref());
            }
            Some("session/load") => {
                let mut session = load(&file);
                let name = format!("s{}", session.number);
                if params["sessionId"] != name {
                    refuse(id, "there is no such session");
                    continue;
                }
                session.loads += 1;
                save(&file, &session);
                SESSION.set(name).unwrap();
                for call in session.calls {
                    update(call);
                }
                reply(id, json!({"configOptions": opened(&chosen)}));
                take_in(lists.as_deref());
            }
            Some("session/close") => {
                let closes = CLOSES.lock().unwrap().clone().unwrap_or_default();
                let mut session = load(&file);
                let wanted = params["sessionId"].as_str().unwrap().to_owned();
                session.closed.push(wanted.clone());
                save(&file, &session);
                let status = |status: &str| {
                    let params = json!({"rootSessionId": SESSION.get(), "childSessionId": wanted,
                        "parentSessionId": SESSION.get(), "type": "status", "status": status});
                    let method = "opencode/session/child_update";
                    send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
                };
                if closes.completed {
                    status("completed");
                }
                if let Some(why) = closes.refuses {
                    refuse(id, &why);
                } else if !closes.ignores {
                    status("interrupted");
                    reply(id, json!({}));
                }
                CLOSED.fetch_add(1, Ordering::SeqCst);
            }
            Some("session/delete") => {
                if args[2].contains("refuses_to_delete") {
                    refuse(id, "no room to delete it");
                    continue;
                }
                let mut session = load(&file);
                let wanted = params["sessionId"].as_str().unwrap().to_owned();
                session.deleted.push(wanted);
                save(&file, &session);
                reply(id, json!({}));
            }
            Some("session/set_config_option") => {
                let offered = |listed: Value| {
                    let flat = listed["choices"].as_array().into_iter().flatten();
                    let flat = flat.flat_map(|one| match one["options"].as_array() {
                        Some(group) => group.clone(),
                        None => vec![one.clone()],
                    });
                    flat.map(|one| one["value"].clone()).collect::<Vec<_>>()
                };
                let wanted = &params["value"];
                if params["configId"] == "model"
                    && listed().is_some_and(|listed| !offered(listed).contains(wanted))
                {
                    refuse(
                        id,
                        &format!("there is no model {}", wanted.as_str().unwrap()),
                    );
                    continue;
                }
                let is_unknown = params["configId"] == "effort"
                    && !levels_of(&chosen).is_some_and(|levels| levels.contains(wanted));
                if !is_unknown {
                    chosen[params["configId"].as_str().unwrap()] = params["value"].clone();
                }
                let brings = modes.as_ref().map(|modes| &modes["with"]);
                if params["configId"] == "model"
                    && let Some(mode) = brings.and_then(|with| with.get(wanted.as_str()?))
                {
                    chosen["mode"] = mode.clone();
                }
                reply(id, json!({"configOptions": options(&chosen)}));
            }
            Some("session/prompt") => {
                let mut session = load(&file);
                let steps = script[session.turns].clone();
                session.turns += 1;
                let parts = params["prompt"].as_array().unwrap();
                // A prompt that is only pictures has no text.
                let text = parts.iter().find_map(|part| part["text"].as_str());
                session.prompts.push(text.unwrap_or_default().to_owned());
                let pictures = parts.iter().filter(|part| part["type"] == "image");
                session.pictures.extend(pictures.cloned());
                session.listed.push(LISTED.load(Ordering::SeqCst));
                save(&file, &session);
                let (file, id) = (file.clone(), id.clone());
                let permission = permission.clone();
                CANCELLED.store(false, Ordering::SeqCst);
                thread::spawn(move || {
                    let usage = json!({"inputTokens": 10, "outputTokens": 5, "totalTokens": 15});
                    let end = json!({"stopReason": "end_turn", "usage": usage});
                    BUSY.store(true, Ordering::SeqCst);
                    let mut ended = false;
                    for step in steps {
                        if matches!(step, Step::EndTurn) {
                            BUSY.store(false, Ordering::SeqCst);
                            reply(&id, end.clone());
                            ended = true;
                        } else if let Step::Fail(error) = step {
                            BUSY.store(false, Ordering::SeqCst);
                            match error.as_str() {
                                Some(why) => refuse(&id, why),
                                None => send(json!({"jsonrpc": "2.0", "id": id, "error": error})),
                            }
                            ended = true;
                        } else if let Step::Gone(error) = step {
                            refuse_as(&id, -32050, &error);
                            ended = true;
                        } else {
                            perform(step, &file, &permission);
                        }
                    }
                    if !ended {
                        BUSY.store(false, Ordering::SeqCst);
                        let cancelled = CANCELLED.load(Ordering::SeqCst);
                        let cancelled = cancelled.then(|| json!({"stopReason": "cancelled"}));
                        reply(&id, cancelled.unwrap_or(end));
                    }
                });
            }
            // Like OpenCode, it leaves everything alone that works outside the turn.
            Some("session/cancel") => CANCELLED.store(true, Ordering::SeqCst),
            // The runner doesn't wait for an answer any more. It may still come.
            Some("$/cancel_request") => {}
            Some(method) => panic!("unexpected {method}"),
            None => answers.send(message).unwrap(),
        }
    }
    exit(0);
}

fn form(question: &str, fields: &Value) {
    assert!(FORMS.load(Ordering::SeqCst), "nobody can fill in a form");
    let schema = json!({"type": "object", "properties": fields, "required": []});
    ask(
        "elicitation/create",
        &json!({
            "mode": "form", "sessionId": SESSION.get(), "message": question,
            "requestedSchema": schema,
        }),
    );
}

fn perform(step: Step, file: &str, permission: &Mutex<Receiver<Value>>) {
    match step {
        Step::Say(text) => say(&text),
        Step::Run(command) => {
            let mut session = load(file);
            let id = format!("call_{}", session.calls.len());
            let mut call = json!({
                "sessionUpdate": "tool_call", "toolCallId": id, "title": command,
                "kind": "execute", "status": "in_progress",
            });
            session.calls.push(call.clone());
            save(file, &session);
            update(call.clone());

            let ok = Command::new("sh")
                .args(["-c", &command])
                .status()
                .unwrap()
                .success();
            let status = if ok { "completed" } else { "failed" };
            update(json!({
                "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
            }));
            call["status"] = status.into();
            *session.calls.last_mut().unwrap() = call;
            save(file, &session);
        }
        Step::Ask | Step::AskOrStop => {
            let option = |kind| json!({"optionId": kind, "name": kind, "kind": kind});
            send(json!({
                "jsonrpc": "2.0", "id": "ask", "method": "session/request_permission",
                "params": {
                    "sessionId": SESSION.get(),
                    "toolCall": {"toolCallId": "ask"},
                    "options": [option("allow_always"), option("allow_once"), option("reject_once")],
                },
            }));
            let message = permission.lock().unwrap().recv().unwrap();
            let outcome = &message["result"]["outcome"];
            let chosen = outcome["optionId"].as_str().unwrap_or("none");
            say(&format!("chosen: {chosen}"));
            if matches!(step, Step::AskOrStop) && chosen == "reject_once" {
                CANCELLED.store(true, Ordering::SeqCst);
            }
        }
        Step::Request(call) => {
            let options = ["allow_always", "allow_once", "reject_once"];
            request(&call, &options.map(str::to_owned));
        }
        Step::RequestWith(call, options) => request(&call, &options),
        Step::Form(fields) => form("Which one?", &fields),
        Step::Question(question, fields) => form(&question, &fields),
        Step::Answered => {
            let message = permission.lock().unwrap().recv().unwrap();
            let result = &message["result"];
            // The option's id, or the whole answer to a form.
            let answer = match &result["outcome"] {
                Value::Null => result.to_string(),
                outcome => {
                    let option = outcome.get("optionId").unwrap_or(&outcome["outcome"]);
                    option.as_str().unwrap().to_owned()
                }
            };
            say(&format!("{} {answer}", message["id"].as_str().unwrap()));
        }
        Step::TakeBack(number) => send(json!({
            "jsonrpc": "2.0", "method": "$/cancel_request",
            "params": {"requestId": format!("q{number}")},
        })),
        Step::Flab(name, arguments) => say(&flab(&name, &arguments)),
        Step::FlabQuietly(name, arguments) => {
            flab(&name, &arguments);
        }
        Step::FlabShown(name, arguments) => {
            let id = format!("flab-{}", SHOWN.fetch_add(1, Ordering::SeqCst));
            update(json!({
                "sessionUpdate": "tool_call", "toolCallId": id, "title": format!("flab_{name}"),
                "kind": "other", "status": "in_progress", "rawInput": arguments,
            }));
            let answer = ask_server("tools/call", json!({"name": name, "arguments": arguments}));
            let parts = answer["result"]["content"].as_array().cloned();
            let parts = parts.unwrap_or_default().into_iter();
            let content: Vec<_> = parts
                .map(|part| json!({"type": "content", "content": part}))
                .collect();
            let failed = answer["result"]["isError"] == true;
            update(json!({
                "sessionUpdate": "tool_call_update", "toolCallId": id, "content": content,
                "status": if failed { "failed" } else { "completed" },
            }));
        }
        Step::KeepServer(path) => fs::write(path, server().to_string()).unwrap(),
        Step::Cost(amount) => update(json!({
            "sessionUpdate": "usage_update", "used": 15, "size": 1000,
            "cost": {"amount": amount, "currency": "USD"},
        })),
        Step::Send(method, params) => {
            send(json!({"jsonrpc": "2.0", "method": method, "params": params}));
        }
        Step::Think(time) => thread::sleep(Duration::from_millis(time)),
        Step::UntilExists(path) => until_exists(&path),
        Step::Adds(adds) => *ADDS.lock().unwrap() = Some(adds),
        Step::UntilAdded(count) => {
            for _ in 0..6000 {
                if ADDED.load(Ordering::SeqCst) >= count {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        Step::Closes(closes) => *CLOSES.lock().unwrap() = Some(closes),
        Step::UntilClosed(count) => {
            for _ in 0..6000 {
                if CLOSED.load(Ordering::SeqCst) >= count {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        Step::UntilCancelled => {
            while !CANCELLED.load(Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
        }
        Step::EndTurn | Step::Fail(_) | Step::Gone(_) => unreachable!("it is no step of its own"),
        Step::Busy(busy) => BUSY.store(busy, Ordering::SeqCst),
        Step::SlowToAnswer(time) => SLOW.store(time, Ordering::SeqCst),
        Step::Exit(code) => exit(code),
        Step::Hang => thread::sleep(Duration::MAX),
    }
}

/// It ends by itself, so nothing is left behind if a test fails.
fn until_exists(path: &str) {
    for _ in 0..6000 {
        if fs::exists(path).unwrap() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn server() -> &'static Value {
    &SERVERS.get().expect("a session")[0]
}

fn take_in(how: Option<&str>) {
    let Some((what, time)) = how.and_then(|how| how.split_once(':')) else {
        return;
    };
    if SERVERS.get().is_none_or(|servers| servers[0].is_null()) {
        return;
    }
    let time = Duration::from_millis(time.parse().expect("milliseconds"));
    let exits = what == "exit";
    thread::spawn(move || {
        thread::sleep(time);
        if exits {
            exit(3);
        }
        let answer = ask_server("tools/list", json!({}));
        assert!(answer["result"]["tools"].is_array(), "{answer}");
        LISTED.store(true, Ordering::SeqCst);
    });
}

fn flab(name: &str, arguments: &Value) -> String {
    let answer = ask_server("tools/call", json!({"name": name, "arguments": arguments}));
    let text = answer["result"]["content"][0]["text"].as_str();
    text.map_or_else(|| answer["error"].to_string(), str::to_owned)
}

/// Speaks MCP 2026-07-28, which has no handshake.
fn ask_server(method: &str, mut params: Value) -> Value {
    let server = server();
    let texts = |list: &Value| -> Vec<String> { serde_json::from_value(list.clone()).unwrap() };
    let mut command = Command::new(server["command"].as_str().unwrap());
    command.args(texts(&server["args"]));
    for variable in server["env"].as_array().unwrap() {
        command.env(
            variable["name"].as_str().unwrap(),
            variable["value"].as_str().unwrap(),
        );
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut process = command.spawn().unwrap();
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "fake", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let mut stdin = process.stdin.take().unwrap();
    writeln!(stdin, "{request}").unwrap();
    let mut answer = String::new();
    let mut stdout = BufReader::new(process.stdout.take().unwrap());
    stdout.read_line(&mut answer).unwrap();
    // It ends by itself then.
    drop(stdin);
    process.wait().unwrap();
    serde_json::from_str(&answer).unwrap()
}

fn say(text: &str) {
    let content = json!({"type": "text", "text": text});
    update(json!({"sessionUpdate": "agent_message_chunk", "content": content}));
}

fn update(update: Value) {
    let params = json!({"sessionId": SESSION.get(), "update": update});
    send(json!({"jsonrpc": "2.0", "method": "session/update", "params": params}));
}

fn reply(id: &Value, result: Value) {
    send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
}

/// The kind of an option is its name too.
fn request(call: &Value, options: &[String]) {
    let options = options.iter();
    let options = options.map(|kind| json!({"optionId": kind, "name": kind, "kind": kind}));
    ask(
        "session/request_permission",
        &json!({
            "sessionId": SESSION.get(), "toolCall": call, "options": options.collect::<Vec<_>>(),
        }),
    );
}

fn ask(method: &str, params: &Value) {
    let id = format!("q{}", ASKED.fetch_add(1, Ordering::SeqCst) + 1);
    send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
}

fn refuse(id: &Value, why: &str) {
    refuse_as(id, -32603, why);
}

fn refuse_as(id: &Value, code: i32, why: &str) {
    let error = json!({"code": code, "message": why});
    send(json!({"jsonrpc": "2.0", "id": id, "error": error}));
}

fn send(message: Value) {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{message}").unwrap();
    stdout.flush().unwrap();
}

fn load(file: &str) -> Session {
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

fn save(file: &str, session: &Session) {
    // The runner may end the engine at any moment, and the next one reads this file. So the file
    // is there as a whole, or as it was.
    let new = format!("{file}.new");
    fs::write(&new, serde_json::to_vec(session).unwrap()).unwrap();
    fs::rename(new, file).unwrap();
}
