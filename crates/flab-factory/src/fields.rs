//! Reads typed values out of a YAML tree, reporting whatever doesn't fit.
//!
//! Functions return `None` when a value can't be used, after reporting why.

use std::{fs, io::ErrorKind, mem, path::Path};

use crate::{
    problem::{Reporter, closest, quoted, suggest},
    yaml::{Entry, Node, Value},
};

/// Nobody writes one that is as large by hand.
const LARGEST_FILE: u64 = 1_000_000;

/// The fields of one mapping. Each is taken out once, by name.
pub(crate) struct Fields {
    line: usize,
    owner: String,
    entries: Vec<Entry>,
}

impl Fields {
    /// Reports every field that isn't `known`. An obvious typo is then read as the field it was
    /// meant to be, so that it doesn't cause more problems further on.
    ///
    /// `owner` says whose fields these are in messages, and `line` is where the owner starts.
    pub fn read(
        node: Node,
        line: usize,
        owner: impl Into<String>,
        known: &[&str],
        report: &mut Reporter,
    ) -> Option<Self> {
        let owner = owner.into();
        let mut entries = match node.value {
            Value::Map(entries) => entries,
            Value::Invalid => return None,
            Value::Text(_) | Value::List(_) => {
                report.add(
                    node.line,
                    format!("Expected the fields of {owner} here."),
                    format!(
                        "Write them as `field: value`. The fields are {}.",
                        quoted(known)
                    ),
                );
                return None;
            }
        };
        let mut unused: Vec<_> = known
            .iter()
            .copied()
            .filter(|name| entries.iter().all(|entry| entry.key != *name))
            .collect();
        for entry in &mut entries {
            let Entry { key, line, .. } = entry;
            if known.contains(&key.as_str()) {
                continue;
            }
            let meant = closest(key, &unused);
            let fix = match meant {
                Some(name) => format!("Did you mean `{name}`?"),
                None => format!("Remove it. The fields are {}.", quoted(known)),
            };
            report.add(*line, format!("`{key}` isn't a field of {owner}."), fix);
            if let Some(name) = meant {
                unused.retain(|one| *one != name);
                name.clone_into(key);
            }
        }
        Some(Self {
            line,
            owner,
            entries,
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|entry| entry.key == name)
    }

    /// How many values a field has that takes several.
    pub fn count(&self, name: &str) -> usize {
        let entry = self.entries.iter().find(|entry| entry.key == name);
        entry.map_or(0, |entry| match &entry.value.value {
            Value::Map(entries) => entries.len(),
            Value::List(items) => items.len(),
            Value::Text(_) | Value::Invalid => 0,
        })
    }

    pub fn take(&mut self, name: &str) -> Option<Node> {
        let entry = self.entries.iter_mut().find(|entry| entry.key == name)?;
        let taken = Node {
            line: entry.line,
            value: Value::Invalid,
        };
        Some(mem::replace(&mut entry.value, taken))
    }

    /// The line of a field, also after it was taken.
    pub fn line_of(&self, name: &str) -> usize {
        let entry = self.entries.iter().find(|entry| entry.key == name);
        entry.map_or(self.line, |entry| entry.line)
    }

    /// Takes a field that must be there. `example` shows how to write it.
    pub fn require(&mut self, name: &str, example: &str, report: &mut Reporter) -> Option<Node> {
        let node = self.take(name);
        if node.is_none() {
            report.add(
                self.line,
                format!("`{name}` is missing from {}.", self.owner),
                format!("Add it, for example `{example}`."),
            );
        }
        node
    }
}

/// Reads text that isn't empty. `what` names it in messages.
pub(crate) fn text(node: Node, what: &str, report: &mut Reporter) -> Option<String> {
    match node.value {
        Value::Text(text) if text.trim().is_empty() => {
            report.add_or(
                node.line,
                (format!("{what} is empty."), "Write a value for it."),
                ("This is empty.", "Write a value for it."),
            );
            None
        }
        Value::Text(text) => Some(text),
        Value::List(_) | Value::Map(_) => {
            report.add(
                node.line,
                format!("{what} should be a single value."),
                "Write it as plain text.",
            );
            None
        }
        Value::Invalid => None,
    }
}

/// Reads a list of texts without repetitions, with the line of each.
pub(crate) fn texts(node: Node, what: &str, report: &mut Reporter) -> Vec<(String, usize)> {
    let items = match node.value {
        Value::List(items) => items,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::Map(_) => {
            report.add(
                node.line,
                format!("{what} should be a list."),
                "Put the values in brackets, such as `[one, two]`.",
            );
            return Vec::new();
        }
    };
    let mut found: Vec<(String, usize)> = Vec::new();
    for item in items {
        let line = item.line;
        let Some(text) = text(item, &format!("A value in {what}"), report) else {
            continue;
        };
        if found.iter().any(|(other, _)| *other == text) {
            report.add(
                line,
                format!("{what} lists `{text}` twice."),
                "Remove one of them.",
            );
        } else {
            found.push((text, line));
        }
    }
    found
}

/// Like [`texts`], but there has to be at least one.
pub(crate) fn some_texts(node: Node, what: &str, report: &mut Reporter) -> Vec<(String, usize)> {
    if matches!(&node.value, Value::List(items) if items.is_empty()) {
        report.add(node.line, format!("{what} is empty."), "List at least one.");
    }
    texts(node, what, report)
}

/// Reports names that would be awkward in commands, links and references such as `feature@4f1c2ab`.
pub(crate) fn check_name(name: &str, line: usize, what: &str, report: &mut Reporter) {
    let valid = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valid {
        report.add(
            line,
            format!("`{name}` can't be used as {what}."),
            "Use only letters, digits, `-` and `_`, starting with a letter or digit.",
        );
    }
}

/// Reads the `name` field, which has to match the folder when that is known.
pub(crate) fn own_name(
    fields: &mut Fields,
    folder: Option<&str>,
    report: &mut Reporter,
) -> Option<String> {
    let example = format!("name: {}", folder.unwrap_or("my-name"));
    let node = fields.require("name", &example, report)?;
    let line = node.line;
    let name = text(node, "`name`", report)?;
    check_name(&name, line, "a name", report);
    if let Some(folder) = folder.filter(|folder| *folder != name) {
        report.add(
            line,
            format!("The name is `{name}`, but the folder is `{folder}`."),
            "Give both the same name.",
        );
    }
    Some(name)
}

/// Finds `name` in `known`. A typo is reported and then read as what was probably meant.
pub(crate) fn resolve(
    name: &str,
    known: &[&str],
    line: usize,
    message: impl Into<String>,
    report: &mut Reporter,
) -> Option<String> {
    if known.contains(&name) {
        return Some(name.to_owned());
    }
    report.add(line, message, suggest(name, known));
    closest(name, known).map(str::to_owned)
}

pub(crate) fn read_file(path: &Path, report: &mut Reporter) -> Option<String> {
    // A link in a shared repository can lead to a pipe or to `/dev/zero`, and neither has an end.
    if let Ok(about) = fs::metadata(path) {
        if !about.is_file() {
            report.add_unreadable("This isn't a file.", "Remove it or rename it.");
            return None;
        }
        if about.len() > LARGEST_FILE {
            report.add_unreadable("This file is larger than 1 MB.", "Make it shorter.");
            return None;
        }
    }
    match fs::read_to_string(path) {
        Ok(text) => Some(match text.strip_prefix('\u{feff}') {
            Some(text) => text.to_owned(),
            None => text,
        }),
        Err(error) => {
            match error.kind() {
                ErrorKind::NotFound => report.add_unreadable(
                    "This file doesn't exist.",
                    "Create it, or remove the folder if it isn't needed.",
                ),
                ErrorKind::InvalidData => report.add_unreadable(
                    "This file isn't UTF-8 text.",
                    "Save it with UTF-8 encoding.",
                ),
                _ => report.add_unreadable(
                    format!("This file can't be read: {error}."),
                    "Check that it is a file and that you may read it.",
                ),
            }
            None
        }
    }
}
