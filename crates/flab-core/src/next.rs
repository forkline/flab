//! "Next step": from a conversation to a work item, a branch or a run. See
//! `docs/decisions/0057-the-field-is-flabs.md#next-step-makes-work`.
//!
//! Everything that makes something begins with [`may_talk`]: a person pressed Flab's own button. No
//! tool and no agent gets here, and nothing that an engine wrote does.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use flab_runner::asker::Asker;
use flab_runner::run::Branch;
use flab_runner::talk::{self, Became, CopyLook, Place, State, What};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::conversations::may_talk;
use crate::model::{Ref, Source, Wrote};
use crate::work_file::{CREATED, Line};
use crate::{Core, Error, NewRun, Result};

/// What Flab asks the engine for, when a person wants it to write the text.
pub const ASK_FOR_SUMMARY: &str = "Write a short summary of this conversation for whoever does the \
    work next: the goal, what was decided, and what is still open. At most 200 words. Answer with \
    the summary only, and don't change any file.";
/// What Flab asks the engine for, when a person wants it to write a note of a product.
pub const ASK_FOR_NOTE: &str = "Write a note about this product for whoever works on it later: what \
    you learned or what was decided here that isn't obvious from the code, and why. At most 200 \
    words of Markdown. Leave out what only matters to this conversation. Answer with the note only, \
    and don't change any file.";
/// The kind of the source of a work item that came from a conversation.
pub const KIND: &str = "flab/conversation";
/// As much of each of the two texts that Flab puts together, and of the engine's summary, in
/// characters.
const PART: usize = 8_000;
const LONGEST_TITLE: usize = 200;
const LONGEST_TEXT: usize = 100_000;
/// A branch is a matter of seconds. After this, asking again is the way on.
const BRANCH_WAIT: Duration = Duration::from_secs(60);

/// What the form begins with, and what a private copy holds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NextLook {
    /// The title of the conversation.
    pub title: String,
    /// Your first message and the engine's last answer, each under its heading.
    pub text: String,
    /// The engine's last answer alone, which a note of a product begins with.
    pub answer: String,
    /// Missing without a private copy.
    pub copy: Option<CopyLook>,
    /// Working copies that the engine made beside it, which the branch doesn't have.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<talk::Elsewhere>,
    /// Why Flab can't take anything out of the copy, such as a repository inside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_problem: Option<String>,
    /// Why nothing can be made out of the copy right now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy: Option<String>,
}

/// Work of which only one runs at a time. Whoever asks while it runs gets the result of the next
/// run, which all who wait for it share, so requests don't pile up, and none gets what was found
/// before it asked.
#[derive(Debug, Default)]
pub(crate) struct OneAtATime<T> {
    /// What the last run found, and its number.
    last: tokio::sync::Mutex<Option<(u64, T)>>,
    begun: AtomicU64,
}

impl<T: Clone> OneAtATime<T> {
    async fn get(&self, work: impl Future<Output = T>) -> T {
        let asked = self.begun.load(Ordering::SeqCst);
        let mut last = self.last.lock().await;
        if let Some((number, found)) = &*last
            && *number > asked
        {
            return found.clone();
        }
        let number = self.begun.fetch_add(1, Ordering::SeqCst) + 1;
        let found = work.await;
        *last = Some((number, found.clone()));
        found
    }
}

/// What the private copy of a conversation holds that no branch has, which the line at the field
/// says. All zero and empty without a copy, and if there is nothing to keep.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct InCopy {
    /// Those that a branch made now would have.
    pub files: usize,
    pub added: u64,
    pub removed: u64,
    /// The person's repository has a branch that was made from the copy, with less than this.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partly: bool,
    /// Why no branch can be made of the copy as it is, so that something in it can't be kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked: Option<String>,
    /// Why it isn't known whether a branch has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsure: Option<String>,
    /// The engine works, so nothing is counted.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub works: bool,
    /// Why it isn't known. This is never the same as nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// How far the engine is with the summary that was asked for.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Summary {
    /// The message waits for the end of the turn.
    Waiting,
    Working,
    Done {
        /// The engine's words. A proposal, and data from outside.
        text: String,
    },
    Failed {
        reason: String,
    },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSummary {
    /// The same one for the same press, so that asking again sends one message.
    pub key: String,
    /// The text is for a note of a product, and not for work.
    #[serde(default)]
    pub note: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Asked {
    /// The id of the message that asks for it.
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Make {
    Work,
    /// A work item, and then a run for it.
    Run,
    /// A branch out of the private copy, without a run.
    Branch,
}

/// Where a run or a branch starts from, as the person saw it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum From {
    /// This commit of the product's repository.
    Commit { commit: String },
    /// What the private copy holds. `tree` is that of the look at it.
    Copy { tree: String },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewNext {
    pub make: Make,
    /// The first line of the work item, and the name of the branch.
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// Who wrote the text: what is saved says it.
    pub wrote: Wrote,
    #[serde(default)]
    pub product: Option<String>,
    /// For a run. By default, the one that the product names.
    #[serde(default)]
    pub factory: Option<String>,
    /// For a run and a branch.
    #[serde(default)]
    pub from: Option<From>,
    /// For a run, about the notes of the product.
    #[serde(default)]
    pub notes: crate::NewNotes,
    /// The same one for the same wish, so that asking again makes one thing.
    pub key: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Made {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<Ref>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<Ref>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<Branch>,
}

impl Core {
    /// What "Next step" shows. Changes nothing that a person has.
    pub async fn next_look(&self, id: &str) -> Result<NextLook> {
        let conversation = self.conversation(id)?;
        let dir = self.conversation_folder(id)?;
        let said = talk::said(&dir)?;
        let taken_back: Vec<_> = said
            .iter()
            .filter_map(|said| match &said.what {
                What::TakeBack { message } => Some(message.clone()),
                _ => None,
            })
            .collect();
        let first = said.into_iter().find_map(|said| match said.what {
            What::Message { text, .. } if !taken_back.contains(&said.id) => Some(text),
            _ => None,
        });
        let answer = self.main_entry(id, "answer", None, true)?;
        let answer = answer.map(|(_, text)| text);
        let alone = answer.as_deref().map(str::trim).map(shortened);
        let parts = [
            ("Your first message", first),
            ("The engine’s last answer", answer),
        ];
        let parts = parts.into_iter().filter_map(|(heading, text)| {
            let text = shortened(text?.trim());
            (!text.is_empty()).then(|| format!("## {heading}\n\n{text}"))
        });
        let works = matches!(
            conversation.summary.state,
            Some(State::Working | State::Asking)
        );
        let busy = works.then(|| {
            "The engine still works, so the copy can change. Wait until it has finished, or stop it."
                .to_owned()
        });
        // What is wrong with the copy stops only what would be made out of it.
        let (copy, copy_problem) = match works {
            true => (None, None),
            false => match talk::copy_look(&dir).await {
                Ok(copy) => (copy, None),
                Err(error) => (None, Some(error.to_string())),
            },
        };
        let title = conversation.summary.title;
        Ok(NextLook {
            title: title.chars().take(LONGEST_TITLE).collect(),
            text: parts.collect::<Vec<_>>().join("\n\n"),
            answer: alone.unwrap_or_default(),
            copy,
            elsewhere: talk::elsewhere(&dir),
            copy_problem,
            busy,
        })
    }

    /// Counts what the private copy holds, which reads every file of it. So it is only asked for
    /// the conversation that somebody looks at, and not for a list, and only one count of a
    /// conversation runs at a time. Stores nothing of what the files hold.
    pub async fn in_copy(&self, id: &str) -> Result<InCopy> {
        // Also so that no unknown name gets a place to wait.
        self.conversation(id)?;
        let one = self.counting(id);
        Ok(one.get(self.count_copy(id)).await)
    }

    async fn count_copy(&self, id: &str) -> InCopy {
        let failed = |error: String| InCopy {
            problem: Some(error),
            ..InCopy::default()
        };
        // Read now, after whatever was waited for.
        let summary = match self.conversation(id) {
            Ok(conversation) => conversation.summary,
            Err(error) => return failed(error.to_string()),
        };
        // `copy` is false as soon as somebody asked to remove it.
        if !summary.copy || summary.closing.is_some() {
            return InCopy::default();
        }
        if matches!(summary.state, Some(State::Working | State::Asking)) {
            return InCopy {
                works: true,
                ..InCopy::default()
            };
        }
        let dir = match self.conversation_folder(id) {
            Ok(dir) => dir,
            Err(error) => return failed(error.to_string()),
        };
        match talk::copy_held(&dir).await {
            Ok(held) => {
                let held = held.unwrap_or_default();
                InCopy {
                    files: held.files,
                    added: held.added,
                    removed: held.removed,
                    partly: held.partly,
                    blocked: held.blocked,
                    unsure: held.unsure,
                    ..InCopy::default()
                }
            }
            Err(error) => failed(error.to_string()),
        }
    }

    /// The first or last entry of the main agent of this type, with its number. After an entry, only
    /// those of the same turn.
    fn main_entry(
        &self,
        id: &str,
        kind: &str,
        after: Option<u64>,
        last: bool,
    ) -> Result<Option<(u64, String)>> {
        let dir = self.conversation_folder(id)?;
        self.entry_index()?.main_text(&dir, id, kind, after, last)
    }

    /// Sends a message that asks the engine for a summary. It is a message like any other.
    pub async fn ask_for_summary(&self, id: &str, new: NewSummary, by: &Asker) -> Result<Asked> {
        may_talk(by)?;
        check_key(&new.key)?;
        let key = format!("next-summary {}", new.key);
        let all = [What::Message {
            text: if new.note {
                ASK_FOR_NOTE.to_owned()
            } else {
                ASK_FOR_SUMMARY.to_owned()
            },
            along: Vec::new(),
        }];
        let said = self.say(id, Some(&key), &all, by).await?;
        let message = said.into_iter().next().map(|said| said.id);
        let message = message.ok_or_else(|| Error::Failed("nothing was written".to_owned()))?;
        self.after(id).await?;
        Ok(Asked { message })
    }

    pub fn summary(&self, id: &str, message: &str) -> Result<Summary> {
        let dir = self.conversation_folder(id)?;
        let failed = |reason: String| Ok(Summary::Failed { reason });
        match talk::became(&dir, message)? {
            Became::Waits(None) => Ok(Summary::Waiting),
            Became::Waits(Some(reason)) => failed(format!(
                "Flab can’t send the message, and it waits in the conversation: {reason}"
            )),
            Became::Works => Ok(Summary::Working),
            Became::Interrupted => failed("The turn was interrupted.".to_owned()),
            Became::Gone => failed("The message was taken back.".to_owned()),
            Became::Ended(reason) if reason != "end_turn" => {
                failed(format!("The engine didn’t finish: {reason}"))
            }
            Became::Ended(_) => {
                let entry = self.main_entry(id, "message", None, false)?;
                let asked = self.message_entry(id, message)?.or(entry.map(|(n, _)| n));
                let answer = match asked {
                    Some(n) => self.main_entry(id, "answer", Some(n), true)?,
                    None => None,
                };
                match answer.map(|(_, text)| shortened(text.trim())) {
                    Some(text) if !text.is_empty() => Ok(Summary::Done { text }),
                    _ => failed("The engine wrote nothing.".to_owned()),
                }
            }
        }
    }

    fn message_entry(&self, id: &str, message: &str) -> Result<Option<u64>> {
        let dir = self.conversation_folder(id)?;
        self.entry_index()?.message(&dir, id, message)
    }

    /// Makes what the person pressed the button for. Asking again with the same `key` makes nothing
    /// a second time.
    pub async fn next(&self, id: &str, new: NewNext, by: &Asker) -> Result<Made> {
        may_talk(by)?;
        check_key(&new.key)?;
        let title = new.title.trim();
        if title.is_empty() || title.contains(['\n', '\r']) || title.chars().count() > LONGEST_TITLE
        {
            return Err(Error::Invalid(format!(
                "the title is one line with 1 to {LONGEST_TITLE} characters"
            )));
        }
        if new.text.len() > LONGEST_TEXT {
            return Err(Error::Invalid("the text is too long".to_owned()));
        }
        let dir = self.conversation_folder(id)?;
        let place = talk::inspect(&dir)?.place;
        let mut made = Made::default();
        // The answer to an earlier press may have been lost, and the copy has changed since. Its
        // run is what this wish made.
        // Not in the `if`, which would hold the index while the run is read.
        let earlier = match new.make {
            Make::Run => self.index()?.run_of(&run_key(id, &new.key))?,
            _ => None,
        };
        if let Some(run) = earlier {
            let run = self.run(&run)?;
            made.work = Some(self.work_from(id, &new, title, by)?);
            // Its branch is that of a line of this wish. Another wish can have the same commit.
            let prefix = format!("next {} ", new.key);
            let lines = talk::said(&dir)?.into_iter();
            let lines: Vec<_> = lines
                .filter(|said| {
                    said.key
                        .as_ref()
                        .is_some_and(|key| key.starts_with(&prefix))
                })
                .map(|said| said.id)
                .collect();
            let branches = talk::inspect(&dir)?.branches.into_iter();
            made.branch = branches
                .filter(|one| lines.contains(&one.id))
                .filter_map(|one| one.branch)
                .find(|branch| Some(&branch.commit) == run.summary.commit.as_ref());
            made.run = Some(run.summary.reference);
            return Ok(made);
        }
        if new.make == Make::Branch {
            let Some(From::Copy { tree }) = &new.from else {
                return Err(Error::Invalid("a branch comes out of the copy".to_owned()));
            };
            made.branch = Some(self.branch_of(id, title, tree, &new.key, by).await?);
            return Ok(made);
        }

        // Everything that can be wrong with a run is found before anything is made.
        let run = if new.make == Make::Run {
            let start = self.check_run(&new, &place).await?;
            let look = crate::NewNotesLook {
                product: new.product.clone().unwrap_or_default(),
                work: None,
                text: format!("{title}\n\n{}", new.text),
                from: new.from.clone(),
                conversation: Some(id.to_owned()),
                factory: new.factory.clone(),
            };
            self.check_notes_of_run(&look, &new.notes).await?;
            Some(start)
        } else {
            None
        };
        let commit = match run {
            Some(Start::Commit(commit)) => Some(commit),
            Some(Start::Copy(tree)) => {
                let branch = self.branch_of(id, title, &tree, &new.key, by).await?;
                made.branch = Some(branch.clone());
                Some(branch.commit)
            }
            None => None,
        };
        let work = self.work_from(id, &new, title, by)?;
        made.work = Some(work.clone());
        if let Some(commit) = commit {
            let run = NewRun {
                work: Some(work.id),
                product: new.product.clone(),
                factory: new.factory.clone(),
                commit: Some(commit),
                notes: new.notes.clone(),
                key: Some(run_key(id, &new.key)),
                ..NewRun::default()
            };
            let run = self.start(run, by.clone()).await.map_err(|error| {
                Error::Failed(format!("the work item is there, but no run: {error}"))
            })?;
            made.run = Some(run.summary.reference);
        }
        Ok(made)
    }

    async fn check_run(&self, new: &NewNext, place: &Place) -> Result<Start> {
        let settings = self.settings()?;
        let product = new.product.as_deref();
        let product = product.ok_or_else(|| Error::Invalid("choose a `product`".to_owned()))?;
        let product = settings.product(product)?;
        let repository = settings.repository_of(&product)?;
        settings.factory(new.factory.as_deref(), &product).await?;
        match &new.from {
            Some(From::Commit { commit }) => {
                let commit = flab_runner::git::resolve(repository, commit).await?;
                Ok(Start::Commit(commit))
            }
            Some(From::Copy { tree }) => {
                let same = |path: &std::path::Path| path.canonicalize().ok();
                match place {
                    Place::Copy { repository: of, .. } if same(of) == same(repository) => {
                        Ok(Start::Copy(tree.clone()))
                    }
                    _ => Err(Error::Invalid(
                        "the copy of this conversation isn't one of the product's repository"
                            .to_owned(),
                    )),
                }
            }
            None => Err(Error::Invalid(
                "say where the run starts, `from`".to_owned(),
            )),
        }
    }

    /// The branch for this wish: the one that was asked for before, or a new one.
    async fn branch_of(
        &self,
        id: &str,
        title: &str,
        tree: &str,
        key: &str,
        by: &Asker,
    ) -> Result<Branch> {
        let dir = self.conversation_folder(id)?;
        let before = talk::said(&dir)?;
        // With the tree, because a branch of what the copy held before isn't what was asked for now.
        let prefix = format!("next {key} {tree} ");
        let tries: Vec<_> = before
            .into_iter()
            .filter(|said| {
                said.key
                    .as_ref()
                    .is_some_and(|key| key.starts_with(&prefix))
            })
            .collect();
        let report = talk::inspect(&dir)?;
        let failed = |line: &str| {
            report
                .branches
                .iter()
                .any(|one| one.id == line && one.failed.is_some())
        };
        let asked = tries.last().filter(|said| !failed(&said.id));
        let line = match asked {
            Some(said) => {
                let name = Some(title.to_owned());
                let tree = Some(tree.to_owned());
                if said.what != (What::Branch { name, tree }) {
                    return Err(Error::Conflict(
                        "this was already asked for with another title. Look again".to_owned(),
                    ));
                }
                said.id.clone()
            }
            None => {
                if matches!(report.state, State::Working | State::Asking) {
                    return Err(Error::Conflict(
                        "something works and could change the copy".to_owned(),
                    ));
                }
                let look = talk::copy_look(&dir).await;
                let look = look.map_err(|error| Error::Conflict(error.to_string()))?;
                let look = look.ok_or_else(|| {
                    Error::Conflict("this conversation has no private copy".to_owned())
                })?;
                if look.tree != tree {
                    return Err(Error::Conflict(
                        "the copy has changed since you looked at it. Look at it again".to_owned(),
                    ));
                }
                if look.files.is_empty() {
                    return Err(Error::Conflict(
                        "the copy has no changes, so there is nothing to make a branch of"
                            .to_owned(),
                    ));
                }
                let name = Some(title.to_owned());
                let key = format!("{prefix}{}", tries.len());
                let said = self
                    .say(
                        id,
                        Some(&key),
                        &[What::Branch {
                            name,
                            tree: Some(tree.to_owned()),
                        }],
                        by,
                    )
                    .await?;
                said.into_iter()
                    .next()
                    .map(|said| said.id)
                    .ok_or_else(|| Error::Failed("nothing was written".to_owned()))?
            }
        };
        self.after(id).await?;
        let waited = tokio::time::Instant::now();
        let branch = loop {
            let report = talk::inspect(&dir)?;
            let asked = report.branches.into_iter().find(|one| one.id == line);
            if let Some(asked) = asked {
                if let Some(branch) = asked.branch {
                    break branch;
                }
                if let Some(reason) = asked.failed {
                    return Err(Error::Conflict(format!("Git made no branch: {reason}")));
                }
            }
            if waited.elapsed() > BRANCH_WAIT {
                return Err(Error::Failed(
                    "the branch is still being made. Press again in a moment".to_owned(),
                ));
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        Ok(branch)
    }

    /// The work item of this wish. Its id comes from the wish, so that there is only one.
    fn work_from(&self, id: &str, new: &NewNext, title: &str, by: &Asker) -> Result<Ref> {
        let text = new.text.trim();
        let text = if text.is_empty() {
            title.to_owned()
        } else {
            format!("{title}\n\n{text}")
        };
        let source = Source {
            gone: false,
            kind: KIND.to_owned(),
            id: id.to_owned(),
            url: None,
            wrote: Some(new.wrote),
        };
        let work_id = id_of(id, &new.key);
        let existing = |core: &Self| -> Result<Option<Ref>> {
            let Ok(work) = core.work(&work_id) else {
                return Ok(None);
            };
            if work.text == text && work.source.as_ref() == Some(&source) {
                return Ok(Some(work.reference));
            }
            Err(Error::Conflict(
                "a work item was already made with this key, with another text. Look again"
                    .to_owned(),
            ))
        };
        if let Some(found) = existing(self)? {
            return Ok(found);
        }
        let fields = crate::NewWork {
            text: text.clone(),
            product: new.product.clone(),
            source: Some(source.clone()),
            ..crate::NewWork::default()
        };
        let fields = crate::work::checked_new(&fields)?;
        let line = Line::new(CREATED, by, fields);
        let added = self.index()?.add_work(&work_id, &line);
        match added {
            Ok(()) => Ok(self.work(&work_id)?.reference),
            // Somebody else was faster with the same key.
            Err(error) => existing(self)?.ok_or(error),
        }
    }
}

enum Start {
    Commit(String),
    Copy(String),
}

/// The key of the run of a wish.
fn run_key(conversation: &str, key: &str) -> String {
    format!("next {conversation} {key}")
}

/// Eight characters like every id of a work item, from the conversation and the wish.
fn id_of(conversation: &str, key: &str) -> String {
    const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let hash = Sha256::digest(format!("{conversation}\0{key}").as_bytes());
    let letters = hash.iter().take(8);
    letters
        .map(|byte| LETTERS[usize::from(byte % 32)] as char)
        .collect()
}

fn check_key(key: &str) -> Result<()> {
    if key.is_empty() || key.len() > 200 {
        return Err(Error::Invalid("a `key` has 1 to 200 characters".to_owned()));
    }
    Ok(())
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(PART) {
        Some((end, _)) => format!("{}\n\n[Flab left out the rest]", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use tokio::sync::oneshot;

    use super::*;

    #[tokio::test]
    async fn who_asks_while_it_counts_shares_the_next_count() {
        let one = OneAtATime::<usize>::default();
        let runs = AtomicUsize::new(0);
        async fn count(runs: &AtomicUsize) -> usize {
            runs.fetch_add(1, Ordering::SeqCst) + 1
        }
        let (go, wait) = oneshot::channel();
        let first = async {
            wait.await.unwrap();
            count(&runs).await
        };
        // In this order: the first begins and waits, then two ask, then the first goes on.
        let (first, second, third, ()) = tokio::join!(
            biased;
            one.get(first),
            one.get(count(&runs)),
            one.get(count(&runs)),
            async { go.send(()).unwrap() },
        );
        assert_eq!((first, second, third), (1, 2, 2));
        assert_eq!(one.get(count(&runs)).await, 3);
    }
}
