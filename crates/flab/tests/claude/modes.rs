//! The mode of a conversation: what is recorded, and what is set again.

use std::fs;

use flab_runner::Mode;
use serde_json::{Value, json};

use crate::bench::{Chat, say};

/// The mode changes without Flab, as when plan mode is left.
fn switches_to(mode: &str) -> Value {
    let status = json!({"type": "system", "subtype": "status", "permissionMode": mode});
    json!({"raw": status.to_string()})
}

fn mode(mode: &str, name: &str, asks: Option<&str>) -> Mode {
    Mode {
        mode: mode.into(),
        name: Some(name.into()),
        asks: asks.map(str::to_owned),
        paid: false,
    }
}

/// What `claude` was told to change the mode to, over all its processes.
fn set_in_claude(chat: &Chat) -> Vec<Value> {
    let got = chat.got().into_iter();
    got.filter(|one| one["in"]["request"]["subtype"] == "set_permission_mode")
        .map(|one| one["in"]["request"]["mode"].clone())
        .collect()
}

#[test]
fn the_mode_is_recorded_before_the_first_message_and_set_again_after_a_resume() {
    let chat = Chat::new(&json!({"turns": [[switches_to("acceptEdits")], [say("Two.")]]}));
    chat.say("First");
    chat.work();
    let kinds: Vec<Value> = chat
        .events()
        .iter()
        .map(|one| one["type"].clone())
        .collect();
    let at = |kind: &str| kinds.iter().position(|one| one == kind).unwrap();
    assert!(at("mode.set") < at("message.sending"));
    assert_eq!(chat.events_of("mode.set")[0]["mode"], "default");
    let files = mode("acceptEdits", "Accept edits", Some("files"));
    assert_eq!(chat.look().mode, Some(files.clone()));
    assert!(set_in_claude(&chat).is_empty());

    // The new process starts in the mode of the settings.
    chat.say("Second");
    chat.work();
    assert_eq!(set_in_claude(&chat), ["acceptEdits"]);
    assert_eq!(chat.look().mode, Some(files));
}

#[test]
fn a_mode_that_never_asks_is_not_set_again_once_the_settings_dropped_it() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [[say("One.")], [say("Two.")]]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    let never = mode("bypassPermissions", "Warning: asks nothing", Some("never"));
    assert_eq!(chat.look().mode, Some(never));

    script["mode"] = "default".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.say("Second");
    chat.work();
    assert!(set_in_claude(&chat).is_empty());
    assert_eq!(
        chat.look().mode,
        Some(mode("default", "Ask", Some("changes")))
    );
}

#[test]
fn an_api_key_is_said_to_be_paid_by_use() {
    let chat = Chat::new(&json!({"key": "ANTHROPIC_API_KEY", "turns": [[say("One.")]]}));
    chat.say("First");
    chat.work();
    assert!(chat.look().mode.unwrap().paid);
}
