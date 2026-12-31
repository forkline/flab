//! The work item that a conversation works on. See `docs/decisions/0089-dashboards-are-configured.md`
//! and `0104-a-goal-and-its-notes.md`.
//!
//! `works_on.jsonl` in the folder of the conversation has one line for each press, and only grows:
//!
//! ```text
//! {"at":"...","type":"works_on.changed","by":{"who":"person","through":"page"},"work":"w7k2"}
//! ```
//!
//! `null` ends it. The last line that can be read counts, so a conversation works on one item at
//! most, and so on one goal.

use std::path::Path;

use flab_runner::asker::{self, Asker, Who};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::conversations::{Conversation, may_talk};
use crate::lines::{self, to_line};
use crate::{Core, Error, Result, work_file};

pub const FILE: &str = "works_on.jsonl";
const CHANGED: &str = "works_on.changed";

#[derive(Serialize, Deserialize)]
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
    work: Option<String>,
}

/// Whether this is what [`write`] leaves in its file, and nothing else.
pub(crate) fn is_record(bytes: &[u8]) -> bool {
    lines::all(bytes, |line| {
        serde_json::from_slice::<Line>(line).is_ok_and(|line| line.kind == CHANGED)
    })
}

/// The id of the work item that the conversation in this folder works on.
pub(crate) fn read(dir: &Path) -> Option<String> {
    let bytes = lines::read(&dir.join(FILE)).ok()?;
    let lines = bytes.split(|byte| *byte == b'\n');
    let mut known = lines.filter_map(|line| serde_json::from_slice::<Line>(line).ok());
    let last = known.rfind(|line| line.kind == CHANGED)?;
    // It becomes a reference, and a file can say anything.
    last.work.filter(|id| work_file::is_id(id))
}

/// Runs `act` with the item that the conversation in this folder works on, and nobody can put it on
/// another one until that is done. For what the item gives a right to: if the last line can't be read,
/// it may have ended that, so then there is no item.
///
/// It is locked before the files of work items and of their notes.
pub(crate) fn held<T>(dir: &Path, act: impl FnOnce(Option<String>) -> Result<T>) -> Result<T> {
    let path = dir.join(FILE);
    if !path.exists() {
        return act(None);
    }
    lines::locked(&path, |bytes| act(sure(bytes)))
}

/// The same without holding anybody up, for a first look.
pub(crate) fn read_sure(dir: &Path) -> Option<String> {
    sure(&lines::read(&dir.join(FILE)).ok()?)
}

fn sure(bytes: &[u8]) -> Option<String> {
    let mut lines = bytes.split(|byte| *byte == b'\n');
    let last = lines.rfind(|line| !line.trim_ascii().is_empty())?;
    let last: Line = serde_json::from_slice(last).ok()?;
    let work = last.work.filter(|id| work_file::is_id(id));
    work.filter(|_| last.kind == CHANGED)
}

pub(crate) fn write(dir: &Path, work: Option<&str>, by: &Asker) -> Result<()> {
    let line = Line {
        at: Timestamp::now(),
        kind: CHANGED.to_owned(),
        by: Some(by.clone()),
        work: work.map(str::to_owned),
    };
    lines::add(&dir.join(FILE), &to_line(&line))
}

impl Core {
    /// Whether this asker can put a conversation on this work item. The notes of a goal come with
    /// it, so it takes a press of a person on Flab's page, and nothing that runs with their account.
    pub(crate) fn may_work_on(&self, work: Option<&str>, by: &Asker) -> Result<()> {
        may_talk(by)?;
        if by.who != Who::Person {
            let message = "only a person on Flab's page can say which work item a conversation \
                           works on";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        work.map_or(Ok(()), |id| self.work(id).map(|_| ()))
    }

    /// Says which work item a conversation works on from now on, or that it works on none.
    pub fn work_on(&self, id: &str, work: Option<&str>, by: &Asker) -> Result<Conversation> {
        self.may_work_on(work, by)?;
        let dir = self.conversation_folder(id)?;
        if read(&dir).as_deref() != work {
            write(&dir, work, by)?;
        }
        self.conversation(id)
    }
}
