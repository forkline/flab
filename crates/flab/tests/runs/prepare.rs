//! The commands that a product names to prepare a private copy: who can allow them, that nothing
//! runs without that, and the branch that a copy starts from.

use std::fs;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};

const ALLOW: &str = "/api/products/shop/prepare/allow";

/// Writes the command into the product, in the place of the one before.
fn prepares(bench: &Bench, command: &str) {
    let path = "flab/products/shop/product.yaml";
    let text = fs::read_to_string(bench.path(path)).unwrap();
    let mut lines: Vec<_> = text
        .lines()
        .filter(|line| !line.starts_with("prepare:"))
        .map(str::to_owned)
        .collect();
    lines.push(format!("prepare: {{ commands: [{}] }}", json!(command)));
    bench.write(path, &(lines.join("\n") + "\n"));
}

fn asked(server: &Server) -> Value {
    server.get("/api/products/shop/place")["prepare"].clone()
}

fn allow(server: &Server, page: &Page) {
    let content = asked(server)["content"].clone();
    let (status, answer) = page.post(ALLOW, None, &json!({"content": content}));
    assert_eq!(status, 200, "{answer}");
}

fn about_shop(key: &str) -> Value {
    json!({"text": "Go", "key": key, "product": "shop"})
}

fn wait_for_turn(server: &Server, conversation: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("a turn of {conversation} to end"), || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["state"] == "ready" && last["turn"] == 1
    });
    last
}

fn wait_for_unprepared(server: &Server, conversation: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{conversation} to wait"), || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["unprepared"].is_object() && last["runner"] == false
    });
    last["unprepared"].clone()
}

fn talking() -> Bench {
    let turn = json!([{"say": "ok"}]);
    Bench::talking(&json!([turn.clone(), turn]))
}

#[test]
fn only_a_person_allows_them_and_nothing_runs_without() {
    let bench = talking();
    prepares(&bench, "echo ran > ../ran");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let before = asked(&server);
    assert_eq!(before["allowed"], false);
    assert_eq!(before["commands"], json!(["echo ran > ../ran"]));
    let yes = json!({"content": before["content"]});

    // Neither with the token, which programs and agents can have, nor for a tool.
    let (status, answer) = server.request("POST", ALLOW, Some(&yes));
    assert_eq!(status, 403, "{answer}");
    assert_eq!(
        answer["error"],
        "only a person can allow a command, on Flab's page"
    );
    let (status, answer) = page.post(ALLOW, Some("board"), &yes);
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post(ALLOW, None, &json!({"content": "what I didn't see"}));
    assert_eq!(status, 409, "{answer}");
    assert_eq!(asked(&server)["allowed"], false);

    // Neither a conversation nor a run begins without the yes.
    let (status, answer) = server.request("POST", "/api/conversations", Some(&about_shop("a")));
    assert_eq!(status, 403, "{answer}");
    assert_eq!(server.get("/api/conversations")["conversations"], json!([]));
    let refusal = bench.refusal(&["run", "shop", "Answer right"]);
    assert!(refusal.contains("aren't allowed"), "{refusal}");

    allow(&server, &page);
    assert_eq!(asked(&server)["allowed"], true);
    let made = server.post("/api/conversations", &about_shop("a"));
    wait_for_turn(&server, &id(&made));
    assert!(bench.talk_dir(&id(&made)).join("ran").is_file());

    // A run records them.
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let record = fs::read(bench.run_dir(&run).join("run.json")).unwrap();
    let record: Value = serde_json::from_slice(&record).unwrap();
    assert_eq!(record["prepare"]["commands"], before["commands"]);

    // Changed text asks again, and shows what was allowed.
    prepares(&bench, "echo more > ../more");
    let now = asked(&server);
    assert_eq!(now["allowed"], false);
    assert_eq!(now["before"]["commands"], before["commands"]);
    let (status, answer) = server.request("POST", "/api/conversations", Some(&about_shop("b")));
    assert_eq!(status, 403, "{answer}");

    // A conversation can go on without.
    let mut without = about_shop("c");
    without["place"] = json!({"type": "copy", "unprepared": true});
    let made = server.post("/api/conversations", &without);
    wait_for_turn(&server, &id(&made));
    assert!(!bench.talk_dir(&id(&made)).join("more").exists());

    // And a yes can be taken back.
    allow(&server, &page);
    let (status, _) = page.post("/api/products/shop/prepare/withdraw", None, &json!({}));
    assert_eq!(status, 200);
    assert_eq!(asked(&server)["allowed"], false);
}

#[test]
fn a_failed_command_is_tried_again_only_as_it_is_allowed_now() {
    let bench = talking();
    prepares(&bench, "echo broken; exit 1");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    allow(&server, &page);
    let made = id(&server.post("/api/conversations", &about_shop("a")));
    let unprepared = wait_for_unprepared(&server, &made);
    assert_eq!(unprepared["command"], "echo broken; exit 1");
    assert_eq!(unprepared["output"], "broken\n");

    let path = format!("/api/conversations/{made}/prepare");
    let again = json!({"without": false});
    let (status, answer) = server.request("POST", &path, Some(&again));
    assert_eq!(status, 403, "{answer}");

    // The product was repaired meanwhile, and that has to be allowed first.
    prepares(&bench, "echo fixed > ../fixed");
    let (status, answer) = page.post(&path, None, &again);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["result"], "asks");
    assert_eq!(
        answer["prepare"]["commands"],
        json!(["echo fixed > ../fixed"])
    );
    assert!(!bench.talk_dir(&made).join("fixed").exists());

    allow(&server, &page);
    let (status, answer) = page.post(&path, None, &again);
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("goes")),
        "{answer}"
    );
    wait_for_turn(&server, &made);
    assert!(bench.talk_dir(&made).join("fixed").is_file());
}

#[test]
fn a_branch_of_a_remote_is_named_as_one_and_nothing_runs_by_itself_on_it() {
    let bench = talking();
    bench.git("shop", &["branch", "mine"]);
    let main = bench.git("shop", &["rev-parse", "--abbrev-ref", "HEAD"]);
    bench.git("shop", &["checkout", "--quiet", "-b", "theirs"]);
    bench.write("shop/greeting.txt", "theirs\n");
    bench.git("shop", &["commit", "--quiet", "--all", "--message=Theirs"]);
    bench.git(
        "shop",
        &["update-ref", "refs/remotes/origin/theirs", "HEAD"],
    );
    bench.git("shop", &["checkout", "--quiet", main.trim()]);
    bench.git("shop", &["branch", "--quiet", "-D", "theirs"]);
    prepares(&bench, "cat greeting.txt > ../ran");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    allow(&server, &page);

    let place = server.get("/api/products/shop/place");
    let branches = place["branches"].as_array().unwrap();
    let branch = |name: &str| {
        let mut all = branches.iter();
        all.find(|one| one["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {place}"))
    };
    assert_eq!(branch("mine").get("remote"), None);
    let theirs = branch("origin/theirs");
    assert_eq!(theirs["remote"], true);

    let mut new = about_shop("a");
    new["place"] = json!({"type": "copy", "commit": theirs["commit"]});
    let made = id(&server.post("/api/conversations", &new));
    let unprepared = wait_for_unprepared(&server, &made);
    assert_eq!(unprepared.get("command"), None);
    assert!(
        unprepared["reason"]
            .as_str()
            .unwrap()
            .contains("none of your own branches"),
        "{unprepared}"
    );
    assert!(!bench.talk_dir(&made).join("ran").exists());

    let path = format!("/api/conversations/{made}/prepare");
    let (status, answer) = page.post(&path, None, &json!({"without": false}));
    assert_eq!(status, 200, "{answer}");
    wait_for_turn(&server, &made);
    let ran = fs::read_to_string(bench.talk_dir(&made).join("ran")).unwrap();
    assert_eq!(ran, "theirs\n");
}
