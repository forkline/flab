//! The folders that a Share works in, and how the next one removes those of a Share that ended in
//! the middle.
//!
//! ```text
//! sharing/lock            held by every Share while it works, so nobody takes its folders
//! sharing/check-…         what `flab check` and the build look at
//! sharing/.flab-share-…    where a folder of that name is being made: it holds the path
//! ```
//!
//! All of it is in Flab's data folder. The folder that is being made isn't: it is next to where it
//! goes, so that it gets its name in one step. So Flab writes down where before it makes it, and
//! only ever removes what such a note names.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, TryLockError};
use std::io::ErrorKind;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::error::at;
use crate::{Result, new_id};

const CHECK: &str = "check-";
const HALF: &str = ".flab-share-";

/// One Share at work. While it is kept, no other Flab removes what it works in.
pub(super) struct Sharing {
    folder: PathBuf,
    _lock: File,
}

impl Sharing {
    /// Removes what earlier ones left, if no other is at work now.
    pub(super) fn begin(data: &Path) -> Result<Self> {
        let folder = data.join("sharing");
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let path = folder.join("lock");
        let open = || {
            let mut how = File::options();
            how.create(true).append(true).open(&path).map_err(at(&path))
        };
        let alone = open()?;
        match alone.try_lock() {
            Ok(()) => sweep(&folder),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(at(&path)(error)),
        }
        drop(alone);
        let lock = open()?;
        lock.lock_shared().map_err(at(&path))?;
        Ok(Self {
            folder,
            _lock: lock,
        })
    }

    pub(super) fn check_folder(&self) -> Result<TempDir> {
        tempfile::Builder::new()
            .prefix(CHECK)
            .tempdir_in(&self.folder)
            .map_err(at(&self.folder))
    }

    /// An empty folder in `around`, which only the person can read.
    pub(super) fn half(&self, around: &Path) -> Result<Half> {
        let name = format!("{HALF}{}", new_id()?);
        let half = Half {
            path: around.join(&name),
            note: self.folder.join(&name),
        };
        fs::write(&half.note, half.path.as_os_str().as_bytes()).map_err(at(&half.note))?;
        let mut how = fs::DirBuilder::new();
        how.mode(0o700).create(&half.path).map_err(at(&half.path))?;
        Ok(half)
    }
}

/// A folder that is being made. It is gone when this is, unless it got its real name.
pub(super) struct Half {
    pub(super) path: PathBuf,
    note: PathBuf,
}

impl Drop for Half {
    fn drop(&mut self) {
        // What can't be removed now keeps its note, for the next time.
        remove(&self.note);
    }
}

/// Only for whoever holds the lock alone.
fn sweep(folder: &Path) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let starts = |with: &str| name.as_bytes().starts_with(with.as_bytes());
        if starts(CHECK) && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            // It doesn't follow the links that are in it.
            let _ = fs::remove_dir_all(entry.path());
        } else if starts(HALF) {
            remove(&entry.path());
        }
    }
}

/// Removes the folder that a note names, and then the note. A link is never followed, neither at
/// the folder's place nor on the way to it.
fn remove(note: &Path) {
    let Ok(bytes) = fs::read(note) else {
        return;
    };
    let path = PathBuf::from(OsString::from_vec(bytes));
    let around = path.parent().filter(|_| path.is_absolute());
    // A note that was only half written names nothing, and nothing was made yet.
    let is_named = path.file_name() == note.file_name().map(OsStr::new);
    if let (Some(around), true) = (around, is_named) {
        // It may be on a disk that isn't there now.
        let Ok(real) = around.canonicalize() else {
            return;
        };
        let is_ours = real == around
            && match fs::symlink_metadata(&path) {
                Ok(about) => about.is_dir(),
                Err(error) if error.kind() == ErrorKind::NotFound => false,
                Err(_) => return,
            };
        if is_ours && fs::remove_dir_all(&path).is_err() {
            return;
        }
    }
    let _ = fs::remove_file(note);
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    struct Places {
        _root: TempDir,
        data: PathBuf,
        around: PathBuf,
    }

    fn places() -> Places {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().canonicalize().unwrap();
        let (data, around) = (real.join("data"), real.join("around"));
        fs::create_dir(&around).unwrap();
        Places {
            _root: root,
            data,
            around,
        }
    }

    /// As a Share leaves them that ends without tidying up.
    fn left_behind(places: &Places) -> (PathBuf, PathBuf) {
        let sharing = Sharing::begin(&places.data).unwrap();
        let check = sharing.check_folder().unwrap().keep();
        let half = sharing.half(&places.around).unwrap();
        let path = half.path.clone();
        std::mem::forget(half);
        fs::write(check.join("file"), "x").unwrap();
        fs::write(path.join("file"), "x").unwrap();
        (check, path)
    }

    /// Waits until nobody holds the lock of a Share that was dropped. Other tests of this process
    /// start programs, and until such a program has begun, it holds every file that this process
    /// had open when it was started, with its lock. A Share that really ended has no process left.
    fn ended(places: &Places) {
        let lock = File::open(places.data.join("sharing/lock")).unwrap();
        lock.lock().unwrap();
        // By name, because a program that starts now holds this file too.
        lock.unlock().unwrap();
    }

    #[test]
    fn what_an_ended_share_left_is_removed_by_the_next_one() {
        let places = places();
        let (check, half) = left_behind(&places);
        ended(&places);
        let _next = Sharing::begin(&places.data).unwrap();
        assert!(!check.exists() && !half.exists());
        let left: Vec<_> = fs::read_dir(places.data.join("sharing")).unwrap().collect();
        assert_eq!(left.len(), 1, "only the lock: {left:?}");
    }

    #[test]
    fn nothing_is_removed_while_another_flab_shares() {
        let places = places();
        let other = Sharing::begin(&places.data).unwrap();
        let (check, half) = left_behind(&places);
        let _next = Sharing::begin(&places.data).unwrap();
        assert!(check.exists() && half.exists());
        drop(other);
    }

    #[test]
    fn only_what_flab_wrote_down_is_removed_and_no_link_is_followed() {
        let places = places();
        let kept = places.around.join("kept");
        fs::create_dir(&kept).unwrap();
        fs::write(kept.join("file"), "x").unwrap();
        // Of another data folder, so there is no note of it here.
        let unknown = places.around.join(format!("{HALF}unknown"));
        fs::create_dir(&unknown).unwrap();

        // Held while all of this is set up, so that nothing is removed before the end.
        let meanwhile = Sharing::begin(&places.data).unwrap();
        // A link inside a folder, and one in the place of a folder.
        let (check, half) = left_behind(&places);
        symlink(&kept, check.join("link")).unwrap();
        fs::remove_dir_all(&half).unwrap();
        symlink(&kept, &half).unwrap();
        // A note that names something else.
        let note = places.data.join("sharing").join(format!("{HALF}other"));
        fs::write(&note, kept.as_os_str().as_bytes()).unwrap();
        // A link on the way.
        let (_, moved) = left_behind_in(&places, "moved");
        let elsewhere = places.around.join("elsewhere");
        fs::rename(places.around.join("moved"), &elsewhere).unwrap();
        symlink(&elsewhere, places.around.join("moved")).unwrap();

        drop(meanwhile);
        ended(&places);
        let _next = Sharing::begin(&places.data).unwrap();
        assert!(kept.join("file").exists() && unknown.exists() && !check.exists());
        assert!(half.is_symlink() && moved.join("file").exists());
    }

    fn left_behind_in(places: &Places, inner: &str) -> (PathBuf, PathBuf) {
        let around = places.around.join(inner);
        fs::create_dir(&around).unwrap();
        left_behind(&Places {
            _root: tempfile::tempdir().unwrap(),
            data: places.data.clone(),
            around,
        })
    }
}
