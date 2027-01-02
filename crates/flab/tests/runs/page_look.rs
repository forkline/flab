//! An agent looks at the page that its person opened beside the conversation. The browser is a
//! stand-in, see `tests/fake_browser`; `ui/tests/core/page-look.spec.ts` has a real one. Each server here
//! is a thread of the test, which ends with it.

use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread::spawn;
use std::time::{Duration, Instant};

use flab_fake_model::{FakeModel, Reply};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::agents::{MODERN, call, request, start, text_of};
use crate::bench::{Bench, Server, id, wait_until};
use crate::opencode;

/// A server on this computer with these pages, and what it was asked for. A page that begins with
/// `to ` is a redirect, and `never answers` says nothing.
struct Site {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Site {
    fn new(pages: &[(&'static str, String)]) -> Self {
        let pages = pages.to_vec();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&asked);
        spawn(move || {
            let mut waiting = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 4096];
                let length = stream.read(&mut request).unwrap_or(0);
                let text = String::from_utf8_lossy(&request[..length]).into_owned();
                let path = text.split(' ').nth(1).unwrap_or_default().to_owned();
                let page = pages.iter().find(|(name, _)| *name == path);
                let page = page.map_or("", |(_, page)| page);
                heard.lock().unwrap().push(path);
                let (status, header) = match page.strip_prefix("to ") {
                    Some(to) => ("302 Found", format!("Location: {to}\r\n")),
                    None => ("200 OK", String::new()),
                };
                if page == "never answers" {
                    waiting.push(stream);
                    continue;
                }
                let length = page.len();
                let head = format!("HTTP/1.1 {status}\r\n{header}Content-Length: {length}\r\n\r\n");
                let _ = stream.write_all(format!("{head}{page}").as_bytes());
            }
        });
        Self { port, asked }
    }

    fn at(&self, path: &str) -> String {
        format!("http://localhost:{}{path}", self.port)
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn browser() -> String {
    let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
    let browser = flab.with_file_name("examples").join("fake-browser");
    assert!(
        browser.exists(),
        "build it with: cargo build -p flab --examples"
    );
    browser.to_str().unwrap().to_owned()
}

/// A conversation in the middle of its turn.
struct Talk {
    bench: Bench,
    server: Server,
    own: String,
    /// How its engine reaches Flab.
    mcp: Value,
}

impl Talk {
    /// What the engine does after this turn.
    fn new(browser: &str, then: &Value) -> Self {
        let bench = Bench::talking(&json!([]));
        bench.change_settings(|settings| {
            let first = json!([{"keep_server": bench.path("server.json")}, Bench::wait_step()]);
            let script = json!([first, then]);
            settings["engines"]["opencode"][2] = script.to_string().into();
            settings["idle_minutes"] = json!(null);
        });
        let server = bench.serve_in(&[], &[("FLAB_LOOK_BROWSER", browser)]);
        let new = json!({"text": "Go", "key": "a", "place": {"type": "empty"}});
        let own = id(&server.post("/api/conversations", &new));
        let kept = bench.path("server.json");
        let read = || serde_json::from_slice::<Value>(&fs::read(&kept).ok()?).ok();
        wait_until("the server", || read().is_some());
        let mcp = read().unwrap();
        Self {
            bench,
            server,
            own,
            mcp,
        }
    }

    fn opens(&self, address: &str) -> Value {
        opens(&self.bench, &self.server, &self.own, address)
    }

    fn look(&self, arguments: Value) -> Value {
        call(&self.bench, &self.mcp, "look_at_page", arguments)
    }

    /// Why there is no picture.
    fn refusal(&self, path: &str) -> String {
        let answer = self.look(json!({"path": path}));
        let result = &answer["result"];
        assert_eq!(result["isError"], true, "{answer}");
        assert_eq!(result["content"].as_array().unwrap().len(), 1, "{answer}");
        text_of(&answer).to_owned()
    }

    fn pictures(&self) -> Vec<String> {
        let folder = self.bench.talk_dir(&self.own).join("looks");
        let names = fs::read_dir(folder).unwrap().flatten();
        let names = names.map(|one| one.file_name().into_string().unwrap());
        names.filter(|name| name != "opened.json").collect()
    }
}

/// As Flab's own page does, when the person opens an address beside the conversation.
fn opens(bench: &Bench, server: &Server, conversation: &str, address: &str) -> Value {
    let (_, signed) = server.sign_in(&bench.code());
    let key = format!("Bearer {}", signed["key"].as_str().unwrap());
    let host = format!("localhost:{}", server.port());
    let origin = format!("http://{host}");
    let headers = [
        ("Host", host.as_str()),
        ("Origin", &origin),
        ("Authorization", &key),
    ];
    let body = json!({"address": address, "conversation": conversation});
    let (status, answer) = server.send("POST", "/api/local-pages", &headers, Some(&body));
    assert_eq!(status, 200, "{answer}");
    answer
}

#[test]
fn an_agent_sees_what_the_person_opened_and_the_person_sees_that_it_looked() {
    let shown =
        json!([{"flab_shown": ["look_at_page", {"path": "/cart"}]}, {"say": "It is right."}]);
    let talk = Talk::new(&browser(), &shown);
    let site = Site::new(&[
        ("/", "hello".to_owned()),
        (
            "/cart?items=2",
            "error no <price>\nerror no <price>\n5000 high".to_owned(),
        ),
    ]);

    // Nothing was opened yet.
    let why = talk.refusal("/");
    assert!(why.contains("write its whole address"), "{why}");
    assert!(site.asked().is_empty());

    talk.opens(&site.at("/?key=secret#top"));
    let answer = talk.look(json!({}));
    let text = text_of(&answer);
    let expected = format!("1280 by 800 pixels, of {}\n", site.at("/"));
    assert!(text.contains(&expected), "{text}");
    assert!(text.contains("console has no errors"), "{text}");
    let picture = &answer["result"]["content"][1];
    assert_eq!(picture["type"], "image", "{text}");
    assert_eq!(picture["mimeType"], "image/png");
    let at = text.rsplit_once(" in ").unwrap().1;
    assert!(fs::read(at).unwrap().starts_with(b"\x89PNG"), "{at}");
    // What signs in isn't kept, and the agent doesn't get it.
    let kept = talk.bench.talk_dir(&talk.own).join("looks/opened.json");
    assert!(!fs::read_to_string(kept).unwrap().contains("secret"));

    let phone = talk.look(json!({"path": "/cart?items=2", "size": "phone", "whole": true}));
    let text = text_of(&phone);
    let expected = format!(", 390 by 2000 pixels, of {}\n", site.at("/cart?items=2"));
    assert!(text.contains(&expected), "{text}");
    assert!(text.contains("5000 pixels high"), "{text}");
    assert!(text.contains("`from` 2000"), "{text}");
    assert_eq!(text.matches("no <price>").count(), 1, "{text}");
    let last = json!({"path": site.at("/cart?items=2"), "whole": true, "from": 4000});
    let last = talk.look(last);
    let text = text_of(&last);
    assert!(text.contains(", 1280 by 1000 pixels, of "), "{text}");
    assert!(!text.contains("For more of it"), "{text}");
    let past = talk.look(json!({"path": "/cart?items=2", "whole": true, "from": 5000}));
    assert!(text_of(&past).contains("only 5000 pixels high"), "{past}");
    assert_eq!(talk.pictures().len(), 3);

    // In the conversation, the step has the picture.
    talk.bench.let_go();
    let said = format!("/api/conversations/{}/messages", talk.own);
    talk.server
        .post(&said, &json!({"text": "And now?", "key": "b"}));
    let entries = format!("/api/conversations/{}/entries", talk.own);
    let find = || {
        let all = talk.server.get(&entries);
        let mut all = all["entries"].as_array().unwrap().iter();
        let tool =
            all.rfind(|one| one["operation"] == "look_at_page" && one["state"] == "completed");
        tool.cloned()
    };
    wait_until("the step", || find().is_some());
    let step = find().unwrap();
    assert_eq!(step["operation"], "look_at_page", "{step:#}");
    assert_eq!(step["about"], "/cart", "{step:#}");
    assert_eq!(step["picture"]["width"], 1280, "{step:#}");
    assert_eq!(step["picture"]["name"], site.at("/cart"), "{step:#}");
    let picture = step["picture"]["id"].as_str().unwrap();
    let picture = format!("/api/conversations/{}/pictures/{picture}", talk.own);
    let key = format!("Bearer {}", talk.server.token);
    let headers = [
        ("Host", talk.server.address.as_str()),
        ("Authorization", &key),
    ];
    let answer = talk.server.ask("GET", &picture, &headers, None);
    assert_eq!(answer.status, 200);
    assert!(answer.body.contains("PNG") && answer.body.contains("IHDR"));
    // The record of the engine doesn't grow by each picture.
    let record = talk.bench.talk_dir(&talk.own).join("events.jsonl");
    assert!(!fs::read_to_string(record).unwrap().contains("iVBOR"));
}

#[test]
fn a_page_that_leads_elsewhere_gives_no_picture() {
    let talk = Talk::new(&browser(), &json!([]));
    let other = Site::new(&[("/", "another".to_owned())]);
    let flab = format!("http://localhost:{}/api/conversations", talk.server.port());
    let site = Site::new(&[
        ("/", "hello".to_owned()),
        ("/to-flab", format!("to {flab}")),
        (
            "/to-flab-by-number",
            format!("to {}", flab.replace("localhost", "127.0.0.1")),
        ),
        ("/to-another", format!("to {}", other.at("/"))),
        ("/script", format!("goes to {}", other.at("/"))),
        ("/far", "to https://example.com/".to_owned()),
        ("/near", "to /arrived".to_owned()),
    ]);
    // Flab itself can't be opened, so it can't be looked at either.
    let own = format!("http://localhost:{}/", talk.server.port());
    assert_eq!(talk.opens(&own)["refused"], "flab");
    let why = talk.refusal(&own);
    assert!(why.contains("opened no page"), "{why}");

    talk.opens(&site.at("/"));
    for path in [
        "/to-flab",
        "/to-flab-by-number",
        "/to-another",
        "/script",
        "/far",
    ] {
        let why = talk.refusal(path);
        assert!(why.contains("wants to go to"), "{path}: {why}");
    }
    // Also not by its address, whoever's it is.
    for address in [
        own.as_str(),
        &other.at("/"),
        "https://example.com/",
        "file:///etc/hostname",
    ] {
        let why = talk.refusal(address);
        assert!(!why.contains("Picture"), "{address}: {why}");
    }
    assert!(other.asked().is_empty());
    assert!(
        !talk
            .bench
            .talk_dir(&talk.own)
            .join("looks")
            .join("a")
            .exists()
    );
    assert!(talk.pictures().is_empty());

    // What looks like another host is a path of the same server.
    for (path, at) in [("/near", "/arrived"), ("//example.com/", "//example.com/")] {
        let near = talk.look(json!({"path": path}));
        assert!(text_of(&near).contains(&site.at(at)), "{near}");
    }
}

#[test]
fn a_word_that_signs_in_and_that_the_server_added_is_not_told() {
    let talk = Talk::new(&browser(), &json!([]));
    let site = Site::new(&[
        ("/", "hello".to_owned()),
        ("/in?a=1", "to /welcome?token=secret".to_owned()),
        (
            "/welcome?token=secret",
            "error no price at http://localhost/welcome?token=secret:3:14".to_owned(),
        ),
    ]);
    talk.opens(&site.at("/"));
    let seen = talk.look(json!({"path": "/in?a=1"}));
    let text = text_of(&seen);
    let expected = format!(", of {}\n", site.at("/welcome"));
    assert!(text.contains(&expected), "{text}");
    assert!(text.contains("localhost/welcome:3:14"), "{text}");
    assert!(!text.contains("secret"), "{text}");
    // It was there with it.
    assert!(site.asked().contains(&"/welcome?token=secret".to_owned()));
}

#[test]
fn a_look_does_not_wait_for_another_one_without_an_end() {
    let talk = Talk::new(&browser(), &json!([]));
    let site = Site::new(&[
        ("/", "hello".to_owned()),
        ("/slow", "never loads".to_owned()),
    ]);
    talk.opens(&site.at("/"));
    let look = |id: u64| {
        let arguments = json!({"name": "look_at_page", "arguments": {"path": "/slow"}});
        let mut look = request("tools/call", arguments, MODERN);
        look["id"] = json!(id);
        look
    };
    let mut process = start(&talk.bench, &talk.mcp);
    let mut stdin = process.stdin.take().unwrap();
    let began = Instant::now();
    writeln!(stdin, "{}\n{}", look(1), look(2)).unwrap();
    let lines = BufReader::new(process.stdout.take().unwrap()).lines();
    let answers = lines
        .take(2)
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap());
    let answers: Vec<Value> = answers.collect();
    assert!(began.elapsed() < Duration::from_secs(30));
    drop(stdin);
    assert!(process.wait().unwrap().success());
    let waited = |answer: &&Value| text_of(answer).contains("another look is still running");
    let pictures = |answer: &&Value| answer["result"]["content"][1]["type"] == "image";
    assert_eq!(answers.iter().filter(waited).count(), 1, "{answers:?}");
    assert_eq!(answers.iter().filter(pictures).count(), 1, "{answers:?}");
}

#[test]
fn a_page_that_never_finishes_ends() {
    let talk = Talk::new(&browser(), &json!([]));
    let site = Site::new(&[
        ("/", "hello".to_owned()),
        ("/slow", "never loads".to_owned()),
        ("/silent", "never answers".to_owned()),
    ]);
    talk.opens(&site.at("/"));
    let began = Instant::now();
    let slow = talk.look(json!({"path": "/slow"}));
    assert!(text_of(&slow).contains("still loading"), "{slow}");
    assert_eq!(slow["result"]["content"][1]["type"], "image");
    let why = talk.refusal("/silent");
    assert!(why.contains("gave no page within 10 seconds"), "{why}");
    // Each is over before an engine stops waiting.
    assert!(began.elapsed() < Duration::from_secs(50));
}

#[test]
fn without_a_browser_the_agent_hears_what_to_do() {
    let talk = Talk::new("", &json!([]));
    let site = Site::new(&[("/", "hello".to_owned())]);
    talk.opens(&site.at("/"));
    // Flab itself has looked whether the page lets itself be shown.
    let before = site.asked();
    let why = talk.refusal("/");
    assert!(why.contains("there is no browser"), "{why}");
    assert!(why.contains("tell the person"), "{why}");
    assert_eq!(site.asked(), before);
}

#[test]
fn opencode_gives_the_model_the_picture() {
    let _turn = opencode::turn();
    let bench = Bench::simple();
    if !opencode::is_installed(&bench) {
        return;
    }
    let script = [
        Reply::Text("Open it.".into()),
        opencode::flab("look_at_page({path: '/cart'})"),
        Reply::Text("It is right.".into()),
    ];
    let runtime = Runtime::new().unwrap();
    let model = runtime.block_on(FakeModel::start(script)).unwrap();
    bench.write(
        "home/config/opencode/opencode.json",
        &model.opencode_config().to_string(),
    );
    bench.commit("flab");
    bench.settings(&json!({"flab_repository": bench.path("flab")}));
    let server = bench.serve_in(&[], &[("FLAB_LOOK_BROWSER", &browser())]);
    let new = json!({
        "text": "Make a cart", "key": "a", "engine": "opencode", "model": "mock/m",
        "place": {"type": "empty"},
    });
    let own = id(&server.post("/api/conversations", &new));
    let conversation = format!("/api/conversations/{own}");
    let ready = || server.get(&conversation)["state"] == "ready";
    wait_until("the first answer", ready);
    let site = Site::new(&[("/cart", "hello".to_owned())]);
    opens(&bench, &server, &own, &site.at("/"));
    let next = json!({"text": "Is it right?", "key": "b"});
    server.post(&format!("{conversation}/messages"), &next);
    wait_until("the look", || model.requests().len() >= 3 && ready());
    let requests = serde_json::to_string(model.requests().last().unwrap()).unwrap();
    assert!(requests.contains("1280 by 800 pixels"), "{requests}");
    assert!(requests.contains("iVBOR"), "the model got no picture");
    let record = fs::read_to_string(bench.talk_dir(&own).join("events.jsonl")).unwrap();
    assert!(!record.contains("iVBOR"), "the record has the picture");
    // Although OpenCode calls it from a script, the step says what it was.
    let entries = server.get(&format!("{conversation}/entries"));
    let mut steps = entries["entries"].as_array().unwrap().iter();
    let step = steps.find(|one| one["type"] == "tool").unwrap();
    assert_eq!(step["operation"], "look_at_page", "{step:#}");
    assert_eq!(step["picture"]["name"], site.at("/cart"), "{step:#}");
}
