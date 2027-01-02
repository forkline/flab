//! The real engines, and how the tests talk to each. The recordings use them too.

use std::fs;
use std::path::Path;

use flab_fake_model::Reply;
use serde_json::{Value, json};

use crate::bench::{FullAccess, Harness};

pub const FLAB: &str = env!("CARGO_BIN_EXE_flab");

pub const ALL: [Harness; 2] = [OPENCODE, CLAUDE];

pub const OPENCODE: Harness = Harness {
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
    full_access: None,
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
    with_limits: |_| {},
    // Its server says it, which would run what its settings name.
    on_press: Some("data/opencode/opencode.db"),
};

pub const CLAUDE: Harness = Harness {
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
    full_access: Some(FullAccess {
        mode: "bypassPermissions",
        refusal: "Claude Code has full access only in a conversation that you began on Flab's page",
        begin: |dir| begin_in(&dir.join("home/claude"), "bypassPermissions"),
        begin_by_project: |files, mode| begin_in(&files.join(".claude"), mode),
        switch_off: |dir| {
            let off = json!({"disableBypassPermissionsMode": "disable"});
            write_permissions(&dir.join("home/claude"), &off);
        },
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
    // Only a subscription is told of its limits. The token is made up.
    with_limits: |variables| {
        variables.retain(|(name, _)| *name != "ANTHROPIC_API_KEY");
        variables.push(("CLAUDE_CODE_OAUTH_TOKEN", "made-up".into()));
    },
    on_press: None,
};

/// Settings of Claude Code in this folder, which have a session begin in this mode.
fn begin_in(folder: &Path, mode: &str) {
    write_permissions(folder, &json!({"defaultMode": mode}));
}

fn write_permissions(folder: &Path, permissions: &Value) {
    let settings = json!({"permissions": permissions});
    fs::create_dir_all(folder).expect("a folder for its settings");
    fs::write(folder.join("settings.json"), settings.to_string()).expect("its settings");
}
