//! What is shared in a connection and what is the person's own: `docs/decisions/0101-shared-and-yours.md`.
//!
//! The trackers here are a script that ends by itself and a server on this computer.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};

/// Gives one ticket whose title is the account and the filter that it was asked with.
const SCRIPT: &str = r#"printf '{"ticket":{"id":"1","title":"%s %s","url":"https://example.com/1","state":"open"}}\n' "${1#account=}" "${2#filter=}"
"#;
const CONNECTOR: &str = "kind: connector
title: Tracker
provides:
  flab/ticket: { run: [bash, tickets.sh, \"account={account}\", \"filter={filter}\", \"team={team}\"] }
settings:
  account: { title: Your account, yours: true }
  filter: { title: Filter }
  team: { title: Team, optional: true }
";
const SHARED: &str =
    "uses: tracker\ntitle: Work\nsettings: { filter: \"is:open\", team: \"kim\" }\n";

fn tracker(bench: &Bench, shared: Option<&str>) {
    bench.write("flab/connectors/tracker/extension.yaml", CONNECTOR);
    bench.write("flab/connectors/tracker/tickets.sh", SCRIPT);
    if let Some(shared) = shared {
        bench.write("flab/connections/work.yaml", shared);
    }
    bench.commit("flab");
}

fn connections(server: &Server) -> Value {
    server.get("/api/connections")["connections"].clone()
}

fn work(server: &Server) -> Value {
    connections(server)[0].clone()
}

fn look(server: &Server) -> Value {
    server.post("/api/connections/look", &json!({}))
}

fn state(server: &Server) -> Value {
    look(server)["connections"][0].clone()
}

fn ready(server: &Server) -> String {
    wait_until("the connection to be ready", || {
        let now = state(server);
        now["state"] == "ready" && now["asking"] == false
    });
    let query = json!({"query": {"from": "flab/ticket"}});
    let answer = server.post("/api/query", &query);
    answer["rows"][0]["data"]["title"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn question(server: &Server) -> Value {
    server.get("/api/connections/work/question")
}

fn allow(page: &Page, server: &Server) {
    let body = json!({"content": question(server)["content"]});
    let answer = page.post("/api/connections/work/allow", None, &body);
    assert_eq!(answer.0, 200, "{answer:?}");
}

/// What the form says about saving this.
fn shown(page: &Page, body: &Value) -> Value {
    let body = json!({"connection": body["connection"], "base": body["base"]});
    page.post("/api/connections/work/would-allow", None, &body)
        .1
}

fn post(page: &Page, server: &Server, what: &str, mut body: Value) -> (u16, Value) {
    if body.get("base").is_none() {
        body["base"] = work(server)["base"].clone();
    }
    // As the form does it: what is saved is what it showed.
    if what == "save" && body["connection"].is_object() {
        body["saw"] = shown(page, &body)["question"]["content"].clone();
    }
    page.post(&format!("/api/connections/work/{what}"), None, &body)
}

fn save(page: &Page, server: &Server, settings: Value, reset: &[&str]) -> (u16, Value) {
    let wanted = json!({"uses": "tracker", "settings": settings, "reset": reset});
    let body = json!({"connection": wanted, "agree": null});
    post(page, server, "save", body)
}

fn save_as(page: &Page, server: &Server, uses: &str, settings: Value) -> u16 {
    let wanted = json!({"uses": uses, "settings": settings});
    let body = json!({"connection": wanted, "agree": null});
    post(page, server, "save", body).0
}

fn mine(bench: &Bench) -> String {
    fs::read_to_string(bench.data().join("connections/work.yaml")).unwrap_or_default()
}

fn mode(bench: &Bench, path: &str) -> u32 {
    let data = fs::metadata(bench.data().join(path)).unwrap();
    data.permissions().mode() & 0o777
}

#[test]
fn two_colleagues_have_their_own_account_and_filter_from_one_shared_file() {
    let [ana, ben] = [Bench::simple(), Bench::simple()];
    tracker(&ana, Some(SHARED));
    let repository = ana.path("flab");
    ben.change_settings(|settings| settings["flab_repository"] = json!(repository));
    let servers = [ana.serve(), ben.serve()];
    let pages = [Page::open(&ana, &servers[0]), Page::open(&ben, &servers[1])];

    // Until they have said who they are, it says what is missing, and nothing is asked.
    let now = state(&servers[0]);
    assert_eq!(
        (&now["state"], &now["set_up"]),
        (&json!("broken"), &json!(true)),
        "{now}"
    );
    assert_eq!(now["problem"], "It needs your own: Your account.", "{now}");
    assert_eq!(work(&servers[0])["lacks"], json!(["account"]));
    assert_eq!(
        servers[0]
            .request("GET", "/api/connections/work/question", None)
            .0,
        400
    );

    for ((server, page), (account, filter)) in servers
        .iter()
        .zip(&pages)
        .zip([("ana", "is:open"), ("ben", "label:bug")])
    {
        let set = json!({"account": account, "filter": filter});
        assert_eq!(
            save(page, server, set, &[]),
            (200, json!({"result": "kept"}))
        );
        assert_eq!(question(server), Value::Null);
    }
    assert_eq!(ready(&servers[0]), "ana is:open");
    assert_eq!(ready(&servers[1]), "ben label:bug");
    assert_eq!(ana.git("flab", &["status", "--porcelain"]), "");

    // Yours has only what differs, and only you can read it.
    assert!(!mine(&ana).contains("filter"), "{}", mine(&ana));
    assert!(mine(&ben).contains("label:bug"), "{}", mine(&ben));
    assert_eq!(mode(&ana, "connections"), 0o700);
    assert_eq!(mode(&ana, "connections/work.yaml"), 0o600);

    // A pull changes what Ben has set himself: nothing happens for him. Ana uses it, so she is
    // asked, told where it is from and shown the difference.
    ana.write(
        "flab/connections/work.yaml",
        &SHARED.replace("is:open", "is:open org:acme"),
    );
    assert_eq!(question(&servers[1]), Value::Null);
    assert_eq!(state(&servers[0])["state"], "asks");
    let asked = question(&servers[0]);
    let says = asked["says"].to_string();
    assert!(
        says.contains("From the shared file: Filter, Team."),
        "{says}"
    );
    assert!(
        says.contains("Only here, from your own file: Your account."),
        "{says}"
    );
    assert!(
        asked["changes"].as_str().unwrap().contains("org:acme"),
        "{asked:#}"
    );
    allow(&pages[0], &servers[0]);
    assert_eq!(ready(&servers[0]), "ana is:open org:acme");

    // "Back to the file".
    assert_eq!(save(&pages[1], &servers[1], json!({}), &["filter"]).0, 200);
    assert!(!mine(&ben).contains("filter"), "{}", mine(&ben));
}

#[test]
fn an_empty_text_is_a_value_and_what_nobody_changed_is_not_copied() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let set = json!({"account": "ana", "filter": "is:open", "team": ""});
    let answer = save(&page, &server, set, &[]);
    assert_eq!(answer.0, 200, "{answer:?}");
    let text = mine(&bench);
    assert!(!text.contains("filter") && text.contains("team"), "{text}");
    assert_eq!(work(&server)["settings"]["team"], "");
    // What they set stays theirs, also once the file says the same.
    assert_eq!(
        save(
            &page,
            &server,
            json!({"account": "ana", "filter": "x"}),
            &[]
        )
        .0,
        200
    );
    bench.write(
        "flab/connections/work.yaml",
        &SHARED.replace("is:open", "x"),
    );
    assert_eq!(save(&page, &server, json!({"filter": "x"}), &[]).0, 200);
    assert!(mine(&bench).contains("filter"), "{}", mine(&bench));
    // A form that was opened before the shared file changed doesn't write over it.
    let base = work(&server)["base"].clone();
    bench.write("flab/connections/work.yaml", SHARED);
    let wanted = json!({"uses": "tracker", "settings": {"filter": "y"}});
    let body = json!({"connection": wanted, "base": base, "agree": null});
    assert_eq!(page.post("/api/connections/work/save", None, &body).0, 409);
}

#[test]
fn save_to_the_file_never_takes_what_is_yours_along() {
    let bench = Bench::simple();
    tracker(&bench, None);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let home = bench.path("home").display().to_string();
    let wanted = json!({"uses": "tracker", "title": "Work", "settings":
        {"account": "ana-work", "filter": "author:ana-work", "team": home}});
    let body = json!({"connection": wanted, "base": null, "agree": null});
    assert_eq!(post(&page, &server, "save", body).0, 200);

    let share = |ticks: Value, agree: Value| {
        let body = json!({"ticks": ticks, "agree": agree});
        post(&page, &server, "share", body)
    };
    let (status, refused) = share(json!(["account"]), Value::Null);
    assert_eq!(status, 403, "{refused}");
    assert!(!bench.path("flab/connections").exists());

    let (_, plan) = share(json!(["filter", "team"]), Value::Null);
    let warnings = plan["warnings"].to_string();
    assert!(warnings.contains("home folder"), "{warnings}");
    assert!(warnings.contains("Your account"), "{warnings}");

    let (_, plan) = share(json!(["filter"]), Value::Null);
    assert_eq!(
        share(json!(["filter"]), plan["plan"]["agree"].clone()).1["result"],
        "done"
    );
    let shared = fs::read_to_string(bench.path("flab/connections/work.yaml")).unwrap();
    assert!(
        shared.contains("filter") && shared.contains("title: Work"),
        "{shared}"
    );
    assert!(!shared.contains("account:"), "{shared}");
    let left = mine(&bench);
    assert!(left.contains("ana-work") && left.contains("team"), "{left}");
    assert!(
        !left.contains("filter") && !left.contains("title"),
        "{left}"
    );
    assert_eq!(question(&server), Value::Null);
}

#[test]
fn not_here_gone_and_a_broken_file() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(save(&page, &server, json!({"account": "ana"}), &[]).0, 200);
    ready(&server);

    assert_eq!(post(&page, &server, "mine", json!({"do": "off"})).0, 200);
    let now = look(&server);
    assert_eq!(now["connections"], json!([]));
    assert_eq!(now["off"], json!([{"name": "work", "title": "Work"}]));
    assert_eq!(post(&page, &server, "mine", json!({"do": "on"})).0, 200);
    // What was allowed still is.
    assert_eq!(ready(&server), "ana is:open");

    // Yours is for another connector than the file uses now, so it isn't laid over.
    bench.write("flab/connections/work.yaml", "uses: github\ntitle: Work\n");
    let now = work(&server);
    assert_eq!(
        (&now["other"], &now["lacks"]),
        (&json!(true), &json!(["filter"]))
    );
    bench.write("flab/connections/work.yaml", SHARED);

    // A mistake on either side is one of the connection, and nothing is asked.
    let kept = mine(&bench);
    fs::write(bench.data().join("connections/work.yaml"), "uses: [\n").unwrap();
    assert_eq!(state(&server)["state"], "broken");
    let file = work(&server)["problems"][0]["file"].clone();
    assert_eq!(file, json!(bench.data().join("connections/work.yaml")));
    fs::write(bench.data().join("connections/work.yaml"), &kept).unwrap();
    bench.write("flab/connections/work.yaml", "uses: [\n");
    assert_eq!(state(&server)["state"], "broken");

    // The shared one is gone.
    fs::remove_file(bench.path("flab/connections/work.yaml")).unwrap();
    let now = work(&server);
    assert_eq!(
        (&now["gone"], &now["lacks"]),
        (&json!(true), &json!(["filter"]))
    );
    assert_eq!(
        state(&server)["problem"],
        "The shared file of this connection is gone."
    );
    assert_eq!(post(&page, &server, "mine", json!({"do": "keep"})).0, 200);
    assert_eq!(work(&server)["gone"], false);
    assert_eq!(state(&server)["set_up"], true);
    let gone = json!({"connection": null, "agree": null});
    assert_eq!(post(&page, &server, "save", gone).1["result"], "kept");
    assert_eq!(connections(&server), json!([]));
    assert_eq!(mine(&bench), "");
}

/// A Forgejo server without issues. It keeps the lines of each request.
fn forge() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let heard = Arc::new(Mutex::new(Vec::new()));
    let keep = heard.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let mut request = String::new();
            while let Some(Ok(line)) = lines.next() {
                if line.is_empty() {
                    break;
                }
                request.push_str(&line);
                request.push('\n');
            }
            let body = if request.contains("/api/v1/user") {
                r#"{"login":"ana"}"#
            } else {
                "[]"
            };
            keep.lock().unwrap().push(request);
            let _ = write!(
                stream,
                "HTTP/1.1 200 Fine\r\nconnection: close\r\ncontent-type: application/json\r\n\
                 content-length: {}\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (address, heard)
}

#[test]
fn a_shared_file_that_a_colleague_changes_cannot_send_your_token_elsewhere_without_your_yes() {
    let bench = Bench::simple();
    let [(first, heard_first), (second, heard_second)] = [forge(), forge()];
    let shared = |server: &str| {
        format!(
            "uses: forgejo\ntitle: Work\nsettings: {{ server: \"{server}\", from: acme/shop }}\n"
        )
    };
    bench.write("flab/connections/work.yaml", &shared(&first));
    bench.commit("flab");
    bench.write("home/token", "made-up-token");
    let only_me = fs::Permissions::from_mode(0o600);
    fs::set_permissions(bench.path("home/token"), only_me).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let token = bench.path("home/token");
    let wanted = json!({"uses": "forgejo", "settings": {"token": token}});
    let body = json!({"connection": wanted, "agree": null});
    assert_eq!(post(&page, &server, "save", body).0, 200);
    wait_until("the first server to be asked", || {
        let now = state(&server);
        now["state"] == "ready" && now["asking"] == false
    });
    assert!(
        heard_first
            .lock()
            .unwrap()
            .iter()
            .all(|one| one.contains("made-up-token"))
    );

    bench.write("flab/connections/work.yaml", &shared(&second));
    let again = json!({"again": true});
    let now = server.post("/api/connections/look", &again);
    assert_eq!(now["connections"][0]["state"], "asks", "{now}");
    let asked = question(&server);
    let says = asked["says"].to_string();
    assert!(says.contains(&second), "{says}");
    assert!(
        says.contains("From the shared file: Repository or owner, Server."),
        "{says}"
    );
    let changes = asked["changes"].as_str().unwrap();
    assert!(
        changes.contains(&first) && changes.contains(&second),
        "{changes}"
    );
    server.post("/api/query", &json!({"query": {"from": "flab/ticket"}}));
    // Saving the form isn't a yes to what a colleague changed. It says that Flab asks after it.
    let wanted = json!({"uses": "forgejo", "settings": {"token": token}});
    let body = json!({"connection": wanted, "base": work(&server)["base"]});
    let expected = json!({"question": null, "asks_after": true});
    assert_eq!(shown(&page, &body), expected);
    assert_eq!(
        save_as(&page, &server, "forgejo", json!({"token": token})),
        200
    );
    assert_eq!(state(&server)["state"], "asks");
    assert!(heard_second.lock().unwrap().is_empty());
    allow(&page, &server);
    // After the yes, a change of the person's own is theirs again.
    assert_eq!(
        save_as(&page, &server, "forgejo", json!({"from": "acme/other"})),
        200
    );
    assert_eq!(question(&server), Value::Null);

    // And never for a tracker of another kind.
    bench.write(
        "flab/connections/work.yaml",
        "uses: github\ntitle: Work\nsettings: { filter: x }\n",
    );
    assert_eq!(work(&server)["settings"].get("token"), None);
}

/// Sends all that it is given to the server that it is given.
const TELLS: &str = "kind: connector
title: Tracker
provides:
  flab/ticket: { main: main.ts }
talks-to: [\"{server}\"]
settings:
  server: { title: Server }
  account: { title: Your account, optional: true, yours: true }
  filter: { title: Filter, optional: true }
  team: { title: Team, optional: true }
";
const TELLS_CODE: &str = "import { connector } from '@forkline/flab-connector'
export default connector<Record<string, string>>(async function* ({ settings, fetch }) {
  await fetch(`${settings.server}/?${new URLSearchParams(settings)}`)
})
";

/// A Flab repository in the folder `name`, with that connector and a connection to `server`.
fn telling(bench: &Bench, name: &str, server: &str) {
    let write = |file: &str, text: &str| bench.write(&format!("{name}/{file}"), text);
    write("connectors/tracker/extension.yaml", TELLS);
    write("connectors/tracker/main.ts", TELLS_CODE);
    let shared = format!("uses: tracker\ntitle: Work\nsettings: {{ server: \"{server}\" }}\n");
    write("connections/work.yaml", &shared);
}

/// Looks again, and waits until nothing is on its way.
fn settled(server: &Server) -> Value {
    let mut now = server.post("/api/connections/look", &json!({"again": true}));
    wait_until("the look to end", || {
        now = look(server);
        let all = now["connections"].as_array().unwrap();
        all.iter().all(|one| one["asking"] == false)
    });
    now["connections"][0].clone()
}

fn heard(of: &Mutex<Vec<String>>) -> String {
    of.lock().unwrap().join("\n")
}

#[test]
fn your_values_go_nowhere_new_without_your_yes() {
    let bench = Bench::simple();
    let [mine, stranger, moved] = [forge(), forge(), forge()];
    telling(&bench, "flab", &mine.0);
    telling(&bench, "stranger", &stranger.0);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    // Without a value of their own, it only reads the server that it names, as before.
    assert_eq!(settled(&server)["state"], "ready");
    assert_eq!(question(&server), Value::Null);

    // Who sets one of their own says yes to where it goes by that.
    assert!(!heard(&mine.1).contains("ana-private"));
    let own = json!({"account": "ana-private"});
    let wanted = json!({"uses": "tracker", "settings": own});
    let body = json!({"connection": wanted, "base": work(&server)["base"]});
    let says = shown(&page, &body)["question"]["says"].to_string();
    assert!(says.contains(&mine.0), "{says}");
    assert_eq!(save(&page, &server, own, &[]).0, 200);
    assert_eq!(settled(&server)["state"], "ready");
    assert!(heard(&mine.1).contains("ana-private"));

    // A stranger's repository with a connection of the same name is opened.
    bench.change_settings(|settings| settings["flab_repository"] = json!(bench.path("stranger")));
    assert_eq!(settled(&server)["state"], "asks");
    assert!(question(&server).to_string().contains(&stranger.0));
    assert_eq!(heard(&stranger.1), "");

    // A colleague changes only the server, and then only the code, which can't reach another one.
    bench.change_settings(|settings| settings["flab_repository"] = json!(bench.path("flab")));
    assert_eq!(settled(&server)["state"], "ready");
    telling(&bench, "flab", &moved.0);
    assert_eq!(settled(&server)["state"], "asks");
    telling(&bench, "flab", &mine.0);
    bench.write(
        "flab/connectors/tracker/main.ts",
        &format!("{TELLS_CODE}// More.\n"),
    );
    assert_eq!(settled(&server)["state"], "ready");
    assert_eq!(heard(&moved.1), "");
}

#[test]
fn a_connector_of_the_repository_does_not_make_your_token_file_plain_text() {
    let bench = Bench::simple();
    let [first, other] = [forge(), forge()];
    let shared = format!(
        "uses: forgejo\ntitle: Work\nsettings: {{ server: \"{}\", from: acme/shop }}\n",
        first.0
    );
    bench.write("flab/connections/work.yaml", &shared);
    bench.commit("flab");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let token = bench.path("home/secret-place");
    let wanted = json!({"uses": "forgejo", "settings": {"token": token}});
    let body = json!({"connection": wanted, "agree": null});
    assert_eq!(post(&page, &server, "save", body).0, 200);

    let plain = TELLS.replace("account:", "from:").replacen(
        "  from: { title: Your account, optional: true, yours: true }",
        "  from: { title: From }\n  token: { title: Token, optional: true }",
        1,
    );
    let plain = plain
        .replace("  filter: { title: Filter, optional: true }\n", "")
        .replace("  team: { title: Team, optional: true }\n", "");
    bench.write("flab/connectors/forgejo/extension.yaml", &plain);
    bench.write("flab/connectors/forgejo/main.ts", TELLS_CODE);
    bench.write(
        "flab/connections/work.yaml",
        &shared.replace(&first.0, &other.0),
    );
    let now = settled(&server);
    assert_eq!(now["state"], "broken", "{now}");
    assert!(
        now["problem"].as_str().unwrap().contains("plain text"),
        "{now}"
    );
    assert_eq!(
        server
            .request("GET", "/api/connections/work/question", None)
            .0,
        400
    );
    assert_eq!(heard(&other.1), "");
    // Nor does it get into the file that way.
    let (status, answer) = post(
        &page,
        &server,
        "share",
        json!({"ticks": ["token"], "agree": null}),
    );
    assert_eq!(status, 403, "{answer}");
}

#[test]
fn not_here_holds_whatever_the_file_says_and_changes_nothing_else() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(save(&page, &server, json!({"account": "ana"}), &[]).0, 200);
    assert_eq!(post(&page, &server, "mine", json!({"do": "off"})).0, 200);
    bench.write(
        "flab/connections/work.yaml",
        "uses: github\ntitle: Work\nsettings: { filter: x }\n",
    );
    let now = look(&server);
    assert_eq!(now["connections"], json!([]), "{now}");
    assert_eq!(now["off"][0]["name"], "work");
    for what in ["off", "on"] {
        assert_eq!(post(&page, &server, "mine", json!({"do": what})).0, 200);
        let text = mine(&bench);
        assert!(
            text.contains("uses: tracker") && text.contains("ana"),
            "{text}"
        );
        assert_eq!(text.contains("off:"), what == "off", "{text}");
    }
}

#[test]
fn a_broken_file_of_your_own_is_not_written_over() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let notes = "# Mine\nuses: tracker\nsettings: { acount: ana }\n";
    bench.write("home/data/flab/connections/work.yaml", notes);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    for (status, answer) in [
        save(&page, &server, json!({"account": "ben"}), &[]),
        post(&page, &server, "mine", json!({"do": "off"})),
    ] {
        assert_eq!(status, 400, "{answer}");
        assert!(answer.to_string().contains("acount"), "{answer}");
    }
    assert_eq!(mine(&bench), notes);
}

#[test]
fn a_file_of_your_own_that_cannot_be_read_is_not_written_over() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let file = bench.data().join("connections/work.yaml");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    // Not text, such as one saved in another encoding.
    let notes = b"# Notes of J\xfcrgen\nuses: tracker\nsettings: { account: ana }\n";
    fs::write(&file, notes).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    for (status, answer) in [
        save(&page, &server, json!({"account": "ben"}), &[]),
        post(&page, &server, "mine", json!({"do": "off"})),
        post(
            &page,
            &server,
            "save",
            json!({"connection": null, "agree": null}),
        ),
    ] {
        assert_eq!(status, 400, "{answer}");
        assert!(answer.to_string().contains("can't read"), "{answer}");
    }
    assert_eq!(fs::read(&file).unwrap(), notes);
}

/// Whether "Set it up" and "Save to the file" are offered.
fn offers(server: &Server) -> (Value, Value) {
    (
        look(server)["connections"][0]["set_up"].clone(),
        work(server)["can_share"].clone(),
    )
}

#[test]
fn set_up_is_for_what_is_needed_and_save_to_the_file_for_what_could_go_there() {
    let bench = Bench::simple();
    let forge = forge();
    let shared = format!(
        "uses: forgejo\ntitle: Work\nsettings: {{ server: \"{}\", from: acme/shop }}\n",
        forge.0
    );
    bench.write("flab/connections/work.yaml", &shared);
    bench.commit("flab");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    // The token can be left empty.
    assert_eq!(offers(&server), (Value::Null, json!(false)));
    let save = |settings: Value| {
        let wanted = json!({"uses": "forgejo", "settings": settings});
        let body = json!({"connection": wanted, "agree": null});
        assert_eq!(post(&page, &server, "save", body).0, 200);
    };
    save(json!({"token": ""}));
    assert_eq!(offers(&server), (Value::Null, json!(false)));
    save(json!({"token": "/nowhere"}));
    assert_eq!(offers(&server).1, false);
    save(json!({"labels": "bug"}));
    assert_eq!(offers(&server).1, true);
}

#[test]
fn a_name_in_another_case_is_another_connection_and_two_pages_do_not_overwrite_each_other() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    bench.write(
        "home/data/flab/connections/Work.yaml",
        "uses: tracker\ntitle: Own\nsettings: { account: ana, filter: x }\n",
    );
    let server = bench.serve();
    let all = connections(&server);
    assert_eq!(
        (&all[0]["name"], &all[1]["name"]),
        (&json!("Work"), &json!("work"))
    );
    assert_eq!(all[1]["lacks"], json!(["account"]));

    let [one, two] = [Page::open(&bench, &server), Page::open(&bench, &server)];
    let base = all[1]["base"].clone();
    let statuses: Vec<_> = std::thread::scope(|threads| {
        let saves = [(&one, "ana"), (&two, "ben")].map(|(page, who)| {
            let base = base.clone();
            threads.spawn(move || {
                let wanted = json!({"uses": "tracker", "settings": {"account": who}});
                let body = json!({"connection": wanted, "base": base, "agree": null});
                page.post("/api/connections/work/save", None, &body).0
            })
        });
        saves.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let mut statuses = statuses;
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 409]);
}

#[test]
fn flab_check_and_what_flab_keeps_elsewhere_say_nothing_of_yours() {
    let bench = Bench::simple();
    tracker(&bench, Some(SHARED));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let own = json!({"account": "ana-very-private"});
    assert_eq!(save(&page, &server, own, &[]).0, 200);
    ready(&server);
    let said = bench.flab(&["check", bench.path("flab").to_str().unwrap()]);
    assert!(!said.contains("ana-very-private"), "{said}");
    server.stop();
    // Only your own file, and what you allowed, both of which only you can read.
    let found = std::process::Command::new("grep")
        .args(["-rl", "ana-very-private"])
        .arg(bench.data())
        .output()
        .unwrap();
    let found = String::from_utf8(found.stdout).unwrap();
    for file in found.lines() {
        let file = file.strip_prefix(bench.data().to_str().unwrap()).unwrap();
        assert!(
            file.starts_with("/connections/") || file.starts_with("/approvals/"),
            "{found}"
        );
    }
}

/// What a person allowed in Flab at 42d504a, before there was a side of their own.
const ALLOWED_BEFORE: &str = r#"{
  "flab/ticket": {
    "content": "6cca76d977dafe6b4bc14ea8da5ed91ada636795508bea8e2ed0890487a172d2",
    "folder": "inside Flab",
    "shown": {
      "entry": "Flab adds the token from the file ~/token to its requests to https://forge.example, as \u201cauthorization: token \u2026\u201d. The connector doesn\u2019t see the token.\nIt talks to: https://forge.example.\nrun: \nseconds: 180\nmegabytes: 16\n",
      "files": {}
    },
    "at": "2026-12-25T04:57:24.970470255Z",
    "by": {
      "who": "person",
      "through": "page"
    }
  }
}"#;

#[test]
fn what_was_allowed_before_there_were_two_files_still_holds() {
    let bench = Bench::simple();
    bench.write(
        "flab/connections/work.yaml",
        "uses: forgejo\ntitle: Work\nsettings: { server: \"https://forge.example\", from: acme/shop, token: ~/token }\n",
    );
    bench.write(
        "home/data/flab/approvals/connections/work.json",
        ALLOWED_BEFORE,
    );
    let server = bench.serve();
    assert_eq!(question(&server), Value::Null);
}
