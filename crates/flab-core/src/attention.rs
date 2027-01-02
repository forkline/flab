//! What the person did with each conversation: dealt with it, put it off or pinned it. See
//! `docs/decisions/0061-a-conversation.md#what-a-list-says-of-each-one`.
//!
//! It is `attention.json` in the data folder. It is about the person's attention, so only Flab's
//! page reads and writes it, and no agent, tool or command:
//!
//! ```text
//! {"conversations":{"<id>":{"done":{"seen":84},"later":{"seen":84},"pinned":"..."}}}
//! ```
//!
//! `seen` is the `mark` of the conversation as the person saw it.
//!
//! Losing it shows everything once more. So a file that can't be read is put aside under another
//! name, and Flab goes on without it.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use flab_runner::asker::{Asker, Who};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::at;
use crate::model::Ref;
use crate::{Core, Error, Result, index, lines};

const FILE: &str = "attention.json";
/// Far more than any number of conversations needs.
const MOST_BYTES: u64 = 16 * 1024 * 1024;
/// Only the signed-in page hears of this one.
pub const CHANGED: &str = "attention.changed";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Attention {
    /// By the id of the conversation.
    #[serde(default)]
    pub conversations: BTreeMap<String, Attended>,
    /// What this version doesn't know, such as about runs. It stays as it is.
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// What the person did with one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Attended {
    /// What needs no more of them. Anything after it is new.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<Done>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub later: Option<Later>,
    /// Since when it is pinned, which is the order of those that are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<Timestamp>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Dealt with what had come by then.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Done {
    /// The conversation's `mark` as the person saw it.
    pub seen: u64,
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// Put off until a moment, or until something new happens, whichever is first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Later {
    /// The conversation's `mark` as the person saw it. A larger one is something new.
    pub seen: u64,
    /// Without one, only something new brings it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
    #[serde(flatten)]
    other: Map<String, Value>,
}

/// One fact about one conversation, as the page writes it. The others stay as they are, so two
/// tabs lose nothing of each other.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fact {
    /// `null` to take it back.
    Done(Option<Done>),
    /// `null` for not put off.
    Later(Option<Later>),
    Pinned(bool),
}

fn only_the_page(by: &Asker) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    let message = "only Flab's page knows what you did with a conversation, and only you change it \
                   there";
    Err(Error::NotAllowed(message.to_owned()))
}

impl Core {
    pub fn attention(&self, by: &Asker) -> Result<Attention> {
        only_the_page(by)?;
        self.attention_of_person()
    }

    /// The same for Flab itself, which shows nobody anything of it.
    pub(crate) fn attention_of_person(&self) -> Result<Attention> {
        let path = self.data().join(FILE);
        if let Ok(Some(all)) = read(&path) {
            return Ok(all);
        }
        // Nobody may write while it is put aside, or a good one would go.
        let mut index = self.unsynced_index();
        let _turn = index::write(&mut index.db)?;
        read_or_put_aside(&path)
    }

    /// Writes one fact about one conversation, and returns all that is known about it.
    pub fn attend(&self, id: &str, fact: Fact, by: &Asker) -> Result<Attended> {
        only_the_page(by)?;
        let summary = self.conversation(id)?.summary;
        let seen = match &fact {
            Fact::Done(Some(done)) => Some((done.seen, &done.other)),
            Fact::Later(Some(later)) => Some((later.seen, &later.other)),
            _ => None,
        };
        if let Some((seen, other)) = seen {
            // Such as `until` written wrongly, which would be kept and do nothing.
            if let Some(name) = other.keys().next() {
                return Err(Error::Invalid(format!("there is no field {name:?}")));
            }
            // A larger one would hide what comes.
            if seen > summary.mark {
                let message = "`seen` is the `mark` of the conversation as you saw it";
                return Err(Error::Invalid(message.to_owned()));
            }
        }

        // Only one process at a time does this.
        let mut index = self.unsynced_index();
        let turn = index::write(&mut index.db)?;
        // It may have been deleted since, and its entry with it.
        if !self.conversations_dir().join(id).is_dir() {
            return Err(Error::NotFound(format!("there is no conversation {id:?}")));
        }
        let path = self.data().join(FILE);
        let mut all = read_or_put_aside(&path)?;
        let mut entry = all.conversations.remove(id).unwrap_or_default();
        let before = entry.clone();
        // A tab that saw less takes nothing back, so `seen` never gets smaller. What a newer
        // version added stays.
        match fact {
            Fact::Done(None) => entry.done = None,
            Fact::Done(Some(new)) => {
                let done = entry.done.get_or_insert_default();
                done.seen = done.seen.max(new.seen);
            }
            Fact::Later(None) => entry.later = None,
            Fact::Later(Some(new)) => {
                let later = entry.later.get_or_insert_default();
                later.seen = later.seen.max(new.seen);
                later.until = new.until;
            }
            Fact::Pinned(true) => {
                entry.pinned.get_or_insert_with(Timestamp::now);
            }
            Fact::Pinned(false) => entry.pinned = None,
        }
        let is_new = entry != before;
        if entry != Attended::default() {
            all.conversations.insert(id.to_owned(), entry.clone());
        }
        if is_new {
            write(&path, &all)?;
            index::announce(&turn, CHANGED, &Ref::conversation(id))?;
            turn.commit()?;
        }
        Ok(entry)
    }

    /// For a conversation that is deleted.
    pub(crate) fn forget_attention(&self, id: &str) -> Result<()> {
        let mut index = self.unsynced_index();
        let _turn = index::write(&mut index.db)?;
        let path = self.data().join(FILE);
        let mut all = read_or_put_aside(&path)?;
        match all.conversations.remove(id) {
            Some(_) => write(&path, &all),
            None => Ok(()),
        }
    }
}

/// Nothing if it is there and can't be read.
pub(crate) fn read<T: Default + DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    // Nothing that isn't a small file is opened: a pipe would never end.
    let about = match fs::metadata(path) {
        Ok(about) => about,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Some(T::default()));
        }
        Err(error) => return Err(at(path)(error)),
    };
    if !about.is_file() || about.len() > MOST_BYTES {
        return Ok(None);
    }
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).ok()),
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => Ok(None),
        // Such as too many open files, which says nothing about this one.
        Err(error) => Err(at(path)(error)),
    }
}

/// Only while nobody else can write.
fn read_or_put_aside(path: &Path) -> Result<Attention> {
    if let Some(all) = read(path)? {
        return Ok(all);
    }
    put_aside(path)?;
    Ok(Attention::default())
}

/// Gives a file that can't be read another name. Only while nobody else can write.
pub(crate) fn put_aside(path: &Path) -> Result<()> {
    let now = Timestamp::now().as_second();
    let mut aside = path.with_extension(format!("unreadable-{now}.json"));
    let mut number = 1;
    while fs::symlink_metadata(&aside).is_ok() {
        number += 1;
        aside = path.with_extension(format!("unreadable-{now}-{number}.json"));
    }
    fs::rename(path, &aside).map_err(at(path))?;
    eprintln!(
        "flab: {} can't be read, so it is now {}",
        path.display(),
        aside.display()
    );
    Ok(())
}

/// Complete before it gets its name, so that nobody ever finds a half.
pub(crate) fn write(path: &Path, all: &impl Serialize) -> Result<()> {
    let json = serde_json::to_vec(all).expect("it is valid JSON");
    let folder = path.parent().expect("it is in the data folder");
    let file = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    let written = io::Write::write_all(&mut file.as_file(), &json);
    let written = written.and_then(|()| file.as_file().sync_all());
    written.map_err(at(path))?;
    file.persist(path).map_err(|error| at(path)(error.error))?;
    lines::sync_folder(folder)
}
