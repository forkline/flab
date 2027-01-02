//! The notes of a goal, with every version of them, and the right of its conversations to change them.
//! See `docs/decisions/0104-a-goal-and-its-notes.md#3-notes`.
//!
//! `notes/<id of the work item>.jsonl` only grows:
//!
//! ```text
//! {"at":"...","type":"notes.allowed","by":{"who":"person","through":"page"}}
//! {"at":"...","type":"notes.changed","by":{"who":"agent","conversation":"c4p9"},"text":"Old orders..."}
//! {"at":"...","type":"notes.withdrawn","by":{"who":"person","through":"page"}}
//! ```
//!
//! Each change has the whole text. Going back to a version is another change, with the old text.
//!
//! **Locks.** Whoever writes takes, in this order: `works_on.jsonl` of the conversation, the files of
//! work items in the order of their ids, and then this one. The right is looked up while all of them
//! are held, so that nothing is written after a person took it back and got the answer.

use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use flab_runner::asker::{self, Asker, Who};
use flab_runner::run;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::at;
use crate::lines::{self, to_line};
use crate::model::{NotesNow, WorkState};
use crate::{Core, Error, Result, work_file, works_on};

/// The operations for agents that change something, by their names in `flab mcp`.
pub const WRITES: [&str; 2] = ["write_notes", "add_below"];

/// The longest text, in bytes.
pub(crate) const LONGEST: usize = 32 * 1024;
/// How often agents can change the notes of one goal in an hour. One in a loop would fill the disk.
const MOST_IN_AN_HOUR: usize = 30;
/// How many versions are in one answer.
const VERSIONS: usize = 20;

const ALLOWED: &str = "notes.allowed";
const WITHDRAWN: &str = "notes.withdrawn";
const CHANGED: &str = "notes.changed";

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Line {
    at: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    by: Option<Asker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

/// One text that the notes had.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Version {
    pub revision: u64,
    pub at: Timestamp,
    /// Missing if it isn't known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
    pub text: String,
}

/// When a person allowed it, and who.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Allowed {
    pub at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
}

/// The notes of a goal, as they are now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Notes {
    pub text: String,
    /// How often they were changed. Whoever changes them says which one they saw.
    pub revision: u64,
    /// The last change. Missing if there was none that can be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<Asker>,
    /// Conversations on this goal can change them, and add items below it. Missing if they can't.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Allowed>,
    /// Some versions, the newest first, if they were asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub versions: Option<Vec<Version>>,
    /// There are older ones than those.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    /// What is wrong with their file.
    pub problems: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NotesFilter {
    /// Also the last versions, with their texts.
    pub versions: bool,
    /// Only versions before this revision.
    pub before: Option<u64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeNotes {
    /// The whole new text.
    pub text: String,
    /// The revision that it is based on. If there is a newer one, nothing is done.
    pub revision: u64,
}

/// What the lines of a file add up to.
#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    pub versions: Vec<Version>,
    /// Counts the changes, and also the lines that can't be read, because each may have been one.
    pub revision: u64,
    pub allowed: Option<Allowed>,
    unreadable: u64,
    /// One of those is after the last version, so nobody knows the text for sure.
    unsure: bool,
}

impl Record {
    fn parse(bytes: &[u8]) -> Self {
        let mut record = Self::default();
        let lines = bytes.split(|byte| *byte == b'\n');
        for line in lines.filter(|line| !line.trim_ascii().is_empty()) {
            let line = serde_json::from_slice::<Line>(line).ok();
            match line.map(|line| (line.kind.clone(), line)) {
                // Only a person gives it. Any other line of this kind is one that nobody understands.
                Some((kind, Line { at, by, .. }))
                    if kind == ALLOWED && by.as_ref().is_some_and(|by| by.who == Who::Person) =>
                {
                    record.allowed = Some(Allowed { at, by });
                }
                Some((kind, _)) if kind == WITHDRAWN => record.allowed = None,
                Some((
                    kind,
                    Line {
                        at,
                        by,
                        text: Some(text),
                        ..
                    },
                )) if kind == CHANGED => {
                    record.revision += 1;
                    record.unsure = false;
                    let revision = record.revision;
                    record.versions.push(Version {
                        revision,
                        at,
                        by,
                        text,
                    });
                }
                // Nobody knows what it said. It may have changed the text, and it may have taken the
                // right back, so whoever writes has to read again and a person has to allow it again.
                _ => {
                    record.revision += 1;
                    record.unreadable += 1;
                    record.unsure = true;
                    record.allowed = None;
                }
            }
        }
        record
    }

    /// The last version that can be read.
    pub fn last(&self) -> Option<&Version> {
        self.versions.last()
    }

    pub fn text(&self) -> &str {
        self.last().map_or("", |last| &last.text)
    }

    /// Nothing if no line of theirs is there.
    pub fn now(&self) -> Option<NotesNow> {
        let last = self.last();
        let any = self.revision > 0 || self.allowed.is_some();
        any.then(|| NotesNow {
            revision: self.revision,
            allowed: self.allowed.is_some(),
            changed: last.map(|last| last.at),
            changed_by: last.and_then(|last| last.by.clone()),
        })
    }

    /// Whether a person's yes is there.
    pub fn check_allowed(&self) -> Result<()> {
        if self.allowed.is_some() {
            return Ok(());
        }
        Err(Error::NotAllowed(
            "the person hasn't allowed the conversations on this goal to write its notes and to add \
             items below it, or has taken that back. They can allow it at the goal, on Flab's page. \
             If you need it, say so, and go on without it"
                .to_owned(),
        ))
    }

    /// The line for a new text, or nothing if it is the text already.
    fn change(&self, id: &str, new: &ChangeNotes, by: &Asker) -> Result<Option<Line>> {
        // Also for whoever asks again, because the answer got lost.
        if self.text() == new.text && !self.unsure {
            return Ok(None);
        }
        if new.revision > self.revision {
            return Err(Error::Conflict(format!(
                "the notes of {id} have no revision {}. Read them again",
                new.revision
            )));
        }
        if new.revision < self.revision {
            return Err(Error::Conflict(format!(
                "someone changed the notes of {id} after revision {}, so nothing was done. They are \
                 at revision {} now",
                new.revision, self.revision
            )));
        }
        if new.text.len() > LONGEST {
            return Err(Error::Invalid(format!(
                "notes are at most {LONGEST} bytes. These are {}. Leave out what nobody needs any \
                 more",
                new.text.len()
            )));
        }
        if matches!(by.who, Who::Agent(_)) {
            let agents = |one: &&Version| {
                matches!(
                    one.by,
                    Some(Asker {
                        who: Who::Agent(_),
                        ..
                    })
                )
            };
            let changes = self.versions.iter().filter(agents);
            if changes.filter(|one| is_recent(one.at)).count() >= MOST_IN_AN_HOUR {
                return Err(Error::NotAllowed(format!(
                    "agents changed the notes of this goal {MOST_IN_AN_HOUR} times in the last hour, \
                     which is the most that they can. Go on without it, and write what you learned \
                     in one go later"
                )));
            }
        }
        Ok(Some(line(CHANGED, by, Some(new.text.clone()))))
    }
}

/// Within the last hour. A time that is still to come, after the clock was set back, counts too.
pub(crate) fn is_recent(at: Timestamp) -> bool {
    at > Timestamp::now() - SignedDuration::from_hours(1)
}

fn line(kind: &str, by: &Asker, text: Option<String>) -> Line {
    Line {
        at: Timestamp::now(),
        kind: kind.to_owned(),
        by: Some(by.clone()),
        text,
    }
}

fn path(dir: &Path, id: &str) -> Result<PathBuf> {
    if flab_local::is_id(id) {
        Ok(dir.join(format!("{id}.jsonl")))
    } else {
        Err(Error::NotFound(format!("there is no work item {id:?}")))
    }
}

/// Differs whenever the file may have changed. Missing if there is none.
pub(crate) fn stamp(dir: &Path, id: &str) -> Option<String> {
    lines::stamp(&path(dir, id).ok()?)
}

/// Whether nothing was ever written or allowed. A file that can't be reached, such as one behind a link
/// to a disk that isn't there, is an error where it is read, or it would look like no notes.
fn is_missing(path: &Path) -> bool {
    let about = fs::symlink_metadata(path);
    about.is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

/// What is there, without waiting for others.
pub(crate) fn read(dir: &Path, id: &str) -> Result<Record> {
    let path = path(dir, id)?;
    if is_missing(&path) {
        return Ok(Record::default());
    }
    Ok(Record::parse(&lines::read(&path)?))
}

/// Adds the line that `decide` makes from what is there now, and returns what is there then.
fn change(
    dir: &Path,
    id: &str,
    decide: impl Fn(&Record) -> Result<Option<Line>>,
) -> Result<Record> {
    let path = path(dir, id)?;
    if is_missing(&path) {
        let Some(line) = decide(&Record::default())? else {
            return Ok(Record::default());
        };
        let made = DirBuilder::new().recursive(true).mode(0o700).create(dir);
        made.map_err(at(dir))?;
        if let Some(data) = dir.parent() {
            lines::sync_folder(data)?;
        }
        if lines::create(&path, &to_line(&line))? {
            return read(dir, id);
        }
        // Somebody else was first, so what was decided doesn't hold any more.
    }
    let mut after = Record::default();
    lines::change(&path, |bytes| {
        let line = decide(&Record::parse(bytes))?.map(|line| to_line(&line));
        let mut bytes = bytes.to_vec();
        if let Some(line) = &line {
            bytes.push(b'\n');
            bytes.extend(line);
        }
        after = Record::parse(&bytes);
        Ok(line)
    })?;
    Ok(after)
}

/// Runs `act` while nobody can change the notes or take the right back.
pub(crate) fn locked<T>(dir: &Path, id: &str, act: impl FnOnce(&Record) -> Result<T>) -> Result<T> {
    let path = path(dir, id)?;
    if is_missing(&path) {
        return act(&Record::default());
    }
    lines::locked(&path, |bytes| act(&Record::parse(bytes)))
}

/// Takes the right back, if it is there. When this returns, nothing more is written.
///
/// Also for whoever closes the goal or puts it below another item, who holds its file. The right ends
/// first, so that nothing that comes in between leaves it there.
pub(crate) fn withdraw(dir: &Path, id: &str, by: &Asker) -> Result<Record> {
    change(dir, id, |record| {
        let is_there = record.allowed.is_some();
        Ok(is_there.then(|| line(WITHDRAWN, by, None)))
    })
}

/// Changes them for an agent, if a person's yes is there. Whoever calls this holds the files that say
/// that the agent works on this goal.
pub(crate) fn change_allowed(
    dir: &Path,
    id: &str,
    new: &ChangeNotes,
    by: &Asker,
) -> Result<(Record, bool)> {
    let wrote = std::cell::Cell::new(false);
    let after = change(dir, id, |record| {
        record.check_allowed()?;
        let line = record.change(id, new, by)?;
        wrote.set(line.is_some());
        Ok(line)
    })?;
    Ok((after, wrote.get()))
}

/// Whether a work item can have notes that change, by what its file says: it is a goal, and not
/// something below one.
fn check_goal(id: &str, record: &work_file::Record) -> Result<()> {
    match record.value("part_of") {
        Value::Null => Ok(()),
        above => Err(Error::Invalid(format!(
            "work item {id} is part of {above}, and only a goal has notes"
        ))),
    }
}

/// Whether the conversations on this item can write at all, before anybody's yes.
pub(crate) fn check_writable(id: &str, record: &work_file::Record) -> Result<()> {
    if let Some(above) = record.value("part_of").as_str() {
        return Err(Error::NotAllowed(format!(
            "this conversation works on {id}, which is below the goal {above}. It can read the notes \
             of that goal. Only a conversation on the goal itself can change them, or add items"
        )));
    }
    check_goal(id, record)?;
    let state = record.value("state");
    if state.is_null() || state == &serde_json::json!(WorkState::Open) {
        return Ok(());
    }
    // Also in a state that only a newer Flab knows.
    Err(Error::NotAllowed(format!(
        "the goal {id} isn't open, so nothing is added to it. A person can open it again"
    )))
}

/// For whoever works on nothing.
pub(crate) fn no_goal() -> Error {
    Error::NotAllowed(
        "this conversation works on no goal, so there are no notes and nothing to add to. A person \
         can put it on one, on Flab's page"
            .to_owned(),
    )
}

/// Whether the engine with this key can use the operations of [`WRITES`] now. For an adapter that
/// answers its engine for the person: it only looks, and the operation itself decides again.
///
/// It reads only the files, so that it needs no index and holds nobody up.
pub fn may_write(data: &Path, key: &str) -> Result<()> {
    let ended = || Error::NotAllowed("the key of this conversation doesn't work any more".into());
    let conversation = run::claimed_run(key).filter(|id| flab_local::is_id(id));
    let dir = data
        .join("conversations")
        .join(conversation.ok_or_else(ended)?);
    run::talk_of(&dir, key)?.ok_or_else(ended)?;
    check_may_write(&dir, data)
}

/// Whether the conversation in this folder could write now, by what the files say. It is only a look:
/// whoever writes checks all of it again, under the locks.
pub(crate) fn check_may_write(conversation: &Path, data: &Path) -> Result<()> {
    let goal = works_on::read_sure(conversation).ok_or_else(no_goal)?;
    check_writable(&goal, &work_file::read(&data.join("work"), &goal)?)?;
    read(&data.join("notes"), &goal)?.check_allowed()
}

fn only_a_person(by: &Asker) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    Err(Error::NotAllowed(
        "only a person on Flab's page can change the notes of a goal here, or say who else can"
            .to_owned(),
    ))
}

impl Core {
    pub(crate) fn notes_dir(&self) -> PathBuf {
        self.data().join("notes")
    }

    pub fn notes(&self, id: &str, filter: &NotesFilter) -> Result<Notes> {
        self.work(id)?;
        Ok(self.shown(&read(&self.notes_dir(), id)?, filter))
    }

    /// Puts a new text in place of the notes, for the person. An agent has [`crate::TalkAgent`].
    pub fn change_notes(&self, id: &str, new: &ChangeNotes, by: &Asker) -> Result<Notes> {
        self.for_a_person(id, by, |record| record.change(id, new, by))
    }

    /// Lets the conversations on this goal change its notes and add items below it.
    pub fn allow_notes(&self, id: &str, by: &Asker) -> Result<Notes> {
        self.for_a_person(id, by, |record| {
            Ok(record.allowed.is_none().then(|| line(ALLOWED, by, None)))
        })
    }

    /// Takes that back. When this returns, nothing more is written.
    pub fn withdraw_notes(&self, id: &str, by: &Asker) -> Result<Notes> {
        only_a_person(by)?;
        self.work(id)?;
        let after = withdraw(&self.notes_dir(), id, by)?;
        Ok(self.shown(&after, &NotesFilter::default()))
    }

    fn for_a_person(
        &self,
        id: &str,
        by: &Asker,
        decide: impl Fn(&Record) -> Result<Option<Line>>,
    ) -> Result<Notes> {
        only_a_person(by)?;
        self.work(id)?;
        // Nobody can put it below another one meanwhile.
        let after = work_file::locked(&self.data().join("work"), id, |work| {
            check_goal(id, work)?;
            change(&self.notes_dir(), id, decide)
        })?;
        Ok(self.shown(&after, &NotesFilter::default()))
    }

    fn shown(&self, record: &Record, filter: &NotesFilter) -> Notes {
        let last = record.last();
        let before = filter.before.unwrap_or(u64::MAX);
        let older = record.versions.iter().rev();
        let mut older = older.filter(|one| one.revision < before);
        let versions = filter
            .versions
            .then(|| older.by_ref().take(VERSIONS).cloned().collect());
        Notes {
            text: record.text().to_owned(),
            revision: record.revision,
            changed: last.map(|last| last.at),
            changed_by: last.and_then(|last| last.by.clone()),
            allowed: record.allowed.clone(),
            versions,
            more: filter.versions && older.next().is_some(),
            problems: match record.unreadable {
                0 => Vec::new(),
                1 => vec!["one line of the notes can't be read".to_owned()],
                count => vec![format!("{count} lines of the notes can't be read")],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn record(lines: &[Value]) -> Record {
        let lines: Vec<_> = lines.iter().map(Value::to_string).collect();
        Record::parse(lines.join("\n").as_bytes())
    }

    fn agents(at: Timestamp, text: &str) -> Value {
        json!({"at": at, "type": CHANGED, "text": text,
            "by": {"who": "agent", "conversation": "c1", "through": "mcp"}})
    }

    #[test]
    fn a_line_of_a_kind_that_is_not_known_ends_the_right_and_counts_as_a_change() {
        let now = Timestamp::now();
        let person = json!({"who": "person", "through": "page"});
        let yes = json!({"at": now, "type": ALLOWED, "by": person});
        let one = agents(now, "One");
        assert!(record(&[yes.clone(), one.clone()]).check_allowed().is_ok());
        // Such as another way to take it back, from a newer Flab.
        for strange in [
            json!({"at": now, "type": "notes.paused", "by": person}),
            json!({"at": now, "type": CHANGED, "by": person}),
            json!({"at": "yesterday", "type": WITHDRAWN}),
            json!([]),
        ] {
            let after = record(&[yes.clone(), one.clone(), strange]);
            assert!(after.check_allowed().is_err());
            assert_eq!((after.text(), after.revision), ("One", 2));
            // The text may be another one, so the same text isn't nothing.
            let new = |revision| ChangeNotes {
                text: "One".into(),
                revision,
            };
            let by = Asker::conversation("c1");
            assert!(after.change("w1", &new(1), &by).is_err());
            assert!(after.change("w1", &new(2), &by).unwrap().is_some());
        }
    }

    #[test]
    fn a_yes_of_anybody_but_a_person_is_none() {
        let yes = |by: Value| record(&[json!({"at": Timestamp::now(), "type": ALLOWED, "by": by})]);
        assert!(
            yes(json!({"who": "person", "through": "page"}))
                .check_allowed()
                .is_ok()
        );
        for by in [
            json!({"who": "agent", "conversation": "c1", "through": "mcp"}),
            json!({"who": "account", "through": "command"}),
            json!({"who": "tool", "claimed_name": "flab/work-item", "through": "page"}),
            json!({"who": "team"}),
            Value::Null,
        ] {
            assert!(yes(by.clone()).check_allowed().is_err(), "{by}");
        }
    }

    #[test]
    fn a_change_from_the_future_counts_for_this_hour_and_the_persons_never_do() {
        let now = Timestamp::now();
        let new = |revision| ChangeNotes {
            text: "More".into(),
            revision,
        };
        let by = Asker::conversation("c1");
        let tomorrow = now + SignedDuration::from_hours(24);
        let all: Vec<_> = (0..30)
            .map(|it| agents(tomorrow, &it.to_string()))
            .collect();
        assert!(record(&all).change("w1", &new(30), &by).is_err());
        assert!(record(&all[1..]).change("w1", &new(29), &by).is_ok());
        let person: Vec<_> = all
            .into_iter()
            .map(|mut line| {
                line["by"] = json!({"who": "person", "through": "page"});
                line
            })
            .collect();
        assert!(record(&person).change("w1", &new(30), &by).is_ok());
    }
}
