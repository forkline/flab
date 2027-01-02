//! Makes the files of a folder as a tree has them, and brings a tree over from another
//! conversation. See `docs/decisions/0061-a-conversation.md#going-back-and-going-on-aside`.
//!
//! Only what differs between the tree of the folder as it is and the tree to go to is touched, and
//! a file only if it still holds what the first of them says. So what somebody writes meanwhile
//! stays, and is named. What no tree has, such as an ignored file, is never removed or replaced.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write as _};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags};
use serde::{Deserialize, Serialize};

use super::read::is_plain;
use super::{
    Files, Folder, Known, LARGEST, LINKED, LeftOut, Store, WORK, fit, is_private, lends, list_of,
};
use crate::git::view::apart;
use crate::git::{folder, start};
use crate::{Error, Result, at};

/// A file that stayed as it is, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    pub path: String,
    pub why: String,
}

impl Left {
    fn new(path: &[u8], why: impl Into<String>) -> Self {
        Self {
            path: String::from_utf8_lossy(path).into_owned(),
            why: why.into(),
        }
    }
}

const SYMLINK: &str = "120000";
const CHANGED: &str = "it changed since, so it stays as it is now";
const UNKEPT: &str = "something is at this path that no tree has, so it stays";
const SKIPPED: &str = "going back left it, so it stays as it is";
const GONE: &str = "its content of then isn't there any more, because Git removed it";

/// One file to change: what it holds now and what it is to hold, each as a mode and a hash.
struct Change {
    path: Vec<u8>,
    now: Option<(String, String)>,
    to: Option<(String, String)>,
}

/// A file that takes part, with the bytes of both sides.
struct Ready {
    path: Vec<u8>,
    now: Option<(String, Vec<u8>)>,
    to: Option<(String, Vec<u8>)>,
}

/// What is at a path of the folder.
enum Found {
    Nothing,
    File(String, Vec<u8>),
    Folder,
    Other,
}

impl Store {
    /// Keeps in this repository a tree of another conversation, with all its contents, which are
    /// read from the object folders in `from`. A file whose content isn't there any more is left
    /// out of it, and named.
    pub(crate) async fn adopt(
        &self,
        from: &[&Path],
        tree: &str,
        sha256: bool,
    ) -> Result<(String, Vec<Left>)> {
        self.prepare(sha256)?;
        folder::clear(&self.path, WORK);
        let mut list = self.git(None);
        lends(&mut list, from);
        let (mut files, _) = self.listing_with(list, tree, false).await?;
        let hashes: BTreeSet<String> = files
            .values()
            .filter(|(mode, _)| mode != LINKED)
            .map(|(_, hash)| hash.clone())
            .collect();
        let there = self.bring(from, &hashes).await?;
        let mut left = Vec::new();
        files.retain(|path, (mode, hash)| {
            let keep = mode == LINKED || there.contains_key(hash);
            if !keep {
                left.push(Left::new(path, GONE));
            }
            keep
        });
        let files = files
            .into_iter()
            .map(|(path, (mode, hash))| {
                let stamp = String::new();
                (path, Known { mode, hash, stamp })
            })
            .collect();
        let work = folder::Folder::new_in(&self.path, WORK)?;
        let tree = self.write_tree(work.path(), &files).await?;
        Ok((tree, left))
    }

    /// Copies into this repository what it hasn't got of these, and says which it has then.
    async fn bring(
        &self,
        from: &[&Path],
        hashes: &BTreeSet<String>,
    ) -> Result<HashMap<String, u64>> {
        let all = || hashes.iter().map(String::as_str);
        let here = self.sizes(None, all()).await?;
        let missing = all().filter(|hash| !here.contains_key(*hash));
        let mut list = String::new();
        for hash in missing {
            list.push_str(hash);
            list.push('\n');
        }
        if list.is_empty() {
            return Ok(here);
        }
        let mut check = self.git(None);
        lends(&mut check, from);
        check.args(["cat-file", "--batch-check"]);
        let printed = self.fed(check, list.into_bytes()).await?;
        let printed = String::from_utf8_lossy(&printed);
        let found: Vec<(String, u64)> = printed
            .lines()
            .filter_map(|line| {
                let (hash, about) = line.split_once(' ')?;
                let size = about.strip_prefix("blob ")?.parse().ok()?;
                Some((hash.to_owned(), size))
            })
            .collect();
        let mut parts = Vec::new();
        let mut rest = found.as_slice();
        while !rest.is_empty() {
            let (some, later) = rest.split_at(fit(rest.iter().map(|(_, size)| *size)));
            parts.push(some);
            rest = later;
        }
        // One that is broken keeps no other from being copied.
        while let Some(some) = parts.pop() {
            if self.move_in(from, some).await.is_err() && some.len() > 1 {
                let (one, other) = some.split_at(some.len() / 2);
                parts.extend([one, other]);
            }
        }
        self.sizes(None, all()).await
    }

    /// The contents with these hashes, which this repository has.
    async fn contents(&self, sizes: &HashMap<String, u64>) -> Result<HashMap<String, Vec<u8>>> {
        let all: Vec<_> = sizes.iter().collect();
        let mut rest = all.as_slice();
        let mut contents = HashMap::new();
        while !rest.is_empty() {
            let (some, later) = rest.split_at(fit(rest.iter().map(|(_, size)| **size)));
            rest = later;
            let list = list_of(some.iter().map(|(hash, _)| hash.as_bytes()));
            let list = list
                .into_iter()
                .map(|byte| if byte == 0 { b'\n' } else { byte });
            let mut read = self.git(None);
            read.args(["cat-file", "--batch"]);
            let printed = self.fed(read, list.collect()).await?;
            let mut printed = printed.as_slice();
            let strange = || Error::Git("it printed a content that Flab can't read".to_owned());
            while !printed.is_empty() {
                let end = printed.iter().position(|byte| *byte == b'\n');
                let (line, after) = printed.split_at(end.ok_or_else(strange)?);
                let line = str::from_utf8(line).map_err(|_| strange())?;
                let mut words = line.split(' ');
                let (hash, kind, size) = (words.next(), words.next(), words.next());
                let (hash, size) = hash
                    .zip(size)
                    .filter(|_| kind == Some("blob"))
                    .ok_or_else(strange)?;
                let size: usize = size.parse().map_err(|_| strange())?;
                let content = after.get(1..=size).ok_or_else(strange)?;
                contents.insert(hash.to_owned(), content.to_vec());
                printed = after.get(size + 2..).ok_or_else(strange)?;
            }
        }
        Ok(contents)
    }

    /// Makes what differs between the tree `now` of the folder and the tree `to` as `to` has it.
    /// `kept_out` is what each of them names as not being in it. `scratch` is a folder of the
    /// conversation, on the file system of the folder, for the files as they are written.
    ///
    /// It can be done again after a stop in the middle: what is there already is left alone.
    pub(crate) async fn restore(
        &self,
        borrowed: Option<&Path>,
        folder: &Folder,
        (now, to): (&str, &str),
        (kept_out, skip): ((&[LeftOut], &[LeftOut]), &[String]),
        scratch: &Path,
    ) -> Result<Vec<Left>> {
        self.check()?;
        let (before, _) = self.listing(borrowed, now, false).await?;
        let (after, _) = self.listing(borrowed, to, false).await?;
        let mut left = Vec::new();
        let mut changes = changes(&before, &after, kept_out, &mut left);
        changes.retain(|change| {
            let path = String::from_utf8_lossy(&change.path);
            let skipped = skip.iter().any(|one| touches(one, &path));
            if skipped {
                left.push(Left::new(&change.path, SKIPPED));
            }
            !skipped
        });

        let side = |change: &Change| [change.now.clone(), change.to.clone()];
        let hashes: BTreeSet<String> = changes
            .iter()
            .flat_map(side)
            .flatten()
            .map(|(_, hash)| hash)
            .collect();
        let there = self.bring(borrowed.as_slice(), &hashes).await?;
        let contents = self.contents(&there).await?;
        let mut ready = Vec::new();
        for change in changes {
            let with = |side: Option<(String, String)>| match side {
                Some((mode, hash)) => contents.get(&hash).map(|all| Some((mode, all.clone()))),
                None => Some(None),
            };
            match (with(change.now), with(change.to)) {
                (Some(now), Some(to)) => ready.push(Ready {
                    path: change.path,
                    now,
                    to,
                }),
                // Without what is there now, it could not be brought back.
                (None, _) => left.push(Left::new(
                    &change.path,
                    "Flab couldn't keep what it holds now, so it stays",
                )),
                (_, None) => left.push(Left::new(&change.path, GONE)),
            }
        }

        match fs::remove_dir_all(scratch) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(at(scratch)(error));
            }
            _ => {}
        }
        fs::create_dir(scratch).map_err(at(scratch))?;
        let top = folder.top.clone();
        let temp = scratch.to_owned();
        // The ignore rules first, because they say what may be removed.
        let (rules, ready): (Vec<_>, Vec<_>) = ready.into_iter().partition(|one| {
            let name = one.path.rsplit(|byte| *byte == b'/').next();
            name == Some(b".gitignore")
        });
        let mut writer = apart(move || {
            let mut writer = Writer::new(&top, temp)?;
            writer.all(&rules, &mut Vec::new())?;
            Ok((writer, left))
        })
        .await?;

        // One that Git ignores by now is no longer something that a tree has, so it isn't removed.
        let removed = ready.iter().filter(|one| one.to.is_none());
        let removed = removed.map(|one| one.path.as_slice());
        let ignored = self.ignored(folder, removed).await?;
        let (kept, ready): (Vec<_>, Vec<_>) = ready
            .into_iter()
            .partition(|one| one.to.is_none() && ignored.contains(&one.path));
        writer.1.extend(
            kept.iter()
                .map(|one| Left::new(&one.path, "Git ignores it, so it isn't removed")),
        );
        let (mut writer, mut left) = writer;
        let left = apart(move || {
            writer.all(&ready, &mut left)?;
            Ok(left)
        })
        .await;
        let _ = fs::remove_dir_all(scratch);
        left
    }

    /// Which of these paths Git ignores in the folder now, apart from what the conversation began
    /// with.
    async fn ignored<'p>(
        &self,
        folder: &Folder,
        paths: impl Iterator<Item = &'p [u8]>,
    ) -> Result<BTreeSet<Vec<u8>>> {
        let first = fs::read(self.path.join("first")).unwrap_or_default();
        let first: BTreeSet<&[u8]> = first.split(|byte| *byte == 0).collect();
        let paths: Vec<_> = paths.filter(|path| !first.contains(path)).collect();
        if paths.is_empty() {
            return Ok(BTreeSet::new());
        }
        let mut check = self.git(None);
        check.current_dir(&folder.top);
        let excludes = self.path.join("excludes");
        if excludes.exists() {
            let mut setting = std::ffi::OsString::from("core.excludesFile=");
            setting.push(&excludes);
            check.arg("-c").arg(setting);
        }
        check.args(["check-ignore", "--no-index", "-z", "--stdin"]);
        check.env("GIT_WORK_TREE", &folder.top);
        // It ends with 1 if none is ignored.
        let printed = start::fed(check, &paths, &[0, 1]).await?;
        Ok(super::names_in(&printed))
    }
}

/// Whether one of the two paths is the other one, or lies in it.
fn touches(one: &str, other: &str) -> bool {
    let (one, other) = (one.trim_end_matches('/'), other.trim_end_matches('/'));
    let in_it = |path: &str, folder: &str| {
        let rest = path.strip_prefix(folder);
        rest.is_some_and(|rest| rest.starts_with('/'))
    };
    one == other || in_it(one, other) || in_it(other, one)
}

/// What differs and may be changed. The rest that differs goes into `left`.
fn changes(
    before: &Files,
    after: &Files,
    (now_out, to_out): (&[LeftOut], &[LeftOut]),
    left: &mut Vec<Left>,
) -> Vec<Change> {
    let stamps = |side: &[LeftOut]| -> BTreeMap<Vec<u8>, String> {
        let all = side.iter();
        all.map(|one| (one.name(), one.stamp.clone())).collect()
    };
    let (now_out, to_out) = (stamps(now_out), stamps(to_out));
    let out: BTreeSet<&Vec<u8>> = now_out.keys().chain(to_out.keys()).collect();
    let in_folder = |path: &[u8]| {
        let mut folders = out.iter().filter(|one| one.ends_with(b"/"));
        folders.any(|one| path.starts_with(one))
    };
    // What isn't in the trees and changed since is named, because it stays as it is.
    for path in &out {
        if now_out.get(*path) != to_out.get(*path) {
            let why = if is_private(path) {
                "its name is usually private, so Flab keeps no copy of it. It stays as it is"
            } else {
                "it is larger than 5 MB or can't be read, so Flab keeps no copy of it. It stays as \
                 it is"
            };
            left.push(Left::new(path, why));
        }
    }
    let paths: BTreeSet<&Vec<u8>> = before.keys().chain(after.keys()).collect();
    let mut changes = Vec::new();
    for path in paths {
        let (now, to) = (before.get(path), after.get(path));
        if now == to || is_private(path) || out.contains(path) {
            continue;
        }
        let linked = |side: Option<&(String, String)>| side.is_some_and(|(mode, _)| mode == LINKED);
        if !is_plain(path) {
            left.push(Left::new(path, "Flab doesn't write a file with this name"));
        } else if linked(now) || linked(to) {
            let why = "it is a repository inside this one, which Flab doesn't change";
            left.push(Left::new(path, why));
        } else if in_folder(path) {
            left.push(Left::new(
                path,
                "it is in a folder that Flab doesn't look into",
            ));
        } else {
            changes.push(Change {
                path: path.clone(),
                now: now.cloned(),
                to: to.cloned(),
            });
        }
    }
    changes
}

/// Writes into the folder, each part of a path opened from the one before and none through a link.
struct Writer {
    top: OwnedFd,
    scratch: PathBuf,
    written: std::cell::Cell<u64>,
}

impl Writer {
    fn new(top: &Path, scratch: PathBuf) -> Result<Self> {
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let opened = rustix::fs::open(top, flags, Mode::empty());
        Ok(Self {
            top: opened.map_err(|error| at(top)(error.into()))?,
            scratch,
            written: std::cell::Cell::new(0),
        })
    }

    /// Removes what is to go, and then writes what is to be there, so that a file can take the
    /// place of a folder and the other way round.
    fn all(&mut self, ready: &[Ready], left: &mut Vec<Left>) -> Result<()> {
        let mut removed: Vec<_> = ready.iter().filter(|one| one.to.is_none()).collect();
        removed.sort_by(|one, other| other.path.cmp(&one.path));
        for one in removed {
            if let Err(why) = self.one(one) {
                left.push(Left::new(&one.path, why));
            }
        }
        for one in ready.iter().filter(|one| one.to.is_some()) {
            if let Err(why) = self.one(one) {
                left.push(Left::new(&one.path, why));
            }
        }
        Ok(())
    }

    /// Changes one file, or says why not.
    fn one(&mut self, one: &Ready) -> std::result::Result<(), String> {
        let mut parts: Vec<&[u8]> = one.path.split(|byte| *byte == b'/').collect();
        let name = OsStr::from_bytes(parts.pop().unwrap_or_default());
        let write = one.to.is_some();
        let folders = match self.open(&parts, write) {
            Ok(folders) => folders,
            // Without the folder there is no file, which is what is wanted.
            Err(error) if !write && error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(_) => return Err("a file or a link is on the way to it".to_owned()),
        };
        let folder = folders.last().map_or(self.top.as_fd(), AsFd::as_fd);
        let found = look(folder, name).map_err(|error| format!("it can't be read: {error}"))?;
        let is = |side: &Option<(String, Vec<u8>)>| match (&found, side) {
            (Found::Nothing, None) => true,
            (Found::File(mode, content), Some((wanted, bytes))) => {
                mode == wanted && content == bytes
            }
            _ => false,
        };
        if is(&one.to) {
            return Ok(());
        }
        // A folder that only has what was removed before can give way to a file.
        let gives_way = matches!(found, Found::Folder)
            && one.now.is_none()
            && rustix::fs::unlinkat(folder, name, AtFlags::REMOVEDIR).is_ok();
        if !gives_way && !is(&one.now) {
            let there = !matches!(found, Found::Nothing);
            return Err(if one.now.is_none() && there {
                UNKEPT.to_owned()
            } else {
                CHANGED.to_owned()
            });
        }
        match &one.to {
            None => {
                rustix::fs::unlinkat(folder, name, AtFlags::empty())
                    .map_err(|error| format!("it couldn't be removed: {error}"))?;
                self.tidy(&parts, &folders);
                Ok(())
            }
            Some((mode, content)) => self
                .write(folder, name, mode, content)
                .map_err(|error| format!("it couldn't be written: {error}")),
        }
    }

    /// The folders on the way, made if they are wanted and missing.
    fn open(&self, parts: &[&[u8]], make: bool) -> io::Result<Vec<OwnedFd>> {
        let mut all: Vec<OwnedFd> = Vec::new();
        for part in parts {
            let from = all.last().map_or(self.top.as_fd(), AsFd::as_fd);
            let part = OsStr::from_bytes(part);
            let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
            let opened = match rustix::fs::openat(from, part, flags, Mode::empty()) {
                Err(rustix::io::Errno::NOENT) if make => {
                    rustix::fs::mkdirat(from, part, Mode::from_raw_mode(0o777))?;
                    rustix::fs::openat(from, part, flags, Mode::empty())?
                }
                opened => opened?,
            };
            all.push(opened);
        }
        Ok(all)
    }

    /// Removes the folders that a removed file left empty, from the innermost.
    fn tidy(&self, parts: &[&[u8]], folders: &[OwnedFd]) {
        for (number, part) in parts.iter().enumerate().rev() {
            let from = match number.checked_sub(1) {
                Some(before) => folders[before].as_fd(),
                None => self.top.as_fd(),
            };
            let part = OsStr::from_bytes(part);
            if rustix::fs::unlinkat(from, part, AtFlags::REMOVEDIR).is_err() {
                break;
            }
        }
    }

    /// Writes beside the folder, and puts it into its place in one step.
    fn write(
        &self,
        folder: BorrowedFd<'_>,
        name: &OsStr,
        mode: &str,
        content: &[u8],
    ) -> io::Result<()> {
        self.written.set(self.written.get() + 1);
        let temp = self.scratch.join(self.written.get().to_string());
        if mode == SYMLINK {
            std::os::unix::fs::symlink(OsStr::from_bytes(content), &temp)?;
        } else {
            let runs = mode == "100755";
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            options.mode(if runs { 0o777 } else { 0o666 });
            let mut file = options.open(&temp)?;
            file.write_all(content)?;
            // One that was there keeps its permissions, unless it is to run now or not any more.
            if let Ok(there) = rustix::fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW)
                && FileType::from_raw_mode(there.st_mode) == FileType::RegularFile
                && (there.st_mode & 0o100 != 0) == runs
            {
                file.set_permissions(fs::Permissions::from_mode(there.st_mode & 0o7777))?;
            }
        }
        let moved = rustix::fs::renameat(CWD, &temp, folder, name);
        if moved.is_err() {
            let _ = fs::remove_file(&temp);
        }
        Ok(moved?)
    }
}

/// What is at a name in a folder, without following a link.
fn look(folder: BorrowedFd<'_>, name: &OsStr) -> io::Result<Found> {
    let about = match rustix::fs::statat(folder, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(about) => about,
        Err(rustix::io::Errno::NOENT) => return Ok(Found::Nothing),
        Err(error) => return Err(error.into()),
    };
    Ok(match FileType::from_raw_mode(about.st_mode) {
        FileType::Directory => Found::Folder,
        FileType::Symlink => {
            let target = rustix::fs::readlinkat(folder, name, Vec::new())?;
            Found::File(SYMLINK.to_owned(), target.into_bytes())
        }
        FileType::RegularFile if u64::try_from(about.st_size).is_ok_and(|size| size <= LARGEST) => {
            let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
            let file = File::from(rustix::fs::openat(folder, name, flags, Mode::empty())?);
            let mut content = Vec::new();
            file.take(LARGEST + 1).read_to_end(&mut content)?;
            let mode = if about.st_mode & 0o100 != 0 {
                "100755"
            } else {
                "100644"
            };
            Found::File(mode.to_owned(), content)
        }
        _ => Found::Other,
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::git::trees::{Pace, Taken};

    /// A folder with its trees.
    struct Kept {
        all: tempfile::TempDir,
        store: Store,
        folder: Folder,
    }

    impl Kept {
        fn new() -> Self {
            let all = tempfile::tempdir().unwrap();
            let [conversation, top] = ["conversation", "files"].map(|name| {
                let path = all.path().join(name);
                fs::create_dir(&path).unwrap();
                path
            });
            let folder = Folder {
                top,
                sha256: false,
                tracked: None,
                repository: None,
                place: None,
                excludes: None,
                is_copy: false,
            };
            let store = Store::new(&conversation);
            Self { all, store, folder }
        }

        fn write(&self, name: &str, content: impl AsRef<[u8]>) {
            let path = self.folder.top.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }

        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.folder.top.join(name)).ok()
        }

        fn remove(&self, name: &str) {
            fs::remove_file(self.folder.top.join(name)).unwrap();
        }

        async fn take(&self) -> Taken {
            let pace = Pace::new(Duration::from_secs(60));
            self.store.take(&self.folder, &pace).await.unwrap()
        }

        /// Returns the files that stayed as they are.
        async fn restore(&self, now: &Taken, to: &Taken) -> Vec<String> {
            let scratch = self.all.path().join("conversation/restore");
            let trees = (now.tree.as_str(), to.tree.as_str());
            let out = (&now.left_out[..], &to.left_out[..]);
            let left = self
                .store
                .restore(None, &self.folder, trees, (out, &[]), &scratch)
                .await
                .unwrap();
            assert!(!scratch.exists());
            left.into_iter().map(|one| one.path).collect()
        }

        /// What was there at first, and what an agent made of it.
        async fn work(&self) -> (Taken, Taken) {
            self.write(".gitignore", "*.log\n");
            self.write("changed", "one\n");
            self.write("removed", "here\n");
            self.write("renamed", "the same\n");
            self.write("script", "#!/bin/sh\n");
            let runs = fs::Permissions::from_mode(0o755);
            fs::set_permissions(self.folder.top.join("script"), runs).unwrap();
            std::os::unix::fs::symlink("changed", self.folder.top.join("link")).unwrap();
            self.write("becomes-a-folder", "a file\n");
            let first = self.take().await;

            self.write("changed", "one\ntwo\n");
            self.remove("removed");
            fs::rename(
                self.folder.top.join("renamed"),
                self.folder.top.join("new-name"),
            )
            .unwrap();
            self.write("made/deep/file", "new\n");
            self.remove("script");
            self.remove("link");
            self.remove("becomes-a-folder");
            self.write("becomes-a-folder/file", "inside\n");
            self.write("large", vec![b'x'; 6 << 20]);
            self.write(".env", "made up\n");
            self.write("output.log", "ignored\n");
            (first, self.take().await)
        }
    }

    #[tokio::test]
    async fn files_are_as_the_tree_has_them_and_can_be_as_before_again() {
        let kept = Kept::new();
        let (first, then) = kept.work().await;

        let left = kept.restore(&then, &first).await;
        assert_eq!(left, [".env", "large"]);
        assert_eq!(kept.read("changed").as_deref(), Some("one\n"));
        assert_eq!(kept.read("removed").as_deref(), Some("here\n"));
        assert_eq!(kept.read("renamed").as_deref(), Some("the same\n"));
        assert_eq!(kept.read("becomes-a-folder").as_deref(), Some("a file\n"));
        assert_eq!(kept.read("new-name"), None);
        assert!(!kept.folder.top.join("made").exists());
        let about = fs::metadata(kept.folder.top.join("script")).unwrap();
        assert_ne!(about.permissions().mode() & 0o100, 0);
        let target = fs::read_link(kept.folder.top.join("link")).unwrap();
        assert_eq!(target, Path::new("changed"));
        // What no tree has is as it was.
        assert_eq!(kept.read(".env").as_deref(), Some("made up\n"));
        assert_eq!(kept.read("output.log").as_deref(), Some("ignored\n"));
        assert_eq!(kept.read("large").unwrap().len(), 6 << 20);

        let now = kept.take().await;
        assert_eq!(kept.restore(&now, &then).await, Vec::<String>::new());
        assert_eq!(kept.take().await.tree, then.tree);
    }

    #[tokio::test]
    async fn what_somebody_wrote_since_stays() {
        let kept = Kept::new();
        let (first, then) = kept.work().await;
        kept.write("changed", "somebody\n");
        kept.write("removed", "somebody else's\n");
        kept.write("new-name", "more\n");

        let left = kept.restore(&then, &first).await;
        assert_eq!(left, [".env", "large", "new-name", "changed", "removed"]);
        assert_eq!(kept.read("changed").as_deref(), Some("somebody\n"));
        assert_eq!(kept.read("removed").as_deref(), Some("somebody else's\n"));
        assert_eq!(kept.read("new-name").as_deref(), Some("more\n"));
        assert_eq!(kept.read("renamed").as_deref(), Some("the same\n"));
    }

    #[tokio::test]
    async fn one_that_cant_be_written_is_named_and_a_second_go_finishes() {
        let kept = Kept::new();
        kept.write("closed/file", "one\n");
        kept.write("open", "one\n");
        let first = kept.take().await;
        kept.write("closed/file", "two\n");
        kept.write("open", "two\n");
        let then = kept.take().await;
        let closed = kept.folder.top.join("closed");
        let may = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
        may(0o555);

        let left = kept.restore(&then, &first).await;
        may(0o755);
        assert_eq!(left, ["closed/file"]);
        assert_eq!(kept.read("open").as_deref(), Some("one\n"));
        assert_eq!(kept.read("closed/file").as_deref(), Some("two\n"));
        // As after a stop in the middle: the same again does the rest.
        assert_eq!(kept.restore(&then, &first).await, Vec::<String>::new());
        assert_eq!(kept.read("closed/file").as_deref(), Some("one\n"));
    }

    #[tokio::test]
    async fn a_tree_comes_over_with_its_contents_and_names_what_is_gone() {
        let kept = Kept::new();
        kept.write("file", "one\n");
        let taken = kept.take().await;
        let objects = kept.all.path().join("conversation/trees.git/objects");

        let other = Kept::new();
        let (tree, left) = other
            .store
            .adopt(&[&objects], &taken.tree, false)
            .await
            .unwrap();
        assert_eq!((tree, left), (taken.tree.clone(), Vec::new()));

        // The content of "one".
        fs::remove_file(objects.join("56/26abf0f72e58d7a153368ba57db4c673c0e171")).unwrap();
        let (_, left) = Kept::new()
            .store
            .adopt(&[&objects], &taken.tree, false)
            .await
            .unwrap();
        assert_eq!(left, [Left::new(b"file", GONE)]);
    }
}
