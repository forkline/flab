//! Flab's page and the tools, as a browser asks for them.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::{Value, json};

use crate::bench::{Answer, Bench, Server, with_first};

/// A page and a tool, as if they had just been built. Nobody needs Node for these tests.
fn with_page() -> (Bench, Server) {
    let bench = Bench::simple();
    for (path, text) in [
        ("ui/shell/dist/index.html", "<title>Flab</title>"),
        ("ui/shell/dist/assets/page.js", "page()"),
        ("ui/shell/dist/assets/licences/font.txt", "Free to use"),
        ("ui/shell/dist/assets/font.woff2", "wOF2"),
        ("ui/shell/package.json", "not built"),
        (
            "ui/tools/runs/extension.yaml",
            "{ kind: tool, title: Runs, reads: [flab/run] }",
        ),
        ("ui/tools/runs/dist/index.html", "<title>Runs</title>"),
        ("ui/tools/runs/dist/assets/a b.css", "b {}"),
        ("ui/tools/runs/dist/data.bin", "?"),
        ("ui/tools/runs/dist/flab-first.js", "not Flab's"),
        ("ui/tools/node_modules/x.js", "not a tool"),
    ] {
        bench.write(path, text);
    }
    let ui = bench.path("ui");
    let server = bench.serve_with(&["--ui", ui.to_str().unwrap()]);
    (bench, server)
}

fn hosts(server: &Server) -> [String; 2] {
    ["localhost", "0b1c-2d.localhost"].map(|name| format!("{name}:{}", server.port()))
}

/// The development server, which has the same rules. Read as text, so this needs no Node either.
fn development_server() -> String {
    let file = "../../ui/shell/server/tools.ts";
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap()
}

/// The lines of the policy that a function in `tools.ts` returns.
fn policy(function: &str, port: &str, own: &str) -> String {
    let source = development_server();
    let (_, function) = source.split_once(&format!("function {function}(")).unwrap();
    let (_, lines) = function.split_once("return [\n").unwrap();
    let (lines, _) = lines.split_once("\n  ].join('; ')").unwrap();
    let rules = lines.lines().map(|line| {
        let line = line.trim().trim_end_matches(',');
        let rule = &line[1..line.len() - 1];
        rule.replace("${port}", port).replace("${own}", own)
    });
    rules.collect::<Vec<_>>().join("; ")
}

/// What an answer has besides what every answer has.
fn special(answer: &Answer) -> Vec<(&str, &str)> {
    let usual = ["connection", "content-length", "date"];
    let headers = answer.headers.iter();
    let headers = headers.map(|(name, value)| (name.as_str(), value.as_str()));
    headers.filter(|(name, _)| !usual.contains(name)).collect()
}

#[test]
fn the_page_has_the_headers_of_the_development_server() {
    let (_bench, server) = with_page();
    let [page, _] = hosts(&server);
    // Only the core has a recovery screen, so only here may the page send a form to one.
    let recovery = format!("form-action http://localhost:{}/recovery", server.port());
    let policy = policy("shellPolicy", server.port(), "").replace("form-action 'none'", &recovery);
    assert!(policy.contains(&recovery));
    assert!(policy.starts_with("default-src 'self'; ") && policy.contains(server.port()));
    for (path, content_type, body) in [
        ("/", "text/html; charset=utf-8", "<title>Flab</title>"),
        (
            "/?delay=300",
            "text/html; charset=utf-8",
            "<title>Flab</title>",
        ),
        ("/assets/page.js", "text/javascript", "page()"),
        ("/assets/font.woff2", "font/woff2", "wOF2"),
        (
            "/assets/licences/font.txt",
            "text/plain; charset=utf-8",
            "Free to use",
        ),
        // An address inside the page.
        (
            "/runs/x7k2",
            "text/html; charset=utf-8",
            "<title>Flab</title>",
        ),
    ] {
        let answer = server.file(&page, path);
        assert_eq!((answer.status, answer.body.as_str()), (200, body), "{path}");
        assert_eq!(
            special(&answer),
            [
                ("cache-control", "no-cache"),
                ("content-security-policy", policy.as_str()),
                ("content-type", content_type),
                // Another port of `localhost` is the same site, and would share its process.
                ("origin-agent-cluster", "?1"),
            ]
        );
    }
    let missing = server.file(&page, "/assets/old.js");
    assert_eq!((missing.status, missing.body.as_str()), (404, ""));
    assert_eq!(missing.headers["content-security-policy"], policy);

    let tools = server.file(&page, "/tools.json");
    assert_eq!(tools.headers["content-type"], "application/json");
    assert_eq!(
        serde_json::from_str::<Value>(&tools.body).unwrap(),
        json!([{
            "name": "flab/runs",
            "title": "Runs",
            "from": "flab",
            "wide": false,
            "talks": null,
            "inputs": {},
            "selects": {},
            "reads": ["flab/run"],
            "writes": [],
            "requests": [],
            "events": [],
            "listens": [],
            "commands": {},
        }])
    );
    let post = server.ask("POST", "/", &[("Host", &page)], Some(&json!({})));
    assert_eq!(post.status, 405);
}

#[test]
fn a_tool_has_the_headers_of_the_development_server() {
    let (_bench, server) = with_page();
    let [_, host] = hosts(&server);
    let source = development_server();
    let (_, serve_file) = source.split_once("async function serveFile(").unwrap();
    let fixed = serve_file.lines().filter_map(|line| {
        let pair = line
            .trim()
            .strip_prefix("res.setHeader('")?
            .strip_suffix("')")?;
        let (name, value) = pair.split_once("', '")?;
        Some((name.to_lowercase(), value.to_owned()))
    });
    let fixed: Vec<_> = fixed.collect();
    assert_eq!(fixed.len(), 4, "{fixed:?}");

    for (tool, path, status, content_type) in [
        ("runs", "", 200, Some("text/html; charset=utf-8")),
        (
            "runs",
            "index.html?x=1",
            200,
            Some("text/html; charset=utf-8"),
        ),
        ("runs", "assets/a%20b.css", 200, Some("text/css")),
        ("runs", "data.bin", 200, Some("application/octet-stream")),
        ("runs", "flab-first.js", 200, Some("text/javascript")),
        ("runs", "missing.js", 404, None),
        ("nothing", "", 404, None),
    ] {
        let answer = server.file(&host, &format!("/{tool}/{path}"));
        assert_eq!(answer.status, status, "{tool}/{path}");
        let policy = policy(
            "toolPolicy",
            server.port(),
            &format!("http://{host}/{tool}/"),
        );
        assert!(policy.starts_with("sandbox allow-scripts; default-src 'none'; "));
        let mut expected = fixed.clone();
        expected.push(("content-security-policy".to_owned(), policy));
        expected.extend(content_type.map(|value| ("content-type".to_owned(), value.to_owned())));
        expected.sort();
        let actual = special(&answer).into_iter();
        let actual: Vec<_> = actual
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        assert_eq!(actual, expected, "{tool}/{path}");
    }
    assert_eq!(
        server.file(&host, "/runs/").body,
        with_first("<title>Runs</title>")
    );
    // Flab's own, whatever the tool has under that name.
    let first = include_str!("../../../../ui/shell/server/first.js");
    assert_eq!(server.file(&host, "/runs/flab-first.js").body, first);
    // A tool can't write rules into its own policy.
    let answer = server.file(&host, "/x;script-src%20*;/");
    assert_eq!(answer.status, 404);
    assert!(!answer.headers["content-security-policy"].contains('*'));
}

#[test]
fn a_tool_host_never_reaches_the_api() {
    let (_bench, server) = with_page();
    let [page, host] = hosts(&server);
    let token = format!("Bearer {}", server.token);
    let origin = format!("http://{page}");
    let headers = [
        ("Host", host.as_str()),
        ("Authorization", &token),
        ("Origin", &origin),
    ];
    for path in [
        "/api/runs",
        "/api",
        "/api/",
        "/api/events",
        "/api/sign-in",
        "/tools.json",
        "/%61pi/runs",
    ] {
        let answer = server.ask("GET", path, &headers, None);
        assert_eq!((answer.status, answer.body.as_str()), (404, ""), "{path}");
        assert!(answer.headers.contains_key("connection-allowlist"));
    }
    for path in ["/api/runs", "/api/sign-in"] {
        let answer = server.ask("POST", path, &headers, Some(&json!({})));
        assert_eq!((answer.status, answer.body.as_str()), (405, ""), "{path}");
    }
    // The page's own host does.
    let own = [("Host", page.as_str()), headers[1], headers[2]];
    assert_eq!(server.ask("GET", "/api/runs", &own, None).status, 200);
}

#[test]
fn other_hosts_get_nothing() {
    let (_bench, server) = with_page();
    let [page, host] = hosts(&server);
    let port = server.port();
    for wrong in [
        "localhost".to_owned(),
        "localhost:1".to_owned(),
        "0b1c.localhost".to_owned(),
        "0b1c.localhost:1".to_owned(),
        format!("a.b.localhost:{port}"),
        format!("a;b.localhost:{port}"),
        format!(".localhost:{port}"),
        format!("localhost.:{port}"),
        format!("localhost.evil.example:{port}"),
        format!("evil.example:{port}"),
        format!("[::1]:{port}"),
        String::new(),
    ] {
        for path in ["/", "/tools.json", "/runs/"] {
            let answer = server.file(&wrong, path);
            assert_eq!(answer.status, 403, "{wrong} {path}");
            assert!(!answer.body.contains("title"), "{wrong} {path}");
        }
    }
    // Two of them, or none.
    let two = [("Host", page.as_str()), ("Host", host.as_str())];
    for headers in [&two[..], &[]] {
        assert_ne!(server.ask("GET", "/", headers, None).status, 200);
    }
    // The key is kept for `localhost`, so that is where the page has to be.
    let moved = server.file(&server.address, "/runs/x7k2");
    assert_eq!(
        (moved.status, &moved.headers["location"]),
        (307, &format!("http://{page}/"))
    );
}

#[test]
fn paths_stay_in_the_folder() {
    let (bench, server) = with_page();
    let [page, host] = hosts(&server);
    bench.write("secret/dist/index.html", "secret");
    bench.write("secret/extension.yaml", "{ kind: tool, title: Secret }");
    bench.write(
        "ui/tools/linked/extension.yaml",
        "{ kind: tool, title: Linked }",
    );
    let secret = bench.path("secret");
    let link = |target: &Path, name: &str| symlink(target, bench.path(name)).unwrap();
    link(
        &secret.join("dist/index.html"),
        "ui/tools/runs/dist/link.html",
    );
    link(&secret.join("dist"), "ui/tools/runs/dist/folder");
    link(&secret.join("dist"), "ui/tools/linked/dist");
    link(&secret, "ui/tools/whole");
    link(&secret.join("dist/index.html"), "ui/shell/dist/link.html");
    link(
        &bench.path("ui/tools/runs/dist/data.bin"),
        "ui/tools/runs/dist/inside.bin",
    );

    let full = secret.join("dist/index.html");
    let full = full.to_str().unwrap();
    let encoded = format!("/{}", full.replace('/', "%2F"));
    let mut paths = vec![
        "/runs/../runs/dist/index.html".to_owned(),
        "/runs/../../../secret/dist/index.html".to_owned(),
        "/runs/%2e%2e/%2E%2E/%2e%2e/secret/dist/index.html".to_owned(),
        "/runs/..%2F..%2F..%2Fsecret%2Fdist%2Findex.html".to_owned(),
        "/runs%2F..%2F..%2F..%2Fsecret/dist/index.html".to_owned(),
        "/runs/%252e%252e/%252e%252e/extension.yaml".to_owned(),
        "/runs/..%5C..%5Cextension.yaml".to_owned(),
        "/runs/../extension.yaml".to_owned(),
        "/runs/extension.yaml".to_owned(),
        "/../secret/dist/index.html".to_owned(),
        "/%2e%2e/secret/".to_owned(),
        "/runs/index.html%00.js".to_owned(),
        "/runs/link.html".to_owned(),
        "/runs/folder/index.html".to_owned(),
        "/linked/".to_owned(),
        "/whole/".to_owned(),
        "/".to_owned(),
    ];
    paths.extend([full.to_owned(), encoded.clone()]);
    paths.extend([
        format!("/runs/{full}"),
        format!("/runs{encoded}"),
        format!("//{full}"),
    ]);
    for path in &paths {
        let answer = server.file(&host, path);
        assert_eq!((answer.status, answer.body.as_str()), (404, ""), "{path}");
    }
    // A link that stays inside is fine.
    assert_eq!(server.file(&host, "/runs/inside.bin").body, "?");

    for path in [
        "/link.html",
        "/../package.json",
        "/..%2Fpackage.json",
        "/%2e%2e/package.json",
        "/assets/../../package.json",
        "/package.json",
        &encoded,
        full,
        &format!("/{full}"),
    ] {
        let answer = server.file(&page, path);
        assert_eq!((answer.status, answer.body.as_str()), (404, ""), "{path}");
    }
    let tools = server.file(&page, "/tools.json").body;
    assert!(!tools.contains("Secret"), "{tools}");
}

#[test]
fn what_is_missing_is_said() {
    let bench = Bench::simple();
    // Only release builds have a page inside.
    if cfg!(debug_assertions) {
        let server = bench.serve();
        let [page, host] = hosts(&server);
        let answer = server.file(&page, "/");
        assert_eq!(answer.status, 503);
        assert!(answer.body.contains("`pnpm build`"), "{}", answer.body);
        assert_eq!(server.file(&page, "/tools.json").body, "[]");
        assert_eq!(server.file(&host, "/runs/").status, 404);
        // The API doesn't need it.
        assert_eq!(server.get("/api/runs"), json!({"runs": []}));
    }

    bench.write("ui/shell/package.json", "");
    let ui = bench.path("ui");
    let refusal = bench.refusal(&["serve", "--port=0", "--ui", ui.to_str().unwrap()]);
    assert!(refusal.contains("there is no built page in"), "{refusal}");
    let nowhere = bench.path("nowhere");
    let refusal = bench.refusal(&["serve", "--port=0", "--tools", nowhere.to_str().unwrap()]);
    assert!(refusal.contains("no folder of tools"), "{refusal}");

    bench.write("ui/shell/dist/index.html", "");
    bench.write("ui/tools/broken/extension.yaml", "kind: tool");
    let server = bench.serve_with(&["--ui", ui.to_str().unwrap()]);
    let answer = server.file(&hosts(&server)[0], "/tools.json");
    assert_eq!(answer.status, 400);
    assert!(
        answer
            .body
            .contains("broken/extension.yaml:1: `title` is missing"),
        "{}",
        answer.body
    );
}
