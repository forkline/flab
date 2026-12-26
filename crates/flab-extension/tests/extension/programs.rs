//! The programs that an extension names. Each one here is a small script in a folder of the test.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use flab_extension::Why;

use crate::fake::Try;

struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn program(&self, name: &str, script: &str) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    /// The body of a connector with `run` and `yield`, and the program `tool`.
    fn ask(&self, script: &str, body: &str) -> Try {
        let tool = self.program("tool", script);
        let code = format!("export default async function* ({{ run }}) {{\n{body}\n}}\n");
        Try::whole(&code)
            .runs("tool", &tool)
            .starts_in(self.0.path())
    }
}

#[tokio::test]
async fn a_program_gets_a_list_and_no_shell() {
    let folder = Folder::new();
    fs::write(folder.0.path().join("here.txt"), "").unwrap();
    let said = folder
        .ask(
            r#"for word in "$@"; do printf '%s|' "$word"; done; ls; echo oops >&2; exit 3"#,
            "const ran = await run('tool', ['a b', '$(id)', ';', '*'])\n\
             yield { note: `${ran.code} ${ran.errors.trim()} ${ran.output}` }",
        )
        .run()
        .await
        .note();
    assert!(said.starts_with("3 oops a b|$(id)|;|*|here.txt"), "{said}");
}

#[tokio::test]
async fn only_named_programs() {
    let folder = Folder::new();
    let body = "for (const name of ['id', '/usr/bin/id', 'sh', './tool']) {\n\
                  try { await run(name) } catch (error) { yield { note: error.why } }\n\
                }";
    let it = folder.ask("true", body).run().await;
    assert_eq!(it.end, Ok(()), "{it:?}");
    assert_eq!(it.lines, vec![r#"{"note":"refused"}"#; 4]);
}

#[tokio::test]
async fn too_much_output_and_too_many_programs() {
    let folder = Folder::new();
    let body = "try { await run('tool') } catch (error) { yield { note: error.why } }";
    let it = folder
        .ask("head -c 2000000 /dev/zero", body)
        .limits(|limits| limits.answer = 1_000_000)
        .run()
        .await;
    assert_eq!(it.note(), "large");

    let body = "for (let at = 0; at < 9; at++) await run('tool')";
    let it = folder
        .ask("true", body)
        .limits(|limits| limits.runs = 3)
        .run()
        .await;
    it.failed(Why::Limit, "more than 3 programs");
}

/// Flab ends what it started itself, through its own handle.
#[tokio::test]
async fn one_that_takes_too_long_ends_with_the_extension() {
    let folder = Folder::new();
    // `exec`, so that the script doesn't leave a process of its own behind.
    let it = folder
        .ask("exec sleep 30", "await run('tool')")
        .limits(|limits| limits.time = Duration::from_secs(1))
        .run()
        .await;
    it.failed(Why::Limit, "wasn’t ready");
    assert!(it.took < Duration::from_secs(10), "{:?}", it.took);
}

#[tokio::test]
async fn what_stays_in_the_background_holds_up_nothing() {
    let folder = Folder::new();
    // It ends by itself soon after, and nothing is ever stopped that Flab didn't start.
    let it = folder
        .ask(
            "sleep 3 & echo done",
            "yield { note: (await run('tool')).output.trim() }",
        )
        .run()
        .await;
    assert_eq!(it.note(), "done");
    assert!(it.took < Duration::from_secs(2), "{:?}", it.took);
}
