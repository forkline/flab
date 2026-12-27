//! Where a conversation works: what goes from the checkout into the private copy, what comes out of
//! it, and that nothing else changes in the checkout, not one byte.

use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Child, Output, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use flab_runner::talk::{Place, What};
use serde_json::{Value, json};

use crate::bench::{Bench, Snapshot, changed, report, snapshot, wait_until};
use crate::talk::Chat;

/// What Flab says about a checkout.
fn look(bench: &Bench, folder: &Path) -> Result<Value, String> {
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab-runner"));
    let output = command.arg("checkout").arg(folder).output().unwrap();
    if output.status.success() {
        return Ok(serde_json::from_slice(&output.stdout).unwrap());
    }
    Err(String::from_utf8(output.stderr).unwrap())
}

fn names(list: &Value) -> Vec<String> {
    let names = list.as_array().unwrap().iter();
    names
        .map(|one| one["path"].as_str().unwrap().to_owned())
        .collect()
}

/// A copy with all that can be taken along.
fn everything(checkout: &Value) -> Place {
    let list = checkout["changed"].as_array().unwrap().iter();
    let can = list.filter(|one| one.get("stays").is_none()).cloned();
    copy(checkout, names(&can.collect()))
}

fn copy(checkout: &Value, taken: Vec<String>) -> Place {
    Place::Copy {
        repository: checkout["repository"].as_str().unwrap().into(),
        commit: checkout["commit"].as_str().unwrap().to_owned(),
        taken,
        included: names(&checkout["included"]),
    }
}

/// Everything outside the conversation's own folder.
fn outside(bench: &Bench) -> [Snapshot; 2] {
    fs::create_dir_all(bench.path("outside")).unwrap();
    [bench.repository(), bench.path("outside")].map(|folder| snapshot(&folder))
}

#[track_caller]
fn assert_untouched(bench: &Bench, before: &[Snapshot; 2]) {
    for (before, after) in before.iter().zip(&outside(bench)) {
        assert_eq!(changed(before, after), Vec::<String>::new());
    }
}

/// Without the dates of files. An engine that uses Git in the copy sets those of objects that the
/// copy borrows, if it would write the same ones.
#[track_caller]
fn assert_same_content(bench: &Bench, before: &[Snapshot; 2]) {
    let content = |all: &[Snapshot; 2]| {
        let mut all = all.clone();
        for (_, _, seconds, nanoseconds) in all.iter_mut().flat_map(|one| one.values_mut()) {
            (*seconds, *nanoseconds) = (0, 0);
        }
        all
    };
    let (before, after) = (content(before), content(&outside(bench)));
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(changed(before, after), Vec::<String>::new());
    }
}

/// Starts a conversation there with one turn of these steps, and waits until it is done.
fn talk(bench: Bench, place: Place, steps: &Value) -> (Chat, Value) {
    let command = bench.engine(&json!([steps, [{"say": "Again"}], [{"say": "Again"}]]));
    let chat = Chat::with(bench, command, None, place);
    chat.say("Fix the rounding");
    let report = chat.work();
    (chat, report)
}

/// Asks Git in the private copy.
fn in_copy(chat: &Chat, args: &[&str]) -> String {
    let mut command = chat.bench.command("git");
    command.current_dir(chat.dir().join("worktree"));
    let output = command.args(args).output().unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn branch(chat: &Chat, name: Option<&str>) -> Value {
    let name = name.map(str::to_owned);
    chat.try_say(What::Branch { name, tree: None }).unwrap();
    let report = chat.work();
    report["branches"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .clone()
}

/// Changes of every kind, none of them committed.
fn make_a_mess(bench: &Bench) {
    let write = |name: &str, text: &str| {
        let file = bench.repository().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    for name in [
        "staged",
        "twice",
        "gone",
        "old name",
        "folder/deep",
        "script",
    ] {
        write(name, "before\n");
    }
    symlink("greeting.txt", bench.repository().join("link")).unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=More"]);

    write("greeting.txt", "changed\n");
    write("staged", "staged\n");
    write("twice", "first\n");
    bench.git(&["add", "staged", "twice"]);
    write("twice", "second\n");
    fs::remove_file(bench.repository().join("gone")).unwrap();
    bench.git(&["mv", "old name", "new name"]);
    write("with space", "space\n");
    write("with\nline", "line\n");
    write("*", "star\n");
    write("new/folder/file", "deep\n");
    write("only staged", "x\n");
    bench.git(&["add", "only staged"]);
    fs::remove_file(bench.repository().join("only staged")).unwrap();
    let script = bench.repository().join("script");
    fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn what_is_not_committed_goes_along_and_the_checkout_stays_as_it_is() {
    let bench = Bench::new();
    make_a_mess(&bench);
    let before = outside(&bench);
    // Any folder in it will do.
    let checkout = look(&bench, &bench.repository().join("new/folder")).unwrap();
    assert_untouched(&bench, &before);
    assert_eq!(
        checkout["repository"],
        bench.repository().display().to_string()
    );
    let mut list: Vec<_> = checkout["changed"].as_array().unwrap().iter().collect();
    list.sort_by_key(|one| one["path"].as_str());
    let list: Vec<_> = list
        .iter()
        .map(|one| {
            let size = one["size"].as_u64();
            (
                one["path"].as_str().unwrap(),
                one["change"].as_str().unwrap(),
                size,
            )
        })
        .collect();
    assert_eq!(
        list,
        [
            ("*", "new", Some(5)),
            ("gone", "removed", None),
            ("greeting.txt", "changed", Some(8)),
            ("new name", "new", Some(7)),
            ("new/folder/file", "new", Some(5)),
            ("old name", "removed", None),
            ("script", "changed", Some(7)),
            ("staged", "changed", Some(7)),
            ("twice", "changed", Some(7)),
            ("with\nline", "new", Some(5)),
            ("with space", "new", Some(6)),
        ]
    );

    let place = everything(&checkout);
    let steps = json!([{"run": "echo engine > engine.txt; git stash --all; git stash pop"}]);
    let (chat, report) = talk(bench, place, &steps);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_untouched(&chat.bench, &before);

    let worktree = chat.dir().join("worktree");
    let read = |name: &str| fs::read_to_string(worktree.join(name)).unwrap();
    assert_eq!(read("greeting.txt"), "changed\n");
    assert_eq!(read("twice"), "second\n");
    assert_eq!(read("with\nline"), "line\n");
    assert_eq!(read("*"), "star\n");
    assert!(!worktree.join("gone").exists() && !worktree.join("old name").exists());
    let script = fs::metadata(worktree.join("script")).unwrap();
    assert_eq!(script.permissions().mode() & 0o111, 0o111);
    // They are one commit of their own, so what the engine changed is apart from it.
    let log = in_copy(&chat, &["log", "--format=%H %s", "-2"]);
    let lines: Vec<_> = log.lines().collect();
    let base = report["base"].as_str().unwrap();
    let title = "Your changes that weren't committed";
    assert_eq!(lines[0], format!("{base} {title}"));
    let commit = checkout["commit"].as_str().unwrap();
    assert_eq!(lines[1], format!("{commit} More"));
    assert_eq!(
        in_copy(&chat, &["status", "--porcelain"]),
        "?? engine.txt\n"
    );
}

#[test]
fn only_what_was_chosen_goes_along() {
    let bench = Bench::new();
    make_a_mess(&bench);
    let before = outside(&bench);
    let checkout = look(&bench, &bench.repository()).unwrap();
    let (chat, report) = talk(bench, copy(&checkout, vec!["*".into()]), &json!([]));
    assert_eq!(report["state"], "ready", "{report:#}");
    let changed = in_copy(&chat, &["show", "--name-status", "--format=", "HEAD"]);
    assert_eq!(changed, "A\t*\n");

    let bench = chat.bench;
    fs::remove_dir_all(bench.run_dir()).unwrap();
    fs::remove_file(bench.path("session.json")).unwrap();
    let (chat, report) = talk(bench, copy(&checkout, Vec::new()), &json!([]));
    assert_eq!(report.get("base"), None, "{report:#}");
    assert_eq!(in_copy(&chat, &["log", "--format=%s", "-1"]), "More\n");
    assert_untouched(&chat.bench, &before);
}

#[test]
fn links_and_repositories_stay_behind() {
    let bench = Bench::new();
    fs::create_dir_all(bench.path("outside")).unwrap();
    fs::write(bench.path("outside/secret"), "secret").unwrap();
    fs::create_dir(bench.repository().join("folder")).unwrap();
    fs::write(bench.repository().join("folder/secret"), "mine").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=More"]);
    let here = |name: &str| bench.repository().join(name);
    symlink(bench.path("outside/secret"), here("link")).unwrap();
    symlink("nowhere", here("broken")).unwrap();
    // A folder that became a link. Behind it is a file with the same name.
    fs::remove_dir_all(here("folder")).unwrap();
    symlink(bench.path("outside"), here("folder")).unwrap();
    bench.git(&["init", "--quiet", "inner"]);
    fs::write(here("inner/file"), "x").unwrap();
    let strange = std::ffi::OsStr::from_bytes(b"strange\xff");
    fs::write(bench.repository().join(strange), "x").unwrap();
    let before = outside(&bench);

    let checkout = look(&bench, &bench.repository()).unwrap();
    let list = checkout["changed"].as_array().unwrap().iter();
    let mut list: Vec<_> = list
        .map(|one| {
            let stays = one["stays"].as_str().unwrap_or("-");
            format!("{} {stays}", one["path"].as_str().unwrap())
        })
        .collect();
    list.sort();
    assert_eq!(
        list,
        [
            "broken link",
            "folder link",
            "folder/secret -",
            "inner/ repository",
            "link link",
            "strange\u{fffd} name",
        ]
    );

    // Also if somebody asks for one, or if a file became a link in the meantime.
    let command = bench.engine(&json!([[]]));
    let chat = Chat::with(bench, command, None, copy(&checkout, vec!["link".into()]));
    chat.say("Go");
    let held = chat.work();
    let reason = held["held"].as_str().unwrap();
    assert!(reason.contains("\"link\" is a link"), "{reason}");
    assert_eq!(held["waiting"], json!(["m1"]));
    assert!(chat.bench.events_of("engine.starting").is_empty());

    // The file in the folder that became a link is gone, and not the one behind the link.
    let bench = chat.bench;
    fs::remove_dir_all(bench.run_dir()).unwrap();
    let (chat, report) = talk(bench, everything(&checkout), &json!([]));
    assert_eq!(report["state"], "ready", "{report:#}");
    assert!(!chat.dir().join("worktree/folder").exists());
    assert_untouched(&chat.bench, &before);
}

#[test]
fn an_ignored_file_does_not_go_along_by_mistake() {
    let bench = Bench::new();
    fs::write(bench.repository().join(".gitignore"), ".env\n").unwrap();
    fs::write(bench.repository().join(".env"), "KEY=1").unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_eq!(names(&checkout["changed"]), [".gitignore"]);
    assert_eq!(checkout["included"], json!([]));
    let place = copy(&checkout, vec![".env".into()]);
    let (chat, report) = talk(bench, place, &json!([]));
    let reason = report["held"].as_str().unwrap();
    assert!(reason.contains("\".env\" is ignored"), "{reason}");
    assert!(!chat.dir().join("worktree").exists());
}

#[test]
fn a_file_is_taken_as_it_is_with_the_first_message() {
    let bench = Bench::new();
    let greeting = bench.repository().join("greeting.txt");
    fs::write(&greeting, "one\n").unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    // The commit of the conversation stays the same, although the checkout moves on.
    fs::write(&greeting, "two\n").unwrap();
    bench.git(&["commit", "--quiet", "--all", "--message=Later"]);
    let (chat, _) = talk(bench, everything(&checkout), &json!([]));
    let read = fs::read_to_string(chat.dir().join("worktree/greeting.txt"));
    assert_eq!(read.unwrap(), "two\n");
    let log = in_copy(&chat, &["log", "--format=%s"]);
    assert_eq!(log, "Your changes that weren't committed\nFirst\n");
}

#[test]
fn a_checkout_that_cannot_be_copied_says_why() {
    let bench = Bench::new();
    fs::create_dir(bench.path("plain")).unwrap();
    let error = look(&bench, &bench.path("plain")).unwrap_err();
    assert!(error.contains("isn't in a Git repository"), "{error}");
    for (args, expected) in [
        (&["init", "--quiet"][..], "has no commit yet"),
        (&["init", "--quiet", "--bare"], "repository without files"),
    ] {
        let folder = bench.path(&format!("new{}", args.len()));
        fs::create_dir(&folder).unwrap();
        let mut git = bench.command("git");
        assert!(
            git.args(args)
                .current_dir(&folder)
                .status()
                .unwrap()
                .success()
        );
        let before = snapshot(&folder);
        let error = look(&bench, &folder).unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert!(changed(&before, &snapshot(&folder)).is_empty());
    }
}

#[test]
fn a_checkout_in_the_middle_of_a_merge_can_be_copied() {
    let bench = Bench::new();
    let commit = |text: &str| {
        fs::write(bench.repository().join("greeting.txt"), text).unwrap();
        bench.git(&["commit", "--quiet", "--all", "--message", text]);
    };
    bench.git(&["switch", "--quiet", "--create", "other"]);
    commit("other");
    bench.git(&["switch", "--quiet", "main"]);
    commit("main");
    let mut merge = bench.command("git");
    assert!(
        !merge
            .args(["merge", "--quiet", "other"])
            .status()
            .unwrap()
            .success()
    );
    let before = outside(&bench);
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_eq!(checkout["changed"][0]["change"], "changed");
    let (chat, report) = talk(bench, everything(&checkout), &json!([]));
    assert_eq!(report["state"], "ready", "{report:#}");
    let copied = fs::read_to_string(chat.dir().join("worktree/greeting.txt")).unwrap();
    assert!(copied.contains("<<<<<<<"), "{copied}");
    assert_untouched(&chat.bench, &before);
}

#[test]
fn two_conversations_can_copy_one_checkout_at_once() {
    let bench = Bench::new();
    make_a_mess(&bench);
    let before = outside(&bench);
    let checkout = look(&bench, &bench.repository()).unwrap();
    let other = Bench::new();
    let start = |bench: Bench| {
        let command = bench.engine(&json!([[{"run": "echo x > new.txt"}]]));
        let chat = Chat::with(bench, command, None, everything(&checkout));
        chat.say("Go");
        chat
    };
    let chats = [start(bench), start(other)];
    let runners = chats.each_ref().map(|chat| chat.runner("0.1"));
    for (chat, runner) in chats.iter().zip(runners) {
        assert_eq!(report(runner)["state"], "ready");
        let worktree = chat.dir().join("worktree");
        assert_eq!(fs::read(worktree.join("twice")).unwrap(), b"second\n");
        assert!(worktree.join("new.txt").exists());
    }
    assert_untouched(&chats[0].bench, &before);
}

#[test]
fn ignored_files_go_along_if_the_checkout_names_them_and_never_into_a_branch() {
    let bench = Bench::new();
    let write = |name: &str, text: &str| {
        let file = bench.repository().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    write(".gitignore", ".env*\nlocal/\n!.env.public\n");
    // In the copy, this folder leads somewhere else.
    symlink(bench.path("outside"), bench.repository().join("config")).unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Rules"]);
    // Not committed, so the copy doesn't have these rules.
    write(".git/info/exclude", "private \\[1]\nconfig/\n");
    fs::remove_file(bench.repository().join("config")).unwrap();
    write(
        ".worktreeinclude",
        ".env*\nlocal/key\nprivate*\nconfig/key\nREADME\n",
    );
    write("README", "not ignored\n");
    write(".env", "SECRET=1\n");
    write("deep/.env", "SECRET=2\n");
    write(".env.public", "not ignored\n");
    write("local/key", "SECRET=3\n");
    write("local/other", "not named\n");
    write("private [1]", "SECRET=4\n");
    write("config/key", "SECRET=5\n");
    symlink(bench.path("outside"), bench.repository().join(".env.link")).unwrap();
    let env = bench.repository().join(".env");
    fs::set_permissions(&env, fs::Permissions::from_mode(0o600)).unwrap();
    let before = outside(&bench);

    let checkout = look(&bench, &bench.repository()).unwrap();
    let mut included = names(&checkout["included"]);
    included.sort();
    let all = [
        ".env",
        "config/key",
        "deep/.env",
        "local/key",
        "private [1]",
    ];
    assert_eq!(included, all);
    assert_eq!(checkout["included"][0]["size"], 9);

    let steps = json!([{"run": "echo fixed > fix.txt; git add --all; git commit --quiet -m Fix"}]);
    let (chat, report) = talk(bench, copy(&checkout, Vec::new()), &steps);
    assert_eq!(report["state"], "ready", "{report:#}");
    let created = &chat.bench.events_of("worktree.created")[0];
    let mut copied: Vec<String> = serde_json::from_value(created["included"].clone()).unwrap();
    copied.sort();
    // Not through the link.
    assert_eq!(copied, [".env", "deep/.env", "local/key", "private [1]"]);
    let worktree = chat.dir().join("worktree");
    assert_eq!(fs::read(worktree.join(".env")).unwrap(), b"SECRET=1\n");
    let mode = fs::metadata(worktree.join(".env")).unwrap().permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
    assert_same_content(&chat.bench, &before);

    let made = branch(&chat, None);
    let name = made["name"].as_str().unwrap();
    assert_eq!(name, "flab/fix-the-rounding");
    let files = chat.bench.ask_git(&["ls-tree", "-r", "--name-only", name]);
    let files: Vec<_> = files.lines().collect();
    assert_eq!(files, [".gitignore", "config", "fix.txt", "greeting.txt"]);
}

#[test]
fn a_rule_of_the_commit_can_keep_an_ignored_file_out_of_the_copy() {
    let bench = Bench::new();
    fs::write(bench.repository().join(".gitignore"), "!.env\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Rules"]);
    // Only the checkout ignores it, so in the copy it would become part of a branch.
    fs::write(bench.repository().join(".gitignore"), ".env\n").unwrap();
    fs::write(bench.repository().join(".worktreeinclude"), ".env\n").unwrap();
    fs::write(bench.repository().join(".env"), "SECRET=1\n").unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_eq!(names(&checkout["included"]), [".env"]);
    let (chat, report) = talk(bench, copy(&checkout, Vec::new()), &json!([]));
    assert_eq!(report["state"], "ready", "{report:#}");
    assert!(!chat.dir().join("worktree/.env").exists());
}

#[test]
fn a_branch_is_all_that_a_copy_leaves_in_the_checkout() {
    let bench = Bench::new();
    fs::write(bench.repository().join("mine.txt"), "mine\n").unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    let steps = json!([{"run": "echo fixed > greeting.txt; git add .; git commit -qm Fixed; echo x > left"}]);
    let before = outside(&bench);
    let (chat, _) = talk(bench, everything(&checkout), &steps);
    assert_same_content(&chat.bench, &before);

    let first = branch(&chat, None);
    assert_eq!(first["name"], "flab/fix-the-rounding", "{first:#}");
    let log = chat
        .bench
        .ask_git(&["log", "--format=%s", "flab/fix-the-rounding"]);
    // One commit, with neither the engine's nor the one of what was taken along.
    assert_eq!(log, "Fix the rounding\nFirst");
    let show = |file: &str| chat.bench.ask_git(&["show", file]);
    assert_eq!(show("flab/fix-the-rounding:mine.txt"), "mine");
    assert_eq!(show("flab/fix-the-rounding:left"), "x");
    let [after, _] = outside(&chat.bench);
    let git = chat.bench.repository().join(".git");
    for path in changed(&before[0], &after) {
        let path = Path::new(&path).strip_prefix(&git).unwrap().to_owned();
        let is_expected = path.starts_with("objects") || path.starts_with("refs/heads");
        assert!(is_expected, "{}", path.display());
    }

    // Another one never moves the first. The conversation goes on in the same copy.
    let second = branch(&chat, Some("Fix the rounding"));
    assert_eq!(second["name"], "flab/fix-the-rounding-2");
    chat.say("And now?");
    let report = chat.work();
    assert_eq!(report["turn"], 2, "{report:#}");
    assert_eq!(report["branches"].as_array().unwrap().len(), 2);
}

#[test]
fn a_branch_needs_a_copy_in_which_nothing_works() {
    let bench = Bench::new();
    let checkout = look(&bench, &bench.repository()).unwrap();
    let command = bench.engine(&json!([["until_cancelled"]]));
    let chat = Chat::with(bench, command, None, copy(&checkout, Vec::new()));
    let ask = || {
        let error = chat
            .try_say(What::Branch {
                name: None,
                tree: None,
            })
            .unwrap_err();
        error.to_string()
    };
    assert!(ask().contains("no private copy yet"), "{}", ask());
    chat.say("Go");
    let runner = chat.runner("1");
    chat.wait_for_event("message.sending", 1);
    assert!(ask().contains("could change the copy"), "{}", ask());
    chat.stop();
    wait_until("the stop", || !chat.bench.events_of("stopped").is_empty());
    // The engine is still there. It isn't needed for this.
    chat.try_say(What::Branch {
        name: None,
        tree: None,
    })
    .unwrap();
    chat.wait_for_event("branch.created", 1);
    assert_eq!(report(runner)["branches"][0]["name"], "flab/go");
    assert_eq!(chat.bench.events_of("engine.starting").len(), 1);

    let empty = Chat::new(&json!([[]]));
    empty.say("Go");
    empty.work();
    let error = empty
        .try_say(What::Branch {
            name: None,
            tree: None,
        })
        .unwrap_err();
    assert!(error.to_string().contains("only a private copy"), "{error}");
}

#[test]
fn in_the_own_folder_flab_changes_nothing_itself() {
    let bench = Bench::new();
    make_a_mess(&bench);
    let before = outside(&bench);
    let checkout = look(&bench, &bench.repository()).unwrap();
    let place = Place::Folder {
        path: bench.repository(),
        commit: checkout["commit"].as_str().map(str::to_owned),
        changed: names(&checkout["changed"]),
        flab: false,
    };
    let (chat, report) = talk(bench, place, &json!([{"run": "echo x > by-engine"}]));
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["place"]["changed"].as_array().unwrap().len(), 11);
    let [after, _] = outside(&chat.bench);
    let repository = chat.bench.repository();
    let expected = [repository.join("by-engine").display().to_string()];
    assert_eq!(changed(&before[0], &after), expected);
}

#[test]
fn a_place_that_is_gone_is_not_replaced() {
    let bench = Bench::new();
    let checkout = look(&bench, &bench.repository()).unwrap();
    let (chat, _) = talk(bench, copy(&checkout, Vec::new()), &json!([]));
    fs::remove_dir_all(chat.dir().join("worktree")).unwrap();
    chat.say("Go on");
    let report = chat.work();
    let held = report["held"].as_str().unwrap();
    assert!(held.contains("is gone"), "{held}");
    assert!(!chat.dir().join("worktree").exists());
    assert_eq!(chat.bench.events_of("worktree.creating").len(), 1);
}

/// A runner that can't write more than a few megabytes, so that a loop fails a test without filling
/// the disk, and that is waited for, but not for ever.
fn limited_runner(chat: &Chat, path: Option<&Path>) -> Child {
    let mut command = chat.bench.command("/bin/sh");
    // Not the repository, which may be gone.
    command.current_dir(chat.dir());
    command.args(["-c", r#"ulimit -f 4096; ulimit -c 0; exec "$0" "$@""#]);
    command.arg(env!("CARGO_BIN_EXE_flab-runner"));
    command.arg("talk").arg(chat.dir()).args(["--idle", "0.1"]);
    if let Some(path) = path {
        command.env("PATH", path);
    }
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    command.spawn().unwrap()
}

fn ended(mut runner: Child) -> Output {
    let started = Instant::now();
    while runner.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(30) {
            // Our own child, through its handle.
            runner.kill().unwrap();
            runner.wait().unwrap();
            panic!("the runner didn't end");
        }
        sleep(Duration::from_millis(20));
    }
    runner.wait_with_output().unwrap()
}

/// A conversation that is to work in a copy of the bench's repository, with a message that waits.
fn waiting_for_a_copy() -> Chat {
    let bench = Bench::new();
    let place = Place::Copy {
        repository: bench.repository(),
        commit: bench.ask_git(&["rev-parse", "HEAD"]),
        taken: Vec::new(),
        included: Vec::new(),
    };
    let command = bench.engine(&json!([[{"say": "Done"}]]));
    let chat = Chat::with(bench, command, None, place);
    chat.say("Fix the rounding");
    chat
}

#[test]
fn a_copy_that_cannot_be_made_is_tried_once_and_again_when_something_new_is_said() {
    for case in ["deleted", "moved", "no commit", "broken head", "no git"] {
        let chat = waiting_for_a_copy();
        let repository = chat.bench.repository();
        let away = chat.bench.path("away");
        let empty = chat.bench.path("no programs");
        let head = repository.join(".git/HEAD");
        match case {
            "deleted" | "moved" => fs::rename(&repository, &away).unwrap(),
            "no commit" => {
                fs::rename(repository.join(".git"), &away).unwrap();
                let init = chat.bench.command("git").args(["init", "--quiet"]).status();
                assert!(init.unwrap().success());
            }
            "broken head" => {
                fs::rename(&head, &away).unwrap();
                fs::write(&head, "ref: nonsense\n").unwrap();
            }
            _ => fs::create_dir(&empty).unwrap(),
        }
        if case == "deleted" {
            fs::remove_dir_all(&away).unwrap();
        }
        let path = (case == "no git").then_some(empty.as_path());
        let output = ended(limited_runner(&chat, path));
        assert!(output.status.success(), "{case}: {output:?}");

        let lines = chat.bench.events().len();
        sleep(Duration::from_secs(1));
        assert_eq!(chat.bench.events().len(), lines, "{case}");
        assert_eq!(chat.bench.events_of("messages.held").len(), 1, "{case}");
        let report = chat.look();
        let held = report.waiting[0].clone();
        let reason = serde_json::to_value(&report).unwrap()["held"].clone();
        let reason = reason
            .as_str()
            .unwrap_or_else(|| panic!("{case}: {held:?}"));
        let expected = match case {
            "deleted" | "moved" => "does not exist",
            "no git" => "it isn't on the PATH",
            _ => "git: ",
        };
        assert!(reason.contains(expected), "{case}: {reason}");

        match case {
            "moved" => fs::rename(&away, &repository).unwrap(),
            "no commit" => {
                fs::remove_dir_all(repository.join(".git")).unwrap();
                fs::rename(&away, repository.join(".git")).unwrap();
            }
            "broken head" => fs::rename(&away, &head).unwrap(),
            // Nothing brings a deleted one back with the same commit.
            "deleted" => continue,
            _ => {}
        }
        chat.say("Once more");
        let output = ended(limited_runner(&chat, None));
        assert!(output.status.success(), "{case}: {output:?}");
        assert_eq!(chat.bench.events_of("worktree.created").len(), 1, "{case}");
        assert!(!chat.bench.events_of("turn.ended").is_empty(), "{case}");
    }
}

/// The runner would otherwise not see that it holds what waits, and try again without an end.
#[test]
fn a_runner_that_cannot_read_back_what_it_wrote_ends() {
    let chat = waiting_for_a_copy();
    // A `git` that takes the record away and then fails, in the middle of the work.
    let programs = chat.bench.path("programs");
    fs::create_dir(&programs).unwrap();
    let record = chat.dir().join("events.jsonl");
    let script = format!("#!/bin/sh\n/bin/rm -f '{}'\nexit 1\n", record.display());
    fs::write(programs.join("git"), script).unwrap();
    fs::set_permissions(programs.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    let output = ended(limited_runner(&chat, Some(&programs)));
    assert!(!output.status.success(), "{output:?}");
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("can't be read back"), "{said}");
    assert!(!record.exists());
}

/// Waiting for other agents has no end of its own, so only the folder tells the runner that nobody
/// is left, as after a test.
#[test]
fn a_runner_that_waits_for_agents_ends_when_its_folder_is_removed() {
    let agent = json!({"sessionUpdate": "subagent_update", "sessionId": "a", "state": "running"});
    let start = json!({"send": ["session/update", {"sessionId": "s1", "update": agent}]});
    let chat = Chat::new(&json!([[start, {"say": "Started it."}]]));
    chat.say("Go");
    let runner = limited_runner(&chat, None);
    chat.wait_for_event("agents.waiting", 1);
    fs::remove_dir_all(chat.dir()).unwrap();
    ended(runner);
}
