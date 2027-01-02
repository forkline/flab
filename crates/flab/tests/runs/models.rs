//! The models that each engine offers, and the usual one of each. See
//! `docs/decisions/0101-shared-and-yours.md#the-model-of-each-engine`.

use std::fs;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};

/// Models in two groups, with odd names and descriptions, as an engine can send them.
fn grouped() -> Value {
    json!({"current": "maker/small", "choices": [
        {"group": "maker", "name": "Maker", "options": [
            {"value": "maker/small", "name": "Small", "description": "Fast\nand \u{202e}cheap"},
            {"value": "maker/large", "name": "La\u{1b}rge"},
        ]},
        {"group": "other", "name": "Other", "options": [{"value": "other/one", "name": "One"}]},
    ]})
}

/// An engine of this name, which has the models of the file of its name, and says `ok` when it is
/// spoken to.
fn add(bench: &Bench, name: &str, models: &Value) {
    let file = bench.path(&format!("{name}.models"));
    fs::write(&file, models.to_string()).unwrap();
    let turns = json!(vec![[json!({"say": "ok"})]; 8]);
    let session = bench.path(&format!("{name}.session"));
    let mut command = Bench::engine_command(&session, &turns);
    let file = format!("models={}", file.display());
    command.as_array_mut().unwrap().push(file.into());
    bench.change_settings(|settings| {
        settings["engines"][name] = command;
        settings["idle_minutes"] = json!(0.005);
    });
}

fn models_of(server: &Server, engine: &str) -> Value {
    server.get("/api/engine-models")["engines"][engine].clone()
}

fn set(page: &Page, body: &Value) -> Value {
    let (status, answer) = page.post("/api/ready/setting", None, body);
    assert_eq!(status, 200, "{body}: {answer}");
    answer
}

/// Starts a conversation and waits until its first message was answered or held back.
fn talk(server: &Server, key: &str, more: Value) -> Value {
    let mut new = json!({"text": "Hello", "key": key});
    let more = more.as_object().unwrap().clone();
    new.as_object_mut().unwrap().extend(more);
    let conversation = id(&server.post("/api/conversations", &new));
    settled(server, &conversation)
}

pub fn settled(server: &Server, conversation: &str) -> Value {
    let mut last = Value::Null;
    wait_until("an answer or a reason", || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        !last["held"].is_null() || last["state"] == "ready" && last["answered"].is_string()
    });
    last
}

#[test]
fn an_engine_says_which_models_it_offers() {
    let bench = Bench::simple();
    add(&bench, "many", &grouped());
    add(&bench, "none", &Value::Null);
    let server = bench.serve();
    let page = Page::open(&bench, &server);

    let before = models_of(&server, "many");
    let unknown = json!({
        "usual": null, "at": null, "version": null, "choice": null, "own": null, "models": [],
        "more": false,
    });
    assert_eq!(before, unknown);

    let ask = |name: &str| {
        let (status, answer) = page.post("/api/engine-models", None, &json!({"name": name}));
        assert_eq!(status, 200, "{answer}");
        answer
    };
    let answer = ask("many");
    assert_eq!(
        (&answer["ok"], &answer["said"]),
        (&json!(true), &Value::Null)
    );
    let many = &answer["engine"];
    assert_eq!(
        (
            &many["choice"],
            &many["own"],
            &many["version"],
            &many["more"]
        ),
        (
            &json!(true),
            &json!("maker/small"),
            &json!("Fake 1.0"),
            &json!(false)
        )
    );
    assert_eq!(
        many["models"],
        json!([
            {"value": "maker/small", "name": "Small", "group": "Maker",
             "description": "Fast and cheap"},
            {"value": "maker/large", "name": "La rge", "group": "Maker"},
            {"value": "other/one", "name": "One", "group": "Other"},
        ])
    );
    assert!(many["at"].is_string());
    assert_eq!(&models_of(&server, "many"), many, "it is kept");
    let session: Value =
        serde_json::from_slice(&fs::read(bench.path("many.session")).unwrap()).unwrap();
    assert_eq!(session["deleted"], json!(["s1"]));
    assert_eq!(
        session["prompts"],
        json!([]),
        "nothing was asked of a model"
    );

    let none = ask("none")["engine"].clone();
    assert_eq!(
        (&none["choice"], &none["models"]),
        (&json!(false), &json!([]))
    );

    // A model can be written by hand all the same.
    set(&page, &json!({"name": "models.none", "value": "mine/own"}));
    assert_eq!(models_of(&server, "none")["usual"], "mine/own");
}

#[test]
fn every_session_that_starts_says_it_too() {
    let bench = Bench::simple();
    add(&bench, "many", &grouped());
    let server = bench.serve();

    talk(
        &server,
        "k1",
        json!({"engine": "many", "model": "maker/large"}),
    );
    let heard = models_of(&server, "many");
    // The one of a new session, and not the one that the conversation chose afterwards.
    assert_eq!(heard["own"], "maker/small", "{heard}");
    assert_eq!(heard["models"].as_array().unwrap().len(), 3);

    let run = id(&server.post(
        "/api/runs",
        &json!({"product": "shop", "text": "Answer right"}),
    ));
    bench.wait_for(&run, "waiting");
    assert_eq!(models_of(&server, "builder")["own"], "default");
}

#[test]
fn only_a_person_asks_and_only_once_at_a_time() {
    let bench = Bench::simple();
    bench.change_settings(|settings| {
        let script =
            "touch \"$HOME/asked\"; until test -e \"$HOME/go\"; do sleep 0.02; done; exit 3";
        settings["engines"]["slow"] = json!(["sh", "-c", script]);
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let body = json!({"name": "slow"});

    let (status, answer) = server.request("POST", "/api/engine-models", Some(&body));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post("/api/engine-models", Some("local/x"), &body);
    assert_eq!(status, 403, "{answer}");
    assert!(!bench.path("home/asked").exists(), "nothing was started");

    std::thread::scope(|scope| {
        let first = scope.spawn(|| page.post("/api/engine-models", None, &body));
        wait_until("it to work", || bench.path("home/asked").exists());
        for path in ["/api/engine-models", "/api/ready/engine"] {
            let (status, answer) = page.post(path, None, &body);
            assert_eq!(status, 409, "{path}: {answer}");
        }
        bench.write("home/go", "");
        let (status, answer) = first.join().unwrap();
        assert_eq!((status, &answer["ok"]), (200, &json!(false)), "{answer}");
        assert!(answer["said"].is_string(), "{answer}");
        assert_eq!(answer["engine"]["at"], Value::Null);
    });
    // It can be asked again.
    let (status, answer) = page.post("/api/engine-models", None, &body);
    assert_eq!(status, 200, "{answer}");
}

#[test]
fn the_usual_model_of_an_engine_counts_unless_one_is_chosen() {
    let bench = Bench::simple();
    add(&bench, "many", &grouped());
    add(&bench, "opencode", &grouped());
    // An older file, whose model is OpenCode's, as it names no engine.
    bench.change_settings(|settings| settings["conversation"] = json!({"model": "other/one"}));
    let settings = bench.data().join("settings.json");
    let older = fs::read_to_string(&settings).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let model = |key: &str, more: Value| talk(&server, key, more)["model"].clone();

    assert_eq!(model("old", json!({})), "other/one");
    assert_eq!(model("old-other", json!({"engine": "many"})), "maker/small");
    assert_eq!(models_of(&server, "opencode")["usual"], "other/one");
    assert_eq!(models_of(&server, "many")["usual"], Value::Null);

    let changed = set(
        &page,
        &json!({"name": "models.opencode", "value": "maker/large"}),
    );
    assert_eq!(
        changed,
        json!({
            "name": "models.opencode",
            "old": {"value": "other/one", "set": false, "usual": "other/one"},
            "new": {"value": "maker/large", "set": true, "usual": "other/one"},
        })
    );
    assert_eq!(model("usual", json!({})), "maker/large");
    assert_eq!(
        model("chosen", json!({"model": "maker/small"})),
        "maker/small"
    );
    // OpenCode's model isn't another engine's.
    assert_eq!(model("other", json!({"engine": "many"})), "maker/small");
    let written: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(written["models"], json!({"opencode": "maker/large"}));

    // Taken back only while it is still what was saved.
    let stale = json!({"name": "models.opencode", "usual": true,
        "was": {"set": true, "value": "maker/small"}});
    assert_eq!(page.post("/api/ready/setting", None, &stale).0, 409);
    set(
        &page,
        &json!({"name": "models.opencode", "usual": true,
        "was": {"set": true, "value": "maker/large"}}),
    );
    assert_eq!(fs::read_to_string(&settings).unwrap(), older);

    for (body, words) in [
        (
            json!({"name": "models.nobody", "value": "m"}),
            "there is no engine `nobody`",
        ),
        (
            json!({"name": "models.many", "value": "a\nb"}),
            "write the model",
        ),
        (
            json!({"name": "models.many", "value": 3}),
            "write the model",
        ),
    ] {
        let (status, answer) = page.post("/api/ready/setting", None, &body);
        assert_eq!(status, 400, "{body}: {answer}");
        assert!(
            answer["error"].as_str().unwrap().contains(words),
            "{answer}"
        );
    }
    let new = json!({"text": "Hello", "key": "bad", "model": " "});
    let (status, answer) = server.request("POST", "/api/conversations", Some(&new));
    assert_eq!(status, 400, "{answer}");
}

#[test]
fn a_model_that_is_gone_holds_the_message_until_another_is_chosen() {
    let bench = Bench::simple();
    add(&bench, "many", &grouped());
    bench.change_settings(|settings| settings["models"] = json!({"many": "gone/model"}));
    let server = bench.serve();

    let held = talk(&server, "k1", json!({"engine": "many"}));
    // The page knows these words, and says to choose another model.
    assert_eq!(
        held["held"],
        "the engine doesn't take the model “gone/model” (there is no model gone/model)",
        "{held}"
    );
    assert_eq!(held["waiting"][0]["text"], "Hello", "{held}");
    assert_eq!(held["chosen_model"], "gone/model");

    let conversation = id(&held);
    let change = format!("/api/conversations/{conversation}/change");
    let (status, answer) = server.request("POST", &change, Some(&json!({"model": "a\nb"})));
    assert_eq!(status, 400, "{answer}");
    server.post(&change, &json!({"model": "maker/large"}));
    let now = settled(&server, &conversation);
    assert_eq!(
        (&now["model"], &now["chosen_model"]),
        (&json!("maker/large"), &json!("maker/large")),
        "{now}"
    );
    // Without one, the engine goes on with what it has.
    let now = server.post(&change, &json!({"model": null}));
    assert_eq!(now["chosen_model"], Value::Null, "{now}");
}

/// The same with levels of effort for one of the models, which the engine only says while it uses it.
fn with_levels() -> Value {
    let mut models = grouped();
    models["efforts"] = json!({"maker/large": ["low", "medium", "high"]});
    models
}

#[test]
fn a_level_of_effort_counts_from_the_next_message_and_another_model_takes_it_back() {
    let bench = Bench::simple();
    add(&bench, "many", &with_levels());
    let server = bench.serve();
    let large = |server: &Server| models_of(server, "many")["models"][1].clone();

    let new = json!({"engine": "many", "model": "maker/large", "effort": "high"});
    let now = talk(&server, "k1", new);
    assert_eq!(
        (&now["effort"], &now["chosen_effort"]),
        (&json!("high"), &json!("high")),
        "{now}"
    );
    // Until then nobody knew them, and the usual one is that from before the choice.
    let levels = json!([
        {"value": "low", "name": "low"},
        {"value": "medium", "name": "medium"},
        {"value": "high", "name": "high"},
    ]);
    assert_eq!(large(&server)["efforts"], levels);
    assert_eq!(large(&server)["usual_effort"], "medium");
    assert_eq!(
        models_of(&server, "many")["models"][0]["efforts"],
        Value::Null
    );

    let conversation = id(&now);
    let change = format!("/api/conversations/{conversation}/change");
    let now = server.post(&change, &json!({"effort": "low"}));
    assert_eq!(
        (&now["effort"], &now["chosen_effort"]),
        (&json!("high"), &json!("low")),
        "{now}"
    );
    let path = format!("/api/conversations/{conversation}");
    let say = |turn: u32| {
        let message = json!({"text": "Again", "key": turn.to_string()});
        server.post(&format!("{path}/messages"), &message);
        let mut now = Value::Null;
        wait_until("the answer", || {
            now = server.get(&path);
            !now["held"].is_null() || now["turns"] == turn && now["state"] == "ready"
        });
        now
    };
    assert_eq!(say(2)["effort"], "low");
    // A new process has its own again, and gets the chosen one before the next message.
    wait_until("the engine to end", || server.get(&path)["runner"] == false);
    assert_eq!(say(3)["effort"], "low");
    assert_eq!(large(&server)["usual_effort"], "medium");

    // A level is one of a model, so the next model begins with its own.
    let now = server.post(&change, &json!({"model": "maker/small"}));
    assert_eq!(now["chosen_effort"], Value::Null, "{now}");
    let now = say(4);
    assert_eq!(
        (&now["model"], &now["effort"], &now["held"]),
        (&json!("maker/small"), &Value::Null, &Value::Null),
        "{now}"
    );
    // Both at once: the level is for the model that comes with it.
    let now = server.post(&change, &json!({"model": "maker/large", "effort": "high"}));
    assert_eq!(now["chosen_effort"], "high", "{now}");
    assert_eq!(say(5)["effort"], "high");
}

#[test]
fn a_level_that_the_model_does_not_have_holds_the_message() {
    let bench = Bench::simple();
    add(&bench, "many", &with_levels());
    let server = bench.serve();
    let new = json!({"engine": "many", "model": "maker/large", "effort": "extreme"});
    let held = talk(&server, "k1", new);
    // The engine would say yes and change nothing.
    assert_eq!(
        held["held"],
        "the engine doesn't take the effort “extreme” (it has low, medium, high with this model)",
        "{held}"
    );
    assert_eq!(held["waiting"][0]["text"], "Hello", "{held}");
    let change = format!("/api/conversations/{}/change", id(&held));
    let (status, answer) = server.request("POST", &change, Some(&json!({"effort": "a\nb"})));
    assert_eq!(status, 400, "{answer}");
    server.post(&change, &json!({"effort": "high"}));
    let now = settled(&server, &id(&held));
    assert_eq!(
        (&now["effort"], &now["held"]),
        (&json!("high"), &Value::Null)
    );

    // A model without levels has nothing to set, and the message goes.
    let new = json!({"engine": "many", "model": "maker/small", "effort": "high"});
    let now = talk(&server, "k2", new);
    assert_eq!(
        (&now["held"], &now["effort"]),
        (&Value::Null, &Value::Null),
        "{now}"
    );
}

#[test]
fn an_engine_that_starts_again_names_a_change_of_the_model_once() {
    let bench = Bench::simple();
    add(&bench, "many", &grouped());
    let server = bench.serve();
    let conversation = id(&talk(&server, "k1", json!({"engine": "many"})));
    let path = format!("/api/conversations/{conversation}");
    let ended = || {
        wait_until("the engine to end", || server.get(&path)["runner"] == false);
    };
    let say = |text: &str, turn: u32| {
        server.post(
            &format!("{path}/messages"),
            &json!({"text": text, "key": text}),
        );
        wait_until("the answer", || {
            let now = server.get(&path);
            now["turns"] == turn && now["state"] == "ready"
        });
    };

    server.post(&format!("{path}/change"), &json!({"model": "maker/large"}));
    // Each time, the engine starts with its own model, and gets the chosen one before the message.
    ended();
    say("two", 2);
    ended();
    say("three", 3);

    let entries = server.get(&format!("{path}/entries"));
    let entries = entries["entries"].as_array().unwrap();
    let models: Vec<_> = entries
        .iter()
        .enumerate()
        .filter(|(_, one)| one["what"] == "model")
        .collect();
    assert_eq!(models.len(), 1, "{entries:#?}");
    let (at, note) = models[0];
    assert_eq!(note["text"], "maker/large");
    // Right before the first message that it counts for.
    assert_eq!(entries[at + 1]["text"], "two", "{entries:#?}");
}

#[test]
fn a_first_run_and_another_engine_get_the_model_of_that_engine() {
    let bench = Bench::simple();
    bench.commit("flab");
    bench.change_settings(|settings| settings["conversation"] = json!({"model": "older/model"}));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let plan = |wish: Value| page.post("/api/ready/change", None, &json!({"wish": wish}));

    let mut wish = json!({"what": "first_run", "product": "shop", "engine": "builder"});
    let (status, answer) = plan(wish.clone());
    assert_eq!(
        status, 400,
        "OpenCode's model isn't the builder's: {answer}"
    );
    assert!(answer["error"].as_str().unwrap().contains("which model"));
    set(
        &page,
        &json!({"name": "models.builder", "value": "usual/model"}),
    );
    let (status, answer) = plan(wish.clone());
    assert_eq!(status, 200, "{answer}");
    assert!(answer.to_string().contains("usual/model"), "{answer}");
    wish["model"] = "chosen/model".into();
    let (_, answer) = plan(wish);
    let answer = answer.to_string();
    assert!(
        answer.contains("chosen/model") && !answer.contains("usual/model"),
        "{answer}"
    );

    // The older model was OpenCode's, so it goes when another engine takes over.
    let (status, answer) = plan(json!({"what": "engine", "engine": "reviewer"}));
    assert_eq!(status, 200, "{answer}");
    let diff = answer["plan"]["files"][0]["diff"].as_str().unwrap();
    let added = diff.lines().filter(|line| line.starts_with('+'));
    let added: String = added.collect();
    assert!(
        added.contains("reviewer") && !added.contains("older/model"),
        "{diff}"
    );
}
