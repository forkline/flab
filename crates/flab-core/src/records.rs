//! Shared records: things of the kinds that extensions add. See `docs/decisions/0003`.
//!
//! Each one is a file that only grows, `records/<owner>/<kind>/<id>.jsonl`, and the only truth about
//! it. Every line has all of the record as it was from then on:
//!
//! ```text
//! {"at":"...","type":"record.created","by":{...},"data":{"text":"Traffic doubled"}}
//! {"at":"...","type":"record.changed","by":{...},"data":{"text":"Traffic tripled"}}
//! {"at":"...","type":"record.removed","by":{...}}
//! ```

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use flab_factory::is_added_kind;
use flab_runner::asker::{self, Asker};
use jiff::Timestamp;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::at;
use crate::index::{announce, json, sortable, to_json};
use crate::lines::{self, to_line};
use crate::model::Ref;
use crate::work_file::{Fields, Line};
use crate::{Core, Error, Result, may_change, new_id};

const CREATED: &str = "record.created";
const CHANGED: &str = "record.changed";
const REMOVED: &str = "record.removed";
/// Every change writes the whole record again.
const LARGEST: usize = 256 * 1024;
/// With the ending, a name has to fit into 255 bytes.
const LONGEST_ID: usize = 240;
/// Ids can have slashes and dots, such as `shop/web-7.local`, and must not lead anywhere else.
const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_');

/// Something of a kind that an extension added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedRecord {
    #[serde(rename = "ref")]
    pub reference: Ref,
    /// What the tools put into it. Flab doesn't know what it means.
    pub data: Map<String, Value>,
    /// Goes up with each change. Whoever changes the record says which one they saw.
    pub revision: u64,
    /// Missing only if the start of its file is damaged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<Timestamp>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_by: Option<Asker>,
    /// The last change. Missing if there was none, also below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Timestamp>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub changed_by: Option<Asker>,
    /// What is wrong with its file, so that nobody mistakes the rest for the whole truth.
    pub problems: Vec<String>,
}

/// A record as it was after one change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RecordChange {
    pub revision: u64,
    pub at: Timestamp,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
    /// Missing if it was removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// A kind that there are records of, whether any tool still describes it or not.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KindCount {
    pub kind: String,
    pub count: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewRecord {
    /// For something that already has a name elsewhere. Otherwise Flab makes one.
    pub id: Option<String>,
    pub data: Map<String, Value>,
}

/// All of the new content. What isn't in it is gone afterwards.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeRecord {
    /// The revision that this is based on. If there is a newer one, nothing is done.
    pub revision: u64,
    pub data: Map<String, Value>,
}

/// The lines of a file.
struct History {
    lines: Vec<(u64, Line)>,
    /// The number of lines, also of those that can't be read.
    revision: u64,
    unreadable: u64,
}

impl History {
    fn parse(bytes: &[u8]) -> Self {
        let mut history = Self {
            lines: Vec::new(),
            revision: 0,
            unreadable: 0,
        };
        let lines = bytes.split(|byte| *byte == b'\n');
        for line in lines.filter(|line| !line.trim_ascii().is_empty()) {
            history.revision += 1;
            match serde_json::from_slice::<Line>(line).ok().filter(is_known) {
                Some(line) => history.lines.push((history.revision, line)),
                None => history.unreadable += 1,
            }
        }
        history
    }

    fn is_removed(&self) -> bool {
        self.lines
            .last()
            .is_some_and(|(_, line)| line.kind == REMOVED)
    }

    /// As much as can be read. `None` if it was removed.
    fn record(&self, reference: Ref) -> Option<SharedRecord> {
        if self.is_removed() {
            return None;
        }
        let mut problems = Vec::new();
        match self.unreadable {
            0 if self.revision == 0 => problems.push("its file is empty".to_owned()),
            0 => {}
            1 => problems.push("one line of its file can't be read".to_owned()),
            count => problems.push(format!("{count} lines of its file can't be read")),
        }
        // One that was removed and made again begins there.
        let begin = self
            .lines
            .iter()
            .rposition(|(_, line)| line.kind == CREATED);
        let current = &self.lines[begin.unwrap_or_default()..];
        let created = begin.map(|begin| &self.lines[begin].1);
        let last = current.last().map(|(_, line)| line);
        let changed = last.filter(|line| line.kind == CHANGED);
        Some(SharedRecord {
            reference,
            data: last
                .and_then(|line| line.fields.get("data")?.as_object().cloned())
                .unwrap_or_default(),
            revision: self.revision,
            created: created.map(|line| line.at),
            created_by: created.and_then(|line| line.by.clone()),
            changed: changed.map(|line| line.at),
            changed_by: changed.and_then(|line| line.by.clone()),
            problems,
        })
    }
}

fn is_known(line: &Line) -> bool {
    match line.kind.as_str() {
        CREATED | CHANGED => line.fields.get("data").is_some_and(Value::is_object),
        REMOVED => true,
        _ => false,
    }
}

impl Core {
    pub fn create_record(&self, kind: &str, new: NewRecord, by: &Asker) -> Result<SharedRecord> {
        may_change(by)?;
        let id = match new.id {
            Some(id) => id,
            None => new_id()?,
        };
        let path = self.record_path(kind, &id)?;
        let line = line(CREATED, by, Some(new.data))?;
        self.make_folders(kind)?;
        if !lines::create(&path, &line)? {
            lines::change(&path, |bytes| {
                if History::parse(bytes).is_removed() {
                    return Ok(Some(line));
                }
                let message = format!("there is already a {kind} with the id {id:?}");
                Err(Error::Conflict(message))
            })?;
        }
        self.record(kind, &id)
    }

    pub fn change_record(
        &self,
        kind: &str,
        id: &str,
        new: ChangeRecord,
        by: &Asker,
    ) -> Result<SharedRecord> {
        let line = line(CHANGED, by, Some(new.data))?;
        self.write_record(kind, id, new.revision, by, line)?;
        self.record(kind, id)
    }

    /// Its file stays, with everything it ever said.
    pub fn remove_record(&self, kind: &str, id: &str, revision: u64, by: &Asker) -> Result<()> {
        self.write_record(kind, id, revision, by, line(REMOVED, by, None)?)?;
        drop(self.index()?);
        Ok(())
    }

    /// Adds a line, unless somebody else changed the record after `seen`.
    fn write_record(
        &self,
        kind: &str,
        id: &str,
        seen: u64,
        by: &Asker,
        new: Vec<u8>,
    ) -> Result<()> {
        may_change(by)?;
        // Only a record that is in the index has a file to open.
        self.record(kind, id)?;
        lines::change(&self.record_path(kind, id)?, |bytes| {
            let history = History::parse(bytes);
            if history.is_removed() {
                return Err(missing(kind, id));
            }
            let now = history.revision;
            if seen == now {
                return Ok(Some(new));
            }
            Err(Error::Conflict(if seen > now {
                format!("{kind} {id:?} has no revision {seen}. Read it again")
            } else {
                format!(
                    "someone changed {kind} {id:?} in the meantime, so nothing was done: it is at \
                     revision {now}, and this was based on {seen}. Read it again"
                )
            }))
        })
    }

    pub fn record(&self, kind: &str, id: &str) -> Result<SharedRecord> {
        self.record_path(kind, id)?;
        find(&self.index()?.db, kind, id)?.ok_or_else(|| missing(kind, id))
    }

    /// The newest first.
    pub fn records(&self, kind: &str) -> Result<Vec<SharedRecord>> {
        check_kind(kind)?;
        let index = self.index()?;
        let mut query = index.db.prepare(
            "SELECT json FROM shared_record WHERE kind = ? AND json IS NOT NULL
             ORDER BY created DESC, id",
        )?;
        let records = query.query_map([kind], json)?;
        Ok(records.collect::<rusqlite::Result<_>>()?)
    }

    /// Every kind that there are records of, by name.
    pub fn record_kinds(&self) -> Result<Vec<KindCount>> {
        let index = self.index()?;
        let mut query = index.db.prepare(
            "SELECT kind, count(*) FROM shared_record WHERE json IS NOT NULL
             GROUP BY kind ORDER BY kind",
        )?;
        let kinds = query.query_map([], |row| {
            Ok(KindCount {
                kind: row.get(0)?,
                count: row.get(1)?,
            })
        })?;
        Ok(kinds.collect::<rusqlite::Result<_>>()?)
    }

    /// Every version of a record, the oldest first. Also of one that was removed.
    pub fn record_history(&self, kind: &str, id: &str) -> Result<Vec<RecordChange>> {
        let path = self.record_path(kind, id)?;
        if !path.is_file() {
            return Err(missing(kind, id));
        }
        let history = History::parse(&lines::read(&path)?);
        let changes = history
            .lines
            .into_iter()
            .map(|(revision, mut line)| RecordChange {
                revision,
                at: line.at,
                kind: line.kind,
                by: line.by,
                data: line.fields.remove("data"),
            });
        Ok(changes.collect())
    }

    fn records_dir(&self) -> PathBuf {
        self.data().join("records")
    }

    fn record_path(&self, kind: &str, id: &str) -> Result<PathBuf> {
        check_kind(kind)?;
        let name = utf8_percent_encode(id, ESCAPED).to_string();
        if id.trim().is_empty() || id.contains(char::is_control) || name.len() > LONGEST_ID {
            let message = format!("{id:?} can't be the id of a {kind}: it is empty or too long");
            return Err(Error::Invalid(message));
        }
        Ok(self.records_dir().join(kind).join(format!("{name}.jsonl")))
    }

    /// Makes the folders of a kind, so that the device knows them before the first record.
    fn make_folders(&self, kind: &str) -> Result<()> {
        let folder = self.records_dir().join(kind);
        if folder.is_dir() {
            return Ok(());
        }
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        for folder in folder.ancestors().skip(1).take(2) {
            lines::sync_folder(folder)?;
        }
        Ok(())
    }
}

fn check_kind(kind: &str) -> Result<()> {
    if is_added_kind(kind) {
        Ok(())
    } else {
        let message = format!("{kind:?} isn't a kind that a tool can add, such as acme/migration");
        Err(Error::Invalid(message))
    }
}

fn missing(kind: &str, id: &str) -> Error {
    Error::NotFound(format!("Flab has no record of {kind} {id:?}"))
}

fn line(kind: &str, by: &Asker, data: Option<Map<String, Value>>) -> Result<Vec<u8>> {
    let mut fields = Fields::new();
    if let Some(data) = data {
        fields.insert("data".to_owned(), data.into());
    }
    let line = to_line(&Line::new(kind, by, fields));
    if line.len() > LARGEST {
        let message = format!("a record can have at most {} KB", LARGEST / 1024);
        return Err(Error::Invalid(message));
    }
    Ok(line)
}

fn find(index: &Connection, kind: &str, id: &str) -> Result<Option<SharedRecord>> {
    let query = "SELECT json FROM shared_record WHERE kind = ? AND id = ? AND json IS NOT NULL";
    Ok(index.query_row(query, [kind, id], json).optional()?)
}

/// A record in the folder, or one that was there.
pub struct Changed {
    kind: String,
    id: String,
    /// Missing if the file is gone.
    file: Option<(PathBuf, String)>,
}

/// The records whose file isn't as the index last saw it.
pub fn changed(index: &Connection, dir: &Path) -> Result<Vec<Changed>> {
    let mut query = index.prepare_cached("SELECT kind, id, stamp FROM shared_record")?;
    let seen = query.query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?;
    let mut seen = seen.collect::<rusqlite::Result<HashMap<(String, String), String>>>()?;
    let mut changed = Vec::new();
    for owner in names_in(dir)? {
        for thing in names_in(&dir.join(&owner))? {
            let kind = format!("{owner}/{thing}");
            if !is_added_kind(&kind) {
                continue;
            }
            let folder = dir.join(&kind);
            for name in names_in(&folder)? {
                let Some(id) = id_of(&name) else {
                    continue;
                };
                let path = folder.join(&name);
                let Some(stamp) = lines::stamp(&path) else {
                    continue;
                };
                let key = (kind.clone(), id);
                if seen.remove(&key).as_ref() != Some(&stamp) {
                    changed.push(Changed {
                        kind: key.0,
                        id: key.1,
                        file: Some((path, stamp)),
                    });
                }
            }
        }
    }
    let gone = seen.into_keys();
    changed.extend(gone.map(|(kind, id)| Changed {
        kind,
        id,
        file: None,
    }));
    Ok(changed)
}

/// Anything that isn't a folder has nothing in it.
fn names_in(dir: &Path) -> Result<Vec<String>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(dir).map_err(at(dir))?;
    let names = entries.map(|entry| Ok(entry.map_err(at(dir))?.file_name().into_string().ok()));
    names.filter_map(Result::transpose).collect()
}

/// The id of the record whose file has this name. Anything else in the folder isn't Flab's.
fn id_of(name: &str) -> Option<String> {
    let name = name.strip_suffix(".jsonl")?;
    let id = percent_decode_str(name).decode_utf8().ok()?.into_owned();
    // Otherwise two files could be the same record.
    let same = utf8_percent_encode(&id, ESCAPED).to_string() == name;
    (same && !id.is_empty()).then_some(id)
}

/// Makes the index say about a record what its file says.
pub fn update(index: &Connection, changed: &Changed) -> Result<()> {
    let Changed { kind, id, file } = changed;
    let reference = Ref::local(kind, id.clone());
    let before = find(index, kind, id)?;
    let Some((path, stamp)) = file else {
        let delete = "DELETE FROM shared_record WHERE kind = ? AND id = ?";
        index.execute(delete, [kind, id])?;
        return match before {
            Some(_) => announce(index, REMOVED, &reference),
            None => Ok(()),
        };
    };
    let now = match lines::read(path) {
        Ok(bytes) => History::parse(&bytes).record(reference.clone()),
        Err(error) => {
            let mut record = History::parse(b"").record(reference.clone());
            if let Some(record) = &mut record {
                record.problems = vec![error.to_string()];
            }
            record
        }
    };
    let created = now.as_ref().and_then(|record| record.created);
    index.execute(
        "INSERT OR REPLACE INTO shared_record (kind, id, created, stamp, json)
         VALUES (?, ?, ?, ?, ?)",
        params![
            kind,
            id,
            created.map(sortable),
            stamp,
            now.as_ref().map(to_json)
        ],
    )?;
    match (before, now) {
        (None, Some(_)) => announce(index, CREATED, &reference),
        (Some(_), None) => announce(index, REMOVED, &reference),
        (Some(before), Some(now)) if before != now => announce(index, CHANGED, &reference),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::OpenOptions;
    use std::io::Write;

    use flab_runner::asker::{Through, Turn, Who, Worker};
    use serde_json::json;

    use super::*;

    const NOTE: &str = "acme/note";

    fn core() -> (tempfile::TempDir, Core) {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        (dir, core)
    }

    fn data(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    fn new(id: Option<&str>, value: Value) -> NewRecord {
        NewRecord {
            id: id.map(str::to_owned),
            data: data(value),
        }
    }

    fn change(revision: u64, value: Value) -> ChangeRecord {
        ChangeRecord {
            revision,
            data: data(value),
        }
    }

    fn tool(name: &str) -> Asker {
        Asker::page(Some(name.to_owned()))
    }

    #[test]
    fn a_write_on_an_old_revision_is_refused_and_says_so() {
        let (_dir, core) = core();
        let (ann, bob) = (tool("local/ann"), tool("local/bob"));
        let made = core
            .create_record(NOTE, new(None, json!({"text": "One"})), &ann)
            .unwrap();
        let id = made.reference.id.clone();
        assert_eq!(
            (made.revision, &made.created_by, &made.changed_by),
            (1, &Some(ann.clone()), &None)
        );

        let second = core
            .change_record(NOTE, &id, change(1, json!({"text": "Two"})), &bob)
            .unwrap();
        assert_eq!(
            (second.revision, &second.changed_by),
            (2, &Some(bob.clone()))
        );
        assert_eq!(second.created_by, Some(ann.clone()));

        for old in [
            core.change_record(NOTE, &id, change(1, json!({"other": 1})), &ann)
                .map(drop),
            core.remove_record(NOTE, &id, 1, &ann),
            core.change_record(NOTE, &id, change(3, json!({})), &ann)
                .map(drop),
        ] {
            assert!(matches!(old, Err(Error::Conflict(_))), "{old:?}");
        }
        assert_eq!(core.record(NOTE, &id).unwrap(), second);
        let history = core.record_history(NOTE, &id).unwrap();
        let said = history
            .iter()
            .map(|change| (change.revision, change.data.clone()));
        assert_eq!(
            said.collect::<Vec<_>>(),
            [
                (1, Some(json!({"text": "One"}))),
                (2, Some(json!({"text": "Two"})))
            ]
        );
    }

    #[test]
    fn many_at_once_lose_nothing() {
        let (_dir, core) = core();
        let made = core
            .create_record(NOTE, new(Some("n"), json!({"n": 0})), &tool("a"))
            .unwrap();
        assert_eq!(made.revision, 1);
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..10 {
                        loop {
                            let now = core.record(NOTE, "n").unwrap();
                            let next = now.data["n"].as_u64().unwrap() + 1;
                            let next = change(now.revision, json!({"n": next}));
                            match core.change_record(NOTE, "n", next, &tool("a")) {
                                Ok(_) => break,
                                Err(Error::Conflict(_)) => {}
                                Err(error) => panic!("{error}"),
                            }
                        }
                    }
                });
            }
        });
        let last = core.record(NOTE, "n").unwrap();
        assert_eq!((last.data["n"].as_u64(), last.revision), (Some(40), 41));
    }

    #[test]
    fn what_was_removed_stays_in_its_file_and_can_be_made_again() {
        let (dir, core) = core();
        let by = tool("local/ann");
        core.create_record(NOTE, new(Some("x"), json!({"text": "One"})), &by)
            .unwrap();
        let again = core.create_record(NOTE, new(Some("x"), json!({})), &by);
        assert!(matches!(again, Err(Error::Conflict(_))));
        core.remove_record(NOTE, "x", 1, &by).unwrap();
        assert!(matches!(core.record(NOTE, "x"), Err(Error::NotFound(_))));
        assert!(core.records(NOTE).unwrap().is_empty());
        assert!(core.record_kinds().unwrap().is_empty());
        assert_eq!(core.record_history(NOTE, "x").unwrap().len(), 2);
        let gone = core.change_record(NOTE, "x", change(2, json!({})), &by);
        assert!(matches!(gone, Err(Error::NotFound(_))));

        let back = core
            .create_record(NOTE, new(Some("x"), json!({"text": "Two"})), &by)
            .unwrap();
        // It never goes back, so an old view of it can't win.
        assert_eq!(back.revision, 3);
        let file = fs::read_to_string(dir.path().join("flab/records/acme/note/x.jsonl")).unwrap();
        assert_eq!(file.lines().count(), 3);
        assert!(file.contains("One"));
    }

    #[test]
    fn the_files_are_the_truth() {
        let (dir, core) = core();
        let by = tool("local/ann");
        // A name of its own, digits that a careless reader rounds, and fields in their order.
        let exact = json!({"z": 0.30000000000000004, "a": 1.7976931348623157e308, "m": -0.0, "big": 9007199254740993_u64});
        core.create_record(NOTE, new(Some("shop/web-7.é"), exact.clone()), &by)
            .unwrap();
        core.create_record("k8s/pod", new(Some("shop/web-7.é"), json!({})), &by)
            .unwrap();
        let before = core.records(NOTE).unwrap();
        assert_eq!(
            serde_json::to_string(&before[0].data).unwrap(),
            exact.to_string()
        );
        let start = core.changes(None).unwrap().cursor;

        // Without the database, everything comes back from the files.
        let data_dir = dir.path().join("flab");
        drop(core);
        for name in ["flab.db", "flab.db-wal", "flab.db-shm"] {
            let _ = fs::remove_file(data_dir.join(name));
        }
        let core = Core::open(&data_dir, vec!["unused".into()]).unwrap();
        assert_eq!(core.records(NOTE).unwrap(), before);
        let kinds = core.record_kinds().unwrap();
        assert_eq!(
            kinds
                .iter()
                .map(|kind| (kind.kind.as_str(), kind.count))
                .collect::<Vec<_>>(),
            [(NOTE, 1), ("k8s/pod", 1)]
        );
        assert!(core.changes(Some(&start)).unwrap().reset);

        // Someone else writes, and then removes a file.
        let cursor = core.changes(None).unwrap().cursor;
        let file = data_dir.join("records/k8s/pod/shop%2Fweb-7%2E%C3%A9.jsonl");
        let mut open = OpenOptions::new().append(true).open(&file).unwrap();
        open.write_all(b"half a line").unwrap();
        let damaged = core.record("k8s/pod", "shop/web-7.é").unwrap();
        assert_eq!((damaged.revision, damaged.problems.len()), (2, 1));
        // The next change starts on a line of its own.
        let repaired = core
            .change_record(
                "k8s/pod",
                "shop/web-7.é",
                change(2, json!({"ok": true})),
                &by,
            )
            .unwrap();
        assert_eq!(
            (repaired.revision, repaired.data["ok"].as_bool()),
            (3, Some(true))
        );
        fs::remove_file(&file).unwrap();
        assert!(core.records("k8s/pod").unwrap().is_empty());
        let changes = core.changes(Some(&cursor)).unwrap().changes;
        let said: Vec<_> = changes
            .iter()
            .map(|change| (change.kind.as_str(), change.reference.kind.as_str()))
            .collect();
        assert_eq!(
            said,
            [
                (CHANGED, "k8s/pod"),
                (CHANGED, "k8s/pod"),
                (REMOVED, "k8s/pod")
            ]
        );
        // What isn't Flab's is left alone.
        for name in [
            "records/readme.md",
            "records/acme/note/a b.jsonl",
            "records/acme/note/%2e.jsonl",
        ] {
            fs::write(data_dir.join(name), "x").unwrap();
        }
        assert_eq!(core.records(NOTE).unwrap(), before);
    }

    #[test]
    fn names_never_lead_out_and_flab_keeps_its_own() {
        let (dir, core) = core();
        let by = tool("local/ann");
        for kind in [
            "flab/run", "FLAB/x", "note", "../x", "a/../b", "a/b/c", "", "a/", "a b/c",
        ] {
            let result = core.create_record(kind, new(None, json!({})), &by);
            assert!(
                matches!(result, Err(Error::Invalid(_))),
                "{kind}: {result:?}"
            );
        }
        for id in ["../../token", "..", ".", "/etc/passwd", "%2e%2e"] {
            core.create_record(NOTE, new(Some(id), json!({"id": id})), &by)
                .unwrap();
            assert_eq!(core.record(NOTE, id).unwrap().data["id"], id);
        }
        assert_eq!(
            fs::read_dir(dir.path().join("flab/records/acme/note"))
                .unwrap()
                .count(),
            5
        );
        for id in ["", " ", "a\nb", &"/".repeat(100)] {
            let result = core.create_record(NOTE, new(Some(id), json!({})), &by);
            assert!(matches!(result, Err(Error::Invalid(_))), "{id:?}");
        }
        let large = json!({"text": "x".repeat(LARGEST)});
        assert!(matches!(
            core.create_record(NOTE, new(None, large), &by),
            Err(Error::Invalid(_))
        ));
    }

    #[test]
    fn an_agent_writes_nothing() {
        let (_dir, core) = core();
        core.create_record(NOTE, new(Some("x"), json!({})), &tool("a"))
            .unwrap();
        let agent = Asker {
            who: Who::Agent(Worker::Turn(Turn {
                run: "r".into(),
                stage: "s".into(),
                visit: 1,
                attempt: 1,
            })),
            through: Some(Through::Mcp),
        };
        for result in [
            core.create_record(NOTE, new(None, json!({})), &agent)
                .map(drop),
            core.change_record(NOTE, "x", change(1, json!({})), &agent)
                .map(drop),
            core.remove_record(NOTE, "x", 1, &agent),
        ] {
            assert!(matches!(result, Err(Error::NotAllowed(_))), "{result:?}");
        }
    }
}
