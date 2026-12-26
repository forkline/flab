//! Panels through the API: what a query says about real runs, and what Flab makes of the file.

use serde_json::{Value, json};

use crate::bench::{Bench, Server};
use crate::tools::{ready, serve};

fn ask(server: &Server, query: &Value) -> Value {
    let body = json!({"query": query, "time_zone": "Europe/Madrid"});
    server.post("/api/query", &body)
}

#[test]
fn a_query_about_runs_work_and_shared_things() {
    let bench = Bench::simple();
    let server = bench.serve();
    // Nothing is known, but nothing was used either.
    let total = json!({"from": "flab/run", "measure": {"sum": "tokens"}});
    assert_eq!(
        ask(&server, &total),
        json!({"rows": [{"data": {"tokens": 0}}], "more": 0, "missing": []})
    );

    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let by_state = json!({"from": "flab/run", "group": "state"});
    let answer = ask(&server, &by_state);
    assert_eq!(
        answer["rows"][0]["data"],
        json!({"state": "waiting", "count": 1})
    );
    let by_product =
        json!({"from": "flab/run", "where": {"product": ["shop"]}, "group": "product"});
    let answer = ask(&server, &by_product);
    assert_eq!(answer["rows"][0]["ref"]["kind"], "flab/product");
    assert_eq!(answer["rows"][0]["data"]["product"], "shop");
    let answer = ask(&server, &json!({"from": "flab/run", "since": "1d"}));
    assert_eq!(answer["rows"][0]["ref"]["id"], run);
    assert_eq!(answer["rows"][0]["data"]["title"], "Answer right");
    assert_eq!(answer["rows"][0]["data"]["factory"], "feature");
    let answer = ask(
        &server,
        &json!({"from": "flab/work", "where": {"state": "open"}}),
    );
    assert_eq!(answer["rows"][0]["ref"]["kind"], "flab/work");
    let answer = ask(&server, &json!({"from": "flab/product"}));
    assert_eq!(answer["rows"][0]["data"]["runs"], 1);

    for mood in ["calm", "calm", "late"] {
        server.post("/api/records/acme/note", &json!({"data": {"mood": mood}}));
    }
    let answer = ask(&server, &json!({"from": "acme/note", "group": "mood"}));
    assert_eq!(
        answer["rows"][0]["data"],
        json!({"mood": "calm", "count": 2})
    );
    let answer = ask(&server, &json!({"from": "acme/note", "group": "mod"}));
    assert_eq!(answer["missing"], json!(["mod"]));
}

#[test]
fn a_query_that_makes_no_sense_is_explained() {
    let bench = Bench::simple();
    let server = bench.serve();
    for (body, expected) in [
        (
            json!({"query": {"from": "flab/run", "group": "factroy"}}),
            "A `flab/run` has no field `factroy`. Did you mean `factory`?",
        ),
        (
            json!({"query": {"from": "pods"}}),
            "There is no kind or command `pods`.",
        ),
        (
            json!({"query": {"from": "flab/run"}, "time_zone": "Europe/Atlantis"}),
            "there is no time zone \"Europe/Atlantis\"",
        ),
    ] {
        let (status, answer) = server.request("POST", "/api/query", Some(&body));
        assert_eq!(status, 400, "{answer}");
        let said = answer["error"].as_str().unwrap();
        assert!(said.starts_with(expected), "{said}");
    }
}

#[test]
fn a_panel_is_a_tool_like_any_other() {
    let bench = Bench::simple();
    let yaml = "kind: tool\ntitle: By state\nquery: { from: flab/run, group: state }\nshow: bars\n";
    bench.write("flab/tools/by-state/extension.yaml", yaml);
    let server = serve(&bench);
    let made = ready(&server, "by-state");
    assert_eq!(made["reads"], json!(["flab/run"]));
    let flab = bench.path("flab").to_str().unwrap().to_owned();
    let checked = bench.flab_json(&["check", &flab]);
    assert_eq!(checked["problems"], json!([]));

    bench.write(
        "flab/tools/by-state/extension.yaml",
        &yaml.replace("group: state", "group: stat"),
    );
    let refused = bench.try_flab(&["check", &flab, "--json"]);
    assert!(!refused.status.success());
    let said: Value = serde_json::from_slice(&refused.stdout).unwrap();
    let problem = &said["problems"][0];
    assert_eq!(problem["line"], 3);
    assert_eq!(problem["fix"], "Did you mean `state`?");
}
