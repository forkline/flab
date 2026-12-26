//! The file of a work item, which is the only truth about it. See `docs/decisions/0032`.
//!
//! `work/<id>.jsonl` has one line for each change, and Flab only adds lines. The first one creates the
//! item. Each line has the new value of every field that changed, and `null` for one that was removed:
//!
//! ```text
//! {"at":"...","type":"work.created","by":{...},"text":"Fix the rounding"}
//! {"at":"...","type":"work.changed","by":{...},"next_step":"Ask Kim","look_again":"2026-12-24"}
//! ```
//!
//! What this version of Flab can't read stays in the file, whoever wrote it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use flab_runner::asker::{self, Asker};
use flab_runner::run;
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::lines::{self, to_line};
use crate::model::{Edit, Ref, Work, WorkChange, WorkState};
use crate::{Error, Result};

pub const CREATED: &str = "work.created";
pub const CHANGED: &str = "work.changed";
/// Every field that a line can have.
const FIELDS: [&str; 10] = [
    "text",
    "product",
    "next_step",
    "waiting_for",
    "look_again",
    "source",
    "state",
    "part_of",
    "links",
    "product_notes",
];

/// The new values of some fields.
pub type Fields = Map<String, Value>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub at: Timestamp,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    #[serde(flatten)]
    pub fields: Fields,
}

impl Line {
    pub fn new(kind: &str, by: &Asker, fields: Fields) -> Self {
        Self {
            at: Timestamp::now(),
            kind: kind.to_owned(),
            by: Some(by.clone()),
            fields,
        }
    }
}

/// The lines of a file, and what they add up to.
#[derive(Default)]
pub struct Record {
    /// Those that can be read, with their number. The first one is 1.
    lines: Vec<(u64, Line)>,
    /// The number of lines, also of those that can't be read.
    pub revision: u64,
    /// The number of the last line that can't be read.
    unreadable: Option<u64>,
    unreadable_count: u64,
    /// Now, without fields that were removed.
    values: Fields,
    /// The last line that said something about a field.
    touched: HashMap<String, u64>,
}

impl Record {
    fn parse(bytes: &[u8]) -> Self {
        let mut record = Self::default();
        let lines = bytes.split(|byte| *byte == b'\n');
        for line in lines.filter(|line| !line.trim_ascii().is_empty()) {
            record.revision += 1;
            match serde_json::from_slice::<Line>(line) {
                Ok(line) => record.add(line),
                Err(_) => {
                    record.unreadable = Some(record.revision);
                    record.unreadable_count += 1;
                }
            }
        }
        record
    }

    fn add(&mut self, line: Line) {
        if is_known(&line) {
            for (name, value) in &line.fields {
                self.touched.insert(name.clone(), self.revision);
                if value.is_null() {
                    self.values.remove(name);
                } else {
                    self.values.insert(name.clone(), value.clone());
                }
            }
        }
        self.lines.push((self.revision, line));
    }

    /// The value now, or `null`.
    pub fn value(&self, field: &str) -> &Value {
        self.values.get(field).unwrap_or(&Value::Null)
    }

    /// Whether someone may have changed this field after a revision.
    pub fn changed_after(&self, field: &str, revision: u64) -> bool {
        let line = self.touched.get(field).copied().max(self.unreadable);
        line.is_some_and(|line| line > revision)
    }

    /// As much as can be read. The rest is listed as problems.
    pub fn work(&self, id: &str) -> Work {
        let mut problems = Vec::new();
        if self.revision == 0 {
            problems.push("its file is empty".to_owned());
        }
        match self.unreadable_count {
            0 => {}
            1 => problems.push("one line of its file can't be read".to_owned()),
            count => problems.push(format!("{count} lines of its file can't be read")),
        }
        let is_newer = |line: &Line| {
            !is_known(line)
                || line
                    .fields
                    .keys()
                    .any(|name| !FIELDS.contains(&name.as_str()))
        };
        if self.lines.iter().any(|(_, line)| is_newer(line)) {
            problems
                .push("a newer Flab wrote something in its file that this one doesn't know".into());
        }

        let text: Option<String> = self.read("text", &mut problems);
        let title = text.as_deref().map(run::title);
        let created = self.lines.first();
        let created = created.filter(|(_, line)| line.kind == CREATED);
        let created = created.map(|(_, line)| line);
        let changes = self.lines.iter().map(|(_, line)| line);
        let changed = changes.rev().find(|line| line.kind == CHANGED);
        Work {
            repository: Vec::new(),
            reference: Ref::work(id),
            title: title
                .filter(|title| !title.is_empty())
                .unwrap_or("Unreadable work item")
                .to_owned(),
            text: text.unwrap_or_default(),
            product: self.read("product", &mut problems),
            created: created.map(|line| line.at),
            created_by: created.and_then(|line| line.by.clone()),
            source: self.read("source", &mut problems),
            // One that can't be read must not disappear among the closed ones.
            state: self.read("state", &mut problems).unwrap_or(WorkState::Open),
            next_step: self.read("next_step", &mut problems),
            waiting_for: self.read("waiting_for", &mut problems),
            look_again: self.read("look_again", &mut problems),
            part_of: self.part_of(&mut problems),
            links: self.read("links", &mut problems).unwrap_or_default(),
            product_notes: self
                .read("product_notes", &mut problems)
                .unwrap_or_default(),
            below: None,
            notes: None,
            changed: changed.map(|line| line.at),
            changed_by: changed.and_then(|line| line.by.clone()),
            revision: self.revision,
            closing_suggested_by: None,
            problems,
        }
    }

    /// The item that the file names as the one above, if that can be one. Whether it is, only all
    /// files together say: see [`crate::work::settle`].
    fn part_of(&self, problems: &mut Vec<String>) -> Option<String> {
        let id: String = self.read("part_of", problems)?;
        if !is_id(&id) {
            problems.push("`part_of` isn't the id of a work item".to_owned());
            return None;
        }
        Some(id)
    }

    fn read<T: DeserializeOwned>(&self, field: &str, problems: &mut Vec<String>) -> Option<T> {
        let value = self.values.get(field)?;
        let read = serde_json::from_value(value.clone());
        read.map_err(|error| problems.push(format!("`{field}` can't be read: {error}")))
            .ok()
    }

    /// Each change with the values before it, the oldest first.
    pub fn history(&self) -> Vec<WorkChange> {
        // An item is open unless its file says otherwise.
        let mut before = Fields::from_iter([("state".to_owned(), "open".into())]);
        let known = self.lines.iter().filter(|(_, line)| is_known(line));
        let changes = known.map(|(revision, line)| {
            let edits = line.fields.iter().map(|(name, value)| {
                let after = Some(value.clone()).filter(|value| !value.is_null());
                let edit = Edit {
                    before: before.remove(name),
                    after: after.clone(),
                };
                before.extend(after.map(|after| (name.clone(), after)));
                (name.clone(), edit)
            });
            WorkChange {
                revision: *revision,
                at: line.at,
                kind: line.kind.clone(),
                fields: edits.collect(),
                by: line.by.clone(),
            }
        });
        changes.collect()
    }
}

fn is_known(line: &Line) -> bool {
    line.kind == CREATED || line.kind == CHANGED
}

/// The id of a work item whose file has this name. Anything else in the folder isn't Flab's.
pub fn id_of(name: &str) -> Option<&str> {
    name.strip_suffix(".jsonl").filter(|id| is_id(id))
}

/// Ids can come from files that an engine can write to, so they are checked before they are a path.
pub fn is_id(id: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    (1..=64).contains(&id.len()) && id.bytes().all(allowed)
}

fn path(dir: &Path, id: &str) -> Result<PathBuf> {
    if is_id(id) {
        Ok(dir.join(format!("{id}.jsonl")))
    } else {
        Err(Error::NotFound(format!("there is no work item {id:?}")))
    }
}

/// Goes up when Flab reads more from these files than the version before did. Then the index of that
/// version isn't trusted, and each item is read again, also after going back and forth.
const READS: u32 = 2;

/// Differs whenever the file may have changed, or was read by a Flab that reads other fields. Missing
/// if there is no file.
pub fn stamp(dir: &Path, id: &str) -> Option<String> {
    let stamp = lines::stamp(&path(dir, id).ok()?)?;
    Some(format!("{stamp} {READS}"))
}

/// Reads what is there, without waiting for others.
pub fn read(dir: &Path, id: &str) -> Result<Record> {
    Ok(Record::parse(&lines::read(&path(dir, id)?)?))
}

/// Makes the file of a new item. Returns whether it did: a file that is there already stays as it is.
pub fn create(dir: &Path, id: &str, content: &[u8]) -> Result<bool> {
    lines::create(&path(dir, id)?, content)
}

/// The same for one of many. The device may not know the name until [`lines::sync_folder`].
pub fn create_unlisted(dir: &Path, id: &str, content: &[u8]) -> Result<bool> {
    lines::create_unlisted(&path(dir, id)?, content)
}

/// Adds the line that `decide` makes from what is there now.
pub fn change(
    dir: &Path,
    id: &str,
    decide: impl FnOnce(&Record) -> Result<Option<Line>>,
) -> Result<()> {
    lines::change(&path(dir, id)?, |bytes| {
        Ok(decide(&Record::parse(bytes))?.map(|line| to_line(&line)))
    })
}

/// The same, while the file of another item is kept locked, and `decide` gets what that one says
/// too. The two are always locked in the order of their ids, whichever is changed.
pub fn change_with(
    dir: &Path,
    id: &str,
    other: &str,
    decide: impl FnOnce(&Record, &Record) -> Result<Option<Line>>,
) -> Result<()> {
    lines::change_with(
        &path(dir, id)?,
        &path(dir, other)?,
        other < id,
        |bytes, others| {
            let line = decide(&Record::parse(bytes), &Record::parse(others))?;
            Ok(line.map(|line| to_line(&line)))
        },
    )
}

/// Keeps the file of an item locked while `work` runs, so that nothing about it changes meanwhile.
pub fn locked<T>(dir: &Path, id: &str, work: impl FnOnce(&Record) -> Result<T>) -> Result<T> {
    lines::locked(&path(dir, id)?, |bytes| work(&Record::parse(bytes)))
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::time::Duration;

    use super::*;
    use crate::model::Waiting;

    const FIRST: &str =
        r#"{"at":"2026-01-01T00:00:00Z","type":"work.created","text":"Fix it","product":"shop"}"#;

    fn work(text: &str) -> Work {
        Record::parse(text.as_bytes()).work("a")
    }

    #[test]
    fn what_can_be_read_is_shown_and_the_rest_is_a_problem() {
        let fine = work(&format!("{FIRST}\n"));
        assert_eq!((fine.title.as_str(), fine.revision), ("Fix it", 1));
        assert_eq!(fine.problems, [""; 0]);
        // Edited by hand, without the last end of line.
        assert_eq!(work(FIRST), fine);

        let next = r#"{"at":"2026-01-02T00:00:00Z","type":"work.changed","next_step":"Ask"}"#;
        for (text, title, next_step, problem) in [
            ("", "Unreadable work item", None, "is empty"),
            ("\n \n", "Unreadable work item", None, "is empty"),
            ("nonsense", "Unreadable work item", None, "one line"),
            ("\0\0\0\0", "Unreadable work item", None, "one line"),
            (&FIRST[..40], "Unreadable work item", None, "one line"),
            (
                &format!("x\ny\n{next}\n"),
                "Unreadable work item",
                Some("Ask"),
                "2 lines",
            ),
            (
                &format!("{FIRST}\n{}", &next[..50]),
                "Fix it",
                None,
                "one line",
            ),
            (
                &format!("{FIRST}\n{}\n{next}\n", &next[..50]),
                "Fix it",
                Some("Ask"),
                "one line",
            ),
        ] {
            let work = work(text);
            assert_eq!(
                (work.title.as_str(), work.next_step.as_deref()),
                (title, next_step),
                "{text}"
            );
            assert_eq!(work.state, WorkState::Open);
            assert_eq!(work.problems.len(), 1, "{:?}", work.problems);
            assert!(work.problems[0].contains(problem), "{:?}", work.problems);
        }
    }

    #[test]
    fn what_a_newer_flab_wrote_is_kept_and_mentioned() {
        let dir = tempfile::tempdir().unwrap();
        let newer = [
            FIRST,
            r#"{"at":"2026-01-02T00:00:00Z","type":"work.changed","priority":3,"next_step":"Ask"}"#,
            r#"{"at":"2026-01-03T00:00:00Z","type":"work.linked","note":"rounding","text":"No"}"#,
            r#"{"at":"2026-01-04T00:00:00Z","type":"work.changed","by":{"who":"robot"},"waiting_for":{"type":"weather","text":"Sun"}}"#,
            "",
        ]
        .join("\n");
        create(dir.path(), "a", newer.as_bytes()).unwrap();
        let shown = read(dir.path(), "a").unwrap().work("a");
        assert_eq!(shown.text, "Fix it");
        assert_eq!(shown.next_step.as_deref(), Some("Ask"));
        assert_eq!((&shown.waiting_for, &shown.changed_by), (&None, &None));
        assert_eq!(shown.changed.unwrap().to_string(), "2026-01-04T00:00:00Z");
        assert_eq!(shown.problems.len(), 2, "{:?}", shown.problems);
        assert!(shown.problems[0].contains("a newer Flab"));
        assert!(shown.problems[1].contains("waiting_for"));

        let waits = Waiting::Text {
            text: "Rain".into(),
        };
        let waits = serde_json::to_value(&waits).unwrap();
        let fields = Fields::from_iter([("waiting_for".to_owned(), waits)]);
        let line = Line::new(CHANGED, &Asker::command(), fields);
        change(dir.path(), "a", |_| Ok(Some(line))).unwrap();
        // Nothing of the newer one is lost.
        let text = fs::read_to_string(dir.path().join("a.jsonl")).unwrap();
        assert!(text.starts_with(&newer), "{text}");
        let shown = read(dir.path(), "a").unwrap().work("a");
        assert!(shown.waiting_for.is_some());
        assert_eq!(shown.problems.len(), 1);
    }

    #[test]
    fn an_incomplete_line_never_swallows_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let half = format!("{FIRST}\n{{\"at\":\"2026-01-0");
        create(dir.path(), "a", half.as_bytes()).unwrap();
        let fields = Fields::from_iter([("next_step".to_owned(), "Ask".into())]);
        let line = Line::new(CHANGED, &Asker::command(), fields);
        change(dir.path(), "a", |record| {
            assert_eq!(record.revision, 2);
            // Nobody knows what the damaged line was about.
            assert!(record.changed_after("next_step", 1));
            assert!(!record.changed_after("next_step", 2));
            Ok(Some(line))
        })
        .unwrap();
        let shown = read(dir.path(), "a").unwrap().work("a");
        assert_eq!(
            (shown.revision, shown.next_step.as_deref()),
            (3, Some("Ask"))
        );
        let text = fs::read_to_string(dir.path().join("a.jsonl")).unwrap();
        assert!(text.starts_with(&half), "{text}");
    }

    #[test]
    fn a_reader_waits_for_the_end_of_a_line() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jsonl");
        create(dir.path(), "a", FIRST.as_bytes()).unwrap();
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.lock().unwrap();
        let next = r#"{"at":"2026-01-02T00:00:00Z","type":"work.changed","next_step":"Ask"}"#;
        file.write_all(format!("\n{}", &next[..50]).as_bytes())
            .unwrap();
        let work = std::thread::scope(|scope| {
            let reader = scope.spawn(|| read(dir.path(), "a").unwrap().work("a"));
            std::thread::sleep(Duration::from_millis(20));
            file.write_all(&next.as_bytes()[50..]).unwrap();
            file.unlock().unwrap();
            reader.join().unwrap()
        });
        assert_eq!(work.next_step.as_deref(), Some("Ask"));
        assert_eq!(work.problems, [""; 0]);
    }

    #[test]
    fn only_names_of_flab_are_work_items() {
        for name in ["a.jsonl", "4f1c-2_B.jsonl"] {
            assert!(id_of(name).is_some(), "{name}");
        }
        let long = format!("{}.jsonl", "a".repeat(65));
        for name in [
            "",
            ".jsonl",
            ".new-a1",
            "a.json",
            "a.jsonl~",
            "a (copy).jsonl",
            "../a.jsonl",
            &long,
        ] {
            assert_eq!(id_of(name), None, "{name}");
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(create(dir.path(), "../a", b"").is_err());
        assert!(create(dir.path(), "a", b"one").unwrap());
        assert!(!create(dir.path(), "a", b"two").unwrap());
        assert_eq!(fs::read(dir.path().join("a.jsonl")).unwrap(), b"one");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
