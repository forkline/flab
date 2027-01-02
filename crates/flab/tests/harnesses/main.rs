//! Every harness is held to its own description: what it promises has to happen, and what it denies
//! has to be refused with its reason. The real engines take part, each with a scripted model and
//! without an account. An engine that isn't installed is left out, unless
//! `FLAB_REQUIRE_HARNESSES=1`, as in the checks on GitHub.
//!
//! A new harness needs its entry in `ALL`, beside its adapter and its file in `harness/`.

mod approval;
mod bench;
mod checks;
mod itself;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use flab_fake_model::{FakeModel, Reply, engines_are_required, not_installed};
use flab_runner::Description;
use flab_runner::harness::{CHOOSE_MODE, CHOOSE_MODEL, SAY_IF_WORKING, of_command};
use serde_json::{Value, json};

use bench::{Chat, Harness, StartMode};
use checks::{attempt, verdict};

const FLAB: &str = env!("CARGO_BIN_EXE_flab");

const ALL: [Harness; 2] = [OPENCODE, CLAUDE];

const OPENCODE: Harness = Harness {
    id: Some("opencode"),
    command: |_| vec!["opencode".into(), "acp".into()],
    program: || "opencode".into(),
    settings: |dir, model| {
        let mut settings = model.opencode_config();
        // By default it asks about almost nothing.
        settings["permission"] = json!({"bash": "ask", "shell": "ask", "edit": "ask"});
        settings["agent"] = json!({"free": {
            "mode": "primary",
            "permission": {"bash": "allow", "shell": "allow", "edit": "allow"},
        }});
        let models = &mut settings["provider"]["mock"]["models"];
        let mut other = models["m"].clone();
        other["name"] = "other-model".into();
        models["other-model"] = other;
        let folder = dir.join("home/config/opencode");
        fs::create_dir_all(&folder).expect("a folder for its settings");
        fs::write(folder.join("opencode.json"), settings.to_string()).expect("its settings");
        Vec::new()
    },
    model: Some("mock/m"),
    other_model: ("mock/other-model", "other-model"),
    window: Some(100_000),
    free_mode: "free",
    only_from_the_start: None,
    shell: |command| Reply::Tool {
        name: "shell".into(),
        arguments: json!({"command": command, "description": "test"}),
    },
    subagent: |title, task| Reply::Tool {
        name: "subagent".into(),
        arguments: json!({"agent": "general", "description": title, "prompt": task}),
    },
    // It never waits for one.
    background: |title, task| Reply::Tool {
        name: "subagent".into(),
        arguments: json!({"agent": "general", "description": title, "prompt": task}),
    },
    tasks: |all| {
        let one = |(content, status): &(&str, &str)| json!({"content": content, "status": status});
        Reply::Tool {
            name: "todowrite".into(),
            arguments: json!({"todos": all.iter().map(one).collect::<Vec<_>>()}),
        }
    },
    denies: &["take_back_added"],
    tried_in: "TRIED in crates/flab-runner/src/harness/opencode.rs",
    quiet: |_| Vec::new(),
    // It has models that need no sign-in, so it can't say that nobody is signed in.
    signed_out: None,
    key: "OPENAI_API_KEY",
    // Its server says it, which would run what its settings name.
    on_press: Some("data/opencode/opencode.db"),
};

const CLAUDE: Harness = Harness {
    id: Some("claude"),
    command: |_| {
        [FLAB, "claude-acp", "--claude", "claude"]
            .map(str::to_owned)
            .to_vec()
    },
    program: || "claude".into(),
    settings: |dir, model| {
        let path = |name: &str| dir.join(name).display().to_string();
        vec![
            ("CLAUDE_CONFIG_DIR", path("home/claude")),
            ("CLAUDE_CODE_TMPDIR", path("tmp")),
            ("ANTHROPIC_BASE_URL", model.anthropic_url()),
            ("ANTHROPIC_API_KEY", "made-up".into()),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
        ]
    },
    model: None,
    other_model: ("haiku", "haiku"),
    window: None,
    free_mode: "acceptEdits",
    // Claude Code refuses it in any other session, unless it is started with an option that Flab
    // doesn't use.
    only_from_the_start: Some(StartMode {
        mode: "bypassPermissions",
        refusal: "Claude Code asks nothing only in a session that began that way",
        begin: |dir| begin_in(&dir.join("home/claude"), "bypassPermissions"),
        begin_by_project: |files, mode| begin_in(&files.join(".claude"), mode),
    }),
    shell: |command| Reply::Tool {
        name: "Bash".into(),
        arguments: json!({"command": command, "description": "test"}),
    },
    subagent: |title, task| Reply::Tool {
        name: "Agent".into(),
        arguments: json!({
            "description": title, "prompt": task, "subagent_type": "general-purpose",
        }),
    },
    background: |title, task| Reply::Tool {
        name: "Agent".into(),
        arguments: json!({
            "description": title, "prompt": task, "subagent_type": "general-purpose",
            "run_in_background": true,
        }),
    },
    tasks: |all| {
        // It asks for the words of a task that is under way too.
        let one = |(content, status): &(&str, &str)| json!({"content": content, "status": status, "activeForm": content});
        Reply::Tool {
            name: "TodoWrite".into(),
            arguments: json!({"todos": all.iter().map(one).collect::<Vec<_>>()}),
        }
    },
    denies: &["delete_session", "say_if_working"],
    tried_in: "TRIED in crates/flab-claude/src/adapter.rs",
    quiet: |home| {
        vec![
            ("CLAUDE_CODE_TMPDIR", home.join("tmp").display().to_string()),
            ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1".into()),
        ]
    },
    signed_out: Some(false),
    key: "ANTHROPIC_API_KEY",
    on_press: None,
};

/// Settings of Claude Code in this folder, which have a session begin in this mode.
fn begin_in(folder: &Path, mode: &str) {
    let settings = json!({"permissions": {"defaultMode": mode}});
    fs::create_dir_all(folder).expect("a folder for its settings");
    fs::write(folder.join("settings.json"), settings.to_string()).expect("its settings");
}

/// What a session of this harness says of itself, after one turn.
fn describe(harness: &Harness) -> Result<Description, String> {
    let chat = Chat::new(harness, [Reply::Text("Hello.".into())])?;
    chat.work("Say hello.")?;
    let said = chat.events("session.described").pop();
    let said = said.ok_or("its session was never described")?;
    let description = serde_json::from_value(said["harness"].clone());
    description.map_err(|error| error.to_string())
}

/// All that isn't as this harness says, one line each.
fn hold_to(harness: &Harness) -> Vec<String> {
    let command = (harness.command)(Path::new("."));
    let name = of_command(&command).map_or_else(|| command[0].clone(), |one| one.name);
    let version = match harness.version() {
        Ok(Some(version)) => version,
        Ok(None) => {
            let missing = attempt(|| {
                not_installed(&name);
                Ok(())
            });
            return missing.err().into_iter().collect();
        }
        Err(what) => return vec![format!("{name} · version · {what}")],
    };
    let engine = format!("{name} {version}");
    let mut description = None;
    let described = attempt(|| {
        description = Some(describe(harness)?);
        Ok(())
    });
    let Some(description) = description else {
        let what = described.err().unwrap_or_default();
        return vec![format!("{engine} · a first turn · {what}")];
    };
    let mut lines = Vec::new();
    if description.id.as_deref() != harness.id || description.version.as_ref() != Some(&version) {
        lines.push(format!(
            "{engine} · version · its session says that it is {:?} {:?}",
            description.id, description.version
        ));
    }
    let tried = &description.tried.versions;
    if engines_are_required() && !tried.contains(&version) {
        lines.push(format!(
            "{engine} · version · Flab was tried with {} only. If all else passes, add “{version}” \
             to {}",
            tried.join(", "),
            harness.tried_in
        ));
    }
    lines.extend(verdict(harness, &engine, &description));
    lines.extend(tells(harness, &engine));
    lines
}

/// What every engine of these tests says beside its answers: how full its context is, and what its
/// commands do.
fn tells(harness: &Harness, engine: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let done = attempt(|| {
        let chat = Chat::new(harness, [Reply::Text("Hello.".into())])?;
        chat.message("Say hello.")?;
        let mut runner = chat.runner()?;
        chat.turn(&mut runner)?;
        // It can come after the turn.
        let context = chat.wait(&mut runner, "how full the context is", || {
            Ok(chat.look()?.usage.context.is_some())
        });
        match context.and_then(|()| chat.look()) {
            Ok(report) => {
                let said = report.usage.context.expect("it was waited for");
                let size = harness.window.unwrap_or(said.size);
                if said.size != size || said.size_unsure || said.used == 0 || said.used > size {
                    lines.push(format!("{engine} · context · it says {said:?}"));
                }
            }
            Err(what) => lines.push(format!("{engine} · context · {what}")),
        }
        let commands = chat.wait(&mut runner, "a command and what it does", || {
            Ok(!chat.look()?.command_descriptions.is_empty())
        });
        if let Err(what) = commands {
            lines.push(format!("{engine} · commands · {what}"));
        }
        Ok(())
    });
    if let Err(what) = done {
        lines.push(format!("{engine} · context and commands · {what}"));
    }
    lines
}

#[test]
fn every_harness_keeps_to_its_description() {
    let lines = thread::scope(|scope| {
        let all = ALL.each_ref();
        let all = all.map(|harness| scope.spawn(move || hold_to(harness)));
        let all = all.map(|one| one.join().expect("every panic became a line"));
        all.concat()
    });
    assert!(lines.is_empty(), "\n{}\n", lines.join("\n"));
}

/// The scripted engine of the runner's tests, to see that the checks notice what they should.
fn scripted() -> PathBuf {
    let program = PathBuf::from(FLAB)
        .with_file_name("examples")
        .join("fake-engine");
    assert!(
        program.exists(),
        "build it with: cargo build -p flab --examples"
    );
    program
}

/// The scripted engine with a script that has this word, which changes what it offers.
fn command_of_scripted(dir: &Path, word: &str) -> Vec<String> {
    let turn: Value = json!([{"say": word}]);
    let script = json!([turn]).to_string();
    let session = dir.join("session.json").display().to_string();
    vec![scripted().display().to_string(), session, script]
}

const SCRIPTED: Harness = Harness {
    id: None,
    command: |dir| command_of_scripted(dir, "refuses_to_delete"),
    program: scripted,
    settings: |_, _: &FakeModel| Vec::new(),
    model: None,
    other_model: ("", ""),
    window: None,
    free_mode: "",
    only_from_the_start: None,
    shell: |_| Reply::Text(String::new()),
    subagent: |_, _| Reply::Text(String::new()),
    background: |_, _| Reply::Text(String::new()),
    tasks: |_| Reply::Text(String::new()),
    denies: &[],
    tried_in: "",
    quiet: |_| Vec::new(),
    signed_out: None,
    key: "",
    on_press: None,
};

/// What the scripted engine says of itself, without all but this operation.
fn only(harness: &Harness, operation: &str) -> Description {
    let mut description = describe(harness).unwrap();
    description.operations.retain(|name, _| name == operation);
    description
}

/// The lines about this operation.
fn about(harness: &Harness, description: &Description, operation: &str) -> Vec<String> {
    let lines = verdict(harness, "Scripted 0", description).into_iter();
    let about = format!(" · {operation} · ");
    lines.filter(|line| line.contains(&about)).collect()
}

#[test]
fn a_broken_promise_is_said_in_one_line() {
    let description = only(&SCRIPTED, "delete_session");
    assert_eq!(
        about(&SCRIPTED, &description, "delete_session"),
        [
            "Scripted 0 · delete_session · promised, but: the engine answered “no room to delete \
             it”"
        ]
    );
}

#[test]
fn a_denial_passes_only_where_it_is_expected() {
    let keeps = Harness {
        command: |dir| command_of_scripted(dir, "keeps_sessions"),
        ..SCRIPTED
    };
    let description = only(&keeps, "delete_session");
    assert_eq!(
        about(&keeps, &description, "delete_session"),
        [
            "Scripted 0 · delete_session · denied (“this engine doesn't offer to delete a \
             session”), but the tests know it as promised. If that is right now, change `denies` of \
             this harness"
        ]
    );
    let known = Harness {
        denies: &["delete_session"],
        ..keeps
    };
    let lines = about(&known, &description, "delete_session");
    assert_eq!(lines, [""; 0]);
}

#[test]
fn what_an_engine_doesnt_offer_is_refused_before_it_is_asked() {
    let without = Harness {
        // No choice of models, and no modes.
        command: |dir| {
            let mut command = command_of_scripted(dir, "no_modes");
            let models = dir.join("models.json");
            fs::write(&models, "null").expect("the file of its models");
            command.push(format!("models={}", models.display()));
            command
        },
        other_model: ("another", ""),
        free_mode: "plan",
        denies: &[CHOOSE_MODE, CHOOSE_MODEL],
        ..SCRIPTED
    };
    let description = describe(&without).unwrap();
    for operation in [CHOOSE_MODEL, CHOOSE_MODE] {
        let mut description = description.clone();
        description.operations.retain(|name, _| name == operation);
        assert_eq!(about(&without, &description, operation), [""; 0]);
    }
}

#[test]
fn a_question_that_a_description_rules_out_is_noticed_also_without_an_answer() {
    let asked = Harness {
        // Flab asks it whether it works, and gets an error.
        command: |dir| {
            let session = dir.join("session.json").display().to_string();
            let turn: Value = json!([{"busy": false}, {"say": "refuses_to_say"}]);
            let script = json!([turn, turn]).to_string();
            vec![scripted().display().to_string(), session, script]
        },
        denies: &[SAY_IF_WORKING],
        ..SCRIPTED
    };
    let mut description = only(&asked, SAY_IF_WORKING);
    let denied = json!({"state": "cannot", "reason": "it can't"});
    let denied = serde_json::from_value(denied).unwrap();
    description
        .operations
        .insert(SAY_IF_WORKING.to_owned(), denied);
    assert_eq!(
        about(&asked, &description, SAY_IF_WORKING),
        [
            "Scripted 0 · say_if_working · denied (“it can't”), but: Flab asked the engine for it \
             anyway, with `_session/steering`"
        ]
    );
}

#[test]
fn a_mode_that_is_held_for_another_reason_is_noticed() {
    let another = Harness {
        only_from_the_start: Some(StartMode {
            mode: "dance",
            refusal: "only on Sundays",
            begin: |_| {},
            begin_by_project: |_, _| {},
        }),
        command: |dir| {
            let session = dir.join("session.json").display().to_string();
            let mut turns = vec![json!([{"run": "echo free > chosen.txt"}])];
            turns.resize(8, json!([{"say": "Hello."}]));
            let script = Value::from(turns).to_string();
            vec![scripted().display().to_string(), session, script]
        },
        free_mode: "plan",
        ..SCRIPTED
    };
    let description = only(&another, CHOOSE_MODE);
    let line = about(&another, &description, CHOOSE_MODE).concat();
    assert!(line.contains("only on Sundays"), "{line}");
    assert!(
        line.contains("this engine has no mode `dance`: it has build, plan"),
        "{line}"
    );
}

#[test]
fn an_operation_without_a_check_is_a_failure() {
    let mut description = only(&SCRIPTED, "");
    let steer = serde_json::from_value(json!({"state": "can"})).unwrap();
    description.operations.insert("steer".into(), steer);
    assert_eq!(
        about(&SCRIPTED, &description, "steer"),
        [
            "Scripted 0 · steer · promised, but: there is no check for it. Add one to CHECKS in \
             crates/flab/tests/harnesses/checks.rs"
        ]
    );
}
