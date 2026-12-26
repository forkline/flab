//! What Claude Code would start or use from a repository without asking. With `-p` it never asks
//! whether a folder is trusted, so Flab says it before. See
//! `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#what-starts-without-a-question`.

use std::path::Path;

use serde_json::Value;

use crate::tools::{self, There};

/// The files that say it, from the folder in which `claude` starts.
pub const FILES: [&str; 3] = [
    ".mcp.json",
    ".claude/settings.json",
    ".claude/settings.local.json",
];

/// The settings that are a command. Claude Code runs them when it needs what they print.
const HELPERS: [&str; 7] = [
    "apiKeyHelper",
    "awsAuthRefresh",
    "awsCredentialExport",
    "customHeadersHelper",
    "gcpAuthRefresh",
    "otelHeadersHelper",
    "policyHelper",
];

/// How many of one file are named.
const MOST: usize = 50;

/// One thing that Claude Code takes from a repository by itself.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Starts {
    pub file: String,
    pub kind: Kind,
    /// The event of a hook, or the name of what it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The command or the address. Of a variable, never the value, which can be a secret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runs: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Hook,
    Server,
    Helper,
    Variable,
    Plugin,
    /// Flab can't say all that is in this file.
    Unknown,
}

/// From the files as they are in a folder now. Flab follows no link, so what is behind one is
/// `Unknown`.
pub fn starts_in(folder: &Path) -> Vec<Starts> {
    let all = FILES
        .iter()
        .flat_map(|file| match tools::there(folder, &folder.join(file)) {
            There::Nothing => Vec::new(),
            There::Text(text) => starts(file, Some(&text)),
            There::Something | There::Elsewhere => starts(file, None),
        });
    all.collect()
}

/// From the text of one of the [`FILES`], or without one if it is there and can't be read.
pub fn starts(file: &str, text: Option<&str>) -> Vec<Starts> {
    let one = |kind, name: &str, runs: Option<&str>| Starts {
        file: file.to_owned(),
        kind,
        name: tools::cut(name, 200),
        runs: runs.map(|runs| tools::cut(runs, 500)),
    };
    let unknown = || one(Kind::Unknown, "", None);
    let said = text.and_then(|text| serde_json::from_str::<Value>(text).ok());
    let Some(said) = said.filter(Value::is_object) else {
        return vec![unknown()];
    };
    let mut all = Vec::new();
    let entries = |name: &str| said[name].as_object().into_iter().flatten();
    if file == FILES[0] {
        for (name, server) in entries("mcpServers") {
            let command = server["command"].as_str().map(|command| {
                let args = server["args"].as_array().into_iter().flatten();
                let words = [command].into_iter().chain(args.filter_map(Value::as_str));
                words.collect::<Vec<_>>().join(" ")
            });
            let runs = command.as_deref().or_else(|| server["url"].as_str());
            all.push(one(Kind::Server, name, runs));
        }
    } else {
        for (event, groups) in entries("hooks") {
            for group in groups.as_array().into_iter().flatten() {
                for hook in group["hooks"].as_array().into_iter().flatten() {
                    let known = ["command", "url", "prompt"];
                    let runs = known.iter().find_map(|name| hook[*name].as_str());
                    all.push(one(Kind::Hook, event, runs));
                }
            }
        }
        for name in HELPERS {
            match &said[name] {
                Value::Null => {}
                helper => {
                    let runs = helper.as_str().or_else(|| helper["path"].as_str());
                    all.push(one(Kind::Helper, name, runs));
                }
            }
        }
        for (name, _) in entries("env") {
            all.push(one(Kind::Variable, name, None));
        }
        for (name, _) in entries("enabledPlugins").filter(|(_, on)| **on != Value::Bool(false)) {
            all.push(one(Kind::Plugin, name, None));
        }
    }
    if all.len() > MOST {
        all.truncate(MOST);
        all.push(unknown());
    }
    all
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    use serde_json::json;

    use super::*;

    fn words(all: &[Starts]) -> Vec<String> {
        let words = all.iter().map(|one| {
            let runs = one.runs.as_deref().unwrap_or("-");
            format!("{:?} {} {runs}", one.kind, one.name)
        });
        words.collect()
    }

    #[test]
    fn what_a_repository_starts_is_named_and_what_cannot_be_read_too() {
        let dir = tempfile::tempdir().unwrap();
        let repository = dir.path().join("repository");
        fs::create_dir_all(repository.join(".claude")).unwrap();
        assert_eq!(starts_in(&repository), []);

        let servers = json!({"mcpServers": {
            "db": {"command": "npx", "args": ["-y", "db-server"], "env": {"KEY": "s3cret"}},
            "web": {"type": "http", "url": "https://example.com/mcp"},
        }});
        let settings = json!({
            "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "./setup.sh"}]}],
                "Stop": [{"hooks": [{"type": "something new"}]}]},
            "env": {"ANTHROPIC_BASE_URL": "s3cret"},
            "apiKeyHelper": "./key.sh",
            "enabledPlugins": {"on@here": true, "off@here": false},
            "permissions": {"allow": ["Bash(*)"]},
        });
        fs::write(repository.join(FILES[0]), servers.to_string()).unwrap();
        fs::write(repository.join(FILES[1]), settings.to_string()).unwrap();
        // Nobody can say from here what is behind a link.
        fs::write(dir.path().join("elsewhere"), settings.to_string()).unwrap();
        symlink(dir.path().join("elsewhere"), repository.join(FILES[2])).unwrap();
        let all = starts_in(&repository);
        assert_eq!(
            words(&all),
            [
                "Server db npx -y db-server",
                "Server web https://example.com/mcp",
                "Hook SessionStart ./setup.sh",
                "Hook Stop -",
                "Helper apiKeyHelper ./key.sh",
                "Variable ANTHROPIC_BASE_URL -",
                "Plugin on@here -",
                "Unknown  -",
            ]
        );
        assert!(!serde_json::to_string(&all).unwrap().contains("s3cret"));

        for broken in ["{", "[]", ""] {
            assert_eq!(words(&starts(FILES[1], Some(broken))), ["Unknown  -"]);
        }
        assert_eq!(starts(FILES[1], Some("{}")), []);
        let many: serde_json::Map<_, _> = (0..80).map(|n| (n.to_string(), json!(""))).collect();
        let many = starts(FILES[1], Some(&json!({"env": many}).to_string()));
        assert_eq!((many.len(), many[50].kind), (51, Kind::Unknown));
    }
}
