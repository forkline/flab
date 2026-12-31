//! Factories from the page: reading them, keeping a draft, and saving it with a commit. Also limits
//! for one run.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, FACTORY, Server, approve, id, wait_until, write};

const FILE: &str = "flab/factories/feature/factory.yaml";
const PATH: &str = "factories/feature/factory.yaml";
const SAVE: &str = "/api/factories/feature/save";
const DRAFT: &str = "/api/factories/feature/draft";
const READ: &str = "/api/factories/feature";

fn bench() -> Bench {
    let bench = Bench::simple();
    bench.commit("flab");
    bench
}

fn draft(page: &Page, revision: u64, text: &str, base: &Value) -> (u16, Value) {
    let body = json!({"revision": revision, "text": text, "base": base});
    page.post(DRAFT, Some("flab/yaml"), &body)
}

fn save(page: &Page, revision: u64, agree: Option<&Value>) -> (u16, Value) {
    page.post(SAVE, None, &json!({"revision": revision, "agree": agree}))
}

fn head(bench: &Bench) -> String {
    bench.git("flab", &["rev-parse", "HEAD"])
}

fn log(bench: &Bench) -> Vec<String> {
    let log = bench.git("flab", &["log", "--format=%s", "--name-only"]);
    log.lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

#[test]
fn factories_are_read_as_they_are_in_the_files() {
    let bench = bench();
    let server = bench.serve();
    let read = server.get(READ);
    assert_eq!(read["text"], FACTORY);
    assert_eq!(read["commit"], head(&bench));
    assert_eq!(read["changed"], false);
    assert_eq!(read["problems"], json!([]));
    assert_eq!(read["revision"], 0);
    assert_eq!(read["draft"], Value::Null);
    assert_eq!(read["file"], PATH);
    assert_eq!(read["plan"]["stages"][2]["question"], "Accept this change?");
    assert_eq!(read["plan"]["stages"][0]["from"], 4);
    assert_eq!(read["workers"]["builder"]["engine"], "builder");
    assert_eq!(read["workers"]["builder"]["model"], "fake/m");

    // A new one with a mistake, which no commit has yet.
    bench.write("flab/factories/new/factory.yaml", "name: new\nstages: [\n");
    let list = server.get("/api/factories");
    let [feature, new] = list["factories"].as_array().unwrap().as_slice() else {
        panic!("{list}");
    };
    assert_eq!(
        (&feature["name"], &feature["stages"], &feature["problems"]),
        (&json!("feature"), &json!(3), &json!(0))
    );
    assert_eq!(feature["ref"]["kind"], "flab/factory");
    assert_eq!(new["commit"], Value::Null);
    assert_eq!(new["changed"], true);
    assert!(new["problems"].as_u64().unwrap() > 0);

    // What a link leads to isn't shown.
    fs::write(bench.path("secret"), "SECRET: 1\n").unwrap();
    fs::remove_file(bench.path("flab/factories/new/factory.yaml")).unwrap();
    symlink(
        bench.path("secret"),
        bench.path("flab/factories/new/factory.yaml"),
    )
    .unwrap();
    let read = server.get("/api/factories/new");
    assert_eq!(read["text"], Value::Null);
    assert!(!read.to_string().contains("SECRET"), "{read}");
    assert_eq!(server.request("GET", "/api/factories/gone", None).0, 404);
    assert_eq!(server.request("GET", "/api/factories/..", None).0, 404);
}

#[test]
fn a_draft_stays_until_it_is_saved_or_thrown_away() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let wrong = FACTORY.replace("changes: build", "changes: biuld");
    assert_eq!(
        draft(&page, 0, &wrong, &base),
        (200, json!({"revision": 1}))
    );
    // Somebody who didn't see that one.
    assert_eq!(draft(&page, 0, FACTORY, &base).0, 409);

    let read = server.get(READ);
    assert_eq!(read["text"], FACTORY);
    assert_eq!(read["problems"], json!([]));
    assert_eq!(read["draft"]["text"], wrong);
    assert_eq!(read["draft"]["base"], base);
    assert_eq!(read["draft"]["problems"][0]["file"], PATH);
    assert_eq!(read["draft"]["problems"][0]["line"], 5);
    assert_eq!(read["draft"]["plan"]["stages"][1]["next"][1]["to"], "biuld");
    assert_eq!(server.get("/api/factories")["factories"][0]["draft"], true);
    // Nothing in the Flab repository changed.
    assert_eq!(
        bench.git("flab", &["status", "--porcelain", "--", "factories"]),
        ""
    );

    // It's still there after Flab was stopped.
    server.stop();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    assert_eq!(server.get(READ)["draft"]["text"], wrong);

    // It isn't saved with mistakes.
    let (status, answer) = save(&page, 1, None);
    assert_eq!(status, 400, "{answer}");
    let error = answer["error"].as_str().unwrap();
    assert!(
        error.contains("5: ") && error.contains("`build`"),
        "{error}"
    );

    assert_eq!(page.post(DRAFT, None, &json!({"revision": 1})).0, 200);
    let read = server.get(READ);
    assert_eq!(
        (&read["draft"], &read["revision"]),
        (&Value::Null, &json!(2))
    );
    let long = "#".repeat(100_001);
    assert_eq!(draft(&page, 2, &long, &base).0, 400);
}

#[test]
fn only_the_person_saves_and_sees_it_first() {
    let bench = bench();
    // Somebody has something else ready for their next commit.
    bench.write("flab/notes.md", "Half done\n");
    bench.write("flab/factories/feature/notes.md", "Mine\n");
    bench.git("flab", &["add", "factories/feature/notes.md"]);
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let new = FACTORY.replace("Accept this change?", "Ship it?");
    assert_eq!(draft(&page, 0, &new, &base).0, 200);

    // An account and a tool get no, also with what a person was shown.
    let body = json!({"revision": 1});
    assert_eq!(server.request("POST", SAVE, Some(&body)).0, 403);
    assert_eq!(page.post(SAVE, Some("flab/yaml"), &body).0, 403);
    let (status, answer) = save(&page, 1, None);
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("plan")),
        "{answer}"
    );
    let plan = &answer["plan"];
    assert_eq!(plan["files"], json!([{"path": PATH, "what": "changed"}]));
    assert_eq!(plan["commits"], json!(["Change the factory feature"]));
    assert_eq!(plan["first"], json!([]));
    let diff = plan["diff"].as_str().unwrap();
    assert!(diff.contains("+  ship: { ask: Ship it?"), "{diff}");
    let agreed = json!({"revision": 1, "agree": plan["agree"]});
    assert_eq!(server.request("POST", SAVE, Some(&agreed)).0, 403);
    assert_eq!(page.post(SAVE, Some("flab/yaml"), &agreed).0, 403);
    assert_eq!(fs::read_to_string(bench.path(FILE)).unwrap(), FACTORY);

    let (status, answer) = save(&page, 1, Some(&plan["agree"]));
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("done")),
        "{answer}"
    );
    assert_eq!(answer["commit"], head(&bench));
    assert_eq!(fs::read_to_string(bench.path(FILE)).unwrap(), new);
    assert_eq!(log(&bench)[..2], ["Change the factory feature", PATH]);
    // What somebody else was doing is as it was.
    let status = bench.git("flab", &["status", "--porcelain", "--", "notes.md"]);
    assert_eq!(status, "?? notes.md");
    let status = bench.git("flab", &["status", "--porcelain", "--", "factories"]);
    assert_eq!(status, "A  factories/feature/notes.md");
    let read = server.get(READ);
    assert_eq!(
        (&read["draft"], &read["revision"]),
        (&Value::Null, &json!(2))
    );
    assert_eq!(read["commit"], head(&bench));
}

#[test]
fn nothing_is_lost_if_the_file_changed_underneath() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let mine = FACTORY.replace("Accept this change?", "Mine?");
    let theirs = FACTORY.replace("Accept this change?", "Theirs?");
    assert_eq!(draft(&page, 0, &mine, &base).0, 200);
    bench.write(FILE, &theirs);

    let before = head(&bench);
    let (status, answer) = save(&page, 1, None);
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("changed")),
        "{answer}"
    );
    let diff = answer["diff"].as_str().unwrap();
    assert!(diff.contains("Theirs?") && diff.contains("Mine?"), "{diff}");
    assert_eq!(head(&bench), before);
    assert_eq!(server.get(READ)["draft"]["text"], mine);

    // Mine over it: what was in the file gets a commit of its own first.
    let over = json!({"revision": 1, "base": answer["base"]});
    let (_, answer) = page.post(SAVE, None, &over);
    let plan = answer["plan"].clone();
    assert_eq!(
        plan["commits"],
        json!([
            "Keep what was changed by hand in the factory feature",
            "Change the factory feature"
        ]),
        "{answer}"
    );
    assert_eq!(plan["first"], json!([PATH]));
    let mut agreed = over;
    agreed["agree"] = plan["agree"].clone();
    let (_, answer) = page.post(SAVE, None, &agreed);
    assert_eq!(answer["result"], "done", "{answer}");
    assert_eq!(
        bench.git("flab", &["show", &format!("HEAD~1:{PATH}")]),
        theirs.trim()
    );
    assert_eq!(fs::read_to_string(bench.path(FILE)).unwrap(), mine);
}

#[test]
fn an_old_plan_does_nothing_and_a_file_changed_by_hand_can_be_committed() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let by_hand = FACTORY.replace("Accept this change?", "By hand?");
    bench.write(FILE, &by_hand);
    assert_eq!(server.get(READ)["changed"], true);

    let (_, answer) = save(&page, 0, None);
    let plan = answer["plan"].clone();
    assert_eq!(
        plan["commits"],
        json!(["Change the factory feature"]),
        "{answer}"
    );
    // What gets committed is what is shown, also without a draft.
    let diff = plan["diff"].as_str().unwrap();
    assert!(
        diff.contains("-  ship: { ask: Accept this change?"),
        "{diff}"
    );
    assert!(diff.contains("+  ship: { ask: By hand?"), "{diff}");
    bench.write(FILE, &by_hand.replace("By hand?", "Again?"));
    let (_, answer) = save(&page, 0, Some(&plan["agree"]));
    assert_eq!(answer["result"], "plan", "{answer}");
    let before = head(&bench);
    let (_, answer) = save(&page, 0, Some(&answer["plan"]["agree"]));
    assert_eq!(answer["result"], "done", "{answer}");
    assert_eq!(bench.git("flab", &["rev-parse", "HEAD~1"]), before);
    assert_eq!(server.get(READ)["changed"], false);
    assert_eq!(save(&page, 1, None).1["result"], "same");
    // A draft that is older than the one that somebody saw.
    assert_eq!(save(&page, 7, None).0, 409);
}

/// The plan of saving what is drafted over the file as it is.
fn over(page: &Page, revision: u64, agree: Option<&Value>) -> (u16, Value) {
    let body = json!({"revision": revision, "base": "", "agree": agree});
    page.post(SAVE, None, &body)
}

#[test]
fn a_hand_edit_that_a_draft_writes_over_is_shown_before_it_is_committed() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let mine = FACTORY.replace("Accept this change?", "Mine?");
    assert_eq!(draft(&page, 0, &mine, &base).0, 200);
    bench.write(FILE, &FACTORY.replace("Accept this change?", "By hand?"));
    let current = server.get(READ)["base"].clone();
    let body = json!({"revision": 1, "base": current});
    let (_, answer) = page.post(SAVE, None, &body);
    let diff = answer["plan"]["diff"].as_str().unwrap();
    // The first commit has what was done by hand, and the second what writes over it.
    for line in [
        "+  ship: { ask: By hand?",
        "-  ship: { ask: By hand?",
        "+  ship: { ask: Mine?",
    ] {
        assert!(diff.contains(line), "{line}: {diff}");
    }
    assert_eq!(answer["plan"]["commits"].as_array().unwrap().len(), 2);
}

#[test]
fn a_file_that_was_deleted_comes_back_with_one_commit() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let mine = FACTORY.replace("Accept this change?", "Mine?");
    assert_eq!(draft(&page, 0, &mine, &base).0, 200);
    fs::remove_file(bench.path(FILE)).unwrap();
    let before = head(&bench);
    let (_, answer) = over(&page, 1, None);
    let plan = answer["plan"].clone();
    assert_eq!(
        plan["commits"],
        json!(["Change the factory feature"]),
        "{answer}"
    );
    let diff = plan["diff"].as_str().unwrap();
    assert!(diff.contains("+  ship: { ask: Mine?"), "{diff}");
    let (_, answer) = over(&page, 1, Some(&plan["agree"]));
    assert_eq!(answer["result"], "done", "{answer}");
    assert_eq!(bench.git("flab", &["rev-parse", "HEAD~1"]), before);
    assert_eq!(fs::read_to_string(bench.path(FILE)).unwrap(), mine);
}

#[test]
fn a_draft_that_changed_meanwhile_is_not_saved_over_what_was_seen() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let seen = FACTORY.replace("Accept this change?", "Seen?");
    let later = FACTORY.replace("Accept this change?", "Later?");
    assert_eq!(draft(&page, 0, &seen, &base).0, 200);
    let plan = save(&page, 1, None).1["plan"].clone();
    // While the question is open.
    assert_eq!(draft(&page, 1, &later, &base).0, 200);
    let before = head(&bench);
    assert_eq!(save(&page, 1, Some(&plan["agree"])).0, 409);
    let (_, answer) = save(&page, 2, Some(&plan["agree"]));
    assert_eq!(answer["result"], "plan", "{answer}");
    assert_eq!(head(&bench), before);
}

#[test]
fn asking_again_after_a_lost_reply_says_that_it_is_done() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let mine = FACTORY.replace("Accept this change?", "Mine?");
    assert_eq!(draft(&page, 0, &mine, &base).0, 200);
    let plan = save(&page, 1, None).1["plan"].clone();
    assert_eq!(save(&page, 1, Some(&plan["agree"])).1["result"], "done");
    let after = head(&bench);
    let (status, answer) = save(&page, 1, Some(&plan["agree"]));
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("same")),
        "{answer}"
    );
    assert_eq!(head(&bench), after);
    // One that was thrown away isn't saved, so it says so.
    assert_eq!(
        draft(&page, 2, &mine.replace("Mine", "Other"), &base).0,
        200
    );
    let body = json!({"revision": 3});
    assert_eq!(page.post(DRAFT, Some("flab/yaml"), &body).0, 200);
    assert_eq!(save(&page, 3, Some(&plan["agree"])).0, 409);
}

#[test]
fn a_draft_that_cannot_be_removed_does_not_undo_a_save() {
    let bench = bench();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let mine = FACTORY.replace("Accept this change?", "Mine?");
    assert_eq!(draft(&page, 0, &mine, &base).0, 200);
    let plan = save(&page, 1, None).1["plan"].clone();
    let drafts = bench.data().join("drafts/factories");
    fs::set_permissions(&drafts, fs::Permissions::from_mode(0o500)).unwrap();
    let (status, answer) = save(&page, 1, Some(&plan["agree"]));
    fs::set_permissions(&drafts, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("done")),
        "{answer}"
    );
    assert_eq!(fs::read_to_string(bench.path(FILE)).unwrap(), mine);
}

#[test]
fn a_damaged_draft_is_a_problem_of_one_factory_and_can_be_thrown_away() {
    let bench = bench();
    bench.write("flab/factories/other/factory.yaml", "name: other\n");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    assert_eq!(draft(&page, 0, FACTORY.trim_end(), &base).0, 200);
    fs::write(bench.data().join("drafts/factories/feature.json"), "").unwrap();

    let list = server.get("/api/factories");
    assert_eq!(list["factories"][0]["problems"], 1, "{list}");
    assert_eq!(list["factories"][1]["name"], "other");
    let read = server.get(READ);
    assert_eq!(read["damaged"], true, "{read}");
    assert_eq!(read["draft"], Value::Null);
    // Tools read this, and don't get to know where the data is.
    assert_eq!(
        read["problems"][0]["file"], "drafts/factories/feature.json",
        "{read}"
    );
    let revision = read["revision"].as_u64().unwrap();
    assert!(revision > 1, "it never goes back: {revision}");
    assert_eq!(save(&page, revision, None).0, 409);
    let body = json!({"revision": revision});
    assert_eq!(page.post(DRAFT, Some("flab/yaml"), &body).0, 200);
    let read = server.get(READ);
    assert_eq!(read["revision"], revision + 1);
    assert_eq!(read["damaged"], Value::Null);
}

#[test]
fn a_worker_that_is_a_link_is_left_out() {
    let bench = bench();
    bench.write("secret.md", "---\nengine: SECRET\nmodel: fake/m\n---\nx\n");
    symlink(
        bench.path("secret.md"),
        bench.path("flab/factories/feature/workers/linked.md"),
    )
    .unwrap();
    let server = bench.serve();
    let workers = server.get(READ)["workers"].clone();
    assert_eq!(workers["builder"]["engine"], "builder");
    assert_eq!(workers["linked"], Value::Null, "{workers}");
}

#[test]
fn nothing_is_quoted_from_what_a_link_leads_to() {
    let bench = bench();
    bench.write("secret.md", "---\nSECRET: SECRET\n---\nx\n");
    symlink(
        bench.path("secret.md"),
        bench.path("flab/factories/feature/workers/linked.md"),
    )
    .unwrap();
    let server = bench.serve();
    let read = server.get(READ);
    assert!(!read.to_string().contains("SECRET"), "{read}");
    assert_eq!(read["problems"][0]["message"], "It is a link", "{read}");
    assert_eq!(read["problems"][0]["line"], Value::Null);
}

#[test]
fn a_factory_without_its_file_says_so() {
    let bench = bench();
    fs::remove_file(bench.path("flab/factories/feature/factory.yaml")).unwrap();
    let server = bench.serve();
    let read = server.get(READ);
    assert_eq!(
        read["problems"][0]["message"], "There is no factory.yaml here.",
        "{read}"
    );
}

#[test]
fn a_limit_of_one_run_is_reached_and_stays_after_continue_and_resume() {
    let bench = Bench::new(json!([[write("wrong")], [write("right")]]), approve(1));
    let server = bench.serve();
    let new = json!({"product": "shop", "text": "Answer right", "limits": {"visits": 1}});
    let run = id(&server.post("/api/runs", &new));
    // The factory's own limit is three, so only this run asks after one visit.
    let asked = bench.wait_for(&run, "waiting");
    assert_eq!(
        asked["question"]["about"]["limits"],
        json!(["visits"]),
        "{asked}"
    );
    server.post(
        &format!("/api/runs/{run}/answer"),
        &json!({"question": asked["question"]["id"], "answer": "continue"}),
    );
    wait_until("the run to ask about the change", || {
        limits_of(&server, &run)["question"]["stage"] == "ship"
    });
    let read = limits_of(&server, &run);
    assert_eq!(read["limits"], json!({"visits": 1}));
    assert_eq!(read["allowed"]["visits"]["build"], 2, "{read}");

    // As if its runner had ended after the first stage.
    bench.wait_until_gone(&run);
    let record = bench.run_dir(&run).join("events.jsonl");
    let events = fs::read_to_string(&record).unwrap();
    let end = events.rfind(r#""question.asked""#).unwrap();
    let end = events[..end].rfind('\n').unwrap() + 1;
    fs::write(&record, &events[..end]).unwrap();
    bench.wait_for(&run, "unknown");
    server.post(&format!("/api/runs/{run}/resume"), &json!({}));
    bench.wait_for(&run, "waiting");
    let read = limits_of(&server, &run);
    assert_eq!(read["limits"], json!({"visits": 1}));
    assert_eq!(read["allowed"]["visits"]["build"], 2, "{read}");
}

fn limits_of(server: &Server, run: &str) -> Value {
    server.get(&format!("/api/runs/{run}"))
}

#[test]
fn a_run_can_have_limits_of_its_own() {
    let bench = Bench::simple();
    let server = bench.serve();
    let new = json!({"product": "shop", "text": "Answer right", "key": "one",
        "limits": {"cost": "2 USD", "tokens": 1_000_000, "time": "1h", "visits": 5}});
    let (status, run) = server.request("POST", "/api/runs", Some(&new));
    assert_eq!(status, 200, "{run}");
    let run = id(&run);
    let read = limits_of(&server, &run);
    let limits = json!({"cost": {"amount": 2.0, "currency": "USD"}, "tokens": 1_000_000,
        "seconds": 3600, "visits": 5});
    assert_eq!(read["limits"], limits);
    assert_eq!(
        read["allowed"]["visits"],
        json!({"build": 5, "review": 5, "ship": 5})
    );
    assert_eq!(read["allowed"]["seconds"], 3600);

    // The same wish with the same key is the same run, and another limit is another wish.
    assert_eq!(
        server.request("POST", "/api/runs", Some(&new)).1["ref"]["id"],
        run
    );
    let mut other = new.clone();
    other["limits"]["visits"] = json!(6);
    assert_eq!(server.request("POST", "/api/runs", Some(&other)).0, 409);

    let wrong = json!({"product": "shop", "text": "x", "limits": {"time": "soon"}});
    let (status, answer) = server.request("POST", "/api/runs", Some(&wrong));
    assert_eq!(status, 400, "{answer}");

    // Without any, there is none.
    let plain = json!({"product": "shop", "text": "Answer right"});
    let plain = id(&server.post("/api/runs", &plain));
    assert_eq!(limits_of(&server, &plain)["limits"], json!({"visits": 3}));
    for run in [&run, &plain] {
        wait_until("the runs to ask", || {
            limits_of(&server, run)["state"] != "running"
                && limits_of(&server, run)["state"] != "queued"
        });
    }
}

#[test]
fn nothing_is_read_from_a_linked_folder_of_workers() {
    let bench = bench();
    let folder = "flab/factories/feature/workers";
    fs::rename(bench.path(folder), bench.path("elsewhere")).unwrap();
    bench.write("elsewhere/secret-name.md", "---\nSECRET: 1\n---\nx\n");
    symlink(bench.path("elsewhere"), bench.path(folder)).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let base = server.get(READ)["base"].clone();
    let wrong = FACTORY.replace("changes: build", "changes: biuld");
    let wrong = wrong.replace("worker: builder", "worker: nobody");
    assert_eq!(draft(&page, 0, &wrong, &base).0, 200);

    let read = server.get(READ);
    for text in [read.to_string(), save(&page, 1, None).1.to_string()] {
        assert!(!text.contains("secret-name"), "{text}");
        assert!(!text.contains("There is no worker"), "{text}");
    }
    assert_eq!(read["workers"], json!({}));
    assert_eq!(read["problems"][0]["message"], "It is a link", "{read}");
    assert_eq!(
        read["problems"][0]["file"], "factories/feature/workers",
        "{read}"
    );
}

/// A bench whose builder is Claude Code with this script.
fn with_claude(builder: &Value) -> Bench {
    with_claude_in(builder, "model: haiku")
}

/// The same, with these settings of the worker.
fn with_claude_in(builder: &Value, settings: &str) -> Bench {
    let bench = Bench::new(json!([]), approve(1));
    let flab = std::path::Path::new(env!("CARGO_BIN_EXE_flab"));
    let claude = flab.with_file_name("examples").join("fake-claude");
    bench.write("claude/script.json", &builder.to_string());
    bench.change_settings(|settings| {
        let script = format!("FAKE_CLAUDE={}", bench.path("claude").display());
        settings["engines"]["builder"] =
            json!(["env", script, flab, "claude-acp", "--claude", claude]);
    });
    bench.write(
        "flab/factories/feature/workers/builder.md",
        &format!("---\nengine: builder\n{settings}\n---\nYou are the builder.\n"),
    );
    let commit = bench.git_init("flab");
    bench.write(
        "flab/products/shop/product.yaml",
        &format!(
            "name: shop\nrepositories: [example.com/shop]\nfactory: feature@{commit}\n\
             checks: {{ test: 'cat answer; grep -q right answer' }}\n"
        ),
    );
    bench
}

#[test]
fn a_claude_worker_has_the_mode_of_the_person_if_it_asks_less_than_writing_files() {
    for (own, changes) in [
        ("bypassPermissions", false),
        ("auto", false),
        ("default", true),
        ("plan", true),
        ("dontAsk", true),
    ] {
        let turn = json!([{"write": "right"}, {"say": "Done."}]);
        let bench = with_claude(&json!({"mode": own, "turns": [turn]}));
        let run = bench.start();
        let shown = bench.wait_for(&run, "waiting");
        assert_eq!(shown["visits"][0]["outcome"], "passed", "{shown}");
        let got = fs::read_to_string(bench.path("claude/got.jsonl")).unwrap();
        assert_eq!(got.contains("acceptEdits"), changes, "{own}: {got}");
    }
}

/// The mode in the record of the builder, who works first, and those that `claude` was told to go
/// to.
fn modes_of(bench: &Bench, run: &str) -> (Value, Vec<Value>) {
    let lines = |file: std::path::PathBuf| -> Vec<Value> {
        let text = fs::read_to_string(file).unwrap();
        let lines = text.lines().filter(|line| !line.is_empty());
        let lines = lines.map(serde_json::from_str);
        lines.map(Result::unwrap).collect()
    };
    let events = lines(bench.run_dir(run).join("events.jsonl"));
    let recorded = events.iter().find(|one| one["type"] == "mode.set");
    let recorded = recorded.unwrap()["mode"].clone();
    let got = lines(bench.path("claude/got.jsonl"));
    let requests = got.iter().map(|one| &one["in"]["request"]);
    let set = requests.filter(|one| one["subtype"] == "set_permission_mode");
    (recorded, set.map(|one| one["mode"].clone()).collect())
}

#[test]
fn a_claude_worker_can_write_if_its_model_lacks_the_mode_of_the_person() {
    let turn = json!([{"write": "right"}, {"say": "Done."}]);
    let bench = with_claude_in(
        &json!({"mode": "auto", "turns": [turn]}),
        "model: claude-haiku-4-5",
    );
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");
    assert_eq!(shown["visits"][0]["outcome"], "passed", "{shown}");
    let files = json!("acceptEdits");
    assert_eq!(modes_of(&bench, &run), (files.clone(), vec![files]));
}

#[test]
fn a_claude_worker_gets_the_mode_that_only_its_model_has() {
    let turn = json!([{"write": "right"}, {"say": "Done."}]);
    let bench = with_claude_in(
        &json!({"model": "claude-other", "turns": [turn]}),
        "model: fake\nmode: auto",
    );
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");
    assert_eq!(shown["visits"][0]["outcome"], "passed", "{shown}");
    let auto = json!("auto");
    assert_eq!(modes_of(&bench, &run), (auto.clone(), vec![auto]));
}

#[test]
fn a_claude_worker_whose_model_lacks_its_mode_fails_with_the_reason() {
    // One that Claude Code lists, and one that it takes without listing it.
    for (model, reason) in [
        (
            "other",
            "doesn't have this mode with the model that it uses",
        ),
        ("claude-haiku-4-5", "auto mode unavailable for this model"),
    ] {
        let settings = format!("model: {model}\nmode: auto");
        let turn = json!([{"write": "right"}, {"say": "Done."}]);
        let bench = with_claude_in(&json!({"turns": [turn]}), &settings);
        let run = bench.start();
        let shown = bench.wait_for(&run, "waiting");
        assert_eq!(shown["question"]["about"], "trouble", "{shown}");
        let text = shown["question"]["text"].as_str().unwrap();
        assert!(text.contains(reason), "{text}");
        let got = fs::read_to_string(bench.path("claude/got.jsonl")).unwrap();
        assert!(!got.contains("You are the builder."), "{got}");
    }
}

#[test]
fn a_claude_worker_writes_in_a_run_and_a_refused_command_shows() {
    let bench = with_claude(&json!({"turns": [[
        {"write": "right"},
        {"ask": {"id": "a1", "tool_name": "Bash", "tool_use_id": "use-1",
            "input": {"command": "deploy now"}}},
        {"say": "Done."},
    ]]}));
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");
    let build = &shown["visits"][0];
    assert_eq!(build["outcome"], "passed", "{shown}");
    let refused = build["refused"].as_array().unwrap();
    assert_eq!(refused.len(), 1, "{shown}");
    assert!(
        refused[0].as_str().unwrap().contains("deploy now"),
        "{shown}"
    );
    assert!(bench.flab(&["show", &run]).contains("Refused in build:"));
    let got = fs::read_to_string(bench.path("claude/got.jsonl")).unwrap();
    assert!(got.contains("acceptEdits"), "{got}");
    // A work item can be a stranger's, so nothing in it is a command or names a file.
    let sent = got
        .lines()
        .find(|line| line.contains("You are the builder."));
    assert!(sent.unwrap().contains(r#""client_composed":true"#), "{got}");
}
