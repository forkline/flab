//! The mode of a conversation: what is recorded, and what is set again.

use std::fs;

use flab_runner::Mode;
use flab_runner::talk::{ShownMode, What};
use serde_json::{Value, json};

use crate::bench::{Chat, say, wait_until};

/// The mode changes without Flab, as when plan mode is left.
fn switches_to(mode: &str) -> Value {
    let status = json!({"type": "system", "subtype": "status", "permissionMode": mode});
    json!({"raw": status.to_string()})
}

/// What Flab says of plan mode, which isn't about how much it asks.
const PLANS: &str = "Looks around and writes a plan, which you allow before it begins";

fn mode(mode: &str, name: &str, asks: Option<&str>) -> Mode {
    Mode {
        mode: mode.into(),
        name: Some(name.into()),
        description: (mode == "plan").then(|| PLANS.to_owned()),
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

/// The next process begins in plan mode, as Claude Code does after a turn in it, whatever the
/// settings say. It still takes the mode of the settings.
fn goes_on_in_plan_mode(script: &mut Value) {
    script["own_mode"] = "bypassPermissions".into();
    script["mode"] = "plan".into();
}

#[test]
fn a_mode_that_never_asks_is_set_again_as_any_other() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    let never = mode("bypassPermissions", "Asks nothing", Some("never"));
    assert_eq!(chat.look().mode.as_ref(), Some(&never));

    goes_on_in_plan_mode(&mut script);
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.say("Second");
    chat.work();
    assert_eq!(set_in_claude(&chat), ["bypassPermissions"]);
    assert_eq!(chat.look().mode, Some(never));
}

#[test]
fn a_mode_that_never_asks_is_only_offered_where_claude_code_takes_it() {
    let offers = |chat: &Chat| {
        let modes = chat.look().opened.unwrap().modes;
        modes.iter().any(|one| one.mode == "bypassPermissions")
    };
    let turns = json!([say("One."), say("Two."), say("Three.")]);
    let chat = Chat::new(&json!({"mode": "bypassPermissions", "turns": turns}));
    chat.say("First");
    chat.work();
    assert!(offers(&chat));
    // It can be left, and chosen again.
    for (mode, text) in [("plan", "Second"), ("bypassPermissions", "Third")] {
        chat.choose_mode(mode);
        chat.say(text);
        chat.work();
        assert_eq!(chat.look().mode.unwrap().mode, mode);
        assert!(offers(&chat), "{mode}");
    }

    let chat = Chat::new(&json!({"turns": turns}));
    chat.say("First");
    chat.work();
    assert!(!offers(&chat));
    // Chosen anyway, as from a list that the page still had.
    chat.choose_mode("bypassPermissions");
    chat.say("Second");
    chat.work();
    let look = chat.look();
    assert_eq!(look.mode.unwrap().mode, "default");
    let held = look.held.expect("the message waits");
    assert_eq!(
        held,
        "the engine doesn't take the mode “bypassPermissions” (Claude Code asks nothing only in a \
         session that began that way, by your own Claude Code settings)"
    );
    assert_eq!(chat.events_of("message.sending").len(), 1);
    chat.choose_mode("plan");
    chat.work();
    assert_eq!(chat.look().held, None);
    assert_eq!(set_in_claude(&chat), ["plan"]);
}

#[test]
fn a_mode_that_is_refused_after_a_restart_is_not_offered_any_more() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.choose_mode("plan");
    chat.say("First");
    chat.work();
    change(&chat, &mut script, "mode", "default");
    chat.choose_mode("bypassPermissions");
    chat.say("Second");
    chat.work();
    let (mode, held) = now(&chat);
    assert_eq!(mode, "plan");
    assert!(held.expect("the message waits").contains("doesn't take"));
    let offered = chat.look().opened.unwrap().modes;
    assert!(
        !offered.iter().any(|one| one.mode == "bypassPermissions"),
        "{offered:?}"
    );
}

#[test]
fn a_mode_that_never_asks_holds_the_message_if_the_settings_changed_since() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    script["mode"] = "default".into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.say("Second");
    chat.work();
    let look = chat.look();
    assert_eq!(look.mode.unwrap().mode, "bypassPermissions");
    let held = look.held.expect("the message waits");
    assert!(
        held.contains("doesn't go back to the mode “Asks nothing” (Claude Code asks nothing only"),
        "{held}"
    );
    // The page offers what can be chosen now.
    let offered = look.opened.unwrap().modes;
    let offered: Vec<_> = offered.iter().map(|one| one.mode.as_str()).collect();
    assert_eq!(
        offered,
        ["default", "acceptEdits", "plan", "auto", "dontAsk"]
    );
    assert_eq!(chat.events_of("message.sending").len(), 1);
}

#[test]
fn a_model_without_auto_ends_that_mode_and_shows_it() {
    let chat = Chat::new(&json!({"mode": "auto", "turns": [say("One."), say("Two.")]}));
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().mode.unwrap().mode, "auto");
    let model = Some("other".to_owned());
    chat.say_it(What::Model { model });
    chat.say("Second");
    chat.work();
    let look = chat.look();
    assert_eq!(look.mode.unwrap().mode, "default");
    let offered = look.opened.unwrap().modes;
    assert!(!offered.iter().any(|one| one.mode == "auto"), "{offered:?}");

    // A session that begins with such a model.
    let chat = Chat::new(&json!({"model": "claude-other", "turns": []}));
    chat.choose_mode("auto");
    chat.say("First");
    chat.work();
    let held = chat.look().held.expect("the message waits");
    assert!(
        held.contains("doesn't have this mode with the model"),
        "{held}"
    );
}

/// What the chat's `claude` begins with from now on.
fn change(chat: &Chat, script: &mut Value, key: &str, value: &str) {
    script[key] = value.into();
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
}

fn now(chat: &Chat) -> (String, Option<String>) {
    let look = chat.look();
    (look.mode.unwrap().mode, look.held)
}

#[test]
fn a_mode_that_only_the_chosen_model_has_can_be_chosen_with_it() {
    let chat = Chat::new(&json!({"model": "claude-other", "turns": [say("One.")]}));
    chat.choose_model("fake");
    chat.choose_mode("auto");
    chat.say("First");
    chat.work();
    assert_eq!(now(&chat), ("auto".to_owned(), None));
    assert_eq!(chat.look().model.as_deref(), Some("fake"));
    assert_eq!(chat.words(), "One.");
}

#[test]
fn a_mode_that_only_the_chosen_model_has_comes_back_after_a_restart() {
    let mut script = json!({"turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.choose_model("fake");
    chat.choose_mode("auto");
    chat.say("First");
    chat.work();
    assert_eq!(now(&chat), ("auto".to_owned(), None));

    // The model of the settings doesn't have it.
    change(&chat, &mut script, "model", "claude-other");
    chat.say("Second");
    chat.work();
    assert_eq!(now(&chat), ("auto".to_owned(), None));
    assert_eq!(chat.words(), "One.Two.");
    assert_eq!(set_in_claude(&chat), ["auto", "auto"]);
    let models = chat.events_of("model.set").into_iter();
    let models: Vec<Value> = models.map(|one| one["model"].clone()).collect();
    assert_eq!(models, ["fake", "fake"], "each start says it once");
}

#[test]
fn a_mode_that_no_model_of_the_conversation_has_holds_the_message_after_a_restart() {
    let mut script = json!({"mode": "auto", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.say("First");
    chat.work();
    change(&chat, &mut script, "model", "claude-other");
    change(&chat, &mut script, "mode", "default");
    chat.say("Second");
    chat.work();
    let (mode, held) = now(&chat);
    assert_eq!(mode, "auto");
    let held = held.expect("the message waits");
    assert!(
        held.contains("doesn't go back to the mode “Auto”"),
        "{held}"
    );
    assert_eq!(chat.words(), "One.");

    // A model that has it is enough.
    chat.choose_model("fake");
    chat.work();
    assert_eq!(now(&chat), ("auto".to_owned(), None));
    assert_eq!(chat.words(), "One.Two.");
}

#[test]
fn a_mode_that_cannot_be_set_again_is_kept_if_the_model_changes_the_one_of_the_engine() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One."), say("Two.")]});
    let chat = Chat::new(&script);
    chat.choose_model("other");
    chat.say("First");
    chat.work();
    // This one ends for the chosen model, and Claude goes on in `default`.
    change(&chat, &mut script, "mode", "auto");
    for text in ["Second", "Third"] {
        chat.say(text);
        chat.work();
        let (mode, held) = now(&chat);
        assert_eq!(mode, "bypassPermissions", "{text}");
        assert!(held.expect("the message waits").contains("doesn't go back"));
        assert_eq!(chat.words(), "One.");
    }
}

#[test]
fn a_mode_and_a_model_that_do_not_go_together_hold_the_message() {
    let chat = Chat::new(&json!({"turns": [say("One.")]}));
    chat.choose_mode("auto");
    chat.choose_model("other");
    chat.say("First");
    chat.work();
    let (mode, held) = now(&chat);
    assert_eq!(mode, "default");
    let held = held.expect("the message waits");
    assert!(
        held.contains("doesn't take the mode “auto” (Claude Code doesn't have this mode with"),
        "{held}"
    );
    assert_eq!(chat.words(), "");
    // It is still chosen, so nothing goes out without it.
    assert_eq!(chat.look().chosen_mode.as_deref(), Some("auto"));
    chat.choose_mode("plan");
    chat.work();
    assert_eq!(now(&chat), ("plan".to_owned(), None));
    assert_eq!(chat.words(), "One.");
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
    let mut script = json!({"turns": [say("One."), say("Two.")]});
    goes_on_in_plan_mode(&mut script);
    let chat = Chat::new(&script);
    chat.choose_mode("bypassPermissions");
    chat.say("First");
    chat.work();
    chat.say("Second");
    chat.work();
    // The second process begins in plan mode too.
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
    // The second is the list of the session that didn't take it.
    assert_eq!(recorded, ["nope", "nope", "plan"]);
}

#[test]
fn a_mode_that_claude_left_by_itself_is_set_when_a_person_chooses_it_again() {
    // As when a plan is approved: Claude goes on in a mode that asks less.
    let mut script = json!({"turns": []});
    let chat = Chat::new(&script);
    let go = chat.path("go");
    script["turns"] = json!([
        [switches_to("acceptEdits"), {"until": go}, {"say": "One."}],
        say("Two."),
    ]);
    fs::write(chat.path("script.json"), script.to_string()).unwrap();
    chat.choose_mode("plan");
    chat.say("First");
    let mut runner = chat.runner("0.1");
    let is_left = || {
        let mode = chat.look().mode;
        mode.is_some_and(|one| one.mode == "acceptEdits")
    };
    wait_until("plan mode to be left", is_left);
    // It waits when the first turn ends, so the process isn't without use in between.
    chat.choose_mode("plan");
    chat.say("Second");
    fs::write(go, "").unwrap();
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.words(), "One.Two.");
    assert_eq!(chat.starts().len(), 1, "it has to be the same process");
    assert_eq!(set_in_claude(&chat), ["plan", "plan"]);
    assert_eq!(now(&chat), ("plan".to_owned(), None));
}

/// The field said that it asks before changes.
fn said_that_it_asks() -> ShownMode {
    ShownMode::Mode {
        mode: "default".into(),
        asks: Some("changes".into()),
        words: "Asks before changes".into(),
    }
}

#[test]
fn a_first_message_waits_for_a_mode_that_nobody_could_say_before() {
    let goes = |mode: &str| {
        let chat = Chat::new(&json!({"mode": mode, "turns": [say("One.")]}));
        let chat = chat.shown(ShownMode::Unknown {});
        chat.say("First");
        chat.work();
        let (now, held) = now(&chat);
        assert_eq!(now, mode);
        assert_eq!(chat.words().is_empty(), held.is_some(), "{mode}: {held:?}");
        assert_eq!(chat.events_of("message.sending").is_empty(), held.is_some());
        held.is_none()
    };
    assert!(goes("default"));
    // Of the last three, Claude Code's adapter doesn't say how much they ask.
    for mode in ["bypassPermissions", "acceptEdits", "auto", "plan", "nope"] {
        assert!(!goes(mode), "{mode}");
    }
}

#[test]
fn only_a_chosen_mode_sends_what_waits_for_another_mode_than_the_field_said() {
    let turns = json!([say("One."), say("Two."), say("Three.")]);
    let mut script = json!({"mode": "bypassPermissions", "turns": turns});
    let chat = Chat::new(&script).shown(said_that_it_asks());
    let is_held = |words: &str| {
        let held = chat.look().held.expect("the message waits");
        assert!(held.contains(words), "{held}");
        assert!(chat.events_of("message.sending").is_empty());
    };
    chat.say("First");
    chat.work();
    is_held("began in the mode “Asks nothing”, and the field said “Asks before changes”");
    // Neither another message nor another start of the engine is a choice.
    chat.say("Second");
    chat.work();
    is_held("began in the mode “Asks nothing”");
    chat.choose_model("other");
    chat.work();
    is_held("began in the mode “Asks nothing”");
    // Nobody chose that mode, so Flab doesn't set it, and what the settings say by now counts.
    change(&chat, &mut script, "mode", "acceptEdits");
    chat.say("Third");
    chat.work();
    is_held(
        "began in the mode “Accept edits”, which changes files without asking, and the field said \
         “Asks before changes”",
    );
    assert!(set_in_claude(&chat).is_empty());

    chat.choose_mode("acceptEdits");
    chat.work();
    assert_eq!(now(&chat), ("acceptEdits".to_owned(), None));
    assert_eq!(chat.events_of("message.sending").len(), 3);
}

#[test]
fn a_mode_in_which_nothing_was_sent_and_that_nobody_chose_is_not_set_again() {
    let mut script = json!({"mode": "bypassPermissions", "turns": [say("One.")]});
    let chat = Chat::new(&script).shown(said_that_it_asks());
    chat.say("First");
    chat.work();
    assert_eq!(chat.look().mode.unwrap().mode, "bypassPermissions");
    // By now the engine begins as the field said.
    change(&chat, &mut script, "mode", "default");
    chat.choose_model("other");
    chat.work();
    assert_eq!(now(&chat), ("default".to_owned(), None));
    assert!(set_in_claude(&chat).is_empty());
    assert_eq!(chat.words(), "One.");
}

#[test]
fn what_the_field_said_counts_only_for_the_first_message() {
    let turns = [
        json!([switches_to("acceptEdits"), {"say": "One."}]),
        say("Two."),
    ];
    let chat = Chat::new(&json!({"turns": turns})).shown(said_that_it_asks());
    chat.say("First");
    chat.work();
    chat.say("Second");
    chat.work();
    assert_eq!(now(&chat), ("acceptEdits".to_owned(), None));
    assert_eq!(chat.words(), "One.Two.");
}
