use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn flab_check(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_flab"))
        .arg("check")
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> &str {
    str::from_utf8(&output.stdout).unwrap()
}

#[test]
fn valid_repository() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let output = flab_check(&examples, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "Note: connections/requests.yaml: `filter` isn't said here, so each person has to set it.\n  \
         Flab asks them for it. Or add it here, if it's the same for everybody.\n\
         Checked 3 factories, 1 product, 6 tools, 2 workspaces and 1 connection. Everything is valid.\n"
    );

    let output = flab_check(&examples, &["factories/feature", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["valid"], true);
    assert_eq!(result["problems"], serde_json::json!([]));
}

#[test]
fn factory_with_a_mistake() {
    let folder = tempfile::tempdir().unwrap();
    let factory = folder.path().join("ship");
    fs::create_dir(&factory).unwrap();
    fs::write(
        factory.join("factory.yaml"),
        "name: ship\nstart: ship\nstages:\n  ship: { run: just ship, next: dnoe }\n",
    )
    .unwrap();

    let output = flab_check(&factory, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "factory.yaml:4: `next` leads to `dnoe`, but there is no such stage.\n  \
         Did you mean `done`?\n\n\
         Checked 1 factory and found 1 problem.\n"
    );

    let output = flab_check(folder.path(), &["ship", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        result,
        serde_json::json!({
            "valid": false,
            "factories": 1,
            "products": 0,
            "product_notes": 0,
            "tools": 0,
            "workspaces": 0,
            "connectors": 0,
            "connections": 0,
            "problems": [{
                "file": "ship/factory.yaml",
                "line": 4,
                "message": "`next` leads to `dnoe`, but there is no such stage.",
                "fix": "Did you mean `done`?",
            }],
        })
    );
}

#[test]
fn a_repository_with_tools() {
    let folder = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("tools/notes/extension.yaml", "kind: tool\ntitle: Notes\n");
    write(
        "tools/notes/main.ts",
        "import { connect } from '@forkline/flab-tool'\nawait connect()\n",
    );
    let output = flab_check(folder.path(), &[]);
    assert_eq!(stdout(&output), "Checked 1 tool. Everything is valid.\n");
    assert_eq!(output.status.code(), Some(0));

    write("tools/notes/main.ts", "import './rows'\n\nconst a = = 1\n");
    write(
        "tools/pods/extension.yaml",
        "kind: tool\ntitle: Pods\ncommands: { a: bash b.sh | sort }\n",
    );
    write("tools/my tool/extension.yaml", "kind: tool\ntitle: Mine\n");
    write("tools/empty/note.txt", "");
    let output = flab_check(folder.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stdout(&output),
        "tools/empty/extension.yaml: This file doesn't exist.\n  \
         Create it, or remove the folder if it isn't needed.\n\n\
         tools/my tool: `my tool` can't be used as the name of a tool.\n  \
         Rename the folder. Use only letters, digits, `-` and `_`, starting with a letter or digit.\n\n\
         tools/pods/extension.yaml:3: Flab starts the command `a` without a shell, so `|` does nothing special.\n  \
         Put what needs a shell into a script in the tool's folder, such as `bash report.sh`. \
         If you mean the character itself, write the command as a list, such as `[grep, \"two words\", notes.txt]`.\n\n\
         tools/notes/main.ts:3: Unexpected token.\n  \
         Repair what is written there.\n\n\
         Checked 4 tools and found 4 problems.\n"
    );

    let output = flab_check(&folder.path().join("tools/pods"), &["--json"]);
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["tools"], 1);
    assert_eq!(result["problems"][0]["file"], "extension.yaml");
}

/// What a provider printed, on stdin.
fn check_printed(text: &str, args: &[&str]) -> Output {
    let mut flab = Command::new(env!("CARGO_BIN_EXE_flab"))
        .args(["check", "--output", "flab/ticket"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = flab.stdin.take().unwrap();
    stdin.write_all(text.as_bytes()).unwrap();
    drop(stdin);
    flab.wait_with_output().unwrap()
}

#[test]
fn what_a_provider_prints() {
    let one = r#"{"ticket": {"id": "a#1", "title": "One", "url": "https://example.com/1", "state": "open"}}"#;
    let good = format!("{one}\n{{\"count\": 12}}\n{{\"note\": \"Some are secret.\"}}\n");
    let output = check_printed(&good, &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output),
        "It notes: Some are secret.\n\
         No ticket says these, so Flab shows them as not known: `container`, `people`, `labels`, \
         `milestone`, `changed`, `text`, `changes`.\n\
         1 ticket fits. There are 11 more.\n"
    );

    let bad = one
        .replace("open", "opened")
        .replace("a#1", "a#2\\u001b[31m");
    let extra = one.replace("\"state\"", "\"assignee\": \"ana\", \"state\"");
    let output = check_printed(&format!("{extra}\n{bad}\nnot JSON\n"), &[]);
    assert_eq!(output.status.code(), Some(1));
    let said = stdout(&output);
    assert!(said.starts_with("Line 2 (a#2\u{fffd}[31m): "), "{said}");
    for part in [
        "\nLine 3: This line isn't JSON.\n",
        "\nFlab doesn't read these fields: `assignee`.\n",
        "\n1 ticket fits, and 2 lines don't.\n",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }

    let output = check_printed(
        "{\"problem\": \"Not signed in.\", \"todo\": \"Sign in.\"}",
        &["--json"],
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        (&result["tickets"], &result["problem"]),
        (&0.into(), &"Not signed in.".into())
    );
}

#[test]
fn connectors_and_connections_are_checked_too() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = folder.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "connections/work.yaml",
        "uses: github\ntitle: Work\nsettings: { filter: \"is:open\" }\n",
    );
    let output = flab_check(folder.path(), &[]);
    assert_eq!(
        stdout(&output),
        "Checked 1 connection. Everything is valid.\n"
    );
    write(
        "connections/work.yaml",
        "uses: github\ntitle: Work\nsettings: { fliter: x }\n",
    );
    let output = flab_check(folder.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        stdout(&output).contains("Did you mean `filter`?"),
        "{}",
        stdout(&output)
    );
}

const ABOUT: &str = "kind: connector
title: Tasks
provides: { flab/ticket: main.ts }
talks-to: [\"{server}\"]
settings:
  server: { title: Server }
  token:
    title: Token
    optional: true
    secret: { server: \"{server}\" }
";

const MAIN: &str = "import { connector, Problem } from '@forkline/flab-connector'

export default connector(async function* ({ settings, signedIn, fetch }) {
  const answer = await fetch(`${settings.server}/issues`)
  if (answer.status !== 200) throw new Problem('No tickets there.', 'Look again.')
  for (const it of await answer.json()) {
    yield { ticket: { id: it.key, title: signedIn ? 'signed in' : 'not', url: it.link, state: 'open' } }
  }
})
";

/// The same connector in TypeScript and in Rust, against the same recorded answers. See
/// `tasks/rust/Cargo.toml` for how its `.wasm` is built.
#[test]
fn a_connector_in_webassembly_gives_what_the_one_in_typescript_gives() {
    let tasks = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks");
    let check = |language: &str, main: &str| {
        let temporary = tempfile::tempdir().unwrap();
        // The same name for both, because the lines say it.
        let folder = temporary.path().join("tasks");
        fs::create_dir(&folder).unwrap();
        let copy = |from: &str, name: &str| {
            fs::copy(tasks.join(from), folder.join(name)).unwrap();
        };
        copy(&format!("{language}/extension.yaml"), "extension.yaml");
        copy(&format!("{language}/{main}"), main);
        copy("recorded.json", "recorded.json");
        let checked = flab_check(&folder, &[]);
        let said = stdout(&checked).to_owned();
        assert!(checked.status.success(), "{language}: {said}");
        said
    };
    let typescript = check("typescript", "main.ts");
    assert_eq!(check("rust", "main.wasm"), typescript);
    for expected in [
        "“two pages”: 3 tickets (SHOP-1, SHOP-2, SHOP-3)",
        "10 tickets",
        "it says “The server wants a sign-in.”",
    ] {
        assert!(typescript.contains(expected), "{typescript}");
    }
}

/// Without recorded answers nothing runs, but a component still has to be one.
#[test]
fn a_component_without_recorded_answers_is_compiled_once() {
    let tasks = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/tasks/rust");
    let folder = tempfile::tempdir().unwrap();
    let about = fs::read_to_string(tasks.join("extension.yaml")).unwrap();
    fs::write(folder.path().join("extension.yaml"), about).unwrap();
    let component = folder.path().join("main.wasm");
    fs::copy(tasks.join("main.wasm"), &component).unwrap();
    assert!(flab_check(folder.path(), &[]).status.success());
    for (file, expected) in [
        (&b"\0asm\x01\0\0\0"[..], "This is a module of WebAssembly"),
        (
            b"no WebAssembly at all",
            "isn’t a component that Flab can run",
        ),
    ] {
        fs::write(&component, file).unwrap();
        let checked = flab_check(folder.path(), &[]);
        let said = stdout(&checked);
        assert!(!checked.status.success(), "{said}");
        assert!(said.contains(expected), "{said}");
    }
}

/// A connector runs against what was recorded, without a server and without its token's file.
#[test]
fn a_connector_against_recorded_answers() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
    write("extension.yaml", ABOUT);
    // With a module of Node, which the build leaves to the engine.
    let main =
        format!("import {{ Buffer }} from 'node:buffer'\nexport const bytes = Buffer\n{MAIN}");
    write("main.ts", &main);
    let server = "\"server\": \"https://tasks.example\"";
    let asked = "\"fetch\": \"https://tasks.example/issues\"";
    write(
        "recorded.json",
        &format!(
            "[{{\"name\": \"one\", \"settings\": {{{server}, \"token\": \"/nowhere/token\"}},
               \"answers\": [{{{asked}, \"json\": [{{\"key\": \"A-1\", \"link\": \"https://tasks.example/1\"}}]}}]}},
              {{\"name\": \"gone\", \"settings\": {{{server}}},
               \"answers\": [{{{asked}, \"status\": 404}}], \"problem\": \"No tickets there\"}}]"
        ),
    );
    let checked = flab_check(folder.path(), &[]);
    let said = stdout(&checked);
    assert!(checked.status.success(), "{said}");
    assert!(said.contains("“one”: 1 ticket (A-1)"), "{said}");
    assert!(
        said.contains("“gone”: it says “No tickets there.”"),
        "{said}"
    );

    write(
        "recorded.json",
        &format!("[{{\"name\": \"none\", \"settings\": {{{server}}}}}]"),
    );
    let checked = flab_check(folder.path(), &[]);
    let said = stdout(&checked);
    assert!(!checked.status.success(), "{said}");
    let missing = "“none”: It asked for GET https://tasks.example/issues";
    assert!(said.contains(missing), "{said}");

    write("main.ts", "export default 1 +\n");
    let checked = flab_check(folder.path(), &[]);
    let said = stdout(&checked);
    assert!(!checked.status.success(), "{said}");
    assert!(said.contains("main.ts"), "{said}");
}

#[test]
fn a_connector_of_agents_is_read_and_not_tried() {
    let forkline = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors/forkline");
    let output = flab_check(&forkline, &[]);
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("can't try those"), "{said}");
}
