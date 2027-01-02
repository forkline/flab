//! A program that speaks like `claude -p` with stream-json, for tests. It follows a script, and
//! asks no model. The messages have the form of those that Claude Code 2.1.358 sent.
//!
//! The variable `FAKE_CLAUDE` names a folder. `script.json` there is `{"turns": [[step, ...]]}`,
//! and may name a `version`, whether a resumed session forgets what it used (`forgets`), and how
//! to fail at the start (`start`: `garbage` or `exit`). With `lingers` it doesn't end when its input
//! closes. It begins with `model` and in `mode`, and `own_mode` is the one of the person's settings,
//! if that is another, as in a session that goes on in plan mode. With `by_project`, `mode` is the one
//! of the project's settings. It refuses a mode where Claude Code does, and the one that asks nothing
//! also with `off`, as when settings switch it off. With `root`, it doesn't start with the option that
//! allows that one. `context` is what it answers to `get_context_usage`, which it refuses without one, and `title`
//! the title that it gives a session. What it got is added to `got.jsonl`.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio, exit};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use std::{env, path::PathBuf, thread};

use serde_json::{Value, json};

const BYPASS: &str = "bypassPermissions";
/// With this, a session takes that mode, and doesn't begin in it.
const MAY_BYPASS: &str = "--allow-dangerously-skip-permissions";

struct Fake {
    session: String,
    lines: Receiver<Value>,
    /// Turns so far, and what was used: tokens of the four kinds, and the cost.
    state: Value,
    /// The MCP servers that it was given, and how often it was asked about them.
    servers: Value,
    asked: u64,
    /// The number of the latest message of the model.
    messages: u64,
    interrupted: bool,
    /// Messages that came while a turn ran and that the model hasn't got, and the ids of those that
    /// it got in this turn.
    queued: Vec<Value>,
    taken: Vec<Value>,
    /// How often it was asked to stop a task, and what it does then.
    stopped: u64,
    stops: Option<String>,
    /// The mode that it is in, as each turn says it.
    mode: Value,
}

fn main() {
    let folder = PathBuf::from(env::var_os("FAKE_CLAUDE").expect("the folder of the script"));
    let script: Value =
        serde_json::from_slice(&fs::read(folder.join("script.json")).unwrap()).unwrap();
    let version = script["version"].as_str().unwrap_or("2.1.358");
    let args: Vec<String> = env::args().skip(1).collect();
    if args == ["auth", "status"] {
        exit(i32::from(script["signed_out"] == true));
    }
    if args == ["--version"] {
        println!("{version} (Claude Code)");
        return;
    }
    let after = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).cloned()
    };
    let resumed = after("--resume");
    let session = resumed.clone().or_else(|| after("--session-id")).unwrap();
    if let Some(how) = script["term"].as_str() {
        on_term(folder.clone(), how == "ignored");
    }
    let names = env::vars().map(|(name, _)| name).collect::<Vec<_>>();
    let here = env::current_dir().unwrap();
    note(
        &folder,
        &json!({"args": args, "env": names, "cwd": here, "pid": std::process::id()}),
    );

    let may_bypass = args.iter().any(|arg| arg == MAY_BYPASS);
    if may_bypass && script["root"] == true {
        eprintln!("{MAY_BYPASS} cannot be used with root/sudo privileges for security reasons");
        exit(1);
    }

    let (sender, lines) = channel();
    let noted = folder.clone();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
            note(&noted, &json!({"in": message}));
            if sender.send(message).is_err() {
                break;
            }
        }
    });

    let state_file = folder.join(format!("{session}.json"));
    let state = fs::read(&state_file)
        .ok()
        .map(|bytes| serde_json::from_slice::<Value>(&bytes).unwrap());
    if resumed.is_some() && state.is_none() {
        let error = format!("No conversation found with session ID: {session}");
        send(&json!({
            "type": "result", "subtype": "error_during_execution", "is_error": true,
            "errors": [error], "total_cost_usd": 0, "session_id": session,
        }));
        exit(1);
    }
    let mut state =
        state.unwrap_or_else(|| json!({"turns": 0, "tokens": [0, 0, 0, 0], "cost": 0.0}));
    if script["forgets"] == true {
        state["tokens"] = json!([0, 0, 0, 0]);
        state["cost"] = json!(0.0);
    }
    let named = script["own_mode"].as_str().or(script["mode"].as_str());
    let own_mode = named.filter(|_| script["by_project"] != true);
    let mut settings = json!({
        "mode": script["mode"].as_str().unwrap_or("default"),
        "model": script["model"].as_str().unwrap_or("claude-fake"), "effort": "high",
    });
    let mut fake = Fake {
        session,
        lines,
        state,
        servers: json!({}),
        asked: 0,
        messages: 0,
        interrupted: false,
        queued: Vec::new(),
        taken: Vec::new(),
        stopped: 0,
        stops: script["stop"].as_str().map(str::to_owned),
        mode: Value::Null,
    };

    loop {
        // What the model didn't get in the turn gets one of its own.
        let waiting = (!fake.queued.is_empty()).then(|| fake.queued.remove(0));
        let Some(message) = waiting.or_else(|| fake.read()) else {
            // Like a `claude` that waits for something in the background.
            if script["lingers"] == true {
                thread::sleep(Duration::from_secs(30));
            }
            return;
        };
        match message["type"].as_str() {
            Some("control_request") => {
                let (id, request) = (&message["request_id"], &message["request"]);
                match request["subtype"].as_str().unwrap() {
                    "initialize" => {
                        match script["start"].as_str() {
                            Some("garbage") => {
                                println!("Choose the text style that looks best");
                                exit(2);
                            }
                            Some("exit") => exit(3),
                            _ => {}
                        }
                        let model = |value: &str, full: &str| {
                            json!({"value": value, "resolvedModel": full, "displayName": value,
                                "supportedEffortLevels": ["low", "high"],
                                "supportsAutoMode": has_auto(&value.into())})
                        };
                        success(
                            id,
                            &json!({"claude_code_version": version,
                                "current_permission_mode": settings["mode"],
                                "commands": [{"name": "greet", "description": "Says hello",
                                    "argumentHint": ""},
                                    {"name": "bare", "description": "", "argumentHint": ""}],
                                "models": [model("fake", "claude-fake"),
                                    model("other", "claude-other")]}),
                        );
                    }
                    "get_settings" => {
                        let applied = json!({"model": settings["model"],
                            "effort": settings["effort"]});
                        let of = |mode| {
                            let mut all = json!({"secret": "s", "permissions":
                                {"defaultMode": mode}});
                            if script["off"] == true {
                                all["permissions"]["disableBypassPermissionsMode"] =
                                    "disable".into();
                            }
                            all
                        };
                        let source = match script["by_project"] == true {
                            true => "projectSettings",
                            false => "userSettings",
                        };
                        let all = of(named);
                        let sources = json!([{"source": source, "settings": all}]);
                        success(
                            id,
                            &json!({"applied": applied, "effective": all, "sources": sources}),
                        );
                    }
                    "set_permission_mode" if request["mode"] == "nope" => {
                        refuse(id, "Cannot set permission mode");
                    }
                    "set_permission_mode" if request["mode"] == BYPASS && script["off"] == true => {
                        refuse(
                            id,
                            "Cannot set permission mode to bypassPermissions because it is \
                             disabled by settings or configuration",
                        );
                    }
                    "set_permission_mode"
                        if request["mode"] == BYPASS && !may_bypass && own_mode != Some(BYPASS) =>
                    {
                        refuse(
                            id,
                            "Cannot set permission mode to bypassPermissions because the session \
                             was not launched with --dangerously-skip-permissions",
                        );
                    }
                    "set_permission_mode"
                        if request["mode"] == "auto" && !has_auto(&settings["model"]) =>
                    {
                        refuse(
                            id,
                            "Cannot set permission mode to auto: auto mode unavailable for this \
                             model",
                        );
                    }
                    "set_permission_mode" => {
                        settings["mode"] = request["mode"].clone();
                        success(id, &json!({"mode": settings["mode"]}));
                    }
                    "set_model" if request["model"] == "gone" => {
                        refuse(id, "There is no such model");
                    }
                    "set_model" => {
                        settings["model"] = request["model"].clone();
                        if settings["mode"] == "auto" && !has_auto(&settings["model"]) {
                            settings["mode"] = "default".into();
                            send(&json!({"type": "system", "subtype": "status",
                                "permissionMode": "default"}));
                        }
                        success(id, &json!({"model": "claude-other"}));
                    }
                    "apply_flag_settings" => {
                        settings["effort"] = request["settings"]["effortLevel"].clone();
                        success(id, &Value::Null);
                    }
                    "mcp_set_servers" => {
                        fake.servers = request["servers"].clone();
                        let names: Vec<_> = fake.servers.as_object().unwrap().keys().collect();
                        success(id, &json!({"added": names, "removed": [], "errors": {}}));
                    }
                    "mcp_status" => {
                        fake.asked += 1;
                        let status = fake.status(&script);
                        success(id, &json!({"mcpServers": status}));
                    }
                    "interrupt" => success(id, &json!({"still_queued": []})),
                    "stop_task" => fake.stop_task(&message),
                    // Without one in the script, as when its model gave none.
                    "generate_session_title" => success(id, &json!({"title": script["title"]})),
                    "get_context_usage" => match &script["context"] {
                        Value::Null => refuse(id, "not supported"),
                        context => success(id, context),
                    },
                    other => panic!("unexpected {other}"),
                }
            }
            Some("user") => {
                let number = fake.state["turns"].as_u64().unwrap();
                fake.state["turns"] = (number + 1).into();
                let number = usize::try_from(number).unwrap();
                fs::write(&state_file, fake.state.to_string()).unwrap();
                let steps = script["turns"][number].as_array().cloned();
                fake.mode = settings["mode"].clone();
                if !message["uuid"].is_null() {
                    became(&message["uuid"], "started");
                    fake.taken.push(message["uuid"].clone());
                }
                let key = script["key"].as_str().unwrap_or("none");
                fake.turn(&steps.expect("a turn in the script"), key);
                fs::write(&state_file, fake.state.to_string()).unwrap();
            }
            // To a request that its step didn't wait for.
            Some("control_response") => {}
            _ => panic!("unexpected {message}"),
        }
    }
}

fn note(folder: &std::path::Path, value: &Value) {
    let path = folder.join("got.jsonl");
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    writeln!(file, "{value}").unwrap();
}

fn send(message: &Value) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "{message}").unwrap();
    out.flush().unwrap();
}

/// What becomes of a message that came with an id.
fn became(uuid: &Value, state: &str) {
    send(&json!({"type": "command_lifecycle", "command_uuid": uuid, "state": state}));
}

fn success(id: &Value, response: &Value) {
    send(&json!({
        "type": "control_response",
        "response": {"subtype": "success", "request_id": id, "response": response},
    }));
}

fn refuse(id: &Value, why: &str) {
    send(&json!({
        "type": "control_response",
        "response": {"subtype": "error", "request_id": id, "error": why},
    }));
}

/// Older models have no such mode: Haiku 4.5 and Sonnet 4.5, and `other`, which is like them. The
/// one that `haiku` stands for has it.
fn has_auto(model: &Value) -> bool {
    let model = model.as_str().unwrap_or_default();
    let older = [
        "other",
        "claude-other",
        "claude-haiku-4-5",
        "claude-sonnet-4-5",
    ];
    !older.iter().any(|one| model.starts_with(one))
}

impl Fake {
    fn read(&self) -> Option<Value> {
        self.lines.recv().ok()
    }

    fn event(&self, event: &Value) {
        send(&json!({
            "type": "stream_event", "event": event, "session_id": self.session,
            "parent_tool_use_id": null,
        }));
    }

    fn message(&mut self, content: &Value) -> Value {
        self.messages += 1;
        json!({
            "type": "assistant", "session_id": self.session, "parent_tool_use_id": null,
            "message": {
                "model": "claude-fake", "id": format!("msg_{}", self.messages), "role": "assistant",
                "content": [content], "usage": {"input_tokens": 2, "output_tokens": 1},
            },
        })
    }

    fn start_message(&self) {
        let id = format!("msg_{}", self.messages + 1);
        let usage = json!({"input_tokens": 2, "cache_read_input_tokens": 100,
            "cache_creation_input_tokens": 10, "output_tokens": 1});
        self.event(&json!({"type": "message_start",
            "message": {"id": id, "model": "claude-fake", "usage": usage}}));
    }

    fn say(&mut self, text: &str) {
        self.start_message();
        let middle = text.len() / 2;
        for part in [&text[..middle], &text[middle..]] {
            let delta = json!({"type": "text_delta", "text": part});
            self.event(&json!({"type": "content_block_delta", "index": 0, "delta": delta}));
        }
        let whole = self.message(&json!({"type": "text", "text": text}));
        send(&whole);
    }

    fn turn(&mut self, steps: &[Value], key: &str) {
        send(&json!({
            "type": "system", "subtype": "init", "session_id": self.session,
            "claude_code_version": "2.1.358", "permissionMode": self.mode, "apiKeySource": key,
            "cwd": env::current_dir().unwrap(),
        }));
        self.interrupted = false;
        let mut failed = None;
        let mut ended = false;
        for step in steps {
            let (kind, value) = step
                .as_object()
                .and_then(|step| step.iter().next())
                .unwrap();
            let text = value.as_str().unwrap_or_default();
            match kind.as_str() {
                "say" => self.say(text),
                // What a tool of its own would write in its folder.
                "write" => fs::write("answer", text).unwrap(),
                "run" => assert!(
                    Command::new("sh")
                        .args(["-c", text])
                        .status()
                        .unwrap()
                        .success()
                ),
                // A request for a yes. It waits for the answer, unless the step says not to.
                "ask" => {
                    let mut request = value.clone();
                    let fields = request.as_object_mut().unwrap();
                    let id = fields.remove("id").unwrap();
                    let waits = fields.remove("waits") != Some(false.into());
                    if let Some(tool) = fields.get("tool_name").and_then(Value::as_str) {
                        let tool = tool.replace("{server}", &self.server());
                        fields.insert("tool_name".into(), tool.into());
                    }
                    fields.insert("subtype".into(), "can_use_tool".into());
                    send(&json!({"type": "control_request", "request_id": id, "request": request}));
                    if waits {
                        loop {
                            let message = self.read().expect("an answer");
                            self.control(&message);
                            if message["response"]["request_id"] == id {
                                break;
                            }
                        }
                    }
                }
                // A call of one of Flab's operations, with the request that comes before it.
                // With `waits_for`, it waits for that file in between.
                "flab" => self.flab(
                    value["name"].as_str().unwrap(),
                    &value["arguments"],
                    value["waits_for"].as_str(),
                ),
                // Something that it started, which goes on writing to its output after it ends.
                "grandchild" => {
                    let mut child = Command::new("sh")
                        .args(["-c", "for i in $(seq 600); do echo '{}'; sleep 0.05; done"])
                        .spawn()
                        .unwrap();
                    // Waited for, but the script doesn't stop for it.
                    thread::spawn(move || child.wait());
                }
                "raw" => println!("{text}"),
                "send" => send(value),
                "tool" => {
                    self.start_message();
                    let mut call = value.clone();
                    call["type"] = "tool_use".into();
                    let message = self.message(&call);
                    send(&message);
                }
                "done" => {
                    let mut block = value.clone();
                    let extra = block.as_object_mut().unwrap().remove("with");
                    block["type"] = "tool_result".into();
                    send(&json!({
                        "type": "user", "session_id": self.session, "parent_tool_use_id": null,
                        "message": {"role": "user", "content": [block]},
                        "tool_use_result": extra,
                    }));
                }
                "long" => println!("{}{}", text, "x".repeat(17 << 20)),
                "cut" => {
                    print!("{text}");
                    std::io::stdout().flush().unwrap();
                    exit(1);
                }
                "exit" => exit(i32::try_from(value.as_i64().unwrap()).unwrap()),
                "error" => failed = Some(text.to_owned()),
                "until_interrupted" => {
                    while !self.interrupted {
                        let message = self.read().expect("an interrupt");
                        self.control(&message);
                    }
                }
                // Reads on until it was asked to stop so many tasks, of all turns.
                "until_stopped" => {
                    while self.stopped < value.as_u64().unwrap() {
                        let message = self.read().expect("a task to stop");
                        self.control(&message);
                    }
                }
                // Reads on until so many messages wait for the model, and gives it all that do.
                "until_queued" => {
                    while self.queued.len() < usize::try_from(value.as_u64().unwrap()).unwrap() {
                        let message = self.read().expect("a message");
                        self.control(&message);
                    }
                }
                "take" => {
                    for message in std::mem::take(&mut self.queued) {
                        became(&message["uuid"], "started");
                        self.taken.push(message["uuid"].clone());
                    }
                }
                // How Claude Code is doing, and a line that is a message of its own.
                "state" => send(
                    &json!({"type": "system", "subtype": "session_state_changed",
                    "state": value, "session_id": self.session}),
                ),
                // The turn ends here, and the steps after this are what still happens.
                "result" => {
                    self.result(failed.take());
                    ended = true;
                }
                // Waits for an interrupt that comes after the turn.
                "sleep" => thread::sleep(Duration::from_millis(value.as_u64().unwrap())),
                // Waits until a test makes this file, and for a minute at most.
                "until" => {
                    for _ in 0..3000 {
                        if fs::exists(text).unwrap() {
                            break;
                        }
                        thread::sleep(Duration::from_millis(20));
                    }
                }
                _ => panic!("unknown step {kind}"),
            }
        }
        if !ended {
            self.result(failed);
        }
    }

    /// The name of Flab's server.
    fn server(&self) -> String {
        let mut names = self.servers.as_object().into_iter().flatten();
        let ours = names.find(|(name, _)| name.starts_with("flab_"));
        ours.map(|(name, _)| name.clone()).unwrap_or_default()
    }

    /// Flab's server is started when it counts as connected. `connects` in the script says after how
    /// many questions, or that it stays `pending` or `failed`.
    fn status(&self, script: &Value) -> Vec<Value> {
        let names = self.servers.as_object().into_iter().flatten();
        let all = names.map(|(name, server)| {
            let after = script["connects"].as_u64().unwrap_or(1);
            let status = match script["connects"].as_str() {
                Some(status) => status,
                None if self.asked < after => "pending",
                None => "connected",
            };
            let mut about = json!({"name": name, "status": status,
                "scope": script["scope"].as_str().unwrap_or("dynamic")});
            if status == "connected" {
                let listed = ask_server(server, "tools/list", json!({}));
                let tools = listed["result"]["tools"].as_array().unwrap().iter();
                let mut tools: Vec<_> = tools
                    .map(|tool| {
                        let reads = &tool["annotations"]["readOnlyHint"];
                        json!({"name": tool["name"], "annotations": {"readOnly": reads}})
                    })
                    .collect();
                tools.push(json!({"name": "delete", "annotations": {}}));
                about["tools"] = tools.into();
            }
            about
        });
        all.collect()
    }

    fn flab(&mut self, name: &str, arguments: &Value, waits_for: Option<&str>) {
        let server = self.server();
        let tool = format!("mcp__{server}__{name}");
        send(&json!({
            "type": "control_request", "request_id": "flab",
            "request": {"subtype": "can_use_tool", "tool_name": tool, "tool_use_id": "use-flab",
                "input": arguments},
        }));
        let answer = loop {
            let message = self.read().expect("an answer");
            if message["response"]["request_id"] == "flab" {
                break message;
            }
        };
        let answer = &answer["response"]["response"];
        if answer["behavior"] != "allow" {
            return self.say(&format!(
                "Refused: {}\n",
                answer["message"].as_str().unwrap()
            ));
        }
        if let Some(name) = waits_for {
            let folder = PathBuf::from(env::var_os("FAKE_CLAUDE").unwrap());
            fs::write(folder.join(format!("{name}.asked")), "").unwrap();
            for _ in 0..3000 {
                if folder.join(name).exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        let call = json!({"name": name, "arguments": arguments});
        let result = ask_server(&self.servers[&server], "tools/call", call);
        let text = result["result"]["content"][0]["text"].as_str();
        let text = text.map_or_else(|| result.to_string(), str::to_owned);
        self.say(&text);
    }

    /// Stops a task as Claude Code does: it says that it did, and `stop` in the script says that it
    /// answers nothing (`ignored`) or no (`refused`).
    fn stop_task(&mut self, message: &Value) {
        let (id, request) = (&message["request_id"], &message["request"]);
        match self.stops.as_deref() {
            Some("ignored") => {}
            Some("refused") => refuse(id, "not this one"),
            _ => {
                send(&json!({"type": "system", "subtype": "task_notification",
                    "task_id": request["task_id"], "status": "stopped"}));
                success(id, &json!({}));
            }
        }
        self.stopped += 1;
    }

    /// An interrupt, a message while the turn runs, or the answer to a request.
    fn control(&mut self, message: &Value) {
        if message["type"] == "user" {
            became(&message["uuid"], "queued");
            self.queued.push(message.clone());
        } else if message["request"]["subtype"] == "stop_task" {
            self.stop_task(message);
        } else if message["request"]["subtype"] == "interrupt" {
            if message["request"]["cancel_queued"] == true {
                for one in self.queued.drain(..) {
                    became(&one["uuid"], "cancelled");
                }
            }
            let still: Vec<_> = self.queued.iter().map(|one| &one["uuid"]).collect();
            success(&message["request_id"], &json!({"still_queued": still}));
            self.interrupted = true;
        }
    }

    fn result(&mut self, failed: Option<String>) {
        // An interrupted turn says that it used nothing, but the totals have it.
        let turn = [2, 5, 100, 10];
        let mut tokens = [0; 4];
        for (at, sum) in tokens.iter_mut().enumerate() {
            *sum = self.state["tokens"][at].as_u64().unwrap() + turn[at];
        }
        let cost = self.state["cost"].as_f64().unwrap() + 0.25;
        self.state["tokens"] = json!(tokens);
        self.state["cost"] = json!(cost);
        let used = if self.interrupted { [0; 4] } else { turn };
        let mut result = json!({
            "type": "result", "subtype": "success", "is_error": false, "stop_reason": "end_turn",
            "terminal_reason": "completed", "session_id": self.session, "total_cost_usd": cost,
            "usage": {"input_tokens": used[0], "output_tokens": used[1],
                "cache_read_input_tokens": used[2], "cache_creation_input_tokens": used[3]},
            "modelUsage": {"claude-fake": {"inputTokens": tokens[0], "outputTokens": tokens[1],
                "cacheReadInputTokens": tokens[2], "cacheCreationInputTokens": tokens[3],
                "contextWindow": 200_000}},
        });
        if self.interrupted {
            result["subtype"] = "error_during_execution".into();
            result["is_error"] = true.into();
            result["terminal_reason"] = "aborted_streaming".into();
        }
        if let Some(why) = failed {
            result["is_error"] = true.into();
            result["result"] = why.into();
        }
        send(&result);
        for uuid in self.taken.drain(..) {
            became(&uuid, "completed");
        }
    }
}

/// Speaks MCP 2026-07-28, which has no handshake.
fn ask_server(server: &Value, method: &str, mut params: Value) -> Value {
    let args: Vec<String> = serde_json::from_value(server["args"].clone()).unwrap();
    let env: std::collections::BTreeMap<String, String> =
        serde_json::from_value(server["env"].clone()).unwrap();
    let mut command = Command::new(server["command"].as_str().unwrap());
    command.args(args).envs(env);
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
    BufReader::new(process.stdout.take().unwrap())
        .read_line(&mut answer)
        .unwrap();
    // It ends by itself then.
    drop(stdin);
    process.wait().unwrap();
    serde_json::from_str(&answer).unwrap()
}

/// Notes `SIGTERM`, and ends on it unless it is to be ignored.
fn on_term(folder: PathBuf, ignored: bool) {
    let (ready, wait) = channel();
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            use tokio::signal::unix::{SignalKind, signal};
            let mut term = signal(SignalKind::terminate()).unwrap();
            ready.send(()).unwrap();
            loop {
                term.recv().await;
                note(&folder, &json!({"signal": "SIGTERM"}));
                if !ignored {
                    exit(143);
                }
            }
        });
    });
    wait.recv().unwrap();
}
