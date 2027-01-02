//! The change of a conversation and of each of its turns, as evidence. See
//! `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.

use std::collections::BTreeMap;

use flab_runner::asker::{Asker, Who};
use flab_runner::talk;
use serde::Serialize;

use crate::model::Ref;
use crate::removal::{copy_removed, kept_diff};
use crate::{Core, Error, Result};

/// What is different, with the patch of it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    #[serde(flatten)]
    pub changes: talk::Changes,
    /// The patch, to read as evidence of the conversation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch: Option<Ref>,
    /// By its path, for each changed file with lines in the patch: all lines that it has where the
    /// change ends, to read as evidence of the conversation.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub whole: BTreeMap<String, Ref>,
}

impl Core {
    /// The change of one turn of a conversation, or with no turn all of it, as far as the trees
    /// that the runner kept have it.
    ///
    /// Not for a tool: what it may read, the page knows. It reads the patch as evidence, which
    /// needs both `flab/evidence` and `flab/conversation`.
    pub async fn conversation_changes(
        &self,
        id: &str,
        turn: Option<u32>,
        by: &Asker,
    ) -> Result<Change> {
        if matches!(by.who, Who::Tool { .. }) {
            let message = "a tool can't list the changes of a conversation";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let dir = self.conversation_folder(id)?;
        if copy_removed(&dir).is_some() {
            let patch = turn.is_none().then(|| kept_diff(&dir, id)).flatten();
            let mut changes = talk::Changes::default();
            if patch.is_some() {
                changes.notes.push(
                    "The private copy was removed. This is what was kept of all its changes"
                        .to_owned(),
                );
            } else {
                changes.missing = Some(
                    "the private copy was removed, and with it the trees of its turns".to_owned(),
                );
            }
            let whole = BTreeMap::new();
            return Ok(Change {
                changes,
                patch,
                whole,
            });
        }
        let changes = talk::changes(&dir, turn).await?;
        let evidence = |name: &String| Ref::local("flab/evidence", format!("{id}/{name}"));
        let patch = changes.patch.as_ref().map(evidence);
        let whole = changes.files.iter().filter_map(|file| {
            let lines = file.lines.as_ref()?;
            Some((file.path.clone(), evidence(lines)))
        });
        let whole = whole.collect();
        Ok(Change {
            changes,
            patch,
            whole,
        })
    }
}
