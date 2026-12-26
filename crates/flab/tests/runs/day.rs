//! The daily file over HTTP: only the one of today, only what Flab understands, and nothing of it is
//! kept.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server};

/// Two places that never have the same day: there are 25 hours between them.
const EAST: &str = "Pacific/Kiritimati";
const WEST: &str = "Pacific/Pago_Pago";

fn today(server: &Server, zone: &str) -> Value {
    server.get(&format!("/api/day/today?time_zone={zone}"))
}

fn about(server: &Server) -> Value {
    server.get(&format!("/api/day-file?time_zone={EAST}"))
}

fn set(bench: &Bench, setting: Value) {
    bench.change_settings(|settings| settings["daily_file"] = setting);
}

fn write_day(bench: &Bench, server: &Server, zone: &str, text: &str) -> String {
    let date = today(server, zone)["date"].as_str().unwrap().to_owned();
    bench.write(&format!("home/notes/{date}.md"), text);
    date
}

const TEXT: &str = "Dear diary, very-private-words\n# Tasks\n- [ ] Fix the rounding\n- [x] Done\n\
                    # Agenda\n10:00 Standup\n";

#[test]
fn without_a_setting_or_a_file_it_says_so() {
    let bench = Bench::simple();
    let server = bench.serve();
    let day = today(&server, EAST);
    assert_eq!(day["state"], "unset");
    assert_eq!(day["agenda"], json!([]));
    let file = about(&server);
    assert_eq!(file["state"], "unset");
    let settings = file["settings"].as_str().unwrap();
    assert!(settings.ends_with("/settings.json"), "{settings}");

    set(&bench, json!("~/notes/{year}-{month}-{day}.md"));
    let day = today(&server, EAST);
    assert_eq!(day["state"], "missing");
    // A tool never hears where the file would be, and the person does.
    assert!(!day.to_string().contains("notes"), "{day}");
    let file = about(&server);
    assert!(file["path"].as_str().unwrap().contains("/home/notes/"));
    assert!(file["problem"].as_str().unwrap().contains("no folder"));

    set(&bench, json!("notes/{day}.md"));
    assert_eq!(today(&server, EAST)["state"], "unreadable");
    let problem = about(&server)["problem"].as_str().unwrap().to_owned();
    assert!(problem.contains("has to begin with"), "{problem}");
}

#[test]
fn it_is_the_file_of_the_day_where_the_person_is() {
    let bench = Bench::simple();
    let server = bench.serve();
    set(&bench, json!("~/notes/{year}-{month}-{day}.md"));
    let east = write_day(&bench, &server, EAST, TEXT);
    let west = write_day(&bench, &server, WEST, "# Tasks\n- [ ] Yesterday\n");
    assert_ne!(east, west);

    let day = today(&server, EAST);
    assert_eq!(day["state"], "ready");
    assert_eq!(day["ref"]["id"], east.as_str());
    let task = json!({"connection": "local", "kind": "flab/day", "id": format!("{east}/Fix the rounding")});
    assert_eq!(
        day["tasks"][0],
        json!({"ref": task, "title": "Fix the rounding", "done": false})
    );
    let start = day["agenda"][0]["start"].as_str().unwrap();
    assert_eq!(start, format!("{east}T10:00:00+14:00[{EAST}]"));
    assert!(!day.to_string().contains("diary"), "{day}");
    assert_eq!(today(&server, WEST)["tasks"][0]["title"], "Yesterday");

    // The same day by its name works, and no other one does.
    let path = |id: &str| format!("/api/day/{id}?time_zone={EAST}");
    assert_eq!(server.get(&path(&east))["state"], "ready");
    let (status, _) = server.request("GET", &path(&west), None);
    assert_eq!(status, 404);
}

#[test]
fn a_tool_never_hears_where_it_is_and_nothing_of_it_is_kept() {
    let bench = Bench::simple();
    let server = bench.serve();
    set(
        &bench,
        json!({"path": "~/link/{year}-{month}-{day}.md", "tasks": "Tasks"}),
    );
    write_day(&bench, &server, EAST, TEXT);
    symlink(bench.path("home/notes"), bench.path("home/link")).unwrap();
    assert_eq!(today(&server, EAST)["state"], "ready");
    let file = about(&server);
    assert!(file["leads_to"].as_str().unwrap().contains("/home/notes/"));

    let page = Page::open(&bench, &server);
    let (status, _) = page.get("/api/day-file", None);
    assert_eq!(status, 200);
    let (status, refused) = page.get("/api/day-file", Some("local/mine"));
    assert_eq!(status, 403);
    assert!(!refused.to_string().contains("notes"), "{refused}");

    let path = format!("/api/day/today?time_zone={EAST}");
    let token = format!("Bearer {}", server.token);
    let headers = [("Host", server.address.as_str()), ("Authorization", &token)];
    let answer = server.ask("GET", &path, &headers, None);
    assert_eq!(answer.headers["cache-control"], "no-store");

    drop(server);
    for words in ["very-private-words", "Fix the rounding", "Standup"] {
        assert!(!has(&bench.data(), words), "{words} is in the data folder");
    }
}

/// Whether some file in a folder has these words.
fn has(folder: &Path, words: &str) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return has(&path, words);
        }
        let bytes = fs::read(&path).unwrap_or_default();
        bytes
            .windows(words.len())
            .any(|part| part == words.as_bytes())
    })
}
