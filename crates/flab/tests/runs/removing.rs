//! "Remove the copy" and "Delete": what they say first, what goes, what stays, and how one that ends
//! half way is finished.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use flab_runner::asker::Asker;
use flab_runner::talk::{self, What};
use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

/// What no database may remember. Nothing else is spelled like it.
const SECRET: &str = "zqxvjkwplm";

fn start(server: &Server, text: &str, key: &str) -> String {
    id(&server.post("/api/conversations", &json!({"text": text, "key": key})))
}

fn ready(server: &Server, conversation: &str) -> Value {
    let mut last = Value::Null;
    wait_until("the end of the turn", || {
        last = server.get(&format!("/api/conversations/{conversation}"));
        last["state"] == "ready" && last["waiting"] == json!([]) && last["turn"] != 0
    });
    last
}

fn delete(server: &Server, conversation: &str, sure: Option<&Value>) -> (u16, Value) {
    let path = format!("/api/conversations/{conversation}/delete");
    let body = sure.map_or_else(|| json!({}), |sure| json!({"sure": sure}));
    server.request("POST", &path, Some(&body))
}

/// Looks, and says yes to what it saw.
fn delete_it(server: &Server, conversation: &str) -> Value {
    let (status, look) = delete(server, conversation, None);
    assert_eq!(status, 200, "{look}");
    let (status, done) = delete(server, conversation, Some(&look["sure"]));
    assert_eq!(status, 200, "{done}");
    assert_eq!(done["done"], true, "{done}");
    done
}

fn remove_copy(server: &Server, conversation: &str, sure: Option<&Value>) -> (u16, Value) {
    let path = format!("/api/conversations/{conversation}/remove-copy");
    let body = sure.map_or_else(|| json!({}), |sure| json!({"sure": sure}));
    server.request("POST", &path, Some(&body))
}

fn is_gone(bench: &Bench, server: &Server, conversation: &str) {
    let path = format!("/api/conversations/{conversation}");
    let (status, _) = server.request("GET", &path, None);
    assert_eq!(status, 404);
    let all = bench.data().join("conversations");
    let left: Vec<_> = fs::read_dir(all)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains(conversation))
        .collect();
    assert_eq!(left, [""; 0]);
}

/// The files that have these letters, in capitals or not. The settings have the script of the
/// engine.
fn files_with(folder: &Path, wanted: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files_with(&path, wanted));
        } else if !path.ends_with("settings.json") {
            let bytes = fs::read(&path).unwrap_or_default().to_ascii_lowercase();
            if bytes
                .windows(wanted.len())
                .any(|one| one == wanted.as_bytes())
            {
                found.push(path);
            }
        }
    }
    found
}

fn engine_deleted(bench: &Bench) -> Value {
    let session = fs::read(bench.path("talk.json")).unwrap();
    serde_json::from_slice::<Value>(&session).unwrap()["deleted"].clone()
}

fn journal(bench: &Bench) -> String {
    let dir = bench.data().join("journal");
    let files = fs::read_dir(dir).into_iter().flatten();
    files
        .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
        .collect()
}

fn answers(times: usize) -> Value {
    Value::Array(vec![json!([{"say": "The engine says so"}]); times])
}

#[test]
fn delete_says_first_what_goes_and_then_nothing_of_it_is_left_anywhere() {
    let bench = Bench::talking(&answers(3));
    let server = bench.serve();
    let other = start(&server, "Another one that stays", "b");
    ready(&server, &other);
    // The fake engine can load only the session that it made last, and this one is asked again.
    let own = start(&server, &format!("Where is {SECRET}?"), "a");
    ready(&server, &own);
    // Everything that reads it has it now, the search too.
    server.get(&format!("/api/conversations/{own}/entries"));
    let found = server.get(&format!("/api/conversations/search?text={SECRET}"));
    assert_eq!(found["conversations"][0]["ref"]["id"], own.as_str());
    server.get("/api/conversations?sizes=true");
    assert!(!files_with(&bench.data(), SECRET).is_empty());

    let folder = bench.talk_dir(&own);
    let before = fs::read(folder.join("said.jsonl")).unwrap();
    let (status, look) = delete(&server, &own, None);
    assert_eq!(status, 200);
    assert_eq!(look["done"], false);
    let loses = &look["loses"];
    assert_eq!(
        (&loses["messages"], &loses["answers"]),
        (&json!(1), &json!(1))
    );
    assert!(loses["size"].as_u64().unwrap() > 0, "{look}");
    // All that is in its folder is Flab's.
    assert_eq!(loses["others"], Value::Null, "{look}");
    assert!(loses["title"].as_str().unwrap().contains(SECRET));
    // Without `sure`, or with another one, nothing changes.
    let (_, wrong) = delete(&server, &own, Some(&json!("0000")));
    assert_eq!(
        (&wrong["done"], &wrong["changed"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(fs::read(folder.join("said.jsonl")).unwrap(), before);
    assert_eq!(engine_deleted(&bench), json!([]));

    // Something was added since the person looked.
    let message = json!({"text": "One more", "key": "c"});
    server.post(&format!("/api/conversations/{own}/messages"), &message);
    wait_until("the answer", || {
        server.get(&format!("/api/conversations/{own}"))["turn"] == 2
    });
    wait_until("the end", || {
        server.get(&format!("/api/conversations/{own}"))["state"] == "ready"
    });
    let (status, again) = delete(&server, &own, Some(&look["sure"]));
    assert_eq!(status, 200);
    assert_eq!(
        (&again["done"], &again["changed"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(again["loses"]["messages"], 2);
    assert!(folder.is_dir());

    let (_, done) = delete(&server, &own, Some(&again["sure"]));
    assert_eq!(done["done"], true, "{done}");
    assert_eq!(done["engine_kept"], Value::Null, "{done}");
    is_gone(&bench, &server, &own);
    assert_eq!(files_with(&bench.data(), SECRET), Vec::<PathBuf>::new());
    // The engine deleted the session of this one, and of no other.
    assert_eq!(engine_deleted(&bench), json!(["s2"]));
    // One line, without a word of it.
    let journal = journal(&bench);
    let lines: Vec<_> = journal
        .lines()
        .filter(|line| line.contains("conversation.deleted"))
        .collect();
    assert_eq!(lines.len(), 1, "{journal}");
    let line: Value = serde_json::from_str(lines[0]).unwrap();
    assert_eq!(line["id"], own.as_str());
    assert_eq!(line["by"]["who"], "account", "{line}");
    let mut keys: Vec<_> = line.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["at", "by", "id", "type"]);
    let found = server.get(&format!("/api/conversations/search?text={SECRET}"));
    assert_eq!(found["conversations"], json!([]));
    let list = server.get("/api/conversations");
    assert_eq!(list["conversations"].as_array().unwrap().len(), 1);
    // What was never there is said so.
    assert_eq!(delete(&server, &own, None).0, 404);
    assert_eq!(delete(&server, "..", None).0, 404);
}

#[test]
fn nothing_is_removed_while_it_works() {
    let bench = Bench::talking(&json!([[Bench::wait_step()]]));
    bench.change_settings(|settings| settings["idle_minutes"] = json!(0.005));
    let server = bench.serve();
    let own = start(&server, "Wait", "a");
    wait_until("the turn", || {
        server.get(&format!("/api/conversations/{own}"))["turn"] == 1
    });
    for (status, answer) in [
        delete(&server, &own, None),
        remove_copy(&server, &own, None),
    ] {
        assert_eq!(status, 409, "{answer}");
        assert!(answer.to_string().contains("stop it first"), "{answer}");
    }
    bench.let_go();
    ready(&server, &own);
    delete_it(&server, &own);
}

#[test]
fn an_engine_that_cannot_delete_is_said_to_have_a_copy() {
    let steps = json!([[{"say": "Yes"}, {"run": ": keeps_sessions"}]]);
    let bench = Bench::talking(&steps);
    let server = bench.serve();
    let own = start(&server, "Hello", "a");
    ready(&server, &own);
    let done = delete_it(&server, &own);
    let kept = done["engine_kept"].as_str().unwrap();
    assert!(kept.contains("doesn't offer"), "{kept}");
    is_gone(&bench, &server, &own);
    assert!(journal(&bench).contains(r#""engine_kept":true"#));
}

#[test]
fn a_deletion_that_ends_half_way_is_finished_at_the_next_look() {
    let bench = Bench::talking(&answers(2));
    let server = bench.serve();
    // Only what the person decided is written down, as if Flab was stopped right after.
    let first = start(&server, "First", "a");
    ready(&server, &first);
    let folder = bench.talk_dir(&first);
    wait_until("the runner", || !talk::has_runner(&folder).unwrap());
    let by = Asker::page(None);
    talk::say(&folder, &by, None, vec![What::Delete {}]).unwrap();
    server.get("/api/conversations");
    wait_until("the deletion", || !folder.exists());
    wait_until("the end of it", || {
        !bench
            .data()
            .join("conversations")
            .join(format!(".delete-{first}"))
            .exists()
    });
    is_gone(&bench, &server, &first);
    assert_eq!(engine_deleted(&bench), json!(["s1"]));

    // Or after the folder got its other name, as `flab conversations` finds it.
    let second = start(&server, &format!("Second {SECRET}"), "b");
    ready(&server, &second);
    server.get(&format!("/api/conversations/search?text={SECRET}"));
    let folder = bench.talk_dir(&second);
    wait_until("the runner", || !talk::has_runner(&folder).unwrap());
    talk::say(&folder, &by, None, vec![What::Delete {}]).unwrap();
    let moved = bench
        .data()
        .join("conversations")
        .join(format!(".delete-{second}"));
    fs::rename(&folder, &moved).unwrap();
    server.stop();
    bench.flab(&["conversations"]);
    assert!(!moved.exists());
    assert_eq!(files_with(&bench.data(), SECRET), Vec::<PathBuf>::new());
    let journal = journal(&bench);
    for id in [&first, &second] {
        let lines = journal.lines().filter(|line| line.contains(id.as_str()));
        assert_eq!(lines.count(), 1, "{journal}");
    }
}

#[test]
fn links_in_the_folder_are_removed_and_never_followed() {
    let bench = Bench::talking(&answers(2));
    let server = bench.serve();
    let own = start(&server, "First", "a");
    ready(&server, &own);
    bench.write("outside/deep/kept", "kept");
    let folder = bench.talk_dir(&own);
    symlink(bench.path("outside"), folder.join("files/to-folder")).unwrap();
    symlink(
        bench.path("outside/deep/kept"),
        folder.join("files/to-file"),
    )
    .unwrap();
    symlink(bench.path("outside"), folder.join("engine/more")).unwrap();
    delete_it(&server, &own);
    is_gone(&bench, &server, &own);
    let kept = fs::read_to_string(bench.path("outside/deep/kept")).unwrap();
    assert_eq!(kept, "kept");

    // A folder that somebody replaced with a link stays, and so does what it leads to.
    let second = start(&server, "Second", "b");
    ready(&server, &second);
    let folder = bench.talk_dir(&second);
    wait_until("the runner", || !talk::has_runner(&folder).unwrap());
    let away = bench.path("away");
    fs::rename(&folder, &away).unwrap();
    symlink(&away, &folder).unwrap();
    let (status, answer) = delete(&server, &second, None);
    assert!(status >= 400, "{answer}");
    assert!(away.join("said.jsonl").is_file());
}

/// A conversation in a private copy, in which the engine changed something.
fn with_copy(bench: &Bench, server: &Server) -> String {
    let new = json!({"text": "Change it", "key": "a", "product": "shop"});
    let own = id(&server.post("/api/conversations", &new));
    ready(server, &own);
    wait_until("the runner", || {
        !talk::has_runner(&bench.talk_dir(&own)).unwrap()
    });
    own
}

fn changes() -> Value {
    json!([[
        {"run": "echo changed > greeting.txt; echo new > added.txt; echo noise.log > .gitignore; \
                 echo x > noise.log"},
        {"say": "Done"},
    ]])
}

#[test]
fn removing_the_copy_names_the_changes_and_keeps_them_as_a_patch() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let folder = bench.talk_dir(&own);
    let before = bench.git("shop", &["status", "--porcelain", "--untracked-files=all"]);
    let branches = bench.git("shop", &["for-each-ref"]);

    let (status, look) = remove_copy(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    let copy = &look["loses"]["copy"];
    let paths: Vec<_> = copy["files"].as_array().unwrap().iter().collect();
    for wanted in ["greeting.txt", "added.txt"] {
        assert!(paths.iter().any(|one| one["path"] == wanted), "{look}");
    }
    assert_eq!(copy["ignored"], json!(["noise.log"]), "{look}");
    assert!(folder.join("worktree").is_dir());

    // The copy changes after the look, so it asks again.
    fs::write(folder.join("worktree/server.key"), "later\n").unwrap();
    let (_, again) = remove_copy(&server, &own, Some(&look["sure"]));
    assert_eq!(again["changed"], true, "{again}");
    // The patch has it, so the look says what it usually is.
    let files = again["loses"]["copy"]["files"].as_array().unwrap();
    let private: Vec<_> = files.iter().filter(|one| one["private"] == true).collect();
    assert_eq!(private.len(), 1, "{again}");
    assert_eq!(private[0]["path"], "server.key");
    assert!(folder.join("worktree").is_dir());

    let (status, done) = remove_copy(&server, &own, Some(&again["sure"]));
    assert_eq!((status, &done["done"]), (200, &json!(true)), "{done}");
    for gone in [
        "worktree",
        "repo.git",
        ".removed-worktree",
        ".removed-repo.git",
    ] {
        assert!(!folder.join(gone).exists(), "{gone}");
    }
    let now = server.get(&format!("/api/conversations/{own}"));
    assert_eq!(now["closing"], "remove_copy");
    assert_eq!(now["copy_removed"]["files"], 4, "{now}");
    // The patch has everything, and applies to the commit that the copy was made from.
    let diff = now["kept_diff"]["id"].as_str().unwrap();
    let (conversation, rest) = diff.split_once('/').unwrap();
    let read = server.get(&format!("/api/runs/{conversation}/evidence/{rest}"));
    let patch = read["patch"].as_str().unwrap();
    assert!(
        patch.contains("+later") && patch.contains("+changed"),
        "{patch}"
    );
    bench.git(
        "shop",
        &[
            "apply",
            "--check",
            folder.join("removed-copy.diff").to_str().unwrap(),
        ],
    );
    assert_eq!(
        bench.git("shop", &["status", "--porcelain", "--untracked-files=all"]),
        before
    );
    assert_eq!(bench.git("shop", &["for-each-ref"]), branches);
    // It can be read, and not gone on with.
    let entries = server.get(&format!("/api/conversations/{own}/entries"));
    assert!(entries.to_string().contains("Done"));
    for (path, body) in [
        ("messages", json!({"text": "Go on", "key": "z"})),
        ("branch", json!({})),
        ("change", json!({"model": "other"})),
    ] {
        let path = format!("/api/conversations/{own}/{path}");
        let (status, answer) = server.request("POST", &path, Some(&body));
        assert_eq!(status, 409, "{answer}");
    }
    let (status, _) = remove_copy(&server, &own, None);
    assert_eq!(status, 409);
    delete_it(&server, &own);
    is_gone(&bench, &server, &own);
}

#[test]
fn a_copy_that_was_replaced_by_a_link_is_left_alone() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let folder = bench.talk_dir(&own);
    bench.write("outside/deep/kept", "kept");
    let away = bench.path("away");
    fs::rename(folder.join("worktree"), &away).unwrap();
    symlink(bench.path("outside"), folder.join("worktree")).unwrap();
    let (status, answer) = remove_copy(&server, &own, None);
    assert_eq!(status, 409, "{answer}");
    assert!(folder.join("repo.git").is_dir());
    // All of the conversation can still go, and the link with it.
    let done = delete_it(&server, &own);
    assert_eq!(done["done"], true);
    assert!(bench.path("outside/deep/kept").is_file());
    assert!(away.join("greeting.txt").is_file());
}

#[test]
fn what_was_made_from_a_conversation_stays() {
    let bench = Bench::talking(&answers(1));
    let server = bench.serve();
    let own = start(&server, "Make this", "a");
    ready(&server, &own);
    let new = json!({"make": "work", "title": "From it", "wrote": "person", "key": "k"});
    let made = server.post(&format!("/api/conversations/{own}/next"), &new);
    let work = made["work"]["id"].as_str().unwrap().to_owned();
    let (_, look) = delete(&server, &own, None);
    assert_eq!(look["loses"]["work"], 1, "{look}");
    let item = server.get(&format!("/api/work/{work}"));
    assert_eq!(item["source"]["gone"], Value::Null, "{item}");
    delete_it(&server, &own);
    let item = server.get(&format!("/api/work/{work}"));
    assert_eq!(item["source"]["id"], own.as_str());
    assert_eq!(item["source"]["gone"], true, "{item}");
}

/// Removes the copy, after looking.
fn remove_it(server: &Server, conversation: &str) -> Value {
    let (status, look) = remove_copy(server, conversation, None);
    assert_eq!(status, 200, "{look}");
    let (status, done) = remove_copy(server, conversation, Some(&look["sure"]));
    assert_eq!((status, &done["done"]), (200, &json!(true)), "{done}");
    done
}

fn git(rest: &str) -> String {
    format!("git -c user.name=engine -c user.email=engine@example.com {rest}")
}

#[test]
fn what_no_patch_of_the_files_has_is_named_and_never_called_nothing() {
    let commit = |file: &str, title: &str| {
        let commit = git(&format!("commit -qm '{title}'"));
        format!("echo x > {file}; git add {file}; {commit}")
    };
    let script = [
        commit("a", "Dropped work"),
        "git checkout -qb other HEAD~1".to_owned(),
        commit("b", "On another branch"),
        "git checkout -q --detach HEAD~1".to_owned(),
        format!(
            "echo aside > greeting.txt; {}",
            git("stash push -qm 'Set aside'")
        ),
        // Only staged: the file is as it was again.
        "echo staged > greeting.txt; git add greeting.txt; echo hello > greeting.txt".to_owned(),
        // One that looks like the commit that Flab makes for what was taken along.
        git("commit -q --allow-empty -m \"Your changes that weren't committed\""),
        "git checkout -q --detach HEAD~1".to_owned(),
        // A submodule with work in it that isn't committed.
        "mkdir -p sub && cd sub && git init -q && echo work > work".to_owned(),
    ];
    let steps: Vec<_> = script.iter().map(|one| json!({"run": one})).collect();
    let bench = Bench::talking(&json!([steps]));
    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    let link = format!("160000,{commit},sub");
    bench.git("shop", &["update-index", "--add", "--cacheinfo", &link]);
    let named = ["-c", "user.name=p", "-c", "user.email=p@example.com"];
    bench.git(
        "shop",
        &[&named[..], &["commit", "-qm", "A submodule"]].concat(),
    );
    let server = bench.serve();
    let own = with_copy(&bench, &server);

    let (status, look) = remove_copy(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    let copy = &look["loses"]["copy"];
    assert_eq!(copy["files"], json!([]), "{look}");
    assert_eq!(copy["repositories"], json!(["sub"]), "{look}");
    let mut commits: Vec<_> = copy["commits"].as_array().unwrap().iter().collect();
    commits.sort_by_key(|one| one.as_str());
    let taken = "Your changes that weren't committed";
    assert_eq!(
        commits,
        ["Dropped work", "On another branch (branch other)", taken],
        "{look}"
    );
    let stashes = copy["stashes"].as_array().unwrap();
    assert_eq!(stashes.len(), 1, "{look}");
    assert!(
        stashes[0].as_str().unwrap().ends_with("Set aside"),
        "{look}"
    );
    assert_eq!(copy["unsure"], Value::Null, "{look}");
    // The same for deleting all of it.
    let (_, all) = delete(&server, &own, None);
    assert_eq!(
        all["loses"]["copy"]["repositories"],
        json!(["sub"]),
        "{all}"
    );

    // One more stash after the look, and it asks again.
    let folder = bench.talk_dir(&own).join("worktree");
    fs::write(folder.join("greeting.txt"), "more\n").unwrap();
    bench.git(
        folder.to_str().unwrap(),
        &[&named[..], &["stash", "push", "-q"]].concat(),
    );
    let (_, again) = remove_copy(&server, &own, Some(&look["sure"]));
    assert_eq!(again["changed"], true, "{again}");
}

#[test]
fn a_removal_that_goes_on_later_keeps_the_patch_that_was_made() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let folder = bench.talk_dir(&own);
    server.stop();
    // As if Flab was stopped after it moved the copy away, and something wrote into its place.
    talk::say(&folder, &Asker::page(None), None, vec![What::RemoveCopy {}]).unwrap();
    fs::create_dir(folder.join(".removing")).unwrap();
    for name in ["worktree", "repo.git"] {
        fs::rename(folder.join(name), folder.join(".removing").join(name)).unwrap();
    }
    fs::create_dir(folder.join("worktree")).unwrap();
    fs::write(folder.join("worktree/intruder"), "intruder\n").unwrap();
    bench.flab(&["conversations"]);
    let patch = fs::read_to_string(folder.join("removed-copy.diff")).unwrap();
    assert!(
        patch.contains("+changed") && !patch.contains("intruder"),
        "{patch}"
    );
    assert!(!folder.join(".removing").exists());

    // Or after the patch was finished, with a part of the copy still there.
    fs::create_dir_all(folder.join(".removing/worktree")).unwrap();
    fs::write(folder.join(".removing/worktree/half"), "half\n").unwrap();
    bench.flab(&["conversations"]);
    assert_eq!(
        fs::read_to_string(folder.join("removed-copy.diff")).unwrap(),
        patch
    );
    assert!(!folder.join(".removing").exists());
}

#[test]
fn who_asks_again_hears_what_became_of_a_removal() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let folder = bench.talk_dir(&own);
    remove_it(&server, &own);
    // As if a part of it is still there, such as after a restart.
    fs::create_dir_all(folder.join(".removing/worktree")).unwrap();
    fs::write(folder.join(".removing/worktree/half"), "half\n").unwrap();
    // Who only reads the conversation sees that it isn't all gone, and changes nothing.
    let path = format!("/api/conversations/{own}");
    assert_eq!(server.get(&path)["copy_removed"]["unfinished"], true);
    assert!(folder.join(".removing").exists());
    let start = server.events(None).next().cursor;
    let (status, answer) = remove_copy(&server, &own, None);
    assert_eq!((status, &answer["done"]), (200, &json!(true)), "{answer}");
    assert!(!folder.join(".removing").exists());
    // Whoever shows the conversation hears that the last file is gone.
    let mut events = server.events(Some(&start));
    assert_eq!(events.next_of("conversation.changed").about, own);
    // Then nothing is left to be done, and the conversation says since when.
    let (status, answer) = remove_copy(&server, &own, None);
    assert_eq!(status, 409, "{answer}");
    let one = server.get(&path);
    assert!(one["copy_removed"]["at"].is_string(), "{one}");
    assert_eq!(one["copy_removed"]["unfinished"], Value::Null, "{one}");
}

#[test]
fn nothing_is_written_through_a_link_that_lies_in_the_folder() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let folder = bench.talk_dir(&own);
    let names = [
        ".copy-removed.new",
        "removed-copy.partial",
        "removed-copy.index",
        "removed-copy.diff",
        "copy-removed.tmp",
    ];
    for name in names {
        bench.write(&format!("outside/{name}"), "kept");
        symlink(bench.path("outside").join(name), folder.join(name)).unwrap();
    }
    remove_it(&server, &own);
    for name in names {
        let kept = fs::read_to_string(bench.path("outside").join(name)).unwrap();
        assert_eq!(kept, "kept", "{name}");
    }
    let patch = folder.join("removed-copy.diff");
    assert!(fs::symlink_metadata(&patch).unwrap().is_file());
}

#[test]
fn the_files_of_a_conversation_without_a_product_are_named_and_counted() {
    let bench = Bench::talking(&json!([[{"run": "echo r > report.txt"}, {"say": "Done"}]]));
    let server = bench.serve();
    let own = start(&server, "Write a report", "a");
    ready(&server, &own);
    wait_until("the runner", || {
        !talk::has_runner(&bench.talk_dir(&own)).unwrap()
    });
    let (_, look) = delete(&server, &own, None);
    assert_eq!(look["loses"]["own_files"], json!(["report.txt"]), "{look}");
    fs::write(bench.talk_dir(&own).join("files/later.txt"), "later").unwrap();
    let (_, again) = delete(&server, &own, Some(&look["sure"]));
    assert_eq!(
        (&again["done"], &again["changed"]),
        (&json!(false), &json!(true)),
        "{again}"
    );
    assert_eq!(
        again["loses"]["own_files"],
        json!(["later.txt", "report.txt"])
    );
}

#[test]
fn a_stray_folder_of_a_deletion_is_left_alone() {
    let bench = Bench::talking(&answers(1));
    let server = bench.serve();
    let own = start(&server, "Stays", "a");
    ready(&server, &own);
    let all = bench.data().join("conversations");
    // One of a conversation that exists, and one that nothing says was deleted.
    for id in [own.as_str(), "abcdefgh"] {
        let stray = all.join(format!(".delete-{id}"));
        fs::create_dir(&stray).unwrap();
        fs::write(stray.join("something"), "x").unwrap();
    }
    let stays = json!({"left": [{"path": "worktree/theirs", "why": "Operation not permitted"}]});
    fs::write(all.join(".delete-abcdefgh/left.json"), stays.to_string()).unwrap();
    bench.flab(&["conversations"]);
    for id in [own.as_str(), "abcdefgh"] {
        assert!(
            all.join(format!(".delete-{id}/something")).is_file(),
            "{id}"
        );
    }
    assert!(!journal(&bench).contains("conversation.deleted"));
    let list = server.get("/api/conversations");
    assert_eq!(list["left"][0]["id"], "abcdefgh", "{list}");
    assert_eq!(
        list["left"][0]["left"][0]["path"], "worktree/theirs",
        "{list}"
    );
}

#[test]
fn several_deletions_at_once_are_told_that_it_is_being_deleted() {
    let bench = Bench::talking(&answers(8));
    let server = bench.serve();
    for round in 0..8 {
        let own = start(&server, &format!("Round {round}"), &format!("r{round}"));
        ready(&server, &own);
        let (_, look) = delete(&server, &own, None);
        let answers: Vec<_> = std::thread::scope(|scope| {
            let all: Vec<_> = (0..6)
                .map(|_| scope.spawn(|| delete(&server, &own, Some(&look["sure"]))))
                .collect();
            all.into_iter().map(|one| one.join().unwrap()).collect()
        });
        for (status, answer) in &answers {
            assert!(matches!(status, 200 | 404 | 409), "{status} {answer}");
        }
        is_gone(&bench, &server, &own);
    }
}

#[test]
fn what_flab_did_not_put_into_the_folder_is_named_and_so_are_commits_without_files() {
    let commit = git("commit -q --allow-empty -m 'Only in the repository'");
    let script = format!("{commit}; git worktree add -q ../feature; cd ..; rm -rf worktree");
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done"}]]));
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let (status, look) = delete(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    assert_eq!(look["loses"]["others"], json!(["feature/"]), "{look}");
    let copy = &look["loses"]["copy"];
    assert_eq!(
        copy["commits"],
        json!(["Only in the repository (branch feature)"]),
        "{look}"
    );
    fs::write(bench.talk_dir(&own).join("feature/later"), "later").unwrap();
    let (_, again) = delete(&server, &own, Some(&look["sure"]));
    assert_eq!(again["changed"], true, "{again}");
}

#[test]
fn a_link_in_place_of_the_own_folder_is_named_and_not_what_it_leads_to() {
    let bench = Bench::talking(&json!([[{"say": "Done"}]]));
    let server = bench.serve();
    let own = start(&server, "Write a report", "a");
    ready(&server, &own);
    wait_until("the runner", || {
        !talk::has_runner(&bench.talk_dir(&own)).unwrap()
    });
    bench.write("outside/theirs", "kept");
    let files = bench.talk_dir(&own).join("files");
    fs::remove_dir_all(&files).unwrap();
    symlink(bench.path("outside"), &files).unwrap();
    let (_, look) = delete(&server, &own, None);
    assert_eq!(look["loses"]["own_files"], json!(["files"]), "{look}");
}

#[test]
fn what_cannot_be_read_is_not_taken_for_nothing() {
    let pack = "chmod 000 \"$(git rev-parse --git-common-dir)/objects/pack\"";
    let bench = Bench::talking(&json!([[{"run": pack}, {"say": "Done"}]]));
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let (status, look) = delete(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    let unsure = look["loses"]["copy"]["unsure"].as_str();
    assert!(
        unsure.is_some_and(|why| why.contains("objects/pack")),
        "{look}"
    );
    let pack = bench.talk_dir(&own).join("repo.git/objects/pack");
    fs::set_permissions(pack, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn a_look_at_a_copy_of_a_partial_clone_contacts_nobody() {
    let commit = git("commit -q --allow-empty -m 'Made here'");
    let bench = Bench::talking(&json!([[{"run": commit}, {"say": "Done"}]]));
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    // As a clone that fetches what it lacks. Whoever it asks leaves a mark.
    let shop = bench.path("shop").display().to_string();
    let asked = bench.path("asked");
    let pack = format!("touch {}; git-upload-pack", asked.display());
    for (key, value) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialclone", "origin"),
        ("remote.origin.url", shop.as_str()),
        ("remote.origin.promisor", "true"),
        ("remote.origin.uploadpack", pack.as_str()),
    ] {
        bench.git("shop", &["config", key, value]);
    }
    let (status, look) = delete(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    assert_eq!(
        look["loses"]["copy"]["commits"],
        json!(["Made here"]),
        "{look}"
    );
    assert!(!asked.exists());
}

#[test]
fn looking_at_what_is_staged_runs_nothing_of_a_repository_inside() {
    let dir = tempfile::tempdir().unwrap();
    let ran = dir.path().join("ran");
    // A filter of the inner repository, and a file of the same size with an older time, so that
    // only running the filter can tell whether it changed.
    let inner = [
        "git init -q sub && cd sub && echo abc > f && git add f",
        &git("commit -qm inner"),
        &format!("git config filter.x.clean 'touch {}; cat'", ran.display()),
        "echo 'f filter=x' > .git/info/attributes && touch -d 2001-01-01 f && cd ..",
        "git add sub && echo beside > beside && git add beside",
    ];
    let script = inner.join(" && ");
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done"}]]));
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    assert!(!ran.exists(), "making it ran the filter");
    let (status, look) = delete(&server, &own, None);
    assert_eq!(status, 200, "{look}");
    let copy = &look["loses"]["copy"];
    assert_eq!(copy["repositories"], json!(["sub"]), "{look}");
    assert_eq!(copy["unsure"], Value::Null, "{look}");
    assert!(!ran.exists(), "the look ran the filter");
    // The trap is real: without the option, Git goes in there and runs it.
    let worktree = bench.talk_dir(&own).join("worktree");
    bench.git(worktree.to_str().unwrap(), &["diff-files", "--name-only"]);
    assert!(ran.exists());
}

#[test]
fn the_map_offers_no_message_to_a_conversation_whose_copy_is_gone() {
    let bench = Bench::talking(&changes());
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    let path = format!("/api/conversations/{own}");
    let main = |server: &Server| server.get(&path)["agents"][0].clone();
    assert_eq!(main(&server)["can"], json!(["message"]));
    remove_it(&server, &own);
    let now = main(&server);
    assert_eq!(now["can"], json!([]), "{now}");
    let why = now["cannot"]["message"].as_str().unwrap();
    assert!(why.contains("copy was removed"), "{now}");
    assert_eq!(now["cannot"]["wake"], why);
}

/// As Claude Code does with `EnterWorktree`: in the private repository, where nobody would look.
#[test]
fn work_in_other_working_copies_is_named_before_it_is_deleted() {
    let bench = Bench::talking(&json!([]));
    let at = "../repo.git/.claude/worktrees";
    let add = |name: &str| format!("git worktree add -q -b {name} {at}/{name}");
    let commit = |name: &str, title: &str| {
        format!("git -C {at}/{name} commit -q --allow-empty -m '{title}'")
    };
    let script = [
        add("changed"),
        format!("echo new > {at}/changed/note"),
        add("committed"),
        commit("committed", "Only committed"),
        add("both"),
        commit("both", "One of both"),
        format!("echo more >> {at}/both/greeting.txt"),
        add("gone"),
        commit("gone", "Its folder is gone"),
        format!("rm -rf {at}/gone"),
        add("locked"),
        format!("echo kept > {at}/locked/held"),
        format!("git worktree lock {at}/locked"),
        add("theirs"),
        commit("theirs", "The person has it too"),
        format!("git push -q '{}' theirs", bench.path("shop").display()),
        // Nothing in it that could be lost.
        add("clean"),
        "git tag -a v1 -m 'Notes of the release'".to_owned(),
        // What is only staged, outside of what is removed, and in one that was moved.
        "git worktree add -q -b out ../../../outside".to_owned(),
        "(cd ../../../outside && echo staged > s && git add s && echo other > s)".to_owned(),
        add("before"),
        format!("(cd {at}/before && echo staged > t && git add t && echo other > t)"),
        format!("mv {at}/before {at}/moved"),
    ]
    .join(" && ");
    bench.change_settings(|settings| {
        let turns = json!([[{"run": script}, {"say": "Done"}]]);
        settings["engines"]["opencode"][2] = turns.to_string().into();
    });
    let server = bench.serve();
    let own = with_copy(&bench, &server);
    // Where it works is said, with a command that brings the commits.
    let shown = server.get(&format!("/api/conversations/{own}"));
    let elsewhere = shown["elsewhere"].as_array().unwrap();
    let one = elsewhere
        .iter()
        .find(|one| one["folder"].as_str().unwrap().ends_with("/committed"))
        .unwrap_or_else(|| panic!("{shown}"));
    // It moves nothing of the person's, not even a branch that could move forward to it.
    let base = bench.git("shop", &["rev-parse", "HEAD"]);
    bench.git("shop", &["branch", "committed", &base]);
    let ran = bench
        .command("sh")
        .args(["-c", one["get"].as_str().unwrap()])
        .output()
        .unwrap();
    assert!(ran.status.success(), "{ran:?}");
    assert_eq!(bench.git("shop", &["rev-parse", "committed"]), base);
    let got = bench.git(
        "shop",
        &[
            "for-each-ref",
            "--format=%(refname) %(contents:subject)",
            &format!("refs/heads/flab/{own}/"),
        ],
    );
    assert!(
        got.starts_with(&format!("refs/heads/flab/{own}/committed-")),
        "{got}"
    );
    assert!(got.ends_with(" Only committed"), "{got}");
    // Nothing else came with it, such as a tag of the copy.
    assert_eq!(bench.git("shop", &["tag"]), "");
    let got = got.split(' ').next().unwrap().to_owned();
    bench.git("shop", &["update-ref", "-d", &got]);
    bench.git("shop", &["branch", "-q", "-D", "committed"]);
    for look in [
        remove_copy(&server, &own, None),
        delete(&server, &own, None),
    ] {
        let (status, look) = look;
        assert_eq!(status, 200, "{look}");
        let copy = &look["loses"]["copy"];
        assert_eq!(copy["unsure"], Value::Null, "{look}");
        let inside = "repo.git/.claude/worktrees";
        let named = json!([
            format!("{inside}/both/greeting.txt"),
            format!("{inside}/changed/note"),
            format!("{inside}/locked/held"),
        ]);
        assert_eq!(copy["worktrees"], named, "{look}");
        assert_eq!(copy["tags"], json!(["v1: Notes of the release"]), "{look}");
        let staged = copy["staged"].as_array().unwrap();
        let staged: Vec<_> = staged.iter().filter_map(Value::as_str).collect();
        assert_eq!(staged.len(), 2, "{look}");
        assert!(
            staged.iter().any(|one| one.ends_with("/outside/s")),
            "{look}"
        );
        assert!(
            staged.iter().any(|one| one.ends_with("/before/t")),
            "{look}"
        );
        let mut commits: Vec<_> = copy["commits"].as_array().unwrap().iter().collect();
        commits.sort_by_key(|one| one.as_str());
        assert_eq!(
            commits,
            [
                "Its folder is gone (branch gone)",
                "One of both (branch both)",
                "Only committed (branch committed)",
            ],
            "{look}"
        );
    }
}

#[test]
fn flabs_own_files_are_not_said_to_be_somebody_elses() {
    let bench = Bench::talking(&answers(1));
    bench.change_settings(|settings| {
        // The engine asks Flab's server for its operations, which notes that in the folder.
        let engine = settings["engines"]["opencode"].as_array_mut().unwrap();
        engine.push(json!("list:0"));
        // It is still there when the test looks.
        settings["idle_minutes"] = json!(0.1);
    });
    let server = bench.serve();
    let own = start(&server, "Go", "a");
    ready(&server, &own);
    let folder = bench.talk_dir(&own);
    let notes = || {
        let all = fs::read_dir(&folder).unwrap();
        all.filter(|one| {
            let name = one.as_ref().unwrap().file_name();
            name.to_string_lossy().starts_with("listed-")
        })
        .count()
    };
    assert_eq!(notes(), 1);
    let (_, look) = delete(&server, &own, None);
    assert_eq!(look["loses"]["others"], Value::Null, "{look}");

    // A person's file with a name like it is named.
    let theirs = folder.join("listed-0123456789abcdef");
    fs::write(&theirs, "0".repeat(64)).unwrap();
    let (_, named) = delete(&server, &own, None);
    assert_eq!(
        named["loses"]["others"],
        json!(["listed-0123456789abcdef"]),
        "{named}"
    );
    fs::remove_file(&theirs).unwrap();

    // The engine ends, and its note goes with it. That doesn't turn down a press.
    wait_until("the runner", || !talk::has_runner(&folder).unwrap());
    assert_eq!(notes(), 0);
    let (_, done) = delete(&server, &own, Some(&look["sure"]));
    assert_eq!(done["done"], true, "{done}");
}
