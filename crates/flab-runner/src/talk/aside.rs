//! What a conversation begins with that goes on aside from another one. The other one is only read:
//! nothing of it changes, also while a turn of it runs. See
//! `docs/decisions/0061-a-conversation.md#going-back-and-going-on-aside`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use jiff::Timestamp;

use super::said::{Aside, Conversation, Place};
use super::state::Talk;
use super::turns;
use crate::git::trees::{Left, LeftOut, Pace, Store, TREES};
use crate::harness;
use crate::{Error, Result, at};

/// How long reading the folder of the other one may take.
const LIMIT: Duration = Duration::from_secs(60);
/// What counts for the trees of one conversation, and for another one of the same folder too.
const RULES: [&str; 5] = ["first", "ignored", "excludes", "lenders", "info/exclude"];

/// Where the new conversation works and what it begins with. Its files are in the `trees.git` that
/// is now in the folder given for that, which belongs in the new conversation's folder.
#[derive(Debug)]
pub struct WentAside {
    pub place: Place,
    pub from: Aside,
}

/// Keeps in `work` all that a conversation needs that goes on aside from the one in `source`:
/// from before the message `before`, or without one from where that one is. While a turn runs, that
/// is from before its message.
pub async fn go_aside(source: &Path, work: &Path, before: Option<&str>) -> Result<WentAside> {
    let about = Conversation::load(source)?;
    let (talk, alive) = Talk::look(source)?;
    let refused = |why: &str| Error::Refused(why.to_owned());
    let turn = match before {
        Some(message) => Some(talk.target(message)?),
        None => (alive && talk.has_open_turn()).then(|| talk.turn()),
    };
    if talk.turn() == 0 && about.from.is_none() {
        return Err(refused(
            "no message was sent, so there is nothing to go on from",
        ));
    }
    if talk.lacks_aside() {
        return Err(refused("the files and the history aren't all there yet"));
    }
    if let Some(harness) = &talk.report(alive).harness
        && let Err(why) = harness.require(harness::GO_ASIDE)
    {
        return Err(refused(why));
    }
    let history = talk.cut(turn, Timestamp::now()).map_err(Error::Refused)?;

    let place = about.place.clone();
    let store = Store::new(work);
    let source_store = Store::new(source);
    let folder = turns::folder(source, &place, talk.base()).await;
    let borrowed = turns::borrowed(&source_store, source, &place).await;
    let kept = source.join(TREES).join("objects");
    let mut lent = vec![kept.as_path()];
    lent.extend(borrowed.as_deref());
    let (tree, left_out, commit, sha256) = match turn {
        Some(turn) => {
            let (tree, left_out) = turns::files_before(source, turn)?;
            let commit = turns::commit_of(source, &tree)?;
            let sha256 = tree.len() == 64;
            (tree, left_out, commit, sha256)
        }
        // A tree of the folder as it is now, in the new one's own repository.
        None => {
            let folder = folder?;
            take_over(source, work)?;
            let taken = store.take(&folder, &Pace::new(LIMIT)).await;
            forget_rules(work)?;
            let taken = taken?;
            (taken.tree, taken.left_out, taken.commit, folder.sha256)
        }
    };
    let (tree, gone) = store.adopt(&lent, &tree, sha256).await?;
    let place = match place {
        Place::Copy {
            repository,
            commit,
            included,
            ..
        } => Place::Copy {
            repository,
            commit,
            taken: Vec::new(),
            included,
        },
        Place::Empty => Place::Empty,
        // Never the person's folder again: two would write in it.
        Place::Folder { path, top, .. } => {
            let top = top.filter(|top| fs::canonicalize(&path).is_ok_and(|path| path == *top));
            let (Some(repository), Some(commit)) = (top, commit) else {
                return Err(refused(
                    "Flab can make a private copy of your folder only if it is the top of a Git \
                     repository with a commit",
                ));
            };
            Place::Copy {
                repository,
                commit,
                taken: Vec::new(),
                included: Vec::new(),
            }
        }
    };
    let mut left: Vec<_> = left_out.iter().map(not_there).collect();
    left.extend(gone);
    Ok(WentAside {
        place,
        from: Aside {
            conversation: about.id.clone(),
            before: turn.and_then(|turn| talk.message_of(turn).map(str::to_owned)),
            turns: talk.kept_before(turn),
            tree,
            left,
            history,
            harness: talk.harness_id().map(str::to_owned),
        },
    })
}

fn not_there(one: &LeftOut) -> Left {
    Left {
        path: one.path.clone(),
        why: "Flab keeps no copy of it, so the new copy doesn't have it as it was there".to_owned(),
    }
}

/// So that the tree leaves out what the other one's trees leave out.
fn take_over(source: &Path, work: &Path) -> Result<()> {
    let (from, to) = (source.join(TREES), work.join(TREES));
    let info = to.join("info");
    fs::create_dir_all(&info).map_err(at(&info))?;
    for name in RULES {
        match fs::copy(from.join(name), to.join(name)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(at(&from.join(name))(error));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The new copy notes its own.
fn forget_rules(work: &Path) -> Result<()> {
    let to = work.join(TREES);
    for name in RULES.into_iter().chain(["files"]) {
        match fs::remove_file(to.join(name)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(at(&to.join(name))(error));
            }
            _ => {}
        }
    }
    Ok(())
}
