//! What Flab tells the desktop, with a stand-in for the service that shows notifications, on a
//! message bus of the test. Nothing here reaches the desktop of whoever runs the tests. See
//! `docs/decisions/0061-a-conversation.md#when-it-tells-you`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use zbus::message::Type;
use zbus::{Connection, Message, MessageStream, OwnedVariant};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};
use crate::sign_in::{browser, code_in_browser};

const SERVICE: &str = "org.freedesktop.Notifications";
const SERVICE_PATH: &str = "/org/freedesktop/Notifications";
const ALL: &[&str] = &["actions", "body", "body-markup"];

/// A message bus that can start no program, and ends with the test.
struct Bus {
    daemon: Child,
    address: String,
}

impl Bus {
    /// Nothing if it isn't installed. The checks on GitHub have it.
    fn start(bench: &Bench) -> Option<Self> {
        let socket = bench.path("bus");
        let address = format!("unix:path={}", socket.display());
        bench.write(
            "bus.conf",
            &format!(
                "<!DOCTYPE busconfig PUBLIC \"-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN\" \
                 \"http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd\">\n\
                 <busconfig><type>session</type><listen>{address}</listen>\
                 <auth>EXTERNAL</auth><policy context=\"default\">\
                 <allow send_destination=\"*\"/><allow receive_sender=\"*\"/><allow own=\"*\"/>\
                 </policy></busconfig>\n"
            ),
        );
        let daemon = Command::new("dbus-daemon")
            .arg(format!(
                "--config-file={}",
                bench.path("bus.conf").display()
            ))
            .args(["--nofork", "--nopidfile", "--nosyslog"])
            .stdin(Stdio::null())
            .spawn();
        let Ok(daemon) = daemon else {
            flab_fake_model::not_installed("dbus-daemon");
            return None;
        };
        let bus = Self { daemon, address };
        wait_until("the message bus", || socket.exists());
        Some(bus)
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        // The test's own child.
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// What the service was asked to show.
#[derive(Clone, Debug)]
struct Shown {
    number: u32,
    replaces: u32,
    app: String,
    icon: String,
    title: String,
    body: String,
    actions: Vec<String>,
    entry: String,
    is_quiet: bool,
    until: i32,
}

#[derive(Default)]
struct Heard {
    shown: Vec<Shown>,
    closed: Vec<u32>,
}

/// The stand-in for the program that shows notifications.
struct Desk {
    runtime: Runtime,
    bus: Connection,
    heard: Arc<Mutex<Heard>>,
}

impl Desk {
    /// It says that it can do this, and never answers the method `silent_at`.
    fn start(bus: &Bus, can: &'static [&str], silent_at: Option<&'static str>) -> Self {
        Self::stand_in(bus, can, silent_at, false)
    }

    /// With `late_second`, it floods its second `Notify` with signals and answers it only when
    /// nobody waits any more.
    fn stand_in(
        bus: &Bus,
        can: &'static [&str],
        silent_at: Option<&'static str>,
        late_second: bool,
    ) -> Self {
        let runtime = Runtime::new().unwrap();
        let heard = Arc::<Mutex<Heard>>::default();
        let bus = runtime.block_on(connect(&bus.address));
        let (own, hears) = (bus.clone(), heard.clone());
        runtime.block_on(async {
            let mut calls = MessageStream::from(&own);
            own.request_name(SERVICE).await.unwrap();
            tokio::spawn(async move {
                while let Some(Ok(call)) = calls.next().await {
                    let notify = call.header().member().is_some_and(|it| it == "Notify");
                    if late_second && notify && hears.lock().unwrap().shown.len() == 1 {
                        flood(&own).await;
                    }
                    answer(&own, &call, can, silent_at, &hears).await;
                }
            });
        });
        Self {
            runtime,
            bus,
            heard,
        }
    }

    fn shown(&self) -> Vec<Shown> {
        self.heard.lock().unwrap().shown.clone()
    }

    fn waits_for(&self, title: &str) -> Shown {
        let mut found = None;
        wait_until(title, || {
            found = self.shown().into_iter().find(|shown| shown.title == title);
            found.is_some()
        });
        found.unwrap()
    }

    fn waits_for_the_end_of(&self, number: u32) {
        wait_until("the notification to be closed", || {
            self.heard.lock().unwrap().closed.contains(&number)
        });
    }

    fn says<B: serde::Serialize + zbus::DynamicType>(&self, signal: &str, body: &B) {
        says(&self.runtime, &self.bus, signal, body);
    }
}

async fn connect(address: &str) -> Connection {
    let bus = zbus::connection::Builder::address(address);
    bus.build().await.unwrap()
}

fn says<B: serde::Serialize + zbus::DynamicType>(
    runtime: &Runtime,
    bus: &Connection,
    signal: &str,
    body: &B,
) {
    let said = bus.emit_signal(None::<&str>, SERVICE_PATH, SERVICE, signal, body);
    runtime.block_on(said).unwrap();
}

/// More signals than Flab keeps unread, and then longer than it waits for an answer. None of them
/// is about a notification of Flab.
async fn flood(bus: &Connection) {
    for _ in 0..1000 {
        let body = (999_u32, "default");
        bus.emit_signal(None::<&str>, SERVICE_PATH, SERVICE, "ActionInvoked", &body)
            .await
            .unwrap();
    }
    tokio::time::sleep(Duration::from_secs(7)).await;
}

type Notify = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, OwnedVariant>,
    i32,
);

async fn answer(
    bus: &Connection,
    call: &Message,
    can: &[&str],
    silent_at: Option<&str>,
    hears: &Mutex<Heard>,
) {
    if call.message_type() != Type::MethodCall {
        return;
    }
    let header = call.header();
    let member = header.member().unwrap().as_str();
    if Some(member) == silent_at {
        return;
    }
    let body = call.body();
    match member {
        "GetCapabilities" => bus.reply(&header, &can).await.unwrap(),
        "Notify" => {
            let (app, replaces, icon, title, body, actions, hints, until): Notify =
                body.deserialize().unwrap();
            let entry = hints["desktop-entry"].downcast_ref::<&str>().unwrap();
            let number = {
                let mut heard = hears.lock().unwrap();
                let next = u32::try_from(heard.shown.len()).unwrap() + 1;
                let number = if replaces == 0 { next } else { replaces };
                heard.shown.push(Shown {
                    number,
                    replaces,
                    app,
                    icon,
                    title,
                    body,
                    actions,
                    entry: entry.to_owned(),
                    is_quiet: hints.contains_key("suppress-sound"),
                    until,
                });
                number
            };
            bus.reply(&header, &number).await.unwrap();
        }
        "CloseNotification" => {
            let number: u32 = body.deserialize().unwrap();
            hears.lock().unwrap().closed.push(number);
            bus.reply(&header, &()).await.unwrap();
        }
        _ => {}
    }
}

/// `flab serve` as on a desktop with this message bus, with a stand-in for its window.
fn command(bench: &Bench, bus: &str) -> Command {
    let flab = Path::new(env!("CARGO_BIN_EXE_flab"));
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    for name in ["SSH_CONNECTION", "WSL_DISTRO_NAME", "WSL_INTEROP"] {
        command.env_remove(name);
    }
    command
        .env("DISPLAY", ":none")
        .env("DBUS_SESSION_BUS_ADDRESS", bus)
        .env("FLAB_APP", flab.with_file_name("examples").join("fake-app"));
    command
}

fn serve(bench: &Bench, bus: &Bus) -> Server {
    let server = bench.serve_as(command(bench, &bus.address));
    // What is there when it begins isn't told, so it has to have begun.
    sleep(Duration::from_secs(1));
    server
}

/// The engine asks first and answers then, in each of two conversations.
fn asking() -> Value {
    let turn = json!([
        {"request": {
            "toolCallId": "1", "name": "shell", "kind": "execute", "title": "Run hidden-title",
            "locations": [{"path": "/copy"}],
            "rawInput": {"command": "echo hidden-command", "cwd": "/copy"},
        }},
        {"say": "hidden-answer"},
    ]);
    json!([turn, turn])
}

fn answering() -> Value {
    json!([[{"say": "hidden-answer"}]])
}

fn start(server: &Server, product: &str) -> String {
    start_as(server, product, "first")
}

fn start_as(server: &Server, product: &str, key: &str) -> String {
    let place = json!({"type": "folder"});
    id(&server.post(
        "/api/conversations",
        &json!({"text": "hidden-words", "key": key, "product": product, "place": place}),
    ))
}

fn looks_at(page: &Page, conversations: &[&str]) -> (u16, Value) {
    let body = json!({"page": "p1", "conversations": conversations});
    page.post("/api/looking", None, &body)
}

#[test]
fn a_question_is_told_without_its_text_until_somebody_looks_or_flab_ends() {
    let bench = Bench::talking(&asking());
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let server = serve(&bench, &bus);
    let page = Page::open(&bench, &server);
    let own = start(&server, "shop");

    let shown = desk.waits_for("OpenCode asks you something");
    assert!(shown.body.starts_with("shop · begun "), "{shown:?}");
    assert!(!format!("{shown:?}").contains("hidden"), "{shown:?}");
    assert_eq!(
        (
            shown.app.as_str(),
            shown.icon.as_str(),
            shown.entry.as_str()
        ),
        ("Flab", "flab", "flab-app")
    );
    assert_eq!(shown.actions, ["default", "Open"]);
    // Never with a sound.
    assert_eq!((shown.replaces, shown.is_quiet, shown.until), (0, true, -1));

    // Another conversation is no reason to take it away.
    assert_eq!(looks_at(&page, &["another"]).0, 200);
    sleep(Duration::from_secs(2));
    assert!(desk.heard.lock().unwrap().closed.is_empty());
    assert_eq!(looks_at(&page, &[&own]).0, 200);
    desk.waits_for_the_end_of(shown.number);
    assert_eq!(desk.shown().len(), 1);

    start_as(&server, "shop", "second");
    wait_until("the other one", || desk.shown().len() == 2);
    let second = desk.shown()[1].number;
    server.stop();
    assert_eq!(desk.heard.lock().unwrap().closed, [shown.number, second]);
}

#[test]
fn what_somebody_looks_at_is_not_told() {
    let bench = Bench::talking(&json!([[Bench::wait_step(), {"say": "hidden-answer"}]]));
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let server = serve(&bench, &bus);
    let page = Page::open(&bench, &server);
    let own = start(&server, "shop");
    assert_eq!(looks_at(&page, &[&own]).0, 200);
    bench.let_go();
    wait_until("the answer", || {
        server.get(&format!("/api/conversations/{own}"))["state"] == "ready"
    });
    // Flab looks every 2 seconds.
    sleep(Duration::from_secs(5));
    assert!(desk.shown().is_empty(), "{:?}", desk.shown());
}

#[test]
fn only_the_page_itself_says_what_somebody_looks_at() {
    let bench = Bench::talking(&json!([]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let body = json!({"page": "p1", "conversations": ["c1"]});
    assert_eq!(page.post("/api/looking", None, &body).0, 200);
    for (status, answer) in [
        page.post("/api/looking", Some("flab/run-list"), &body),
        server.request("POST", "/api/looking", Some(&body)),
    ] {
        assert_eq!(status, 403, "{answer}");
    }
    let (status, answer) = looks_at(&page, &["../c1"]);
    assert_eq!(status, 400, "{answer}");
}

fn lines(bench: &Bench, name: &str) -> Vec<Value> {
    let text = fs::read_to_string(bench.path("home").join(name)).unwrap_or_default();
    let lines = text.lines().map(serde_json::from_str);
    lines.collect::<Result<_, _>>().unwrap()
}

#[test]
fn a_press_opens_the_conversation_once_and_only_the_service_can_say_it() {
    let bench = Bench::talking(&asking());
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let server = serve(&bench, &bus);
    let first = start(&server, "shop");
    let number = desk.waits_for("OpenCode asks you something").number;

    // Another program of the same bus, a number that isn't Flab's, and another action.
    let stranger = desk.runtime.block_on(connect(&bus.address));
    says(
        &desk.runtime,
        &stranger,
        "ActivationToken",
        &(number, "stranger"),
    );
    says(
        &desk.runtime,
        &stranger,
        "ActionInvoked",
        &(number, "default"),
    );
    desk.says("ActionInvoked", &(number + 7, "default"));
    desk.says("ActionInvoked", &(number, "other"));
    sleep(Duration::from_secs(2));
    assert!(lines(&bench, "started").is_empty());

    desk.says("ActivationToken", &(number, "from-the-desktop"));
    desk.says("ActionInvoked", &(number, "default"));
    desk.says("ActionInvoked", &(number, "default"));
    desk.waits_for_the_end_of(number);
    wait_until("the window", || !lines(&bench, "started").is_empty());
    sleep(Duration::from_secs(2));
    let started = lines(&bench, "started");
    assert_eq!(started.len(), 1, "{started:?}");
    assert_eq!(started[0]["token"], "from-the-desktop");
    let args = started[0]["args"].as_array().unwrap();
    for (name, value) in [
        ("--port", server.port()),
        ("--conversation", first.as_str()),
    ] {
        let at = args.iter().position(|arg| arg == name);
        let at = at.unwrap_or_else(|| panic!("{name}: {args:?}"));
        assert_eq!(args[at + 1], value);
    }
    assert!(lines(&bench, "asked").is_empty());

    // The app runs now, so it is asked.
    let second = start_as(&server, "shop", "second");
    wait_until("the other one", || desk.shown().len() == 2);
    desk.says("ActionInvoked", &(desk.shown()[1].number, "default"));
    wait_until("the question", || !lines(&bench, "asked").is_empty());
    let asked = json!([{"folder": null, "conversation": second, "token": null}]);
    assert_eq!(json!(lines(&bench, "asked")), asked);
    assert_eq!(lines(&bench, "started").len(), 1);
}

#[test]
fn without_a_window_a_press_opens_the_conversation_in_the_browser() {
    let bench = Bench::talking(&asking());
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let mut command = command(&bench, &bus.address);
    command.env("FLAB_APP", "");
    command.env("FLAB_BROWSER", browser(&bench, "browser", "exit 0"));
    let server = bench.serve_as(command);
    sleep(Duration::from_secs(1));
    let own = start(&server, "shop");
    let number = desk.waits_for("OpenCode asks you something").number;
    desk.says("ActionInvoked", &(number, "default"));
    let link = code_in_browser(&bench, &server);
    let (code, place) = link.split_once('/').unwrap();
    assert_eq!(code.len(), 64, "{link}");
    assert_eq!(place, format!("work/conversation/{own}"));
}

#[test]
fn a_call_that_fails_keeps_the_notifications_that_stand() {
    for is_pressed in [true, false] {
        let bench = Bench::talking(&asking());
        let Some(bus) = Bus::start(&bench) else {
            return;
        };
        let desk = Desk::stand_in(&bus, ALL, None, true);
        let server = serve(&bench, &bus);
        let first = start(&server, "shop");
        let number = desk.waits_for("OpenCode asks you something").number;
        start_as(&server, "shop", "second");
        // It is taken up only after the flood and the wait, so Flab has given up by then.
        wait_until("the late one", || desk.shown().len() == 2);

        if is_pressed {
            desk.says("ActionInvoked", &(number, "default"));
            desk.waits_for_the_end_of(number);
            wait_until("the window", || !lines(&bench, "started").is_empty());
            let args = lines(&bench, "started")[0]["args"].clone();
            assert!(args.as_array().unwrap().contains(&json!(first)), "{args}");
        } else {
            server.stop();
            assert_eq!(desk.heard.lock().unwrap().closed, [number]);
        }
    }
}

/// A product can't have such a name. Its name is escaped all the same, which `flab_core::telling`
/// tests with words that no product has.
#[test]
fn a_name_that_somebody_gave_is_never_markup() {
    let strange = "<i>Mine</i> & yours";
    for (can, below) in [
        (ALL, "&lt;i&gt;Mine&lt;/i&gt; &amp; yours"),
        // It shows what it gets, and hears no presses.
        (&["body"][..], strange),
    ] {
        let bench = Bench::talking(&json!([[Bench::wait_step(), {"say": "hidden-answer"}]]));
        let Some(bus) = Bus::start(&bench) else {
            return;
        };
        let desk = Desk::start(&bus, can, None);
        let server = serve(&bench, &bus);
        let page = Page::open(&bench, &server);
        let own = start(&server, "shop");
        let change = format!("/api/conversations/{own}/change");
        let (status, answer) = page.post(&change, None, &json!({"title": strange}));
        assert_eq!(status, 200, "{answer}");
        bench.let_go();
        let shown = desk.waits_for("OpenCode has answered");
        assert_eq!(shown.body, below);
        assert_eq!(shown.actions.is_empty(), can != ALL, "{shown:?}");
    }
}

#[test]
fn flab_goes_on_where_nobody_answers_about_notifications() {
    for silent_at in [None, Some("GetCapabilities"), Some("Notify")] {
        let bench = Bench::talking(&answering());
        let Some(bus) = Bus::start(&bench) else {
            return;
        };
        let desk = silent_at.map(|at| Desk::start(&bus, ALL, Some(at)));
        let server = serve(&bench, &bus);
        let own = start(&server, "shop");
        wait_until("the answer", || {
            server.get(&format!("/api/conversations/{own}"))["state"] == "ready"
        });
        // Also while a call to the service waits for its answer.
        let until = Instant::now() + Duration::from_secs(4);
        while Instant::now() < until {
            let before = Instant::now();
            server.get("/api/conversations");
            assert!(before.elapsed() < Duration::from_secs(3), "{silent_at:?}");
            sleep(Duration::from_millis(200));
        }
        let before = Instant::now();
        server.stop();
        assert!(before.elapsed() < Duration::from_secs(10), "{silent_at:?}");
        drop(desk);
    }
}

/// Over SSH the message bus isn't even looked for. And without a name of a bus, Flab doesn't take the
/// one in the folder of the session, where the test's own listens here.
#[test]
fn without_a_desktop_or_a_named_bus_nothing_is_told() {
    let bench = Bench::talking(&answering());
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let mut over_ssh = command(&bench, &bus.address);
    over_ssh.env("SSH_CONNECTION", "192.0.2.1 1 192.0.2.2 22");
    let mut unnamed = command(&bench, &bus.address);
    unnamed
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("XDG_RUNTIME_DIR", bench.path("."));
    for (number, command) in [over_ssh, unnamed].into_iter().enumerate() {
        let server = bench.serve_as(command);
        sleep(Duration::from_secs(1));
        start_as(&server, "shop", &number.to_string());
        sleep(Duration::from_secs(5));
        assert!(desk.shown().is_empty(), "{number}: {:?}", desk.shown());
        server.stop();
    }
}

#[test]
fn switched_off_it_takes_its_notifications_away() {
    let bench = Bench::talking(&asking());
    let Some(bus) = Bus::start(&bench) else {
        return;
    };
    let desk = Desk::start(&bus, ALL, None);
    let server = serve(&bench, &bus);
    start(&server, "shop");
    let number = desk.waits_for("OpenCode asks you something").number;
    bench.change_settings(|settings| settings["notifications"] = json!(false));
    desk.waits_for_the_end_of(number);

    // What stood before it was switched on again isn't told.
    bench.change_settings(|settings| settings["notifications"] = json!(true));
    sleep(Duration::from_secs(5));
    assert_eq!(desk.shown().len(), 1);
}
