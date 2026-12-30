//! Tickets from connections: who may set one up and allow it, how all are asked at once, and what a
//! provider can't do to the others.
//!
//! Every provider here is a small script that ends by itself, also if Flab doesn't end it.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::thread::scope;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};

const ONE: &str = r#"echo '{"ticket":{"id":"1","title":"One","url":"https://example.com/1","state":"open"}}'
"#;

/// Waits for a file, and gives up after 20 seconds.
const WAIT: &str = "for i in $(seq 3000); do test -e \"$HOME/go\" && break; sleep 0.02; done\n";

/// A connector whose command is `bash tickets.sh`, followed by its settings.
fn connector(bench: &Bench, name: &str, script: &str) {
    let text = format!(
        "kind: connector\ntitle: The {name}\nprovides:\n  flab/ticket: \
         {{ run: [bash, tickets.sh, \"from={{from}}\"], megabytes: 1 }}\n\
         settings: {{ from: {{ title: From, optional: true }} }}\n"
    );
    bench.write(&format!("flab/connectors/{name}/extension.yaml"), &text);
    bench.write(&format!("flab/connectors/{name}/tickets.sh"), script);
}

/// A connector, and a connection with the same name.
pub fn connection(bench: &Bench, name: &str, script: &str) {
    connector(bench, name, script);
    set_up(bench, name, name, "");
}

fn set_up(bench: &Bench, name: &str, uses: &str, from: &str) {
    let settings = json!({ "from": from });
    let text = format!("uses: {uses}\ntitle: My {name}\nsettings: {settings}\n");
    bench.write(&format!("flab/connections/{name}.yaml"), &text);
}

fn path(name: &str, what: &str) -> String {
    format!("/api/connections/{name}/{what}")
}

fn question(server: &Server, name: &str) -> Value {
    server.get(&path(name, "question"))
}

fn allow(page: &Page, name: &str, question: &Value) -> (u16, Value) {
    let body = json!({"content": question["content"]});
    page.post(&path(name, "allow"), None, &body)
}

/// Has a person allow these as they are now.
pub fn allowed(bench: &Bench, server: &Server, names: &[&str]) {
    let page = Page::open(bench, server);
    for name in names {
        let question = question(server, name);
        assert_eq!(
            allow(&page, name, &question),
            (200, json!({})),
            "{question}"
        );
    }
}

fn look(server: &Server) -> Value {
    server.post("/api/connections/look", &json!({}))
}

/// What there is of one connection now.
fn about(server: &Server, name: &str) -> Value {
    let look = look(server);
    let mut all = look["connections"].as_array().unwrap().iter();
    let found = all.find(|one| one["name"] == name);
    found
        .cloned()
        .unwrap_or_else(|| panic!("no {name}: {look}"))
}

pub fn wait_for(server: &Server, name: &str, state: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{name} to be {state}"), || {
        last = about(server, name);
        last["state"] == state && last["asking"] == false
    });
    last
}

fn tickets(server: &Server, query: &Value) -> Value {
    let mut query = query.clone();
    query["from"] = json!("flab/ticket");
    server.post("/api/query", &json!({"query": query}))
}

fn titles(answer: &Value) -> Vec<&str> {
    let rows = answer["rows"].as_array().unwrap().iter();
    rows.map(|row| row["data"]["title"].as_str().unwrap())
        .collect()
}

#[test]
fn nothing_is_asked_until_a_person_allowed_it() {
    let bench = Bench::simple();
    connection(&bench, "work", &format!("touch \"$HOME/ran\"\n{ONE}"));
    let server = bench.serve();
    assert_eq!(about(&server, "work")["state"], "asks");
    assert_eq!(titles(&tickets(&server, &json!({}))), [""; 0]);

    let asked = question(&server, "work");
    assert_eq!(asked["text"], "bash tickets.sh from=");
    assert_eq!(asked["folder"], json!(bench.path("flab/connectors/work")));
    assert!(asked["files"]["tickets.sh"].as_str().unwrap().contains(ONE));

    // Everyone else could say yes to their own question.
    let content = json!({"content": asked["content"]});
    let to = path("work", "allow");
    assert_eq!(server.request("POST", &to, Some(&content)).0, 403);
    let page = Page::open(&bench, &server);
    assert_eq!(page.post(&to, Some("flab/board"), &content).0, 403);
    assert_eq!(about(&server, "work")["state"], "asks");
    assert!(!bench.path("home/ran").exists());

    assert_eq!(allow(&page, "work", &asked).0, 200);
    let now = wait_for(&server, "work", "ready");
    assert_eq!(
        (&now["count"], &now["title"]),
        (&json!(1), &json!("My work"))
    );
    assert_eq!(question(&server, "work"), Value::Null);
    let answer = tickets(&server, &json!({}));
    assert_eq!(titles(&answer), ["One"]);
    assert_eq!(
        answer["rows"][0]["ref"],
        json!({"connection": "work", "kind": "flab/ticket", "id": "1"})
    );
    // It is private, and not in the Flab repository.
    let file = bench.data().join("approvals/connections/work.json");
    assert!(file.exists());
    let changed = bench.git("flab", &["status", "--porcelain", "--untracked-files=all"]);
    assert!(!changed.contains("approvals"), "{changed}");

    // Its tickets go away with the permission.
    assert_eq!(
        page.post(&path("work", "withdraw"), None, &json!({})).0,
        200
    );
    assert_eq!(about(&server, "work")["state"], "asks");
    assert_eq!(titles(&tickets(&server, &json!({}))), [""; 0]);
}

/// A server on this computer with one page of tickets. It ends with the test.
fn tasks_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let page = json!({"total": 1, "more": false, "issues": [{"key": "SHOP-1",
            "title": "From a component", "link": "https://example.com/1", "done": false}]});
        let page = page.to_string();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut asked = [0; 4096];
            let _ = stream.read(&mut asked);
            let _ = write!(
                stream,
                "HTTP/1.1 200 Fine\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{page}",
                page.len()
            );
        }
    });
    address
}

#[test]
fn a_connector_in_webassembly_gives_tickets() {
    let bench = Bench::simple();
    let rust = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks/rust");
    let file = fs::read_to_string(rust.join("extension.yaml")).unwrap();
    bench.write("flab/connectors/tasks/extension.yaml", &file);
    let component = bench.path("flab/connectors/tasks/main.wasm");
    fs::copy(rust.join("main.wasm"), component).unwrap();
    let settings = json!({"server": tasks_server(), "project": "shop"});
    let text = format!("uses: tasks\ntitle: My tasks\nsettings: {settings}\n");
    bench.write("flab/connections/tasks.yaml", &text);
    let server = bench.serve();

    // It reads one server without a token, so it needs no yes.
    wait_for(&server, "tasks", "ready");
    assert_eq!(titles(&tickets(&server, &json!({}))), ["From a component"]);

    // One that changes things needs one, and nobody can read what it does.
    bench.write(
        "flab/connectors/tasks/extension.yaml",
        &format!("{file}changes: true\n"),
    );
    assert_eq!(about(&server, "tasks")["state"], "asks");
    let asked = question(&server, "tasks");
    let said = asked["says"].to_string();
    assert!(said.contains("This is compiled code"), "{said}");
    allowed(&bench, &server, &["tasks"]);
    wait_for(&server, "tasks", "ready");
}

#[test]
fn another_command_or_connector_asks_again_and_a_new_version_does_not() {
    let bench = Bench::simple();
    connection(&bench, "work", ONE);
    let server = bench.serve();
    allowed(&bench, &server, &["work"]);
    wait_for(&server, "work", "ready");
    let asks_with = |what: &str| {
        assert_eq!(about(&server, "work")["state"], "asks", "{what}");
        assert_eq!(titles(&tickets(&server, &json!({}))), [""; 0], "{what}");
        let changes = question(&server, "work")["changes"].to_string();
        assert!(changes.contains(what), "{what}: {changes}");
        allowed(&bench, &server, &["work"]);
        assert_ne!(about(&server, "work")["state"], "asks", "{what}");
    };

    // It had the person's whole account before, so another version of it can't do more.
    bench.write("flab/connectors/work/tickets.sh", &format!("# New\n{ONE}"));
    let file = "flab/connectors/work/extension.yaml";
    let text = fs::read_to_string(bench.path(file)).unwrap();
    bench.write(file, &text.replace("megabytes: 1", "megabytes: 2"));
    assert_eq!(question(&server, "work"), Value::Null);
    wait_for(&server, "work", "ready");
    set_up(&bench, "work", "work", "somewhere");
    asks_with("+run: bash tickets.sh from=somewhere");
    connector(&bench, "other", ONE);
    set_up(&bench, "work", "other", "somewhere");
    assert_eq!(about(&server, "work")["state"], "asks");
    allowed(&bench, &server, &["work"]);

    // A title is no part of it.
    let file = "flab/connections/work.yaml";
    let text = fs::read_to_string(bench.path(file)).unwrap();
    bench.write(file, &text.replace("My work", "Other title"));
    assert_eq!(wait_for(&server, "work", "ready")["title"], "Other title");

    // Another connection with the same command is its own question.
    set_up(&bench, "twin", "other", "somewhere");
    assert_eq!(about(&server, "twin")["state"], "asks");

    // What was seen before it changed can't be allowed.
    let asked = question(&server, "twin");
    bench.write("flab/connectors/other/tickets.sh", "echo changed\n");
    let page = Page::open(&bench, &server);
    assert_eq!(allow(&page, "twin", &asked).0, 409);
}

#[test]
fn a_setting_is_one_word_whatever_is_in_it() {
    let say = r#"printf '{"note":"%s words: ' "$#"; printf '%s' "$1" | base64 -w0; echo '"}'"#;
    let bench = Bench::simple();
    connection(&bench, "work", say);
    let server = bench.serve();
    let evil = bench.path("evil");
    for hostile in [
        "--all -f @file".to_owned(),
        format!("x; touch {0} $(touch {0}) `touch {0}`", evil.display()),
        "{from} {other}".to_owned(),
        "' \" \\ * ~ $HOME".to_owned(),
    ] {
        set_up(&bench, "work", "work", &hostile);
        allowed(&bench, &server, &["work"]);
        let note = wait_for(&server, "work", "ready")["notes"][0].clone();
        let expected = bench.path("expected");
        fs::write(&expected, format!("from={hostile}")).unwrap();
        let encoded = bench.command("base64").arg("-w0").arg(&expected).output();
        let encoded = String::from_utf8(encoded.unwrap().stdout).unwrap();
        assert_eq!(note, format!("1 words: {encoded}"), "{hostile}");
    }
    assert!(!evil.exists());
}

#[test]
fn a_bad_provider_holds_up_nobody() {
    let bench = Bench::simple();
    connection(&bench, "good", ONE);
    connection(
        &bench,
        "slow",
        &format!("{WAIT}{}", ONE.replace("/1", "/slow")),
    );
    connection(&bench, "fails", "echo 'it broke' >&2; exit 3\n");
    connection(
        &bench,
        "says",
        "echo '{\"problem\":\"Not signed in.\",\"todo\":\"Sign in.\"}'; exit 1\n",
    );
    // It would end by itself after 3 MB.
    connection(&bench, "huge", "head -c 3000000 /dev/zero | tr '\\0' x\n");
    connection(
        &bench,
        "nonsense",
        &format!("echo '<html>'; echo '{{}}'\n{ONE}").replace("/1", "/n"),
    );
    bench.write(
        "flab/connections/wrong.yaml",
        "uses: nobody\ntitle: Wrong\n",
    );
    let server = bench.serve();
    let all = ["good", "slow", "fails", "says", "huge", "nonsense"];
    allowed(&bench, &server, &all);

    assert_eq!(wait_for(&server, "good", "ready")["count"], 1);
    let nonsense = wait_for(&server, "nonsense", "ready");
    assert_eq!(
        (&nonsense["count"], &nonsense["left_out"]),
        (&json!(1), &json!(2))
    );
    let fails = wait_for(&server, "fails", "failed");
    assert!(
        fails["problem"].as_str().unwrap().contains("it broke"),
        "{fails}"
    );
    let says = wait_for(&server, "says", "failed");
    assert_eq!(
        (&says["problem"], &says["todo"]),
        (&json!("Not signed in."), &json!("Sign in."))
    );
    let huge = wait_for(&server, "huge", "failed");
    assert!(huge["problem"].as_str().unwrap().contains("1 MB"), "{huge}");
    let wrong = about(&server, "wrong");
    assert_eq!(wrong["state"], "broken");
    assert!(
        wrong["problem"].as_str().unwrap().contains("nobody"),
        "{wrong}"
    );

    // The slow one still runs, and everything else is there.
    let slow = about(&server, "slow");
    assert_eq!(
        (&slow["state"], &slow["asking"]),
        (&json!("asking"), &json!(true))
    );
    let answer = tickets(&server, &json!({}));
    assert_eq!(titles(&answer), ["One", "One"]);
    // Whoever reads tickets learns that some are missing, and not why.
    let told = answer["connections"].as_array().unwrap();
    assert_eq!(told.len(), 7);
    let known =
        json!({"name": "fails", "title": "My fails", "state": "failed", "count": 0, "more": 0});
    assert_eq!(told[0], known);

    fs::write(bench.path("home/go"), "").unwrap();
    wait_for(&server, "slow", "ready");
    assert_eq!(titles(&tickets(&server, &json!({}))).len(), 3);
}

#[test]
fn many_who_ask_at_once_make_it_run_once() {
    let bench = Bench::simple();
    connection(
        &bench,
        "work",
        &format!("echo ran >> \"$HOME/runs\"\n{WAIT}{ONE}"),
    );
    let server = bench.serve();
    allowed(&bench, &server, &["work"]);
    scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| tickets(&server, &json!({"where": {"state": "open"}})));
            scope.spawn(|| look(&server));
        }
    });
    fs::write(bench.path("home/go"), "").unwrap();
    wait_for(&server, "work", "ready");
    for _ in 0..3 {
        assert_eq!(titles(&tickets(&server, &json!({}))), ["One"]);
    }
    let runs = || {
        fs::read_to_string(bench.path("home/runs"))
            .unwrap()
            .lines()
            .count()
    };
    assert_eq!(runs(), 1);

    // A person can ask for it again.
    wait_until("another run", || {
        server.post("/api/connections/look", &json!({"again": true}));
        runs() > 1
    });
}

#[test]
fn a_page_hears_of_news_without_asking_all_the_time() {
    let bench = Bench::simple();
    connection(&bench, "work", &format!("{WAIT}{ONE}"));
    let server = bench.serve();
    allowed(&bench, &server, &["work"]);
    let first = look(&server);
    assert_eq!(first["connections"][0]["asking"], true);
    let seen = json!({"seen": first["stamp"]});
    let next = scope(|scope| {
        let next = scope.spawn(|| server.post("/api/connections/look", &seen));
        fs::write(bench.path("home/go"), "").unwrap();
        next.join().unwrap()
    });
    // It waited for the end of the command, or for as long as it waits at most.
    assert!(
        next["stamp"] != first["stamp"] || next["connections"][0]["asking"] == true,
        "{next}"
    );
    wait_for(&server, "work", "ready");
}

#[test]
fn a_ticket_that_two_connections_give_is_shown_once() {
    let bench = Bench::simple();
    let more = ONE
        .replace("One", "Two")
        .replace("/1", "/2")
        .replace("\"1\"", "\"2\"");
    connection(&bench, "a", ONE);
    connection(&bench, "b", &format!("{ONE}{more}"));
    let server = bench.serve();
    allowed(&bench, &server, &["a", "b"]);
    wait_for(&server, "a", "ready");
    wait_for(&server, "b", "ready");
    let answer = tickets(&server, &json!({}));
    assert_eq!(titles(&answer), ["One", "Two"]);
    assert_eq!(answer["rows"][0]["data"]["connection"], "a");
    // Whoever wants only one connection gets all of it.
    let only = tickets(&server, &json!({"where": {"connection": "b"}}));
    assert_eq!(titles(&only), ["One", "Two"]);
    assert_eq!(only["rows"][0]["data"]["connection"], "b");
}

#[test]
fn a_tool_reads_tickets_and_nothing_else() {
    let bench = Bench::simple();
    let text = r#"echo '{"ticket":{"id":"1","title":"One","url":"https://example.com/1","state":"open","text":"Do it"}}'"#;
    connection(&bench, "work", text);
    let server = bench.serve();
    allowed(&bench, &server, &["work"]);
    wait_for(&server, "work", "ready");
    let page = Page::open(&bench, &server);
    let tool = Some("flab/board");
    let query = json!({"query": {"from": "flab/ticket"}});
    assert_eq!(page.post("/api/query", tool, &query).0, 200);
    let ticket = page.post(&path("work", "ticket"), tool, &json!({"id": "1"}));
    assert_eq!((ticket.0, &ticket.1["text"]), (200, &json!("Do it")));
    assert_eq!(
        page.post(&path("work", "ticket"), tool, &json!({"id": "2"}))
            .0,
        404
    );

    let new = json!({"connection": {"uses": "work", "title": "Mine"}, "base": null, "agree": null});
    for (what, body) in [
        ("look", json!({})),
        ("work/allow", json!({"content": "x"})),
        ("work/withdraw", json!({})),
        ("work/mine", json!({"do": "off", "base": null})),
        (
            "work/share",
            json!({"ticks": [], "base": null, "agree": null}),
        ),
        ("mine/save", new.clone()),
        (
            "mine/would-allow",
            json!({"connection": new["connection"], "base": null}),
        ),
    ] {
        let path = format!("/api/connections/{what}");
        assert_eq!(page.post(&path, tool, &body).0, 403, "{what}");
    }
    // A program with Flab's token can look and take back, and not allow or change.
    for (what, body) in [
        ("mine", json!({"do": "off", "base": null})),
        ("share", json!({"ticks": [], "base": null, "agree": null})),
    ] {
        let status = server.request("POST", &path("work", what), Some(&body)).0;
        assert_eq!(status, 403, "{what}");
    }
    assert_eq!(
        server.request("POST", &path("mine", "save"), Some(&new)).0,
        403
    );
    assert_eq!(
        server
            .request("POST", &path("work", "withdraw"), Some(&json!({})))
            .0,
        200
    );
    assert_eq!(about(&server, "work")["state"], "asks");
}

#[test]
fn a_person_sets_one_up_in_the_form() {
    let bench = Bench::simple();
    connector(&bench, "tracker", ONE);
    bench.commit("flab");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let known = server.get("/api/connections");
    assert_eq!(known["connections"], json!([]));
    let names: Vec<_> = known["connectors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| &one["name"])
        .collect();
    assert!(
        names.contains(&&json!("github")) && names.contains(&&json!("tracker")),
        "{known}"
    );

    let save = |name: &str, body: &Value| page.post(&path(name, "save"), None, body);
    let new = json!({
        "connection": {"uses": "tracker", "title": "Work", "settings": {"from": "here: #1"}},
        "base": null, "agree": null,
    });
    // The form says what it may do before anything is written, and saving is the yes to that.
    let wanted = json!({"connection": new["connection"], "base": null});
    let ask = |body: &Value| page.post(&path("work", "would-allow"), None, body);
    let (status, shown) = ask(&wanted);
    assert_eq!((status, &shown["asks_after"]), (200, &json!(false)));
    let shown = &shown["question"];
    let command = shown["text"].as_str().unwrap();
    assert!(command.contains("here: #1"), "{shown:#}");
    assert_eq!(server.get("/api/connections")["connections"], json!([]));
    let mut mistaken = wanted.clone();
    mistaken["connection"]["settings"] = json!({"nothing": "x"});
    assert_eq!(ask(&mistaken).0, 400);
    // What the form didn't show isn't allowed by saving it.
    let mut other = new.clone();
    other["saw"] = json!("something else");
    assert_eq!(save("other", &other).0, 200);
    assert_ne!(question(&server, "other"), Value::Null);
    assert_eq!(about(&server, "other")["state"], "asks");
    let known = server.get("/api/connections")["connections"][0].clone();
    let gone = json!({"connection": null, "base": known["base"], "agree": null});
    assert_eq!(save("other", &gone).0, 200);

    // What is set in the page is the person's first, and nothing is written into the repository.
    let mut new = new;
    new["saw"] = shown["content"].clone();
    assert_eq!(save("work", &new), (200, json!({"result": "kept"})));
    assert!(!bench.path("flab/connections").exists());
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    // A person set it up, so nothing asks them again.
    assert_eq!(question(&server, "work"), Value::Null);
    assert_ne!(about(&server, "work")["state"], "asks");

    // It is there now, so whoever thinks that it isn't doesn't replace it.
    assert_eq!(save("work", &new).0, 409);
    let known = server.get("/api/connections")["connections"][0].clone();
    assert_eq!(known["allowed"], true);

    let share = |body: &Value| page.post(&path("work", "share"), None, body);
    let mut to_file = json!({"ticks": ["from"], "base": known["base"], "agree": null});
    let (status, plan) = share(&to_file);
    assert_eq!((status, &plan["result"]), (200, &json!("plan")), "{plan}");
    let plan = &plan["plan"];
    assert_eq!(
        plan["files"],
        json!([{"path": "connections/work.yaml", "what": "new"}])
    );
    assert_eq!(plan["commits"], json!(["Add the connection work"]));
    assert!(!bench.path("flab/connections").exists());

    // Other ticks than those in the plan aren't written.
    let mut other = to_file.clone();
    other["agree"] = plan["agree"].clone();
    other["ticks"] = json!([]);
    assert_eq!(share(&other).1["result"], "plan");
    assert!(!bench.path("flab/connections").exists());

    to_file["agree"] = plan["agree"].clone();
    assert_eq!(share(&to_file).1["result"], "done");
    let text = fs::read_to_string(bench.path("flab/connections/work.yaml")).unwrap();
    let diff = plan["diff"].as_str().unwrap();
    assert!(
        text.lines()
            .all(|line| diff.contains(&format!("\n+{line}"))),
        "{diff}"
    );
    assert_eq!(
        bench.git("flab", &["log", "-1", "--format=%s"]),
        "Add the connection work"
    );
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    // It says the same as before, so nobody is asked again, and nothing is left only here.
    assert_eq!(question(&server, "work"), Value::Null);
    assert!(!bench.data().join("connections/work.yaml").exists());

    let known = server.get("/api/connections")["connections"][0].clone();
    let mut gone = json!({"connection": null, "base": known["base"], "agree": null});
    gone["agree"] = save("work", &gone).1["plan"]["agree"].clone();
    assert_eq!(save("work", &gone).1["result"], "done");
    assert!(!bench.path("flab/connections/work.yaml").exists());
    // One with the same name later is another one.
    assert!(
        !bench
            .data()
            .join("approvals/connections/work.json")
            .exists()
            || !fs::read_to_string(bench.data().join("approvals/connections/work.json"))
                .unwrap()
                .contains("content")
    );

    for (name, connection) in [
        ("../evil", json!({"uses": "tracker", "title": "Work"})),
        ("work", json!({"uses": "nobody", "title": "Work"})),
        (
            "work",
            json!({"uses": "tracker", "title": "Work", "settings": {"to": "x"}}),
        ),
        (
            "work",
            json!({"uses": "tracker", "title": "Work", "settings": {"from": "a\nb"}}),
        ),
    ] {
        let name = name.replace('/', "%2F");
        let body = json!({"connection": connection, "base": null, "agree": null});
        assert_eq!(save(&name, &body).0, 400, "{body}");
    }
}

#[test]
fn the_page_looks_at_agents_and_waits_for_news() {
    let bench = Bench::simple();
    let script =
        format!("{WAIT}echo '{{\"agent\":{{\"id\":\"a\",\"title\":\"A\",\"state\":\"done\"}}}}'\n");
    bench.write(
        "flab/connectors/it/extension.yaml",
        "kind: connector\ntitle: It\nprovides:\n  flab/agent: { run: [bash, agents.sh] }\n",
    );
    bench.write("flab/connectors/it/agents.sh", &script);
    bench.write("flab/connections/it.yaml", "uses: it\ntitle: It\n");
    let server = bench.serve();
    allowed(&bench, &server, &["it"]);

    let look = |body: Value| server.post("/api/agents/look", &body);
    let first = look(json!({}));
    assert_eq!(first["connections"][0]["asking"], true, "{first}");
    assert_eq!(first["agents"], json!([]));
    let next = scope(|threads| {
        let waits = threads.spawn(|| look(json!({"seen": first["stamp"]})));
        bench.write("home/go", "");
        waits.join().unwrap()
    });
    assert_ne!(next["stamp"], first["stamp"], "{next}");
    let done = if next["connections"][0]["asking"] == true {
        look(json!({"seen": next["stamp"]}))
    } else {
        next
    };
    assert_eq!(done["agents"][0]["title"], "A", "{done}");
    assert_eq!(done["agents"][0]["ref"]["connection"], "it");
}

#[test]
fn a_query_and_one_ticket_have_the_facts_and_those_that_flab_adds() {
    let bench = Bench::simple();
    let line = |id: u64, more: Value| {
        let mut ticket = json!({
            "id": id.to_string(), "title": format!("T{id}"), "state": "open",
            "url": format!("https://example.com/{id}"),
        });
        for (name, value) in more.as_object().unwrap() {
            ticket[name] = value.clone();
        }
        format!("echo '{}'\n", json!({ "ticket": ticket }))
    };
    let change =
        json!({"id": "c", "url": "https://example.com/c", "state": "open", "checks": "failed"});
    let lines = [
        line(
            1,
            json!({"from": "outside", "answered": "no", "unanswered_since": "2026-12-20T10:00:00Z"}),
        ),
        line(
            2,
            json!({"from": "team", "unanswered_since": "2026-12-01T10:00:00Z", "changes": [change]}),
        ),
        // A connector without facts.
        line(3, json!({})),
    ];
    connection(&bench, "work", &lines.concat());
    let server = bench.serve();
    allowed(&bench, &server, &["work"]);
    wait_for(&server, "work", "ready");
    let source = json!({"kind": "flab/ticket", "id": "1", "url": "https://example.com/1"});
    server.post(
        "/api/work",
        &json!({"text": "Repair it", "source": source, "waiting_for": {"type": "text", "text": "close"}}),
    );
    let found = |query: Value| titles(&tickets(&server, &query)).join(" ");
    assert_eq!(found(json!({"sort": "unanswered_since"})), "T2 T1 T3");
    assert_eq!(found(json!({"sort": "-unanswered_since"})), "T1 T2 T3");
    // What isn't known matches nothing.
    assert_eq!(found(json!({"where": {"answered": "no"}})), "T1");
    assert_eq!(
        found(json!({"where": {"from": ["outside", "team"]}})),
        "T1 T2"
    );
    assert_eq!(found(json!({"where": {"checks": "failed"}})), "T2");
    assert_eq!(
        found(json!({"where": {"waiting_for": "close", "work": "open"}})),
        "T1"
    );
    let one = server.post("/api/connections/work/ticket", &json!({"id": "1"}));
    assert_eq!(
        (&one["work"], &one["waiting_for"]),
        (&json!("open"), &json!("close"))
    );
}
