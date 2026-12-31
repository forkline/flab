//! The ids of tasks that a conversation started somewhere. A connector without a token was never
//! asked about, so Flab asks before it gets one. See "Before an id goes out" in
//! `docs/decisions/0084-forkline-on-the-map.md`.
//!
//! A yes is kept with the other ones of the connection, and holds while it gets at the same: `ids` for
//! every conversation, `ids/<conversation>` for one.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;

use serde::Serialize;

use super::{Asked, FOLDER, approvals_of, check_name, lock, may_change, no_tool, only_a_person};
use crate::error::at;
use crate::model::Ref;
use crate::tools::Tools;
use crate::tools::commands::{Approval, change_approvals_in};
use crate::{Asker, Core, Error, Result, index};

const ALWAYS: &str = "ids";

fn here(conversation: &str) -> String {
    format!("{ALWAYS}/{conversation}")
}

/// Which conversations' ids a connection may get.
#[derive(Default)]
pub(in crate::tools) enum Ids {
    /// Its connector gets a token, so it was asked about.
    Token,
    Always,
    In(BTreeSet<String>),
    /// Nobody said anything.
    #[default]
    None,
}

impl Ids {
    pub(super) fn may(&self, conversation: &str) -> bool {
        match self {
            Self::Token | Self::Always => true,
            Self::In(all) => all.contains(conversation),
            Self::None => false,
        }
    }

    /// For the person, where the connection is shown.
    pub(super) fn said(&self) -> Option<serde_json::Value> {
        match self {
            Self::Always => Some("always".into()),
            Self::In(all) => Some(all.len().into()),
            Self::Token | Self::None => None,
        }
    }
}

/// What a person is asked, with the map of a conversation that misses something without it.
#[derive(Clone, Debug, Serialize)]
pub struct IdsAsk {
    /// The connection as it is now, for the yes.
    pub content: String,
    /// So many ids would go now.
    pub count: usize,
    /// Where its connector talks to.
    pub servers: Vec<String>,
    /// It is a program, or starts some, so Flab can't keep it to these servers.
    pub program: bool,
}

/// Whether a yes to ids holds for the connection as it is now: they go to the same server.
fn is_for(approval: &Approval, asked: &Asked) -> bool {
    approval.content == asked.key || approval.reach.as_ref() == Some(&asked.reach)
}

/// What a person said of the ids for this connection as it is now.
pub(super) fn said_of(approvals: &BTreeMap<String, Approval>, asked: &Asked) -> Ids {
    let holds = |one: &Approval| is_for(one, asked);
    if approvals.get(ALWAYS).is_some_and(holds) {
        return Ids::Always;
    }
    let conversations: BTreeSet<_> = approvals
        .iter()
        .filter(|(_, one)| holds(one))
        .filter_map(|(name, _)| name.strip_prefix("ids/").map(str::to_owned))
        .collect();
    if conversations.is_empty() {
        Ids::None
    } else {
        Ids::In(conversations)
    }
}

/// The conversation is deleted, and every yes to its ids goes with it. Those of the others stay, and
/// so does a file that can't be read. A deletion doesn't wait for this, so it only says what failed.
pub(crate) fn forget_ids_of(core: &Core, conversation: &str) {
    let failed = |error: &Error| {
        eprintln!("flab: a yes to the ids of conversation {conversation} may be left: {error}");
    };
    let names = match with_approvals(core) {
        Ok(names) => names,
        Err(error) => return failed(&error),
    };
    let entry = here(conversation);
    for name in names {
        let reference = Ref::local(super::KIND, name.clone());
        let event = ("connection.changed", &reference);
        let changed = change_approvals_in(core, &approvals_of(&name), event, |approvals| {
            approvals.remove(&entry);
        });
        if let Err(error) = changed {
            failed(&error);
        }
    }
}

/// The connections that a person allowed something, also those that are gone by now.
fn with_approvals(core: &Core) -> Result<Vec<String>> {
    // Whoever writes one right now ends first, so that a new file is among them.
    drop(index::write(&mut core.unsynced_index().db)?);
    let folder = core.data().join("approvals").join(FOLDER);
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(at(&folder)(error)),
    };
    // Only files: a pipe would never end.
    let files = entries.flatten().filter(|entry| entry.path().is_file());
    let names = files.filter_map(|file| file.file_name().into_string().ok());
    Ok(names
        .filter_map(|name| name.strip_suffix(".json").map(str::to_owned))
        .collect())
}

impl Tools {
    pub(super) fn ids_of(&self, name: &str, asked: &Asked) -> Ids {
        if asked.has_token {
            return Ids::Token;
        }
        said_of(&self.approvals(&approvals_of(name)), asked)
    }

    /// Lets a connection have the ids of tasks, of one conversation or of all. `content` is from the
    /// [`IdsAsk`] that the person saw.
    pub async fn allow_ids(
        &self,
        name: &str,
        content: &str,
        conversation: Option<&str>,
        by: &Asker,
    ) -> Result<()> {
        only_a_person(by, "let a connection have the ids of tasks")?;
        let (content, by) = (content.to_owned(), by.clone());
        let conversation = conversation.map(str::to_owned);
        self.blocking(name, move |tools, name| {
            let asked = tools.one_connection(name)?;
            if asked.key != content || !tools.may(name, &asked) {
                return Err(Error::Conflict(format!(
                    "the connection `{name}` has changed since you saw it, so nothing is allowed"
                )));
            }
            if let Some(id) = &conversation {
                tools.core().conversation(id)?;
            }
            tools.keep_yes(name, asked, conversation.as_deref(), by)
        })
        .await?;
        // What waits for this yes goes at once.
        self.look_soon(name);
        Ok(())
    }

    pub(super) fn keep_yes(
        &self,
        name: &str,
        asked: Asked,
        conversation: Option<&str>,
        by: Asker,
    ) -> Result<()> {
        let folder = conversation.map(|id| self.core().conversations_dir().join(id));
        let entry = conversation.map_or_else(|| ALWAYS.to_owned(), here);
        let reference = Ref::local(super::KIND, name.to_owned());
        let event = ("connection.changed", &reference);
        let mut is_gone = false;
        self.change_approvals(&approvals_of(name), event, |approvals| {
            // While nobody else writes: a deletion renames the folder first, and then takes away
            // each yes that is there.
            is_gone = folder.is_some_and(|folder| !folder.exists());
            if is_gone {
                return;
            }
            // Those from before the connection changed say nothing any more.
            approvals.retain(|one, held| {
                !(one == ALWAYS || one.starts_with("ids/")) || is_for(held, &asked)
            });
            let key = asked.key.clone();
            let mut approval = asked.yes(by);
            approval.content = key;
            approvals.insert(entry, approval);
        })?;
        if is_gone {
            return Err(Error::NotFound("the conversation is deleted".to_owned()));
        }
        Ok(())
    }

    /// Takes back every yes to ids, of all conversations.
    pub async fn withdraw_ids(&self, name: &str, by: &Asker) -> Result<()> {
        may_change(by)?;
        no_tool(by)?;
        check_name(name)?;
        self.blocking(name, |tools, name| {
            let reference = Ref::local(super::KIND, name.to_owned());
            let event = ("connection.changed", &reference);
            tools.change_approvals(&approvals_of(name), event, |approvals| {
                approvals.retain(|one, _| !(one == ALWAYS || one.starts_with("ids/")));
            })
        })
        .await?;
        self.forget_ids(name);
        Ok(())
    }

    /// Ends a look that may still send one, and drops what was read with them.
    pub(super) fn forget_ids(&self, name: &str) {
        let mut state = lock(&self.shared.connections.state);
        state.wanted.remove(name);
        state.answers.clear();
        drop(state);
        self.let_go(name);
    }
}
