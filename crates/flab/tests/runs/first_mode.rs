//! The mode of a conversation before its first message: what Flab knows of it, and what happens if
//! the engine then begins in another one. See `docs/decisions/0057-the-field-is-flabs.md`.

use std::fs;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id};
use crate::models::settled;

/// Modes as an engine offers them that says how much some of them ask, and the one that it begins in.
fn begins_in(current: &str) -> Value {
    json!({"current": current, "choices": [
        {"value": "ask", "name": "Ask", "_meta": {"flab/asks": "changes"}},
        {"value": "free", "name": "Free", "_meta": {"flab/asks": "never"}},
        {"value": "odd", "name": "Odd"},
    ]})
}

/// The same, of one that says nothing about it.
fn silent() -> Value {
    json!({"current": "build", "choices": [
        {"value": "build", "name": "Build"}, {"value": "plan", "name": "Plan"},
    ]})
}

/// An engine of this name, whose modes are in `<name>.modes`, also in the folder that it works in.
fn add(bench: &Bench, name: &str, modes: &Value) {
    let file = bench.path(&format!("{name}.modes"));
    fs::write(&file, modes.to_string()).unwrap();
    let turns = json!(vec![[json!({"say": "ok"})]; 8]);
    let session = bench.path(&format!("{name}.session"));
    let mut command = Bench::engine_command(&session, &turns);
    let file = format!("modes={}", file.display());
    command.as_array_mut().unwrap().push(file.into());
    bench.change_settings(|settings| {
        settings["engines"][name] = command;
        settings["idle_minutes"] = json!(0.005);
    });
}

/// Starts a conversation and waits until its first message was answered or held back.
fn talk(server: &Server, key: &str, more: Value) -> Value {
    let mut new = json!({"text": "Hello", "key": key, "engine": "one"});
    let more = more.as_object().unwrap().clone();
    new.as_object_mut().unwrap().extend(more);
    let conversation = id(&server.post("/api/conversations", &new));
    settled(server, &conversation)
}

fn in_place(place: &str) -> Value {
    json!({"product": "shop", "place": {"type": place}})
}

fn about(server: &Server) -> Value {
    server.get("/api/engines")["about"]["one"]["begins"].clone()
}

fn here(server: &Server) -> Value {
    server.get("/api/products/shop/place")["begins"]["one"].clone()
}

#[test]
fn the_check_of_an_engine_says_in_which_mode_it_begins() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("free"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(about(&server), Value::Null, "nobody has heard it");

    let (status, answer) = page.post("/api/engine-models", None, &json!({"name": "one"}));
    assert_eq!((status, &answer["ok"]), (200, &json!(true)), "{answer}");
    let begins = about(&server);
    let free = json!({"mode": "free", "name": "Free", "asks": "never"});
    assert_eq!(begins["last"]["mode"], free);
    assert_eq!(begins["empty"], begins["last"]);
    let modes = begins["last"]["modes"].as_array().unwrap();
    assert_eq!(modes.len(), 3);
    assert_eq!(modes[2], json!({"mode": "odd", "name": "Odd"}));
    // It worked in none of the repositories.
    assert_eq!(here(&server), Value::Null);
}

#[test]
fn each_place_has_the_mode_in_which_the_engine_last_began_there() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    // Settings of a person for this folder, which a private copy doesn't get.
    bench.write("shop/.gitignore", "one.modes\n");
    bench.commit("shop");
    bench.write("shop/one.modes", &begins_in("free").to_string());
    let server = bench.serve();
    let mode = |begins: &Value| begins["mode"]["mode"].clone();

    talk(&server, "copy", in_place("copy"));
    assert_eq!(mode(&here(&server)["copy"]), "ask");
    assert_eq!(here(&server)["folder"], Value::Null);

    talk(&server, "folder", in_place("folder"));
    assert_eq!(mode(&here(&server)["copy"]), "ask");
    assert_eq!(mode(&here(&server)["folder"]), "free");
    // The latest one, because none was in an empty folder.
    assert_eq!(mode(&about(&server)["last"]), "free");
    assert_eq!(about(&server)["empty"], Value::Null);

    // A mode that somebody chose is not the one of the settings.
    let mut chosen = in_place("copy");
    chosen["mode"] = json!("odd");
    assert_eq!(talk(&server, "chosen", chosen)["mode"]["mode"], "odd");
    assert_eq!(mode(&here(&server)["copy"]), "ask");
    // And neither is that of a conversation that goes on.
    let empty = json!({"place": {"type": "empty"}, "mode": "odd"});
    let conversation = id(&talk(&server, "empty", empty));
    let path = format!("/api/conversations/{conversation}");
    crate::bench::wait_until("the engine to end", || server.get(&path)["runner"] == false);
    fs::write(bench.path("one.modes"), begins_in("free").to_string()).unwrap();
    let next = json!({"text": "Go on", "key": "next"});
    server.post(&format!("{path}/messages"), &next);
    crate::bench::wait_until("the answer", || {
        let now = server.get(&path);
        now["turn"] == 2 && now["state"] == "ready"
    });
    assert_eq!(mode(&about(&server)["empty"]), "ask");
}

#[test]
fn a_first_message_waits_unless_the_engine_begins_as_the_field_said() {
    let unknown = json!({"type": "unknown"});
    let none = json!({"type": "none"});
    let said = |mode: &str, asks: Option<&str>, words: &str| {
        let mut said = json!({"type": "mode", "mode": mode, "words": words});
        if let Some(asks) = asks {
            said["asks"] = asks.into();
        }
        said
    };
    let asks = said("ask", Some("changes"), "Asks before changes");
    let mut quiet = begins_in("ask");
    quiet["choices"][0]["_meta"] = Value::Null;
    let cases = [
        // What it began in, what the field said, and why the message waits.
        (begins_in("ask"), &unknown, None),
        (
            begins_in("free"),
            &unknown,
            Some(
                "the engine began in the mode “Free”, which asks nothing, and the field couldn't \
                 say it",
            ),
        ),
        (
            begins_in("odd"),
            &unknown,
            Some(
                "the engine began in the mode “Odd”, which doesn't say how much it asks, and the \
                 field couldn't say it",
            ),
        ),
        // It says that of none of them, so there is nothing more to learn.
        (silent(), &unknown, None),
        (Value::Null, &unknown, None),
        (begins_in("ask"), &asks, None),
        (
            begins_in("free"),
            &asks,
            Some(
                "the engine began in the mode “Free”, which asks nothing, and the field said \
                 “Asks before changes”",
            ),
        ),
        // The same name, and it asks something else.
        (
            quiet,
            &asks,
            Some(
                "the engine began in the mode “Ask”, which doesn't say how much it asks, and the \
                 field said “Asks before changes”",
            ),
        ),
        (
            Value::Null,
            &asks,
            Some("the engine has no modes now, and the field said “Asks before changes”"),
        ),
        (Value::Null, &none, None),
        (
            silent(),
            &none,
            Some(
                "the engine began in the mode “Build”, which doesn't say how much it asks, and the \
                 field said that it has none",
            ),
        ),
    ];
    let bench = Bench::simple();
    add(&bench, "one", &Value::Null);
    let server = bench.serve();
    for (number, (modes, shown, why)) in cases.into_iter().enumerate() {
        fs::write(bench.path("one.modes"), modes.to_string()).unwrap();
        let now = talk(
            &server,
            &format!("k{number}"),
            json!({"shown_mode": shown, "place": {"type": "empty"}}),
        );
        assert_eq!(now["held"], json!(why), "{modes} {shown}");
        assert_eq!(&now["shown_mode"], shown);
        let turns = if why.is_some() { 0 } else { 1 };
        assert_eq!(now["turn"], turns, "{modes} {shown}");
    }
}

#[test]
fn a_mode_with_the_words_of_flab_as_its_name_is_still_a_name_of_the_engine() {
    let bench = Bench::simple();
    add(&bench, "one", &Value::Null);
    let server = bench.serve();
    let names = [
        ("Asks before changes", "Asks before changes"),
        ("ASKS before changes", "ASKS before changes"),
        ("Asks\u{200b} before\u{202e} changes", "Asks before changes"),
        (
            "x”, which asks before changes, and “y",
            "x’, which asks before changes, and ‘y",
        ),
    ];
    let words = "Unknown how much it asks (its mode “Asks before changes”)";
    let shown = json!({"type": "mode", "mode": "ask", "words": words});
    for (number, (name, seen)) in names.into_iter().enumerate() {
        let mut modes = begins_in("odd");
        modes["choices"][2]["name"] = name.into();
        fs::write(bench.path("one.modes"), modes.to_string()).unwrap();
        let now = talk(
            &server,
            &format!("k{number}"),
            json!({"shown_mode": shown, "place": {"type": "empty"}}),
        );
        let why = format!(
            "the engine began in the mode “{seen}”, which doesn't say how much it asks, and the \
             field said “Unknown how much it asks (its mode ‘Asks before changes’)”"
        );
        assert_eq!((&now["held"], &now["turn"]), (&json!(why), &json!(0)));
    }
}

#[test]
fn the_mode_is_the_one_that_the_engine_has_with_the_usual_model() {
    let bench = Bench::simple();
    let mut modes = begins_in("free");
    modes["with"] = json!({"small": "ask"});
    add(&bench, "one", &modes);
    let models = json!({"current": "large", "choices": [
        {"value": "large", "name": "Large"}, {"value": "small", "name": "Small"},
    ]});
    fs::write(bench.path("one.models"), models.to_string()).unwrap();
    bench.change_settings(|settings| {
        let file = format!("models={}", bench.path("one.models").display());
        let command = settings["engines"]["one"].as_array_mut().unwrap();
        command.push(file.into());
        settings["models"] = json!({"one": "small"});
    });
    let server = bench.serve();
    let empty = |mode: &str, asks: &str, words: &str| {
        let shown = json!({"type": "mode", "mode": mode, "asks": asks, "words": words});
        json!({"place": {"type": "empty"}, "shown_mode": shown})
    };
    // The page read what a session without that model had said.
    let now = talk(&server, "a", empty("free", "never", "Asks nothing"));
    assert_eq!(
        now["held"],
        json!(
            "the engine began in the mode “Ask”, which asks before changes, and the field said “Asks \
         nothing”"
        )
    );
    let begins = about(&server);
    assert_eq!(begins["empty"]["mode"]["mode"], "ask");
    assert_eq!(begins["last"]["mode"]["mode"], "ask");
    assert_eq!(begins["last"]["modes"].as_array().unwrap().len(), 3);
    // So the next one says it, and goes.
    let now = talk(&server, "b", empty("ask", "changes", "Asks before changes"));
    assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));

    // What somebody chose is not what the engine has by itself.
    let chosen = json!({"place": {"type": "empty"}, "mode": "odd"});
    assert_eq!(talk(&server, "c", chosen)["mode"]["mode"], "odd");
    assert_eq!(about(&server)["empty"]["mode"]["mode"], "ask");
}

/// The page can learn the mode between two tries. That is no other choice.
#[test]
fn a_request_that_comes_again_is_the_same_one_with_what_the_field_says_by_then() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("free"));
    let server = bench.serve();
    let unknown = json!({"type": "unknown"});
    let known = json!({"type": "mode", "mode": "free", "asks": "never", "words": "Asks nothing"});
    let first = talk(&server, "k", json!({"shown_mode": unknown}));
    assert!(!first["held"].is_null(), "{first}");

    for shown in [&known, &json!({"type": "none"}), &Value::Null] {
        let again = talk(&server, "k", json!({"shown_mode": shown}));
        assert_eq!(id(&again), id(&first), "{shown}");
        // It was sent after reading the first one, so that one counts.
        assert_eq!(again["shown_mode"], unknown, "{shown}");
        assert_eq!(again["held"], first["held"], "{shown}");
        assert_eq!(again["turn"], 0, "{shown}");
    }
    let mut new = json!({"text": "Hello", "key": "k", "engine": "one", "shown_mode": known});
    new["mode"] = json!("free");
    let (status, refused) = server.request("POST", "/api/conversations", Some(&new));
    assert_eq!(
        (status, &refused["conversation"]),
        (409, &json!(id(&first)))
    );
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
}

#[test]
fn whoever_read_nothing_about_the_mode_is_not_held() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("free"));
    let server = bench.serve();
    let now = talk(&server, "k", json!({}));
    assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));
    // A chosen mode counts, whatever the field said before.
    let shown = json!({"type": "unknown"});
    let now = talk(&server, "c", json!({"shown_mode": shown, "mode": "odd"}));
    assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));
}
