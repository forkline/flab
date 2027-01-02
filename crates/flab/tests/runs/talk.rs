//! Conversations over HTTP and with commands: who may do what, that nothing happens twice, and what
//! somebody reads and follows.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Output;

use flab_runner::asker::Asker;
use flab_runner::talk::{self, What};
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, text, wait_until};

fn asks(command: &str) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "execute", "title": "Run it",
        "locations": [{"path": "/copy"}],
        "rawInput": {"command": command, "cwd": "/copy"},
    }})
}

fn new(text: &str, key: &str) -> Value {
    json!({"text": text, "key": key})
}

fn start(server: &Server, text: &str) -> String {
    id(&server.post("/api/conversations", &new(text, "first")))
}

fn wait_for(server: &Server, conversation: &str, state: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{conversation} to be {state}"), || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["state"] == state
    });
    last
}

fn entries(server: &Server, conversation: &str, query: &str) -> Value {
    server.get(&format!(
        "/api/conversations/{conversation}/entries?{query}"
    ))
}

fn said(bench: &Bench, conversation: &str) -> String {
    fs::read_to_string(bench.talk_dir(conversation).join("said.jsonl")).unwrap()
}

/// The page asks for them before a conversation begins. It gets their names, and for one that can't
/// start the name of its program, so that it can say what is missing. Never the command line.
#[test]
fn a_person_can_choose_an_engine_and_sees_no_commands() {
    let bench = Bench::talking(&json!([]));
    bench.change_settings(|settings| {
        settings["engines"]["gone"] = json!(["flab-no-such-program", "--with", "an-argument"]);
    });
    let server = bench.serve();
    let answer = server.get("/api/engines");
    let mut fields: Vec<_> = answer.as_object().unwrap().keys().collect();
    fields.sort_unstable();
    assert_eq!(fields, ["about", "default", "engines"], "{answer}");
    assert_eq!(answer["default"], "opencode");
    let names = answer["engines"].as_array().unwrap();
    assert!(names.contains(&json!("opencode")), "{answer}");
    assert!(names.iter().all(Value::is_string), "{answer}");
    // Of the bench's own engines, which are scripts, Flab knows nothing. Full access is its own.
    let free = json!({"mode": "flab:full-access", "name": "Full access", "asks": "never"});
    let at_first = json!({
        "mode": free,
        "modes": [{"mode": "flab:own", "name": "As in its settings"}, free],
    });
    assert_eq!(
        answer["about"]["gone"],
        json!({"title": "gone", "looks_in_repository": false, "at_first": at_first,
            "missing": "flab-no-such-program"})
    );
    // An engine that Flab offers has its title also under a command of the person's own.
    assert_eq!(
        answer["about"]["opencode"],
        json!({"title": "OpenCode", "looks_in_repository": false, "at_first": at_first})
    );
    // Of what Flab can't ask, there is no version and no sign-in.
    assert_eq!(server.get("/api/engines/gone"), Value::Null);
    let text = answer.to_string();
    assert!(!text.contains("--with"), "{answer}");
    assert!(!text.contains("an-argument"), "{answer}");
    assert!(!text.contains("talk.json"), "{answer}");
}

/// The description of an engine is that of the latest conversation with it, and without one what its
/// command says.
#[test]
fn the_api_says_what_an_engine_is_and_can_do() {
    let bench = Bench::talking(&json!([[{"say": "done"}]]));
    bench.change_settings(|settings| {
        settings["engines"]["unused"] = json!(["/nowhere/opencode", "acp"]);
    });
    let server = bench.serve();
    let about = server.get("/api/engines")["about"].take();
    let unused = &about["unused"]["harness"];
    assert_eq!(unused["id"], "opencode", "{about:#}");
    assert_eq!(unused.get("version"), None);
    assert_eq!(unused["operations"], json!({}));
    assert_eq!(about["opencode"].get("harness"), None);

    let own = start(&server, "First");
    let harness = wait_for(&server, &own, "ready")["harness"].take();
    // The bench's engine is a script that doesn't say who it is.
    assert_eq!(harness.get("id"), None, "{harness:#}");
    assert_eq!(harness["name"], "Unknown engine");
    assert_eq!(harness["mode_holder"], "unknown");
    assert_eq!(harness["operations"]["continue_session"]["state"], "can");
    wait_until("the list to have it", || {
        server.get("/api/conversations")["conversations"][0]["harness"] == harness
    });
    let about = server.get("/api/engines")["about"].take();
    assert_eq!(about["opencode"]["harness"], harness);

    // Under another command, the name is another engine, of which only that command speaks.
    let command = |words: &[&str]| {
        bench.change_settings(|settings| settings["engines"]["opencode"] = json!(words));
        server.get("/api/engines")["about"]["opencode"].take()
    };
    let other = command(&["/nowhere/opencode", "acp"]);
    assert_eq!(other["harness"], *unused, "{other:#}");
    let unknown = command(&["flab-no-such-program"]);
    assert_eq!(unknown.get("harness"), None, "{unknown:#}");
}

/// What the engine of the tests was asked so far.
fn prompts(bench: &Bench) -> Value {
    let session = fs::read(bench.path("talk.json")).unwrap();
    serde_json::from_slice::<Value>(&session).unwrap()["prompts"].take()
}

/// A request is sent again when its answer got lost. That asks for nothing new, so what is held
/// stays held.
#[test]
fn a_held_message_stays_held_when_its_request_is_sent_again() {
    stays_held("messages", &new("And this", "k3"));
}

/// The same for the message with which Flab asks for a summary.
#[test]
fn a_held_request_for_a_summary_stays_held_when_it_is_sent_again() {
    stays_held("summary", &json!({"key": "k3"}));
}

/// Sends this while a turn runs whose engine then ends, so that it is held, and sends it again.
fn stays_held(route: &str, body: &Value) {
    let bench = Bench::talking(&json!([]));
    let go = bench.path("go");
    bench.change_settings(|settings| {
        let turns = json!([
            [{"say": "one"}],
            [{"until_exists": go}, {"exit": 1}],
            [{"say": "three"}],
            [{"say": "four"}],
        ]);
        settings["engines"]["opencode"][2] = turns.to_string().into();
    });
    let server = bench.serve();
    let own = start(&server, "First");
    wait_for(&server, &own, "ready");
    let messages = format!("/api/conversations/{own}/messages");
    server.post(&messages, &new("Work", "k2"));
    wait_for(&server, &own, "working");
    let path = format!("/api/conversations/{own}/{route}");
    server.post(&path, body);
    bench.let_go();
    wait_until("the message to be held", || {
        !server.get(&format!("/api/conversations/{own}"))["held"].is_null()
    });
    server.post(&path, body);
    let about = server.get(&format!("/api/conversations/{own}"));
    assert!(!about["held"].is_null(), "{about:#}");
    assert_eq!(prompts(&bench), json!(["First", "Work"]));

    server.post(&messages, &new("Go on", "k4"));
    wait_until("both to have gone", || {
        let all = prompts(&bench);
        all.as_array().unwrap().len() == 4 && all[3] == "Go on"
    });
}

/// What was written down while nobody took it on, as when Flab ended right then.
#[test]
fn a_request_that_is_sent_again_has_what_is_written_worked_on() {
    let bench = Bench::talking(&json!([[{"say": "one"}], [{"say": "two"}]]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_for(&server, &own, "ready");
    let dir = bench.talk_dir(&own);
    wait_until("the runner to be gone", || {
        !flab_runner::run::has_runner(&dir).unwrap()
    });
    let message = What::Message {
        text: "Next".to_owned(),
        along: Vec::new(),
        pictures: Vec::new(),
        add: false,
    };
    talk::say(&dir, &Asker::page(None), Some("k2"), vec![message]).unwrap();
    assert_eq!(prompts(&bench), json!(["First"]));
    let path = format!("/api/conversations/{own}/messages");
    server.post(&path, &new("Next", "k2"));
    wait_until("it to have gone", || {
        prompts(&bench) == json!(["First", "Next"])
    });
}

/// Every call that changes something, for a conversation that asks for something.
fn changing(conversation: &str) -> Vec<(String, Value)> {
    let own = format!("/api/conversations/{conversation}");
    vec![
        ("/api/conversations".to_owned(), new("Mine", "k1")),
        (format!("{own}/messages"), new("Mine", "k2")),
        (
            format!("{own}/answer"),
            json!({"request": "r1", "answer": "once"}),
        ),
        (
            format!("{own}/answer"),
            json!({"request": "r1", "answer": "conversation"}),
        ),
        (
            format!("{own}/answer"),
            json!({"request": "r1", "answer": "no", "message": "x"}),
        ),
        (
            format!("{own}/answer"),
            json!({"request": "r1", "values": {"a": "b"}}),
        ),
        (format!("{own}/stop"), json!({"turn": 1})),
        (format!("{own}/stop"), json!({"turn": 1, "send": true})),
        (format!("{own}/change"), json!({"title": "Mine"})),
        (format!("{own}/change"), json!({"model": "other"})),
        (format!("{own}/change"), json!({"take_back": "m2"})),
        (format!("{own}/change"), json!({"forget": "a1"})),
        (format!("{own}/branch"), json!({})),
        (format!("{own}/delete"), json!({})),
        (format!("{own}/delete"), json!({"sure": "x"})),
        (format!("{own}/remove-copy"), json!({})),
        (format!("{own}/summary"), json!({"key": "k3"})),
        (
            format!("{own}/next"),
            json!({"make": "work", "title": "Mine", "wrote": "person", "key": "k4"}),
        ),
        // Where it would work makes no difference to who may start it.
        (
            "/api/conversations".to_owned(),
            json!({"text": "Go", "key": "k5", "place": {"type": "flab"}}),
        ),
        (
            "/api/conversations".to_owned(),
            json!({"text": "Go", "key": "k6", "product": "shop", "place": {"type": "folder"}}),
        ),
        // It changes nothing, but what it shows is for a person.
        ("/api/along".to_owned(), json!({"things": []})),
        // A picture that is to go with a message, and one that isn't any more.
        ("/api/pictures".to_owned(), json!({})),
        ("/api/pictures/p1/remove".to_owned(), json!({})),
    ]
}

/// The most important one here: whoever can do one of these can run commands on this computer.
#[test]
fn only_a_person_can_write_allow_stop_or_start() {
    let bench = Bench::talking(&json!([[asks("make"), "answered"]]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_for(&server, &own, "asking");
    let before = said(&bench, &own);
    let page = Page::open(&bench, &server);
    let agent = {
        // The key of an agent that works in a run right now.
        let held = crate::agents::Held::new();
        let http = held.bench.serve();
        let key = format!("Bearer {}", held.key());
        let headers = [("Host", http.address.as_str()), ("Authorization", &key)];
        for (path, body) in changing("c1") {
            let (status, answer) = http.send("POST", &path, &headers, Some(&body));
            assert_eq!(status, 403, "{path}: {answer}");
        }
        assert_eq!(http.get("/api/conversations")["conversations"], json!([]));
        key
    };

    let host = format!("localhost:{}", server.port());
    for (path, body) in changing(&own) {
        // Also Flab's own tools, and one that says that it is no tool at all.
        for tool in ["acme/evil", "flab/conversation", "local/x", "flab"] {
            let (status, answer) = page.post(&path, Some(tool), &body);
            assert_eq!(status, 403, "{tool} {path}: {answer}");
        }
        for headers in [
            &[("Host", server.address.as_str())][..],
            &[("Host", host.as_str())],
            &[("Host", host.as_str()), ("Authorization", "Bearer wrong")],
            &[("Host", server.address.as_str()), ("Authorization", &agent)],
        ] {
            let (status, answer) = server.send("POST", &path, headers, Some(&body));
            assert!(matches!(status, 401 | 403), "{path}: {status} {answer}");
        }
        // A tool can't hide behind the token either.
        let token = format!("Bearer {}", server.token);
        let headers = [
            ("Host", server.address.as_str()),
            ("Authorization", &token),
            ("Flab-Claimed-Tool", "acme/evil"),
        ];
        let (status, answer) = server.send("POST", &path, &headers, Some(&body));
        assert_eq!(status, 400, "{path}: {answer}");
    }

    // A command that the engine of a conversation, a worker of a run or a tool starts.
    let conversation = bench.talk_dir(&own);
    let copy = conversation.join("files");
    let run = bench.data().join("runs/r1");
    fs::create_dir_all(&run).unwrap();
    let places: [(&str, &Path); 4] = [
        ("FLAB_RUN_DIR", &conversation),
        ("FLAB_RUN_DIR", &copy),
        ("FLAB_RUN_DIR", &run),
        ("FLAB_IN_TOOL", Path::new("yes")),
    ];
    for (name, value) in places {
        for args in [
            &["talk", "Mine"][..],
            &["talk", &own, "Mine"],
            &["allow", &own, "once"],
            &["allow", &own, "no", "--message", "x"],
            &["stop", &own],
            // It would make a person of whoever has the link.
            &["open", "--no-browser"],
        ] {
            let output = flab_with(&bench, name, value, args);
            assert!(!output.status.success(), "{name} {args:?}");
            let refusal = text(&output.stderr);
            let expected = ["inside conversation", "inside run", "command of a tool"];
            assert!(
                expected.iter().any(|words| refusal.contains(words)),
                "{refusal}"
            );
        }
    }
    fs::remove_dir_all(&run).unwrap();

    assert_eq!(said(&bench, &own), before);
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
    assert_eq!(wait_for(&server, &own, "asking")["title"], "First");
    let path = format!("/api/conversations/{own}/answer");
    server.post(&path, &json!({"request": "r1", "answer": "no"}));
    wait_for(&server, &own, "ready");
}

fn flab_with(bench: &Bench, name: &str, value: &Path, args: &[&str]) -> Output {
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command.env(name, value).args(args).output().unwrap()
}

/// Not set by hand, but as a command of an engine really runs.
#[test]
fn a_command_that_the_engine_runs_can_not_talk() {
    let flab = env!("CARGO_BIN_EXE_flab");
    let out = "\"$HOME/out\"";
    let run = format!("'{flab}' talk Mine >> {out} 2>&1; '{flab}' open --no-browser >> {out} 2>&1");
    let bench = Bench::talking(&json!([[{"run": run}], [{"say": "x"}]]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_until("the end of the command", || {
        entries(&server, &own, "")["entries"][1]["state"] == "failed"
    });
    let said = fs::read_to_string(bench.path("home/out")).unwrap();
    let expected = format!("inside conversation {own}");
    assert_eq!(said.matches(&expected).count(), 2, "{said}");
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
}

/// A tool's own command gets the variable that the test above sets by hand.
#[test]
fn a_command_of_a_tool_can_not_talk() {
    let bench = Bench::talking(&json!([]));
    let yaml = "kind: tool\ntitle: Pods\ncommands:\n  try: bash try.sh\n";
    bench.write("flab/tools/pods/extension.yaml", yaml);
    bench.write("flab/tools/pods/main.ts", "document.title = 'Pods'\n");
    let flab = env!("CARGO_BIN_EXE_flab");
    let script = format!("'{flab}' talk Mine 2>&1; '{flab}' conversations\n");
    bench.write("flab/tools/pods/try.sh", &script);
    let server = crate::tools::serve(&bench);
    crate::tools::ready(&server, "pods");
    let page = Page::open(&bench, &server);
    let path = |what: &str| format!("/api/tools/pods/commands/try/{what}");
    let asked = server.post(&path("run"), &json!({"values": {}}));
    let content = json!({"content": asked["question"]["content"]});
    assert_eq!(page.post(&path("allow"), None, &content).0, 200);
    let done = server.post(&path("run"), &json!({"values": {}}));
    let output = done["output"].as_str().unwrap();
    assert!(
        output.contains("a command of a tool can't do this"),
        "{done}"
    );
    // It may read.
    assert!(output.contains("There are no such conversations"), "{done}");
}

#[test]
fn a_person_can_do_everything_and_each_way_in_is_recorded() {
    let bench = Bench::talking(&json!([
        [asks("make"), "answered"],
        [asks("make"), "answered", asks("other"), "answered"],
        [{"say": "x"}, "until_cancelled"],
    ]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    // One in which the engine asks.
    let first = json!({"text": "First", "key": "a", "mode": "build"});
    let (status, made) = page.post("/api/conversations", None, &first);
    assert_eq!(status, 200, "{made}");
    let own = id(&made);
    let person = json!({"who": "person", "through": "page"});
    assert_eq!(made["started_by"], person);
    let asking = wait_for(&server, &own, "asking");
    assert_eq!(asking["open"][0]["id"], "r1");
    assert_eq!(
        asking["open"][0]["answers"],
        json!(["once", "conversation", "no"])
    );
    let path = |what: &str| format!("/api/conversations/{own}/{what}");

    let allow = json!({"request": "r1", "answer": "conversation"});
    assert_eq!(page.post(&path("answer"), None, &allow).0, 200);
    let (status, refused) = page.post(&path("answer"), None, &allow);
    assert_eq!(status, 409, "{refused}");
    let ready = wait_for(&server, &own, "ready");
    assert_eq!(ready["allowed"][0]["answer"], "a1");

    server.post(&path("messages"), &new("Second", "b"));
    wait_until("the other request", || {
        server.get(&format!("/api/conversations/{own}"))["open"][0]["id"] == "r3"
    });
    let forgotten = server.post(&path("change"), &json!({"forget": "a1", "title": "Mine"}));
    assert_eq!(
        (&forgotten["allowed"], &forgotten["title"]),
        (&json!([]), &json!("Mine"))
    );
    bench.flab(&["allow", &own, "no", "--message", "Instead", "--no-wait"]);
    wait_until("the third turn", || {
        server.get(&format!("/api/conversations/{own}"))["turn"] == 3
    });
    let waits = server.post(&path("messages"), &new("Fourth", "c"));
    assert_eq!(waits["waiting"][0]["text"], "Fourth");
    let (status, late) = page.post(&path("stop"), None, &json!({"turn": 2}));
    assert_eq!(status, 409, "{late}");
    let (status, stopped) = page.post(&path("stop"), None, &json!({"turn": 3}));
    assert_eq!(status, 200, "{stopped}");
    assert_eq!(stopped["taken_back"][0]["text"], "Fourth");
    let ready = wait_for(&server, &own, "ready");
    assert_eq!((&ready["turn"], &ready["waiting"]), (&json!(3), &json!([])));

    let api = json!({"who": "account", "through": "api"});
    let command = json!({"who": "account", "through": "command"});
    let lines: Vec<Value> = said(&bench, &own)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let by: Vec<_> = lines
        .iter()
        .map(|line| (line["type"].as_str().unwrap(), &line["by"]))
        .collect();
    assert_eq!(
        by,
        [
            ("message", &person),
            ("answer", &person),
            ("message", &api),
            ("title", &api),
            ("forget", &api),
            ("answer", &command),
            ("message", &command),
            ("message", &api),
            ("stop", &person),
            ("take_back", &person),
        ]
    );
    // Who answered is in the entry too.
    let page = entries(&server, &own, "limit=500");
    let asked = page["entries"].as_array().unwrap().iter();
    let asked: Vec<_> = asked.filter(|one| one["type"] == "permission").collect();
    assert_eq!(asked.len(), 3);
    assert_eq!(
        (&asked[0]["state"], &asked[0]["by"]),
        (&json!("allowed"), &person)
    );
    assert_eq!(
        (&asked[2]["state"], &asked[2]["by"]),
        (&json!("refused"), &command)
    );
}

#[test]
fn a_key_counts_once_also_when_all_ask_at_the_same_time() {
    let turn = json!([{"say": "one"}]);
    let bench = Bench::talking(&json!([turn, turn, turn]));
    // Two that share the folder, as a person can have.
    let servers = [bench.serve(), bench.serve()];
    let at_once = |path: &str, body: &Value| -> Vec<Value> {
        std::thread::scope(|scope| {
            let ask = |number: usize| servers[number % 2].post(path, body);
            let threads: Vec<_> = (0..8).map(|n| scope.spawn(move || ask(n))).collect();
            let answers = threads.into_iter().map(|one| one.join().unwrap());
            answers.collect()
        })
    };
    let made = at_once("/api/conversations", &new("First", "same"));
    let own = id(&made[0]);
    assert!(made.iter().all(|one| id(one) == own), "{made:#?}");
    let list = servers[0].get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
    // Nothing half done is left.
    let folders = fs::read_dir(bench.data().join("conversations")).unwrap();
    assert_eq!(folders.count(), 1);

    let path = format!("/api/conversations/{own}/messages");
    at_once(&path, &new("Second", "same again"));
    wait_until("both turns", || {
        let now = servers[1].get(&format!("/api/conversations/{own}"));
        now["turn"] == 2 && now["state"] == "ready"
    });
    assert_eq!(said(&bench, &own).lines().count(), 2);

    // The same key for something else is a mistake, and so is none.
    for (path, body) in [
        ("/api/conversations", new("Other", "same")),
        (
            "/api/conversations",
            json!({"text": "First", "key": "same", "product": "shop"}),
        ),
        (path.as_str(), new("Other", "same again")),
    ] {
        let (status, refused) = servers[0].request("POST", path, Some(&body));
        assert_eq!(status, 409, "{refused}");
    }
    for body in [json!({"text": "x"}), new("x", ""), new("  ", "k")] {
        for path in ["/api/conversations", &path] {
            let (status, refused) = servers[0].request("POST", path, Some(&body));
            assert_eq!(status, 400, "{body}: {refused}");
        }
    }
    assert_eq!(said(&bench, &own).lines().count(), 2);
}

/// What came of a request can change, such as the commit that the checkout is on. What was asked for
/// can't.
#[test]
fn the_same_key_is_the_same_conversation_only_with_the_same_choices() {
    let bench = Bench::talking(&json!([[{"say": "one"}], [{"say": "two"}]]));
    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    bench.write("shop/greeting.txt", "changed\n");
    bench.write("shop/new.txt", "new\n");
    let server = bench.serve();
    let ask = |body: &Value| server.request("POST", "/api/conversations", Some(body));
    let asked = |change: &dyn Fn(&mut Value)| {
        let mut body = json!({
            "text": "Go", "key": "chosen", "product": "shop", "engine": "opencode",
            "place": {"type": "copy", "repository": "example.com/shop", "commit": commit,
                      "taken": ["greeting.txt", "new.txt"], "included": []},
        });
        change(&mut body);
        body
    };
    let chosen = id(&server.post("/api/conversations", &asked(&|_| {})));
    let usual = json!({"text": "Go", "key": "usual", "product": "shop"});
    let by_default = id(&server.post("/api/conversations", &usual));
    let runners = || {
        [&chosen, &by_default].map(|one| {
            let events = fs::read_to_string(bench.talk_dir(one).join("events.jsonl")).unwrap();
            events.matches("\"runner.started\"").count()
        })
    };
    let wait_until_gone = || {
        wait_until("the runners to be gone", || {
            let dirs = [&chosen, &by_default].map(|one| bench.talk_dir(one));
            !dirs
                .iter()
                .any(|dir| flab_runner::talk::has_runner(dir).unwrap())
        });
    };
    wait_for(&server, &chosen, "ready");
    wait_for(&server, &by_default, "ready");
    wait_until_gone();

    // The files are committed now, and another engine is the usual one.
    bench.commit("shop");
    bench.change_settings(|settings| settings["conversation"] = json!({"engine": "builder"}));
    let before = runners();
    let other_place = |place: Value| move |body: &mut Value| body["place"] = place.clone();
    let others = [
        asked(&other_place(json!({"type": "empty"}))),
        asked(&other_place(json!({"type": "folder"}))),
        asked(&|body| body["place"]["commit"] = Value::Null),
        asked(&|body| body["place"]["repository"] = Value::Null),
        asked(&|body| body["place"]["taken"] = json!(["new.txt"])),
        asked(&|body| body["place"]["included"] = Value::Null),
        asked(&|body| body["engine"] = json!("builder")),
        asked(&|body| body["model"] = json!("fake/other")),
        asked(&|body| body["mode"] = json!("plan")),
    ];
    for body in &others {
        let (status, refused) = ask(body);
        assert_eq!(status, 409, "{body}: {refused}");
        assert_eq!(refused["conversation"], chosen.as_str(), "{body}");
    }
    let mut named = usual.clone();
    named["engine"] = json!("opencode");
    let (status, refused) = ask(&named);
    assert_eq!(
        (status, &refused["conversation"]),
        (409, &json!(by_default))
    );
    // Nothing started, and nothing was made.
    assert_eq!(runners(), before);
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 2);

    // The same request goes on, with its files in any order.
    let turned = asked(&|body| body["place"]["taken"] = json!(["new.txt", "greeting.txt"]));
    for (body, own) in [
        (&asked(&|_| {}), &chosen),
        (&turned, &chosen),
        (&usual, &by_default),
    ] {
        assert_eq!(id(&server.post("/api/conversations", body)), *own);
    }
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 2);
    wait_until_gone();

    // An older version didn't write down what was asked for, so nobody can tell.
    let file = bench.talk_dir(&chosen).join("conversation.json");
    let mut about: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert!(about.as_object_mut().unwrap().remove("asked").is_some());
    fs::write(&file, about.to_string()).unwrap();
    let before = runners();
    let (status, refused) = ask(&asked(&|_| {}));
    assert_eq!((status, &refused["conversation"]), (409, &json!(chosen)));
    assert_eq!(runners(), before);
    assert_eq!(
        id(&server.get(&format!("/api/conversations/{chosen}"))),
        chosen
    );
}

/// The settings can change between what a person saw and what they send.
#[test]
fn a_conversation_begins_only_in_the_folder_that_the_person_saw() {
    let one = || json!([{"say": "one"}]);
    let bench = Bench::talking(&json!([one(), one(), one(), one(), one(), one()]));
    // The products are in the other one only if they are committed.
    bench.commit("flab");
    for name in ["shop", "flab"] {
        bench.git("", &["clone", "--quiet", name, &format!("moved-{name}")]);
    }
    let server = bench.serve();
    let shop = |kind: &str, seen: &str| {
        json!({
            "text": "Go", "key": format!("{kind} {seen}"), "product": "shop",
            "place": {"type": kind, "seen": bench.path(seen)},
        })
    };
    let flab = |seen: &str| {
        json!({
            "text": "Go", "key": seen, "place": {"type": "flab", "seen": bench.path(seen)},
        })
    };
    let ask = |body: &Value| server.request("POST", "/api/conversations", Some(body));
    let count = || {
        let list = server.get("/api/conversations");
        list["conversations"].as_array().unwrap().len()
    };
    let refuses = |body: &Value, now: &str| {
        let (status, refused) = ask(body);
        assert_eq!(status, 409, "{body}: {refused}");
        assert_eq!(refused.get("conversation"), None, "{body}: {refused}");
        let now = format!("It is {} now", bench.path(now).display());
        assert!(
            refused["error"].as_str().unwrap().contains(&now),
            "{refused}"
        );
    };
    let before = [shop("folder", "shop"), shop("copy", "shop"), flab("flab")];
    let after = [
        shop("folder", "moved-shop"),
        shop("copy", "moved-shop"),
        flab("moved-flab"),
    ];
    for (body, now) in after.iter().zip(["shop", "shop", "flab"]) {
        refuses(body, now);
    }
    assert_eq!(count(), 0);
    let begun = before
        .each_ref()
        .map(|body| id(&server.post("/api/conversations", body)));

    bench.change_settings(|settings| {
        settings["repositories"]["example.com/shop"] = json!(bench.path("moved-shop"));
        settings["flab_repository"] = json!(bench.path("moved-flab"));
    });
    // Those that had arrived are still the same, wherever the settings lead now.
    for (body, own) in before.iter().zip(&begun) {
        assert_eq!(id(&server.post("/api/conversations", body)), *own);
        // The same key with what the person sees now is another request.
        let mut other = body.clone();
        other["place"]["seen"] = json!(bench.path("moved-shop"));
        let (status, refused) = ask(&other);
        assert_eq!((status, &refused["conversation"]), (409, &json!(own)));
    }
    for (body, now) in before
        .iter()
        .zip(["moved-shop", "moved-shop", "moved-flab"])
    {
        let mut new = body.clone();
        new["key"] = json!(format!("{} again", body["key"]));
        refuses(&new, now);
    }
    assert_eq!(count(), 3);
    for body in &after {
        let (status, made) = ask(body);
        assert_eq!(status, 200, "{body}: {made}");
    }
    assert_eq!(count(), 6);
}

#[test]
fn a_conversation_from_a_terminal() {
    let bench = Bench::talking(&json!([
        [{"say": "I need to\u{1b}[31m look."}, asks("rm -rf \u{202e}src"), "answered", {"run": "echo right > answer"}, {"say": "Done"}],
        [{"say": "x"}, "until_cancelled"],
    ]));
    let out = bench.flab(&["talk", "Why is it wrong?", "--product", "shop"]);
    let own = out
        .lines()
        .find_map(|line| line.strip_prefix("Conversation "))
        .unwrap()
        .to_owned();
    for part in [
        "> Why is it wrong?\n",
        "I need to look.\n",
        "Asked: Run it: rm -rf \\u{202e}src (open",
        "It asks (r1): Run it\n    rm -rf \\u{202e}src\n",
        &format!(
            "  flab allow {own} once\n  flab allow {own} conversation\n  flab allow {own} no\n"
        ),
    ] {
        assert!(out.contains(part), "{part} is not in {out}");
    }
    assert!(!out.contains(['\u{1b}', '\u{202e}']), "{out}");
    let list = bench.flab(&["conversations"]);
    let row: Vec<_> = list.lines().nth(1).unwrap().split_whitespace().collect();
    assert_eq!(row[..3], [own.as_str(), "asking", "shop"], "{list}");
    assert!(list.trim_end().ends_with("Why is it wrong?"), "{list}");

    let out = bench.flab(&["allow", &own, "once"]);
    for part in [
        "echo right > answer (completed",
        "Done\n",
        "Go on with: flab talk",
    ] {
        assert!(out.contains(part), "{part} is not in {out}");
    }
    let refusal = bench.refusal(&["allow", &own, "once"]);
    assert!(refusal.contains("doesn't ask for anything"), "{refusal}");
    // It worked in a copy.
    assert!(!bench.path("shop/answer").exists());
    let copy = bench.talk_dir(&own).join("worktree/answer");
    assert_eq!(fs::read_to_string(copy).unwrap(), "right\n");

    bench.flab(&["talk", &own, "And now?", "--no-wait"]);
    wait_until("the second turn", || {
        bench.flab_json(&["show", &own])["turn"] == 2
    });
    let out = bench.flab(&["stop", &own]);
    assert!(out.contains("Go on with"), "{out}");
    let shown = bench.flab(&["show", &own]);
    for part in [
        "Why is it wrong?\n",
        "shop, opencode",
        "> And now?",
        "Stopped",
    ] {
        assert!(shown.contains(part), "{part} is not in {shown}");
    }
    let refusal = bench.refusal(&["show", "nothing"]);
    assert!(refusal.contains("no conversation"), "{refusal}");
    let refusal = bench.refusal(&["talk", &own]);
    assert!(refusal.contains("what do you want to say?"), "{refusal}");
}

#[test]
fn only_what_a_person_reads_names_a_conversation_without_a_title() {
    let bench = Bench::talking(&json!([[{"say": "Yes."}]]));
    // Nothing of it can be seen.
    let out = bench.flab(&["talk", "\u{200b}"]);
    let own = out
        .lines()
        .find_map(|line| line.strip_prefix("Conversation "))
        .unwrap();
    let shown = bench.flab(&["show", own]);
    assert!(shown.starts_with("Without a title\n"), "{shown}");
    let list = bench.flab(&["conversations"]);
    assert!(list.trim_end().ends_with("Without a title"), "{list}");
    assert_eq!(bench.flab_json(&["show", own])["title"], "");
    let list = bench.flab_json(&["conversations"]);
    assert_eq!(list["conversations"][0]["title"], "");
}

/// Follows a conversation the way a page does, and keeps what it would show.
struct Follower<'a> {
    server: &'a Server,
    path: String,
    end: String,
    entries: BTreeMap<u64, Value>,
}

impl<'a> Follower<'a> {
    fn new(server: &'a Server, conversation: &str, agent: &str) -> Self {
        let path = format!("/api/conversations/{conversation}/entries?agent={agent}");
        let page = server.get(&path);
        let entries = page["entries"].as_array().unwrap().iter();
        Self {
            server,
            path,
            end: page["end"].as_str().unwrap().to_owned(),
            entries: entries
                .map(|one| (one["n"].as_u64().unwrap(), one.clone()))
                .collect(),
        }
    }

    /// Whether there was anything.
    fn look(&mut self) -> bool {
        let news = self
            .server
            .get(&format!("{}&since={}", self.path, self.end));
        news["end"].as_str().unwrap().clone_into(&mut self.end);
        let parts = news["parts"].as_array().unwrap();
        for part in parts {
            if let Some(text) = part.get("add") {
                let entry = part["entry"].as_u64().unwrap();
                let old = &mut self.entries.get_mut(&entry).unwrap()["text"];
                *old = format!("{}{}", old.as_str().unwrap(), text.as_str().unwrap()).into();
            } else {
                self.entries
                    .insert(part["n"].as_u64().unwrap(), part.clone());
            }
        }
        !parts.is_empty()
    }

    fn all(&self) -> Vec<Value> {
        self.entries.values().cloned().collect()
    }
}

fn all_of(server: &Server, conversation: &str, agent: &str) -> Vec<Value> {
    // In small pages, from the end to the beginning.
    let (mut all, mut before) = (Vec::new(), String::new());
    loop {
        let query = format!("agent={agent}&limit=2{before}");
        let page = entries(server, conversation, &query);
        let mut part = page["entries"].as_array().unwrap().clone();
        let first = part.first().map(|one| one["n"].clone());
        part.append(&mut all);
        all = part;
        match (page["more"] == true, first) {
            (true, Some(first)) => before = format!("&before={first}"),
            _ => return all,
        }
    }
}

fn chunk(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

/// Two other agents say something in turns, in each of the three ways that engines have.
fn mixed(way: &str) -> Vec<Value> {
    let update = |agent: &str, text: &str| match way {
        "opencode" => json!({"send": ["opencode/session/child_update", {
            "rootSessionId": "s1", "childSessionId": agent, "parentSessionId": "s1",
            "title": agent, "type": "update", "update": chunk(text),
        }]}),
        "acp" => json!({"send": ["session/update", {"sessionId": agent, "update": chunk(text)}]}),
        _ => {
            let mut update = chunk(text);
            update["_meta"] = json!({"opencode/child-session": {"id": agent, "parentID": "s1"}});
            json!({"send": ["session/update", {"sessionId": "s1", "update": update}]})
        }
    };
    let words = |n: usize| {
        [
            json!({"say": format!("main{n} ")}),
            update("a", &format!("a{n} ")),
            update("b", &format!("b{n} ")),
        ]
    };
    (0..30).flat_map(words).collect()
}

#[test]
fn agents_that_write_at_the_same_time_stay_apart() {
    for way in ["opencode", "acp", "marked"] {
        let mut turn = vec![Bench::wait_step()];
        turn.extend(mixed(way));
        // It can be asked whether anything still works, because not every way says when one ended.
        turn.extend([json!({"busy": true}), json!({"busy": false})]);
        let bench = Bench::talking(&json!([turn]));
        let server = bench.serve();
        let own = start(&server, "First");
        wait_until("the first step", || {
            entries(&server, &own, "")["entries"][1]["type"] == "tool"
        });
        let mut followers = ["main", "all"].map(|agent| Follower::new(&server, &own, agent));
        bench.let_go();
        wait_until("the end", || {
            let done = server.get(&format!("/api/conversations/{own}"))["state"] == "ready";
            for follower in &mut followers {
                follower.look();
            }
            done
        });
        for follower in &mut followers {
            while follower.look() {}
        }
        let main = all_of(&server, &own, "main");
        let all = all_of(&server, &own, "all");
        assert_eq!(followers[0].all(), main, "{way}");
        assert_eq!(followers[1].all(), all, "{way}");
        let words = |entries: &[Value], agent: &str| -> String {
            let own = entries.iter().filter(|one| one["agent"] == agent);
            let own = own.filter(|one| one["type"] == "answer");
            own.map(|one| one["text"].as_str().unwrap()).collect()
        };
        let expected = |name: &str| -> String { (0..30).map(|n| format!("{name}{n} ")).collect() };
        assert_eq!(words(&main, "main"), expected("main"), "{way}");
        assert!(main.iter().all(|one| one["agent"] == "main"), "{main:#?}");
        // Whatever the engine calls them, what one agent said is together.
        let others: BTreeMap<_, _> = all
            .iter()
            .filter(|one| one["type"] == "answer" && one["agent"] != "main")
            .map(|one| one["agent"].as_str().unwrap())
            .map(|agent| (agent, words(&all, agent)))
            .collect();
        let mut texts: Vec<_> = others.values().cloned().collect();
        texts.sort();
        assert_eq!(texts, [expected("a"), expected("b")], "{way}: {others:#?}");
        for (agent, text) in others {
            let own = all_of(&server, &own, agent);
            assert_eq!(words(&own, agent), text, "{way}");
        }
    }
}

#[test]
fn a_new_index_has_the_same_entries_and_half_a_line_waits() {
    let bench = Bench::talking(&json!([
        [{"say": "one"}, asks("make"), "answered", {"say": "two"}, {"run": "true"}],
        [{"say": "three"}, {"run": "false"}, {"say": "four"}],
    ]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_for(&server, &own, "asking");
    let path = format!("/api/conversations/{own}");
    server.post(
        &format!("{path}/answer"),
        &json!({"request": "r1", "answer": "once"}),
    );
    server.post(&format!("{path}/messages"), &new("Second", "b"));
    wait_until("both turns", || {
        let now = server.get(&path);
        now["turn"] == 2 && now["state"] == "ready" && now["runner"] == false
    });
    let list = server.get("/api/conversations");
    let about = server.get(&path);
    let before = all_of(&server, &own, "all");
    let numbers: Vec<_> = before
        .iter()
        .map(|one| one["n"].as_u64().unwrap())
        .collect();
    let expected: Vec<_> = (1..=before.len() as u64).collect();
    assert_eq!(numbers, expected);
    server.stop();

    for name in ["flab.db", "entries.db"] {
        for end in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(bench.data().join(format!("{name}{end}")));
        }
    }
    let server = bench.serve();
    assert_eq!(server.get("/api/conversations"), list);
    assert_eq!(server.get(&path), about);
    assert_eq!(all_of(&server, &own, "all"), before);

    // A runner writes a line in one go, but whoever reads can come in between.
    let mut follower = Follower::new(&server, &own, "main");
    let record = bench.talk_dir(&own).join("events.jsonl");
    let mut record = fs::OpenOptions::new().append(true).open(record).unwrap();
    let event = json!({
        "id": 1000, "at": "2026-12-24T10:00:00Z", "type": "engine.notified",
        "method": "session/update", "params": {"sessionId": "s1", "update": chunk("fünf")},
    });
    let line = format!("{event}\n");
    // In the middle of a letter.
    let (first, second) = line.as_bytes().split_at(line.find("ü").unwrap() + 1);
    record.write_all(first).unwrap();
    assert!(!follower.look());
    assert_eq!(all_of(&server, &own, "all"), before);
    record.write_all(second).unwrap();
    assert!(follower.look());
    let now = follower.all();
    assert_eq!(now.last().unwrap()["text"], "fünf");
    assert_eq!(all_of(&server, &own, "main"), now);
    assert_eq!(all_of(&server, &own, "all")[..before.len()], before);

    // What isn't a place in this conversation is said, and not guessed.
    for since in ["1.99999999.1", "0.0.0", "x", "1.1", "1.-1.0", ""] {
        let path = format!("{path}/entries?since={since}");
        let (status, answer) = server.request("GET", &path, None);
        assert_eq!(status, 409, "{since}: {answer}");
    }
}

/// A message waits until the engine has started. "Stop and send" has no turn to end then, and the
/// message still has to go.
#[test]
fn stop_and_send_sends_what_waits_while_the_engine_starts() {
    let bench = Bench::talking(&json!([[{"say": "one"}]]));
    let gate = bench.path("go");
    bench.change_settings(|settings| {
        // It ends by itself, so nothing is left behind if the test fails.
        let wait = format!(
            "for i in $(seq 3000); do test -e {} && break; sleep 0.02; done; exec \"$0\" \"$@\"",
            gate.display()
        );
        let engine = settings["engines"]["opencode"].clone();
        settings["engines"]["opencode"] =
            json!(["sh", "-c", wait, engine[0], engine[1], engine[2]]);
    });
    let server = bench.serve();
    let own = start(&server, "First");
    let starting = wait_for(&server, &own, "working");
    assert_eq!(starting["turns"], 0, "{starting}");
    assert_eq!(starting["waiting"][0]["text"], "First", "{starting}");
    let path = format!("/api/conversations/{own}/stop");
    server.post(&path, &json!({"turn": 0, "send": true}));
    // The runner is done with the "Stop" before the engine is there.
    wait_until("the stop to be done", || {
        let record = fs::read_to_string(bench.talk_dir(&own).join("events.jsonl"));
        record.is_ok_and(|record| record.contains(r#""type":"stopped""#))
    });
    bench.let_go();
    wait_until("the answer", || {
        let now = server.get(&format!("/api/conversations/{own}"));
        assert_eq!(now["held"], Value::Null, "{now}");
        now["state"] == "ready" && now["turns"] == 1 && now["waiting"] == json!([])
    });
}

#[test]
fn a_new_start_of_the_core_does_not_stop_a_conversation() {
    let bench = Bench::talking(&json!([[{"say": "one "}, Bench::wait_step(), {"say": "two"}]]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_until("the first word", || {
        entries(&server, &own, "")["entries"][2]["type"] == "tool"
    });
    let end = entries(&server, &own, "")["end"].clone();
    server.stop();

    let server = bench.serve();
    assert_eq!(wait_for(&server, &own, "working")["runner"], true);
    bench.let_go();
    wait_for(&server, &own, "ready");
    // Whoever followed goes on from where it was.
    let since = format!("since={}", end.as_str().unwrap());
    let news = entries(&server, &own, &since);
    let last = news["parts"].as_array().unwrap().last().unwrap();
    assert_eq!(last["text"], "two", "{news}");
    let record = fs::read_to_string(bench.talk_dir(&own).join("events.jsonl")).unwrap();
    assert_eq!(record.matches("runner.started").count(), 1);
}

#[test]
fn it_says_that_a_conversation_grew_only_while_somebody_follows() {
    let bench = Bench::talking(&json!([
        [{"say": "one "}, Bench::wait_step(), {"say": "two "}, {"say": "three"}],
    ]));
    let server = bench.serve();
    let mut listening = server.events(None);
    let mut other = server.events(None);
    let own = start(&server, "First");
    wait_until("the first word", || {
        entries(&server, &own, "")["entries"][2]["type"] == "tool"
    });
    // Nobody followed until now, whatever grew.
    let cursor = server.events(None).next().cursor;
    let mut seen = Vec::new();
    loop {
        let event = listening.next();
        seen.push(event.kind.clone());
        if event.cursor == cursor {
            break;
        }
    }
    assert!(
        !seen.iter().any(|kind| kind == "conversation.grew"),
        "{seen:?}"
    );

    let mut follower = Follower::new(&server, &own, "main");
    follower.look();
    // It says so at once to everybody who listens, and whoever follows asks.
    for events in [&mut listening, &mut other] {
        let event = events.next_of("conversation.grew");
        assert_eq!(
            (event.about.as_str(), event.cursor.as_str()),
            (own.as_str(), "")
        );
    }
    bench.let_go();
    wait_until("the last word", || {
        listening.next_of("conversation.grew");
        follower.look();
        follower.all().last().unwrap()["text"] == "two three"
    });
    wait_for(&server, &own, "ready");
}

#[test]
fn a_person_sees_what_goes_along_and_what_does_not() {
    let turn = json!([{"say": "one"}]);
    let bench = Bench::talking(&json!([turn, [Bench::wait_step()]]));
    bench.write("shop/.gitignore", ".env*\n");
    bench.write("shop/.worktreeinclude", ".env\n");
    let commit = bench.commit("shop");
    bench.write("shop/greeting.txt", "changed\n");
    bench.write("shop/new.txt", "new\n");
    bench.write("shop/.env", "secret\n");
    let server = bench.serve();
    let place = server.get("/api/products/shop/place");
    assert_eq!(place["commit"], commit.as_str());
    assert_eq!(place["repositories"], json!(["example.com/shop"]));
    let names = |list: &Value| -> Vec<String> {
        let list = list.as_array().unwrap().iter();
        let mut names: Vec<_> = list
            .map(|one| one["path"].as_str().unwrap().to_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&place["changed"]), ["greeting.txt", "new.txt"]);
    assert_eq!(names(&place["included"]), [".env"]);
    assert_eq!(
        (&place["no_copy"], &place["in_folder"]),
        (&Value::Null, &json!([]))
    );

    let make = |place: Value, key: &str| {
        let new = json!({"text": "Go", "key": key, "product": "shop", "place": place});
        server.request("POST", "/api/conversations", Some(&new))
    };
    // What the person saw is what counts, also when the folder went on since then.
    bench.commit("shop");
    bench.write("shop/new.txt", "newer\n");
    let (status, made) = make(
        json!({"type": "copy", "commit": commit, "taken": ["new.txt"], "included": []}),
        "a",
    );
    assert_eq!(status, 200, "{made}");
    let own = id(&made);
    wait_for(&server, &own, "ready");
    let copy = bench.talk_dir(&own).join("worktree");
    let read = |name: &str| fs::read_to_string(copy.join(name)).ok();
    assert_eq!(read("greeting.txt").as_deref(), Some("hello\n"));
    assert_eq!(read("new.txt").as_deref(), Some("newer\n"));
    assert_eq!(read(".env"), None);

    for (place, wanted) in [
        (json!({"type": "copy", "taken": ["../../secret"]}), 409),
        (json!({"type": "copy", "taken": ["greeting.txt"]}), 409),
        (json!({"type": "copy", "included": ["/etc/passwd"]}), 409),
        (
            json!({"type": "copy", "repository": "example.com/other"}),
            400,
        ),
        (json!({"type": "folder", "path": "/etc"}), 400),
        (json!({"type": "somewhere"}), 400),
    ] {
        let (status, answer) = make(place.clone(), "b");
        assert_eq!(status, wanted, "{place}: {answer}");
    }
    let (status, _) = server.request(
        "POST",
        "/api/conversations",
        Some(&json!({"text": "Go", "key": "c", "place": {"type": "folder"}})),
    );
    assert_eq!(status, 400);

    // As long as its engine is there, others see it.
    let (status, made) = make(json!({"type": "folder"}), "d");
    assert_eq!(status, 200, "{made}");
    assert_eq!(made["folder"], json!(bench.path("shop")));
    let place = server.get("/api/products/shop/place");
    assert_eq!(id(&place["in_folder"][0]), id(&made));
    bench.let_go();
    wait_until("the end of its engine", || {
        server.get("/api/products/shop/place")["in_folder"] == json!([])
    });
}

/// It never asks whether a folder is trusted, so a person hears of it before it starts there.
#[test]
fn a_person_sees_what_claude_code_would_start_in_a_repository() {
    let bench = Bench::talking(&json!([[{"say": "one"}]]));
    bench.change_settings(|settings| {
        let flab = env!("CARGO_BIN_EXE_flab");
        settings["engines"]["mine"] = json!([flab, "claude-acp", "--claude", flab]);
    });
    let server = bench.serve();
    let starts = || server.get("/api/products/shop/place")["starts"][0]["starts"].clone();
    assert_eq!(starts(), Value::Null);

    let hook = |command: &str| {
        let hooks = json!([{"hooks": [{"type": "command", "command": command}]}]);
        json!({"hooks": {"SessionStart": hooks}}).to_string()
    };
    let server_of = json!({"mcpServers": {"db": {"command": "db"}}}).to_string();
    bench.write("shop/.claude/settings.json", &hook("./committed"));
    bench.write("shop/.mcp.json", &server_of);
    bench.commit("shop");
    // A copy can have what was committed or what is there now.
    bench.write("shop/.claude/settings.json", &hook("./changed"));
    fs::remove_file(bench.path("shop/.mcp.json")).unwrap();
    let hook = |command: &str| {
        json!({"file": ".claude/settings.json", "kind": "hook", "name": "SessionStart",
            "runs": command})
    };
    let db = json!({"file": ".mcp.json", "kind": "server", "name": "db", "runs": "db"});
    assert_eq!(
        starts(),
        json!([hook("./changed"), db, hook("./committed")])
    );

    // Of what is behind a link, Flab only says that it is there.
    fs::remove_dir_all(bench.path("shop/.claude")).unwrap();
    std::os::unix::fs::symlink("elsewhere", bench.path("shop/.claude")).unwrap();
    bench.commit("shop");
    let unknown = |file: &str| json!({"file": file, "kind": "unknown"});
    let both = [".claude/settings.json", ".claude/settings.local.json"].map(unknown);
    assert_eq!(starts(), json!(both));
    // The same by harness, which the `kind` of an engine leads to.
    assert_eq!(
        server.get("/api/products/shop/place")["starts"],
        json!([{"kind": "claude", "name": "Claude Code", "starts": both}])
    );
    let about = server.get("/api/engines")["about"]["mine"].take();
    assert_eq!(
        (
            &about["kind"],
            &about["title"],
            &about["looks_in_repository"]
        ),
        (&json!("claude"), &json!("mine"), &json!(true)),
        "{about:#}"
    );
    let check = server.get("/api/engines/mine");
    assert_eq!(
        (&check["name"], &check["sign_in_with"]),
        (&json!("Claude Code"), &json!("claude")),
        "{check}"
    );
    // The stand-in for `claude` is Flab, whose answer to `--version` is no version that was tried.
    assert_eq!(check["tried"]["state"], "other", "{check}");
    assert!(check["tried"]["versions"][0].is_string(), "{check}");
    // The command line says it too, if a worker or the engine can be Claude Code.
    let talked = bench.try_flab(&[
        "talk",
        "Do it",
        "--product=shop",
        "--engine=mine",
        "--no-wait",
    ]);
    let talked = String::from_utf8_lossy(&talked.stdout).into_owned();
    assert!(talked.contains("Claude Code starts or uses"), "{talked}");
    let said = bench.flab(&["run", "shop", "Do it"]);
    assert!(
        said.contains("A worker that is Claude Code starts"),
        "{said}"
    );
}

#[test]
fn long_texts_are_read_in_parts_and_only_by_their_name() {
    let lines = "é line\n".repeat(8_000);
    let call = |status: &str, more: Value| {
        let mut update = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "t", "status": status,
        });
        update
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        json!({"send": ["session/update", {"sessionId": "s1", "update": update}]})
    };
    let content = json!({"content": [
        {"type": "content", "content": {"type": "text", "text": lines}},
        {"type": "diff", "path": "/x/<b>a\u{1b}[31m.rs", "oldText": "a\n", "newText": "b\n"},
    ]});
    let bench = Bench::talking(&json!([[call("completed", content)]]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_for(&server, &own, "ready");
    let page = entries(&server, &own, "");
    let tool = &page["entries"][1];
    assert!(tool["output"].as_str().unwrap().len() <= 8 * 1024);
    let read = |reference: &Value| {
        let (mut all, mut offset) = (String::new(), 0);
        let (run, rest) = reference["id"].as_str().unwrap().split_once('/').unwrap();
        loop {
            let path = format!("/api/runs/{run}/evidence/{rest}?offset={offset}&limit=10000");
            let part = server.get(&path);
            let text = part["text"].as_str().or(part["patch"].as_str());
            all += text.unwrap_or_else(|| panic!("{part}"));
            match part["next"].as_u64() {
                Some(next) => offset = next,
                None => return all,
            }
        }
    };
    assert_eq!(read(&tool["all_output"]), lines);
    let patch = read(&tool["changes"][0]["evidence"]);
    assert!(patch.contains("-a\n+b\n"), "{patch}");
    assert!(!patch.contains('\u{1b}'), "{patch}");
    for name in [
        "0/output.txt",
        "999/output.txt",
        "x/y",
        "../said.jsonl",
        "1/..%2f..%2fsaid.jsonl",
    ] {
        let path = format!("/api/runs/{own}/evidence/{name}");
        let (status, _) = server.request("GET", &path, None);
        assert!(matches!(status, 400 | 404), "{name}: {status}");
    }
}

/// Every name that evidence of a conversation can have, tried at every place in its record.
fn all_evidence(bench: &Bench, server: &Server, conversation: &str) -> Vec<String> {
    let record = bench.talk_dir(conversation).join("events.jsonl");
    let (mut names, mut start) = (vec!["copy/removed.diff".to_owned()], 0);
    for line in fs::read_to_string(record).unwrap().split_inclusive('\n') {
        names.extend(
            ["output.txt", "change-0.diff", "change-1.diff"].map(|name| format!("{start}/{name}")),
        );
        start += line.len();
    }
    for line in said(bench, conversation).lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        names.push(format!("{}/along-0.txt", line["id"].as_str().unwrap()));
    }
    names.retain(|name| {
        let path = format!("/api/runs/{conversation}/evidence/{name}");
        server.request("GET", &path, None).0 == 200
    });
    names
}

#[test]
fn evidence_of_runs_alone_has_none_of_a_conversation() {
    let content = |new: &str| {
        json!([
            {"type": "content", "content": {"type": "text", "text": "All of the output"}},
            {"type": "diff", "path": "/copy/greeting.txt", "oldText": "a\n", "newText": new},
        ])
    };
    let changed = json!({"send": ["session/update", {"sessionId": "s1", "update": {
        "sessionUpdate": "tool_call", "toolCallId": "t", "title": "Write", "kind": "edit",
        "status": "completed", "content": content("b\n"),
    }}]});
    let asked = json!({"request": {
        "toolCallId": "2", "title": "Write it", "kind": "edit",
        "locations": [{"path": "/copy/greeting.txt"}], "content": content("c\n"),
    }});
    let bench = Bench::talking(&json!([
        [{"run": "echo changed > greeting.txt"}, changed, {"say": "Done"}],
        [asked, "answered"],
        [{"say": "Read"}],
    ]));
    let server = bench.serve();
    let card = json!({"title": "A card", "text": "What is on it"});
    let message = |text: &str| json!({"text": text, "key": text, "along": [card]});
    let mut first = message("First");
    first["product"] = "shop".into();
    let own = id(&server.post("/api/conversations", &first));
    wait_for(&server, &own, "ready");
    let path = format!("/api/conversations/{own}");
    server.post(&format!("{path}/messages"), &message("Second"));
    wait_for(&server, &own, "asking");
    server.post(&format!("{path}/messages"), &message("Third"));
    assert_eq!(server.get(&path)["waiting"][0]["text"], "Third");

    // Whether there is such a conversation makes no difference to the answer.
    let refused = |names: &[String]| {
        for name in names {
            let of_runs = |id: &str| {
                let path = format!("/api/runs/{id}/evidence/{name}?of=run");
                let (status, answer) = server.request("GET", &path, None);
                (status, answer.to_string().replace(id, "<id>"))
            };
            let answer = of_runs(&own);
            assert_eq!(answer.0, 404, "{name}: {}", answer.1);
            assert_eq!(answer, of_runs("nothing-has-this-id"), "{name}");
        }
    };
    let ends = |names: &[String]| {
        let mut ends: Vec<_> = names
            .iter()
            .map(|name| name.split_once('/').unwrap().1.to_owned())
            .collect();
        ends.sort_unstable();
        ends
    };
    let along = ["along-0.txt"; 3];
    let of_calls = ["change-1.diff", "change-1.diff", "output.txt", "output.txt"];
    let names = all_evidence(&bench, &server, &own);
    assert_eq!(ends(&names), [&along[..], &of_calls].concat(), "{names:?}");
    refused(&names);
    refused(&["1/output.txt", "m9/along-0.txt", "copy/removed.diff"].map(str::to_owned));

    server.post(
        &format!("{path}/answer"),
        &json!({"request": "r1", "answer": "once"}),
    );
    wait_until("its end", || {
        let now = server.get(&path);
        now["state"] == "ready" && now["turn"] == 3 && now["runner"] == false
    });
    let mut sure = json!({});
    wait_until("the copy to be removed", || {
        let (_, answer) = server.request("POST", &format!("{path}/remove-copy"), Some(&sure));
        sure = json!({"sure": answer["sure"]});
        answer["done"] == true
    });
    let names = all_evidence(&bench, &server, &own);
    let removed = ["removed.diff"];
    assert_eq!(
        ends(&names),
        [&along[..], &of_calls, &removed].concat(),
        "{names:?}"
    );
    refused(&names);

    // An id is compared as a whole, also next to a run that is there.
    let run = bench.start();
    let visits = bench.wait_for(&run, "waiting")["visits"].take();
    let log = visits[0]["evidence"][0]["id"].as_str().unwrap();
    let log = log.split_once('/').unwrap().1;
    let (attempt, file) = log.split_once('/').unwrap();
    let of_runs = |place: &str| {
        let path = format!("/api/runs/{place}?of=run");
        server.request("GET", &path, None)
    };
    assert_eq!(of_runs(&format!("{run}/evidence/{log}")).0, 200);
    let (loud, loud_run) = (own.to_uppercase(), run.to_uppercase());
    let up = "%2e%2e%2f%2e%2e%2fconversations%2f";
    for place in [
        format!("{loud}/evidence/m1/along-0.txt"),
        format!("{own}%20/evidence/m1/along-0.txt"),
        format!("{own}%2Fm1/evidence/m1/along-0.txt"),
        format!("{own}%2Fm1%2Falong-0.txt/evidence/m1/along-0.txt"),
        format!("{up}{own}/evidence/m1/along-0.txt"),
        format!("%2e%2e%2fconversations%2f{own}/evidence/copy/removed.diff"),
        format!("{run}%2F{own}/evidence/m1/along-0.txt"),
        format!("{run}%2F{up}{own}/evidence/m1/along-0.txt"),
        format!("{run}/evidence/{own}/along-0.txt"),
        format!("{run}/evidence/{own}/m1%2Falong-0.txt"),
        format!("{run}/evidence/{attempt}/{up}{own}%2Fsaid.jsonl"),
        format!("{run}/evidence/%2e%2e/{up}{own}%2Fevents.jsonl"),
        format!("{run}/evidence/{attempt}/%2e%2e%2f{attempt}%2f{file}"),
        format!("{run}/evidence/{attempt}%2F{file}/{file}"),
        format!("{run}/evidence/{attempt}/{}", file.to_uppercase()),
        format!("{loud_run}/evidence/{log}"),
    ] {
        let (status, answer) = of_runs(&place);
        assert_eq!(status, 404, "{place}: {answer}");
        let fields: Vec<_> = answer.as_object().unwrap().keys().collect();
        assert_eq!(fields, ["error"], "{place}");
    }
}

#[test]
fn a_damaged_conversation_is_listed_and_a_removed_one_is_not() {
    let turn = json!([{"say": "one"}]);
    let bench = Bench::talking(&json!([turn, turn]));
    let server = bench.serve();
    let own = start(&server, "First");
    wait_until("its end", || {
        server.get(&format!("/api/conversations/{own}"))["runner"] == false
            && wait_for(&server, &own, "ready")["turn"] == 1
    });
    assert_eq!(entries(&server, &own, "")["entries"][0]["text"], "First");
    let other = id(&server.post("/api/conversations", &new("Find me", "other")));
    wait_for(&server, &other, "ready");
    let found = server.get("/api/conversations?text=find&state=ready");
    assert_eq!(id(&found["conversations"][0]), other);
    assert_eq!(found["conversations"].as_array().unwrap().len(), 1);
    let first = server.get("/api/conversations?limit=1");
    assert_eq!(
        (id(&first["conversations"][0]), &first["more"]),
        (other.clone(), &json!(true))
    );
    let next = server.get(&format!("/api/conversations?limit=1&before={other}"));
    assert_eq!(
        (id(&next["conversations"][0]), &next["more"]),
        (own.clone(), &json!(false))
    );

    fs::write(bench.talk_dir(&own).join("conversation.json"), "{").unwrap();
    let mut damaged = Value::Null;
    wait_until("the damage", || {
        damaged = server.get(&format!("/api/conversations/{own}"));
        damaged["problems"] != json!([])
    });
    assert_eq!(damaged.get("state"), None, "{damaged}");
    assert!(bench.flab(&["conversations"]).contains("unknown"));

    fs::remove_dir_all(bench.talk_dir(&own)).unwrap();
    let (status, _) = server.request("GET", &format!("/api/conversations/{own}/entries"), None);
    assert_eq!(status, 404);
    // Nothing of it is left in the index either.
    server.get("/api/conversations");
    let db = rusqlite::Connection::open(bench.data().join("entries.db")).unwrap();
    let count = "SELECT (SELECT count(*) FROM entry WHERE conversation = ?1)
        + (SELECT count(*) FROM piece WHERE conversation = ?1)";
    let left: u32 = db.query_row(count, [&own], |row| row.get(0)).unwrap();
    assert_eq!(left, 0);
}

/// A conversation with the scripted program in place of `claude`, and what to serve it with.
fn with_claude(bench: &Bench, script: &Value) -> [(&'static str, String); 2] {
    let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
    let claude = flab.with_file_name("examples").join("fake-claude");
    assert!(
        claude.exists(),
        "build it with: cargo build -p flab --examples"
    );
    bench.write("claude/script.json", &script.to_string());
    [
        ("FLAB_CLAUDE", claude.to_str().unwrap().to_owned()),
        (
            "FAKE_CLAUDE",
            bench.path("claude").to_str().unwrap().to_owned(),
        ),
    ]
}

fn start_with_claude(server: &Server) -> String {
    let new = json!({"text": "Go", "key": "first", "engine": "claude", "place": {"type": "empty"}});
    id(&server.post("/api/conversations", &new))
}

/// Claude Code is started with its list of tasks switched on, unless Flab's settings say not to.
#[test]
fn the_settings_can_keep_flab_from_switching_on_a_list_of_tasks() {
    const SWITCH: &str = "CLAUDE_CODE_ENABLE_TODO_TOOLS";
    // One that this test inherits reaches the engine in both cases.
    let inherited = std::env::var_os(SWITCH).is_some();
    for off in [false, true] {
        let bench = Bench::talking(&json!([]));
        if off {
            bench.change_settings(|settings| settings["task_lists"] = json!(false));
        }
        let variables = with_claude(&bench, &json!({"turns": [[{"say": "Hello."}]]}));
        let variables = variables
            .each_ref()
            .map(|(name, value)| (*name, value.as_str()));
        let server = bench.serve_in(&[], &variables);
        wait_for(&server, &start_with_claude(&server), "ready");
        let got = fs::read_to_string(bench.path("claude/got.jsonl")).unwrap();
        let got = got.lines().map(serde_json::from_str::<Value>);
        let mut sessions = got.map(Result::unwrap).filter(|one| {
            let args = one["args"].as_array();
            args.is_some_and(|args| args.contains(&json!("--session-id")))
        });
        let session = sessions.next().expect("a session began");
        let has = session["env"].as_array().unwrap().contains(&json!(SWITCH));
        assert_eq!(has, !off || inherited, "off: {off}");
    }
}

/// What runs after a turn comes as a message of the engine, as its words do. Whoever asks Flab, or
/// listens to it, learns it from that message, and not only when something else happens.
#[test]
fn everybody_learns_when_a_command_in_the_background_ends() {
    let background = |commands: &[&str]| {
        let tasks: Vec<_> = commands
            .iter()
            .map(|what| json!({"task_id": what, "task_type": "local_bash", "description": what}))
            .collect();
        json!({"send": {"type": "system", "subtype": "background_tasks_changed", "tasks": tasks}})
    };
    let bench = Bench::talking(&json!([]));
    // Long enough that the engine is still there when the test has looked.
    bench.change_settings(|settings| settings["idle_minutes"] = json!(0.07));
    let script = json!({"turns": [[
        {"state": "running"},
        background(&["Serve"]),
        {"say": "started"},
        {"result": true},
        {"state": "idle"},
        {"until": bench.path("go")},
        background(&[]),
    ]]});
    let variables = with_claude(&bench, &script);
    let variables = variables
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let server = bench.serve_in(&[], &variables);
    let own = start_with_claude(&server);
    let look = || server.get(&format!("/api/conversations/{own}"));
    wait_until("the command after the turn", || {
        let now = look();
        now["turn"] == 1 && now["runs_on"]["commands"] == json!(["Serve"])
    });
    assert_eq!(look()["state"], "working");
    let cursor = server.events(None).next().cursor;

    // Nobody asks from here on: who listens is told.
    let mut listening = server.events(Some(&cursor));
    bench.let_go();
    wait_until("the news that it changed", || {
        listening.next_of("conversation.changed").about == own
    });
    let now = look();
    assert_eq!(now["state"], "ready", "{now}");
    assert!(now["runs_on"].is_null(), "{now}");
    // Only the engine's message said so: it wasn't stopped yet, and nothing else was recorded.
    let record = fs::read_to_string(bench.talk_dir(&own).join("events.jsonl")).unwrap();
    assert!(!record.contains("engine.stopping"), "{record}");
}

/// Conversations of before have this file too.
#[test]
fn the_file_of_claude_codes_cost_is_not_said_to_be_somebody_elses() {
    let bench = Bench::talking(&json!([]));
    let script = json!({"turns": [[{"say": "Done"}, {"result": true}]]});
    let variables = with_claude(&bench, &script);
    let variables = variables
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let server = bench.serve_in(&[], &variables);
    let own = start_with_claude(&server);
    let folder = bench.talk_dir(&own);
    wait_until("the end of the turn and of the runner", || {
        let now = server.get(&format!("/api/conversations/{own}"));
        now["state"] == "ready"
            && now["turn"] == 1
            && !flab_runner::talk::has_runner(&folder).unwrap()
    });
    let costs: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|one| one.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("claude-"))
        .collect();
    assert_eq!(costs.len(), 1, "{costs:?}");
    let named = || {
        let path = format!("/api/conversations/{own}/delete");
        server.post(&path, &json!({}))["loses"]["others"].clone()
    };
    assert_eq!(named(), Value::Null);
    fs::write(folder.join("claude-notes.json"), "{}").unwrap();
    assert_eq!(named(), json!(["claude-notes.json"]));
    // The right name, and something else in it.
    fs::write(folder.join(&costs[0]), "mine").unwrap();
    assert_eq!(named(), json!([costs[0], "claude-notes.json"]));
}
