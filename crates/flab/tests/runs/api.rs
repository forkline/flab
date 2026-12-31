//! Flab over HTTP.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use jiff::Timestamp;
use serde_json::{Value, json};

use crate::bench::{Bench, approve, id, wait_until, write};

fn new_run() -> Value {
    json!({"product": "shop", "text": "# Answer right\nPlease."})
}

#[test]
fn a_run_from_start_to_branch() {
    let bench = Bench::new(json!([[write("wrong")], [write("right")]]), approve(1));
    let server = bench.serve();
    let started = server.post("/api/runs", &new_run());
    let run = format!("/api/runs/{}", id(&started));
    assert_eq!(started["title"], "Answer right");

    wait_until("a question", || server.get(&run)["state"] == "waiting");
    let waiting = server.get(&run);
    let flab_commit = bench.git("flab", &["rev-parse", "HEAD"]);
    assert_eq!(waiting["factory"], format!("feature@{flab_commit}"));
    assert_eq!(waiting["commit"], bench.git("shop", &["rev-parse", "HEAD"]));
    assert_eq!(waiting["usage"]["tokens"]["input"], 30);
    assert_eq!(waiting["usage"]["cost"], Value::Null);
    assert_eq!(waiting["problems"], json!([]));
    let visits = waiting["visits"].as_array().unwrap();
    let path = visits.iter().map(|visit| {
        let outcome = visit["outcome"].as_str().unwrap_or("-");
        format!("{} {} {outcome}", visit["stage"], visit["state"])
    });
    assert_eq!(
        path.collect::<Vec<_>>(),
        [
            r#""build" "finished" failed"#,
            r#""build" "finished" passed"#,
            r#""review" "finished" approved"#,
            r#""ship" "waiting" -"#,
        ]
    );

    // The whole factory, also what the run hasn't reached.
    assert_eq!(waiting["start"], "build");
    let next = |routes: [(&str, &str); 2]| {
        let routes = routes.map(|(outcome, to)| json!({"outcome": outcome, "to": to}));
        json!(routes)
    };
    assert_eq!(
        waiting["stages"],
        json!([
            {
                "name": "build", "type": "worker", "worker": "builder", "engine": "builder",
                "model": "fake/m", "checks": ["test"],
                "next": next([("passed", "review"), ("failed", "build")]),
            },
            {
                "name": "review", "type": "worker", "worker": "reviewer", "engine": "reviewer",
                "model": "fake/m", "checks": [],
                "next": next([("approved", "ship"), ("changes", "build")]),
            },
            {
                "name": "ship", "type": "ask", "question": "Accept this change?",
                "next": next([("accept", "done"), ("reject", "build")]),
            },
        ])
    );

    // Each visit has the evidence of its own work, and the question has the diff to decide on.
    let evidence = |visit: usize, kind: &str| {
        let evidence = visits[visit]["evidence"].as_array().unwrap().iter();
        let found = evidence.clone().find(|one| one["type"] == kind).unwrap();
        let path = found["id"].as_str().unwrap().split_once('/').unwrap().1;
        let read = server.get(&format!("{run}/evidence/{path}"));
        assert_eq!(server.get(&format!("{run}/evidence/{path}?of=run")), read);
        read
    };
    assert_eq!(evidence(0, "check")["status"], "failed");
    assert_eq!(evidence(0, "check")["log"], "wrong\n");
    assert_eq!(evidence(1, "check")["status"], "passed");
    let log = evidence(0, "log");
    assert_eq!(
        (&log["name"], log["text"].is_string()),
        (&json!("engine"), true)
    );
    assert!(
        evidence(0, "diff")["patch"]
            .as_str()
            .unwrap()
            .contains("+wrong")
    );
    assert!(
        evidence(3, "diff")["patch"]
            .as_str()
            .unwrap()
            .contains("+right")
    );
    assert_eq!(visits[3].get("seconds"), None);
    // Not as texts: without its last zeros, an earlier time can come after a later one.
    let started: Vec<Timestamp> = visits
        .iter()
        .map(|visit| visit["started"].as_str().unwrap().parse().unwrap())
        .collect();
    assert!(started.is_sorted(), "{started:?}");

    let answer = json!({"question": 1, "answer": "accept"});
    server.post(&format!("{run}/answer"), &answer);
    wait_until("the end", || server.get(&run)["state"] == "finished");
    let finished = server.get(&run);
    assert_eq!(finished["result"], "succeeded", "{finished:#}");
    assert_eq!(finished["branch"]["name"], "flab/answer-right");
    assert_eq!(
        bench.git("shop", &["show", "flab/answer-right:answer"]),
        "right"
    );
    assert_eq!(bench.git("shop", &["status", "--porcelain"]), "");

    let (status, refusal) = server.request("POST", &format!("{run}/answer"), Some(&answer));
    assert_eq!(status, 409, "{refusal}");
    for action in ["cancel", "resume"] {
        let (status, refusal) = server.request("POST", &format!("{run}/{action}"), None);
        assert_eq!(status, 409, "{refusal}");
    }
    assert_eq!(server.get(&run), finished);
}

#[test]
fn work_items_come_first_and_can_have_several_runs() {
    let bench = Bench::new(json!([[write("right")], [write("right")]]), approve(2));
    let server = bench.serve();
    let work = server.post("/api/work", &json!({"text": "Why is it one cent off?"}));
    assert_eq!(work.get("product"), None);
    let work_id = id(&work);
    assert_eq!(server.get(&format!("/api/work/{work_id}")), work);
    assert_eq!(server.get("/api/work"), json!({"work": [work]}));

    let (status, refusal) = server.request("POST", "/api/runs", Some(&json!({"work": work_id})));
    assert_eq!(
        (status, &refusal["error"]),
        (400, &json!("choose a `product`"))
    );
    let new = json!({"work": work_id, "product": "shop"});
    let first = id(&server.post("/api/runs", &new));
    bench.wait_for(&first, "waiting");
    let second = id(&server.post("/api/runs", &new));
    assert_ne!(first, second);

    let runs = |filter: &str| {
        let runs = server.get(&format!("/api/runs{filter}"));
        runs["runs"]
            .as_array()
            .unwrap()
            .iter()
            .map(id)
            .collect::<Vec<_>>()
    };
    assert_eq!(runs(""), [second.clone(), first.clone()]);
    assert_eq!(
        runs(&format!("?work={work_id}&product=shop")),
        [second, first]
    );
    assert_eq!(runs("?product=other"), [""; 0]);
    assert_eq!(server.get("/api/work")["work"].as_array().unwrap().len(), 1);
}

#[test]
fn products_say_whether_a_run_can_start() {
    let bench = Bench::simple();
    bench.write("flab/products/broken/product.yaml", "name: other\n");
    bench.write(
        "flab/products/away/product.yaml",
        "name: away\nrepositories: [example.com/away]\n",
    );
    bench.write("flab/products/README.md", "Not a product.");
    let run = bench.start();
    let server = bench.serve();
    let products = server.get("/api/products");
    let products = products["products"].as_array().unwrap();
    let names: Vec<_> = products.iter().map(|product| &product["name"]).collect();
    assert_eq!(names, ["away", "broken", "shop"]);

    let commit = bench.git("flab", &["rev-parse", "HEAD"]);
    let reference = |kind: &str, id: &str| json!({"connection": "local", "kind": kind, "id": id});
    let shop = json!({
        "ref": reference("flab/product", "shop"),
        "name": "shop",
        "factory": format!("feature@{commit}"),
        "repository_known": true,
        "problems": [],
        "runs": [reference("flab/run", &run)],
    });
    assert_eq!(products[2], shop);
    assert_eq!(server.get("/api/products/shop"), shop);
    assert_eq!(server.get("/api/products/broken"), products[1]);
    for (product, reason) in [
        (&products[0], "where example.com/away is"),
        (&products[1], "product.yaml:1"),
    ] {
        assert_eq!(product["repository_known"], false);
        assert_eq!(product.get("factory"), None);
        let problem = product["problems"][0].as_str().unwrap();
        assert!(problem.contains(reason), "{problem}");
    }
    for (name, status) in [("nothing", 404), ("README.md", 400), ("..%2Fshop", 400)] {
        let path = format!("/api/products/{name}");
        assert_eq!(server.request("GET", &path, None).0, status, "{name}");
    }

    fs::rename(bench.path("shop"), bench.path("moved")).unwrap();
    let moved = server.get("/api/products/shop");
    assert_eq!(moved["repository_known"], false);
    assert!(
        moved["problems"][0]
            .as_str()
            .unwrap()
            .contains("there is no folder")
    );
    bench.settings(&json!({}));
    let (status, refusal) = server.request("GET", "/api/products", None);
    assert_eq!(status, 400, "{refusal}");
}

#[test]
fn asking_twice_with_the_same_key_starts_one_run() {
    let bench = Bench::simple();
    // Two cores at once, so nothing in memory can help.
    let servers = [bench.serve(), bench.serve()];
    let mut new = new_run();
    new["key"] = "a click".into();
    let ids: Vec<_> = std::thread::scope(|scope| {
        let asking = [0, 1, 0, 1].map(|server| {
            let (server, new) = (&servers[server], &new);
            scope.spawn(move || id(&server.post("/api/runs", new)))
        });
        asking.into_iter().map(|one| one.join().unwrap()).collect()
    });
    assert!(ids.iter().all(|id| *id == ids[0]), "{ids:?}");
    assert_eq!(
        servers[0].get("/api/runs")["runs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        servers[0].get("/api/work")["work"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Nothing that was prepared in vain is left.
    assert_eq!(fs::read_dir(bench.data().join("runs")).unwrap().count(), 1);

    new["text"] = "Something else".into();
    let (status, refusal) = servers[1].request("POST", "/api/runs", Some(&new));
    assert_eq!(status, 409, "{refusal}");
}

#[test]
fn a_comment_follows_the_last_event_of_a_burst() {
    let bench = Bench::held();
    let server = bench.serve();
    let mut events = server.events(None);
    let soon = Duration::from_secs(5);
    assert_eq!(events.next().kind, "reset");
    assert!(events.comment_within(soon));
    server.post("/api/work", &json!({"text": "One"}));
    assert_eq!(events.next().kind, "work.created");
    assert!(events.comment_within(soon));
    // Then there is nothing, until the keep-alive.
    assert!(!events.comment_within(Duration::from_secs(2)));
}

#[test]
fn a_client_that_reconnects_misses_nothing() {
    let bench = Bench::held();
    let server = bench.serve();
    let mut events = server.events(None);
    let start = events.next();
    assert_eq!(start.kind, "reset");
    let work = server.post("/api/work", &json!({"text": "One"}));
    let seen = events.next();
    assert_eq!(
        (seen.kind.as_str(), &seen.about),
        ("work.created", &id(&work))
    );
    drop(events);
    server.stop();

    // While nobody listens and nothing serves.
    let run = bench.start();
    let server = bench.serve();
    let mut events = server.events(Some(&seen.cursor));
    assert_eq!(events.next().kind, "work.created");
    let created = events.next();
    assert_eq!(
        (created.kind.as_str(), &created.about),
        ("run.created", &run)
    );
    // Live again.
    bench.let_go();
    let mut last = created;
    while server.get(&format!("/api/runs/{run}"))["state"] != "waiting" {
        last = events.next();
        assert_eq!((last.kind.as_str(), &last.about), ("run.changed", &run));
    }
    drop(events);
    server.post(&format!("/api/runs/{run}/cancel"), &json!({}));
    assert_eq!(server.events(Some(&last.cursor)).next().kind, "run.changed");

    // Once more from the first cursor gives the same again.
    let mut again = server.events(Some(&start.cursor));
    assert_eq!(again.next(), seen);
    assert_eq!(server.events(Some("other-1")).next().kind, "reset");
}

#[test]
fn only_programs_of_this_user_get_in() {
    let bench = Bench::simple();
    let server = bench.serve();
    let (host, token) = (server.address.as_str(), format!("Bearer {}", server.token));
    let port = host.rsplit_once(':').unwrap().1;
    let ok = [("Host", host), ("Authorization", token.as_str())];
    let status = |headers: &[(&str, &str)]| server.send("GET", "/api/runs", headers, None).0;

    assert_eq!(status(&ok), 200);
    let local = format!("localhost:{port}");
    assert_eq!(status(&[("Host", &local), ok[1]]), 200);
    let own_page = format!("http://{host}");
    assert_eq!(status(&[ok[0], ok[1], ("Origin", &own_page)]), 200);

    assert_eq!(status(&ok[..1]), 401);
    let wrong = format!("Bearer {}", "0".repeat(server.token.len()));
    for wrong in [
        "",
        "Bearer ",
        &server.token,
        &wrong,
        &token[..token.len() - 1],
    ] {
        assert_eq!(status(&[ok[0], ("Authorization", wrong)]), 401, "{wrong}");
    }
    let rebound = format!("evil.example:{port}");
    for host in ["evil.example", "127.0.0.1", "127.0.0.1:1", &rebound] {
        assert_eq!(status(&[("Host", host), ok[1]]), 403, "{host}");
    }
    let secure = format!("https://{host}");
    for origin in [
        "http://evil.example",
        "null",
        "",
        "http://127.0.0.1:1",
        &secure,
    ] {
        assert_eq!(status(&[ok[0], ok[1], ("Origin", origin)]), 403, "{origin}");
    }
    // Also where there is nothing, and for requests that change something.
    let nowhere = server.send("GET", "/api/nothing", &ok[..1], None);
    assert_eq!(nowhere.0, 401);
    let start = server.send("POST", "/api/runs", &ok[..1], Some(&new_run()));
    assert_eq!(start.0, 401);
    assert_eq!(server.get("/api/runs"), json!({"runs": []}));

    let mode = |path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(bench.data()), 0o700);
    assert_eq!(mode(bench.data().join("token")), 0o600);
    let token = server.token.clone();
    server.stop();
    assert_eq!(bench.serve().token, token);

    fs::set_permissions(bench.data(), PermissionsExt::from_mode(0o755)).unwrap();
    let refusal = bench.refusal(&["list"]);
    assert!(refusal.contains("other users can open"), "{refusal}");
}

#[test]
fn evidence_stays_inside_the_run() {
    let bench = Bench::simple();
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let server = bench.serve();
    let status = |path: &str| server.request("GET", path, None).0;
    assert_eq!(
        status(&format!("/api/runs/{run}/evidence/1/diff.patch")),
        200
    );
    for path in [
        "../../token",
        "1/..%2F..%2Frun.json",
        "..%2F..%2F../token",
        "%2E%2E/run.json",
        "1/%2Fetc%2Fpasswd",
        "1/nothing",
        "9/diff.patch",
    ] {
        assert_eq!(
            status(&format!("/api/runs/{run}/evidence/{path}")),
            404,
            "{path}"
        );
    }
    for run in ["..", "%2E%2E", "..%2F..", ".", "%2Fetc", ""] {
        assert_eq!(status(&format!("/api/runs/{run}")), 404, "{run}");
        assert_eq!(
            status(&format!("/api/runs/{run}/evidence/1/diff.patch")),
            404
        );
    }

    // An engine can write to the folder of its run.
    let evidence = bench.run_dir(&run).join("evidence/1");
    let secret = bench.data().join("token");
    fs::remove_file(evidence.join("diff.patch")).unwrap();
    std::os::unix::fs::symlink(&secret, evidence.join("diff.patch")).unwrap();
    assert_eq!(
        status(&format!("/api/runs/{run}/evidence/1/diff.patch")),
        400
    );
    let record = bench.run_dir(&run).join("events.jsonl");
    let events = fs::read_to_string(&record).unwrap();
    let events = events.replace("evidence/1/check-test.log", secret.to_str().unwrap());
    fs::write(record, events).unwrap();
    let path = format!("/api/runs/{run}/evidence/{}", secret.display());
    assert_ne!(status(&path), 200);
    assert_ne!(
        status(&format!("/api/runs/{run}/evidence/1/check-test.log")),
        200
    );
}

#[test]
fn a_large_diff_comes_in_parts() {
    let bench = Bench::new(
        json!([[{"run": "seq 1000000 > many; echo right > answer"}]]),
        approve(1),
    );
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let server = bench.serve();
    let diff = fs::read_to_string(bench.run_dir(&run).join("evidence/1/diff.patch")).unwrap();
    let path = format!("/api/runs/{run}/evidence/1/diff.patch");

    let mut text = String::new();
    let mut parts = 0;
    let mut next = json!(0);
    while let Some(offset) = next.as_u64() {
        let part = server.get(&format!("{path}?offset={offset}"));
        assert_eq!(part["size"], diff.len());
        assert_eq!(part["offset"], text.len());
        text += part["patch"].as_str().unwrap();
        assert!(text.ends_with('\n'));
        next = part["next"].clone();
        parts += 1;
    }
    assert!(
        text == diff && parts == 2,
        "{} of {}",
        text.len(),
        diff.len()
    );

    let small = server.get(&format!("{path}?offset=5&limit=3"));
    assert_eq!(
        (&small["patch"], &small["next"]),
        (&json!("--g"), &json!(8))
    );
    let past = server.get(&format!("{path}?offset=999999999"));
    assert_eq!((&past["patch"], past.get("next")), (&json!(""), None));
}

#[test]
fn mistakes_are_explained() {
    let bench = Bench::simple();
    let server = bench.serve();
    for (body, status, reason) in [
        (json!({"product": "shop"}), 400, "give either `work`"),
        (
            json!({"product": "shop", "text": " \n"}),
            400,
            "the work item is empty",
        ),
        (
            json!({"product": "shop", "text": "x", "sped": 1}),
            400,
            "unknown field `sped`",
        ),
        (
            json!({"product": "shp", "text": "x"}),
            404,
            "no product `shp`",
        ),
        (
            json!({"product": "../flab", "text": "x"}),
            400,
            "isn't a name",
        ),
        (
            json!({"work": "nothing", "product": "shop"}),
            404,
            "no work item",
        ),
        (
            json!({"product": "shop", "text": "x", "factory": "ftr"}),
            404,
            "no factory ftr@",
        ),
        (
            json!({"product": "shop", "text": "x", "commit": "nope"}),
            400,
            "no commit \"nope\"",
        ),
        (
            json!({"product": "shop", "text": "x", "factory": "feature@0000000"}),
            400,
            "no commit \"0000000\"",
        ),
    ] {
        let (actual, refusal) = server.request("POST", "/api/runs", Some(&body));
        let message = refusal["error"].as_str().unwrap();
        assert_eq!(actual, status, "{body}: {message}");
        assert!(message.contains(reason), "{body}: {message}");
    }
    // Nothing of these is left behind.
    assert_eq!(server.get("/api/work"), json!({"work": []}));
    assert_eq!(fs::read_dir(bench.data().join("runs")).unwrap().count(), 0);
}

#[test]
fn a_run_can_use_the_factories_of_the_latest_commit() {
    let bench = Bench::simple();
    let server = bench.serve();
    bench.write("flab/factories/solo/factory.yaml", "name: solo\n");
    bench.write("flab/factories/README.md", "Not a factory");
    // The name and the commit that has it, if one does.
    let listed = || {
        let list = server.get("/api/factories");
        let all = list["factories"].as_array().unwrap().iter();
        all.map(|one| (one["name"].clone(), one["commit"].clone()))
            .collect::<Vec<_>>()
    };
    let commit = bench.git("flab", &["rev-parse", "HEAD"]);
    let feature = (json!("feature"), json!(commit));
    assert_eq!(listed(), [feature, (json!("solo"), Value::Null)]);
    let commit = bench.commit("flab");
    let all = ["feature", "solo"].map(|name| (json!(name), json!(commit)));
    assert_eq!(listed(), all);

    bench.settings(&json!({}));
    let (status, refusal) = server.request("GET", "/api/factories", None);
    assert_eq!(status, 400);
    let hint = refusal["error"].as_str().unwrap();
    assert!(hint.contains("flab_repository"), "{hint}");
}

#[test]
fn a_warning_when_the_result_has_a_binary_or_large_file() {
    // Create a binary file (2 MB) using dd.
    let binary = "dd if=/dev/zero of=core.dump bs=1024 count=2048 2>/dev/null";
    let bench = Bench::new(
        json!([[json!({"run": binary}), write("right")]]),
        approve(1),
    );
    let server = bench.serve();
    let started = server.post("/api/runs", &new_run());
    let run = format!("/api/runs/{}", id(&started));

    wait_until("a question", || server.get(&run)["state"] == "waiting");
    let waiting = server.get(&run);
    let warning = waiting["warning"].as_array().unwrap();
    assert_eq!(warning.len(), 1);
    assert_eq!(warning[0]["name"], "core.dump");
    assert_eq!(warning[0]["binary"], true);
    assert!(warning[0]["size"].as_u64().unwrap() >= 2_000_000);
}

#[test]
fn a_run_tells_which_agents_its_agent_started_and_what_they_do() {
    let child = |id: &str, parent: &str, more: Value| {
        let mut params = json!({"childSessionId": id, "parentSessionId": parent, "title": id});
        let object = params.as_object_mut().unwrap();
        object.extend(more.as_object().unwrap().clone());
        json!({"send": ["opencode/session/child_update", params]})
    };
    let status =
        |id, parent, status| child(id, parent, json!({"type": "status", "status": status}));
    let call = json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "a: cargo test"});
    // They work until this test has seen them, or for a minute.
    let folder = tempfile::tempdir().unwrap();
    let seen = folder.path().join("seen");
    let until_seen = format!(
        "for n in $(seq 600); do test -e '{}' && break; sleep 0.1; done",
        seen.display()
    );
    let builder = json!([[
        status("a", "s1", "running"),
        "end_turn",
        {"think": 500},
        status("b", "a", "running"),
        child("a", "s1", json!({"type": "update", "update": call})),
        {"run": until_seen},
        write("right"),
        status("b", "a", "completed"),
        status("a", "s1", "completed"),
        {"busy": true},
        {"think": 400},
        {"busy": false},
    ]]);
    let bench = Bench::new(builder, approve(1));
    let server = bench.serve();
    let run = bench.start();
    let start = Instant::now();
    let mut both = Value::Null;
    wait_until("both to work", || {
        let run = server.get(&format!("/api/runs/{run}"));
        both = run["visits"][0]["agents"].clone();
        assert!(start.elapsed() < Duration::from_secs(25), "{run:#}");
        both[1]["doing"] == "cargo test"
    });
    // The agent of the stage is on top, and each says who started it and what can be done.
    assert_eq!(both[0]["ref"]["id"], format!("{run}/build/1/main"));
    assert_eq!(both[0]["role"], "builder");
    assert_eq!(both[0]["can"], json!(["stop"]));
    assert_eq!(both[1]["state"], "working");
    assert_eq!(both[1]["parent"], both[0]["ref"]);
    assert_eq!(both[2]["parent"], both[1]["ref"]);
    assert_eq!(both[1]["can"], json!([]));
    assert!(both[1]["cannot"]["message"].is_string(), "{both:#}");
    fs::write(&seen, "").unwrap();

    let waiting = bench.wait_for(&run, "waiting");
    let ended = &waiting["visits"][0]["agents"];
    assert_eq!(ended[1]["state"], "done", "{waiting:#}");
    assert_eq!(ended[1].get("doing"), None);
    let text = bench.flab(&["show", &run]);
    assert!(text.contains("2 subagents, test passed"), "{text}");
    assert!(text.contains(", or more"), "{text}");
}

/// The tokens of connections go through it. What the system knows about such a process belongs to root.
#[cfg(target_os = "linux")]
#[test]
fn nobody_can_look_into_its_memory() {
    use std::os::unix::fs::MetadataExt;

    let bench = Bench::simple();
    let server = bench.serve();
    let about = std::fs::metadata(server.about("environ")).unwrap();
    assert_eq!(about.uid(), 0);
}
