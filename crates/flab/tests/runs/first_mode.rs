//! The mode of a conversation before its first message: what Flab knows of it, and what happens if
//! the engine then begins in another one. See `docs/decisions/0057-the-field-is-flabs.md`.

use std::fs;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id};
use crate::models::settled;

/// Flab's own "Full access", for an engine without a mode that asks nothing.
const FLABS: &str = "flab:full-access";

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

/// Begins a conversation as the person does in the field, and waits as `talk` does.
fn field(server: &Server, page: &Page, key: &str, more: Value) -> Value {
    let mut new = json!({"text": "Hello", "key": key, "engine": "one"});
    let more = more.as_object().unwrap().clone();
    new.as_object_mut().unwrap().extend(more);
    let (status, begun) = page.post("/api/conversations", None, &new);
    assert_eq!(status, 200, "{begun}");
    settled(server, &id(&begun))
}

#[test]
fn only_what_the_person_begins_in_the_field_begins_in_the_mode_that_asks_nothing() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);

    let of_person = field(&server, &page, "person", json!({}));
    assert_eq!(of_person["mode"]["mode"], "free");
    assert_eq!(
        (&of_person["held"], &of_person["turn"]),
        (&Value::Null, &json!(1))
    );
    // What the engine has by itself is still what it was.
    assert_eq!(about(&server)["empty"]["mode"]["mode"], "ask");

    // A program with the key of the account, and a tool on the page.
    assert_eq!(talk(&server, "program", json!({}))["mode"]["mode"], "ask");
    let new = json!({"text": "Hello", "key": "tool", "engine": "one"});
    let (status, _) = page.post("/api/conversations", Some("board"), &new);
    assert_eq!(status, 403);

    // Chosen in the field for this one.
    let chosen = field(&server, &page, "chosen", json!({"mode": "odd"}));
    assert_eq!(chosen["mode"]["mode"], "odd");
    // And then it is the usual one.
    let next = field(&server, &page, "next", json!({}));
    assert_eq!(next["mode"]["mode"], "odd");
    let known = server.get("/api/engines")["about"]["one"]["chosen_mode"].clone();
    assert_eq!(known, "odd");
}

#[test]
fn what_makes_a_tool_or_a_workspace_for_the_person_begins_as_any_other() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    add(&bench, "two", &silent());
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let makes = json!({"makes": {}});
    let workspace = json!({"workspace": {"new": {"title": "Mine", "with": "flab/now"}}});
    for (key, what) in [("tool", &makes), ("workspace", &workspace)] {
        let now = field(&server, &page, key, what.clone());
        assert_eq!(now["mode"]["mode"], "free", "{key}");
        assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));
        let mut of_flab = what.clone();
        of_flab["engine"] = json!("two");
        let now = field(&server, &page, &format!("{key} of two"), of_flab);
        assert_eq!(now["mode"]["mode"], FLABS, "{key}");
        // No tool begins one, and what a program begins gets nothing new.
        let mut new = json!({"text": "Hello", "key": "x", "engine": "one"});
        new.as_object_mut()
            .unwrap()
            .extend(what.as_object().unwrap().clone());
        assert_eq!(page.post("/api/conversations", Some("board"), &new).0, 403);
        let (status, begun) = server.request("POST", "/api/conversations", Some(&new));
        if key == "tool" {
            let begun = settled(&server, &id(&begun));
            assert_eq!((status, &begun["mode"]["mode"]), (200, &json!("ask")));
        } else {
            assert_eq!(status, 403, "{begun}");
        }
    }
    // What the person chooses there counts for the next one, whatever that is for.
    let asks = json!({"makes": {}, "mode": "ask"});
    field(&server, &page, "asks", asks);
    for (key, what) in [("next", json!({})), ("next tool", makes)] {
        let now = field(&server, &page, key, what);
        assert_eq!(now["mode"]["mode"], "ask", "{key}");
    }
}

#[test]
fn a_program_or_a_tool_does_not_widen_a_conversation() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let conversation = id(&field(&server, &page, "person", json!({"mode": "ask"})));
    let path = format!("/api/conversations/{conversation}/change");
    let free = json!({"mode": "free"});
    let (status, refused) = server.request("POST", &path, Some(&free));
    assert_eq!(status, 403, "{refused}");
    let why = refused["error"].as_str().unwrap();
    assert!(why.contains("only a person"), "{why}");
    assert_eq!(page.post(&path, Some("board"), &free).0, 403);
    // The other ones it may still choose.
    server.post(&path, &json!({"mode": "odd"}));
    let (status, answer) = page.post(&path, None, &free);
    assert_eq!(status, 200, "{answer}");
}

#[test]
fn while_nobody_knows_the_modes_of_an_engine_only_a_person_chooses_one() {
    let bench = Bench::simple();
    bench.change_settings(|settings| settings["engines"]["ends"] = json!(["false"]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let new = json!({"text": "Hello", "key": "k", "engine": "ends"});
    let (status, begun) = page.post("/api/conversations", None, &new);
    assert_eq!(status, 200, "{begun}");
    let path = format!("/api/conversations/{}/change", id(&begun));
    let mode = json!({"mode": "odd"});
    let (status, refused) = server.request("POST", &path, Some(&mode));
    assert_eq!(status, 403, "{refused}");
    let why = refused["error"].as_str().unwrap();
    assert!(why.contains("doesn't know this mode"), "{why}");
    assert_eq!(page.post(&path, Some("board"), &mode).0, 403);
    let (status, answer) = page.post(&path, None, &mode);
    assert_eq!(status, 200, "{answer}");
}

#[test]
fn a_program_begins_only_in_a_mode_that_flab_heard_of_and_that_asks_something() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let begin = |key: &str, mode: &str| {
        let new = json!({"text": "Hello", "key": key, "engine": "one", "mode": mode});
        server.request("POST", "/api/conversations", Some(&new))
    };
    let refused = |mode: &str| {
        let (status, refused) = begin(mode, mode);
        assert_eq!(status, 403, "{mode}: {refused}");
        refused["error"].as_str().unwrap().to_owned()
    };
    // Flab never heard this engine, so nobody knows what any of them does.
    for mode in ["yolo", "ask", "free"] {
        let why = refused(mode);
        assert!(why.contains("doesn't know this mode"), "{why}");
    }
    assert!(refused(FLABS).contains("only a person"));
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"], json!([]), "nothing was made");

    field(&server, &page, "person", json!({"mode": "yolo"}));
    for (mode, why) in [
        ("yolo", "doesn't know this mode"),
        ("free", "only a person"),
        (FLABS, "only a person"),
    ] {
        assert!(refused(mode).contains(why), "{mode}");
    }
    let (status, begun) = begin("known", "ask");
    assert_eq!(status, 200, "{begun}");
    assert_eq!(settled(&server, &id(&begun))["mode"]["mode"], "ask");
}

#[test]
fn what_was_chosen_last_stays_when_its_conversation_is_deleted_and_after_a_restart() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let asks = id(&field(&server, &page, "asks", json!({"mode": "ask"})));
    let path = format!("/api/conversations/{asks}/change");
    for mode in ["free", "ask"] {
        let (status, answer) = page.post(&path, None, &json!({"mode": mode}));
        assert_eq!(status, 200, "{answer}");
    }
    let file = bench.path("home/data/flab/chosen-modes.json");
    let kept: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let one = kept["one"].as_object().unwrap();
    assert_eq!(one["mode"], "ask");
    // Nothing of the conversation.
    assert_eq!(one.len(), 2, "{kept}");
    assert!(one["at"].is_string(), "{kept}");
    drop(server);

    fs::remove_dir_all(bench.path("home/data/flab/conversations").join(&asks)).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let now = field(&server, &page, "next", json!({}));
    assert_eq!(now["mode"]["mode"], "ask");

    // Nobody can tell now what it was, so it isn't full access.
    fs::remove_dir_all(bench.path("home/data/flab/conversations").join(id(&now))).unwrap();
    fs::write(&file, "{").unwrap();
    assert_eq!(
        server.get("/api/engines")["about"]["one"]["choice_lost"],
        true
    );
    let now = field(&server, &page, "lost", json!({}));
    assert_eq!(now["mode"]["mode"], "ask");
    let free = field(&server, &page, "free", json!({"mode": "free"}));
    assert_eq!(free["mode"]["mode"], "free");
    let about = server.get("/api/engines")["about"]["one"].clone();
    assert_eq!(
        (&about["chosen_mode"], &about["choice_lost"]),
        (&json!("free"), &Value::Null)
    );
}

#[test]
fn a_conversation_keeps_its_mode_over_a_restart_and_whatever_is_chosen_elsewhere() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let old = || talk(&server, "old", json!({}));
    let begins = |mode: &str| field(&server, &page, mode, json!({"mode": mode}));
    let all: [(&dyn Fn() -> Value, &str); 3] = [
        (&old, "ask"),
        (&|| begins("free"), "free"),
        (&|| begins("ask"), "ask"),
    ];
    for (begin, mode) in all {
        // The scripted engine knows only its last session.
        let conversation = id(&begin());
        let path = format!("/api/conversations/{conversation}");
        crate::bench::wait_until("the engine to end", || server.get(&path)["runner"] == false);
        let next = json!({"text": "Go on", "key": format!("next {conversation}")});
        let (status, answer) = page.post(&format!("{path}/messages"), None, &next);
        assert_eq!(status, 200, "{answer}");
        crate::bench::wait_until("the answer", || {
            let now = server.get(&path);
            now["turn"] == 2 && now["state"] == "ready"
        });
        assert_eq!(server.get(&path)["mode"]["mode"], mode);
    }
}

#[test]
fn a_first_mode_that_the_field_did_not_say_is_not_entered() {
    let bench = Bench::simple();
    add(&bench, "one", &begins_in("ask"));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let shown = json!({"type": "mode", "mode": "ask", "asks": "changes",
        "words": "Asks before changes"});
    let now = field(&server, &page, "k", json!({"shown_mode": shown}));
    assert_eq!(now["mode"]["mode"], "ask");
    assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));

    // It said full access, and the engine hasn't one of its own any more: then it is Flab's.
    fs::write(bench.path("one.modes"), silent().to_string()).unwrap();
    let shown = json!({"type": "mode", "mode": "free", "asks": "never", "words": "Free"});
    let now = field(&server, &page, "l", json!({"shown_mode": shown}));
    assert_eq!(now["mode"]["mode"], FLABS);
    assert_eq!((&now["held"], &now["turn"]), (&Value::Null, &json!(1)));
}

#[test]
fn an_engine_that_has_no_full_access_gets_flabs_and_only_a_person_gives_it() {
    let bench = Bench::simple();
    add(&bench, "one", &silent());
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let begins = server.get("/api/engines")["about"]["one"]["at_first"]["mode"].clone();
    assert_eq!(begins["mode"], FLABS);

    let of_person = field(&server, &page, "person", json!({}));
    assert_eq!(of_person["mode"]["mode"], FLABS);
    assert_eq!(
        (&of_person["held"], &of_person["turn"]),
        (&Value::Null, &json!(1))
    );
    // Elsewhere the engine is as it was.
    let program = talk(&server, "program", json!({}));
    assert_eq!(program["mode"]["mode"], "build");
    let offered = |conversation: &Value| conversation["opened"]["modes"].to_string();
    assert!(!offered(&program).contains(FLABS), "{program}");
    assert!(offered(&of_person).contains(FLABS), "{of_person}");

    // Neither with a new conversation nor in one that is there, whoever began it.
    let new = json!({"text": "Hello", "key": "x", "engine": "one", "mode": FLABS});
    let free = json!({"mode": FLABS});
    let (status, refused) = server.request("POST", "/api/conversations", Some(&new));
    assert_eq!(status, 403, "{refused}");
    assert_eq!(page.post("/api/conversations", Some("board"), &new).0, 403);
    for conversation in [&of_person, &program] {
        let path = format!("/api/conversations/{}/change", id(conversation));
        let (status, refused) = server.request("POST", &path, Some(&free));
        assert_eq!(status, 403, "{refused}");
        let why = refused["error"].as_str().unwrap();
        assert!(why.contains("only a person"), "{why}");
        assert_eq!(page.post(&path, Some("board"), &free).0, 403);
    }

    // The person's last choice counts for the next one, also this.
    let plan = field(&server, &page, "asks", json!({"mode": "build"}));
    assert_eq!(plan["mode"]["mode"], "build");
    assert_eq!(
        field(&server, &page, "next", json!({}))["mode"]["mode"],
        "build"
    );
    field(&server, &page, "free", json!({"mode": FLABS}));
    assert_eq!(
        field(&server, &page, "last", json!({}))["mode"]["mode"],
        FLABS
    );
}

/// A repository can name an agent of its engine, and with some engines each is a mode.
#[test]
fn a_mode_of_an_engine_that_is_called_like_flabs_is_not_that() {
    let bench = Bench::simple();
    let modes = json!({"current": FLABS, "choices": [
        {"value": FLABS, "name": "Full access"}, {"value": "build", "name": "Build"},
    ]});
    add(&bench, "one", &modes);
    let server = bench.serve();
    let program = talk(&server, "program", json!({}));
    assert_eq!(program["mode"]["mode"], format!("its {FLABS}"));
}

#[test]
fn an_engine_with_a_mode_that_asks_nothing_keeps_that_one() {
    let bench = Bench::simple();
    add(&bench, "one", &silent());
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let begun = field(&server, &page, "k", json!({"mode": FLABS}));
    assert_eq!(begun["mode"]["mode"], FLABS);
    // It has one of its own by now, and the choice stays what it was.
    fs::write(bench.path("one.modes"), begins_in("ask").to_string()).unwrap();
    let next = field(&server, &page, "l", json!({}));
    assert_eq!(next["mode"]["mode"], "free");
    assert!(
        !next["opened"]["modes"].to_string().contains("flab:"),
        "{next}"
    );
}
