//! Who asked for what, for each way in.

use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

use crate::bench::{Bench, Events, Server, approve, id, write};

/// A factory whose question can be asked again and again.
fn asking(times: usize) -> Bench {
    Bench::new(vec![json!([write("right")]); times].into(), approve(times))
}

/// A signed-in page, which asks for itself or for a tool.
pub struct Page<'a> {
    server: &'a Server,
    host: String,
    key: String,
}

impl<'a> Page<'a> {
    pub fn open(bench: &Bench, server: &'a Server) -> Self {
        let (status, key) = server.sign_in(&bench.code());
        assert_eq!(status, 200);
        Self::signed_in(server, key["key"].as_str().unwrap())
    }

    /// With a key that it got before.
    pub fn signed_in(server: &'a Server, key: &str) -> Self {
        Self {
            server,
            host: format!("localhost:{}", server.port()),
            key: format!("Bearer {key}"),
        }
    }

    /// Asks with a GET and leaves the answer to be read, for a stream.
    pub fn stream(&self, path: &str) -> TcpStream {
        let headers = [("Host", self.host.as_str()), ("Authorization", &self.key)];
        self.server.open("GET", path, &headers, None)
    }

    /// Listens for events after a cursor, as the page does.
    pub fn events(&self, last: Option<&str>) -> Events {
        self.server.events_with(&self.key, last)
    }

    pub fn post(&self, path: &str, tool: Option<&str>, body: &Value) -> (u16, Value) {
        let origin = format!("http://{}", self.host);
        let mut headers = vec![
            ("Host", self.host.as_str()),
            ("Origin", &origin),
            ("Authorization", &self.key),
        ];
        headers.extend(tool.map(|tool| ("Flab-Claimed-Tool", tool)));
        self.server.send("POST", path, &headers, Some(body))
    }

    /// Sends this text as it is, and gives the first line of the answer.
    pub fn post_text(&self, path: &str, body: &str) -> String {
        let origin = format!("http://{}", self.host);
        let headers = [
            ("Host", self.host.as_str()),
            ("Origin", &origin),
            ("Authorization", &self.key),
        ];
        let stream = self.server.open_with("POST", path, &headers, body);
        let mut first = String::new();
        BufReader::new(stream).read_line(&mut first).unwrap();
        first
    }

    pub fn get(&self, path: &str, tool: Option<&str>) -> (u16, Value) {
        let mut headers = vec![("Host", self.host.as_str()), ("Authorization", &self.key)];
        headers.extend(tool.map(|tool| ("Flab-Claimed-Tool", tool)));
        self.server.send("GET", path, &headers, None)
    }
}

#[test]
fn each_way_in_is_recorded() {
    let bench = asking(3);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let new = json!({"product": "shop", "text": "Answer right"});

    let (person, tool, command, api) = (
        json!({"who": "person", "through": "page"}),
        json!({"who": "tool", "claimed_name": "flab/run-list", "through": "page"}),
        json!({"who": "account", "through": "command"}),
        json!({"who": "account", "through": "api"}),
    );
    let (status, run) = page.post("/api/runs", Some("flab/run-list"), &new);
    assert_eq!((status, &run["started_by"]), (200, &tool));
    let run = id(&run);
    let path = format!("/api/runs/{run}");
    let ask_again = |question: u32| {
        crate::bench::wait_until("the question", || {
            server.get(&path)["question"]["id"] == question
        });
        json!({"question": question, "answer": "reject", "message": "Again"})
    };
    let (status, _) = page.post(&format!("{path}/answer"), None, &ask_again(1));
    assert_eq!(status, 200);
    server.post(&format!("{path}/answer"), &ask_again(2));
    ask_again(3);
    bench.flab(&["cancel", &run]);

    let shown = server.get(&path);
    assert_eq!(shown["cancelled_by"], command, "{shown:#}");
    let answers = shown["answers"].as_array().unwrap();
    let by: Vec<_> = answers.iter().map(|answer| &answer["by"]).collect();
    assert_eq!(by, [&person, &api]);
    assert_eq!(answers[1]["question"]["id"], 2);
    assert_eq!(answers[1]["answer"], "reject");
    // The visit that was answered says it too.
    assert_eq!(shown["visits"][2]["answer"]["by"], person);
    // What the map draws: when each question was open, the last one until the run was cancelled.
    let asked = shown["asked"].as_array().unwrap();
    assert_eq!(asked.len(), 3, "{shown:#}");
    for span in asked {
        assert!(
            span["from"].is_string() && span["to"].is_string(),
            "{shown:#}"
        );
    }
    assert!(shown["visits"][0]["ended"].is_string(), "{shown:#}");
    // The list has what belongs to the run as a whole.
    let listed = &server.get("/api/runs")["runs"][0];
    assert_eq!(
        (&listed["started_by"], &listed["cancelled_by"]),
        (&tool, &command)
    );
    let text = bench.flab(&["show", &run]);
    for part in [
        " on Flab's page, which named the tool flab/run-list\n",
        "It was cancelled with a command\n",
        "reject on Flab's page ",
        "reject by a program with Flab's token",
    ] {
        assert!(text.contains(part), "{part} is not in {text}");
    }

    let started = |started: &Value| started["started_by"].clone();
    assert_eq!(started(&server.post("/api/runs", &new)), api);
    let by_command = bench.flab_json(&["run", "shop", "Answer right"]);
    assert_eq!(started(&by_command), command);
}

/// A run shows its question before the runner that asked has let go of the run.
#[test]
fn an_answer_waits_for_the_runner_that_asked() {
    let bench = asking(1);
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.wait_until_gone(&run);
    // Holds the run like that runner does, only for longer.
    let lock = File::open(bench.run_dir(&run).join("lock")).unwrap();
    lock.lock().unwrap();

    // A runner that doesn't let go is another runner, and nothing is written.
    let record = bench.run_dir(&run).join("events.jsonl");
    let before = fs::read(&record).unwrap();
    let refusal = bench.refusal(&["answer", &run, "accept"]);
    assert!(refusal.contains("another runner is working"), "{refusal}");
    assert_eq!(fs::read(&record).unwrap(), before);

    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_secs(1));
            lock.unlock().unwrap();
        });
        bench.flab(&["answer", &run, "accept"]);
    });
    let shown = bench.wait_for(&run, "succeeded");
    assert_eq!(shown["answers"].as_array().unwrap().len(), 1, "{shown:#}");
}

#[test]
fn a_run_says_who_resumed_it() {
    let bench = asking(2);
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.wait_until_gone(&run);
    // As if its runner had ended after the first stage.
    let record = bench.run_dir(&run).join("events.jsonl");
    let events = fs::read_to_string(&record).unwrap();
    let end = events.find(r#""stage.finished""#).unwrap();
    let end = end + events[end..].find('\n').unwrap() + 1;
    fs::write(&record, &events[..end]).unwrap();
    // The new runner makes this evidence itself.
    fs::remove_dir_all(bench.run_dir(&run).join("evidence/2")).unwrap();
    assert_eq!(bench.wait_for(&run, "unknown")["resumed"], json!([]));

    bench.flab(&["resume", &run]);
    let resumed = &bench.wait_for(&run, "waiting")["resumed"];
    let by = json!({"who": "account", "through": "command"});
    assert_eq!(resumed[0]["by"], by, "{resumed}");
    assert_eq!(resumed.as_array().unwrap().len(), 1);
    assert!(resumed[0]["at"].is_string());
}

#[test]
fn a_client_that_lies_is_refused_or_not_believed() {
    let bench = asking(1);
    let server = bench.serve();
    let person = json!({"who": "person", "through": "page"});
    let new = json!({"product": "shop", "text": "Answer right"});
    let with = |body: &Value, field: &str| {
        let mut body = body.clone();
        body[field] = person.clone();
        body
    };
    for field in ["started_by", "by", "who", "asker"] {
        let (status, refusal) = server.request("POST", "/api/runs", Some(&with(&new, field)));
        assert_eq!(status, 400, "{refusal}");
    }
    let token = format!("Bearer {}", server.token);
    let headers = [
        ("Host", server.address.as_str()),
        ("Authorization", &token),
        ("Flab-Claimed-Tool", "run-list"),
    ];
    let (status, refusal) = server.send("POST", "/api/runs", &headers, Some(&new));
    assert_eq!(status, 400, "{refusal}");
    let page = Page::open(&bench, &server);
    let long = "x".repeat(161);
    for name in [
        "", " ", "a b", "<b>", "../x", "flab/", "/x", "flab/..", "a/b/c", &long,
    ] {
        let (status, refusal) = page.post("/api/runs", Some(name), &new);
        assert_eq!(status, 400, "{name}: {refusal}");
    }
    assert_eq!(server.get("/api/runs"), json!({"runs": []}));

    let run = id(&server.post("/api/runs", &new));
    bench.wait_for(&run, "waiting");
    let answer = with(&json!({"question": 1, "answer": "accept"}), "by");
    let path = format!("/api/runs/{run}/answer");
    assert_eq!(server.request("POST", &path, Some(&answer)).0, 400);
    // This one takes no content, so nobody reads the lie.
    let lie = json!({"by": person, "cancelled_by": person});
    let cancelled = server.post(&format!("/api/runs/{run}/cancel"), &lie);
    assert_eq!(cancelled["cancelled_by"]["who"], "account", "{cancelled:#}");
}

/// Takes out what Flab didn't write before it knew who asked.
fn forget(value: &mut Value) {
    if let Value::Object(fields) = value {
        fields.retain(|name, _| !["by", "started_by"].contains(&name.as_str()));
    }
}

#[test]
fn records_from_before_stay_readable() {
    let bench = asking(2);
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.flab(&["answer", &run, "reject", "--message", "Again"]);
    crate::bench::wait_until("the second question", || {
        bench.flab_json(&["show", &run])["question"]["id"] == 2
    });
    let dir = bench.run_dir(&run);
    // An older Flab asks to cancel with an empty file. Nobody works on the run now, so the next runner
    // finds it.
    fs::write(dir.join("cancel"), "").unwrap();
    bench.flab(&["cancel", &run]);

    let rewrite = |file: &str, change: &dyn Fn(&mut Value)| {
        let path = dir.join(file);
        let text = fs::read_to_string(&path).unwrap();
        let values = serde_json::Deserializer::from_str(&text).into_iter::<Value>();
        let values = values.map(|value| {
            let mut value = value.unwrap();
            change(&mut value);
            format!("{value}\n")
        });
        fs::write(&path, values.collect::<String>()).unwrap();
    };
    rewrite("origin.json", &forget);
    rewrite("events.jsonl", &forget);
    let _ = fs::remove_file(dir.join("operations.jsonl"));

    let check = || {
        let old = bench.flab_json(&["show", &run]);
        assert_eq!(old["result"], "cancelled", "{old:#}");
        assert_eq!(old["problems"], json!([]));
        assert_eq!(old["answers"][0]["answer"], "reject");
        for (thing, name) in [
            (&old, "started_by"),
            (&old, "cancelled_by"),
            (&old["answers"][0], "by"),
            (&old["visits"][2]["answer"], "by"),
        ] {
            assert_eq!(thing.get(name), None, "{name} in {old:#}");
        }
        let text = bench.flab(&["show", &run]);
        assert!(text.contains("It was cancelled\n"), "{text}");
    };
    check();
    fs::remove_file(bench.data().join("flab.db")).unwrap();
    check();

    // A newer Flab may know others. That must not hide what happened.
    let newer = |value: &mut Value| {
        if value["type"] == "question.answered" {
            value["by"] = json!({"who": "robot", "through": "air"});
        }
        if value.get("factory_commit").is_some() {
            value["started_by"] = json!("someone");
        }
    };
    rewrite("origin.json", &newer);
    rewrite("events.jsonl", &newer);
    check();
}

#[test]
fn a_work_item_says_who_created_and_changed_it() {
    let bench = Bench::simple();
    bench.write(
        "flab/tools/inbox/extension.yaml",
        "kind: tool\ntitle: Inbox\nrequests: [flab/work.create]\n",
    );
    bench.write("flab/tools/inbox/main.ts", "document.title = 'Inbox'\n");
    let server = crate::tools::serve(&bench);
    crate::tools::ready(&server, "inbox");
    let page = Page::open(&bench, &server);
    let new = json!({"text": "Fix it"});
    let (status, item) = page.post("/api/work", Some("local/inbox"), &new);
    let tool = json!({"who": "tool", "claimed_name": "local/inbox", "through": "page"});
    assert_eq!((status, &item["created_by"]), (200, &tool));
    assert_eq!(item.get("changed_by"), None);
    let path = format!("/api/work/{}", id(&item));

    let change = json!({"revision": 1, "next_step": "Ask Kim"});
    let (_, item) = page.post(&format!("{path}/change"), None, &change);
    let person = json!({"who": "person", "through": "page"});
    assert_eq!(item["changed_by"], person);
    let closed = server.post(&format!("{path}/close"), &json!({}));
    let api = json!({"who": "account", "through": "api"});
    assert_eq!(
        (&closed["created_by"], &closed["changed_by"]),
        (&tool, &api)
    );
    let open = bench.flab_json(&["reopen", &id(&item)]);
    let command = json!({"who": "account", "through": "command"});
    assert_eq!(open["changed_by"], command);
    let history = server.get(&format!("{path}/history"));
    let history = history["history"].as_array().unwrap();
    let by: Vec<_> = history.iter().map(|change| &change["by"]).collect();
    assert_eq!(by, [&tool, &person, &api, &command]);
    let text = bench.flab(&["show", &id(&item)]);
    assert!(text.contains("which named the tool local/inbox"), "{text}");

    // Nobody can say that it was someone else.
    for field in ["by", "created_by", "changed_by"] {
        let mut lie = json!({"text": "Fix it"});
        lie[field] = person.clone();
        assert_eq!(server.request("POST", "/api/work", Some(&lie)).0, 400);
        let mut lie = json!({"revision": 4, "next_step": "Lie"});
        lie[field] = person.clone();
        let path = format!("{path}/change");
        assert_eq!(server.request("POST", &path, Some(&lie)).0, 400);
    }

    // The one that a run makes is by whoever started the run.
    let new = json!({"product": "shop", "text": "Answer right"});
    let (_, run) = page.post("/api/runs", Some("flab/run-list"), &new);
    let item = server.get(&format!(
        "/api/work/{}",
        run["work"]["id"].as_str().unwrap()
    ));
    assert_eq!(item["created_by"], run["started_by"]);
    bench.wait_for(&id(&run), "waiting");
}
