//! A conversation in your Flab repository: the engine works in that folder itself, and only there
//! can it read the formats of what is in it.

use std::fs;

use serde_json::{Value, json};

use crate::agents::{MODERN, call, request, speak, text_of};
use crate::bench::{Bench, Server, id, wait_until};

fn start(server: &Server, key: &str) -> Value {
    let new = json!({"text": "Go", "key": key, "place": {"type": "flab"}});
    server.post("/api/conversations", &new)
}

fn wait_for_turn(server: &Server, conversation: &str, turn: u64) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("turn {turn} of {conversation} to end"), || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["state"] == "ready" && last["turn"] == turn
    });
    last
}

#[test]
fn the_engine_works_in_the_flab_repository_also_after_a_restart() {
    let bench = Bench::talking(&json!([
        [{"run": "echo one >> by-engine"}, {"say": "one"}],
        [{"run": "echo two >> by-engine"}, {"say": "two"}],
    ]));
    bench.write("flab/note.txt", "not committed\n");
    let server = bench.serve();
    let flab = json!(bench.path("flab"));

    let made = start(&server, "a");
    let own = id(&made);
    assert_eq!(made["folder"], flab);
    assert_eq!(made.get("product"), None);
    let read = wait_for_turn(&server, &own, 1);
    let place = &read["place"];
    assert_eq!(
        (&place["type"], &place["path"], &place["flab"]),
        (&json!("folder"), &flab, &json!(true))
    );
    assert!(place["commit"].is_string(), "{place}");
    let changed = place["changed"].as_array().unwrap();
    assert!(changed.contains(&json!("note.txt")), "{place}");
    let written = || fs::read_to_string(bench.path("flab/by-engine")).unwrap();
    assert_eq!(written(), "one\n");

    wait_until("the end of its engine", || {
        server.get(&format!("/api/conversations/{own}"))["runner"] == false
    });
    server.stop();
    let server = bench.serve();
    let again = server.get(&format!("/api/conversations/{own}"));
    assert_eq!(again["place"], read["place"]);
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"][0]["folder"], flab);
    let path = format!("/api/conversations/{own}/messages");
    server.post(&path, &json!({"text": "And again", "key": "b"}));
    wait_for_turn(&server, &own, 2);
    assert_eq!(written(), "one\ntwo\n");

    // Deleting it takes nothing of the folder.
    let path = format!("/api/conversations/{own}/delete");
    let sure = server.post(&path, &json!({}))["sure"].clone();
    server.post(&path, &json!({"sure": sure}));
    wait_until("it to be gone", || {
        server.get("/api/conversations")["conversations"] == json!([])
    });
    assert_eq!(written(), "one\ntwo\n");
    assert!(bench.path("flab/products/shop/product.yaml").is_file());
}

#[test]
fn a_person_sees_the_folder_first_and_others_that_work_in_it() {
    let bench = Bench::talking(&json!([[Bench::wait_step()]]));
    bench.write("flab/note.txt", "not committed\n");
    bench.git("flab", &["checkout", "-b", "tidy"]);
    let server = bench.serve();
    let place = server.get("/api/flab-place");
    assert_eq!(place["folder"], json!(bench.path("flab")));
    assert_eq!(place["branch"], "tidy");
    assert!(place["commit"].is_string(), "{place}");
    let changed = place["changed"].as_array().unwrap().iter();
    let changed: Vec<_> = changed.map(|one| &one["path"]).collect();
    assert!(changed.contains(&&json!("note.txt")), "{place}");
    assert_eq!(place["in_folder"], json!([]));

    let own = id(&start(&server, "a"));
    assert_eq!(id(&server.get("/api/flab-place")["in_folder"][0]), own);
    bench.let_go();
    wait_until("the end of its engine", || {
        server.get("/api/flab-place")["in_folder"] == json!([])
    });
}

#[test]
fn no_request_names_the_folder_and_without_one_nothing_starts() {
    let bench = Bench::talking(&json!([]));
    let server = bench.serve();
    let make = |new: Value| server.request("POST", "/api/conversations", Some(&new));
    let new = |place: Value| json!({"text": "Go", "key": "a", "place": place});
    for request in [
        new(json!({"type": "flab", "path": "/etc"})),
        new(json!({"type": "flab", "repository": "example.com/shop"})),
        new(json!({"type": "flab", "folder": "/etc"})),
        json!({"text": "Go", "key": "a", "path": "/etc", "place": {"type": "flab"}}),
        json!({"text": "Go", "key": "a", "product": "shop", "place": {"type": "flab"}}),
    ] {
        let (status, answer) = make(request.clone());
        assert_eq!(status, 400, "{request}: {answer}");
    }

    // What somebody saw is only compared, and never where it works.
    let (status, answer) = make(new(json!({"type": "flab", "seen": "/etc"})));
    assert_eq!(status, 409, "{answer}");
    assert!(answer.to_string().contains("/etc any more"), "{answer}");

    bench.change_settings(|settings| settings["flab_repository"] = json!(bench.path("nowhere")));
    let (status, answer) = make(new(json!({"type": "flab"})));
    assert_eq!(status, 409, "{answer}");
    assert!(
        answer.to_string().contains("there is no folder"),
        "{answer}"
    );
    bench.change_settings(|settings| {
        settings.as_object_mut().unwrap().remove("flab_repository");
    });
    let (status, answer) = make(new(json!({"type": "flab"})));
    assert_eq!(status, 409, "{answer}");
    assert!(
        answer
            .to_string()
            .contains("doesn't know your Flab repository"),
        "{answer}"
    );
    let (status, answer) = server.request("GET", "/api/flab-place", None);
    assert_eq!(status, 409, "{answer}");
    assert_eq!(server.get("/api/conversations")["conversations"], json!([]));
}

#[test]
fn a_command_can_talk_there() {
    let bench = Bench::talking(&json!([[{"say": "one"}]]));
    let said = bench.flab(&["talk", "--in-flab-repository", "Go"]);
    let folder = bench.path("flab");
    let expected = format!("It works in your Flab repository {}", folder.display());
    assert!(said.contains(&expected), "{said}");
    let list = bench.flab_json(&["conversations"]);
    let own = id(&list["conversations"][0]);
    assert!(bench.flab(&["show", &own]).contains(&expected));
    let args = ["talk", "--in-flab-repository", "--product", "shop", "Go"];
    assert!(bench.refusal(&args).contains("cannot be used with"));
    let args = ["talk", &own, "More", "--in-flab-repository"];
    assert!(
        bench
            .refusal(&args)
            .contains("chosen when a conversation begins")
    );
}

/// A turn in which the engine keeps how to start Flab's server, and waits.
fn kept_server(place: Value) -> (Bench, Server, String, Value) {
    let bench = Bench::talking(&json!([]));
    let kept = bench.path("server.json");
    bench.change_settings(|settings| {
        let script = json!([[{"keep_server": &kept}, Bench::wait_step()]]);
        settings["engines"]["opencode"][2] = script.to_string().into();
    });
    let server = bench.serve();
    let new = json!({"text": "Go", "key": "a", "place": place});
    let own = id(&server.post("/api/conversations", &new));
    let read = || serde_json::from_slice::<Value>(&fs::read(&kept).ok()?).ok();
    wait_until("the server", || read().is_some());
    let mcp = read().unwrap();
    (bench, server, own, mcp)
}

fn operations(bench: &Bench, mcp: &Value) -> Vec<Value> {
    let listed = speak(bench, mcp, &[request("tools/list", json!({}), MODERN)]).remove(0);
    listed["result"]["tools"].as_array().unwrap().clone()
}

#[test]
fn the_agent_in_the_flab_repository_reads_the_formats() {
    let (bench, _server, own, mcp) = kept_server(json!({"type": "flab"}));
    let tools = operations(&bench, &mcp);
    let guide = tools.iter().find(|tool| tool["name"] == "definition_guide");
    let guide = guide.expect("it is listed");
    assert_eq!(guide["annotations"]["readOnlyHint"], true);
    assert_eq!(
        guide["inputSchema"]["properties"]["about"]["enum"],
        json!(["factory", "checks", "automation"])
    );

    let read = |about: &str| call(&bench, &mcp, "definition_guide", json!({"about": about}));
    for (about, part) in [
        ("factory", "`factories/feature/factory.yaml`"),
        ("checks", "`products/billing/product.yaml`"),
        ("automation", "overlap: skip"),
    ] {
        let answer = read(about);
        let text = text_of(&answer);
        assert!(text.contains(part), "{about}: {text}");
        assert!(text.contains("flab' check ."), "{about}: {text}");
    }
    assert_eq!(read("tools")["result"]["isError"], true);
    let arguments = json!({"about": "factory", "path": "/etc"});
    assert!(call(&bench, &mcp, "definition_guide", arguments)["error"].is_object());
    let operations = fs::read_to_string(bench.talk_dir(&own).join("operations.jsonl")).unwrap();
    assert_eq!(
        operations.matches("\"definition_guide\"").count(),
        4,
        "{operations}"
    );
    bench.let_go();
}

#[test]
fn an_agent_anywhere_else_doesnt_have_the_formats() {
    let (bench, _server, _, mcp) = kept_server(json!({"type": "empty"}));
    let tools = operations(&bench, &mcp);
    assert!(tools.iter().all(|tool| tool["name"] != "definition_guide"));
    let answer = call(
        &bench,
        &mcp,
        "definition_guide",
        json!({"about": "factory"}),
    );
    assert!(answer["error"].is_object(), "{answer}");
    bench.let_go();
}
