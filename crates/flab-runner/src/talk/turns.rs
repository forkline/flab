//! The trees of what the folder of a conversation held, one before and one after each turn. See
//! `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::time::{Instant, timeout, timeout_at};

use super::said::Place;
use crate::git::trees::{self, Folder, Store, Taken};
use crate::{Error, Result};

/// How long noting the files of a new copy may take.
const LIMIT: Duration = Duration::from_secs(60);

/// Where the folder of a conversation is, for a tree of it. `base` is the commit of the copy with
/// the files that were taken along.
async fn folder(dir: &Path, place: &Place, base: Option<&str>) -> Result<Folder> {
    let own = |top: PathBuf, tracked: Option<String>| Folder {
        top,
        sha256: tracked.as_ref().is_some_and(|commit| commit.len() == 64),
        tracked,
        objects: None,
        excluded: None,
    };
    Ok(match place {
        Place::Copy { commit, .. } => Folder {
            objects: Some(dir.join("repo.git/objects")),
            excluded: Some(dir.join("repo.git/info/exclude")),
            ..own(
                dir.join("worktree"),
                Some(base.unwrap_or(commit).to_owned()),
            )
        },
        Place::Folder { path, .. } => trees::checkout(dir, path).await?,
        Place::Empty => own(dir.join("files"), None),
    })
}

/// For a private copy that was just made, before anything works in it. Nothing is lost if it
/// fails: the first tree then reads all files.
pub(super) async fn begin(dir: &Path, place: &Place, base: Option<&str>) {
    let Place::Copy { included, .. } = place else {
        return;
    };
    let begun = async {
        let folder = folder(dir, place, base).await?;
        Store::new(dir).begin(&folder, included).await
    };
    if let Ok(Err(error)) = timeout(LIMIT, begun).await {
        eprintln!("flab: the files of the copy couldn't be noted: {error}");
    }
}

/// Keeps a tree of the folder, and gives up soon after `until`.
pub(super) async fn take(
    dir: PathBuf,
    place: Place,
    base: Option<String>,
    until: Instant,
) -> Result<Taken> {
    let take = async {
        let folder = folder(&dir, &place, base.as_deref()).await?;
        Store::new(&dir).take(&folder, until).await
    };
    let slow = || Error::Invalid("it took too long".into());
    timeout_at(until + Duration::from_secs(1), take)
        .await
        .map_err(|_| slow())?
}
