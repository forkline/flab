//! The change of each turn and of a conversation, from trees of Flab's own: what is in them, that
//! nothing the agent wrote runs for them, and that nothing changes in the person's repository.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

use flab_runner::talk::{self, Changes, Long, Place};
use serde_json::json;

use crate::agents::status;
use crate::bench::{Bench, changed, report, snapshot, wait_until};
use crate::talk::Chat;

/// The person's own repository.
fn folder(bench: &Bench) -> Place {
    Place::Folder {
        path: bench.repository(),
        commit: None,
        changed: Vec::new(),
        flab: false,
    }
}

/// A conversation in a place, with a list of turns for the scripted engine.
fn chat(bench: Bench, place: Place, script: &serde_json::Value) -> Chat {
    let command = bench.engine(script);
    Chat::with(bench, command, None, place)
}

fn turn(chat: &Chat, text: &str) {
    chat.say(text);
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
}

fn changes(chat: &Chat, turn: Option<u32>) -> Changes {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(talk::changes(&chat.dir(), turn)).unwrap()
}

fn named(changes: &Changes) -> Vec<String> {
    let files = changes.files.iter();
    files
        .map(|file| format!("{} {}", file.change, file.path))
        .collect()
}

fn patch(chat: &Chat, changes: &Changes) -> String {
    let id = changes.patch.as_deref().expect("there is a patch");
    let name = id.strip_prefix("changes/").unwrap();
    match talk::evidence(&chat.dir(), "changes", name).unwrap() {
        Long::Change(patch) => patch,
        other => panic!("{other:?}"),
    }
}

/// All that the trees hold.
fn kept(chat: &Chat) -> String {
    let output = Command::new("git")
        .arg("--git-dir")
        .arg(chat.dir().join("trees.git"))
        .args(["cat-file", "--batch-all-objects", "--batch"])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Sets all that would write `marker` if Git ran anything of this repository.
fn trap(bench: &Bench, repository: &Path, marker: &Path) {
    let script = repository.join(".git/trap");
    let run = format!("#!/bin/sh\ntouch '{}'\ncat\n", marker.display());
    let mut scripts = vec![script.clone()];
    fs::create_dir_all(repository.join(".git/hooks")).unwrap();
    for hook in [
        "post-index-change",
        "reference-transaction",
        "pre-auto-gc",
        "post-checkout",
        "fsmonitor-watchman",
    ] {
        scripts.push(repository.join(".git/hooks").join(hook));
    }
    for script in scripts {
        fs::write(&script, &run).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let script = script.display().to_string();
    for name in [
        "core.fsmonitor",
        "filter.trap.clean",
        "filter.trap.smudge",
        "filter.trap.process",
        "diff.trap.textconv",
        "diff.trap.command",
        "diff.external",
    ] {
        let mut config = bench.command("git");
        config.current_dir(repository);
        let status = config.args(["config", name, &script]).status().unwrap();
        assert!(status.success());
    }
    fs::write(
        repository.join(".gitattributes"),
        "* filter=trap diff=trap\n",
    )
    .unwrap();
}

#[test]
fn a_turn_has_its_change_and_nothing_of_the_folder_runs() {
    let bench = Bench::new();
    let repository = bench.repository();
    fs::write(repository.join(".gitignore"), ".env\nbuild/\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Ignore"]);
    fs::write(repository.join(".env"), "PASSWORD=hunter2\n").unwrap();
    fs::create_dir(repository.join("build")).unwrap();
    fs::create_dir_all(bench.path("outside")).unwrap();
    fs::write(bench.path("outside/secret"), "TOP SECRET\n").unwrap();
    bench.git(&["init", "--quiet", "nested"]);
    let marker = bench.path("ran");
    trap(&bench, &repository.join("nested"), &marker);
    trap(&bench, &repository, &marker);
    let before = snapshot(&repository.join(".git"));
    let script = json!([[{"run": "echo changed > greeting.txt; echo new > new.txt; \
        printf 'a\\0b' > bin; head -c 6000000 /dev/zero > big; echo x > \"$(printf 'odd\\377name')\"; \
        ln -s ../outside/secret way; echo PASSWORD=other >> .env; echo built > build/out; \
        echo inner > nested/inner"}]]);
    let place = folder(&bench);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");

    assert!(!marker.exists(), "something of the folder ran");
    let after = snapshot(&repository.join(".git"));
    assert_eq!(changed(&before, &after), Vec::<String>::new());

    let first = changes(&chat, Some(1));
    assert_eq!(first.missing, None);
    assert_eq!(
        named(&first),
        [
            "added big",
            "added bin",
            "changed greeting.txt",
            "added new.txt",
            "added odd\u{fffd}name",
            "added way",
        ]
    );
    let big = &first.files[0];
    assert!(big.not_shown);
    assert!(first.files[1].binary);
    let greeting = &first.files[2];
    assert_eq!((greeting.added, greeting.removed), (Some(1), Some(1)));
    let left: Vec<_> = first.left_out.iter().map(|one| one.path.as_str()).collect();
    assert_eq!(left, ["nested/", "big"]);
    let patch = patch(&chat, &first);
    assert!(patch.contains("-hello\n+changed\n"), "{patch}");
    assert!(patch.contains("+../outside/secret"), "{patch}");

    let kept = kept(&chat);
    for secret in ["TOP SECRET", "hunter2", "PASSWORD=other", "built\n"] {
        assert!(!kept.contains(secret), "{secret} was kept");
    }
    assert!(!marker.exists(), "something of the folder ran");
}

#[test]
fn a_private_copy_counts_from_what_it_began_with() {
    let bench = Bench::new();
    let repository = bench.repository();
    fs::write(repository.join(".gitignore"), ".env\n").unwrap();
    fs::write(repository.join("old.txt"), "old\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Old"]);
    fs::write(repository.join("greeting.txt"), "mine\n").unwrap();
    fs::write(repository.join(".env"), "PASSWORD=hunter2\n").unwrap();
    let place = Place::Copy {
        repository: repository.clone(),
        commit: bench.ask_git(&["rev-parse", "HEAD"]),
        taken: vec!["greeting.txt".to_owned()],
        included: vec![".env".to_owned()],
    };
    let before = snapshot(&repository);
    let script = json!([
        [{"run": "echo fixed > greeting.txt; git commit --quiet --all -m Fix"}],
        [{"run": "rm old.txt; echo two > second.txt; echo PASSWORD=other >> .env"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");

    let first = changes(&chat, Some(1));
    assert_eq!(named(&first), ["changed greeting.txt"]);
    let first = patch(&chat, &first);
    assert!(first.contains("-mine\n+fixed\n"), "{first}");

    let second = changes(&chat, Some(2));
    assert_eq!(named(&second), ["removed old.txt", "added second.txt"]);
    assert!(patch(&chat, &second).contains("-old\n"));

    let all = changes(&chat, None);
    assert_eq!(
        named(&all),
        [
            "changed greeting.txt",
            "removed old.txt",
            "added second.txt"
        ]
    );
    assert_eq!(all.notes, Vec::<String>::new());
    assert!(!kept(&chat).contains("PASSWORD"));
    assert_eq!(
        changed(&before, &snapshot(&repository)),
        Vec::<String>::new()
    );
}

/// The person commits something else in place of the last commit.
fn amend(bench: &Bench, greeting: &str) {
    fs::write(bench.repository().join("greeting.txt"), greeting).unwrap();
    bench.git(&["commit", "--quiet", "--all", "--amend", "--message=Again"]);
}

fn collect(bench: &Bench) {
    bench.git(&["reflog", "expire", "--expire=now", "--all"]);
    bench.git(&["gc", "--quiet", "--prune=now"]);
}

#[test]
fn what_the_person_changes_between_two_turns_is_marked_and_kept() {
    let bench = Bench::new();
    let place = folder(&bench);
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": "echo b > b.txt"}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    amend(&chat.bench, "person\n");
    // A runner of its own, which reads the old commit while the repository still has it.
    turn(&chat, "Second");
    collect(&chat.bench);

    let second = changes(&chat, Some(2));
    assert_eq!(named(&second), ["added b.txt"]);
    assert!(second.notes[0].contains("while no turn ran"), "{second:?}");

    let all = changes(&chat, None);
    assert_eq!(all.missing, None);
    assert_eq!(
        named(&all),
        ["added a.txt", "added b.txt", "changed greeting.txt"]
    );
    let between: Vec<_> = all.files.iter().map(|file| file.between_turns).collect();
    assert_eq!(between, [false, false, true]);
    assert!(patch(&chat, &all).contains("-hello\n+person\n"));
}

#[test]
fn what_git_removed_cant_be_shown_and_nothing_else_fails() {
    let bench = Bench::new();
    let place = folder(&bench);
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": "echo b > b.txt"}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    amend(&chat.bench, "person\n");
    collect(&chat.bench);
    turn(&chat, "Second");

    let all = changes(&chat, None);
    assert!(
        all.missing.as_deref().unwrap().contains("can't be shown"),
        "{all:?}"
    );
    assert_eq!(all.patch, None);
    assert_eq!(all.files.len(), 3);
    for number in [1, 2] {
        let one = changes(&chat, Some(number));
        assert_eq!(one.missing, None);
        assert_eq!(one.files.len(), 1);
    }
}

#[test]
fn a_turn_that_was_stopped_has_what_it_had_done() {
    let bench = Bench::new();
    let place = folder(&bench);
    let written = bench.repository().join("a.txt");
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}, "hang"]]));
    chat.say("First");
    let runner = chat.runner("0.1");
    wait_until("the file", || written.exists());
    chat.stop();
    report(runner);

    let first = changes(&chat, Some(1));
    assert_eq!(named(&first), ["added a.txt"], "{first:?}");
}

#[test]
fn what_agents_write_after_the_turn_belongs_to_it() {
    let bench = Bench::new();
    let place = folder(&bench);
    let go = bench.path("go");
    let script = json!([[
        status("a", "s1", "running"), "end_turn", {"until_exists": go},
        {"run": "echo late > late.txt"}, status("a", "s1", "completed"),
    ]]);
    let chat = chat(bench, place, &script);
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("tree.kept", 2);
    fs::write(go, "").unwrap();
    report(runner);

    assert_eq!(chat.bench.events_of("tree.kept")[1]["busy"], true);
    assert_eq!(named(&changes(&chat, Some(1))), ["added late.txt"]);
}

#[test]
fn a_turn_from_before_there_were_trees_says_so() {
    let bench = Bench::new();
    let place = folder(&bench);
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": "echo b > b.txt"}]]);
    let chat = chat(bench, place, &script);
    let none = changes(&chat, None);
    assert_eq!(
        none.missing.as_deref(),
        Some("no tree was kept for this conversation")
    );
    turn(&chat, "First");
    let record = chat.dir().join("events.jsonl");
    let lines = fs::read_to_string(&record).unwrap();
    let older = lines
        .split_inclusive('\n')
        .filter(|line| !line.contains(r#""type":"tree."#));
    fs::write(&record, older.collect::<String>()).unwrap();
    fs::remove_dir_all(chat.dir().join("trees.git")).unwrap();
    turn(&chat, "Second");

    let first = changes(&chat, Some(1));
    let missing = first.missing.as_deref().unwrap();
    assert!(missing.contains("before Flab kept them"), "{missing}");
    assert_eq!(named(&changes(&chat, Some(2))), ["added b.txt"]);
    let all = changes(&chat, None);
    assert_eq!(named(&all), ["added b.txt"]);
    assert!(all.notes[0].contains("from turn 2"), "{all:?}");
    let third = changes(&chat, Some(3));
    assert_eq!(third.missing.as_deref(), Some("there is no turn 3"));
}

#[test]
fn an_empty_folder_counts_from_nothing() {
    let script = json!([[{"run": "mkdir sub; echo a > sub/a.txt"}]]);
    let chat = Chat::new(&script);
    turn(&chat, "First");

    let all = changes(&chat, None);
    assert_eq!(named(&all), ["added sub/a.txt"]);
    assert!(patch(&chat, &all).contains("+a\n"));
    let error = talk::evidence(&chat.dir(), "changes", "x-y.diff").unwrap_err();
    assert!(error.to_string().contains("no change"), "{error}");
}

#[test]
fn a_folder_that_would_fill_the_disk_has_no_tree_and_the_turn_goes_on() {
    // 210 files of 4.9 MB, which take no room themselves.
    let script = json!([[{"run": "for i in $(seq 210); do \
        dd if=/dev/null of=f$i bs=1 seek=4900000 2>/dev/null; done"}]]);
    let chat = Chat::new(&script);
    turn(&chat, "First");

    let first = changes(&chat, Some(1));
    let missing = first.missing.as_deref().unwrap();
    assert!(missing.contains("more than 1 GB"), "{missing}");
}

#[test]
fn a_linked_folder_and_an_odd_name_are_kept_as_what_they_are() {
    let bench = Bench::new();
    let place = folder(&bench);
    fs::create_dir_all(bench.path("outside")).unwrap();
    fs::write(bench.path("outside/secret"), "TOP SECRET\n").unwrap();
    // A folder that is a link leads Git nowhere.
    symlink(bench.path("outside"), bench.repository().join("out")).unwrap();
    let odd = bench
        .repository()
        .join(OsStr::from_bytes(b"new\nline \"x\""));
    fs::write(odd, "odd\n").unwrap();
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    assert_eq!(named(&changes(&chat, Some(1))), ["added a.txt"]);
    let kept = kept(&chat);
    assert!(kept.contains("odd\n"));
    assert!(!kept.contains("TOP SECRET"));
}
