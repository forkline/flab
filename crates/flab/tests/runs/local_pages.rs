//! The page of a server on this computer, beside the conversation: who may have one shown, and what
//! holds it. Each server here is a thread of the test, which ends with it.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::thread::spawn;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::Bench;

const OPEN: &str = "/api/local-pages";

/// Answers one request after the other with this head, and tells what was asked.
fn listens(head: &'static str) -> (u16, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (told, asked) = channel();
    spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 4096];
            let length = stream.read(&mut request).unwrap_or(0);
            let text = String::from_utf8_lossy(&request[..length]).into_owned();
            let _ = stream.write_all(format!("{head}\r\nContent-Length: 0\r\n\r\n").as_bytes());
            if told.send(text).is_err() {
                return;
            }
        }
    });
    (port, asked)
}

#[test]
fn only_flabs_own_page_opens_a_page_of_this_computer() {
    let bench = Bench::simple();
    let server = bench.serve();
    let (_, signed) = server.sign_in(&bench.code());
    let key = format!("Bearer {}", signed["key"].as_str().unwrap());
    let token = format!("Bearer {}", server.token);
    let host = format!("localhost:{}", server.port());
    let origin = format!("http://{host}");
    let (port, asked) = listens("HTTP/1.1 200 OK");
    let body = json!({"address": format!("http://localhost:{port}/")});
    let refused = |headers: &[(&str, &str)], expected: u16| {
        let (status, answer) = server.send("POST", OPEN, headers, Some(&body));
        assert_eq!(status, expected, "{headers:?}: {answer}");
    };
    // A tool, also one of Flab's own.
    for tool in ["acme/evil", "flab/conversation", "flab"] {
        let headers = [
            ("Host", host.as_str()),
            ("Origin", &origin),
            ("Authorization", &key),
            ("Flab-Claimed-Tool", tool),
        ];
        refused(&headers, 403);
    }
    // A program with the token, such as a command of an agent.
    refused(&[("Host", &host), ("Authorization", &token)], 403);
    // The shown page itself, another web page, and a name that was made to point here.
    for from in [
        format!("http://localhost:{port}"),
        "http://evil.example".to_owned(),
    ] {
        let headers = [
            ("Host", host.as_str()),
            ("Origin", &from),
            ("Authorization", &key),
        ];
        refused(&headers, 403);
    }
    let headers = [("Host", "evil.example"), ("Authorization", key.as_str())];
    refused(&headers, 403);
    refused(&[("Host", &host)], 401);
    // The key of an agent that works in a run right now, where it counts.
    let agent = crate::agents::Held::new();
    let agents_server = agent.bench.serve();
    let agents_key = format!("Bearer {}", agent.key());
    let headers = [
        ("Host", agents_server.address.as_str()),
        ("Authorization", &agents_key),
    ];
    let (status, answer) = agents_server.send("POST", OPEN, &headers, Some(&body));
    assert_eq!(status, 403, "{answer}");

    // None of it asked that server anything.
    assert!(asked.try_recv().is_err());
}

#[test]
fn a_page_is_held_once_by_a_page_that_names_its_server() {
    let bench = Bench::simple();
    let server = bench.serve();
    let (_, signed) = server.sign_in(&bench.code());
    let page = Page::signed_in(&server, signed["key"].as_str().unwrap());
    let (port, asked) = listens("HTTP/1.1 200 OK");
    let address = format!("http://localhost:{port}/shop?word=secret");
    let (status, answer) = page.post(OPEN, None, &json!({"address": address}));
    assert_eq!(status, 200, "{answer}");
    // It was asked as a browser would, and a word that counts once stays unused.
    let request = asked.recv().unwrap();
    assert!(request.starts_with("HEAD /shop HTTP/1.1\r\n"), "{request}");
    assert!(!request.contains("secret") && !request.contains("Bearer"));

    let path = format!("/local-page/{}", answer["id"].as_str().unwrap());
    let host = format!("localhost:{}", server.port());
    let elsewhere = server.file(&format!("other.{host}"), &path);
    assert_ne!(elsewhere.status, 200, "only on the host of Flab's page");
    let held = server.file(&host, &path);
    assert_eq!(held.status, 200, "{held:?}");
    let policy = format!(
        "default-src 'none'; style-src 'unsafe-inline'; frame-src http://localhost:{port}; \
         base-uri 'none'; form-action 'none'; frame-ancestors http://{host}"
    );
    assert_eq!(held.headers["content-security-policy"], policy);
    assert_eq!(held.headers["origin-agent-cluster"], "?1");
    let body = &held.body;
    assert!(
        body.contains(&format!("data-address=\"{address}\"")),
        "{body}"
    );
    assert!(!body.contains("<script"), "{body}");
    assert_eq!(server.file(&host, &path).status, 404, "it is there once");
}

#[test]
fn what_cannot_be_shown_is_said_before() {
    let bench = Bench::simple();
    let server = bench.serve();
    let (_, signed) = server.sign_in(&bench.code());
    let page = Page::signed_in(&server, signed["key"].as_str().unwrap());
    let open = |address: &str| page.post(OPEN, None, &json!({"address": address}));
    let refused = |address: &str| -> Value {
        let (status, answer) = open(address);
        assert_eq!(status, 200, "{address}: {answer}");
        answer["refused"].clone()
    };
    let own = server.port();
    for host in ["localhost", "127.0.0.1", "0.0.0.0", "anything.localhost"] {
        assert_eq!(refused(&format!("http://{host}:{own}/")), "flab");
    }
    // Nothing listens there any more.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    assert_eq!(refused(&format!("http://localhost:{port}/")), "silent");
    let (port, _asked) = listens("HTTP/1.1 200 OK\r\nX-Frame-Options: DENY");
    assert_eq!(refused(&format!("http://localhost:{port}/")), "framing");
    for address in [
        "http://example.com/",
        "http://192.168.0.1/",
        "https://localhost/",
        "http://localhost@example.com/",
    ] {
        assert_eq!(open(address).0, 400, "{address}");
    }
}
