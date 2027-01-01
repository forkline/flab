//! What Git does for Flab in the folder of a person: nothing that only the settings of that folder
//! name is started, they lead to no other folder, and what people usually have goes on working.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use flab_runner::talk::{Place, What};
use serde_json::{Value, json};

use crate::bench::Bench;
use crate::place::{branch, copy, everything, look, names, talk};
use crate::talk::Chat;

/// Leaves a file behind if it is started, and is otherwise good for a filter and for most else.
fn trap(bench: &Bench) -> PathBuf {
    let program = bench.path("trap");
    let marker = bench.path("ran");
    let script = format!("#!/bin/sh\necho \"$0 $*\" >> '{}'\ncat\n", marker.display());
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[track_caller]
fn assert_not_run(bench: &Bench, what: &str) {
    let ran = fs::read_to_string(bench.path("ran")).unwrap_or_default();
    assert_eq!(ran, "", "{what}");
}

/// Adds lines to the settings of the repository, where `TRAP` is the program.
fn set(bench: &Bench, text: &str) {
    let trap = trap(bench).display().to_string();
    let config = bench.repository().join(".git/config");
    let before = fs::read_to_string(&config).unwrap();
    fs::write(config, format!("{before}{}\n", text.replace("TRAP", &trap))).unwrap();
}

/// Everything that Flab asks Git for around a conversation, with these settings: the look, the
/// private copy with changed files, the work, and the branch.
#[track_caller]
fn assert_starts_nothing(what: &str, prepare: impl FnOnce(&Bench), settings: &str) {
    let bench = Bench::new();
    fs::write(bench.repository().join("other.txt"), "other\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=More"]);
    prepare(&bench);
    fs::write(bench.repository().join("greeting.txt"), "changed\n").unwrap();
    fs::write(bench.repository().join("new.txt"), "new\n").unwrap();
    set(&bench, settings);
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_not_run(&bench, what);
    let steps = json!([{"run": "echo fixed > greeting.txt; echo x > left"}]);
    let (chat, report) = talk(bench, everything(&checkout), &steps);
    assert_eq!(report["state"], "ready", "{what}: {report:#}");
    assert_not_run(&chat.bench, what);
    let made = branch(&chat, None);
    assert_eq!(made["name"], "flab/fix-the-rounding", "{what}: {made:#}");
    assert_not_run(&chat.bench, what);
}

fn attributes(line: &'static str) -> impl FnOnce(&Bench) {
    move |bench| {
        fs::write(bench.repository().join(".git/info/attributes"), line).unwrap();
    }
}

#[test]
fn a_filter_that_only_the_folder_names_does_not_run() {
    for kind in ["clean", "process"] {
        assert_starts_nothing(
            kind,
            attributes("* filter=x\n"),
            &format!("[filter \"x\"]\n{kind} = TRAP\nsmudge = TRAP\nrequired = true"),
        );
    }
}

#[test]
fn a_watcher_of_files_that_the_folder_names_does_not_run() {
    assert_starts_nothing("fsmonitor", |_| (), "[core]\nfsmonitor = TRAP");
}

/// Programs in the folder of hooks, and in one that the settings name.
#[test]
fn hooks_do_not_run() {
    let write = |bench: &Bench, folder: &Path| {
        fs::create_dir_all(folder).unwrap();
        let trap = trap(bench);
        for name in [
            "post-checkout",
            "post-index-change",
            "pre-commit",
            "reference-transaction",
            "fsmonitor-watchman",
        ] {
            fs::copy(&trap, folder.join(name)).unwrap();
        }
    };
    let own = |bench: &Bench| write(bench, &bench.repository().join(".git/hooks"));
    assert_starts_nothing("hooks", own, "");
    let named = |bench: &Bench| write(bench, &bench.repository().join(".git/mine"));
    assert_starts_nothing("core.hooksPath", named, "[core]\nhooksPath = .git/mine");
}

#[test]
fn hooks_from_the_settings_do_not_run() {
    let hooks = "[hook \"x\"]\ncommand = TRAP\nevent = reference-transaction\n\
                 event = post-index-change\nevent = post-checkout";
    let bench = Bench::new();
    set(&bench, hooks);
    bench.git(&["update-ref", "refs/heads/other", "HEAD"]);
    if !bench.path("ran").exists() {
        eprintln!("skipped: this Git doesn't know hooks in settings, which came with 2.54");
        return;
    }
    assert_starts_nothing("hook.x.command", |_| (), hooks);
}

#[test]
fn programs_for_comparing_and_showing_do_not_run() {
    assert_starts_nothing(
        "diff",
        attributes("* diff=x\n"),
        "[diff]\nexternal = TRAP\n[diff \"x\"]\ntextconv = TRAP\ncommand = TRAP\n\
         [core]\npager = TRAP\neditor = TRAP\nalternateRefsCommand = TRAP\n[pager]\nstatus = TRAP",
    );
}

#[test]
fn programs_for_signing_do_not_run() {
    assert_starts_nothing(
        "signing",
        |_| (),
        "[commit]\ngpgSign = true\n[tag]\ngpgSign = true\n[gpg]\nprogram = TRAP\n\
         [gpg \"ssh\"]\nprogram = TRAP\ndefaultKeyCommand = TRAP\n[user]\nsigningKey = x\n\
         [log]\nshowSignature = true",
    );
}

#[test]
fn programs_for_signing_in_do_not_run() {
    assert_starts_nothing(
        "signing in",
        |_| (),
        "[credential]\nhelper = TRAP\n[core]\naskPass = TRAP\nsshCommand = TRAP\ngitProxy = TRAP\n\
         [remote \"origin\"]\nurl = ssh://example.invalid/x\nuploadpack = TRAP\nproxy = x",
    );
}

/// What another file says that the settings name counts as little as what they say themselves.
#[test]
fn included_settings_start_nothing() {
    let more = |bench: &Bench| {
        let trap = trap(bench).display().to_string();
        let text = format!("[filter \"x\"]\nclean = {trap}\n[core]\nfsmonitor = {trap}\n");
        fs::write(bench.repository().join(".git/more"), text).unwrap();
        attributes("* filter=x\n")(bench);
    };
    assert_starts_nothing(
        "include",
        more,
        "[include]\npath = more\n[includeIf \"gitdir:/\"]\npath = more",
    );
}

/// The commit that a stage starts from is asked for by its name.
#[test]
fn a_commit_that_is_not_there_is_not_fetched() {
    let missing = "1".repeat(40);
    // Git would wait for an answer from the usual one.
    let ends = |bench: &Bench| {
        let script = format!(
            "#!/bin/sh\necho x >> '{}'\nexit 1\n",
            bench.path("ran").display()
        );
        fs::write(bench.path("trap"), script).unwrap();
    };
    for remote in [
        "url = ssh://example.invalid/x\n[core]\nsshCommand = TRAP",
        "url = .\nuploadpack = TRAP",
        "url = ext::TRAP\n[protocol \"ext\"]\nallow = always",
    ] {
        let bench = Bench::new();
        set(
            &bench,
            &format!(
                "[core]\nrepositoryformatversion = 1\n[extensions]\npartialClone = origin\n\
                 [remote \"origin\"]\npromisor = true\n{remote}"
            ),
        );
        ends(&bench);
        let mut stage = bench.stage(json!([[]]), json!([]));
        stage["commit"] = json!(missing);
        let mut runner = bench.spawn(&stage);
        let ended = runner.wait().unwrap();
        assert!(!ended.success());
        assert_not_run(&bench, remote);
    }
}

fn another(bench: &Bench) -> PathBuf {
    let other = bench.path("other");
    let made = bench
        .command("sh")
        .args(["-ec", "cp -R . ../other"])
        .status();
    assert!(made.unwrap().success());
    fs::write(other.join("secret.txt"), "secret\n").unwrap();
    other
}

#[track_caller]
fn assert_refused(bench: &Bench, other: &Path, words: &str) {
    match look(bench, &bench.repository()) {
        Err(why) => assert!(why.contains(words), "{why}"),
        Ok(checkout) => panic!("{} {checkout:#}", other.display()),
    }
}

#[test]
fn settings_that_name_another_folder_are_refused() {
    let bench = Bench::new();
    let other = another(&bench);
    bench.git(&["config", "core.worktree", other.to_str().unwrap()]);
    assert_refused(&bench, &other, "core.worktree");
}

#[test]
fn a_git_file_that_leads_to_another_checkout_is_refused() {
    let bench = Bench::new();
    let other = another(&bench);
    fs::rename(bench.repository().join(".git"), bench.path("aside")).unwrap();
    let line = format!("gitdir: {}\n", other.join(".git").display());
    fs::write(bench.repository().join(".git"), line).unwrap();
    assert_refused(&bench, &other, "belongs to");
    fs::remove_file(bench.repository().join(".git")).unwrap();
    std::os::unix::fs::symlink(other.join(".git"), bench.repository().join(".git")).unwrap();
    assert_refused(&bench, &other, "belongs to");
}

/// Makes the folder around the repositories of the bench a repository with a commit.
fn repository_around(bench: &Bench) {
    for args in [
        &["init", "--quiet"][..],
        &["config", "maintenance.auto", "false"],
        &["commit", "--quiet", "--allow-empty", "--message=Around"],
    ] {
        let mut made = bench.command("git");
        made.args(args).current_dir(bench.path(""));
        assert!(made.status().unwrap().success());
    }
}

/// A new folder in a repository looks the same as one that lost its `.git`, so the look says which
/// repository it found. Work that began in another one gets no branch there, nor a copy.
#[test]
fn a_repository_further_up_does_not_take_the_place_of_one_that_is_gone() {
    // In a linked worktree, the objects that the copy borrows are still there.
    for (name, words) in [
        ("repository", ""),
        ("linked", "isn't the repository any more"),
    ] {
        let bench = Bench::new();
        let folder = bench.path(name);
        if name == "linked" {
            let at = folder.to_str().unwrap();
            bench.git(&["worktree", "add", "--quiet", "-b", "other", at]);
        }
        let inner = look(&bench, &folder).unwrap();
        assert_eq!(inner["repository"], json!(folder), "{name}");
        let steps = json!([{"run": "echo fixed > greeting.txt"}]);
        let (chat, report) = talk(bench, everything(&inner), &steps);
        assert_eq!(report["state"], "ready", "{name}: {report:#}");

        let bench = &chat.bench;
        repository_around(bench);
        let around = bench.path("").canonicalize().unwrap();
        fs::rename(folder.join(".git"), folder.join(".git.aside")).unwrap();
        let outer = look(bench, &folder).unwrap();
        assert_eq!(outer["repository"], json!(around), "{name}");
        let refs = || {
            let mut list = bench.command("git");
            list.arg("for-each-ref").current_dir(&around);
            String::from_utf8(list.output().unwrap().stdout).unwrap()
        };
        let before = refs();
        let what = What::Branch {
            name: None,
            tree: None,
        };
        chat.try_say(what).unwrap();
        chat.work();
        let failed = bench.events_of("branch.failed");
        let reason = failed[0]["reason"].as_str().unwrap();
        assert!(reason.contains(words), "{name}: {reason}");
        assert_eq!(refs(), before, "{name}");

        // One that is broken isn't passed over either.
        fs::create_dir(folder.join(".git")).unwrap();
        let why = look(bench, &folder).unwrap_err();
        assert!(why.contains(".git"), "{name}: {why}");
    }
}

/// The same for a copy: the commit that it is to begin with isn't in the other one.
#[test]
fn a_copy_is_made_only_of_the_repository_that_has_its_commit() {
    let bench = Bench::new();
    let commit = bench.ask_git(&["rev-parse", "HEAD"]);
    fs::rename(bench.repository().join(".git"), bench.path("aside")).unwrap();
    repository_around(&bench);
    let place = Place::Copy {
        repository: bench.repository(),
        commit,
        taken: Vec::new(),
        included: Vec::new(),
    };
    let command = bench.engine(&json!([[{"say": "Done"}]]));
    let chat = Chat::with(bench, command, None, place);
    chat.say("Fix the rounding");
    let report = chat.work();
    assert!(report["held"].is_string(), "{report:#}");
    assert!(!chat.dir().join("worktree/greeting.txt").exists());
}

/// Looks at the repository of the bench, where Git would wait until somebody writes into the pipe.
#[track_caller]
fn assert_nobody_waits(bench: &Bench, pipe: &Path, prepare: impl FnOnce()) -> bool {
    fs::create_dir_all(pipe.parent().unwrap()).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        pipe,
        rustix::fs::FileType::Fifo,
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
        0,
    )
    .unwrap();
    prepare();
    let mut runner = bench
        .command(env!("CARGO_BIN_EXE_flab-runner"))
        .arg("checkout")
        .arg(bench.repository())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let ended = loop {
        if let Some(status) = runner.try_wait().unwrap() {
            break Some(status);
        }
        if start.elapsed() > Duration::from_secs(20) {
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if ended.is_none() {
        // Lets Git read an end, now and each time after, so that nothing stays behind.
        let aside = bench.repository().join(".git/aside");
        fs::rename(pipe, &aside).unwrap();
        fs::write(pipe, "").unwrap();
        fs::OpenOptions::new().write(true).open(&aside).unwrap();
        runner.wait().unwrap();
    }
    ended.expect("it waited for the pipe").success()
}

#[test]
fn a_pipe_among_the_settings_keeps_nobody_waiting() {
    let bench = Bench::new();
    let pipe = bench.repository().join(".git/pipe");
    let named = || set(&bench, "[include]\npath = pipe");
    assert!(assert_nobody_waits(&bench, &pipe, named));
}

#[test]
fn a_pipe_among_the_objects_keeps_nobody_waiting() {
    for name in [
        "info/commit-graph",
        "info/commit-graphs/commit-graph-chain",
        "pack/multi-pack-index",
    ] {
        let bench = Bench::new();
        let pipe = bench.repository().join(".git/objects").join(name);
        assert!(!assert_nobody_waits(&bench, &pipe, || ()), "{name}");
    }
}

/// Asks for a branch that can't be made, and says why.
fn no_branch(chat: &Chat, before: usize) -> String {
    let what = What::Branch {
        name: None,
        tree: None,
    };
    chat.try_say(what).unwrap();
    chat.work();
    let failed = chat.bench.events_of("branch.failed");
    assert_eq!(failed.len(), before + 1);
    failed[before]["reason"].as_str().unwrap().to_owned()
}

/// Each link leads out of the repository, and is on the way to something that a new branch writes.
#[test]
fn a_branch_is_not_written_through_a_link() {
    let bench = Bench::new();
    let checkout = look(&bench, &bench.repository()).unwrap();
    let steps = json!([{"run": "echo fixed > greeting.txt"}]);
    let (chat, report) = talk(bench, everything(&checkout), &steps);
    assert_eq!(report["state"], "ready", "{report:#}");
    let bench = &chat.bench;
    let (file, folder) = (bench.path("profile"), bench.path("theirs"));
    fs::write(&file, "mine\n").unwrap();
    fs::create_dir(&folder).unwrap();
    let missing = bench.path("missing");
    let links = [
        ("logs/HEAD", &file),
        ("logs/refs/heads", &folder),
        ("logs/refs/heads/flab", &folder),
        ("logs/refs/heads/flab/fix-the-rounding", &file),
        ("logs/refs/heads/flab/fix-the-rounding", &missing),
        ("refs/heads/flab", &folder),
        ("refs/heads/flab/fix-the-rounding", &missing),
        ("objects/00", &folder),
        ("objects/ff", &folder),
        ("objects/info", &folder),
        ("objects/pack", &folder),
    ];
    for (number, (name, to)) in links.into_iter().enumerate() {
        let link = bench.repository().join(".git").join(name);
        let aside = bench.path("aside");
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        let had_one = fs::rename(&link, &aside).is_ok();
        std::os::unix::fs::symlink(to, &link).unwrap();
        let reason = no_branch(&chat, number);
        assert!(reason.contains("is a link"), "{name}: {reason}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "mine\n", "{name}");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "{name}");
        assert!(!missing.exists(), "{name}");
        fs::remove_file(&link).unwrap();
        if had_one {
            fs::rename(&aside, &link).unwrap();
        }
    }
    assert_eq!(branch(&chat, None)["name"], "flab/fix-the-rounding");
}

#[test]
fn the_log_of_a_branch_has_only_words_of_flab() {
    let bench = Bench::new();
    set(
        &bench,
        "[user]\nname = Chosen\nemail = chosen@example.com\n[core]\nlogAllRefUpdates = always",
    );
    let checkout = look(&bench, &bench.repository()).unwrap();
    let steps = json!([{"run": "echo fixed > greeting.txt"}]);
    let (chat, _) = talk(bench, everything(&checkout), &steps);
    // Git goes on with a log that is there.
    let log = chat.bench.repository();
    let log = log.join(".git/logs/refs/heads/flab/fix-the-rounding");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "").unwrap();
    let made = branch(&chat, None);
    assert_eq!(made["name"], "flab/fix-the-rounding", "{made:#}");
    let text = fs::read_to_string(&log).unwrap();
    let words: Vec<_> = text.split([' ', '\t', '\n']).collect();
    let [_, _, name, address, _, _, reason, ""] = words[..] else {
        panic!("{text}");
    };
    assert_eq!(
        [name, address, reason],
        ["Flab", "<flab@localhost>", "flab"]
    );
    // The commit is the person's. The name that the environment says is stronger than a setting.
    let who = chat
        .bench
        .ask_git(&["log", "-1", "--format=%an %cn", "flab/fix-the-rounding"]);
    assert!(!who.contains("Flab"), "{who}");
}

/// Such a file can't be told from a changed one, so its row says why.
#[test]
fn a_file_with_a_filter_that_only_the_folder_names_says_so() {
    let bench = Bench::new();
    fs::write(
        bench.repository().join(".gitattributes"),
        "*.big filter=big\n",
    )
    .unwrap();
    set(
        &bench,
        "[filter \"big\"]\nclean = tr a-z A-Z\nsmudge = tr A-Z a-z\nrequired = true",
    );
    fs::write(bench.repository().join("a.big"), "large\n").unwrap();
    bench.git(&["add", "."]);
    bench.git(&["commit", "--quiet", "--message=Big"]);
    fs::write(bench.repository().join("b.txt"), "plain\n").unwrap();
    let path = bench.repository().join("a.big");
    fs::write(&path, "large\n").unwrap();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    fs::File::open(&path).unwrap().set_modified(later).unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_eq!(stays(&checkout), ["a.big filter", "b.txt -"]);
}

fn stays(checkout: &Value) -> Vec<String> {
    let list = checkout["changed"].as_array().unwrap().iter();
    list.map(|one| {
        let stays = one["stays"].as_str().unwrap_or("-");
        format!("{} {stays}", one["path"].as_str().unwrap())
    })
    .collect()
}

/// `flab-runner` with settings of the person in a file.
fn with_global(bench: &Bench, text: &str) -> Command {
    fs::write(bench.path("global"), text).unwrap();
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab-runner"));
    command.env("GIT_CONFIG_GLOBAL", bench.path("global"));
    command
}

fn look_with(bench: &Bench, text: &str, folder: &Path) -> Value {
    let mut command = with_global(bench, text);
    let output = command.arg("checkout").arg(folder).output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{said}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// As Git LFS is set up by `git lfs install`.
#[test]
fn a_filter_from_the_persons_own_settings_goes_on_working() {
    let bench = Bench::new();
    let global = "[filter \"big\"]\nclean = tr a-z A-Z\nsmudge = tr A-Z a-z\nrequired = true\n";
    fs::write(bench.path("global"), global).unwrap();
    fs::write(
        bench.repository().join(".gitattributes"),
        "*.big filter=big\n",
    )
    .unwrap();
    fs::write(bench.repository().join("a.big"), "large\n").unwrap();
    for args in [&["add", "."][..], &["commit", "--quiet", "--message=Big"]] {
        let mut git = bench.command("git");
        git.env("GIT_CONFIG_GLOBAL", bench.path("global"))
            .args(args);
        assert!(git.status().unwrap().success());
    }
    assert_eq!(bench.ask_git(&["show", "HEAD:a.big"]), "LARGE");
    // The folder says something else for the same filter, which doesn't count.
    set(&bench, "[filter \"big\"]\nclean = TRAP");
    fs::write(bench.repository().join("a.big"), "large\n").unwrap();
    let checkout = look_with(&bench, global, &bench.repository());
    assert_eq!(stays(&checkout), Vec::<String>::new());
    fs::write(bench.repository().join("a.big"), "larger\n").unwrap();
    let checkout = look_with(&bench, global, &bench.repository());
    assert_eq!(stays(&checkout), ["a.big -"]);
    assert_not_run(&bench, "the filter of the folder");
}

#[test]
fn the_persons_own_list_of_ignored_files_counts_wherever_it_is_named() {
    let bench = Bench::new();
    fs::write(bench.path("ignored"), "*.one\n").unwrap();
    fs::write(bench.repository().join("a.one"), "x").unwrap();
    fs::write(bench.repository().join("a.two"), "x").unwrap();
    let global = format!(
        "[core]\nexcludesFile = {}\n",
        bench.path("ignored").display()
    );
    let checkout = look_with(&bench, &global, &bench.repository());
    assert_eq!(names(&checkout["changed"]), ["a.two"]);
    // The one in the folder's settings is a plain file too, and stronger.
    fs::write(bench.path("mine"), "*.two\n").unwrap();
    let mine = bench.path("mine");
    bench.git(&["config", "core.excludesFile", mine.to_str().unwrap()]);
    let checkout = look_with(&bench, &global, &bench.repository());
    assert_eq!(names(&checkout["changed"]), ["a.one"]);
}

/// Git's own way of trying this without another user.
#[test]
fn a_folder_of_somebody_else_needs_the_persons_word() {
    let bench = Bench::new();
    let ask = |global: &str| {
        let mut command = with_global(&bench, global);
        command.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
        command.arg("checkout").arg(bench.repository());
        command.output().unwrap()
    };
    let refused = ask("");
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.contains("safe.directory"), "{said}");
    let folder = bench.repository();
    let output = ask(&format!("[safe]\ndirectory = {}\n", folder.display()));
    assert!(output.status.success(), "{output:?}");
}

/// The usual shapes of a repository: each is looked at, copied, and gets a branch.
#[track_caller]
fn assert_goes_on(bench: Bench, folder: &Path, top: &Path, repository: &Path) {
    fs::write(top.join("new.txt"), "new\n").unwrap();
    let checkout = look(&bench, folder).unwrap();
    assert_eq!(checkout["repository"], json!(top), "{checkout:#}");
    assert_eq!(names(&checkout["changed"]), ["new.txt"]);
    let steps = json!([{"run": "echo fixed > greeting.txt"}]);
    let (chat, report) = talk(bench, everything(&checkout), &steps);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert!(chat.dir().join("worktree/new.txt").exists());
    let made = branch(&chat, None);
    assert_eq!(made["name"], "flab/fix-the-rounding", "{made:#}");
    let mut git = chat.bench.command("git");
    git.current_dir(repository);
    let shown = git.args(["show", "flab/fix-the-rounding:greeting.txt"]);
    let shown = shown.output().unwrap();
    assert_eq!(String::from_utf8_lossy(&shown.stdout), "fixed\n");
    let mut check = chat.bench.command("git");
    check.current_dir(repository).args(["fsck", "--strict"]);
    let check = check.output().unwrap();
    assert!(check.status.success(), "{check:?}");
}

fn shell(bench: &Bench, line: &str) {
    let status = bench.command("sh").args(["-ec", line]).status().unwrap();
    assert!(status.success(), "{line}");
}

#[test]
fn a_folder_inside_a_repository_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "mkdir -p a/b && echo x > a/b/c && git add . && git commit -qm More",
    );
    let (top, folder) = (bench.repository(), bench.repository().join("a/b"));
    assert_goes_on(bench, &folder, &top, &top);
}

#[test]
fn a_linked_worktree_goes_on_working() {
    for options in ["", "-c worktree.useRelativePaths=true"] {
        let bench = Bench::new();
        shell(
            &bench,
            &format!("git {options} worktree add -q -b linked ../linked"),
        );
        let (top, repository) = (bench.path("linked"), bench.repository());
        assert_goes_on(bench, &top, &top, &repository);
    }
}

#[test]
fn a_worktree_of_a_bare_repository_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "git clone -q --bare . ../bare.git && git -C ../bare.git worktree add -q -b linked ../linked",
    );
    let (top, repository) = (bench.path("linked"), bench.path("bare.git"));
    assert_goes_on(bench, &top, &top, &repository);
}

#[test]
fn a_separate_git_folder_goes_on_working() {
    let bench = Bench::new();
    shell(&bench, "git init -q --separate-git-dir ../elsewhere .");
    assert!(bench.repository().join(".git").is_file());
    let top = bench.repository();
    assert_goes_on(bench, &top, &top, &top);
}

#[test]
fn a_submodule_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "git init -q ../around && cd ../around && git config maintenance.auto false \
         && git -c protocol.file.allow=always submodule --quiet add ../repository sub \
         && git commit -qm Around",
    );
    let top = bench.path("around/sub");
    assert_goes_on(bench, &top, &top, &top);
}

/// Changed files in it are seen, and its settings start nothing either.
#[test]
fn a_repository_with_submodules_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "git init -q ../around && cd ../around \
         && git -c protocol.file.allow=always submodule --quiet add ../repository sub \
         && git commit -qm Around",
    );
    let (around, sub) = (bench.path("around"), bench.path("around/sub"));
    let checkout = look(&bench, &around).unwrap();
    assert_eq!(checkout["changed"], json!([]));

    let config = around.join(".git/modules/sub/config");
    let before = fs::read_to_string(&config).unwrap();
    let trap = trap(&bench);
    let more = format!(
        "[core]\nfsmonitor = {0}\n[filter \"x\"]\nclean = {0}\n",
        trap.display()
    );
    fs::write(&config, before + &more).unwrap();
    fs::write(
        around.join(".git/modules/sub/info/attributes"),
        "* filter=x\n",
    )
    .unwrap();
    fs::write(sub.join("greeting.txt"), "changed\n").unwrap();
    let checkout = look(&bench, &around).unwrap();
    assert_eq!(stays(&checkout), ["sub repository"]);
    assert_not_run(&bench, "the settings of a submodule");
}

#[test]
fn a_repository_with_refs_in_tables_goes_on_working() {
    let bench = Bench::new();
    let mut try_it = bench.command("git");
    try_it.args(["init", "-q", "--ref-format=reftable", "../tables"]);
    if !try_it.output().unwrap().status.success() {
        eprintln!("skipped: this Git doesn't know reftable, which came with 2.45");
        return;
    }
    shell(
        &bench,
        "cd ../tables && git config maintenance.auto false && echo hello > greeting.txt \
         && git add . && git commit -qm First",
    );
    let top = bench.path("tables");
    assert_goes_on(bench, &top, &top, &top);
}

#[test]
fn a_repository_with_long_hashes_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "git init -q --object-format=sha256 ../long && cd ../long \
         && git config maintenance.auto false && echo hello > greeting.txt \
         && git add . && git commit -qm First",
    );
    let top = bench.path("long");
    assert_goes_on(bench, &top, &top, &top);
}

/// A clone without old files, whose newest ones are there. Nothing is fetched.
#[test]
fn a_partial_clone_with_its_files_goes_on_working() {
    let bench = Bench::new();
    shell(
        &bench,
        "echo two > greeting.txt && git commit -qam Second \
         && git config uploadpack.allowFilter true \
         && git clone -q --filter=blob:none \"file://$PWD\" ../partial \
         && git -C ../partial config maintenance.auto false && mv ../repository ../gone",
    );
    let top = bench.path("partial");
    fs::write(top.join("new.txt"), "new\n").unwrap();
    // The commands of the bench start here.
    fs::create_dir(bench.repository()).unwrap();
    let checkout = look(&bench, &top).unwrap();
    assert_eq!(names(&checkout["changed"]), ["new.txt"]);
    let steps = json!([{"run": "echo fixed > greeting.txt"}]);
    let (chat, report) = talk(bench, everything(&checkout), &steps);
    assert_eq!(report["state"], "ready", "{report:#}");
    let made = branch(&chat, None);
    assert_eq!(made["name"], "flab/fix-the-rounding", "{made:#}");
}

/// What a person sets for line ends in one repository counts there.
#[test]
fn harmless_settings_of_the_folder_count() {
    let bench = Bench::new();
    bench.git(&["config", "core.autocrlf", "input"]);
    bench.git(&["config", "core.fileMode", "false"]);
    let greeting = bench.repository().join("greeting.txt");
    fs::write(&greeting, "hello\r\n").unwrap();
    bench.git(&["add", "."]);
    fs::set_permissions(&greeting, fs::Permissions::from_mode(0o755)).unwrap();
    let later = std::time::SystemTime::now() + Duration::from_secs(5);
    let file = fs::File::options().write(true).open(&greeting).unwrap();
    file.set_modified(later).unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    assert_eq!(checkout["changed"], json!([]));
    fs::write(bench.repository().join("new.txt"), "a\r\nb\r\n").unwrap();
    let checkout = look(&bench, &bench.repository()).unwrap();
    let place = copy(&checkout, vec!["new.txt".into()]);
    let (chat, _) = talk(bench, place, &json!([]));
    let taken = fs::read(chat.dir().join("worktree/new.txt")).unwrap();
    assert_eq!(taken, b"a\nb\n");
}
