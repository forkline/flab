//! What a person has to know about a request before they answer it, and what its text alone doesn't
//! say: where its files are, seen from the folder of the conversation, and what the settings of a
//! tool mean. See `docs/decisions/0055-where-a-conversation-works.md#what-you-see-before-you-answer`.
//!
//! It is only for showing. What a yes counts for goes by the request as it came, see
//! [`same`](super::same) and [`wide`](super::wide).

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::same::is_path;
use crate::harness::ByCommand;

/// The fields that name the folder of a command, the first one that is there.
const FOLDERS: [&str; 3] = ["cwd", "workdir", "directory"];
/// What engines call their shell. Another tool can mean something else with the same field.
const SHELLS: [&str; 3] = ["Bash", "bash", "shell"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shows {
    /// All files that the request names, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<Named>,
    /// Where a command runs, if the engine says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<Named>,
    /// What the settings of the tool mean, as sentences.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The fields of the input that say nothing beyond all this.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub said: BTreeSet<String>,
}

/// A file or a folder that a request names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Named {
    /// As the engine wrote it.
    pub path: String,
    /// From the folder of the conversation on, and empty for that folder itself. Only if it surely
    /// is in there, so that nothing else can look as if it were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// It is outside of the folder of the conversation, or leads out of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    /// Where it really is, if a link or `..` leads there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leads_to: Option<String>,
    /// Nobody can say where it leads.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsure: bool,
}

impl Shows {
    /// It looks at the disk. So the runner asks once, as the request comes, and writes it down.
    /// `folder` is where the conversation works, and `engine` says what only it can know.
    pub fn of(request: &Value, folder: &Path, engine: ByCommand<'_>) -> Self {
        let call = &request["toolCall"];
        let none = Map::new();
        let input = call["rawInput"].as_object().unwrap_or(&none);
        let is_command = call["kind"] == "execute" && call["rawInput"]["command"].is_string();
        let mut shows = Self::default();
        let given = FOLDERS.into_iter().find_map(|name| {
            let path = input.get(name)?.as_str().filter(|path| !path.is_empty())?;
            Some((name, path))
        });
        // Flab's adapter for Claude Code says so for an agent below the main one. It is no folder.
        let is_unknown = given == Some(("cwd", "unknown"));
        // A relative path starts where the engine is.
        let base = match given {
            _ if is_unknown => None,
            Some((_, path)) if Path::new(path).is_absolute() => Some(PathBuf::from(path)),
            Some((_, path)) => Some(folder.join(path)),
            None => Some(folder.to_owned()),
        };
        let tool = call["name"].as_str().unwrap_or_default();
        // The order of the fields is the engine's, and can be lost on the way. How many lines it
        // reads is said after from which line on.
        let mut fields: Vec<_> = input.iter().collect();
        fields.sort_by_key(|&(name, _)| (name == "limit", name));
        for (name, value) in fields {
            let words = value.as_u64();
            let words = words.and_then(|value| engine.number(tool, name, value));
            if words.is_some() {
                shows.say(name, words);
            }
        }
        if is_command {
            let base = (!is_unknown).then_some(folder);
            shows.folder = given.map(|(_, path)| Named::of(path, folder, base));
            shows.said.extend(given.map(|(name, _)| name.to_owned()));
            shows.explain_command(call, input);
        }
        let folder_of_command = given.filter(|_| is_command).map(|(_, path)| path);
        for path in named(call) {
            let is_new = shows.files.iter().all(|one| one.path != path);
            if is_new && Some(path) != folder_of_command {
                shows.files.push(Named::of(path, folder, base.as_deref()));
            }
        }
        if !is_command && !shows.files.is_empty() {
            shows.explain_change(call, input, given, base.as_deref());
        }
        shows
    }

    fn explain_command(&mut self, call: &Value, input: &Map<String, Value>) {
        if !call["name"]
            .as_str()
            .is_some_and(|name| SHELLS.contains(&name))
        {
            return;
        }
        for (name, words) in [
            (
                "run_in_background",
                "It goes on in the background, while the agent does something else.",
            ),
            (
                "dangerouslyDisableSandbox",
                "It runs outside of the sandbox of the engine.",
            ),
        ] {
            if let Some(is_on) = input.get(name).and_then(Value::as_bool) {
                self.say(name, is_on.then(|| words.to_owned()));
            }
        }
    }

    fn explain_change(
        &mut self,
        call: &Value,
        input: &Map<String, Value>,
        given: Option<(&str, &str)>,
        base: Option<&Path>,
    ) {
        for name in ["replace_all", "replaceAll"] {
            if call["kind"] != "edit" {
                break;
            }
            if let Some(is_on) = input.get(name).and_then(Value::as_bool) {
                let words = "Every place in the file with this text changes, and not only one.";
                self.say(name, is_on.then(|| words.to_owned()));
            }
        }
        // Another name for one of the files that are shown.
        let is_shown = |path: &str| {
            let full = base.map(|base| base.join(path));
            let same =
                |one: &Named| one.path == path || Some(Path::new(&one.path)) == full.as_deref();
            self.files.iter().any(same)
        };
        let names = input
            .iter()
            .filter(|(name, value)| is_path(name) && value.as_str().is_some_and(is_shown));
        let names: Vec<_> = names.map(|(name, _)| name.clone()).collect();
        self.said.extend(names);
        // To read or change a file, only a relative path depends on it. All else can work in that folder,
        // and another name can mean another thing.
        let is_only_start = given.is_some_and(|(name, _)| name == "cwd")
            && ["read", "edit"].iter().any(|kind| call["kind"] == *kind);
        let mut files = self.files.iter();
        if let Some((name, _)) = given
            && is_only_start
            && files.all(|one| Path::new(&one.path).is_absolute())
        {
            self.said.insert(name.to_owned());
        }
    }

    fn say(&mut self, name: &str, words: Option<String>) {
        self.said.insert(name.to_owned());
        self.notes.extend(words);
    }
}

impl Named {
    /// `folder` is where the conversation works, and `base` where a relative path starts.
    fn of(path: &str, folder: &Path, base: Option<&Path>) -> Self {
        let mut named = Self {
            path: path.to_owned(),
            ..Self::default()
        };
        let written = Path::new(path);
        let full = if written.is_absolute() {
            Some(written.to_owned())
        } else {
            // An engine can take `~` for a home folder. Flab doesn't know which one.
            base.filter(|_| !path.starts_with('~'))
                .map(|base| base.join(written))
        };
        let Some(full) = full else {
            named.unsure = true;
            return named;
        };
        let home = folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
        let Some(real) = real(&full) else {
            named.unsure = true;
            named.outside = below(&full, folder, &home).is_none();
            return named;
        };
        let inside = real.strip_prefix(&home).ok();
        named.outside = inside.is_none();
        match below(&full, folder, &home) {
            // The usual case: it is where it says that it is.
            Some(short) if Some(short) == inside => named.short = short_of(short),
            short => {
                // A relative path alone doesn't say where it is.
                if full != real || inside.is_none() && !written.is_absolute() {
                    let target = inside.and_then(short_of);
                    named.leads_to =
                        Some(target.unwrap_or_else(|| real.to_string_lossy().into_owned()));
                }
                if inside.is_some() {
                    named.short = short.and_then(short_of);
                }
            }
        }
        named
    }
}

/// The part of a plain path below the folder, which can be named with or without its own links.
fn below<'a>(full: &'a Path, folder: &Path, home: &Path) -> Option<&'a Path> {
    let is_plain = |part| matches!(part, Component::RootDir | Component::Normal(_));
    if !full.components().all(is_plain) {
        return None;
    }
    let below = full.strip_prefix(folder);
    below.or_else(|_| full.strip_prefix(home)).ok()
}

/// A name that begins with a space, with `~` or with a sign that looks like `/` would pass for
/// another place without the way to it.
fn short_of(below: &Path) -> Option<String> {
    let text = below.to_str()?;
    let is_clear = |first: char| first.is_ascii_alphanumeric() || "._-@".contains(first);
    Some(match text.chars().next() {
        Some(first) if !is_clear(first) => format!("./{text}"),
        _ => text.to_owned(),
    })
}

/// Where a path leads through all links, also if there is nothing yet.
fn real(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut at = path;
    loop {
        match at.symlink_metadata() {
            // A link that leads to nothing has no place.
            Ok(_) => {
                let mut real = at.canonicalize().ok()?;
                real.extend(missing.iter().rev());
                return Some(real);
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                missing.push(at.file_name()?);
                at = at.parent()?;
            }
            Err(_) => return None,
        }
    }
}

/// The paths of a request, in its order.
fn named(call: &Value) -> impl Iterator<Item = &str> {
    let list = |name: &str| call[name].as_array().into_iter().flatten();
    let changes = list("content").filter(|part| part["type"] == "diff");
    let all = list("locations").chain(changes);
    all.filter_map(|one| one["path"].as_str())
        .filter(|path| !path.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::by_command;
    use serde_json::json;
    use std::fs;
    use std::os::unix::fs::symlink;

    /// What the runner writes down for an engine that this command starts.
    fn shows_with(command: &[&str], request: &Value, folder: &Path) -> Shows {
        let command: Vec<_> = command.iter().map(|&word| word.to_owned()).collect();
        Shows::of(request, folder, by_command(&command))
    }

    const CLAUDE: [&str; 2] = ["flab", "claude-acp"];

    fn edit(path: &str, input: Value) -> Value {
        let mut input = input;
        input["file_path"] = path.into();
        json!({"toolCall": {
            "name": "Edit", "kind": "edit", "locations": [{"path": path}], "rawInput": input,
            "content": [{"type": "diff", "path": path, "oldText": "a", "newText": "b"}],
        }})
    }

    /// The conversation's folder `work`, and beside it `outside`, with links from one to the other.
    fn place() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let work = root.join("work");
        for folder in ["work/src", "outside", "work-of-another"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        fs::write(work.join("src/a.rs"), "a").unwrap();
        fs::write(root.join("outside/notes"), "a").unwrap();
        symlink(root.join("outside"), work.join("way")).unwrap();
        symlink("a.rs", work.join("src/other.rs")).unwrap();
        symlink("nowhere", work.join("dangling")).unwrap();
        symlink(&work, root.join("same")).unwrap();
        (dir, work)
    }

    #[test]
    fn a_path_is_short_only_if_it_surely_is_in_the_folder() {
        let (_dir, work) = place();
        let root = work.parent().unwrap();
        let of = |path: &Path| Named::of(path.to_str().unwrap(), &work, Some(&work));
        for name in ["src/a.rs", "new/b.rs", ".env", "@types/x", "ä.rs"] {
            let named = of(&work.join(name));
            let short = if name == "ä.rs" { "./ä.rs" } else { name };
            assert_eq!(named.short.as_deref(), Some(short));
            assert!(!named.outside && !named.unsure && named.leads_to.is_none());
        }
        // A folder that only begins the same.
        for path in [root.join("work-of-another/a"), root.join("outside/notes")] {
            let named = of(&path);
            assert!(named.outside && named.short.is_none(), "{named:?}");
            assert_eq!(named.leads_to, None);
        }
        let through = of(&work.join("way/notes"));
        let notes = root.join("outside/notes").display().to_string();
        assert!(through.outside && through.short.is_none());
        assert_eq!(through.leads_to.as_ref(), Some(&notes));
        let dots = of(&work.join("src/../../outside/notes"));
        assert!(dots.outside && dots.short.is_none());
        assert_eq!(dots.leads_to.as_ref(), Some(&notes));
        // A link that stays inside.
        let other = of(&work.join("src/other.rs"));
        assert_eq!(other.short.as_deref(), Some("src/other.rs"));
        assert_eq!(other.leads_to.as_deref(), Some("src/a.rs"));
        assert!(!other.outside);
        for path in [work.join("dangling"), work.join("missing/../src/a.rs")] {
            let named = of(&path);
            assert!(named.unsure && named.short.is_none(), "{named:?}");
        }
        assert!(of(Path::new("~/notes")).unsure);
        // The way to the folder may have links.
        let linked = root.join("same");
        let named = Named::of(work.join("src/a.rs").to_str().unwrap(), &linked, None);
        assert_eq!(named.short.as_deref(), Some("src/a.rs"));
    }

    #[test]
    fn a_name_never_passes_for_another_place() {
        let (_dir, work) = place();
        for name in [
            " /etc/hosts",
            "~/.ssh/config",
            "\u{2215}etc/hosts",
            "\u{202e}x",
        ] {
            let named = Named::of(work.join(name).to_str().unwrap(), &work, None);
            assert_eq!(named.short, Some(format!("./{name}")));
        }
    }

    #[test]
    fn a_relative_path_starts_where_the_engine_is() {
        let (_dir, work) = place();
        let of = |input: Value| {
            let mut shows = shows_with(&CLAUDE, &edit("a.rs", input), &work);
            shows.files.remove(0)
        };
        assert_eq!(of(json!({})).short.as_deref(), Some("a.rs"));
        let below = of(json!({"cwd": work.join("src")}));
        assert_eq!(below.short.as_deref(), Some("src/a.rs"));
        let above = of(json!({"cwd": work.parent()}));
        assert!(above.outside && above.short.is_none());
        let real = work.parent().unwrap().join("a.rs").display().to_string();
        assert_eq!(above.leads_to, Some(real));
        // An agent below the main one can be anywhere.
        let unknown = of(json!({"cwd": "unknown"}));
        assert!(unknown.unsure && unknown.short.is_none());
    }

    #[test]
    fn what_the_settings_of_a_tool_mean_is_said_and_only_then_left_out() {
        let (_dir, work) = place();
        let path = work.join("src/a.rs");
        let path = path.to_str().unwrap();
        let shows = |input: Value| shows_with(&CLAUDE, &edit(path, input), &work);
        let every = shows(json!({"replace_all": true, "cwd": work, "then": "sh"}));
        assert!(every.notes[0].starts_with("Every place"));
        let said: Vec<_> = every.said.iter().map(String::as_str).collect();
        assert_eq!(said, ["cwd", "file_path", "replace_all"]);
        let one = shows(json!({"replaceAll": false}));
        assert!(one.notes.is_empty() && one.said.contains("replaceAll"));
        // A value that isn't understood stays.
        assert!(
            !shows(json!({"replace_all": "yes"}))
                .said
                .contains("replace_all")
        );
        assert!(!shows(json!({"filePath": "b.rs"})).said.contains("filePath"));
        // The same file with a relative name.
        assert!(
            shows(json!({"filePath": "src/a.rs"}))
                .said
                .contains("filePath")
        );
    }

    #[test]
    fn a_command_says_where_it_runs_and_how() {
        let (_dir, work) = place();
        let shows = |name: &str, input: Value| {
            let locations = json!([{"path": work}, {"path": "/etc/hosts"}]);
            let call = json!({
                "name": name, "kind": "execute", "rawInput": input, "locations": locations,
            });
            shows_with(&CLAUDE, &json!({"toolCall": call}), &work)
        };
        let input = json!({
            "command": "x", "cwd": work, "timeout": 120_000, "run_in_background": true,
            "dangerouslyDisableSandbox": false,
        });
        let one = shows("Bash", input.clone());
        assert_eq!(one.folder.unwrap().short.as_deref(), Some(""));
        assert_eq!(one.files.len(), 1);
        assert!(one.files[0].outside);
        assert_eq!(one.notes.len(), 2, "{:?}", one.notes);
        assert_eq!(
            one.notes[0],
            "The agent waits at most 2 minutes for it. It can go on after that."
        );
        assert_eq!(one.said.len(), 4);
        // Another tool can mean something else with it.
        let other = shows("run", input);
        assert!(other.notes.is_empty() && !other.said.contains("timeout"));
        let outside = shows("shell", json!({"command": "x", "workdir": "/etc"}));
        assert!(outside.folder.unwrap().outside);
    }

    #[test]
    fn a_folder_is_left_out_only_where_a_file_is_read_or_changed() {
        let (_dir, work) = place();
        let path = work.join("src/a.rs");
        let said = |kind: &str, input: Value| {
            let call = json!({
                "name": "x", "kind": kind, "rawInput": input, "locations": [{"path": path}],
            });
            shows_with(&CLAUDE, &json!({"toolCall": call}), &work).said
        };
        for kind in ["read", "edit"] {
            assert!(said(kind, json!({"cwd": "/elsewhere"})).contains("cwd"));
            for name in ["workdir", "directory"] {
                assert!(said(kind, json!({name: "/elsewhere"})).is_empty());
            }
        }
        let install = json!({"command": ["make", "install"], "cwd": "/elsewhere"});
        assert!(said("execute", install).is_empty());
        assert!(said("delete", json!({"directory": "/elsewhere"})).is_empty());
        for kind in ["delete", "move", "other"] {
            assert!(said(kind, json!({"cwd": "/elsewhere"})).is_empty());
        }
    }

    #[test]
    fn a_folder_that_nobody_knows_is_no_folder_of_that_name() {
        let (_dir, work) = place();
        let folder = |field: &str| {
            let call = json!({
                "name": "Bash", "kind": "execute", "rawInput": {"command": "x", field: "unknown"},
            });
            let shows = shows_with(&CLAUDE, &json!({"toolCall": call}), &work);
            shows.folder.unwrap()
        };
        let named = folder("cwd");
        assert!(named.unsure && named.short.is_none() && !named.outside);
        // Only the adapter's own field says that. Another one names a folder.
        assert_eq!(folder("workdir").short.as_deref(), Some("unknown"));
    }

    #[test]
    fn a_number_is_said_in_words_only_for_an_engine_whose_unit_is_known() {
        let (_dir, work) = place();
        let shows = |engine: &[&str], tool: &str, kind: &str, input: Value| {
            let call = json!({"name": tool, "kind": kind, "rawInput": input});
            let shows = shows_with(engine, &json!({"toolCall": call}), &work);
            (shows.notes, shows.said.into_iter().collect::<Vec<_>>())
        };
        let opencode = ["opencode", "acp"];
        let run = json!({"command": "x", "timeout": 1_000});
        let waits = "The agent waits at most 1 second for it. It can go on after that.";
        for (engine, tool) in [(CLAUDE, "Bash"), (opencode, "shell")] {
            let (notes, said) = shows(&engine, tool, "execute", run.clone());
            assert_eq!((notes, said), (vec![waits.into()], vec!["timeout".into()]));
        }
        let lines = json!({"offset": 20, "limit": 5});
        let turned = json!({"limit": 5, "offset": 20});
        for (engine, tool, input) in [
            (CLAUDE, "Read", &lines),
            (CLAUDE, "Read", &turned),
            (opencode, "read", &lines),
            (opencode, "read", &turned),
        ] {
            let (notes, said) = shows(&engine, tool, "read", input.clone());
            let words = ["It reads from line 20 on.", "It reads at most 5 lines."];
            assert_eq!(notes, words);
            assert_eq!(said, ["limit", "offset"]);
        }
        // It stays in sight as it came, so nothing says that it was said.
        for (engine, tool, input) in [
            (&["other"][..], "shell", &run),
            (&["other"], "Read", &lines),
            (&CLAUDE, "mcp__s__run", &run),
            (&CLAUDE, "Bash", &json!({"command": "x", "timeout": "1000"})),
            (&CLAUDE, "Bash", &json!({"command": "x", "timeout": 0})),
        ] {
            let nothing = (Vec::new(), Vec::new());
            assert_eq!(shows(engine, tool, "execute", input.clone()), nothing);
        }
    }
}
