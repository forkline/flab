//! A folder that Flab makes for one use of Git and takes away again.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{Error, Result, at};

/// The file in it that stays locked as long as the folder is used.
pub(super) const LOCK: &str = "lock";
/// No folder is this new and left behind, and one that is may not be locked yet.
pub(super) const NEW: Duration = Duration::from_secs(60);

pub(super) struct Folder {
    /// Removed with this.
    folder: tempfile::TempDir,
    /// Released after the folder is gone.
    _lock: File,
}

impl Folder {
    pub(super) fn new_in(place: &Path, prefix: &str) -> Result<Self> {
        let folder = tempfile::Builder::new().prefix(prefix).tempdir_in(place);
        let folder = folder.map_err(at(place))?;
        let path = folder.path().join(LOCK);
        let lock = File::create(&path).map_err(at(&path))?;
        lock.lock().map_err(at(&path))?;
        Ok(Self {
            folder,
            _lock: lock,
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.folder.path()
    }
}

/// Removes the folders that an earlier Flab left, because it was stopped while it used them. Only
/// its own: each has a file that stays locked while it is used.
pub(super) fn clear(place: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(place) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(prefix) {
            continue;
        }
        let Some(lock) = open_file(&entry.path().join(LOCK)) else {
            continue;
        };
        let age = lock.metadata().and_then(|about| about.modified());
        let is_old = age.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > NEW));
        if is_old && lock.try_lock().is_ok() {
            // What doesn't go now goes another time.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Opens it if it is a file, also right after the look. Anything else could keep Flab waiting.
fn open_file(path: &Path) -> Option<File> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    open(path, true).ok()
}

fn open(path: &Path, not_a_link: bool) -> std::io::Result<File> {
    let mut flags = rustix::fs::OFlags::NONBLOCK;
    if not_a_link {
        flags |= rustix::fs::OFlags::NOFOLLOW;
    }
    let mut options = fs::OpenOptions::new();
    options.read(true).custom_flags(flags.bits().cast_signed());
    options.open(path)
}

/// What a file holds, if it is a file and has at most so many bytes. Never waits for somebody.
pub(super) fn plain(path: &Path, most: u64) -> Option<Vec<u8>> {
    read(open_file(path)?, most)
}

/// The same, also where a link leads to that file.
pub(super) fn plain_behind_a_link(path: &Path, most: u64) -> Option<Vec<u8>> {
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    read(open(path, false).ok()?, most)
}

fn read(file: File, most: u64) -> Option<Vec<u8>> {
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

/// Fails if one of these is there and isn't a file. Git would wait for what never comes.
pub(super) fn check_files(paths: impl IntoIterator<Item = PathBuf>) -> Result<()> {
    for path in paths {
        if fs::metadata(&path).is_ok_and(|about| !about.is_file()) {
            return Err(Error::Invalid(format!("{} isn't a file", path.display())));
        }
    }
    Ok(())
}

/// What Git opens in a folder of objects whatever it is asked.
pub(super) fn read_in(objects: &Path) -> [PathBuf; 4] {
    [
        "info/alternates",
        "info/commit-graph",
        "info/commit-graphs/commit-graph-chain",
        "pack/multi-pack-index",
    ]
    .map(|name| objects.join(name))
}

/// Fails if something that Git writes is there and would get into another place, or wait.
pub(super) fn check_written(path: &Path) -> Result<()> {
    let why = match fs::symlink_metadata(path) {
        Ok(about) if about.is_symlink() => {
            "is a link, so what Git writes would get into another place"
        }
        Ok(about) if !about.is_file() && !about.is_dir() => "is neither a file nor a folder",
        _ => return Ok(()),
    };
    Err(Error::Invalid(format!(
        "{} {why}. Flab only reads such a repository",
        path.display()
    )))
}

/// The same for each folder in which Git puts objects.
pub(super) fn check_objects(objects: &Path) -> Result<()> {
    check_written(objects)?;
    for name in ["info", "pack"] {
        check_written(&objects.join(name))?;
    }
    (0..=u8::MAX).try_for_each(|first| check_written(&objects.join(format!("{first:02x}"))))
}

/// The same for the folders in which Git LFS puts what it cleaned, which lie in `objects/ab/cd`.
pub(super) fn check_lfs(lfs: &Path) -> Result<()> {
    fn look(folder: &Path, deeper: usize) -> Result<()> {
        let entries = match fs::read_dir(folder) {
            Ok(entries) => entries,
            // There is nothing yet, or a file.
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Ok(());
            }
            Err(error) => return Err(at(folder)(error)),
        };
        for entry in entries {
            let entry = entry.map_err(at(folder))?;
            let kind = entry.file_type().map_err(at(folder))?;
            if !kind.is_dir() && !kind.is_file() {
                check_written(&entry.path())?;
            } else if kind.is_dir() && deeper > 0 {
                look(&entry.path(), deeper - 1)?;
            }
        }
        Ok(())
    }
    check_written(lfs)?;
    look(lfs, 2)
}
