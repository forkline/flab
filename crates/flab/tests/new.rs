//! `flab new connector`, and what `flab check` says about the mistakes that are made first. Every
//! folder is a temporary one, and no test needs a toolchain for WebAssembly: a new connector in Rust
//! comes with its `.wasm`.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

fn flab(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flab"))
        .args(args)
        .current_dir(folder)
        .env("FLAB_DATA_DIR", folder.join("data"))
        .env_remove("FLAB_RUN_DIR")
        .output()
        .unwrap()
}

fn said(output: &Output) -> String {
    let both = [&output.stdout[..], &output.stderr[..]].concat();
    String::from_utf8(both).unwrap()
}

fn new(folder: &Path, name: &str, language: &str) -> Output {
    let args = [
        "new",
        "connector",
        name,
        "--in",
        ".",
        "--language",
        language,
    ];
    flab(folder, &args)
}

/// Changes a file of the connector, which has to have this text.
fn change(connector: &Path, file: &str, from: &str, to: &str) {
    let path = connector.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{file} has no `{from}`");
    fs::write(path, text.replacen(from, to, 1)).unwrap();
}

#[test]
fn what_is_new_passes_the_check_in_both_languages() {
    for (language, main) in [("typescript", "main.ts"), ("rust", "main.wasm")] {
        let folder = tempfile::tempdir().unwrap();
        let made = new(folder.path(), "shop-tasks", language);
        assert!(made.status.success(), "{}", said(&made));
        assert!(said(&made).contains("flab check"), "{}", said(&made));
        // With `--in`, nothing of Flab's own is needed or made.
        assert!(!folder.path().join("data").exists());
        let connector = folder.path().join("connectors/shop-tasks");
        assert!(connector.join(main).is_file());
        let about = fs::read_to_string(connector.join("extension.yaml")).unwrap();
        assert!(about.contains("title: \"Shop tasks\""), "{about}");

        let checked = flab(folder.path(), &["check", "connectors/shop-tasks"]);
        assert_eq!(
            said(&checked),
            "connectors/shop-tasks, “one open issue”: 1 ticket (shop#7)\n\
             connectors/shop-tasks, “no sign-in”: it says “The server wants a sign-in.”\n\
             Checked 1 connector. Everything is valid.\n",
            "{language}"
        );
    }
}

#[test]
fn a_new_connector_writes_over_nothing_and_takes_only_names_that_work() {
    let folder = tempfile::tempdir().unwrap();
    let theirs = folder.path().join("connectors/mine");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("main.ts"), "theirs").unwrap();
    let made = new(folder.path(), "mine", "typescript");
    assert!(!made.status.success());
    assert!(said(&made).contains("there is already"), "{}", said(&made));
    assert_eq!(
        fs::read_to_string(theirs.join("main.ts")).unwrap(),
        "theirs"
    );
    assert_eq!(fs::read_dir(&theirs).unwrap().count(), 1);

    let long = "x".repeat(100);
    for name in ["a b", "../out", ".hidden", "a/b", "", "github", &long] {
        let made = new(folder.path(), name, "typescript");
        assert!(!made.status.success(), "{name}: {}", said(&made));
    }
    let names: Vec<_> = fs::read_dir(folder.path().join("connectors"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["mine"]);
    assert!(!folder.path().join("out").exists());
}

#[test]
fn a_new_connector_goes_into_the_flab_repository_of_settings() {
    let folder = tempfile::tempdir().unwrap();
    let args = ["new", "connector", "tasks"];
    let unknown = flab(folder.path(), &args);
    assert!(!unknown.status.success());
    assert!(
        said(&unknown).contains("--in <folder>"),
        "{}",
        said(&unknown)
    );

    let repository = folder.path().join("repository");
    fs::create_dir(&repository).unwrap();
    let settings = serde_json::json!({ "flab_repository": repository });
    fs::write(
        folder.path().join("data/settings.json"),
        settings.to_string(),
    )
    .unwrap();
    let made = flab(folder.path(), &args);
    assert!(made.status.success(), "{}", said(&made));
    assert!(repository.join("connectors/tasks/main.ts").is_file());
}

/// Each mistake, and words that `flab check` has to say about it, which tell what to do.
#[test]
fn the_check_says_what_to_do_about_the_first_mistakes() {
    let folder = tempfile::tempdir().unwrap();
    assert!(new(folder.path(), "tasks", "typescript").status.success());
    let made = folder.path().join("connectors/tasks");
    let request = "await fetch(`${settings.server}/api/issues?project=${project}`)";
    let mistakes: [(&str, &str, &str, &[&str]); 16] = [
        (
            "main.ts",
            "`${settings.server}/api",
            "`https://other.example/api",
            &["isn’t one of its servers", "under `talks-to`"],
        ),
        (
            "main.ts",
            "?project=${project}`",
            "?project=${project}&all=1`",
            &[
                "there is no recorded answer",
                "Recorded: GET https://tracker.example/api/issues?project=shop.",
            ],
        ),
        (
            "main.ts",
            "settings.project)",
            "settings.projekt)",
            &[
                "“one open issue”, “no sign-in”: The connector says",
                "There is no setting `projekt`",
                "There are: project, server, token.",
            ],
        ),
        (
            "main.ts",
            "url: issue.link",
            "url: undefined",
            &[
                "Ticket shop#7: `url` is missing. Your code gave nothing for it.",
                "Compare the names",
            ],
        ),
        (
            "main.ts",
            request,
            "await fetch(`${settings.server}/api/issues`, { method: 'POST' })",
            &[
                "extension.yaml: “one open issue”, “no sign-in”: ",
                "if the server only takes `POST`, write `changes: true` in extension.yaml",
            ],
        ),
        (
            "main.ts",
            request,
            "fetch(`${settings.server}/api/issues?project=${project}`) as any",
            &["Is an `await` missing"],
        ),
        (
            "main.ts",
            "export default connector",
            "const tasks = connector",
            &["needs an `export default connector"],
        ),
        (
            "main.ts",
            "id: `${settings.project}#${issue.number}`,",
            "",
            &["The first ticket: `id` is missing."],
        ),
        (
            "main.ts",
            "issue.done ? 'closed' : 'open'",
            "issue.done ? 'open' : 'closed'",
            &["Ticket shop#7: `state` is `closed`, expected `open`."],
        ),
        (
            "recorded.json",
            "\"title\": \"Receipts are off\", \"state\"",
            "\"titel\": \"x\", \"state\"",
            &["`tickets` expects `titel`", "Did you mean `title`?"],
        ),
        (
            "recorded.json",
            "\"tickets\": [",
            "\"count\": 31, \"tickets\": [",
            &["It gave no `count`, expected 31."],
        ),
        (
            "recorded.json",
            "\"tickets\": [",
            "\"tickets\": [{ \"id\": \"shop#6\" }, ",
            &["It gave 1 ticket (shop#7), expected 2 tickets (shop#6, shop#7)."],
        ),
        (
            "recorded.json",
            "\"answers\": [\n      {",
            "\"answers\": [\n      { \"fetch\": \"https://tracker.example/next\" },\n      {",
            &["GET https://tracker.example/next is recorded, and was never asked for."],
        ),
        (
            "main.ts",
            "title: issue.title,",
            "title: issue.title, containr: 'x',",
            &[
                "`containr`, which Flab doesn’t read",
                "Did you mean `container`?",
            ],
        ),
        (
            "recorded.json",
            "\"json\": [",
            "\"bodi\": [",
            &["recorded.json:8:", "Write it as"],
        ),
        (
            "recorded.json",
            ", \"project\": \"shop\" }",
            " }",
            &["The setting `project` is missing. Add it"],
        ),
    ];
    for (file, from, to, words) in mistakes {
        let before = fs::read(made.join(file)).unwrap();
        change(&made, file, from, to);
        let checked = flab(&made, &["check"]);
        let said = said(&checked);
        assert!(!checked.status.success(), "{to}: {said}");
        for expected in words {
            assert!(said.contains(expected), "{to}: {expected}: {said}");
        }
        fs::write(made.join(file), before).unwrap();
    }

    // One that no field is close to is no mistake: a newer Flab may know it.
    let before = fs::read(made.join("main.ts")).unwrap();
    change(
        &made,
        "main.ts",
        "title: issue.title,",
        "title: issue.title, nonsense: 5,",
    );
    let checked = flab(&made, &["check"]);
    let words = said(&checked);
    assert!(checked.status.success(), "{words}");
    assert!(
        words.contains("Note: tasks: a ticket has `nonsense`"),
        "{words}"
    );
    fs::write(made.join("main.ts"), before).unwrap();

    // Without `tickets`, nobody looked at what came out.
    change(
        &made,
        "recorded.json",
        ",\n    \"tickets\": [{ \"id\": \"shop#7\", \"title\": \"Receipts are off\", \"state\": \"open\" }]",
        "",
    );
    let words = said(&flab(&made, &["check"]));
    assert!(
        words.contains("nobody compared the tickets of “one open issue”."),
        "{words}"
    );

    fs::remove_file(made.join("recorded.json")).unwrap();
    let checked = said(&flab(&made, &["check"]));
    assert!(
        checked
            .contains("Note: tasks: recorded.json has no cases, so nothing of the connector ran"),
        "{checked}"
    );
}

/// An old `main.wasm` would pass for the new code, so it fails.
#[test]
fn the_check_fails_when_a_component_has_to_be_built() {
    let folder = tempfile::tempdir().unwrap();
    assert!(new(folder.path(), "tasks", "rust").status.success());
    let made = folder.path().join("connectors/tasks");
    change(
        &made,
        "src/lib.rs",
        "Look at the connection.",
        "Look again.",
    );
    let checked = flab(folder.path(), &["check", "connectors/tasks"]);
    let words = said(&checked);
    assert!(!checked.status.success(), "{words}");
    for expected in [
        "src/lib.rs has changed since",
        "`sh connectors/tasks/build.sh`",
    ] {
        assert!(words.contains(expected), "{expected}: {words}");
    }
    assert!(!words.contains("1 ticket"), "{words}");

    // Built in another way, only the times can say it, so it is a note.
    fs::remove_file(made.join("built-from.sha256")).unwrap();
    let later = SystemTime::now() + Duration::from_secs(60);
    let code = fs::File::options()
        .write(true)
        .open(made.join("src/lib.rs"));
    code.unwrap().set_modified(later).unwrap();
    let checked = flab(&made, &["check"]);
    let words = said(&checked);
    assert!(checked.status.success(), "{words}");
    assert!(
        words.contains("main.wasm is older than src/lib.rs"),
        "{words}"
    );

    fs::remove_file(made.join("main.wasm")).unwrap();
    let words = said(&flab(&made, &["check"]));
    assert!(
        words.contains("Build it, such as with `sh build.sh`"),
        "{words}"
    );
}

/// Such as `flab check | head`.
#[test]
fn the_check_ends_quietly_when_nobody_reads_it() {
    let folder = tempfile::tempdir().unwrap();
    assert!(new(folder.path(), "tasks", "typescript").status.success());
    let mut checking = Command::new(env!("CARGO_BIN_EXE_flab"))
        .args(["check", "connectors/tasks"])
        .current_dir(folder.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(checking.stdout.take());
    let checked = checking.wait_with_output().unwrap();
    assert!(checked.status.success(), "{}", said(&checked));
    assert_eq!(said(&checked), "");
}

/// The `.wasm` that a new connector in Rust gets is checked in, and has to be built again when what
/// it is built from changes. The folder's `README` isn't needed: this test says how.
#[test]
fn the_component_of_a_new_connector_was_built_from_what_is_there() {
    let flab = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hash = Sha256::new();
    for file in [
        "templates/connector/rust/Cargo.toml",
        "templates/connector/rust/build.sh",
        "templates/connector/rust/src/lib.rs",
        "../flab-connector/Cargo.toml",
        "../flab-connector/src/lib.rs",
    ] {
        hash.update(fs::read(flab.join(file)).unwrap());
    }
    let now = hash.finalize().iter().fold(String::new(), |mut all, byte| {
        write!(all, "{byte:02x}").unwrap();
        all
    });
    let file = flab.join("templates/connector/rust-main-wasm.sha256");
    let built = fs::read_to_string(&file).unwrap_or_default();
    assert_eq!(
        built.trim(),
        now,
        "Build templates/connector/rust/main.wasm again: run `flab new connector x --language rust \
         --in <a temporary folder>`, then `sh <folder>/connectors/x/build.sh` with Rust 1.100.0 and \
         wasm-tools 1.264.0, copy its main.wasm over it, and write {now} into {}",
        file.display()
    );
}

/// A `body` counts by what it says, and a time that is hours off is most likely in another zone.
#[test]
fn a_post_is_compared_by_what_it_sends() {
    let folder = tempfile::tempdir().unwrap();
    assert!(new(folder.path(), "tasks", "typescript").status.success());
    let made = folder.path().join("connectors/tasks");
    change(
        &made,
        "extension.yaml",
        "talks-to:",
        "changes: true\ntalks-to:",
    );
    change(
        &made,
        "main.ts",
        "await fetch(`${settings.server}/api/issues?project=${project}`)",
        "await fetch(`${settings.server}/api/issues?project=${project}`, \
         { method: 'POST', body: JSON.stringify({ open: true, take: 10 }) })",
    );
    change(
        &made,
        "main.ts",
        "title: issue.title,",
        "title: issue.title, changed: '2026-12-24T10:00:00Z',",
    );
    let address = "\"fetch\": \"https://tracker.example/api/issues?project=shop\"";
    // Written out in another order, and as a text with other spaces.
    for body in [
        r#"{ "take": 10, "open": true }"#,
        r#""{\"take\": 10,  \"open\": true}""#,
    ] {
        let before = fs::read_to_string(made.join("recorded.json")).unwrap();
        let answer = format!("\"method\": \"POST\", \"body\": {body}, {address}");
        fs::write(made.join("recorded.json"), before.replace(address, &answer)).unwrap();
        let checked = flab(&made, &["check"]);
        assert!(checked.status.success(), "{body}: {}", said(&checked));
        fs::write(made.join("recorded.json"), before).unwrap();
    }
    let before = fs::read_to_string(made.join("recorded.json")).unwrap();
    let other = format!("\"method\": \"POST\", \"body\": {{ \"take\": 20 }}, {address}");
    fs::write(made.join("recorded.json"), before.replace(address, &other)).unwrap();
    let words = said(&flab(&made, &["check"]));
    assert!(words.contains("with another `body`"), "{words}");

    let right = format!("\"method\": \"POST\", {address}");
    let expected = before.replace(address, &right).replace(
        "\"state\": \"open\" }]",
        "\"state\": \"open\", \"changed\": \"2026-12-24T09:00:00Z\" }]",
    );
    fs::write(made.join("recorded.json"), expected).unwrap();
    let words = said(&flab(&made, &["check"]));
    assert!(words.contains("Is it the time zone?"), "{words}");
}

/// A setting that can be empty is there also when a connection leaves it out, and so reading it is
/// no mistake. That of a token reads as nothing, with a token and without one.
#[test]
fn a_setting_that_is_left_out_can_be_read() {
    let folder = tempfile::tempdir().unwrap();
    assert!(new(folder.path(), "tasks", "typescript").status.success());
    let made = folder.path().join("connectors/tasks");
    change(
        &made,
        "extension.yaml",
        "  token:",
        "  filter: { title: Filter, optional: true }\n  token:",
    );
    change(
        &made,
        "main.ts",
        "  const project =",
        "  const all = settings as Record<string, string | undefined>\n  \
         const { filter: by = 'none' } = all\n  \
         const read = [all.filter ?? '?', by, 'filter' in all, Object.keys(all).includes('filter'), all.token || '-']\n  \
         yield { note: JSON.stringify(read) }\n  const project =",
    );
    let note = r#"it notes “["","",true,true,"-"]”"#;
    let checked = flab(&made, &["check"]);
    let words = said(&checked);
    assert!(checked.status.success() && words.contains(note), "{words}");

    let project = "\"project\": \"shop\" }";
    change(
        &made,
        "recorded.json",
        project,
        "\"project\": \"shop\", \"token\": \"/x\" }",
    );
    let checked = flab(&made, &["check"]);
    let words = said(&checked);
    assert!(checked.status.success() && words.contains(note), "{words}");
}
