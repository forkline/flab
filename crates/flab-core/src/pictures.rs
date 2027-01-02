//! Pictures on their way into a conversation, and back out of it. See
//! `docs/decisions/0061-a-conversation.md#pictures-in-a-message`.
//!
//! A picture comes on its own first and gets an id, which a message then names. Until one does, it
//! waits in `pictures/` in the data folder, for a day at most. With the message it moves into the
//! folder of the conversation.

use std::fs::{self, File};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flab_runner::asker::Asker;
use flab_runner::talk::{
    self, MOST_IN_A_MESSAGE, PICTURES, Picture, PictureKind, What, WithBytes, megabytes,
};

use crate::error::at;
use crate::{Core, Error, Result, lines, may_talk, new_id};

/// How long one waits for a message that names it.
const KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);
/// As many bytes of them wait at once.
const MOST_WAITING: u64 = 100_000_000;
/// The file in the data folder that one upload at a time holds.
const ONE_AT_A_TIME: &str = "pictures.lock";

impl Core {
    fn waiting_pictures(&self) -> PathBuf {
        self.data().join(PICTURES)
    }

    /// Takes a picture, so that a message can name it. `name` is what the file was called.
    pub fn add_picture(&self, name: Option<&str>, bytes: &[u8], by: &Asker) -> Result<Picture> {
        may_talk(by)?;
        let picture = talk::accept_picture(&new_id()?, name, bytes)?;
        self.forget_old_pictures();
        let folder = self.waiting_pictures();
        let lock = self.data().join(ONE_AT_A_TIME);
        let mut file = File::options();
        file.create(true).append(true).mode(0o600);
        file.open(&lock).map_err(at(&lock))?;
        // Looking how much waits and adding to it is one step, or uploads at the same time would
        // each find room.
        lines::locked(&lock, |_| {
            if size(&folder)?.saturating_add(picture.about.bytes) > MOST_WAITING {
                return Err(Error::Conflict(format!(
                    "pictures that no message names yet take {} at most: send them or take them \
                     out, or wait until they are a day old",
                    megabytes(MOST_WAITING)
                )));
            }
            Ok(talk::put_picture(&folder, &picture)?)
        })?;
        Ok(picture.about)
    }

    /// Lets go of one that no message names, such as one taken out of the field again. A picture of
    /// a conversation stays with it.
    pub fn remove_picture(&self, id: &str, by: &Asker) -> Result<()> {
        may_talk(by)?;
        Ok(talk::remove_picture(&self.waiting_pictures(), id)?)
    }

    /// Those that no message has named for a day go.
    pub(crate) fn forget_old_pictures(&self) {
        let folder = self.waiting_pictures();
        let Ok(all) = fs::read_dir(&folder) else {
            return;
        };
        for one in all.flatten() {
            let changed = one.metadata().and_then(|about| about.modified());
            let age = changed.ok().and_then(|changed| changed.elapsed().ok());
            if age.is_some_and(|age| age > KEPT_FOR)
                && let Err(error) = fs::remove_file(one.path())
            {
                eprintln!("flab: an old picture isn't removed yet: {error}");
            }
        }
    }

    /// The pictures that a message names, with their bytes. Those that were just added, and for a
    /// conversation that is there also its own, so that a message can be sent again.
    pub(crate) fn pictures_for(
        &self,
        ids: &[String],
        conversation: Option<&Path>,
    ) -> Result<Vec<WithBytes>> {
        if ids.len() > MOST_IN_A_MESSAGE {
            return Err(Error::Invalid(format!(
                "one message takes {MOST_IN_A_MESSAGE} pictures at most"
            )));
        }
        let waiting = self.waiting_pictures();
        let own = conversation.map(|dir| dir.join(PICTURES));
        let find = |id: &String| {
            // The conversation last: what is moved there is there before it leaves here.
            let mut found = talk::get_picture(&waiting, id)?;
            if let (None, Some(own)) = (&found, &own) {
                found = talk::get_picture(own, id)?;
            }
            found.ok_or_else(|| self.no_picture(id))
        };
        ids.iter().map(find).collect()
    }

    /// Why there is no picture of this id for a message.
    fn no_picture(&self, id: &str) -> Error {
        let all = fs::read_dir(self.conversations_dir());
        let elsewhere = all.into_iter().flatten().flatten().any(|one| {
            let folder = one.path().join(PICTURES);
            talk::get_picture(&folder, id).is_ok_and(|found| found.is_some())
        });
        Error::Conflict(if elsewhere {
            format!("the picture {id:?} is in another conversation: add it again to send it here")
        } else {
            format!(
                "there is no picture {id:?} any more, so add it again: one that no message names \
                 is kept for a day"
            )
        })
    }

    /// After a message has them. They are in its conversation then.
    pub(crate) fn sent_pictures(&self, ids: &[String]) {
        for id in ids {
            if let Err(error) = talk::remove_picture(&self.waiting_pictures(), id) {
                eprintln!("flab: a picture that was sent isn't removed here: {error}");
            }
        }
    }

    /// A picture of a message of this conversation, or one that its agent took, with its content type. The type is read from the
    /// bytes, and is always one of those of [`PictureKind`].
    pub fn picture(&self, conversation: &str, id: &str) -> Result<(Vec<u8>, &'static str)> {
        if let Some(found) = self.look_picture(conversation, id)? {
            return Ok(found);
        }
        let dir = self.conversation_folder(conversation)?;
        let missing =
            || Error::NotFound(format!("there is no picture {id:?} in this conversation"));
        // Only one that a message names, so that no other file is ever given.
        let named = talk::said(&dir)?.into_iter().any(|said| match said.what {
            What::Message { pictures, .. } => pictures.iter().any(|one| one.id == id),
            _ => false,
        });
        if !named {
            return Err(missing());
        }
        let found = talk::get_picture(&dir.join(PICTURES), id)?.ok_or_else(missing)?;
        let kind = PictureKind::of(&found.bytes).ok_or_else(missing)?;
        Ok((found.bytes, kind.mime()))
    }
}

/// What the files of a folder take together.
fn size(folder: &Path) -> Result<u64> {
    let all = match fs::read_dir(folder) {
        Ok(all) => all,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(at(folder)(error)),
    };
    let sizes = all.flatten().filter_map(|one| one.metadata().ok());
    Ok(sizes.map(|about| about.len()).sum())
}

/// What a message and a conversation say of them.
pub(crate) fn about(pictures: &[WithBytes]) -> Vec<Picture> {
    pictures.iter().map(|one| one.about.clone()).collect()
}
