//! `flab open`, and how a page gets its key.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv6Addr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::process::{ChildStdout, Command};
use std::time::{Duration, Instant};

use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

use crate::bench::{Bench, Server, text, wait_until};

/// Written a second time on purpose, as the page also makes it by itself.
fn sign(secret: &str, words: &[&str]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(words.join("\n").as_bytes());
    let bytes = mac.finalize().into_bytes();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Asks on Flab's page whether this is Flab.
fn ask(server: &Server, question: &Value) -> (u16, Value) {
    let host = format!("localhost:{}", server.port());
    let origin = format!("http://{host}");
    let headers = [("Host", host.as_str()), ("Origin", &origin)];
    server.send("POST", "/api/here", &headers, Some(question))
}

fn question(secret: &str, port: &str, number: &str) -> Value {
    json!({"number": number, "asks": sign(secret, &["is Flab here?", port, number])})
}

/// The pass of a page for this `flab serve`, once Flab has proved that it knows the secret.
pub fn pass(server: &Server, secret: &str) -> String {
    let (number, port) = ("5a".repeat(32), server.port());
    let (status, proof) = ask(server, &question(secret, port, &number));
    assert_eq!(status, 200, "{proof}");
    let start = proof["start"].as_str().unwrap();
    let expected = sign(secret, &["Flab is here", port, &number, start]);
    assert_eq!(proof["answer"], expected.as_str());
    sign(secret, &["pass of a Flab page", port, start])
}

fn runs(server: &Server, bearer: &str) -> u16 {
    let host = format!("localhost:{}", server.port());
    let bearer = format!("Bearer {bearer}");
    let headers = [("Host", host.as_str()), ("Authorization", &bearer)];
    server.send("GET", "/api/runs", &headers, None).0
}

fn new_key(bench: &Bench, server: &Server) -> String {
    let (status, key) = server.sign_in(&bench.code());
    assert_eq!(status, 200, "{key}");
    key["key"].as_str().unwrap().to_owned()
}

#[test]
fn flab_proves_that_it_knows_the_key_and_the_page_never_sends_it() {
    let bench = Bench::simple();
    let server = bench.serve();
    let key = new_key(&bench, &server);
    let first = pass(&server, &key);
    assert_eq!(runs(&server, &first), 200);

    // It counts until this `flab serve` ends. The key goes on, so nobody is signed out.
    server.stop();
    let server = bench.serve();
    let second = pass(&server, &key);
    assert_eq!((runs(&server, &first), runs(&server, &second)), (401, 200));

    // It ends with its key.
    let index = rusqlite::Connection::open(bench.data().join("flab.db")).unwrap();
    index
        .execute("UPDATE page_key SET expires = 0", [])
        .unwrap();
    assert_eq!(runs(&server, &second), 401);
    let (status, answer) = ask(&server, &question(&key, server.port(), &"5a".repeat(32)));
    assert_eq!((status, answer), (401, json!({"known": false})));

    // A page that has only the code of a link can ask as well, and that doesn't use the link.
    let code = bench.code();
    let useless = pass(&server, &code);
    assert_eq!(runs(&server, &useless), 401);
    assert_eq!(server.sign_in(&code).0, 200);
}

#[test]
fn a_stranger_gets_no_answer_that_a_page_would_believe() {
    let bench = Bench::simple();
    // `flab open` wants to know which one if there are two.
    let server = &bench.serve();
    let key = new_key(&bench, server);
    let other = &bench.serve();
    let number = "0f".repeat(32);

    // The page is on the port that the stranger took, and Flab is on another one.
    let heard = question(&key, server.port(), &number);
    let nothing = (401, json!({"known": false}));
    assert_eq!(ask(other, &heard), nothing);
    assert_eq!(ask(server, &heard).0, 200);

    // An answer from before is for another number, so it isn't the one that the page waits for.
    let answer =
        |number: &str| ask(server, &question(&key, server.port(), number)).1["answer"].clone();
    assert_ne!(answer(&number), answer(&"1f".repeat(32)));

    // Without the key, there is nothing to ask: not with a number of one's own, a guess, or what
    // somebody can have heard before.
    let asks = heard["asks"].as_str().unwrap();
    let port = server.port();
    for wrong in [
        json!({"number": "1f".repeat(32), "asks": asks}),
        json!({"number": number, "asks": ""}),
        json!({"number": number, "asks": key}),
        json!({"number": number, "asks": &asks[1..]}),
        question(&"0".repeat(64), port, &number),
        question(&server.token, port, &number),
        question(&pass(server, &key), port, &number),
    ] {
        assert_eq!(ask(server, &wrong), nothing, "{wrong}");
    }
    for number in ["", "0f", &"0f\n".repeat(32)[..64], &"é".repeat(32)] {
        assert_eq!(
            ask(server, &question(&key, port, number)).0,
            400,
            "{number}"
        );
    }

    // Only Flab's own page can ask.
    let host = format!("localhost:{port}");
    let tool = format!("http://0b1c.localhost:{port}");
    for origin in ["http://evil.example", "null", "http://localhost:1", &tool] {
        let headers = [("Host", host.as_str()), ("Origin", origin)];
        let refused = server.send("POST", "/api/here", &headers, Some(&heard));
        assert_eq!(refused.0, 403, "{origin}");
    }
    let refused = server.send("POST", "/api/here", &[("Host", &host)], Some(&heard));
    assert_eq!(refused.0, 403);
}

/// A browser sends a request again if the connection was used before and breaks without an answer.
#[test]
fn a_connection_to_the_page_or_the_api_is_for_one_request() {
    let bench = Bench::simple();
    let server = bench.serve();
    for path in ["/", "/tools.json", "/api/runs", "/recovery", "/nothing.js"] {
        let mut stream = TcpStream::connect(&server.address).unwrap();
        let wait = Some(Duration::from_secs(10));
        stream.set_read_timeout(wait).unwrap();
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: localhost:{}\r\n\r\n",
            server.port()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        // It ends only when the connection does.
        stream.read_to_string(&mut answer).unwrap();
        let (head, _) = answer.split_once("\r\n\r\n").unwrap();
        assert!(
            head.to_lowercase().contains("connection: close"),
            "{path}: {head}"
        );
    }
}

#[test]
fn a_link_signs_in_one_page() {
    let bench = Bench::simple();
    // The link can come from any process, and any server of this data folder takes it.
    let server = bench.serve();
    let link = bench.flab_json(&["open", "--no-browser"]);
    let url = link["url"].as_str().unwrap();
    let start = format!("http://localhost:{}/#sign-in=", server.port());
    let code = url.strip_prefix(&start).unwrap();
    assert_eq!(code.len(), 64);

    let (status, key) = server.sign_in(code);
    assert_eq!(status, 200, "{key}");
    assert!(key["expires"].is_string());
    let key = key["key"].as_str().unwrap().to_owned();
    assert!(key != code && key != server.token);
    assert_eq!(runs(&server, &key), 200);
    assert_eq!(runs(&server, code), 401);

    // A restart doesn't sign anyone out.
    server.stop();
    let server = bench.serve();
    assert_eq!(runs(&server, &key), 200);

    // Used again: maybe one of the two stole it, so the key stops working too.
    let (status, refusal) = server.sign_in(code);
    assert_eq!(status, 401);
    let reason = refusal["error"].as_str().unwrap();
    assert!(
        reason.contains("used before") && reason.contains("flab open"),
        "{reason}"
    );
    assert_eq!(runs(&server, &key), 401);
    assert_eq!(server.sign_in(code).0, 401);
}

#[test]
fn a_code_is_used_once_even_at_the_same_time() {
    let bench = Bench::simple();
    let servers = [bench.serve(), bench.serve()];
    let port = format!("--port={}", servers[0].port());
    let link = bench.flab_json(&["open", "--no-browser", &port]);
    let (_, code) = link["url"]
        .as_str()
        .unwrap()
        .split_once("#sign-in=")
        .unwrap();
    let results: Vec<_> = std::thread::scope(|scope| {
        let asking = [0, 1, 0, 1].map(|server| {
            let server = &servers[server];
            scope.spawn(move || server.sign_in(code).0)
        });
        asking.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let count = |wanted| results.iter().filter(|status| **status == wanted).count();
    assert_eq!((count(200), count(401)), (1, 3), "{results:?}");
}

#[test]
fn only_the_page_can_sign_in() {
    let bench = Bench::simple();
    let server = bench.serve();
    let code = bench.code();
    let port = server.port();
    let host = format!("localhost:{port}");
    let own = format!("http://{host}");
    let body = json!({"code": code});
    let status =
        |headers: &[(&str, &str)]| server.send("POST", "/api/sign-in", headers, Some(&body)).0;
    let by_number = format!("http://{}", server.address);
    let tool = format!("http://0b1c.localhost:{port}");
    for origin in [
        "http://evil.example",
        // A tool, or any other page in a sandbox.
        "null",
        "",
        "http://localhost",
        "http://localhost:1",
        &format!("https://{host}"),
        &by_number,
        &tool,
    ] {
        assert_eq!(
            status(&[("Host", &host), ("Origin", origin)]),
            403,
            "{origin}"
        );
    }
    assert_eq!(status(&[("Host", &host)]), 403);
    assert_eq!(status(&[("Host", "evil.example"), ("Origin", &own)]), 403);
    for wrong in ["", "0", &code[1..], &"0".repeat(64)] {
        let (status, refusal) = server.sign_in(wrong);
        assert_eq!(status, 401, "{wrong}");
        assert!(
            refusal["error"].as_str().unwrap().contains("expired"),
            "{refusal}"
        );
    }
    let headers = [("Host", host.as_str()), ("Origin", own.as_str())];
    let bad = server.send("POST", "/api/sign-in", &headers, Some(&json!({})));
    assert_eq!(bad.0, 400);

    // None of that used the link, and the key is no use to another web page.
    let (_, key) = server.sign_in(&code);
    let key = format!("Bearer {}", key["key"].as_str().unwrap());
    let runs = |origin| {
        let headers = [
            ("Host", host.as_str()),
            ("Authorization", &key),
            ("Origin", origin),
        ];
        server.send("GET", "/api/runs", &headers, None).0
    };
    assert_eq!(runs(&own), 200);
    for origin in ["http://evil.example", "null", "http://localhost:1", &tool] {
        assert_eq!(runs(origin), 403, "{origin}");
    }
}

#[test]
fn the_browser_gets_a_private_file_and_flab_does_not_wait_for_it() {
    let bench = Bench::simple();
    let server = bench.serve();
    let seen = bench.path("seen");
    // It ends by itself.
    let script = format!(
        "#!/bin/sh\necho \"$@\" > {0}.new\nmv {0}.new {0}\nsleep 3\n",
        seen.display()
    );
    bench.write("browser", &script);
    fs::set_permissions(bench.path("browser"), PermissionsExt::from_mode(0o755)).unwrap();

    let start = Instant::now();
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command
        .arg("open")
        .env("FLAB_BROWSER", bench.path("browser"));
    let output = command.output().unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(start.elapsed() < Duration::from_secs(2), "it waited");

    let printed = text(&output.stdout);
    let link = printed.lines().last().unwrap();
    let (_, code) = link.split_once("#sign-in=").unwrap();
    wait_until("the browser", || seen.exists());
    let argument = fs::read_to_string(&seen).unwrap();
    // Other users can see the arguments of a program.
    assert!(!argument.contains(code), "{argument}");
    let page = argument.trim();
    assert!(
        page.starts_with(bench.data().to_str().unwrap()) && page.ends_with(".html"),
        "{page}"
    );
    assert!(
        fs::read_to_string(page)
            .unwrap()
            .contains(&format!("url={link}\""))
    );
    assert_eq!(
        fs::metadata(page).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(server.sign_in(code).0, 200);
}

#[test]
fn without_a_browser_there_is_still_a_link() {
    let bench = Bench::simple();
    let refusal = bench.refusal(&["open"]);
    assert!(refusal.contains("Run `flab`"), "{refusal}");
    let server = bench.serve();
    // The tests name a browser that doesn't exist.
    let output = bench.try_flab(&["open"]);
    assert!(output.status.success());
    assert!(text(&output.stderr).contains("Couldn't start a browser"));
    assert!(text(&output.stdout).contains("#sign-in="));

    let second = bench.serve();
    let refusal = bench.refusal(&["open"]);
    assert!(refusal.contains("--port"), "{refusal}");
    second.stop();
    bench.flab(&["open", "--no-browser"]);
    server.stop();
    assert_eq!(
        fs::read_dir(bench.data().join("serving")).unwrap().count(),
        0
    );
    // One that could not clean up.
    fs::write(bench.data().join("serving/old"), "7373").unwrap();
    assert!(bench.refusal(&["open"]).contains("isn't running"));
}

#[test]
fn nobody_else_can_answer_for_localhost() {
    let bench = Bench::simple();
    let server = bench.serve();
    let port = server.port().parse().unwrap();
    // A computer without IPv6 has only one address, and nothing to protect.
    let Ok(free) = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)) else {
        return;
    };
    assert!(TcpStream::connect((Ipv6Addr::LOCALHOST, port)).is_ok());
    assert!(TcpListener::bind((Ipv6Addr::LOCALHOST, port)).is_err());

    let taken = format!("--port={}", free.local_addr().unwrap().port());
    let refusal = bench.refusal(&["serve", "--until-stdin-closes", &taken]);
    assert!(refusal.contains("can't use port"), "{refusal}");
}

/// A program that takes the place of a browser. It keeps what it was given and ends like `ending`.
fn browser(bench: &Bench, name: &str, ending: &str) -> String {
    let seen = bench.path("seen");
    let script = format!(
        "#!/bin/sh\necho \"$@\" > {0}.new\nmv {0}.new {0}\n{ending}\n",
        seen.display()
    );
    bench.write(name, &script);
    fs::set_permissions(bench.path(name), PermissionsExt::from_mode(0o755)).unwrap();
    bench.path(name).to_str().unwrap().to_owned()
}

/// The code of the link in the file that the browser got.
fn code_in_browser(bench: &Bench, server: &Server) -> String {
    wait_until("the browser", || bench.path("seen").exists());
    let page = fs::read_to_string(bench.path("seen")).unwrap();
    let page = fs::read_to_string(page.trim()).unwrap();
    let start = format!("url=http://localhost:{}/#sign-in=", server.port());
    let (_, rest) = page.split_once(&start).unwrap_or_else(|| panic!("{page}"));
    rest.split_once('"').unwrap().0.to_owned()
}

/// `flab` without a command, on a free port.
fn alone(bench: &Bench) -> Command {
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command.args(["--port=0", "--until-stdin-closes"]);
    command
}

/// What it prints until all of these were said.
fn read_until(stdout: &mut BufReader<ChildStdout>, all: &[&str]) -> String {
    let mut said = String::new();
    while !all.iter().all(|part| said.contains(part)) {
        let read = stdout.read_line(&mut said).unwrap();
        assert_ne!(read, 0, "it ended after {said:?}");
    }
    said
}

/// As on a computer without a screen. A browser that is tried all the same is this one, never a real
/// one.
fn without_desktop(bench: &Bench, command: &mut Command) {
    browser(bench, "bin/xdg-open", "exit 0");
    let path = std::env::var_os("PATH").unwrap();
    let path = std::env::split_paths(&path);
    let path = std::env::join_paths([bench.path("bin")].into_iter().chain(path)).unwrap();
    command.env("PATH", path);
    for name in [
        "FLAB_BROWSER",
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "WSL_DISTRO_NAME",
        "WSL_INTEROP",
        "SSH_CONNECTION",
    ] {
        command.env_remove(name);
    }
}

#[test]
fn flab_alone_serves_and_opens_the_browser_signed_in() {
    let bench = Bench::simple();
    let mut command = alone(&bench);
    command.env("FLAB_BROWSER", browser(&bench, "browser", "exit 0"));
    let (server, mut stdout) = Server::alone(&bench, command);
    let said = read_until(
        &mut stdout,
        &["Ctrl+C here stops Flab. Runs go on without it."],
    );
    assert!(said.contains("run `flab` in another terminal"), "{said}");
    // What programs and a broken page need is for `flab serve`.
    for part in ["#sign-in=", "token", "recovery"] {
        assert!(!said.contains(part), "{said}");
    }
    assert_eq!(server.sign_in(&code_in_browser(&bench, &server)).0, 200);
    server.stop();
}

#[test]
fn flab_again_opens_the_one_that_runs() {
    let bench = Bench::simple();
    let server = bench.serve();
    let port = server.port();
    let browser = browser(&bench, "browser", "exit 0");
    let flab = |args: &[&str]| {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        command.args(args).env("FLAB_BROWSER", &browser);
        command.output().unwrap()
    };
    let already = format!("Flab is already running at http://localhost:{port}.");
    let chosen = format!("--port={port}");
    for args in [&[][..], &[chosen.as_str()]] {
        let output = flab(args);
        assert!(output.status.success(), "{}", text(&output.stderr));
        assert_eq!(
            text(&output.stdout),
            format!("{already} Opening it in your browser.\n")
        );
        assert_eq!(server.sign_in(&code_in_browser(&bench, &server)).0, 200);
        fs::remove_file(bench.path("seen")).unwrap();
    }

    let printed = text(&flab(&["--no-browser"]).stdout);
    assert!(printed.starts_with(&already), "{printed}");
    assert!(printed.contains("#sign-in="), "{printed}");
    assert!(!bench.path("seen").exists());

    let other = flab(&["--port=1"]);
    assert!(!other.status.success());
    let refusal = text(&other.stderr);
    assert!(
        refusal.contains(&format!("running on: {port}")),
        "{refusal}"
    );

    // With two, it has to be told which.
    let second = bench.serve();
    let refusal = text(&flab(&[]).stderr);
    assert!(refusal.contains("--port"), "{refusal}");
    second.stop();
    server.stop();
}

#[test]
fn a_browser_that_does_not_open_leaves_flab_serving_and_a_link() {
    let bench = Bench::simple();
    let fails = browser(&bench, "fails", "exit 3");
    // One that can't be started, and one that starts and finds nothing to open with.
    for name in [bench.path("no-browser").to_str().unwrap(), &fails] {
        let mut command = alone(&bench);
        command.env("FLAB_BROWSER", name);
        let (server, mut stdout) = Server::alone(&bench, command);
        let said = read_until(&mut stdout, &["Ctrl+C", "#sign-in=", "`flab open`"]);
        let (_, code) = said.split_once("#sign-in=").unwrap();
        let code = code.lines().next().unwrap();
        assert_eq!(server.sign_in(code).0, 200);
        server.stop();
    }
}

#[test]
fn without_a_desktop_flab_prints_the_link_and_how_to_reach_it() {
    let bench = Bench::simple();
    for over_ssh in [false, true] {
        let mut command = alone(&bench);
        without_desktop(&bench, &mut command);
        if over_ssh {
            command.env("SSH_CONNECTION", "192.0.2.1 50000 192.0.2.2 22");
        }
        let (server, mut stdout) = Server::alone(&bench, command);
        let port = server.port();
        let forward = format!("ssh -L {port}:localhost:{port} <host>");
        let mut open = bench.command(env!("CARGO_BIN_EXE_flab"));
        without_desktop(&bench, open.arg("open"));
        if over_ssh {
            open.env("SSH_CONNECTION", "192.0.2.1 50000 192.0.2.2 22");
        }
        let started = read_until(&mut stdout, &["Ctrl+C"]);
        for said in [started, text(&open.output().unwrap().stdout)] {
            for part in ["#sign-in=", "once, within 2 minutes", "`flab open`"] {
                assert!(said.contains(part), "{part} is not in {said}");
            }
            assert_eq!(said.contains(&forward), over_ssh, "{said}");
        }
        server.stop();
    }
    assert!(!bench.path("seen").exists(), "it tried a browser");

    // With a screen it is tried.
    let server = bench.serve();
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    without_desktop(&bench, &mut command);
    command.arg("open").env("WAYLAND_DISPLAY", "wayland-0");
    assert!(command.output().unwrap().status.success());
    code_in_browser(&bench, &server);
}

#[test]
fn a_taken_port_says_who_has_it() {
    let bench = Bench::simple();
    let other = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = other.local_addr().unwrap().port();
    let taken = format!("--port={port}");
    for (args, command) in [
        (
            &["serve", &taken, "--until-stdin-closes"][..],
            "`flab serve --port ",
        ),
        (&["serve", "--safe", &taken], "`flab serve --safe --port "),
        (&[&taken], "`flab --port "),
        (&["--no-browser", &taken], "`flab --no-browser --port "),
    ] {
        let refusal = bench.refusal(args);
        assert!(refusal.contains("can't use port"), "{refusal}");
        assert!(refusal.contains("another program has it"), "{refusal}");
        assert!(refusal.contains(command), "{refusal}");
    }

    let server = bench.serve();
    let taken = format!("--port={}", server.port());
    let refusal = bench.refusal(&["serve", &taken, "--until-stdin-closes"]);
    assert!(
        refusal.contains("running already") && refusal.contains("run `flab`"),
        "{refusal}"
    );
}

#[test]
fn flab_alone_is_for_a_person() {
    let bench = Bench::simple();
    let server = bench.serve();
    let run = bench.data().join("runs/inside");
    fs::create_dir_all(&run).unwrap();
    for (name, reason) in [
        ("FLAB_IN_TOOL", "Only a person can"),
        ("FLAB_RUN_DIR", "only `flab check` works"),
    ] {
        for args in [&[][..], &["--no-browser"]] {
            let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
            let output = command.args(args).env(name, &run).output().unwrap();
            let refusal = text(&output.stderr);
            assert!(
                !output.status.success() && output.stdout.is_empty(),
                "{name}"
            );
            assert!(refusal.contains(reason), "{refusal}");
        }
    }
    server.stop();
}

#[test]
fn help_says_how_to_begin() {
    let bench = Bench::simple();
    let help = bench.flab(&["--help"]);
    let first = help.lines().next().unwrap();
    assert!(first.contains("run just `flab`"), "{help}");
    assert!(help.contains("--no-browser"), "{help}");
    let refusal = bench.refusal(&["nonsense"]);
    assert!(refusal.contains("unrecognized subcommand"), "{refusal}");
    // What only `flab` alone takes isn't dropped in silence before a command.
    let refusal = bench.refusal(&["--port=1", "serve"]);
    assert!(refusal.contains("serve"), "{refusal}");
}
