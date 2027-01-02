//! The change of each turn and of a conversation, from trees of Flab's own: what is in them, that
//! nothing the agent wrote runs for them, and that nothing changes in the person's repository.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use flab_runner::talk::{self, Changes, Long, Place, What};
use serde_json::json;

use crate::agents::status;
use crate::bench::{Bench, changed, report, snapshot, wait_until};
use crate::talk::Chat;

/// The person's own repository.
fn folder(bench: &Bench) -> Place {
    folder_at(bench.repository())
}

fn folder_at(path: PathBuf) -> Place {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (top, git) = runtime.block_on(talk::repository_of(&path)).unzip();
    Place::Folder {
        path,
        commit: None,
        changed: Vec::new(),
        top,
        git,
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
    // A commit of the agent reads files again that are as new as its index, and Git then sets the
    // date of their objects, also in the repository that the copy borrows from. So they are older.
    let commit = "touch -d 2020-01-01 .gitignore old.txt; git status --short; \
        echo fixed > greeting.txt; git commit --quiet --all -m Fix";
    let script = json!([
        [{"run": commit}],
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
fn a_content_that_git_removed_is_named_and_all_else_is_shown() {
    let bench = Bench::new();
    let place = folder(&bench);
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": "echo b > b.txt"}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    amend(&chat.bench, "person\n");
    collect(&chat.bench);
    turn(&chat, "Second");

    let all = changes(&chat, None);
    assert_eq!(all.missing, None);
    assert_eq!(
        named(&all),
        ["added a.txt", "added b.txt", "changed greeting.txt"]
    );
    let gone: Vec<_> = all.files.iter().map(|file| file.gone).collect();
    assert_eq!(gone, [false, false, true]);
    assert_eq!((all.files[0].added, all.files[2].added), (Some(1), None));
    let patch = patch(&chat, &all);
    assert!(patch.contains("+a\n") && patch.contains("+b\n"), "{patch}");
    assert!(!patch.contains("greeting.txt"), "{patch}");
    for number in [1, 2] {
        let one = changes(&chat, Some(number));
        assert_eq!(one.missing, None);
        assert_eq!(one.files.len(), 1);
    }
}

/// The lines of a file of a change, read as evidence of the conversation.
fn whole(chat: &Chat, name: &str) -> Option<String> {
    let name = name.strip_prefix("changes/").unwrap();
    match talk::evidence(&chat.dir(), "changes", name) {
        Ok(Long::Text { text, .. }) => Some(text),
        Ok(other) => panic!("{other:?}"),
        Err(_) => None,
    }
}

#[test]
fn the_lines_of_a_changed_file_are_those_of_its_change_and_of_no_other_file() {
    let bench = Bench::new();
    let repository = bench.repository();
    let numbers: String = (1..=20).map(|number| format!("{number}\n")).collect();
    fs::write(repository.join("a.txt"), &numbers).unwrap();
    fs::write(repository.join("same.txt"), "as it was\n").unwrap();
    fs::write(repository.join("server.pem"), "SECRET committed\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Numbers"]);
    let place = folder(&bench);
    let script = json!([
        [{"run": "sed -i 's/^5$/five/' a.txt; echo x > new.txt; rm greeting.txt; \
                  printf 'a\\0b' > z.bin; echo 'SECRET changed' > server.pem"}],
        [{"run": "sed -i 's/^10$/ten/' a.txt; printf 'c\\0d' > z.bin"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");
    // The file as it is now is none of theirs.
    fs::write(repository.join("a.txt"), "the person's\n").unwrap();

    let first = changes(&chat, Some(1));
    assert_eq!(
        named(&first),
        [
            "changed a.txt",
            "removed greeting.txt",
            "added new.txt",
            "changed server.pem",
            "added z.bin"
        ]
    );
    let with_lines: Vec<_> = first
        .files
        .iter()
        .map(|file| file.lines.is_some())
        .collect();
    assert_eq!(with_lines, [true, false, false, false, false]);
    let name = first.files[0].lines.as_deref().unwrap();
    assert_eq!(
        whole(&chat, name),
        Some(numbers.replace("\n5\n", "\nfive\n"))
    );
    let second = changes(&chat, Some(2));
    // A binary one has none.
    let with_lines: Vec<_> = second
        .files
        .iter()
        .map(|file| file.lines.is_some())
        .collect();
    assert_eq!(with_lines, [true, false]);
    let both = numbers
        .replace("\n5\n", "\nfive\n")
        .replace("\n10\n", "\nten\n");
    let name_of_second = second.files[0].lines.as_deref().unwrap();
    assert_eq!(whole(&chat, name_of_second), Some(both));

    // No number gets another file of the change, and none a file that isn't in it.
    let trees = name.strip_suffix("-0.txt").unwrap();
    for number in [1, 2, 3, 4, 5, 1_000_000] {
        assert_eq!(
            whole(&chat, &format!("{trees}-{number}.txt")),
            None,
            "{number}"
        );
    }
    let made = "0".repeat(40);
    for name in [
        format!("changes/{made}-{made}-0.txt"),
        "changes/a.txt".to_owned(),
        "changes/..-..-0.txt".to_owned(),
    ] {
        assert_eq!(whole(&chat, &name), None, "{name}");
    }
}

#[test]
fn the_change_of_a_conversation_says_while_its_latest_turn_has_no_end() {
    let bench = Bench::new();
    let place = folder(&bench);
    let (started, held) = (bench.path("started"), bench.path("go"));
    // It ends by itself also if the test fails.
    let wait = format!(
        "touch '{}'; for i in $(seq 400); do [ -e '{}' ] && break; sleep 0.05; done",
        started.display(),
        held.display()
    );
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": wait}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    assert!(!changes(&chat, None).behind);

    chat.say("Second");
    let mut runner = chat.runner("0.1");
    wait_until("the command of the second turn", || started.exists());
    let all = changes(&chat, None);
    assert!(all.behind, "{all:?}");
    assert!(all.notes.is_empty(), "{:?}", all.notes);
    fs::write(&held, "").unwrap();
    assert!(runner.wait().unwrap().success());
    assert!(!changes(&chat, None).behind);
}

/// Where the repository keeps one content.
fn object(bench: &Bench, of: &str) -> PathBuf {
    let hash = bench.ask_git(&["rev-parse", of]);
    let objects = bench.repository().join(".git/objects");
    objects.join(&hash[..2]).join(&hash[2..])
}

#[test]
fn a_missing_content_keeps_no_other_from_being_kept() {
    let bench = Bench::new();
    for name in ["a.txt", "b.txt", "c.txt"] {
        fs::write(bench.repository().join(name), format!("old {name}\n")).unwrap();
    }
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Three"]);
    let missing = object(&bench, "HEAD:b.txt");
    let others = [object(&bench, "HEAD:a.txt"), object(&bench, "HEAD:c.txt")];
    let place = folder(&bench);
    let change = "for f in a b c; do echo new $f > $f.txt; done";
    let chat = chat(bench, place, &json!([[{"run": change}]]));
    fs::remove_file(missing).unwrap();
    turn(&chat, "First");
    // From now on only the copies are there.
    for other in others {
        fs::remove_file(other).unwrap();
    }

    let first = changes(&chat, Some(1));
    assert_eq!(first.missing, None);
    let gone: Vec<_> = first.files.iter().map(|file| file.gone).collect();
    assert_eq!(gone, [false, true, false]);
    let patch = patch(&chat, &first);
    for line in ["-old a.txt\n+new a\n", "-old c.txt\n+new c\n"] {
        assert!(patch.contains(line), "{patch}");
    }
}

#[test]
fn a_commit_that_cant_be_listed_isnt_an_empty_one() {
    let bench = Bench::new();
    let place = folder(&bench);
    fs::remove_file(object(&bench, "HEAD^{tree}")).unwrap();
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    assert!(chat.bench.events_of("tree.kept").is_empty());
    let missing = changes(&chat, Some(1)).missing.unwrap();
    assert!(missing.contains("no tree was kept: "), "{missing}");
}

#[test]
fn what_is_missing_is_said_as_it_is() {
    let bench = Bench::new();
    let place = folder(&bench);
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");
    fs::remove_dir_all(chat.dir().join("trees.git")).unwrap();

    let missing = changes(&chat, Some(1)).missing;
    let trees = "the trees of this conversation aren't there any more";
    assert_eq!(missing.as_deref(), Some(trees));
}

#[test]
fn a_lock_that_was_left_behind_stops_no_later_tree() {
    let bench = Bench::new();
    let place = folder(&bench);
    let script = json!([[{"run": "echo a > a.txt"}], [{"run": "echo b > b.txt"}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    for lock in ["index.lock", "none.lock", "config.lock", "HEAD.lock"] {
        fs::write(chat.dir().join("trees.git").join(lock), "").unwrap();
    }
    turn(&chat, "Second");

    assert_eq!(named(&changes(&chat, Some(2))), ["added b.txt"]);
}

#[test]
fn a_repository_that_names_another_folder_for_its_files_gets_no_tree() {
    let bench = Bench::new();
    fs::write(bench.path("outside.txt"), "TOP SECRET\n").unwrap();
    let place = folder(&bench);
    let script = json!([
        [{"run": "git config core.worktree ../..; echo a > a.txt"}],
        [{"run": "echo b > b.txt"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");

    let missing = changes(&chat, Some(1)).missing.unwrap();
    assert!(missing.contains("core.worktree"), "{missing}");
    // The turns go on as usual.
    for name in ["a.txt", "b.txt"] {
        assert!(chat.bench.repository().join(name).exists());
    }
    let ended = chat.bench.events_of("turn.ended");
    let ended: Vec<_> = ended.iter().map(|event| &event["stop_reason"]).collect();
    assert_eq!(ended, ["end_turn", "end_turn"]);
    assert!(!kept(&chat).contains("TOP SECRET"));
}

#[test]
fn a_folder_of_another_repository_gets_no_tree() {
    for how in [
        "mv .git .other",
        "mv .git .other; echo \"gitdir: $PWD/../other/.git\" > .git",
        "mv .git .other; ln -s ../other/.git .git",
    ] {
        let bench = Bench::new();
        // One further up, and one beside it.
        for (folder, file) in [("", "outside.txt"), ("other", "other.txt")] {
            let folder = bench.path(folder);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(file), "TOP SECRET\n").unwrap();
            let git = |args: &[&str]| {
                let mut git = bench.command("git");
                assert!(
                    git.current_dir(&folder)
                        .args(args)
                        .status()
                        .unwrap()
                        .success()
                );
            };
            git(&["init", "--quiet"]);
            git(&["add", file]);
            git(&["commit", "--quiet", "--message=Outside"]);
        }
        let place = folder(&bench);
        let chat = chat(bench, place, &json!([[{"run": how}]]));
        turn(&chat, "First");

        let missing = changes(&chat, Some(1)).missing.unwrap();
        assert!(missing.contains("no tree was kept: "), "{how}: {missing}");
        assert_eq!(chat.bench.events_of("tree.kept").len(), 1, "{how}");
        assert!(!kept(&chat).contains("TOP SECRET"), "{how}");
    }
}

#[test]
fn a_folder_whose_repository_wasnt_noted_gets_no_tree() {
    let bench = Bench::new();
    let Place::Folder { path, .. } = folder(&bench) else {
        unreachable!()
    };
    let place = Place::Folder {
        path,
        commit: None,
        changed: Vec::new(),
        top: None,
        git: None,
        flab: false,
    };
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    let missing = changes(&chat, Some(1)).missing.unwrap();
    assert!(missing.contains("noted no Git repository"), "{missing}");
}

#[test]
fn a_name_in_a_commit_leads_nowhere_else() {
    let bench = Bench::new();
    fs::write(bench.path("outside.txt"), "TOP SECRET\n").unwrap();
    let blob = bench.ask_git(&["rev-parse", "HEAD:greeting.txt"]);
    // No Git makes such a tree by itself.
    let tree = |mode: &str, name: &str, hash: &str| {
        let hash: Vec<u8> = (0..hash.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hash[at..at + 2], 16).unwrap())
            .collect();
        let path = bench.path("made");
        fs::write(
            &path,
            [format!("{mode} {name}\0").as_bytes(), &hash].concat(),
        )
        .unwrap();
        let path = path.to_str().unwrap();
        bench.ask_git(&["hash-object", "-t", "tree", "-w", "--literally", path])
    };
    let inner = tree("100644", "outside.txt", &blob);
    let outer = tree("40000", "..", &inner);
    let commit = bench.ask_git(&["commit-tree", "-m", "Made", &outer]);
    bench.git(&["update-ref", "refs/heads/main", &commit]);
    let place = folder(&bench);
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    let first = changes(&chat, Some(1));
    assert_eq!(named(&first), ["added a.txt"]);
    assert_eq!(first.left_out[0].path, "../outside.txt");
    assert!(!kept(&chat).contains("TOP SECRET"));
}

/// Commits a repository inside the repository as a link to its commit.
fn link(bench: &Bench) -> String {
    let inner = |args: &[&str]| {
        let mut git = bench.command("git");
        git.current_dir(bench.repository().join("sub"));
        assert!(git.args(args).status().unwrap().success());
    };
    bench.git(&["init", "--quiet", "--initial-branch=main", "sub"]);
    fs::write(bench.repository().join("sub/inner.txt"), "inner\n").unwrap();
    inner(&["add", "."]);
    inner(&["commit", "--quiet", "--message=Inner"]);
    let commit = bench.ask_git(&["-C", "sub", "rev-parse", "HEAD"]);
    let entry = format!("160000,{commit},sub");
    bench.git(&["update-index", "--add", "--cacheinfo", &entry]);
    bench.git(&["commit", "--quiet", "--message=Link"]);
    commit
}

#[test]
fn a_linked_repository_is_the_commit_that_it_is_on() {
    let bench = Bench::new();
    let before = link(&bench);
    let place = folder(&bench);
    let script = json!([[{"run": "cd sub; echo more > more.txt; git add .; git commit -qm More"}]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");

    let first = changes(&chat, Some(1));
    assert_eq!(named(&first), ["changed sub"]);
    assert!(!first.files[0].gone);
    let after = chat.bench.ask_git(&["-C", "sub", "rev-parse", "HEAD"]);
    let patch = patch(&chat, &first);
    assert!(patch.contains(&before) && patch.contains(&after), "{patch}");
}

#[test]
fn a_file_elsewhere_isnt_taken_for_the_commit_of_a_linked_repository() {
    let secret = "0123456789abcdef0123456789abcdef01234567";
    for how in [
        "rm -rf sub/.git; echo \"gitdir: $PWD/../elsewhere\" > sub/.git",
        "rm -rf sub/.git; ln -s \"$PWD/../elsewhere\" sub/.git",
        "rm -rf sub; ln -s ../elsewhere sub",
        "rm sub/.git/HEAD; ln -s \"$PWD/../elsewhere/HEAD\" sub/.git/HEAD",
    ] {
        let bench = Bench::new();
        link(&bench);
        let elsewhere = bench.path("elsewhere");
        for name in ["objects", "refs"] {
            fs::create_dir_all(elsewhere.join(name)).unwrap();
        }
        fs::write(elsewhere.join("HEAD"), format!("{secret}\n")).unwrap();
        let place = folder(&bench);
        let chat = chat(bench, place, &json!([[{"run": how}]]));
        turn(&chat, "First");

        let first = changes(&chat, Some(1));
        assert_eq!(first.missing, None, "{how}");
        assert!(!patch(&chat, &first).contains(secret), "{how}");
        assert!(!kept(&chat).contains(secret), "{how}");
    }
}

#[test]
fn what_is_ignored_stays_out_also_when_it_is_committed() {
    let bench = Bench::new();
    let repository = bench.repository();
    fs::write(repository.join(".gitignore"), ".env\n*.log\n").unwrap();
    fs::write(repository.join("known.log"), "known\n").unwrap();
    bench.git(&["add", "--force", "."]);
    bench.git(&["commit", "--quiet", "--message=Ignore"]);
    fs::write(repository.join(".env"), "PASSWORD=hunter2\n").unwrap();
    let place = folder(&bench);
    let script = json!([
        [{"run": "git add --force .env; echo NEW=hunter2 > new.log; git add --force new.log; \
            echo more >> known.log; git commit -qm All"}],
        [{"run": "echo b > b.txt"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");

    // What the first commit had counts as any other file.
    assert_eq!(
        named(&changes(&chat, None)),
        ["added b.txt", "changed known.log"]
    );
    assert!(!kept(&chat).contains("hunter2"));
}

#[test]
fn the_repositorys_own_list_of_ignored_files_counts_from_the_start() {
    let bench = Bench::new();
    fs::write(bench.path("list"), "*.key\n").unwrap();
    let list = bench.path("list").display().to_string();
    bench.git(&["config", "core.excludesFile", &list]);
    fs::write(bench.repository().join("a.key"), "PASSWORD=hunter2\n").unwrap();
    let place = folder(&bench);
    let script = json!([
        [{"run": "echo a > a.txt"}],
        [{"run": "git config --unset core.excludesFile; echo NEW=hunter2 > b.key"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");

    assert_eq!(named(&changes(&chat, None)), ["added a.txt"]);
    assert!(!kept(&chat).contains("hunter2"));
}

#[test]
fn flabs_own_data_inside_the_repository_is_left_out() {
    let mut bench = Bench::new();
    // A repository that contains the home folder gets no tree at all.
    bench.move_home_away();
    let all = bench.path("");
    let mut git = bench.command("git");
    git.current_dir(&all).args(["init", "--quiet"]);
    assert!(git.status().unwrap().success());
    let place = folder_at(all);
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    let first = changes(&chat, Some(1));
    assert!(named(&first).contains(&"added a.txt".to_owned()));
    let is_own = |path: &str| path.starts_with("run/");
    assert!(!first.files.iter().any(|file| is_own(&file.path)));
    let left = first.left_out.iter().filter(|one| is_own(&one.path));
    let left: Vec<_> = left.map(|one| one.path.as_str()).collect();
    assert_eq!(left, ["run/"]);
    assert!(!kept(&chat).contains("message.sending"));
}

#[test]
fn a_tree_says_where_it_is_from_and_a_copy_has_one_from_its_start() {
    let bench = Bench::new();
    let commit = bench.ask_git(&["rev-parse", "HEAD"]);
    let place = Place::Copy {
        repository: bench.repository(),
        commit: commit.clone(),
        taken: Vec::new(),
        included: Vec::new(),
    };
    let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
    turn(&chat, "First");

    let kept = chat.bench.events_of("tree.kept");
    let moments: Vec<_> = kept.iter().map(|event| &event["moments"]).collect();
    assert_eq!(
        moments,
        [
            &json!([{"turn": 0, "moment": "after"}]),
            &json!([{"turn": 1, "moment": "before"}]),
            &json!([{"turn": 1, "moment": "after"}]),
        ]
    );
    let top = chat.dir().join("worktree");
    for event in &kept {
        assert_eq!(event["version"], 1);
        assert_eq!(event["commit"], commit.as_str());
        assert_eq!(event["top"], top.to_str().unwrap());
    }
    assert_eq!(kept[0]["tree"], kept[1]["tree"]);
    assert_eq!(named(&changes(&chat, None)), ["added a.txt"]);
}

/// Git waits for what is never written into this pipe.
const ENDLESS: &str = "mkdir sub; mkfifo sub/.gitignore";

#[test]
fn a_message_waits_five_seconds_for_trees_and_no_longer() {
    // After a turn that ended, and after one whose engine was stopped.
    for hangs in [false, true] {
        let bench = Bench::new();
        let place = folder(&bench);
        let mut first = vec![json!({"run": ENDLESS})];
        if hangs {
            first.push("hang".into());
        }
        let pipe = bench.repository().join("sub/.gitignore");
        let second = "for i in $(seq 200); do test -f sub/.gitignore && break; sleep 0.1; done";
        let chat = chat(bench, place, &json!([first, [{"run": second}]]));
        chat.say("First");
        let runner = chat.runner("0.1");
        wait_until("the pipe", || pipe.exists());
        if hangs {
            chat.stop();
            chat.wait_for_event("turn.interrupted", 1);
        } else {
            chat.wait_for_event("turn.ended", 1);
        }
        let said = Instant::now();
        chat.say("Second");
        chat.wait_for_event("message.sending", 2);
        let waited = said.elapsed();
        assert!(waited < Duration::from_secs(8), "{hangs}: {waited:?}");
        // The second turn waits for this, so its tree doesn't have to wait.
        fs::remove_file(&pipe).unwrap();
        fs::write(&pipe, "").unwrap();
        report(runner);

        let missing = changes(&chat, Some(2)).missing.unwrap();
        assert!(missing.contains("it took"), "{hangs}: {missing}");
        // The one after it was kept in time.
        let kept = chat.bench.events_of("tree.kept");
        let last = kept.last().unwrap();
        assert_eq!(last["moments"], json!([{"turn": 2, "moment": "after"}]));
    }
}

#[test]
fn a_repository_that_keeps_git_waiting_keeps_nobody_else() {
    let bench = Bench::new();
    let place = folder(&bench);
    let chat = chat(bench, place, &json!([[{"run": "echo new > greeting.txt"}]]));
    turn(&chat, "First");
    let pipe = chat.bench.path("pipe");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    chat.bench
        .git(&["config", "include.path", pipe.to_str().unwrap()]);

    let asked = Instant::now();
    let first = changes(&chat, Some(1));
    assert!(asked.elapsed() < Duration::from_secs(20));
    // Both sides were kept, so the repository isn't needed.
    assert_eq!(named(&first), ["changed greeting.txt"]);
    assert!(patch(&chat, &first).contains("-hello\n+new\n"));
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
        // Otherwise Flab waits for the main agent's words about it.
        {"say": "It is there."}, {"busy": false},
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

/// A repository at `path` with one committed file, and with `files` beside it that aren't.
fn repository_at(bench: &Bench, path: &Path, files: &[(&str, &str)]) {
    fs::create_dir_all(path).unwrap();
    let git = |args: &[&str]| {
        let mut git = bench.command("git");
        assert!(git.current_dir(path).args(args).status().unwrap().success());
    };
    fs::write(path.join("committed.txt"), "one\n").unwrap();
    git(&["init", "--quiet"]);
    git(&["add", "committed.txt"]);
    git(&["commit", "--quiet", "--message=First"]);
    for (name, text) in files {
        let file = path.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
}

#[test]
fn the_home_folder_and_one_that_contains_it_get_no_tree() {
    // The home folder of the runner is `home` in the bench.
    for (repository, link) in [("home", None), ("", None), ("real-home", Some("home"))] {
        let bench = Bench::new();
        let top = bench.path(repository);
        repository_at(&bench, &top, &[("diary.txt", "TOP SECRET\n")]);
        if let Some(link) = link {
            symlink(&top, bench.path(link)).unwrap();
        }
        let place = folder_at(top.clone());
        let chat = chat(bench, place, &json!([[{"run": "echo a > a.txt"}]]));
        turn(&chat, "First");

        assert!(chat.bench.events_of("tree.kept").is_empty(), "{repository}");
        for turn in [Some(1), None] {
            let missing = changes(&chat, turn).missing.unwrap();
            assert!(missing.contains("your home folder"), "{missing}");
        }
        let trees = chat.dir().join("trees.git");
        assert!(!trees.exists() || !kept(&chat).contains("TOP SECRET"));
        assert!(top.join("a.txt").exists(), "the turn goes on as usual");
    }
}

#[test]
fn files_with_private_names_are_neither_kept_nor_shown() {
    let bench = Bench::new();
    let repository = bench.repository();
    // One that was committed, and changes.
    fs::write(repository.join("server.pem"), "SECRET committed\n").unwrap();
    bench.git(&["add", "server.pem"]);
    bench.git(&["commit", "--quiet", "--message=Key"]);
    fs::write(repository.join(".env"), "SECRET=environment\n").unwrap();
    let place = folder(&bench);
    let script = json!([
        [{"run": "cp .env .env.local; mkdir deploy; cp .env deploy/credentials; \
                  echo 'SECRET netrc' > .netrc; echo 'SECRET pgpass' > .pgpass; \
                  echo 'SECRET key' > id_ed25519; echo 'SECRET changed' > server.pem; \
                  echo 'NAME=' > .env.example; echo 'NAME=' > .env.sample"}],
        [{"run": "echo 'SECRET again' > .env.local; echo b > b.txt"}],
    ]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");
    turn(&chat, "Second");

    assert!(!kept(&chat).contains("SECRET"), "{}", kept(&chat));
    let first = changes(&chat, Some(1));
    let shown: Vec<_> = first.files.iter().filter(|file| !file.not_shown).collect();
    let shown: Vec<_> = shown.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(shown, [".env.example", ".env.sample"]);
    assert!(!patch(&chat, &first).contains("SECRET"));
    let note = first
        .notes
        .iter()
        .find(|note| note.contains("private"))
        .unwrap();
    for name in [
        ".env",
        ".env.local",
        ".netrc",
        ".pgpass",
        "deploy/credentials",
        "id_ed25519",
        "server.pem",
    ] {
        assert!(note.contains(name), "{name}: {note}");
    }
    assert!(!note.contains("example"), "{note}");
    let second = changes(&chat, Some(2));
    assert_eq!(named(&second), ["changed .env.local", "added b.txt"]);
    assert!(second.files[0].not_shown);
    assert!(!patch(&chat, &changes(&chat, None)).contains("SECRET"));
}

#[test]
fn a_private_copy_keeps_and_shows_no_private_file_either() {
    let bench = Bench::new();
    let repository = bench.repository();
    fs::write(repository.join("server.pem"), "SECRET committed\n").unwrap();
    bench.git(&["add", "server.pem"]);
    bench.git(&["commit", "--quiet", "--message=Key"]);
    let place = Place::Copy {
        repository,
        commit: bench.ask_git(&["rev-parse", "HEAD"]),
        taken: Vec::new(),
        included: Vec::new(),
    };
    let script = json!([[
        {"run": "echo 'SECRET changed' > server.pem; echo 'SECRET new' > .env; echo a > a.txt"},
    ]]);
    let chat = chat(bench, place, &script);
    turn(&chat, "First");

    assert!(!kept(&chat).contains("SECRET"), "{}", kept(&chat));
    for turn in [Some(1), None] {
        let changes = changes(&chat, turn);
        assert_eq!(
            named(&changes),
            ["added .env", "added a.txt", "changed server.pem"]
        );
        assert!(changes.files[0].not_shown && changes.files[2].not_shown);
        assert!(!patch(&chat, &changes).contains("SECRET"));
    }
}

/// Starts a runner whose Git waits with the next tree for as long as `held` is there, once `hold`
/// was: after it read the files, and before it writes the tree down.
fn held_runner(chat: &Chat) -> Child {
    let tools = chat.bench.path("tools");
    fs::create_dir_all(&tools).unwrap();
    let path = std::env::var_os("PATH").unwrap();
    let mut all = std::env::split_paths(&path).map(|folder| folder.join("git"));
    let git = all.find(|git| git.is_file()).unwrap();
    let script = format!(
        "#!/bin/sh\ncase \" $* \" in *\" write-tree \"*)\n  if mv '{hold}' '{held}' 2>/dev/null; \
         then\n    while [ -e '{held}' ]; do sleep 0.02; done\n  fi;;\nesac\nexec '{git}' \"$@\"\n",
        hold = chat.bench.path("hold").display(),
        held = chat.bench.path("held").display(),
        git = git.display(),
    );
    fs::write(tools.join("git"), script).unwrap();
    fs::set_permissions(tools.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let path = [tools].into_iter().chain(std::env::split_paths(&path));
    let mut command = chat.bench.command(env!("CARGO_BIN_EXE_flab-runner"));
    command.arg("talk").arg(chat.dir()).args(["--idle", "0.1"]);
    command.env("PATH", std::env::join_paths(path).unwrap());
    command.stdout(Stdio::piped()).spawn().unwrap()
}

/// What `shared.txt` was in the latest tree that was kept for just before a turn.
fn shared_before(chat: &Chat, turn: u32) -> String {
    let moment = json!({"turn": turn, "moment": "before"});
    let kept = chat.bench.events_of("tree.kept");
    let mut before = kept.iter().rev().filter(|one| {
        let moments = one["moments"].as_array().unwrap();
        moments.contains(&moment)
    });
    let tree = before.next().unwrap()["tree"].as_str().unwrap();
    let shown = Command::new("git")
        .arg("--git-dir")
        .arg(chat.dir().join("trees.git"))
        .args(["cat-file", "-p", &format!("{tree}:shared.txt")])
        .output()
        .unwrap();
    String::from_utf8(shown.stdout).unwrap()
}

#[test]
fn what_a_person_writes_before_a_message_is_in_the_tree_before_it() {
    // While the tree of the end of a turn is being taken, and while the one for a message is,
    // which is then taken back.
    for taken_back in [false, true] {
        let first = "printf 'agent\\n' > shared.txt";
        let second = "echo again >> shared.txt";
        let bench = Bench::new();
        // In the first case the agent arms it, so the tree of the end of its turn waits.
        let arm = match taken_back {
            true => first.to_owned(),
            false => format!("{first}; touch '{}'", bench.path("hold").display()),
        };
        let script = json!([[{"run": arm}], [{"run": second}]]);
        let chat = chat(bench, Place::Empty, &script);
        let (hold, held) = (chat.bench.path("hold"), chat.bench.path("held"));
        let shared = chat.dir().join("files/shared.txt");
        chat.say("First");
        let runner = if taken_back {
            report(chat.runner("0.1"));
            // Something new, so that the tree for the message has to be written.
            fs::write(chat.dir().join("files/other.txt"), "new\n").unwrap();
            fs::write(&hold, "").unwrap();
            let message = chat.say("Never sent");
            let runner = held_runner(&chat);
            wait_until("the held tree", || held.exists());
            chat.try_say(What::TakeBack { message }).unwrap();
            runner
        } else {
            let runner = held_runner(&chat);
            wait_until("the held tree", || held.exists());
            runner
        };
        fs::write(&shared, "agent\nperson\n").unwrap();
        chat.say("Second");
        // The runner has seen the message once it has seen this, which was written after it.
        chat.stop();
        chat.wait_for_event("stopped", 1);
        fs::remove_file(&held).unwrap();
        let report = report(runner);
        assert_eq!(report["state"], "ready", "{report:#}");

        assert_eq!(shared_before(&chat, 2), "agent\nperson\n", "{taken_back}");
        let second = changes(&chat, Some(2));
        let shown = patch(&chat, &second);
        assert!(!shown.contains("+person"), "{taken_back}: {shown}");
        assert!(shown.contains("+again"), "{taken_back}: {shown}");
    }
}
