//! A conversation with an engine: messages from a person, one after the other, over hours or months.
//! See `docs/decisions/0061-a-conversation.md`.
//!
//! A conversation is a folder:
//!
//! ```text
//! conversation.json   what doesn't change: when, who, product, place, commit, engine
//! said.jsonl          what people did, one line each. See [`say`].
//! pictures/           those that messages name. See [`Picture`].
//! looks/              the pages that its agent may look at, and the last pictures. See [`Looked`].
//! events.jsonl        what happened. Only the runner writes it.
//! lock                held while a runner is alive
//! engine/<n>.log      what the engine wrote to stderr after its nth start
//! repo.git/, worktree/  the private copy, or files/ if it works in an empty folder
//! trees.git/          what that folder held before and after each turn
//! outward.jsonl       what the person pressed to commit and push, one line when it begins and one
//!                     when it ends, and checks.json what was read of the checks. The core writes
//!                     them.
//! ```
//!
//! Both `.jsonl` files only grow. Whoever has something to say calls [`say`], and starts a runner
//! with [`work`] if [`has_runner`] says that there is none. In that order, no message can fall in
//! between.

mod aside;
mod choices;
mod compare;
mod copy;
mod entries;
mod form;
mod looked;
mod picture_file;
mod pictures;
mod runner;
mod said;
mod same;
mod shows;
mod started;
mod state;
mod tasks;
mod title;
mod turns;
mod wide;

pub use crate::access::is_note;
pub use crate::git::Unkept;
pub use crate::git::trees::{Left, LeftOut, TREES};
pub use aside::{WentAside, go_aside};
pub use choices::Choices;
pub use copy::{
    CopyFile, CopyLook, Elsewhere, Held, KEPT_DIFF, elsewhere, held as copy_held,
    keep as keep_copy_diff, look as copy_look, look_in as copy_look_in, unkept,
};
pub use entries::{Entries, Long, Step, Steps, Text, change, evidence};
pub use looked::Looked;
pub use picture_file::Kind as PictureKind;
#[cfg(test)]
pub(crate) use pictures::tests::gif as tests_gif;
pub use pictures::{
    LARGEST_PICTURE, LONGEST_SIDE, MOST_BYTES_IN_A_CONVERSATION, MOST_IN_A_CONVERSATION,
    MOST_IN_A_MESSAGE, PICTURES, Picture, WithBytes, accept as accept_picture, get as get_picture,
    megabytes, put as put_picture, remove as remove_picture,
};
pub use runner::{Context, LOOK, work};
pub use said::{
    Aside, Automation, BeginsIn, Card, Choice, Conversation, ELSEWHERE, Engine, Fork, Makes, NOTES,
    Place, Prompt, READ_NOTES, STEP_LOCK, Said, ShownMode, What, create, load as said, mark,
    prompt, say, say_unchanged, say_with_pictures,
};
pub use same::Covers;
pub use shows::{Named, Shows};
pub use started::Started;
pub use state::{
    Allowed, Allows, AsideOf, Asks, Became, Closing, ContextUse, Kind, LIMITS, Limited, Look, MAIN,
    Open, Report, RunsOn, State, Unprepared, Usage, Watch, Went, WentState, has_runner,
};
pub use tasks::{Task, Tasks};
pub use turns::{ChangedFile, Changes, changes, repository_of};
pub use wide::Wide;

use std::path::Path;

use crate::Result;
pub use crate::git::checkout::{Change, Changed, Checkout, Included, Stays, look as checkout};
use state::Talk;

/// A card that went along with a message of this conversation, by the number of the card. Only what
/// was sent to the engine: not what still waits, and not what was taken back.
pub fn card(dir: &Path, message: &str, number: usize) -> Result<Option<Card>> {
    let (talk, _) = Talk::look(dir)?;
    Ok(talk.sent_card(message, number).cloned())
}

/// What to propose as the name of something that is made of this conversation: its title, or a
/// short name from the first line of the first message where it has no other.
pub fn proposal(dir: &Path) -> Result<String> {
    let (talk, _) = Talk::look(dir)?;
    Ok(talk.proposal())
}

/// What became of a message of this conversation.
pub fn became(dir: &Path, message: &str) -> Result<Became> {
    let (talk, _) = Talk::look(dir)?;
    Ok(talk.became(message))
}

/// What is known about the engine's own sessions of a conversation that is being deleted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forgetting {
    /// The engine still has to be asked about one.
    pub pending: bool,
    /// Why it has one still.
    pub kept: Option<String>,
    /// Nobody knows whether it kept one.
    pub unknown: bool,
}

pub fn forgetting(dir: &Path) -> Result<Forgetting> {
    let (talk, _) = Talk::look(dir)?;
    Ok(Forgetting {
        pending: talk.has_to_forget(),
        kept: talk.kept().map(str::to_owned),
        unknown: talk.deletion_unknown(),
    })
}

/// Keeps any runner from working on a conversation for as long as the file is held. Nothing while
/// one does.
pub fn hold(dir: &Path) -> Result<Option<std::fs::File>> {
    crate::record::hold(dir)
}

/// Reads what is known about a conversation, whether or not its runner is alive. Changes nothing.
pub fn inspect(dir: &Path) -> Result<Report> {
    let (talk, alive) = Talk::look(dir)?;
    Ok(talk.report(alive))
}
