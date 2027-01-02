//! Reads the files of a folder in which somebody else may write at the same time.
//!
//! Each part of a path is opened from the folder before it, and none of them through a link. So
//! what is read was inside the folder, whatever is put in the place of a part meanwhile.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat};

use super::{LARGEST, Pace};
use crate::{Result, at};

/// Whether each part of this path is a name of its own, and none is the Git folder. Git lists no
/// other, but a tree that somebody made by hand can have them.
pub(super) fn is_plain(path: &[u8]) -> bool {
    let mut parts = path.split(|byte| *byte == b'/');
    parts.all(|part| {
        !matches!(part, b"" | b"." | b"..")
            && !part.eq_ignore_ascii_case(b".git")
            && !part.contains(&0)
    })
}

/// A file or a link, as a look without following it sees it.
pub(super) struct Found {
    pub mode: &'static str,
    pub size: u64,
    pub modified: i128,
    changed: i128,
    /// The size, times and number of the file.
    pub stamp: String,
}

/// What is at a path.
pub(super) enum Look {
    /// Nothing, a folder, or something behind a link.
    Nothing,
    /// Something that is neither a file nor a link, or can't be read.
    Strange,
    Is(Found),
}

impl Look {
    fn of(about: &Stat) -> Self {
        let mode = match FileType::from_raw_mode(about.st_mode) {
            FileType::Directory => return Self::Nothing,
            FileType::Symlink => "120000",
            FileType::RegularFile if about.st_mode & 0o100 != 0 => "100755",
            FileType::RegularFile => "100644",
            _ => return Self::Strange,
        };
        let size = u64::try_from(about.st_size).unwrap_or_default();
        let nanos = |seconds: i128, nanos: i128| seconds * 1_000_000_000 + nanos;
        let modified = nanos(about.st_mtime.into(), about.st_mtime_nsec.into());
        let changed = nanos(about.st_ctime.into(), about.st_ctime_nsec.into());
        Self::Is(Found {
            mode,
            size,
            modified,
            changed,
            stamp: format!("{size} {modified} {changed} {} {mode}", about.st_ino),
        })
    }

    /// For something that couldn't be opened.
    fn failed(error: &io::Error) -> Self {
        let is = |error: &io::Error, one: rustix::io::Errno| {
            error.raw_os_error() == Some(one.raw_os_error())
        };
        if matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ) || is(error, rustix::io::Errno::LOOP)
        {
            return Self::Nothing;
        }
        Self::Strange
    }
}

impl Found {
    /// The stamp to remember, if another content since `started` would surely have other times. A
    /// file system that keeps whole seconds needs more room.
    fn settled(&self, started: i128) -> String {
        let last = self.modified.max(self.changed);
        let whole = last % 1_000_000_000 == 0;
        let room = if whole { 2_000_000_000 } else { 100_000_000 };
        if last < started - room {
            self.stamp.clone()
        } else {
            String::new()
        }
    }
}

/// What was read at a path.
pub(super) enum Copied {
    Nothing,
    /// It isn't kept, with what tells its changes.
    Left(String),
    /// The file with the number of this one has its content, or where the link leads.
    Is {
        mode: &'static str,
        size: u64,
        stamp: String,
    },
}

pub(super) struct Reader {
    top: OwnedFd,
    /// The folders on the way to the last path, each with its name.
    way: Vec<(Vec<u8>, OwnedFd)>,
}

impl Reader {
    pub(super) fn new(top: &Path) -> Result<Self> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let opened = rustix::fs::open(top, flags, Mode::empty());
        Ok(Self {
            top: opened.map_err(|error| at(top)(error.into()))?,
            way: Vec::new(),
        })
    }

    /// The folder that a path is in, and its name there.
    fn folder_of<'p>(&mut self, path: &'p [u8]) -> io::Result<(BorrowedFd<'_>, &'p OsStr)> {
        let mut parts: Vec<_> = path.split(|byte| *byte == b'/').collect();
        let name = parts.pop().unwrap_or_default();
        let known = self.way.iter().zip(&parts);
        let known = known.take_while(|((is, _), part)| is == *part).count();
        self.way.truncate(known);
        for part in &parts[known..] {
            let from = self
                .way
                .last()
                .map_or(self.top.as_fd(), |(_, fd)| fd.as_fd());
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let opened = rustix::fs::openat(from, OsStr::from_bytes(part), flags, Mode::empty())?;
            self.way.push((part.to_vec(), opened));
        }
        let folder = self
            .way
            .last()
            .map_or(self.top.as_fd(), |(_, fd)| fd.as_fd());
        Ok((folder, OsStr::from_bytes(name)))
    }

    fn about(&mut self, path: &[u8]) -> io::Result<Stat> {
        let (folder, name) = self.folder_of(path)?;
        Ok(rustix::fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW)?)
    }

    pub(super) fn look(&mut self, path: &[u8]) -> Look {
        match self.about(path) {
            Ok(about) => Look::of(&about),
            Err(error) => Look::failed(&error),
        }
    }

    /// Whether a folder is at this path, and no link on the way.
    pub(super) fn has_folder(&mut self, path: &[u8]) -> bool {
        let about = self.about(path);
        about.is_ok_and(|about| FileType::from_raw_mode(about.st_mode).is_dir())
    }

    /// Copies what is at each of these paths into a file in `into`, named by its number here. Ends
    /// early if the time is over.
    pub(super) fn copy(
        &mut self,
        paths: &[Vec<u8>],
        into: &Path,
        started: i128,
        pace: &Pace,
    ) -> Result<Vec<Copied>> {
        let mut all = Vec::new();
        for (number, path) in paths.iter().enumerate() {
            if pace.is_over() {
                break;
            }
            let to = into.join(number.to_string());
            all.push(self.copy_one(path, &to, started).map_err(at(&to))?);
        }
        Ok(all)
    }

    /// Fails only if the copy can't be written.
    fn copy_one(&mut self, path: &[u8], to: &Path, started: i128) -> io::Result<Copied> {
        let unread = |error: &io::Error| match Look::failed(error) {
            Look::Nothing => Copied::Nothing,
            _ => Copied::Left(String::new()),
        };
        let before = match self.look(path) {
            Look::Nothing => return Ok(Copied::Nothing),
            Look::Strange => return Ok(Copied::Left(String::new())),
            Look::Is(found) => found,
        };
        // Nobody else can read it, not even for a moment.
        let create = || {
            let mut options = OpenOptions::new();
            options.write(true).create(true).truncate(true).mode(0o600);
            options.open(to)
        };
        let (folder, name) = match self.folder_of(path) {
            Ok(there) => there,
            Err(error) => return Ok(unread(&error)),
        };
        if before.mode == "120000" {
            let target = match rustix::fs::readlinkat(folder, name, Vec::new()) {
                Ok(target) => target,
                // Another thing is in its place now.
                Err(_) => return Ok(Copied::Left(String::new())),
            };
            create()?.write_all(target.as_bytes())?;
            let is_same = matches!(self.look(path), Look::Is(after) if after.stamp == before.stamp);
            let stamp = if is_same {
                before.settled(started)
            } else {
                String::new()
            };
            return Ok(Copied::Is {
                mode: before.mode,
                size: target.as_bytes().len() as u64,
                stamp,
            });
        }
        // Not waiting for a pipe that is in its place now.
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = match rustix::fs::openat(folder, name, flags, Mode::empty()) {
            Ok(file) => File::from(file),
            Err(error) => return Ok(unread(&error.into())),
        };
        let Look::Is(before) = Look::of(&rustix::fs::fstat(&file)?) else {
            return Ok(Copied::Left(String::new()));
        };
        let left = |found: &Found| Copied::Left(format!("{} {}", found.size, found.modified));
        if before.size > LARGEST {
            return Ok(left(&before));
        }
        let mut target = create()?;
        let size = match read_into((&file).take(LARGEST + 1), &mut target) {
            Ok(size) => size,
            Err(Failed::Reading) => return Ok(Copied::Left(String::new())),
            Err(Failed::Writing(error)) => return Err(error),
        };
        let Look::Is(after) = Look::of(&rustix::fs::fstat(&file)?) else {
            return Ok(Copied::Left(String::new()));
        };
        // It grew while it was read.
        if size > LARGEST {
            return Ok(left(&after));
        }
        Ok(Copied::Is {
            mode: after.mode,
            size,
            stamp: if after.stamp == before.stamp {
                after.settled(started)
            } else {
                String::new()
            },
        })
    }
}

enum Failed {
    Reading,
    Writing(io::Error),
}

/// Says which side failed: a file that can't be read isn't kept, and a full disk ends it all.
fn read_into(mut from: impl Read, to: &mut File) -> std::result::Result<u64, Failed> {
    let mut buffer = [0; 64 * 1024];
    let mut size = 0;
    loop {
        match from.read(&mut buffer) {
            Ok(0) => return Ok(size),
            Ok(read) => {
                to.write_all(&buffer[..read]).map_err(Failed::Writing)?;
                size += read as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => return Err(Failed::Reading),
        }
    }
}

/// The names of the loose objects in a folder of Flab's own, and how much they take.
pub(super) fn inventory(folder: &Path) -> (HashSet<String>, u64) {
    let (mut names, mut size) = (HashSet::new(), 0);
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        let start = folder.file_name().map(OsStr::to_string_lossy);
        let start = start.filter(|name| name.len() == 2).unwrap_or_default();
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            // Neither of these follows a link.
            match entry.metadata() {
                Ok(about) if about.is_dir() => folders.push(entry.path()),
                Ok(about) => {
                    size += about.len();
                    if !start.is_empty() {
                        names.insert(format!("{start}{}", entry.file_name().to_string_lossy()));
                    }
                }
                Err(_) => {}
            }
        }
    }
    (names, size)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_name_has_only_parts_that_lead_further_in() {
        for good in [&b"a"[..], b"a/b", b".gitignore", b"a/..b", b"\xff"] {
            assert!(is_plain(good), "{good:?}");
        }
        for bad in [
            &b""[..],
            b"/a",
            b"a/",
            b"a//b",
            b"..",
            b"../a",
            b"a/../b",
            b"./a",
            b".git",
            b"a/.GIT/b",
        ] {
            assert!(!is_plain(bad), "{bad:?}");
        }
    }

    #[test]
    fn nothing_is_copied_through_a_link() {
        let all = tempfile::tempdir().unwrap();
        let path = |name: &str| all.path().join(name);
        for folder in ["top/d", "top/e", "out", "into"] {
            fs::create_dir_all(path(folder)).unwrap();
        }
        for (file, text) in [
            ("top/d/k", "in"),
            ("top/e/k", "in"),
            ("top/f", "in"),
            ("out/k", "OUT"),
        ] {
            fs::write(path(file), text).unwrap();
        }
        let paths = [&b"d/k"[..], b"e/k", b"f"].map(<[u8]>::to_vec);
        let pace = Pace::new(Duration::from_secs(60));
        let mut reader = Reader::new(&path("top")).unwrap();
        assert!(
            paths
                .iter()
                .all(|path| matches!(reader.look(path), Look::Is(_)))
        );

        // After the look, others are in their places.
        fs::rename(path("top/d"), path("d")).unwrap();
        symlink("../out", path("top/d")).unwrap();
        fs::remove_file(path("top/f")).unwrap();
        symlink("../out/k", path("top/f")).unwrap();
        let copied = reader.copy(&paths, &path("into"), 0, &pace).unwrap();
        assert_eq!(copied.len(), 3);
        assert!(matches!(copied[0], Copied::Nothing));
        assert!(matches!(
            copied[1],
            Copied::Is {
                mode: "100644",
                size: 2,
                ..
            }
        ));
        assert!(matches!(copied[2], Copied::Is { mode: "120000", .. }));
        for copy in fs::read_dir(path("into")).unwrap() {
            let text = fs::read_to_string(copy.unwrap().path()).unwrap();
            assert!(!text.contains("OUT"));
        }
        assert_eq!(fs::read_to_string(path("into/2")).unwrap(), "../out/k");
    }

    #[test]
    fn reading_ends_within_a_part_when_the_time_is_over() {
        let all = tempfile::tempdir().unwrap();
        fs::write(all.path().join("a"), "a").unwrap();
        let mut reader = Reader::new(all.path()).unwrap();
        let paths = [b"a".to_vec()];
        let copied = reader.copy(&paths, all.path(), 0, &Pace::new(Duration::ZERO));
        assert!(copied.unwrap().is_empty());
    }
}
