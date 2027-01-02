//! Recordings of real sessions with OpenCode and Claude Code, which the tests play again. Each was
//! made with the real program, a model that we script and folders of its own, without an account.
//! What a person sees of it is kept beside it. `just record-engines` makes both again, and a change
//! of an engine is then a change of what is seen. See
//! `docs/experiments/0165-recordings-of-the-real-engines.md`.
//!
//! Playing them needs no engine. `tape.rs` says what the engine said, and Flab reads it through its
//! adapter and its runner as it reads the real one.

#[allow(dead_code)]
#[path = "../harnesses/bench.rs"]
mod bench;
#[allow(dead_code)]
#[path = "../harnesses/engines.rs"]
mod engines;
mod lines;
mod private;
mod sanitize;
mod scenarios;
mod seen;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use bench::{Chat, Harness};
use engines::{CLAUDE, FLAB, OPENCODE};
use scenarios::{ALL, Scenario};

/// All recordings together stay smaller than this.
const LARGEST: u64 = 300 * 1000;

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings/kept")
}

fn tape() -> PathBuf {
    let program = PathBuf::from(FLAB).with_file_name("examples").join("tape");
    assert!(
        program.exists(),
        "build it with: cargo build -p flab --examples"
    );
    program
}

/// The command of a conversation whose engine is the tape, which Flab takes for the engine of this
/// harness.
fn command(harness: &Harness, dir: &Path) -> Result<Vec<String>, String> {
    let tape = tape().display().to_string();
    if harness.id == CLAUDE.id {
        let words = [FLAB, "claude-acp", "--claude", &tape];
        return Ok(words.map(str::to_owned).to_vec());
    }
    // Flab knows OpenCode by the name of its program.
    let program = dir.join("opencode");
    symlink(&tape, &program).map_err(|error| error.to_string())?;
    Ok(vec![program.display().to_string(), "acp".to_owned()])
}

/// What a person sees of this scenario with the tape in the place of the engine. With a real engine
/// behind the tape, also what both sides said.
fn run(
    harness: &Harness,
    scenario: &Scenario,
    tape: &Path,
    engine: Option<&str>,
) -> Result<(String, Option<String>), String> {
    let dir = bench::folder();
    let root = dir
        .path()
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let command = command(harness, &root)?;
    let replies = match engine {
        Some(_) => (scenario.replies)(harness, &root),
        None => Vec::new(),
    };
    let chat = Chat::in_folder(harness, dir, replies)?;
    let mut variables = vec![
        ("FLAB_TAPE", tape.display().to_string()),
        ("FLAB_TAPE_ROOT", root.display().to_string()),
    ];
    if let Some(engine) = engine {
        variables.push(("FLAB_TAPE_ENGINE", engine.to_owned()));
    }
    let chat = chat.with_engine(command, variables)?;
    let chat = match scenario.limited {
        true => chat.with_limits(),
        false => chat,
    };
    (scenario.play)(&chat).map_err(|why| format!("{why}\n{}", logs(&chat)))?;
    let seen = seen::of(&chat, &root)?;
    let said = engine
        .map(|_| fs::read_to_string(tape).map_err(|error| error.to_string()))
        .transpose()?;
    Ok((seen, said.map(|said| sanitize::raw(&said, &root))))
}

/// The end of what the engine wrote beside its protocol, where the tape says what it misses.
fn logs(chat: &Chat) -> String {
    let logs = fs::read_dir(chat.run_dir().join("engine")).into_iter();
    let all = logs.flatten().flatten();
    let all = all.filter_map(|one| fs::read_to_string(one.path()).ok());
    let all: String = all.collect();
    let lines: Vec<_> = all.lines().collect();
    lines[lines.len().saturating_sub(10)..].join("\n")
}

fn name(harness: &Harness, scenario: &Scenario) -> String {
    let id = harness.id.expect("a harness with an id");
    format!("{id}-{}", scenario.name)
}

/// Every recording, played again, shows a person what the real engine showed them.
#[test]
fn every_recording_shows_what_the_engine_showed() {
    let mut wrong = Vec::new();
    for harness in [&OPENCODE, &CLAUDE] {
        for scenario in &ALL {
            let name = name(harness, scenario);
            let tape = folder().join(format!("{name}.jsonl"));
            let kept = fs::read_to_string(folder().join(format!("{name}.seen.json")));
            let kept = kept.unwrap_or_default();
            match run(harness, scenario, &tape, None) {
                Ok((seen, _)) if seen == kept => {}
                Ok((seen, _)) => wrong.push(format!("{name}: {}", seen::differ(&kept, &seen))),
                Err(why) => wrong.push(format!("{name}: {why}")),
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

#[test]
fn no_recording_holds_anything_private_and_all_are_small() {
    let mut found = Vec::new();
    let mut size = 0;
    let files = fs::read_dir(folder()).expect("the folder of the recordings");
    for file in files {
        let file = file.expect("a file").path();
        let text = fs::read_to_string(&file).expect("a recording is text");
        size += text.len() as u64;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        found.extend(private::found(&text).map(|what| format!("{name}: {what}")));
    }
    assert!(found.is_empty(), "\n{}\n", found.join("\n"));
    assert!(size > 0 && size < LARGEST, "they have {size} bytes");
}

/// Makes the recordings again, with the installed `opencode` and `claude`. `just record-engines`.
#[test]
#[ignore = "it needs the real engines, and writes into the repository"]
fn record() {
    fs::create_dir_all(folder()).expect("the folder of the recordings");
    for (harness, engine) in [(&OPENCODE, "opencode"), (&CLAUDE, "claude")] {
        let version = harness.version().expect("it says its version");
        let version = version.unwrap_or_else(|| panic!("{engine} isn't installed"));
        for scenario in &ALL {
            let name = name(harness, scenario);
            eprintln!("recording {name}");
            let raw = tempfile::NamedTempFile::new().expect("a file");
            let (seen, said) = run(harness, scenario, raw.path(), Some(engine))
                .unwrap_or_else(|why| panic!("{name}: {why}"));
            let first = lines::Entry::Of {
                of: engine.to_owned(),
                version: version.clone(),
            };
            let first = serde_json::to_string(&first).expect("it is JSON");
            let recording = format!("{first}\n{}", said.expect("the engine was recorded"));
            let tape = folder().join(format!("{name}.jsonl"));
            fs::write(&tape, recording).expect("the recording is written");
            let beside = folder().join(format!("{name}.seen.json"));
            fs::write(beside, &seen).expect("what was seen is written");
            let (again, _) = run(harness, scenario, &tape, None)
                .unwrap_or_else(|why| panic!("{name}, played again: {why}"));
            assert!(
                again == seen,
                "{name} plays otherwise: {}",
                seen::differ(&seen, &again)
            );
        }
    }
}
