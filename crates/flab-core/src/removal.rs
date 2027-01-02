//! "Remove the copy" and "Delete". Each says first what would be lost, and does it only when the
//! request names what was said. See `docs/decisions/0088-finding-and-deleting.md`.
//!
//! What a person decided is written into the conversation before anything goes, so a removal that
//! ends half way is finished at the next look: see [`Core::finish_removals`].

use std::collections::HashMap;
use std::fs::{self, File, Metadata, TryLockError};
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;
use std::time::Duration;

use flab_runner::asker::{self, Asker};
use flab_runner::harness;
use flab_runner::remove::{self, Left};
use flab_runner::talk::{self, Closing, Place, What};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::time::{Instant, sleep};

use crate::conversations::{Conversation, ConversationSummary, may_talk, state_name};
use crate::error::at;
use crate::model::Ref;
use crate::tools::{
    DRAFT_FILES, SHOWN_FILE, forget_draft, forget_ids_of, forget_maker, is_shown_record,
};
use crate::{Core, Error, Result, page_look, runner, works_on};

/// The file that says that the copy is gone.
pub const COPY_REMOVED: &str = "copy-removed.json";
/// What the folder of a conversation that is being deleted is called, before the id. Nothing that
/// begins with a full stop is listed or read as a conversation.
const DELETING: &str = ".delete-";
/// Where the copy and its repository go before the patch is made of them.
const REMOVING: &str = ".removing";
/// In a folder that is being deleted: what couldn't be removed.
const LEFT: &str = "left.json";
/// As many files of the conversation's own folder are named.
const FILES: usize = 200;
/// What Flab itself puts into the folder of a conversation, besides the copy or the folder of its
/// own, and is known by its name. See [`is_flabs`] for the rest.
const FLABS: [&str; 20] = [
    "runner.log",
    "conversation.json",
    "said.jsonl",
    "events.jsonl",
    "lock",
    "agent.json",
    "engine",
    "prepare",
    talk::PICTURES,
    page_look::LOOKS,
    "branch.diff",
    "result.revisions",
    "taken.index",
    talk::KEPT_DIFF,
    talk::TREES,
    COPY_REMOVED,
    REMOVING,
    DRAFT_FILES[0],
    DRAFT_FILES[1],
    DRAFT_FILES[2],
];
/// No file that [`is_flabs`] reads is nearly as large, so a larger one isn't Flab's.
const LARGEST_OWN: u64 = 1_000_000;
/// How long a request waits for the runner to end and the engine to answer. It goes on after that.
const PATIENCE: Duration = Duration::from_secs(60);
/// The engine is asked to delete only that often. After that, it is said to have kept its copy.
const TRIES: u32 = 2;

/// What the person sends back to say yes: the `sure` of the answer that told them what would be
/// lost. Without it, nothing changes.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sure {
    pub sure: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Removal {
    pub done: bool,
    /// Send this back to do it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sure: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loses: Option<Loses>,
    /// Something was added since the person looked, so nothing was done.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
    /// The engine still has a copy of the conversation, and why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_kept: Option<String>,
    /// Nobody knows whether the engine has a copy.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub engine_unknown: bool,
    /// What couldn't be removed. The list of conversations goes on showing it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Left>,
    /// It was decided and isn't all done yet. Flab finishes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub going_on: bool,
}

/// What would be gone for good, and what stays.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Loses {
    pub title: String,
    /// What it takes on the disk now, in bytes.
    pub size: u64,
    /// Those of the person, with the ones that wait.
    pub messages: u64,
    /// Those of the engine.
    pub answers: u64,
    /// What is in the folder that the conversation has of its own, if it works in no repository.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own_files: Vec<String>,
    #[serde(skip_serializing_if = "is_none")]
    pub more_own_files: usize,
    /// Why it isn't known what else is in that folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own_unsure: Option<String>,
    /// What is in the folder of the conversation that Flab didn't put there, such as a working copy
    /// that the engine added beside its own.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    #[serde(skip_serializing_if = "is_none")]
    pub more_others: usize,
    /// The private copy, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<LosesCopy>,
    /// Work items and runs that were made from it, and branches. They all stay.
    pub work: u64,
    pub runs: u64,
    pub branches: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LosesCopy {
    /// What is different from the commit that it was made from. No branch has to hold it.
    pub files: Vec<CopyChange>,
    pub more_files: usize,
    /// What Git ignores in the copy. The patch that is kept doesn't have it.
    pub ignored: Vec<String>,
    pub more_ignored: usize,
    /// Why Flab can't read the changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// What no patch of the files has.
    #[serde(flatten)]
    pub unkept: talk::Unkept,
}

fn is_none(count: &usize) -> bool {
    *count == 0
}

/// What is left of a removal that couldn't remove everything.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LeftOver {
    /// Of the conversation.
    pub id: String,
    /// Where it is.
    pub folder: PathBuf,
    pub left: Vec<Left>,
}

/// What `left.json` says of a deletion that couldn't remove everything.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stayed {
    left: Vec<Left>,
    engine_kept: Option<String>,
    engine_unknown: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CopyChange {
    pub path: String,
    /// `added`, `changed` or `removed`.
    pub change: &'static str,
    /// It is there and its name is one of those that usually hold a secret. What is kept of the
    /// copy has it too.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

/// In the folder of a conversation whose copy is gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CopyRemoved {
    pub at: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    /// How many files were different. They are in the patch. Missing if the copy was gone already.
    pub files: Option<usize>,
    /// What of the copy couldn't be removed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Left>,
    /// Its changes are safe in the patch, and its files aren't all gone yet. This is never in the
    /// file: see [`copy_removed_so_far`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unfinished: bool,
}

/// Whether files of a removed copy are still there. The index looks at it too, so that the page and
/// the tools hear when the last one is gone.
pub(crate) fn is_removing(dir: &Path) -> bool {
    fs::symlink_metadata(dir.join(REMOVING)).is_ok()
}

/// What a conversation says of it.
pub(crate) fn copy_removed_so_far(dir: &Path) -> Option<CopyRemoved> {
    // Before the file, which says at the end what stays.
    let is_removing = is_removing(dir);
    let mut removed = copy_removed(dir)?;
    removed.unfinished = is_removing && removed.left.is_empty();
    Some(removed)
}

pub(crate) fn copy_removed(dir: &Path) -> Option<CopyRemoved> {
    let json = fs::read(dir.join(COPY_REMOVED)).ok()?;
    serde_json::from_slice(&json).ok()
}

/// The patch of what was in a copy that is gone.
pub(crate) fn kept_diff(dir: &Path, id: &str) -> Option<Ref> {
    let file = fs::symlink_metadata(dir.join(talk::KEPT_DIFF)).ok()?;
    let there = file.is_file();
    there.then(|| Ref::local("flab/evidence", format!("{id}/copy/removed.diff")))
}

/// How much is in the files of a folder. Links aren't followed. Not what they take on the disk,
/// which some file systems only know a while after writing.
pub(crate) fn size_of(dir: &Path) -> u64 {
    let mut size = 0;
    let mut folders = vec![dir.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Neither of these follows a link.
            let Ok(about) = entry.metadata() else {
                continue;
            };
            if about.is_dir() {
                folders.push(entry.path());
            } else {
                size += about.len();
            }
        }
    }
    size
}

/// Removes what Flab wrote into the folder of a conversation, which is all of its text.
fn remove_text(all: &Path, name: &str) {
    let dir = all.join(name);
    for file in [
        "said.jsonl",
        "events.jsonl",
        "conversation.json",
        "runner.log",
        "branch.diff",
        talk::KEPT_DIFF,
        COPY_REMOVED,
    ] {
        let _ = remove::file(&dir, file);
    }
    let _ = remove::folder_in(all, name, "engine");
    let _ = remove::folder_in(all, name, "prepare");
    let _ = remove::folder_in(all, name, talk::TREES);
    let _ = remove::folder_in(all, name, talk::PICTURES);
    let _ = remove::folder_in(all, name, page_look::LOOKS);
    for file in &DRAFT_FILES[..2] {
        let _ = remove::file(&dir, file);
    }
    let _ = remove::folder_in(all, name, DRAFT_FILES[2]);
}

/// Writes a file in one step, through no link that somebody put there.
fn write_whole(dir: &Path, name: &str, content: &[u8]) -> Result<()> {
    let path = dir.join(name);
    // A new file with a name that nobody knows.
    let mut file = tempfile::NamedTempFile::new_in(dir).map_err(at(dir))?;
    file.write_all(content).map_err(at(&path))?;
    file.as_file().sync_all().map_err(at(&path))?;
    file.persist(&path)
        .map_err(|error| at(&path)(error.error))?;
    let synced = File::open(dir).and_then(|folder| folder.sync_all());
    synced.map_err(at(dir))
}

/// The files of the folder that a conversation has of its own, and a sum of what they are now.
fn own_files(folder: &Path) -> (Vec<String>, usize, Option<String>, String) {
    let mut names = Vec::new();
    let mut sums = Vec::new();
    let mut unsure = None;
    let mut folders = vec![PathBuf::new()];
    // A link in its place is what goes, and not what it leads to.
    if let Ok(about) = fs::symlink_metadata(folder)
        && !about.is_dir()
    {
        let name = folder.file_name().unwrap_or_default();
        let name = name.to_string_lossy().into_owned();
        let sum = format!("{:?}", (about.len(), about.mtime(), about.ino()));
        return (vec![name], 0, None, sum);
    }
    while let Some(inside) = folders.pop() {
        let listed = match fs::read_dir(folder.join(&inside)) {
            Ok(listed) => listed,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                unsure.get_or_insert_with(|| error.to_string());
                continue;
            }
        };
        for entry in listed {
            // Neither of these follows a link.
            let found = entry.and_then(|entry| Ok((entry.file_name(), entry.metadata()?)));
            let (name, about) = match found {
                Ok(found) => found,
                Err(error) => {
                    unsure.get_or_insert_with(|| error.to_string());
                    continue;
                }
            };
            let path = inside.join(&name);
            if about.is_dir() {
                folders.push(path);
                continue;
            }
            let what = (about.len(), about.mtime(), about.mtime_nsec(), about.ino());
            sums.push(format!("{path:?} {what:?}"));
            names.push(path.to_string_lossy().into_owned());
        }
    }
    names.sort_unstable();
    sums.sort_unstable();
    let more = names.len().saturating_sub(FILES);
    names.truncate(FILES);
    (names, more, unsure, sums.join("\n"))
}

/// Whether this is a file that Flab wrote into the folder of a conversation, and whose name alone
/// doesn't prove it: a person can have one with a similar name, or with the same. So it also has to
/// hold what Flab writes there. `sessions` are those that the engine gave this conversation.
fn is_flabs(dir: &Path, sessions: &[String], name: &str, about: &Metadata) -> bool {
    // Only an ordinary file.
    if !about.is_file() || about.len() > LARGEST_OWN {
        return false;
    }
    let Ok(content) = fs::read(dir.join(name)) else {
        return false;
    };
    talk::is_note(dir, name, &content)
        || harness::wrote(name, &content, sessions)
        || name == works_on::FILE && works_on::is_record(&content)
        || name == SHOWN_FILE && is_shown_record(&content)
}

/// What is in the folder of a conversation that isn't Flab's, and a sum of what it holds now.
/// `its_own` are the names of its copy or folder.
///
/// What is Flab's isn't in the sum either. Flab writes and removes it by itself, such as when an
/// idle engine ends, and nothing of a person's is lost with it, so it mustn't turn down a press.
fn others(
    dir: &Path,
    its_own: &[&str],
    sessions: &[String],
) -> (Vec<String>, usize, Option<String>, String) {
    let mut names = Vec::new();
    let mut sums = Vec::new();
    let mut unsure = None;
    let listed = fs::read_dir(dir).and_then(|listed| listed.collect::<std::io::Result<Vec<_>>>());
    let listed = listed.unwrap_or_else(|error| {
        unsure = Some(error.to_string());
        Vec::new()
    });
    for entry in listed {
        let name = entry.file_name();
        let shown = name.to_string_lossy().into_owned();
        if FLABS.contains(&shown.as_str())
            || its_own.contains(&shown.as_str())
            || shown.starts_with(".flab-git-")
        {
            continue;
        }
        match entry.metadata() {
            Ok(about) if is_flabs(dir, sessions, &shown, &about) => {}
            Ok(about) if about.is_dir() => {
                let (.., more_unsure, sum) = own_files(&entry.path());
                unsure = unsure.or(more_unsure);
                sums.push(format!("{name:?}/ {sum}"));
                names.push(format!("{shown}/"));
            }
            Ok(about) => {
                let what = (about.len(), about.mtime(), about.mtime_nsec(), about.ino());
                sums.push(format!("{name:?} {what:?}"));
                names.push(shown);
            }
            Err(error) => unsure = Some(error.to_string()),
        }
    }
    names.sort_unstable();
    sums.sort_unstable();
    let more = names.len().saturating_sub(FILES);
    names.truncate(FILES);
    (names, more, unsure, sums.join("\n"))
}

/// Whether something is at a path, or nobody can say that nothing is.
fn may_be_there(path: &Path) -> bool {
    let looked = fs::symlink_metadata(path);
    !matches!(looked, Err(error) if error.kind() == std::io::ErrorKind::NotFound)
}

/// Gives the folder of a conversation the name that says that it is being deleted.
fn hide(all: &Path, id: &str) -> Result<()> {
    let name = format!("{DELETING}{id}");
    let taken = all.join(&name);
    // Something that has the name already isn't this conversation, which is still here. It gets
    // another name, so that nobody takes it for what is being deleted.
    if may_be_there(&taken) && may_be_there(&all.join(id)) {
        let mut number = 1;
        let mut aside = all.join(format!(".stray-{id}"));
        while may_be_there(&aside) {
            number += 1;
            aside = all.join(format!(".stray-{id}.{number}"));
        }
        fs::rename(&taken, &aside).map_err(at(&taken))?;
    }
    remove::rename(all, id, &name)?;
    Ok(())
}

/// A press that is being worked on, until this is dropped.
struct Pressed<'a> {
    core: &'a Core,
    id: String,
}

impl<'a> Pressed<'a> {
    /// Nothing if one of this conversation is worked on already.
    fn new(core: &'a Core, id: &str) -> Option<Self> {
        let id = id.to_owned();
        // Made only then, because dropping one takes the name out again.
        let is_first = core.pressed(|all| all.insert(id.clone()));
        is_first.then(|| Self { core, id })
    }
}

impl Drop for Pressed<'_> {
    fn drop(&mut self) {
        self.core.pressed(|all| all.remove(&self.id));
    }
}

/// The folder of a conversation as Flab made it, and not something that was put in its place.
fn own_folder(dir: &Path) -> Result<()> {
    if fs::symlink_metadata(dir).is_ok_and(|about| about.is_dir()) {
        return Ok(());
    }
    Err(Error::Conflict(format!(
        "{} isn't the folder that Flab made there, such as a link that was put in its place, so Flab \
         removes nothing",
        dir.display()
    )))
}

impl Core {
    /// Deletes a conversation for good, or says what would be lost.
    pub async fn delete_conversation(&self, id: &str, sure: Sure, by: &Asker) -> Result<Removal> {
        self.remove(id, Closing::Delete, sure, by).await
    }

    /// Removes the private copy of a conversation and keeps its changes as a patch, or says what
    /// would be lost.
    pub async fn remove_copy(&self, id: &str, sure: Sure, by: &Asker) -> Result<Removal> {
        self.remove(id, Closing::RemoveCopy, sure, by).await
    }

    async fn remove(&self, id: &str, what: Closing, sure: Sure, by: &Asker) -> Result<Removal> {
        may_talk(by)?;
        let busy = || Error::Conflict("it is being deleted, or its copy removed".to_owned());
        // One press at a time does it.
        let pressed = match &sure.sure {
            Some(_) => Some(Pressed::new(self, id).ok_or_else(busy)?),
            None => None,
        };
        let done = self.remove_one(id, what, sure, by).await;
        match done {
            // A look beside it, from which the files were taken away.
            Err(error)
                if pressed.is_none()
                    && !matches!(error, Error::NotFound(_) | Error::Conflict(_))
                    && (Pressed::new(self, id).is_none()
                        || !may_be_there(&self.conversations_dir().join(id))) =>
            {
                Err(busy())
            }
            done => done,
        }
    }

    async fn remove_one(&self, id: &str, what: Closing, sure: Sure, by: &Asker) -> Result<Removal> {
        let dir = self.conversation_folder(id)?;
        own_folder(&dir)?;
        // A commit or a push reads the copy and the conversation's folder.
        if sure.sure.is_some() && crate::outward::step_runs(&dir) {
            return Err(Error::Conflict(
                "a commit or a push of this conversation still runs. Wait for its end".to_owned(),
            ));
        }
        let conversation = self.conversation(id)?;
        let asked = conversation.summary.closing;
        // It was decided before, and not finished. Who asks what became of it hears what stayed.
        if asked == Some(what) && (what == Closing::Delete || !is_without_copy(&dir)) {
            return self.finish_within(id, what, Some(by.clone())).await;
        }
        if asked.is_some() && what == Closing::RemoveCopy {
            return Err(Error::Conflict(
                "its copy was removed already, or it is being deleted".to_owned(),
            ));
        }
        if let Some(state) = conversation.summary.state
            && matches!(state, talk::State::Working | talk::State::Asking)
        {
            let state = state_name(state);
            let message = format!("this conversation is {state}, so stop it first");
            return Err(Error::Conflict(message));
        }
        // A folder that Flab can't read can still be deleted.
        if conversation.more.is_none() {
            if what == Closing::RemoveCopy {
                let message = "Flab can't read this conversation, so it can only delete all of it";
                return Err(Error::Conflict(message.to_owned()));
            }
            return self
                .remove_unreadable(id, &dir, conversation, sure, by)
                .await;
        }

        // Before the look, so that whatever is said from here on is noticed.
        let said = dir.join("said.jsonl");
        let length = fs::metadata(&said).map_err(at(&said))?.len();
        let (loses, seen) = self.loses(id, &dir, &conversation, what).await?;
        let token = token_of(what, length, &seen, &loses);
        let ask = |changed: bool| Removal {
            sure: Some(token.clone()),
            loses: Some(loses.clone()),
            changed,
            ..Removal::default()
        };
        match &sure.sure {
            None => return Ok(ask(false)),
            Some(given) if *given != token => return Ok(ask(true)),
            Some(_) => {}
        }
        let line = match what {
            Closing::Delete => What::Delete {},
            Closing::RemoveCopy => What::RemoveCopy {},
        };
        let (folder, asker) = (dir.clone(), by.clone());
        let said =
            tokio::task::spawn_blocking(move || talk::say_unchanged(&folder, &asker, length, line));
        let said = said
            .await
            .map_err(|error| Error::Failed(error.to_string()))??;
        if said.is_none() {
            let (loses, seen) = self.loses(id, &dir, &conversation, what).await?;
            let length = fs::metadata(dir.join("said.jsonl")).map_or(0, |about| about.len());
            return Ok(Removal {
                sure: Some(token_of(what, length, &seen, &loses)),
                loses: Some(loses),
                changed: true,
                ..Removal::default()
            });
        }
        self.finish_within(id, what, Some(by.clone())).await
    }

    /// Goes on with it in a task of its own, so that it ends however the request does.
    async fn finish_within(&self, id: &str, what: Closing, by: Option<Asker>) -> Result<Removal> {
        let (core, id) = (self.clone(), id.to_owned());
        let finishing = tokio::spawn(async move { core.finish(&id, what, by).await });
        match tokio::time::timeout(PATIENCE, finishing).await {
            Ok(done) => done.map_err(|error| Error::Failed(error.to_string()))?,
            Err(_) => Ok(Removal {
                going_on: true,
                ..Removal::default()
            }),
        }
    }

    async fn remove_unreadable(
        &self,
        id: &str,
        dir: &Path,
        conversation: Conversation,
        sure: Sure,
        by: &Asker,
    ) -> Result<Removal> {
        let loses = Loses {
            title: conversation.summary.title,
            size: size_of(dir),
            ..Loses::default()
        };
        let token = token_of(Closing::Delete, 0, &[], &loses);
        if sure.sure.as_ref() != Some(&token) {
            return Ok(Removal {
                changed: sure.sure.is_some(),
                sure: Some(token),
                loses: Some(loses),
                ..Removal::default()
            });
        }
        let Some(lock) = talk::hold(dir)? else {
            let message = "a runner still works on it. Try again in a moment";
            return Err(Error::Conflict(message.to_owned()));
        };
        let kept = "Flab couldn't read which session the engine has".to_owned();
        // Written first, because nothing in the folder says that it was decided.
        self.log_deleted(id, Some(by.clone()), true, false)?;
        hide(&self.conversations_dir(), id)?;
        drop(lock);
        self.delete_rest(id, Some(by.clone()), Some(kept), false)
            .await
    }

    /// What would be lost, and what else decides whether the person saw the state that is removed.
    async fn loses(
        &self,
        id: &str,
        dir: &Path,
        conversation: &Conversation,
        what: Closing,
    ) -> Result<(Loses, Vec<String>)> {
        let mut loses = Loses {
            title: conversation.summary.title.clone(),
            size: size_of(dir),
            ..Loses::default()
        };
        let mut seen = Vec::new();
        let (messages, answers, entries) = self.entry_index()?.counts(dir, id)?;
        seen.push(entries.to_string());
        let details = conversation.more.as_ref().expect("it could be read");
        loses.messages = messages + details.waiting.len() as u64;
        loses.answers = answers;
        let branches = details.branches.iter();
        loses.branches = branches
            .filter_map(|one| Some(one.branch.as_ref()?.name.clone()))
            .collect();
        for branch in crate::outward::committed_to(dir) {
            if !loses.branches.contains(&branch) {
                loses.branches.push(branch);
            }
        }
        // Not in the `for` itself, which would hold the index for as long as it goes on.
        let works = self.index()?.plain_works()?;
        for work in works {
            let source = work.source.as_ref();
            if source.is_some_and(|one| one.kind == crate::next::KIND && one.id == id) {
                loses.work += 1;
                let runs = self.index()?.runs(None, Some(&work.reference.id))?;
                loses.runs += runs.len() as u64;
            }
        }

        if details.place == Place::Empty {
            let (names, more, unsure, sum) = own_files(&dir.join("files"));
            loses.own_files = names;
            loses.more_own_files = more;
            loses.own_unsure = unsure;
            seen.push(sum);
        }

        let is_copy = matches!(details.place, Place::Copy { .. });
        if what == Closing::Delete {
            let its_own: &[&str] = match details.place {
                Place::Copy { .. } => &["worktree", "repo.git"],
                Place::Empty => &["files"],
                Place::Folder { .. } => &[],
            };
            let sessions = talk::inspect(dir)?.sessions;
            let (names, more, unsure, sum) = others(dir, its_own, &sessions);
            loses.others = names;
            loses.more_others = more;
            loses.own_unsure = loses.own_unsure.take().or(unsure);
            seen.push(sum);
        }

        // A removal of the copy that stopped half way has moved it.
        let moved = dir.join(REMOVING);
        let is_moved = ["worktree", "repo.git"]
            .iter()
            .any(|name| may_be_there(&moved.join(name)));
        let from = match copy_removed(dir) {
            None if is_moved => moved.as_path(),
            _ => dir,
        };
        let has_files = copy_removed(dir).is_none() && may_be_there(&from.join("worktree"));
        // Its repository has commits also when its files are gone.
        let has_repository = what == Closing::Delete && may_be_there(&from.join("repo.git"));
        if is_copy && (has_files || has_repository) {
            let looked = talk::copy_look_in(dir, from).await;
            let mut copy = match looked {
                Ok(Some(look)) => {
                    seen.push(look.tree);
                    seen.extend(look.ignored.iter().cloned());
                    seen.push(look.more_ignored.to_string());
                    let files = look.files.into_iter().map(|file| CopyChange {
                        path: file.path,
                        change: file.change,
                        private: file.private,
                    });
                    LosesCopy {
                        files: files.collect(),
                        more_files: look.more_files,
                        ignored: look.ignored,
                        more_ignored: look.more_ignored,
                        ..LosesCopy::default()
                    }
                }
                Ok(None) => LosesCopy {
                    problem: Some("its files aren't there any more".to_owned()),
                    ..LosesCopy::default()
                },
                // Deleting loses all of it anyway. Removing the copy promises to keep the changes.
                Err(error) if what == Closing::Delete => LosesCopy {
                    problem: Some(error.to_string()),
                    ..LosesCopy::default()
                },
                Err(error) => {
                    return Err(Error::Conflict(format!(
                        "Flab can't keep the changes of this copy, so it doesn't remove it: {error}"
                    )));
                }
            };
            if let Some(unkept) = talk::unkept(dir, from).await? {
                seen.extend(unkept.hashes.iter().cloned());
                seen.push(serde_json::to_string(&unkept).expect("it is valid JSON"));
                copy.unkept = unkept;
            }
            loses.copy = Some(copy);
        } else if what == Closing::RemoveCopy {
            let message = "there is no private copy";
            return Err(Error::Conflict(message.to_owned()));
        }
        if what == Closing::RemoveCopy {
            if !details.waiting.is_empty() {
                let message = "a message waits to be sent, so take it back first";
                return Err(Error::Conflict(message.to_owned()));
            }
            loses.size = ["worktree", "repo.git", talk::TREES]
                .iter()
                .map(|name| size_of(&from.join(name)))
                .sum();
        }
        Ok((loses, seen))
    }

    /// Does what was decided, as far as it isn't done.
    async fn finish(&self, id: &str, what: Closing, by: Option<Asker>) -> Result<Removal> {
        match self.finish_one(id, what, by.clone()).await {
            // Somebody else was faster, such as a look at the list that finished it.
            Err(_)
                if what == Closing::Delete && !may_be_there(&self.conversations_dir().join(id)) =>
            {
                self.delete_rest(id, by, None, false).await
            }
            done => done,
        }
    }

    async fn finish_one(&self, id: &str, what: Closing, by: Option<Asker>) -> Result<Removal> {
        let all = self.conversations_dir();
        let dir = all.join(id);
        let going_on = || {
            Ok(Removal {
                going_on: true,
                ..Removal::default()
            })
        };
        let deadline = Instant::now() + PATIENCE;
        let mut tries = 0;
        let mut given_up = None;
        // Until no runner works on it, and the engine was asked.
        let lock = loop {
            if fs::symlink_metadata(&dir).is_err() {
                return match what {
                    Closing::Delete => self.delete_rest(id, by, None, false).await,
                    Closing::RemoveCopy => Err(Error::NotFound(format!(
                        "there is no conversation {id:?} any more"
                    ))),
                };
            }
            own_folder(&dir)?;
            if let Some(lock) = talk::hold(&dir)? {
                let pending = talk::forgetting(&dir)?.pending;
                if what == Closing::Delete && pending && given_up.is_none() {
                    drop(lock);
                    if tries == TRIES {
                        given_up = Some("nobody could ask the engine".to_owned());
                    } else {
                        tries += 1;
                        let args = ["talk", "--idle", "0"];
                        let begun = runner::launch(&self.shared.runner, &dir, &args, "").await;
                        if let Err(error) = begun {
                            given_up = Some(format!("Flab couldn't ask the engine: {error}"));
                        }
                    }
                    continue;
                }
                break lock;
            }
            if Instant::now() > deadline {
                return going_on();
            }
            sleep(Duration::from_millis(20)).await;
        };
        match what {
            Closing::RemoveCopy => {
                let left = self.finish_copy(&dir, by).await?;
                drop(lock);
                Ok(Removal {
                    done: true,
                    left,
                    ..Removal::default()
                })
            }
            Closing::Delete => {
                let engine = talk::forgetting(&dir)?;
                // One that was asked may have deleted it, so nothing says that it didn't.
                let given_up = given_up.filter(|_| !engine.unknown);
                let kept = engine.kept.or(given_up);
                // What it says is needed when the folder has its new name.
                let by = deleter(&dir).or(by);
                hide(&all, id)?;
                drop(lock);
                self.delete_rest(id, by, kept, engine.unknown).await
            }
        }
    }

    /// Moves the copy and its repository away, makes the patch from there, and removes them when
    /// the patch is safe. Returns what couldn't be removed.
    async fn finish_copy(&self, dir: &Path, by: Option<Asker>) -> Result<Vec<Left>> {
        let from = dir.join(REMOVING);
        // Its file says that the patch is finished, so it is never made again.
        if copy_removed(dir).is_none() {
            // What something writes there from now on isn't part of it.
            let moved = remove::move_into(dir, "worktree", REMOVING)?;
            remove::move_into(dir, "repo.git", REMOVING)?;
            // They borrow from the copy, and what they keep is in the patch.
            remove::move_into(dir, talk::TREES, REMOVING)?;
            let mut files = talk::keep_copy_diff(dir, &from, moved).await?;
            if files.is_none() {
                files = fs::metadata(dir.join(talk::KEPT_DIFF))
                    .ok()
                    .map(|about| usize::from(about.len() > 0));
            }
            remove::file(dir, "branch.diff")?;
            let removed = CopyRemoved {
                at: Timestamp::now(),
                by: deleter(dir).or(by),
                files,
                left: Vec::new(),
                unfinished: false,
            };
            let json = serde_json::to_vec(&removed).expect("it is valid JSON");
            write_whole(dir, COPY_REMOVED, &json)?;
        }
        let mut left = Vec::new();
        for name in ["worktree", "repo.git", talk::TREES] {
            for mut one in remove::folder_in(dir, REMOVING, name)? {
                one.path = format!("{REMOVING}/{name}/{}", one.path);
                left.push(one);
            }
        }
        if left.is_empty() {
            left = remove::folder(dir, REMOVING)?;
        }
        if let Some(mut removed) = copy_removed(dir)
            && removed.left != left
        {
            removed.left = left.clone();
            let json = serde_json::to_vec(&removed).expect("it is valid JSON");
            write_whole(dir, COPY_REMOVED, &json)?;
        }
        // So that the list and the page hear of it.
        drop(self.index()?);
        Ok(left)
    }

    /// [`Self::finish_deleted`], after whoever else is at it. The page hears once how a press
    /// ended, so the answer is not that it goes on when it's about to be done.
    async fn delete_rest(
        &self,
        id: &str,
        by: Option<Asker>,
        kept: Option<String>,
        unknown: bool,
    ) -> Result<Removal> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let removal = self.finish_deleted(id, by.clone(), kept.clone(), unknown)?;
            if !removal.going_on || Instant::now() > deadline {
                return Ok(removal);
            }
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// The rest of a deletion, once the folder has its other name. Every step can be done again.
    fn finish_deleted(
        &self,
        id: &str,
        by: Option<Asker>,
        kept: Option<String>,
        unknown: bool,
    ) -> Result<Removal> {
        let name = format!("{DELETING}{id}");
        let all = self.conversations_dir();
        let dir = all.join(&name);
        let done = |engine_kept, engine_unknown, left| Removal {
            done: true,
            engine_kept,
            engine_unknown,
            left,
            ..Removal::default()
        };
        if fs::symlink_metadata(&dir).is_err() {
            return Ok(done(kept, unknown, Vec::new()));
        }
        // A conversation with that id is there, so this isn't what is left of deleting it.
        if fs::symlink_metadata(all.join(id)).is_ok() {
            return Ok(Removal::default());
        }
        own_folder(&dir)?;
        let lock = File::open(&dir).map_err(at(&dir))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Ok(Removal {
                    going_on: true,
                    ..Removal::default()
                });
            }
            Err(TryLockError::Error(error)) => return Err(at(&dir)(error)),
        }
        let said = talk::said(&dir).unwrap_or_default();
        let decided = said.iter().any(|one| matches!(one.what, What::Delete {}));
        // Only what Flab's own record says was decided. Once the files begin to go, the journal
        // says it.
        if !decided && !self.deleted_is_logged(id)? {
            return Ok(Removal::default());
        }
        let before: Stayed = fs::read(dir.join(LEFT))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        let engine = talk::forgetting(&dir).unwrap_or_default();
        let unknown = unknown || engine.unknown || before.engine_unknown;
        let kept = kept.or(engine.kept).or(before.engine_kept);
        let by = deleter(&dir).or(by);
        self.log_deleted(id, by, kept.is_some(), unknown)?;
        self.forget_conversation(id)?;
        forget_maker(self.data(), id);
        forget_ids_of(self, id);
        // All that Flab wrote goes first, which is all of the text, so that it is gone also if
        // something else stays. What doesn't go here is said below.
        remove_text(&all, &name);
        forget_draft(self, id);
        // It has no text, so a deletion doesn't wait for it.
        if let Err(error) = self.forget_attention(id) {
            eprintln!("flab: what you did with conversation {id} isn't forgotten: {error}");
        }
        let left = remove::folder(&all, &name)?;
        if !left.is_empty() {
            let stayed = Stayed {
                left: left.clone(),
                engine_kept: kept.clone(),
                engine_unknown: unknown,
            };
            let json = serde_json::to_vec(&stayed).expect("it is valid JSON");
            write_whole(&dir, LEFT, &json)?;
        }
        Ok(done(kept, unknown, left))
    }

    /// What couldn't be removed, of deleted conversations and of removed copies.
    pub(crate) fn left_over(&self, listed: &[ConversationSummary]) -> Result<Vec<LeftOver>> {
        let all = self.conversations_dir();
        let mut found = Vec::new();
        for entry in fs::read_dir(&all).map_err(at(&all))? {
            let entry = entry.map_err(at(&all))?;
            let name = entry.file_name();
            let Some(id) = name.to_str().and_then(|name| name.strip_prefix(DELETING)) else {
                continue;
            };
            let folder = entry.path();
            let stayed = fs::read(folder.join(LEFT)).ok();
            let stayed: Option<Stayed> = stayed.and_then(|json| serde_json::from_slice(&json).ok());
            if let Some(Stayed { left, .. }) = stayed {
                let id = id.to_owned();
                found.push(LeftOver { id, folder, left });
            }
        }
        for one in listed {
            let folder = all.join(&one.reference.id);
            if one.closing == Some(Closing::RemoveCopy)
                && let Some(removed) = copy_removed(&folder)
                && !removed.left.is_empty()
            {
                found.push(LeftOver {
                    id: one.reference.id.clone(),
                    folder,
                    left: removed.left,
                });
            }
        }
        Ok(found)
    }

    /// Takes every word of it out of Flab's databases, also out of their free pages.
    fn forget_conversation(&self, id: &str) -> Result<()> {
        // This notices that its folder isn't there.
        self.index()?.vacuum()?;
        self.entry_index()?.forget(&[id.to_owned()])?;
        self.search_index()?.forget(id)
    }

    /// Finishes what was decided and not done, for example because Flab was stopped. Call it before
    /// showing conversations.
    pub async fn finish_removals(&self) -> Result<()> {
        let all = self.conversations_dir();
        for entry in fs::read_dir(&all).map_err(at(&all))? {
            let name = entry.map_err(at(&all))?.file_name();
            let Some(id) = name.to_str().and_then(|name| name.strip_prefix(DELETING)) else {
                continue;
            };
            // The press that is being worked on finishes it, and says how it ended.
            if self.pressed(|all| all.contains(id)) || !self.retries().is_due(id, Instant::now()) {
                continue;
            }
            let done = self.finish_deleted(id, None, None, false);
            self.retries().tried(id, done.is_ok(), Instant::now());
            if let Err(error) = done {
                eprintln!("flab: conversation {id} isn't deleted yet: {error}");
            }
        }
        let open: Vec<_> = self
            .index()?
            .conversations()?
            .into_iter()
            .filter_map(|one| Some((one.reference.id, one.closing?)))
            .collect();
        for (id, what) in open {
            let dir = all.join(&id);
            if what == Closing::RemoveCopy && is_without_copy(&dir) {
                continue;
            }
            // One that somebody else finishes right now is left to them.
            if what == Closing::RemoveCopy && !matches!(talk::has_runner(&dir), Ok(false)) {
                continue;
            }
            if self.pressed(|all| all.contains(&id)) || !self.retries().is_due(&id, Instant::now())
            {
                continue;
            }
            let done = self.finish_within(&id, what, None).await;
            self.retries().tried(&id, done.is_ok(), Instant::now());
            if let Err(error) = done {
                eprintln!("flab: the removal in conversation {id} isn't done: {error}");
            }
        }
        Ok(())
    }

    fn retries(&self) -> MutexGuard<'_, Retries> {
        // Nothing in here is left half changed.
        let retries = self.shared.retries.lock();
        retries.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether there is something to finish, at the cost of one look at the folder.
    pub fn has_removals(&self) -> bool {
        let dir = self.conversations_dir();
        let hidden = fs::read_dir(&dir).into_iter().flatten().flatten();
        let deleting = |name: PathBuf| {
            name.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(DELETING))
        };
        if hidden.map(|entry| entry.path()).any(deleting) {
            return true;
        }
        let list = self.index().and_then(|index| index.conversations());
        list.is_ok_and(|all| {
            all.iter().any(|one| match one.closing {
                Some(Closing::Delete) => true,
                Some(Closing::RemoveCopy) => !is_without_copy(&dir.join(&one.reference.id)),
                None => false,
            })
        })
    }
}

/// Whether nothing is left to do for removing the copy.
fn is_without_copy(dir: &Path) -> bool {
    copy_removed(dir).is_some() && !is_removing(dir)
}

/// Who decided it, from the conversation itself.
fn deleter(dir: &Path) -> Option<Asker> {
    let said = talk::said(dir).ok()?.into_iter().rev();
    let asked = said
        .into_iter()
        .find(|one| matches!(one.what, What::Delete {} | What::RemoveCopy {}))?;
    asked.by
}

/// Says which state the person saw.
fn token_of(what: Closing, length: u64, seen: &[String], loses: &Loses) -> String {
    // Without the size, which changes with logs.
    let stays = (what, length, seen, loses.work, loses.runs, &loses.branches);
    let json = serde_json::to_vec(&stays).expect("it is valid JSON");
    let hash = Sha256::digest(json);
    hash.iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flab with a deletion of "one" that was decided and has got as far as the hidden folder.
    fn half_deleted() -> (tempfile::TempDir, Core, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), Vec::new()).unwrap();
        let hidden = core.conversations_dir().join(format!("{DELETING}one"));
        fs::create_dir_all(&hidden).unwrap();
        core.log_deleted("one", None, false, false).unwrap();
        (dir, core, hidden)
    }

    #[test]
    fn what_flab_wrote_is_not_named_and_what_a_person_has_beside_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let session = "8b0f4c1e-7a2d-4f55-9a1b-0c3d5e7f9a1b".to_owned();
        let sessions = [session.clone()];
        let hash = "4a95955a1dd521ae".repeat(4);
        let mark = "0f".repeat(32);
        let tally = r#"{"tokens":[1,2,3,4],"cost":0.5}"#;
        let changed = r#"{"at":"2026-01-01T00:00:00Z","type":"works_on.changed","work":"w1"}"#;
        let shown =
            r#"{"at":"2026-01-01T00:00:00Z","type":"tool.put_away","tool":"t","revision":1}"#;
        let note = "listed-4a95955a1dd521ae";
        let cost = format!("claude-{session}.json");
        let write = |name: &str, content: &str| fs::write(dir.join(name), content).unwrap();
        write("agent.json", &format!(r#"{{"key_sha256":"{hash}"}}"#));
        let flabs = [
            (note, mark.clone()),
            (cost.as_str(), tally.to_owned()),
            (works_on::FILE, format!("{changed}\n")),
            (SHOWN_FILE, format!("{shown}\n")),
        ];
        for (name, content) in &flabs {
            write(name, content);
        }
        let (names, more, unsure, sum) = others(dir, &[], &sessions);
        assert_eq!(
            (names, more, unsure, sum.as_str()),
            (Vec::new(), 0, None, "")
        );

        // The same content under a name that only looks like it.
        let similar = [
            ("listed-4a95955a1dd521af", mark.clone()),
            ("listed-4a95955a1dd521ae.txt", mark.clone()),
            ("claude-notes.json", tally.to_owned()),
            (
                "claude-00000000-0000-4000-8000-000000000000.json",
                tally.to_owned(),
            ),
            ("works_on.json", format!("{changed}\n")),
        ];
        for (name, content) in &similar {
            write(name, content);
        }
        let (names, ..) = others(dir, &[], &sessions);
        let mut wanted: Vec<_> = similar.iter().map(|(name, _)| *name).collect();
        wanted.sort_unstable();
        assert_eq!(names, wanted);
        for (name, _) in &similar {
            fs::remove_file(dir.join(name)).unwrap();
        }

        // The right name, and something else in it.
        for (name, _) in &flabs {
            write(name, "Buy milk\n");
        }
        let (names, _, _, sum) = others(dir, &[], &sessions);
        let mut wanted: Vec<_> = flabs.iter().map(|(name, _)| *name).collect();
        wanted.sort_unstable();
        assert_eq!(names, wanted);
        assert!(!sum.is_empty());

        // A link in its place is never followed.
        let away = tempfile::tempdir().unwrap();
        fs::write(away.path().join("mark"), &mark).unwrap();
        for (name, _) in &flabs {
            fs::remove_file(dir.join(name)).unwrap();
        }
        std::os::unix::fs::symlink(away.path().join("mark"), dir.join(note)).unwrap();
        assert_eq!(others(dir, &[], &sessions).0, [note]);
    }

    #[tokio::test]
    async fn a_press_answers_when_whoever_else_finishes_the_deletion_has() {
        let (_dir, core, hidden) = half_deleted();
        // Somebody else is in the middle of it.
        let other = File::open(&hidden).unwrap();
        other.try_lock().unwrap();
        let again = core.clone();
        let press = tokio::spawn(async move { again.finish("one", Closing::Delete, None).await });
        // It runs until it waits or answers.
        tokio::task::yield_now().await;
        assert!(!press.is_finished(), "it answered while another was at it");
        drop(other);
        assert!(press.await.unwrap().unwrap().done);
        assert!(!hidden.exists());
    }

    #[tokio::test]
    async fn a_look_leaves_alone_what_a_press_is_working_on() {
        let (_dir, core, hidden) = half_deleted();
        let pressed = Pressed::new(&core, "one").unwrap();
        core.finish_removals().await.unwrap();
        assert!(hidden.exists());
        drop(pressed);
        core.finish_removals().await.unwrap();
        assert!(!hidden.exists());
    }

    /// Writes what a person allowed a connection, by the names of the entries, and gives the file.
    fn allowed(core: &Core, connection: &str, entries: &[&str]) -> PathBuf {
        let approval = serde_json::json!({
            "content": "c",
            "folder": "/connections",
            "shown": { "entry": "", "files": {} },
            "at": "2026-01-01T00:00:00Z",
            "by": { "who": "person" },
        });
        let all: HashMap<_, _> = entries.iter().map(|name| (*name, &approval)).collect();
        let folder = core.data().join("approvals/connections");
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("{connection}.json"));
        fs::write(&path, serde_json::to_vec(&all).unwrap()).unwrap();
        path
    }

    fn entries_in(path: &Path) -> Vec<String> {
        let all: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let mut names: Vec<_> = all.as_object().unwrap().keys().cloned().collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn a_yes_to_the_ids_of_a_conversation_goes_with_it_and_every_other_one_stays() {
        let (_dir, core, hidden) = half_deleted();
        // The names are ids too, so one can begin with another.
        let others = ["get", "ids", "ids/on", "ids/one-more", "ids/other", "one"];
        let first = allowed(&core, "first", &[&others[..], &["ids/one"]].concat());
        let second = allowed(&core, "second", &["ids/one"]);
        let without = allowed(&core, "without", &others);
        let before = fs::read(&without).unwrap();
        // As after a deletion that was interrupted.
        core.finish_removals().await.unwrap();
        assert!(!hidden.exists());
        assert_eq!(entries_in(&first), others);
        assert!(entries_in(&second).is_empty());
        assert_eq!(fs::read(&without).unwrap(), before, "it was written again");
    }

    #[tokio::test]
    async fn a_deletion_ends_also_if_what_was_allowed_cannot_be_read() {
        let (_dir, core, hidden) = half_deleted();
        let good = allowed(&core, "good", &["ids/one", "ids/other"]);
        let folder = good.parent().unwrap();
        fs::write(folder.join("broken.json"), "{ \"ids/one\": ").unwrap();
        fs::create_dir(folder.join("folder.json")).unwrap();
        core.finish_removals().await.unwrap();
        assert!(!hidden.exists());
        assert_eq!(entries_in(&good), ["ids/other"]);
        let broken = fs::read_to_string(folder.join("broken.json")).unwrap();
        assert_eq!(broken, "{ \"ids/one\": ");
        assert!(folder.join("folder.json").is_dir());

        // Nor if the folder isn't one.
        let (_dir, core, hidden) = half_deleted();
        fs::create_dir_all(core.data().join("approvals")).unwrap();
        fs::write(core.data().join("approvals/connections"), "").unwrap();
        core.finish_removals().await.unwrap();
        assert!(!hidden.exists());
    }

    #[test]
    fn the_text_goes_on_its_own_before_everything_else() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("one");
        fs::create_dir_all(folder.join("engine")).unwrap();
        fs::create_dir_all(folder.join("worktree")).unwrap();
        fs::create_dir_all(folder.join("trees.git/objects")).unwrap();
        fs::create_dir_all(folder.join("pictures")).unwrap();
        let text = [
            "said.jsonl",
            "events.jsonl",
            "conversation.json",
            "engine/1.log",
            "removed-copy.diff",
            "trees.git/objects/one",
            "pictures/one.png",
        ];
        for file in text.iter().chain(&["worktree/theirs"]) {
            fs::write(folder.join(file), "text").unwrap();
        }
        remove_text(dir.path(), "one");
        for file in text {
            assert!(!folder.join(file).exists(), "{file}");
        }
        assert!(folder.join("worktree/theirs").is_file());
    }

    #[test]
    fn a_removal_that_fails_is_tried_again_after_longer_and_longer_pauses() {
        let (mut retries, mut now) = (Retries::default(), Instant::now());
        assert!(retries.is_due("a", now));
        let mut waits = Vec::new();
        for _ in 0..12 {
            retries.tried("a", false, now);
            let mut wait = Duration::ZERO;
            while !retries.is_due("a", now + wait) {
                wait += Duration::from_secs(1);
            }
            waits.push(wait.as_secs());
            now += wait;
        }
        assert_eq!(waits, [2, 4, 8, 16, 32, 64, 128, 256, 512, 600, 600, 600]);
        // Another one doesn't wait for it, and one that worked waits no more.
        retries.tried("a", false, now);
        assert!(retries.is_due("b", now));
        retries.tried("a", true, now);
        assert!(retries.is_due("a", now));
    }
}

/// How long after the first failure a removal is tried again, and the longest that it then waits.
const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(10 * 60);

/// When each removal that failed is tried again. A page asks for the list often, so without this
/// one that can't be done would be tried without an end.
#[derive(Debug, Default)]
pub(crate) struct Retries(HashMap<String, (Instant, Duration)>);

impl Retries {
    fn is_due(&self, id: &str, now: Instant) -> bool {
        self.0.get(id).is_none_or(|(next, _)| now >= *next)
    }

    fn tried(&mut self, id: &str, done: bool, now: Instant) {
        if done {
            self.0.remove(id);
            return;
        }
        let wait = self.0.get(id).map_or(FIRST_WAIT, |(_, wait)| {
            wait.saturating_mul(2).min(LONGEST_WAIT)
        });
        self.0.insert(id.to_owned(), (now + wait, wait));
    }
}
