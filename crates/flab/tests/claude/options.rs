//! Mode, model and effort.

use std::fs;
use std::io::{BufRead, BufReader, Lines, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

use crate::bench::{Chat, say, wait_until};

/// A client of the adapter that writes ACP by hand, for what a conversation can't do yet.
pub struct Client {
    pub chat: Chat,
    child: Child,
    input: Option<ChildStdin>,
    output: Lines<BufReader<ChildStdout>>,
    sent: u64,
}

impl Client {
    pub fn new(script: &Value) -> Self {
        let chat = Chat::new(script);
        let mut command = Command::new(env!("CARGO_BIN_EXE_flab"));
        command
            .args(["claude-acp", "--claude"])
            .arg(&chat.claude)
            .env("HOME", chat.path("home"))
            .env("FAKE_CLAUDE", chat.path(""))
            .env_remove("FLAB_RUN_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(chat.path("adapter.log")).unwrap());
        let mut child = command.spawn().unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap()).lines();
        Self {
            chat,
            child,
            input,
            output,
            sent: 0,
        }
    }

    pub fn send(&mut self, method: &str, params: &Value) {
        self.sent += 1;
        let message =
            json!({"jsonrpc": "2.0", "id": self.sent, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{message}").unwrap();
    }

    /// Returns the answer, and leaves out what comes before it.
    pub fn ask(&mut self, method: &str, params: &Value) -> Value {
        self.send(method, params);
        loop {
            let line = self.output.next().expect("an answer").unwrap();
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["id"] == self.sent {
                return message;
            }
        }
    }

    /// Closes the connection and returns what it wrote to stderr.
    pub fn end(mut self) -> (Chat, String) {
        self.input.take();
        assert!(self.child.wait().unwrap().success());
        let log = fs::read_to_string(self.chat.path("adapter.log")).unwrap();
        (self.chat, log)
    }
}

fn option<'a>(answer: &'a Value, id: &str) -> &'a Value {
    let options = answer["result"]["configOptions"].as_array().unwrap();
    options.iter().find(|option| option["id"] == id).unwrap()
}

#[test]
fn mode_model_and_effort_are_offered_and_set_in_claude() {
    let mut client = Client::new(&json!({"turns": []}));
    client.ask("initialize", &json!({}));
    let folder = client.chat.path("home");
    let opened = client.ask("session/new", &json!({"cwd": folder, "mcpServers": []}));
    let session = opened["result"]["sessionId"].clone();
    assert_eq!(option(&opened, "mode")["currentValue"], "default");
    // It says `claude-fake`, which is the one that it lists as `fake`.
    assert_eq!(option(&opened, "model")["currentValue"], "fake");
    let offered = option(&opened, "model")["options"].as_array().unwrap();
    assert_eq!(offered.len(), 2, "{offered:?}");
    // ACP has the levels of the current model only, so the adapter says those of each.
    assert_eq!(offered[1]["_meta"]["flab/efforts"], json!(["low", "high"]));
    assert_eq!(option(&opened, "effort")["currentValue"], "high");
    let mut set = |name: &str, value: &str| {
        let params = json!({"sessionId": session, "configId": name, "value": value});
        client.ask("session/set_config_option", &params)
    };
    for (name, value) in [
        ("mode", "acceptEdits"),
        ("model", "other"),
        ("effort", "low"),
    ] {
        assert_eq!(option(&set(name, value), name)["currentValue"], value);
    }
    // The last one is `other`, which has no such mode.
    for (mode, why) in [
        ("nope", "Cannot set permission mode"),
        (
            "bypassPermissions",
            "Cannot set permission mode to bypassPermissions because the session was not launched \
             with --dangerously-skip-permissions",
        ),
        (
            "auto",
            "Cannot set permission mode to auto: auto mode unavailable for this model",
        ),
    ] {
        assert_eq!(set("mode", mode)["error"]["message"], why);
    }
    let (chat, log) = client.end();
    assert!(!log.contains("warning"), "{log}");
    let told: Vec<_> = chat.got();
    let told = told.iter().map(|one| one["in"]["request"].clone());
    let told: Vec<_> = told
        .filter(|request| request["subtype"] != Value::Null)
        .collect();
    assert_eq!(
        told[2..5],
        [
            json!({"subtype": "set_permission_mode", "mode": "acceptEdits"}),
            json!({"subtype": "set_model", "model": "other"}),
            json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": "low"}}),
        ]
    );
}

#[test]
fn a_mode_that_asks_nothing_is_said_before_the_first_message() {
    let chat = Chat::new(&json!({"mode": "bypassPermissions", "turns": [say("Hello.")]}));
    chat.say("First");
    chat.work();
    assert!(chat.log().contains("the mode is bypassPermissions"));
}

#[test]
fn the_record_has_the_model_that_was_asked_for_and_the_one_that_answered() {
    let chat = Chat::with_model(&json!({"turns": [say("Hello.")]}), Some("other"));
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().model.as_deref(), Some("other"));
    let updates = chat.updates("config_option_update");
    assert_eq!(
        updates.last().unwrap()["_meta"]["flab/answeredBy"],
        "claude-fake",
        "{updates:?}"
    );
}

#[test]
fn a_client_that_only_closes_the_connection_interrupts_the_turn_first() {
    let mut client = Client::new(&json!({"turns": [[{"until_interrupted": true}]]}));
    client.ask("initialize", &json!({}));
    let folder = client.chat.path("home");
    let opened = client.ask("session/new", &json!({"cwd": folder, "mcpServers": []}));
    let session = opened["result"]["sessionId"].clone();
    client.send(
        "session/prompt",
        &json!({"sessionId": session, "prompt": []}),
    );
    wait_until("the message", || {
        client
            .chat
            .got()
            .iter()
            .any(|one| one["in"]["type"] == "user")
    });
    let (chat, _) = client.end();
    let interrupted = |one: &Value| one["in"]["request"]["subtype"] == "interrupt";
    assert!(chat.got().iter().any(interrupted));
}
