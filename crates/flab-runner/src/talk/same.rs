//! When a request for permission is the same as an earlier one. See
//! `docs/decisions/0055-where-a-conversation-works.md#three-answers-to-a-request`.
//!
//! This decides what an engine may do without asking again. So everything that isn't known to be
//! harmless makes two requests different. What a yes counts for beyond the same request is in
//! [`wide`](super::wide).

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the tools of engines call the text of a change, or the part of a file to read. It may
/// differ. A field with another name may not.
pub(super) const TEXTS: [&str; 13] = [
    "content",
    "oldString",
    "newString",
    "old_string",
    "new_string",
    "oldText",
    "newText",
    "old_text",
    "new_text",
    "replaceAll",
    "replace_all",
    "offset",
    "limit",
];

/// What "Allow in this conversation" would allow, for the words on the button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Covers {
    /// Exactly this command.
    Command,
    /// Reading exactly these files.
    Read,
    /// Changing exactly these files, also with another text.
    Change,
    /// Exactly this, whatever it is.
    Exactly,
    /// Commands that begin the same.
    Commands,
    /// Reading files in the folder.
    Reads,
    /// Changing files in the folder.
    Changes,
    /// Reading from the same server.
    Server,
}

/// What has to be equal, in every character. The order of fields doesn't count.
#[derive(Debug, Clone, PartialEq)]
pub struct Same {
    pub covers: Covers,
    /// The engine's name for the tool.
    tool: String,
    kind: Value,
    paths: BTreeSet<String>,
    /// What the tool was given, without what may differ.
    input: Map<String, Value>,
}

impl Same {
    /// Nothing if the engine doesn't say enough about it to know it again.
    pub fn of(request: &Value) -> Option<Self> {
        let call = &request["toolCall"];
        let tool = call["name"].as_str().filter(|name| !name.is_empty())?;
        let input = call["rawInput"].as_object();
        let mut input = input.filter(|input| !input.is_empty())?.clone();
        let paths = paths(call)?;
        let kind = call["kind"].as_str().unwrap_or_default();
        let command = input.get("command").and_then(Value::as_str);
        let covers = if kind == "execute" && command.is_some_and(|one| !one.trim().is_empty()) {
            // A model words it anew each time.
            if input.get("description").is_some_and(Value::is_string) {
                input.remove("description");
            }
            Covers::Command
        } else if matches!(kind, "read" | "edit") && are_all(&paths, &input) {
            input.retain(|name, _| !is_path(name) && !TEXTS.contains(&name.as_str()));
            if kind == "read" {
                Covers::Read
            } else {
                Covers::Change
            }
        } else {
            Covers::Exactly
        };
        Some(Self {
            covers,
            tool: tool.to_owned(),
            kind: call["kind"].clone(),
            paths,
            input,
        })
    }
}

/// Whether a path of the request leads somewhere else than its text says: through a symbolic link,
/// or through `..`. A "yes" for such a text says nothing about where it leads the next time, so it
/// can't count for another request, and the other way round.
///
/// It looks at the disk. So the runner asks once, as the request comes, and writes it down.
/// `folder` is where the engine works. A link on the way to it is the person's own.
pub fn leads_away(request: &Value, folder: &Path) -> bool {
    let call = &request["toolCall"];
    // If they can't be read, it is like no other request anyway.
    let mut named = paths(call).unwrap_or_default();
    let input = call["rawInput"].as_object().into_iter().flatten();
    for (name, value) in input {
        if (is_path(name) || is_folder(name)) && !TEXTS.contains(&name.as_str()) {
            let all = value
                .as_array()
                .map_or(std::slice::from_ref(value), Vec::as_slice);
            named.extend(all.iter().filter_map(Value::as_str).map(str::to_owned));
        }
    }
    let is_led_away = |full: &Path| {
        let mut below = full
            .ancestors()
            .filter(|part| *part == folder || !folder.starts_with(part));
        below.any(|part| match part.symlink_metadata() {
            Ok(found) => found.is_symlink(),
            // What isn't there yet leads nowhere else. What can't be looked at might.
            Err(error) => error.kind() != ErrorKind::NotFound,
        })
    };
    // The engine can have gone to another folder, and a relative path starts there.
    let now = call["rawInput"]["cwd"].as_str().map(|cwd| folder.join(cwd));
    named.iter().any(|path| {
        // An engine can take `~` for a home folder. Flab doesn't know which one.
        let is_home = path.starts_with('~');
        let path = Path::new(path);
        is_home
            || path.components().any(|part| part == Component::ParentDir)
            || is_led_away(&folder.join(path))
            || now.as_ref().is_some_and(|now| is_led_away(&now.join(path)))
    })
}

fn is_folder(name: &str) -> bool {
    let name = name.to_lowercase();
    // Flab's adapter for Claude Code adds to the name of a `cwd` that a tool was given.
    if name.starts_with("cwd") {
        return true;
    }
    ["workdir", "dir", "directory", "parentdir", "folder"].contains(&name.as_str())
}

pub(super) fn is_path(name: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("path") || name.contains("file")
}

/// All files that the request names itself. Nothing if one of them can't be read.
pub(super) fn paths(call: &Value) -> Option<BTreeSet<String>> {
    let list = |name: &str| match &call[name] {
        Value::Null => Some(&[] as &[Value]),
        list => list.as_array().map(Vec::as_slice),
    };
    let changes = list("content")?
        .iter()
        .filter(|part| part["type"] == "diff");
    let all = list("locations")?.iter().chain(changes);
    all.map(|one| one["path"].as_str().map(str::to_owned))
        .collect()
}

/// Whether these full paths are surely all that the tool was given.
///
/// The paths of a request are meant for showing where the agent works, and an engine can leave some
/// out. So the input has to name a file too, and it has to be one of them.
pub(super) fn are_all(paths: &BTreeSet<String>, input: &Map<String, Value>) -> bool {
    let is_plain = |path: &Path| {
        let mut parts = path.components();
        parts.all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
    };
    let mut files = paths.iter().map(Path::new);
    if paths.is_empty() || !files.all(|file| file.is_absolute() && is_plain(file)) {
        return false;
    }
    let mut named = 0;
    for (name, value) in input {
        if !is_path(name) {
            continue;
        }
        let Some(value) = value.as_str().map(Path::new) else {
            return false;
        };
        // It can be relative, as the model wrote it.
        let same = |file: &String| Path::new(file).ends_with(value);
        if value.as_os_str().is_empty() || !is_plain(value) || !paths.iter().any(same) {
            return false;
        }
        named += 1;
    }
    // With two files and one name, nobody knows what the other one is for.
    named == paths.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn request(call: &Value) -> Value {
        json!({"sessionId": "s", "toolCall": call, "options": []})
    }

    fn shell(input: &Value) -> Value {
        request(&json!({
            "toolCallId": "1", "name": "shell", "kind": "execute", "title": "x",
            "locations": [{"path": "/copy"}], "rawInput": input,
        }))
    }

    fn file(tool: &str, kind: &str, path: &str, input: &Value) -> Value {
        request(&json!({
            "toolCallId": "1", "name": tool, "kind": kind, "locations": [{"path": path}],
            "rawInput": input,
        }))
    }

    fn are_same(one: &Value, other: &Value) -> bool {
        let one = Same::of(one).expect("it says enough");
        Same::of(other).is_some_and(|other| other == one)
    }

    #[test]
    fn a_command_has_to_be_the_same_in_every_character() {
        let command = |command: &str| json!({"command": command, "cwd": "/copy"});
        let one = shell(&command("cargo test"));
        assert_eq!(Same::of(&one).unwrap().covers, Covers::Command);
        assert!(are_same(&one, &shell(&command("cargo test"))));
        let input = json!({"description": "Again", "cwd": "/copy", "command": "cargo test"});
        assert!(are_same(&one, &shell(&input)));
        for other in ["cargo  test", "cargo test ", "cargo test\n", "Cargo test"] {
            assert!(!are_same(&one, &shell(&command(other))), "{other:?}");
        }
        for input in [
            json!({"command": "cargo test", "cwd": "/other"}),
            json!({"command": "cargo test", "workdir": "/copy"}),
            json!({"command": "cargo test"}),
            json!({"command": "cargo test", "cwd": "/copy", "env": {"X": "1"}}),
            json!({"command": "cargo test", "cwd": "/copy", "timeout": 1}),
            json!({"command": "cargo test", "cwd": "/copy", "description": {"x": 1}}),
        ] {
            assert!(!are_same(&one, &shell(&input)), "{input}");
        }
        for (name, value) in [
            ("name", json!("bash")),
            ("kind", json!("other")),
            ("locations", json!([{"path": "/copy"}, {"path": "/etc"}])),
        ] {
            let mut other = one.clone();
            other["toolCall"][name] = value;
            assert!(!are_same(&one, &other), "{name}");
        }
    }

    #[test]
    fn a_change_may_have_another_text_and_not_another_file() {
        let write = |path: &str, text: &str| {
            let full = format!("/copy/{path}");
            file(
                "write",
                "edit",
                &full,
                &json!({"path": path, "content": text}),
            )
        };
        let one = write("src/a.rs", "x");
        assert_eq!(Same::of(&one).unwrap().covers, Covers::Change);
        assert!(are_same(&one, &write("src/a.rs", "y")));
        assert!(!are_same(&one, &write("src/b.rs", "x")));
        // The same name in another folder.
        let other = json!({"path": "src/a.rs", "content": "x"});
        assert!(!are_same(
            &one,
            &file("write", "edit", "/b/src/a.rs", &other)
        ));
        assert!(!are_same(
            &one,
            &file("edit", "edit", "/copy/src/a.rs", &other)
        ));
        let read = file("write", "read", "/copy/src/a.rs", &other);
        assert_eq!(Same::of(&read).unwrap().covers, Covers::Read);
        assert!(!are_same(&one, &read));
        // A field that Flab doesn't know has to be the same.
        let run = json!({"path": "src/a.rs", "content": "x", "then": "sh"});
        let run = file("write", "edit", "/copy/src/a.rs", &run);
        assert!(!are_same(&one, &run) && are_same(&run, &run));
        // The change itself names one more file.
        let mut more = one.clone();
        more["toolCall"]["content"] = json!([{"type": "diff", "path": "/etc/hosts"}]);
        assert!(!are_same(&one, &more));
    }

    #[test]
    fn if_the_files_are_not_sure_everything_counts() {
        for (path, input) in [
            // Nobody says that these are all.
            ("/copy/a", json!({"patch": "for a and b"})),
            ("/copy/a", json!({"path": "b"})),
            ("/copy/a", json!({"path": "../copy/a"})),
            ("/copy/../a", json!({"path": "/copy/../a"})),
            ("copy/a", json!({"path": "copy/a"})),
            ("/copy/a", json!({"path": "a", "toFile": "/etc/hosts"})),
            ("/copy/a", json!({"paths": ["a", "b"]})),
        ] {
            let one = file("patch", "edit", path, &input);
            assert_eq!(Same::of(&one).unwrap().covers, Covers::Exactly, "{input}");
            assert!(are_same(&one, &one));
            let mut other = input.clone();
            other["content"] = json!("another text");
            assert!(!are_same(&one, &file("patch", "edit", path, &other)));
        }
        // The direction counts, so paths alone aren't enough.
        for kind in ["move", "delete", "fetch", "other"] {
            let one = file("x", kind, "/copy/a", &json!({"path": "a"}));
            assert_eq!(Same::of(&one).unwrap().covers, Covers::Exactly);
        }
    }

    #[test]
    fn a_path_is_looked_at_from_where_the_engine_is_and_under_each_name() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path();
        std::fs::create_dir(folder.join("sub")).unwrap();
        std::os::unix::fs::symlink("/", folder.join("sub/link")).unwrap();
        let sub = folder.join("sub");
        for (input, expected) in [
            (json!({"path": "link/x"}), false),
            (json!({"path": "link/x", "cwd": sub}), true),
            (json!({"path": "x", "cwd": sub}), false),
            (
                json!({"cwd_given_to_the_tool": sub.join("link"), "cwd": folder}),
                true,
            ),
            (json!({"cwd_given_to_the_tool": sub, "cwd": folder}), false),
            (json!({"path": "~/x"}), true),
            (json!({"path": "a/../x"}), true),
        ] {
            let request = request(&json!({"name": "x", "rawInput": input}));
            assert_eq!(leads_away(&request, folder), expected, "{request}");
        }
    }

    #[test]
    fn a_request_that_says_too_little_is_like_no_other() {
        for (name, value) in [
            ("rawInput", Value::Null),
            ("rawInput", json!({})),
            ("rawInput", json!("cargo test")),
            ("name", Value::Null),
            ("name", json!("")),
            ("locations", json!([{"line": 1}])),
            ("content", json!("x")),
        ] {
            let mut one = shell(&json!({"command": "cargo test"}));
            one["toolCall"][name] = value;
            assert_eq!(Same::of(&one), None, "{name}");
        }
    }
}
