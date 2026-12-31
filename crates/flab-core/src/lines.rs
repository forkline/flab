//! Files with one JSON object in each line, to which Flab only adds. They are the truth about work
//! items, shared records and what extensions did. See `docs/decisions/0032` and `0003`.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::error::at;
use crate::{Error, Result};

/// How long to wait for someone else who is writing. That takes milliseconds.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long a reader waits for the rest of a line. Then it says that the line is damaged.
const REST_OF_LINE: Duration = Duration::from_millis(200);

/// Differs whenever the file may have changed. Missing if there is no file.
pub fn stamp(path: &Path) -> Option<String> {
    let about = fs::metadata(path).ok()?;
    // The time of the last change of any kind, also of the permissions.
    let (seconds, rest) = (about.ctime(), about.ctime_nsec());
    let stamp = format!("{} {} {seconds}.{rest:09}", about.len(), about.ino());
    about.is_file().then_some(stamp)
}

/// Reads what is there. Only if the last line may still be on its way, it waits a moment for the rest.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    let bytes = fs::read(path).map_err(at(path))?;
    if is_complete(&bytes) {
        return Ok(bytes);
    }
    // Whoever writes has the lock until the line is complete.
    let file = File::open(path).map_err(at(path))?;
    let _ = wait_for(|| file.try_lock_shared(), REST_OF_LINE);
    fs::read(path).map_err(at(path))
}

/// Whether there are lines, all of them complete, and each one that `is_one` knows.
pub fn all(bytes: &[u8], is_one: impl FnMut(&[u8]) -> bool) -> bool {
    let lines = bytes.strip_suffix(b"\n");
    lines.is_some_and(|lines| lines.split(|byte| *byte == b'\n').all(is_one))
}

fn is_complete(bytes: &[u8]) -> bool {
    bytes.is_empty() || bytes.ends_with(b"\n")
}

/// Makes a new file, complete and synced to the device. Returns whether it did: a file that is there
/// already stays as it is.
pub fn create(path: &Path, content: &[u8]) -> Result<bool> {
    let is_new = create_unlisted(path, content)?;
    if is_new {
        sync_folder(folder_of(path))?;
    }
    Ok(is_new)
}

/// The same for one of many. The device may not know the name until [`sync_folder`].
pub fn create_unlisted(path: &Path, content: &[u8]) -> Result<bool> {
    let dir = folder_of(path);
    let new = tempfile::Builder::new().prefix(".new-").tempfile_in(dir);
    let mut file = new.map_err(at(dir))?;
    let written = file.write_all(content);
    let written = written.and_then(|()| file.as_file().sync_all());
    written.map_err(at(path))?;
    match file.persist_noclobber(path) {
        Ok(_) => Ok(true),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => {
            Ok(false)
        }
        Err(error) => Err(at(path)(error.error)),
    }
}

pub fn to_line(line: &impl Serialize) -> Vec<u8> {
    let mut json = serde_json::to_vec(line).expect("a line is valid JSON");
    json.push(b'\n');
    json
}

/// Adds the line that `decide` makes from what is there now, and syncs it to the device. Nobody else
/// can write in between.
pub fn change(path: &Path, decide: impl FnOnce(&[u8]) -> Result<Option<Vec<u8>>>) -> Result<()> {
    let mut file = open_locked(path, OpenOptions::new().read(true).append(true))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(at(path))?;
    let Some(line) = decide(&bytes)? else {
        return Ok(());
    };
    write(&mut file, path, is_complete(&bytes), &line)
}

/// The same, while a second file is kept locked, and `decide` gets what that one says too. So what is
/// decided about both still holds when the line is written. `other_first` is the order in which
/// everyone locks these two, so that two programs never wait for each other.
pub fn change_with(
    path: &Path,
    other: &Path,
    other_first: bool,
    decide: impl FnOnce(&[u8], &[u8]) -> Result<Option<Vec<u8>>>,
) -> Result<()> {
    let options = || {
        let mut options = OpenOptions::new();
        options.read(true).append(true);
        options
    };
    let (mut file, mut kept);
    if other_first {
        kept = open_locked(other, &options())?;
        file = open_locked(path, &options())?;
    } else {
        file = open_locked(path, &options())?;
        kept = open_locked(other, &options())?;
    }
    let (mut bytes, mut others) = (Vec::new(), Vec::new());
    file.read_to_end(&mut bytes).map_err(at(path))?;
    kept.read_to_end(&mut others).map_err(at(other))?;
    let Some(line) = decide(&bytes, &others)? else {
        return Ok(());
    };
    write(&mut file, path, is_complete(&bytes), &line)
}

/// Keeps a file locked while `work` runs, and gives it what the file says. Nothing is written.
pub fn locked<T>(path: &Path, work: impl FnOnce(&[u8]) -> Result<T>) -> Result<T> {
    let mut file = open_locked(path, OpenOptions::new().read(true).append(true))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(at(path))?;
    work(&bytes)
}

/// Adds a line, whatever is there now, and makes the file if there is none. Doesn't read the rest of
/// it, so that a long file isn't slower than a short one.
pub fn add(path: &Path, line: &[u8]) -> Result<()> {
    let is_new = !path.exists();
    let mut options = OpenOptions::new();
    options.read(true).append(true).create(true);
    let mut file = open_locked(path, &options)?;
    let mut last = Vec::new();
    let length = file.metadata().map_err(at(path))?.len();
    let end = file.seek(SeekFrom::Start(length.saturating_sub(1)));
    end.and_then(|_| file.read_to_end(&mut last))
        .map_err(at(path))?;
    write(&mut file, path, is_complete(&last), line)?;
    if is_new {
        sync_folder(folder_of(path))?;
    }
    Ok(())
}

fn open_locked(path: &Path, options: &OpenOptions) -> Result<File> {
    let file = options.open(path).map_err(at(path))?;
    wait_for(|| file.try_lock(), PATIENCE).map_err(|error| match error {
        TryLockError::WouldBlock => Error::Failed(format!(
            "another program keeps {} locked, so nothing changed",
            path.display()
        )),
        TryLockError::Error(error) => at(path)(error),
    })?;
    Ok(file)
}

fn write(file: &mut File, path: &Path, is_complete: bool, line: &[u8]) -> Result<()> {
    let before = file.metadata().map_err(at(path))?.len();
    let mut new = Vec::new();
    if !is_complete {
        // So that an incomplete line doesn't swallow this one.
        new.push(b'\n');
    }
    new.extend(line);
    let written = file.write_all(&new).and_then(|()| file.sync_data());
    written.map_err(|error| {
        // It is said to have failed, so nothing of it may stay.
        let _ = file.set_len(before);
        at(path)(error)
    })
}

fn wait_for(
    mut lock: impl FnMut() -> std::result::Result<(), TryLockError>,
    patience: Duration,
) -> std::result::Result<(), TryLockError> {
    let start = Instant::now();
    loop {
        match lock() {
            Err(TryLockError::WouldBlock) if start.elapsed() < patience => {
                std::thread::sleep(Duration::from_millis(2));
            }
            result => return result,
        }
    }
}

fn folder_of(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new("."))
}

/// Makes sure that the device knows which files are in a folder.
pub fn sync_folder(dir: &Path) -> Result<()> {
    match File::open(dir).and_then(|folder| folder.sync_all()) {
        // Some file systems can't do this for a folder.
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
        synced => synced.map_err(at(dir)),
    }
}
