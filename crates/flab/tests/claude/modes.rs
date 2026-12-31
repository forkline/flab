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
    let chat = Chat::new(&json!({"turns": [[switches_to("acceptEdits")], say("Two.")]}));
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
fn a_mode_that_never_asks_is_set_again_as_any_other() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    let never = mode("bypassPermissions", "Asks nothing", Some("never"));
    assert_eq!(chat.look().mode.as_ref(), Some(&never));

    script["mode"] = "default".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.say("Second");
    chat.work();
    assert_eq!(set_in_claude(&chat), ["bypassPermissions"]);
    assert_eq!(chat.look().mode, Some(never));
}

#[test]
fn an_api_key_is_said_to_be_paid_by_use() {
    let chat = Chat::new(&json!({"key": "ANTHROPIC_API_KEY", "turns": [say("One.")]}));
    chat.say("First");
    chat.work();
    assert!(chat.look().mode.unwrap().paid);
}

#[test]
fn a_person_chooses_a_mode_from_the_next_message_on() {
    let turns =
        json!({"turns": [say("One."), [switches_to("default"), {"say": "Two."}], say("Three.")]});
    let chat = Chat::new(&turns);
    chat.say("First");
    chat.work();
    let offered = chat.look().opened.unwrap().modes;
    assert!(offered.iter().any(|one| one.mode == "plan"), "{offered:?}");

    chat.choose_mode("plan");
    assert_eq!(chat.look().chosen_mode.as_deref(), Some("plan"));
    chat.say("Second");
    chat.work();
    assert_eq!(set_in_claude(&chat), ["plan"]);
    let look = chat.look();
    assert_eq!(look.chosen_mode, None);
    // Claude left it by itself, and that stays.
    assert_eq!(look.mode.unwrap().mode, "default");
    chat.say("Third");
    chat.work();
    assert_eq!(set_in_claude(&chat), ["plan"]);
}

#[test]
fn a_mode_that_never_asks_stays_if_a_person_chose_it() {
    let chat = Chat::new(&json!({"turns": [say("One."), say("Two.")]}));
    chat.choose_mode("bypassPermissions");
    chat.say("First");
    chat.work();
    chat.say("Second");
    chat.work();
    // The second process begins in the mode of the settings.
    assert_eq!(set_in_claude(&chat), ["bypassPermissions"; 2]);
}

#[test]
fn a_mode_that_the_engine_does_not_have_holds_the_message() {
    let chat = Chat::new(&json!({"turns": [say("One.")]}));
    chat.choose_mode("dance");
    chat.say("First");
    chat.work();
    let held = chat.look().held.unwrap();
    assert!(held.contains("doesn't take the mode “dance”"), "{held}");
    chat.choose_mode("plan");
    chat.work();
    assert_eq!(chat.look().held, None);
    assert_eq!(set_in_claude(&chat), ["plan"]);
}

#[test]
fn a_mode_that_cannot_be_set_again_stays_the_one_of_the_conversation() {
    // The settings have one that can't be chosen, so nothing leads back to it.
    let mut script = json!({"mode": "nope", "turns": [say("One."), say("Two."), say("Three.")]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().mode.unwrap().mode, "nope");

    script["mode"] = "bypassPermissions".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    // Each message tries it again, and none goes out in the mode that is wider.
    for text in ["Second", "Third"] {
        chat.say(text);
        chat.work();
        let look = chat.look();
        assert_eq!(look.mode.unwrap().mode, "nope");
        let held = look.held.expect("the message waits");
        assert!(
            held.contains("doesn't go back to the mode “nope”"),
            "{held}"
        );
        assert_eq!(chat.events_of("message.sending").len(), 1);
    }

    // The person chooses another one, and what waits goes with that.
    chat.choose_mode("plan");
    chat.work();
    let look = chat.look();
    assert_eq!(
        (look.mode.unwrap().mode.as_str(), look.held),
        ("plan", None)
    );
    assert_eq!(set_in_claude(&chat), ["plan"]);
    assert_eq!(chat.words(), "One.Two.Three.");
    let recorded = chat.events_of("mode.set").into_iter();
    let recorded: Vec<Value> = recorded.map(|one| one["mode"].clone()).collect();
    assert_eq!(recorded, ["nope", "plan"]);
}
