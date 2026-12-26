//! What tools told each other, what was asked with their actions, and what a person changed through a
//! connection. See `docs/decisions/0003` and `0084`.
//!
//! `journal/<year>-<month>.jsonl` only grows. An action has a line before anything is done and one
//! with the result, so one without a second line is one whose result nobody knows:
//!
//! ```text
//! {"at":"...","type":"event","id":"k3v9","by":{...},"event":"acme/run.checked","about":{...},"data":{...}}
//! {"at":"...","type":"action.asked","id":"p2x7","by":{...},"action":"acme/note.send","on":{...},"values":{...}}
//! {"at":"...","type":"action.ended","id":"p2x7","result":"done"}
//! {"at":"...","type":"change.asked","id":"m4d1","by":{...},"key":"...","change":"reply","on":{...},"text":"..."}
//! {"at":"...","type":"change.ended","id":"m4d1","result":"unknown","reason":"..."}
//! {"at":"...","type":"change.confirmed","id":"m4d1","task":"...","listed_at":"..."}
//! ```
//!
//! Each time that Flab sends a change is one of these pairs. Those of one press have the same `key`.

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use flab_factory::{Change, is_event_name};
use flab_runner::asker::{self, Asker};
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::at;
use crate::index::{announce, json, to_json};
use crate::lines::{self, to_line};
use crate::model::Ref;
use crate::{Core, Error, Result, may_change, new_id};

/// How much a tool can say in one event. What is larger belongs in a record.
const LARGEST: usize = 16 * 1024;
/// Words of a person, and the agents that they saw, fit in any case.
const LARGEST_CHANGE: usize = 512 * 1024;
const MOST: usize = 1000;

/// Something that a tool told the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Published {
    pub id: String,
    pub at: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    /// Such as `acme/run.checked`.
    pub event: String,
    pub about: Ref,
    pub data: Map<String, Value>,
}

/// An action that was asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub id: String,
    pub at: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    /// Such as `acme/note.send`.
    pub action: String,
    /// As it was called then. The tool that brought it can be gone.
    pub title: String,
    /// The tool that brought it.
    pub from: String,
    pub on: Ref,
    /// What the asker added.
    pub values: Map<String, Value>,
    /// Missing until it ended, and for good if Flab was stopped before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    pub at: Timestamp,
    pub result: ActionResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionResult {
    Done,
    /// Nothing was done.
    Refused,
    /// It was tried and didn't work.
    Failed,
    /// It may or may not have happened.
    Unknown,
}

/// What a person changes with one press, as they saw and wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Press {
    /// Stands for the press. The service gets it where it can tell with it that something came twice.
    pub key: String,
    pub change: Change,
    /// The agent, in the connection that this goes through.
    pub on: Ref,
    /// Where it goes, such as `https://api.example`.
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// What that question said on the page. Another one can come under the same id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Vec<String>>,
}

/// One time that Flab sends it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sending {
    pub id: String,
    pub at: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    /// What the connection was called then.
    pub title: String,
    #[serde(flatten)]
    pub press: Press,
    /// Missing until it ended, and for good if Flab was stopped before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Sent>,
    /// Found later: it did arrive, although its end wasn't clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Confirmed>,
}

/// What showed that a press of unclear end arrived, and when Flab saw it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Confirmed {
    /// By Flab's clock.
    pub at: Timestamp,
    /// The work of the message that the service lists, which only this press can have made.
    pub task: String,
    /// When that message was written, by the clock of the service.
    pub listed_at: Timestamp,
}

/// How it ended, as Flab knows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sent {
    pub at: Timestamp,
    pub result: ActionResult,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Whether the agent got the text `now`, or gets it with its `next` turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// What the service calls the work that this started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    /// Those that were cancelled with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum Line {
    #[serde(rename = "event")]
    Event(Published),
    #[serde(rename = "action.asked")]
    Asked(Asked),
    /// A conversation was deleted. Never its title or a word of it.
    #[serde(rename = "conversation.deleted")]
    Deleted {
        at: Timestamp,
        id: String,
        #[serde(
            default,
            deserialize_with = "asker::if_known",
            skip_serializing_if = "Option::is_none"
        )]
        by: Option<Asker>,
        /// The engine still has its session.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        engine_kept: bool,
        /// Nobody knows whether it has.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        engine_unknown: bool,
    },
    #[serde(rename = "action.ended")]
    Ended {
        id: String,
        #[serde(flatten)]
        ended: Ended,
    },
    #[serde(rename = "change.asked")]
    Sending(Box<Sending>),
    #[serde(rename = "change.ended")]
    Sent {
        id: String,
        #[serde(flatten)]
        sent: Sent,
    },
    #[serde(rename = "change.confirmed")]
    Confirmed {
        id: String,
        #[serde(flatten)]
        confirmed: Confirmed,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewEvent {
    pub event: String,
    pub about: Ref,
    #[serde(default)]
    pub data: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct EventFilter {
    /// The id of an event: only later ones, the oldest first. Without it, the last ones.
    pub after: Option<String>,
    pub name: Option<String>,
    pub limit: Option<usize>,
}

/// Some events in their order, and the one to go on from.
#[derive(Debug, Serialize)]
pub struct Events {
    pub events: Vec<Published>,
    pub last: Option<String>,
}

impl Core {
    /// Tells every tool that wants to hear it. Nobody has to.
    pub fn publish(&self, new: NewEvent, by: &Asker) -> Result<Published> {
        may_change(by)?;
        if !is_event_name(&new.event) {
            let message = format!(
                "{:?} can't be the name of an event, such as acme/migration.finished",
                new.event
            );
            return Err(Error::Invalid(message));
        }
        check_ref(&new.about)?;
        let published = Published {
            id: new_id()?,
            at: Timestamp::now(),
            by: Some(by.clone()),
            event: new.event,
            about: new.about,
            data: new.data,
        };
        self.log(&Line::Event(published.clone()))?;
        Ok(published)
    }

    pub fn published(&self, filter: &EventFilter) -> Result<Events> {
        let limit = filter.limit.unwrap_or(100).clamp(1, MOST);
        let index = self.index()?;
        let query = "SELECT id FROM event ORDER BY seq DESC LIMIT 1";
        let last = index.db.query_row(query, [], |row| row.get(0)).optional()?;
        let mut events: Vec<Published> = match &filter.after {
            Some(after) => {
                let mut query = index.db.prepare(
                    "SELECT json FROM event
                     WHERE seq > (SELECT seq FROM event WHERE id = ?1) AND (?2 IS NULL OR name = ?2)
                     ORDER BY seq LIMIT ?3",
                )?;
                let events = query.query_map(params![after, filter.name, limit], json)?;
                events.collect::<rusqlite::Result<_>>()?
            }
            None => {
                let mut query = index.db.prepare(
                    "SELECT json FROM event WHERE ?1 IS NULL OR name = ?1
                     ORDER BY seq DESC LIMIT ?2",
                )?;
                let events = query.query_map(params![filter.name, limit], json)?;
                events.collect::<rusqlite::Result<_>>()?
            }
        };
        if filter.after.is_none() {
            events.reverse();
            return Ok(Events { events, last });
        }
        let is_all = events.len() < limit;
        let end = events.last().map(|event| event.id.clone());
        let last = if is_all { last } else { end };
        Ok(Events { events, last })
    }

    /// What was asked about one thing, or about everything. The newest first.
    pub fn asked(&self, on: Option<(&str, &str)>) -> Result<Vec<Asked>> {
        let (kind, id) = on.unzip();
        let index = self.index()?;
        let mut query = index.db.prepare(
            "SELECT json FROM action WHERE (?1 IS NULL OR kind = ?1) AND (?2 IS NULL OR target = ?2)
             ORDER BY seq DESC LIMIT ?3",
        )?;
        let asked = query.query_map(params![kind, id, MOST], json)?;
        Ok(asked.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn log_asked(&self, asked: Asked) -> Result<()> {
        self.log(&Line::Asked(asked))
    }

    pub(crate) fn log_ended(&self, id: &str, ended: Ended) -> Result<()> {
        let id = id.to_owned();
        self.log(&Line::Ended { id, ended })
    }

    /// Each time that this key was sent, or that anything was sent to this agent, the oldest first.
    pub(crate) fn sendings(
        &self,
        connection: &str,
        key: Option<&str>,
        on: Option<&str>,
    ) -> Result<Vec<Sending>> {
        let index = self.index()?;
        let mut query = index.db.prepare(
            "SELECT json FROM sending
             WHERE connection = ?1 AND (?2 IS NULL OR key = ?2) AND (?3 IS NULL OR target = ?3)
             ORDER BY seq DESC LIMIT ?4",
        )?;
        let sendings = query.query_map(params![connection, key, on, MOST], json)?;
        let mut sendings = sendings.collect::<rusqlite::Result<Vec<_>>>()?;
        sendings.reverse();
        Ok(sendings)
    }

    pub(crate) fn log_sending(&self, sending: Sending) -> Result<()> {
        self.log(&Line::Sending(Box::new(sending)))
    }

    pub(crate) fn log_sent(&self, id: &str, sent: Sent) -> Result<()> {
        let id = id.to_owned();
        self.log(&Line::Sent { id, sent })
    }

    /// Writes down what confirmed a press, unless that is there already. Another `flab serve` on the
    /// same folder can find it out at the same moment, so only one of them looks and writes at a time.
    pub(crate) fn log_confirmed_once(
        &self,
        connection: &str,
        key: &str,
        confirmed: Confirmed,
    ) -> Result<()> {
        let path = self.data().join("confirm.lock");
        let lock = File::options().create(true).append(true).open(&path);
        let lock = lock.map_err(at(&path))?;
        lock.lock().map_err(at(&path))?;
        let sendings = self.sendings(connection, Some(key), None)?;
        match sendings.last() {
            Some(last) if !sendings.iter().any(|one| one.confirmed.is_some()) => {
                let id = last.id.clone();
                self.log(&Line::Confirmed { id, confirmed })
            }
            _ => Ok(()),
        }
    }

    /// Writes down once that a conversation was deleted.
    pub(crate) fn log_deleted(
        &self,
        id: &str,
        by: Option<Asker>,
        engine_kept: bool,
        engine_unknown: bool,
    ) -> Result<()> {
        if self.deleted_is_logged(id)? {
            return Ok(());
        }
        let (at, id) = (Timestamp::now(), id.to_owned());
        self.log(&Line::Deleted {
            at,
            id,
            by,
            engine_kept,
            engine_unknown,
        })
    }

    pub(crate) fn deleted_is_logged(&self, id: &str) -> Result<bool> {
        let folder = self.data().join("journal");
        if !folder.is_dir() {
            return Ok(false);
        }
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            let entry = entry.map_err(at(&folder))?;
            if !entry.file_name().to_str().is_some_and(is_month) {
                continue;
            }
            let path = entry.path();
            let lines = fs::read(&path).map_err(at(&path))?;
            let is_it = |line: &[u8]| matches!(serde_json::from_slice(line), Ok(Line::Deleted { id: one, .. }) if one == id);
            if lines.split(|byte| *byte == b'\n').any(is_it) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn log(&self, line: &Line) -> Result<()> {
        let largest = match line {
            Line::Sending(_) | Line::Sent { .. } | Line::Confirmed { .. } => LARGEST_CHANGE,
            _ => LARGEST,
        };
        let line = to_line(line);
        if line.len() > largest {
            let message = format!(
                "this is more than {} KB. Put it into a record, and send only what points to it",
                largest / 1024
            );
            return Err(Error::Invalid(message));
        }
        let folder = self.data().join("journal");
        if !folder.is_dir() {
            fs::create_dir_all(&folder).map_err(at(&folder))?;
            lines::sync_folder(self.data())?;
        }
        let month = Timestamp::now().strftime("%Y-%m.jsonl").to_string();
        lines::add(&folder.join(month), &line)?;
        drop(self.index()?);
        Ok(())
    }
}

/// Flab may know nothing about what this points to, but it has to be possible to show it.
pub(crate) fn check_ref(reference: &Ref) -> Result<()> {
    for part in [&reference.connection, &reference.kind, &reference.id] {
        if part.trim().is_empty() || part.len() > 1000 || part.contains(char::is_control) {
            let message = "a reference needs a connection, a kind and an id, each in one line";
            return Err(Error::Invalid(message.to_owned()));
        }
    }
    Ok(())
}

/// The files that aren't as the index last saw them, in the order of their months.
pub fn changed(index: &Connection, dir: &Path) -> Result<BTreeMap<String, Option<String>>> {
    let mut query = index.prepare_cached("SELECT name, stamp FROM journal_file")?;
    let seen = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut seen = seen.collect::<rusqlite::Result<HashMap<String, String>>>()?;
    let mut changed = BTreeMap::new();
    if dir.is_dir() {
        for entry in fs::read_dir(dir).map_err(at(dir))? {
            let name = entry.map_err(at(dir))?.file_name().into_string();
            let Some(name) = name.ok().filter(|name| is_month(name)) else {
                continue;
            };
            let stamp = lines::stamp(&dir.join(&name));
            if stamp.is_some() && seen.remove(&name) != stamp {
                changed.insert(name, stamp);
            }
        }
    }
    changed.extend(seen.into_keys().map(|name| (name, None)));
    Ok(changed)
}

fn is_month(name: &str) -> bool {
    let shape = name
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c });
    shape.eq("0000-00.jsonl".chars())
}

/// Reads what was added. A file that isn't only longer makes this read all of them again.
pub fn update(
    index: &Connection,
    dir: &Path,
    changed: BTreeMap<String, Option<String>>,
) -> Result<()> {
    let mut added = Vec::new();
    for (name, stamp) in changed {
        let query = "SELECT length FROM journal_file WHERE name = ?";
        let before: Option<u64> = index
            .query_row(query, [&name], |row| row.get(0))
            .optional()?;
        let path = dir.join(&name);
        let length = fs::metadata(&path).map_or(0, |about| about.len());
        match stamp {
            Some(stamp) if length >= before.unwrap_or(0) => {
                added.push((name, stamp, before.unwrap_or(0)));
            }
            _ => return read_all(index, dir),
        }
    }
    for (name, stamp, from) in added {
        read_from(index, dir, &name, &stamp, from)?;
    }
    Ok(())
}

fn read_all(index: &Connection, dir: &Path) -> Result<()> {
    index.execute_batch(
        "DELETE FROM event; DELETE FROM action; DELETE FROM sending; DELETE FROM journal_file;",
    )?;
    for (name, stamp) in changed(index, dir)? {
        read_from(index, dir, &name, &stamp.unwrap_or_default(), 0)?;
    }
    Ok(())
}

fn read_from(index: &Connection, dir: &Path, name: &str, stamp: &str, from: u64) -> Result<()> {
    let path = dir.join(name);
    let mut file = File::open(&path).map_err(at(&path))?;
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(from)).map_err(at(&path))?;
    file.read_to_end(&mut bytes).map_err(at(&path))?;
    // The rest of the last line may be on its way.
    let end = bytes.iter().rposition(|byte| *byte == b'\n');
    let complete = end.map_or(0, |end| end + 1);
    for line in bytes[..complete].split(|byte| *byte == b'\n') {
        // What can't be read stays in the file. A newer Flab may know what it means.
        if let Ok(line) = serde_json::from_slice(line) {
            add(index, line)?;
        }
    }
    index.execute(
        "INSERT OR REPLACE INTO journal_file (name, stamp, length) VALUES (?, ?, ?)",
        params![name, stamp, from + complete as u64],
    )?;
    Ok(())
}

fn add(index: &Connection, line: Line) -> Result<()> {
    match line {
        // Nobody asks the index about it.
        Line::Deleted { .. } => Ok(()),
        Line::Event(event) => {
            let insert = "INSERT OR IGNORE INTO event (id, name, json) VALUES (?, ?, ?)";
            index.execute(insert, [&event.id, &event.event, &to_json(&event)])?;
            announce(
                index,
                "event.published",
                &Ref::local("flab/event", event.id),
            )
        }
        Line::Asked(asked) => {
            let insert =
                "INSERT OR IGNORE INTO action (id, kind, target, json) VALUES (?, ?, ?, ?)";
            let on = &asked.on;
            index.execute(insert, [&asked.id, &on.kind, &on.id, &to_json(&asked)])?;
            announce(
                index,
                "action.changed",
                &Ref::local("flab/action", asked.id),
            )
        }
        Line::Ended { id, ended } => {
            let query = "SELECT json FROM action WHERE id = ?";
            let asked = index.query_row(query, [&id], json::<Asked>).optional()?;
            let Some(mut asked) = asked else {
                return Ok(());
            };
            asked.ended = Some(ended);
            let update = "UPDATE action SET json = ? WHERE id = ?";
            index.execute(update, [&to_json(&asked), &id])?;
            announce(index, "action.changed", &Ref::local("flab/action", id))
        }
        Line::Sending(sending) => {
            let insert = "INSERT OR IGNORE INTO sending (id, key, connection, target, json)
                 VALUES (?, ?, ?, ?, ?)";
            let on = &sending.press.on;
            let (key, json) = (&sending.press.key, to_json(&sending));
            index.execute(insert, [&sending.id, key, &on.connection, &on.id, &json])?;
            announce(index, "change.changed", on)
        }
        Line::Sent { id, sent } => {
            let query = "SELECT json FROM sending WHERE id = ?";
            let sending = index.query_row(query, [&id], json::<Sending>).optional()?;
            let Some(mut sending) = sending else {
                return Ok(());
            };
            sending.ended = Some(sent);
            let update = "UPDATE sending SET json = ? WHERE id = ?";
            index.execute(update, [&to_json(&sending), &id])?;
            announce(index, "change.changed", &sending.press.on)
        }
        Line::Confirmed { id, confirmed } => {
            let query = "SELECT json FROM sending WHERE id = ?";
            let sending = index.query_row(query, [&id], json::<Sending>).optional()?;
            let Some(mut sending) = sending else {
                return Ok(());
            };
            sending.confirmed = Some(confirmed);
            let update = "UPDATE sending SET json = ? WHERE id = ?";
            index.execute(update, [&to_json(&sending), &id])?;
            announce(index, "change.changed", &sending.press.on)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use std::fs::OpenOptions;
    use std::io::Write;

    use super::*;

    fn event(name: &str, id: &str) -> NewEvent {
        NewEvent {
            event: name.to_owned(),
            about: Ref::local("flab/run", id.to_owned()),
            data: Map::new(),
        }
    }

    fn ids(events: &Events) -> Vec<&str> {
        events
            .events
            .iter()
            .map(|event| event.about.id.as_str())
            .collect()
    }

    #[test]
    fn events_come_in_order_and_from_where_a_reader_left() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let by = Asker::page(Some("local/ann".to_owned()));
        let nothing = core.published(&EventFilter::default()).unwrap();
        assert_eq!((nothing.events.len(), nothing.last), (0, None));
        let first = core.publish(event("acme/run.checked", "1"), &by).unwrap();
        core.publish(event("acme/run.other", "2"), &by).unwrap();
        core.publish(event("acme/run.checked", "3"), &by).unwrap();

        let after = |id: &str, name: Option<&str>, limit| EventFilter {
            after: Some(id.to_owned()),
            name: name.map(str::to_owned),
            limit,
        };
        let later = core.published(&after(&first.id, None, None)).unwrap();
        assert_eq!(ids(&later), ["2", "3"]);
        assert_eq!(later.last.as_ref(), Some(&later.events[1].id));
        let part = core.published(&after(&first.id, None, Some(1))).unwrap();
        assert_eq!(ids(&part), ["2"]);
        assert_eq!(part.last.as_ref(), Some(&part.events[0].id));
        let named = core
            .published(&after(&first.id, Some("acme/run.checked"), None))
            .unwrap();
        assert_eq!(ids(&named), ["3"]);
        let newest = EventFilter {
            limit: Some(2),
            ..EventFilter::default()
        };
        assert_eq!(ids(&core.published(&newest).unwrap()), ["2", "3"]);

        // Another process is in the middle of a line, and then finishes it.
        let month = fs::read_dir(data.join("journal"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let line = to_line(&Line::Event(Published {
            id: "x".into(),
            ..first.clone()
        }));
        let mut file = OpenOptions::new().append(true).open(&month).unwrap();
        file.write_all(&line[..20]).unwrap();
        assert_eq!(
            core.published(&EventFilter::default())
                .unwrap()
                .events
                .len(),
            3
        );
        file.write_all(&line[20..]).unwrap();
        file.write_all(b"nonsense\n").unwrap();
        assert_eq!(
            core.published(&EventFilter::default())
                .unwrap()
                .last
                .as_deref(),
            Some("x")
        );

        // The same from the files alone, and from a file that got shorter.
        let before = core.published(&EventFilter::default()).unwrap().events;
        drop(core);
        for name in ["flab.db", "flab.db-wal", "flab.db-shm"] {
            let _ = fs::remove_file(data.join(name));
        }
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        assert_eq!(
            core.published(&EventFilter::default()).unwrap().events,
            before
        );
        let text = fs::read_to_string(&month).unwrap();
        fs::write(&month, text.split_inclusive('\n').next().unwrap()).unwrap();
        assert_eq!(
            core.published(&EventFilter::default()).unwrap().events,
            before[..1]
        );
        fs::remove_file(&month).unwrap();
        assert!(
            core.published(&EventFilter::default())
                .unwrap()
                .events
                .is_empty()
        );
    }

    #[test]
    fn an_event_has_a_name_with_an_owner_and_is_small() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        let by = Asker::page(None);
        for name in ["flab/run.changed", "checked", "acme/run", ""] {
            let result = core.publish(event(name, "1"), &by);
            assert!(matches!(result, Err(Error::Invalid(_))), "{name}");
        }
        let mut large = event("acme/run.checked", "1");
        large
            .data
            .insert("text".to_owned(), "x".repeat(LARGEST).into());
        assert!(matches!(core.publish(large, &by), Err(Error::Invalid(_))));
        assert!(matches!(
            core.publish(event("acme/run.checked", " "), &by),
            Err(Error::Invalid(_))
        ));
        assert!(!dir.path().join("flab/journal").exists());
    }

    #[test]
    fn what_confirmed_a_press_is_written_once_also_by_two_flabs_on_one_folder() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let other = Core::open(&data, vec!["unused".into()]).unwrap();
        for n in 0..20 {
            let sending = json!({"id": format!("m{n}"), "at": "2026-12-24T09:00:00Z",
                "title": "Forkline", "key": format!("key-0123456789-{n}"), "change": "wake",
                "server": "https://api.example",
                "on": {"connection": "fl", "kind": "flab/agent", "id": "a"}});
            core.log_sending(serde_json::from_value(sending).unwrap())
                .unwrap();
            let both = std::sync::Barrier::new(2);
            std::thread::scope(|threads| {
                for one in [&core, &other] {
                    let both = &both;
                    threads.spawn(move || {
                        let confirmed = Confirmed {
                            at: Timestamp::now(),
                            task: "turn-1".to_owned(),
                            listed_at: Timestamp::now(),
                        };
                        both.wait();
                        let key = format!("key-0123456789-{n}");
                        one.log_confirmed_once("fl", &key, confirmed).unwrap();
                    });
                }
            });
        }
        let month = Timestamp::now().strftime("%Y-%m.jsonl").to_string();
        let lines = fs::read_to_string(data.join("journal").join(month)).unwrap();
        let confirmed = lines
            .lines()
            .filter(|line| line.contains("change.confirmed"));
        assert_eq!(confirmed.count(), 20);
    }
}
