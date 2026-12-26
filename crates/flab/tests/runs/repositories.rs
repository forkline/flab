//! The repositories that Flab knows, and which one each thing is in. See
//! `docs/decisions/0103-a-repository-is-an-address.md`.

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};

/// A connection that prints these tickets, and leaves a mark each time that it is asked.
fn connection(bench: &Bench, urls: &[(&str, &str)]) {
    let lines: String = urls
        .iter()
        .enumerate()
        .map(|(id, (url, container))| {
            let ticket = json!({"ticket": {"id": id.to_string(), "title": format!("Ticket {id}"),
                "url": url, "container": container, "state": "open"}});
            format!("echo '{ticket}'\n")
        })
        .collect();
    bench.write(
        "flab/connectors/work/extension.yaml",
        "kind: connector\ntitle: The work\nprovides:\n  flab/ticket: { run: [bash, tickets.sh] }\n",
    );
    bench.write(
        "flab/connectors/work/tickets.sh",
        &format!("echo asked >> \"$HOME/asked\"\n{lines}"),
    );
    bench.write("flab/connections/work.yaml", "uses: work\ntitle: My work\n");
}

fn allow(bench: &Bench, server: &Server) {
    let question = server.get("/api/connections/work/question");
    let body = json!({"content": question["content"]});
    let answer = Page::open(bench, server).post("/api/connections/work/allow", None, &body);
    assert_eq!(answer.0, 200, "{question}");
}

fn tickets(server: &Server, filter: Value) -> Vec<String> {
    let query = json!({"query": {"from": "flab/ticket", "where": filter, "sort": "repository"}});
    let answer = server.post("/api/query", &query);
    let rows = answer["rows"].as_array().unwrap().iter();
    rows.map(|row| row["data"]["title"].as_str().unwrap().to_owned())
        .collect()
}

fn asked(bench: &Bench) -> usize {
    let marks = std::fs::read_to_string(bench.path("home/asked"));
    marks.map_or(0, |marks| marks.lines().count())
}

#[test]
fn a_connection_shows_repositories_without_a_product_and_two_hosts_stay_apart() {
    let bench = Bench::simple();
    let mut urls: Vec<(String, String)> = (0..20)
        .map(|n| {
            (
                format!("https://github.com/acme/repo{n:02}/issues/1"),
                format!("acme/repo{n:02}"),
            )
        })
        .collect();
    urls.push((
        "https://forge.example/acme/repo00/pulls/1".into(),
        "acme/repo00".into(),
    ));
    let urls: Vec<(&str, &str)> = urls
        .iter()
        .map(|(url, at)| (url.as_str(), at.as_str()))
        .collect();
    connection(&bench, &urls);
    let server = bench.serve();
    let listed = server.get("/api/repositories")["repositories"].clone();
    let own = listed.as_array().unwrap().len();
    assert_eq!(asked(&bench), 0);
    allow(&bench, &server);
    wait_until("the answer", || {
        server.post("/api/connections/look", &json!({}))["connections"][0]["state"] == "ready"
    });
    let before = asked(&bench);
    let listed = server.get("/api/repositories")["repositories"].clone();
    let listed = listed.as_array().unwrap();
    assert_eq!(listed.len(), own + 21, "{listed:#?}");
    let one = listed
        .iter()
        .find(|one| one["repository"] == "forge.example/acme/repo00")
        .unwrap();
    assert_eq!(one["connections"], json!(["My work"]));
    assert_eq!(asked(&bench), before, "the list asks nobody");

    // Asked by any way of writing the address, and only that one.
    let filter = json!({"repository": "git@GitHub.com:Acme/Repo00.git"});
    assert_eq!(tickets(&server, filter), ["Ticket 0"]);
    let filter = json!({"repository": "forge.example/acme/repo00"});
    assert_eq!(tickets(&server, filter), ["Ticket 20"]);
    assert_eq!(
        tickets(&server, json!({"repository": "acme/repo00"})),
        [""; 0]
    );
    assert_eq!(tickets(&server, json!({}))[0], "Ticket 20");

    // What was shown is kept, and one that may not be asked says nothing.
    let server = {
        server.stop();
        bench.serve()
    };
    assert_eq!(
        server.get("/api/repositories")["repositories"]
            .as_array()
            .unwrap()
            .len(),
        own + 21
    );
    let page = Page::open(&bench, &server);
    let answer = page.post("/api/connections/work/withdraw", None, &json!({}));
    assert_eq!(answer.0, 200, "{}", answer.1);
    assert_eq!(
        server.get("/api/repositories")["repositories"]
            .as_array()
            .unwrap()
            .len(),
        own
    );
}

/// Gives the product of the bench this repository, and says where it is.
fn repository(bench: &Bench, written: &str) {
    let product = std::fs::read_to_string(bench.path("flab/products/shop/product.yaml")).unwrap();
    let line = product
        .lines()
        .find(|line| line.starts_with("repositories"))
        .unwrap();
    let name = line.split(['[', ']']).nth(1).unwrap();
    let changed = product.replace(line, &format!("repositories: [{written}]"));
    bench.write("flab/products/shop/product.yaml", &changed);
    bench.change_settings(|settings| {
        let repositories = settings["repositories"].as_object_mut().unwrap();
        let folder = repositories.remove(name).unwrap();
        repositories.insert(written.to_owned(), folder);
    });
}

#[test]
fn runs_and_work_items_say_the_repository_of_their_product() {
    let bench = Bench::simple();
    // A name without a host is no address, and Flab adds none.
    repository(&bench, "acme/shop");
    let server = bench.serve();
    assert_eq!(server.get("/api/repositories")["repositories"], json!([]));
    let body = json!({"text": "Add a button", "product": "shop"});
    let work = server.post("/api/work", &body);
    let id = work["ref"]["id"].as_str().unwrap().to_owned();
    assert_eq!(work.get("repository"), None);

    // An address that was written afterwards counts also for what was made before.
    repository(&bench, "https://GitHub.com/Acme/Shop.git");
    let expected = json!(["GitHub.com/Acme/Shop"]);
    assert_eq!(
        server.get(&format!("/api/work/{id}"))["repository"],
        expected
    );
    assert_eq!(server.get("/api/work")["work"][0]["repository"], expected);
    assert_eq!(
        server.get("/api/repositories")["repositories"],
        json!([{"repository": "GitHub.com/Acme/Shop", "products": ["shop"]}])
    );
    let count = |from: &str| {
        let query = json!({"from": from, "where": {"repository": "github.com/acme/shop"}});
        let answer = server.post("/api/query", &json!({"query": query}));
        answer["rows"].as_array().unwrap().len()
    };
    assert_eq!(count("flab/work"), 1);

    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let read = server.get(&format!("/api/runs/{run}"));
    assert_eq!(read["repository"], expected);
    assert_eq!(server.get("/api/runs")["runs"][0]["repository"], expected);
    assert_eq!(count("flab/run"), 1);
}

#[test]
fn a_password_in_a_products_address_is_refused_and_never_shown() {
    let bench = Bench::simple();
    let product = std::fs::read_to_string(bench.path("flab/products/shop/product.yaml")).unwrap();
    let written = product
        .lines()
        .find(|line| line.starts_with("repositories"))
        .unwrap();
    let changed = product.replace(
        written,
        "repositories: [https://robin:hunter2@github.com/acme/shop]",
    );
    bench.write("flab/products/shop/product.yaml", &changed);
    let output = bench.try_flab(&["check", bench.path("flab").to_str().unwrap()]);
    let said = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("password"), "{said}");
    assert!(!said.contains("hunter2"), "{said}");
    let server = bench.serve();
    let all = json!([
        server.get("/api/products"),
        server.get("/api/repositories")["repositories"]
    ])
    .to_string();
    assert!(
        all.contains("password") && !all.contains("hunter2"),
        "{all}"
    );
}
