//! Removing what is inside one folder of Flab's own, and nothing else.
//!
//! An engine wrote what is in a conversation's folder, and what it started may still run. So no path
//! is followed twice: the folder is opened, and everything in it is removed by its name in an open
//! folder. A link is removed as a link. A folder that somebody replaced with a link is refused.
//! See `docs/decisions/0088-finding-and-deleting.md`.

use std::collections::HashSet;
use std::ffi::{CString, OsStr};
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, RenameFlags};
use rustix::io::Errno;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, at};

/// Something that keeps adding files must not keep this going for ever.
const PATIENCE: Duration = Duration::from_secs(120);

/// As many of the things that stay are named.
const NAMED: usize = 20;

/// Something that couldn't be removed, such as a file that belongs to another account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Left {
    /// Where it is now, inside of the folder that was to be removed. `.` is the folder itself.
    pub path: String,
    pub why: String,
}

/// Which names are not to be removed although they could be, so that a test can make something stay
/// without a second account.
type Refuse<'a> = &'a dyn Fn(&OsStr) -> bool;

fn note(left: &mut Vec<Left>, path: &Path, why: impl ToString) {
    if left.len() < NAMED {
        left.push(Left {
            path: path.to_string_lossy().into_owned(),
            why: why.to_string(),
        });
    }
}

fn os(name: &CString) -> &OsStr {
    OsStr::from_bytes(name.to_bytes())
}

/// One name in a folder: not a path, and nothing that leads up.
fn check(name: &str) -> Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(Error::Invalid(format!(
            "{name:?} isn't the name of something inside this folder"
        )));
    }
    Ok(())
}

fn failed(path: &Path) -> impl FnOnce(Errno) -> Error + '_ {
    move |errno| at(path)(io::Error::from(errno))
}

fn refused(path: &Path) -> Error {
    Error::Refused(format!(
        "{} isn't the folder that Flab made there, such as a link that was put in its place, so Flab \
         removes nothing from it",
        path.display()
    ))
}

/// A folder of Flab's own, which may itself be reached through links.
fn open_base(path: &Path) -> Result<OwnedFd> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    rustix::fs::open(path, flags, Mode::empty()).map_err(failed(path))
}

fn kind_of(parent: BorrowedFd<'_>, name: &str) -> rustix::io::Result<FileType> {
    let about = rustix::fs::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)?;
    Ok(FileType::from_raw_mode(about.st_mode))
}

/// Gives the folder `from` in `base` the name `to`, if it is a folder. Says whether there was one.
pub fn rename(base: &Path, from: &str, to: &str) -> Result<bool> {
    check(from)?;
    check(to)?;
    let path = base.join(from);
    let parent = open_base(base)?;
    match kind_of(parent.as_fd(), from) {
        Err(Errno::NOENT) => return Ok(false),
        Err(errno) => return Err(failed(&path)(errno)),
        Ok(FileType::Directory) => {}
        Ok(_) => return Err(refused(&path)),
    }
    rustix::fs::renameat(&parent, from, &parent, to).map_err(failed(&path))?;
    rustix::fs::fsync(&parent).map_err(failed(base))?;
    Ok(true)
}

/// Removes the folder `name` in `base` with all that is in it, if it is there. It is refused if it is
/// a link, a file or another file system. What can't be removed stays, the rest goes, and what
/// stayed is returned.
pub fn folder(base: &Path, name: &str) -> Result<Vec<Left>> {
    let parent = open_base(base)?;
    let device = rustix::fs::fstat(&parent).map_err(failed(base))?.st_dev;
    remove_at(parent.as_fd(), name, &base.join(name), device, &|_| false)
}

/// The same for the folder `name` in the folder `sub` of `base`, which may not be a link either.
pub fn folder_in(base: &Path, sub: &str, name: &str) -> Result<Vec<Left>> {
    check(sub)?;
    let parent = open_base(base)?;
    let device = rustix::fs::fstat(&parent).map_err(failed(base))?.st_dev;
    let path = base.join(sub);
    match kind_of(parent.as_fd(), sub) {
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(errno) => return Err(failed(&path)(errno)),
        Ok(FileType::Directory) => {}
        Ok(_) => return Err(refused(&path)),
    }
    let inner = open_child(parent.as_fd(), OsStr::new(sub), &path, Some(device))?;
    remove_at(inner.as_fd(), name, &path.join(name), device, &|_| false)
}

/// `device` is the file system of the folder that `name` is in, and it has to be on the same one.
fn remove_at(
    parent: BorrowedFd<'_>,
    name: &str,
    path: &Path,
    device: u64,
    refuse: Refuse<'_>,
) -> Result<Vec<Left>> {
    check(name)?;
    match kind_of(parent, name) {
        Err(Errno::NOENT) => return Ok(Vec::new()),
        Err(errno) => return Err(failed(path)(errno)),
        Ok(FileType::Directory) => {}
        Ok(_) => return Err(refused(path)),
    }
    // If somebody put a link there since the look above, this fails.
    let top = open_child(parent, OsStr::new(name), path, Some(device))?;
    let mut left = empty(top.as_fd(), path, device, refuse)?;
    if left.is_empty() {
        if let Err(errno) = rustix::fs::unlinkat(parent, name, AtFlags::REMOVEDIR) {
            note(&mut left, Path::new("."), io::Error::from(errno));
        }
        rustix::fs::fsync(parent).map_err(failed(path))?;
    }
    Ok(left)
}

/// Removes the file `name` in `base`, or the link with that name. Never what a link leads to.
pub fn file(base: &Path, name: &str) -> Result<()> {
    check(name)?;
    let parent = open_base(base)?;
    match rustix::fs::unlinkat(&parent, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(()),
        Err(errno) => Err(failed(&base.join(name))(errno)),
    }
}

/// Moves `name` in `base` into the folder `into` of `base`, which is made if it isn't there. A
/// link or a file that is in the place of that folder goes. Says whether there was something to
/// move.
pub fn move_into(base: &Path, name: &str, into: &str) -> Result<bool> {
    check(name)?;
    check(into)?;
    let parent = open_base(base)?;
    let path = base.join(into);
    match kind_of(parent.as_fd(), into) {
        Err(Errno::NOENT) | Ok(FileType::Directory) => {}
        Err(errno) => return Err(failed(&path)(errno)),
        Ok(_) => file(base, into)?,
    }
    match rustix::fs::mkdirat(&parent, into, Mode::RWXU) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(errno) => return Err(failed(&path)(errno)),
    }
    let target = open_child(parent.as_fd(), OsStr::new(into), &path, None)?;
    let flags = RenameFlags::NOREPLACE;
    let moved = match rustix::fs::renameat_with(&parent, name, &target, name, flags) {
        Ok(()) => true,
        // It was moved before, and what has the name now is something new.
        Err(Errno::NOENT | Errno::EXIST) => false,
        Err(errno) => return Err(failed(&base.join(name))(errno)),
    };
    rustix::fs::fsync(&target).map_err(failed(&path))?;
    rustix::fs::fsync(&parent).map_err(failed(base))?;
    Ok(moved)
}

/// Opens a folder by its name in an open one, and makes sure that Flab can write in it: a tool can
/// leave folders that nobody may write to. `device` is the file system that it has to be on.
fn open_child(
    parent: BorrowedFd<'_>,
    name: &OsStr,
    path: &Path,
    device: Option<u64>,
) -> Result<OwnedFd> {
    let handle = OFlags::PATH | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let handle = rustix::fs::openat(parent, name, handle, Mode::empty());
    let handle = handle.map_err(|errno| match errno {
        Errno::NOTDIR | Errno::LOOP => refused(path),
        errno => failed(path)(errno),
    })?;
    let about = rustix::fs::fstat(&handle).map_err(failed(path))?;
    if device.is_some_and(|device| device != about.st_dev) {
        return Err(Error::Invalid(format!(
            "another file system is mounted at {}, and Flab removes nothing there",
            path.display()
        )));
    }
    // Through the handle, so it is this folder whatever has its name by now.
    let own = format!("/proc/self/fd/{}", handle.as_raw_fd());
    let mode = Mode::from_raw_mode(about.st_mode) | Mode::RWXU;
    // Another account's folder can't be changed. What that stops is said when it does.
    let _ = rustix::fs::chmod(own, mode);
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    rustix::fs::openat(&handle, ".", flags, Mode::empty()).map_err(failed(path))
}

fn names(folder: BorrowedFd<'_>, path: &Path) -> Result<Vec<CString>> {
    let mut names = Vec::new();
    for entry in Dir::read_from(folder).map_err(failed(path))? {
        let name = entry.map_err(failed(path))?.file_name().to_owned();
        if name.to_bytes() != b"." && name.to_bytes() != b".." {
            names.push(name);
        }
    }
    Ok(names)
}

/// Removes all that is in an open folder, and goes on with the rest where something can't be
/// removed.
///
/// It goes one level into a folder and moves the folders that it finds there up into `top`, so
/// that however deep they are, it needs two open folders and no more.
fn empty(top: BorrowedFd<'_>, path: &Path, device: u64, refuse: Refuse<'_>) -> Result<Vec<Left>> {
    let started = Instant::now();
    let mut moved = 0_u64;
    let mut left = Vec::new();
    // What has something that stays.
    let mut stuck = HashSet::new();
    loop {
        let mut all = names(top, path)?;
        all.retain(|name| !stuck.contains(name));
        if all.is_empty() {
            return Ok(left);
        }
        if started.elapsed() > PATIENCE {
            note(&mut left, Path::new("."), "something keeps writing into it");
            return Ok(left);
        }
        for name in all {
            // Where it is now, which is where somebody finds it.
            let shown = PathBuf::from(os(&name));
            let inner = path.join(&shown);
            let child = match unlink(top, &name, refuse) {
                Ok(true) => continue,
                Ok(false) => open_child(top, os(&name), &inner, Some(device)),
                Err(errno) => Err(failed(&inner)(errno)),
            };
            let (child, all_below) = match child.and_then(|child| {
                let below = names(child.as_fd(), &inner)?;
                Ok((child, below))
            }) {
                Ok(found) => found,
                Err(error) => {
                    note(&mut left, &shown, error);
                    stuck.insert(name);
                    continue;
                }
            };
            let mut whole = true;
            for below in all_below {
                let shown = shown.join(os(&below));
                let inner = path.join(&shown);
                let done = match unlink(child.as_fd(), &below, refuse) {
                    Ok(true) => continue,
                    // Only a folder that can be written to can be moved.
                    Ok(false) => open_child(child.as_fd(), os(&below), &inner, Some(device))
                        .and_then(|_| move_up(child.as_fd(), &below, top, &mut moved, &inner)),
                    Err(errno) => Err(failed(&inner)(errno)),
                };
                match done {
                    Ok(()) => {}
                    Err(error) => {
                        note(&mut left, &shown, error);
                        whole = false;
                    }
                }
            }
            if !whole {
                stuck.insert(name);
                continue;
            }
            match rustix::fs::unlinkat(top, &name, AtFlags::REMOVEDIR) {
                // Something was added meanwhile. The next round sees it.
                Ok(()) | Err(Errno::NOENT | Errno::NOTEMPTY) => {}
                Err(errno) => {
                    note(&mut left, &shown, io::Error::from(errno));
                    stuck.insert(name);
                }
            }
        }
    }
}

/// Removes anything but a folder. Says whether it is gone.
fn unlink(folder: BorrowedFd<'_>, name: &CString, refuse: Refuse<'_>) -> rustix::io::Result<bool> {
    if refuse(os(name)) {
        return Err(Errno::PERM);
    }
    match rustix::fs::unlinkat(folder, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT) => Ok(true),
        Err(Errno::ISDIR) => Ok(false),
        Err(errno) => Err(errno),
    }
}

/// Gives it a free name in `top`.
fn move_up(
    from: BorrowedFd<'_>,
    name: &CString,
    top: BorrowedFd<'_>,
    moved: &mut u64,
    path: &Path,
) -> Result<()> {
    loop {
        *moved += 1;
        let to = CString::new(format!("~{moved}")).expect("it has no NUL");
        match rustix::fs::renameat_with(from, name, top, &to, RenameFlags::NOREPLACE) {
            Err(Errno::EXIST) => {}
            Ok(()) | Err(Errno::NOENT) => return Ok(()),
            Err(errno) => return Err(failed(path)(errno)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    /// A folder to remove, and beside it things that have to stay.
    fn setup() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        fs::create_dir_all(base.join("own/a/b")).unwrap();
        fs::create_dir_all(dir.path().join("outside/deep")).unwrap();
        fs::write(dir.path().join("outside/deep/kept"), "kept").unwrap();
        fs::write(base.join("own/a/b/file"), "x").unwrap();
        (dir, base)
    }

    fn outside_is_whole(dir: &Path) {
        let kept = fs::read_to_string(dir.join("outside/deep/kept")).unwrap();
        assert_eq!(kept, "kept");
        let mode = fs::metadata(dir.join("outside/deep"))
            .unwrap()
            .permissions();
        assert_ne!(mode.mode() & 0o200, 0);
    }

    #[test]
    fn links_are_removed_and_never_followed() {
        let (dir, base) = setup();
        let outside = dir.path().join("outside");
        symlink(&outside, base.join("own/to-folder")).unwrap();
        symlink(outside.join("deep/kept"), base.join("own/a/to-file")).unwrap();
        symlink("../../..", base.join("own/a/b/up")).unwrap();
        symlink("/nowhere", base.join("own/a/b/dangling")).unwrap();
        fs::hard_link(outside.join("deep/kept"), base.join("own/a/hard")).unwrap();
        assert_eq!(folder(&base, "own").unwrap(), []);
        assert!(!base.join("own").exists());
        outside_is_whole(dir.path());
    }

    #[test]
    fn what_cannot_be_removed_stays_and_is_named_and_the_rest_goes() {
        let (dir, base) = setup();
        let own = base.join("own");
        for file in ["said", "a/stays", "a/b/stays", "a/b/goes", "z/goes"] {
            fs::create_dir_all(own.join(file).parent().unwrap()).unwrap();
            fs::write(own.join(file), "text").unwrap();
        }
        let parent = open_base(&base).unwrap();
        let device = rustix::fs::fstat(&parent).unwrap().st_dev;
        let refuse = |name: &OsStr| name == "stays";
        let left = remove_at(parent.as_fd(), "own", &own, device, &refuse).unwrap();
        let mut paths: Vec<_> = left.iter().map(|one| one.path.as_str()).collect();
        paths.sort_unstable();
        assert_eq!(paths.len(), 2, "{left:?}");
        // Where each is now, also what was moved on the way.
        for path in paths {
            assert!(own.join(path).is_file(), "{path}");
        }
        assert!(left[0].why.contains("not permitted"), "{left:?}");
        for gone in ["said", "z", "a/b"] {
            assert!(!own.join(gone).exists(), "{gone}");
        }
        outside_is_whole(dir.path());
    }

    #[test]
    fn a_folder_on_another_file_system_than_the_one_it_is_in_is_refused() {
        let (_dir, base) = setup();
        let parent = open_base(&base).unwrap();
        let device = rustix::fs::fstat(&parent).unwrap().st_dev;
        // Without a second account nothing can be mounted here, so the folder around it is made
        // to look as if it were somewhere else.
        let own = base.join("own");
        let error = remove_at(parent.as_fd(), "own", &own, device + 1, &|_| false);
        let error = error.unwrap_err().to_string();
        assert!(error.contains("another file system"), "{error}");
        assert!(own.join("a/b/file").exists());
    }

    #[test]
    fn a_folder_that_is_a_link_or_a_name_that_leads_elsewhere_is_refused() {
        let (dir, base) = setup();
        symlink(dir.path().join("outside"), base.join("link")).unwrap();
        fs::write(base.join("plain"), "x").unwrap();
        for name in ["link", "plain"] {
            let error = folder(&base, name).unwrap_err().to_string();
            assert!(error.contains("removes nothing"), "{name}: {error}");
            assert!(rename(&base, name, "moved").is_err(), "{name}");
        }
        for name in ["..", ".", "", "../outside", "own/a", "/etc", "a\0"] {
            assert!(folder(&base, name).is_err(), "{name:?}");
            assert!(file(&base, name).is_err(), "{name:?}");
            assert!(rename(&base, "own", name).is_err(), "{name:?}");
            assert!(rename(&base, name, "moved").is_err(), "{name:?}");
        }
        assert!(base.join("own/a/b/file").exists());
        assert!(fs::symlink_metadata(base.join("link")).is_ok());
        outside_is_whole(dir.path());
        // A link with that name goes, and not what it leads to.
        file(&base, "link").unwrap();
        outside_is_whole(dir.path());
        assert_eq!(folder(&base, "gone already").unwrap(), []);
    }

    #[test]
    fn a_deep_tree_and_folders_that_nobody_may_write_to_go_too() {
        let (dir, base) = setup();
        let mut deep = base.join("own");
        for _ in 0..200 {
            deep.push("d");
        }
        fs::create_dir_all(&deep).unwrap();
        fs::write(deep.join("end"), "x").unwrap();
        // Names like the ones that this gives to what it moves.
        fs::create_dir_all(base.join("own/~1/x")).unwrap();
        fs::write(base.join("own/~2"), "x").unwrap();
        for locked in ["own/a/b", "own/a", "own/~1"] {
            let mode = fs::Permissions::from_mode(0o000);
            fs::set_permissions(base.join(locked), mode).unwrap();
        }
        assert_eq!(folder(&base, "own").unwrap(), []);
        assert!(!base.join("own").exists());
        outside_is_whole(dir.path());
    }

    #[test]
    fn what_is_moved_never_goes_through_a_link() {
        let (dir, base) = setup();
        symlink(dir.path().join("outside"), base.join("away")).unwrap();
        assert!(move_into(&base, "own", "away").unwrap());
        assert!(base.join("away/own/a/b/file").exists());
        assert!(!dir.path().join("outside/own").exists());
        symlink(dir.path().join("outside"), base.join("link")).unwrap();
        assert!(folder_in(&base, "link", "deep").is_err());
        outside_is_whole(dir.path());
    }
}
