//! The change of each turn and of a conversation over HTTP: the patch is evidence of the
//! conversation, a tool doesn't get the list, and it goes with the private copy.

use flab_runner::talk;
use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

fn ready(server: &Server, conversation: &str) {
    wait_until("the end of the turn", || {
        let now = server.get(&format!("/api/conversations/{conversation}"));
        now["state"] == "ready" && now["waiting"] == json!([]) && now["turn"] != 0
    });
}

/// The evidence behind a reference.
fn evidence(server: &Server, reference: &Value) -> Value {
    let (conversation, rest) = reference["id"].as_str().unwrap().split_once('/').unwrap();
    server.get(&format!("/api/runs/{conversation}/evidence/{rest}"))
}

/// The patch behind a reference to evidence.
fn read(server: &Server, reference: &Value) -> String {
    evidence(server, reference)["patch"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn the_change_of_a_turn_is_evidence_and_goes_with_the_copy() {
    let change = "echo new > added.txt; echo more >> greeting.txt";
    let bench = Bench::talking(&json!([[{"run": change}]]));
    let server = bench.serve();
    let new = json!({"text": "Change it", "key": "a", "product": "shop"});
    let own = id(&server.post("/api/conversations", &new));
    ready(&server, &own);
    let folder = bench.talk_dir(&own);
    wait_until("the runner", || !talk::has_runner(&folder).unwrap());
    let path = format!("/api/conversations/{own}/changes");

    for query in ["", "?turn=1"] {
        let change = server.get(&format!("{path}{query}"));
        assert_eq!(change["files"][0]["path"], "added.txt", "{change}");
        assert_eq!(change["files"][0]["added"], 1, "{change}");
        assert_eq!(change["patch"]["kind"], "flab/evidence", "{change}");
        assert!(read(&server, &change["patch"]).contains("+new\n"));
        // All lines of a file that was changed, and of no other.
        let whole = change["whole"].as_object().unwrap();
        assert_eq!(
            whole.keys().collect::<Vec<_>>(),
            ["greeting.txt"],
            "{change}"
        );
        let lines = evidence(&server, &whole["greeting.txt"]);
        assert_eq!(lines["name"], "greeting.txt", "{lines}");
        assert!(
            lines["text"].as_str().unwrap().ends_with("\nmore\n"),
            "{lines}"
        );
    }
    let none = server.get(&format!("{path}?turn=9"));
    assert_eq!(none["missing"], "there is no turn 9");
    assert_eq!(server.request("GET", &format!("{path}?of=x"), None).0, 400);

    // A tool doesn't get it, also not with the rights that let it read the patch.
    let (status, key) = server.sign_in(&bench.code());
    assert_eq!(status, 200);
    let key = format!("Bearer {}", key["key"].as_str().unwrap());
    let host = format!("localhost:{}", server.port());
    let headers = [
        ("Host", host.as_str()),
        ("Authorization", &key),
        ("Flab-Claimed-Tool", "board"),
    ];
    let (status, answer) = server.send("GET", &path, &headers, None);
    assert_eq!(status, 403, "{answer}");

    let remove = format!("/api/conversations/{own}/remove-copy");
    let look = server.post(&remove, &json!({}));
    let done = server.post(&remove, &json!({"sure": look["sure"]}));
    assert_eq!(done["done"], true, "{done}");
    assert!(!folder.join("trees.git").exists());
    let all = server.get(&path);
    assert!(read(&server, &all["patch"]).contains("+new\n"), "{all}");
    assert!(all["whole"].is_null(), "{all}");
    let turn = server.get(&format!("{path}?turn=1"));
    assert!(turn["patch"].is_null(), "{turn}");
    let missing = turn["missing"].as_str().unwrap();
    assert!(missing.contains("copy was removed"), "{missing}");
}
