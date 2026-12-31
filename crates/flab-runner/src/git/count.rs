//! How much of a working copy differs from a commit, without storing what any file holds. It reads
//! what [`super::stage`] would take, and writes only into a folder that goes with [`CopyNow`].
//!
//! Git compares an index of Flab's own with the files. The paths of that index are those that
//! `stage` would have, and what it knows of their content is what the commit has, or nothing. So a
//! large or a new file is read, and never becomes an object of a repository.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use super::own::Own;
use super::{Differs, Link, a_folder, relink};
use crate::{Result, at};

/// The mode of a link to another repository.
const LINK: &[u8] = b"160000";

pub(crate) struct CopyNow {
    own: Own,
    worktree: PathBuf,
    index: PathBuf,
    /// The files that `stage` would take.
    files: BTreeSet<Vec<u8>>,
    /// The links to other repositories in the commit that the copy is on.
    links: BTreeMap<Vec<u8>, Vec<u8>>,
    /// Repositories in the copy that no commit links. Git doesn't go into them.
    repositories: Vec<String>,
}

/// How the copy differs from a commit.
pub(crate) struct Against {
    /// As many as [`super::differing`] would name for the tree of what the copy holds.
    pub files: usize,
    pub added: u64,
    pub removed: u64,
    /// The links to other repositories that are new or on another commit.
    pub links: Vec<Differs>,
}

impl CopyNow {
    /// `like` is the commit that the copy was made from.
    pub(crate) async fn open(run_dir: &Path, worktree: &Path, like: &str) -> Result<Self> {
        a_folder(worktree)?;
        let own = Own::keeping_nothing(run_dir, like)?.with_large_files_from("1m");
        let head = own.head().await.unwrap_or_else(|| like.to_owned());
        let of_head = own.folder().join("head");
        let mut read = own.staged(worktree, &of_head);
        read.args(["read-tree", &head]);
        own.output(read).await?;

        let mut files = BTreeSet::new();
        let mut links = BTreeMap::new();
        for (path, (mode, hash)) in entries(&own, worktree, &of_head).await? {
            if mode == LINK {
                links.insert(path, hash);
            } else if is_file(worktree, &path) {
                files.insert(path);
            }
        }
        let mut list = own.staged(worktree, &of_head);
        list.args(["ls-files", "-z", "--others", "--exclude-standard"]);
        let listed = own.printed(list).await?;
        let mut repositories = Vec::new();
        for path in listed.split(|byte| *byte == 0) {
            match path.strip_suffix(b"/") {
                // A repository is listed as its folder.
                Some(folder) => repositories.push(String::from_utf8_lossy(folder).into_owned()),
                None if !path.is_empty() => {
                    files.insert(path.to_vec());
                }
                None => {}
            }
        }
        let index = own.folder().join("index");
        Ok(Self {
            own,
            worktree: worktree.to_owned(),
            index,
            files,
            links,
            repositories,
        })
    }

    pub(crate) fn repositories(&self) -> &[String] {
        &self.repositories
    }

    /// After the first time, only the files that differ are read again.
    pub(crate) async fn against(&self, commit: &str) -> Result<Against> {
        let (own, worktree, index) = (&self.own, &self.worktree, &self.index);
        // Keeps what is known of the files that are the same in both commits.
        let mut read = own.staged(worktree, index);
        read.args(["read-tree", "-i", "-m", commit]);
        own.output(read).await?;
        let base = entries(own, worktree, index).await?;
        self.take_paths(&base, commit.len() == 64).await?;

        let linked: Vec<_> = self.links.keys().map(|path| os(path)).collect();
        relink(own, worktree, index, &linked).await?;

        let mut refresh = own.staged(worktree, index);
        refresh.args(["update-index", "-q", "--unmerged", "--refresh"]);
        own.output(refresh).await?;

        // What `.gitmodules` says to ignore is as it was in the index, as `stage` leaves it. So
        // the links are compared below, from the two indexes, and not with the folders.
        let mut differ = own.compared_apart_from_links(worktree, index, "diff-index");
        differ.args(["--raw", "--numstat", "-z", "--no-renames"]);
        differ.args(["--no-ext-diff", "--no-textconv", commit, "--"]);
        let printed = own.printed(differ).await?;
        let mut against = Against {
            files: self.repositories.len(),
            added: 0,
            removed: 0,
            links: Vec::new(),
        };
        let mut parts = printed.split(|byte| *byte == 0);
        while let Some(part) = parts.next() {
            if part.starts_with(b":") {
                // The path of it follows.
                parts.next();
                against.files += 1;
                continue;
            }
            // How many lines are new and gone, and the path. For a binary file, both are `-`.
            let mut numbers = part.split(|byte| *byte == b'\t').map(number);
            against.added += numbers.next().unwrap_or(0);
            against.removed += numbers.next().unwrap_or(0);
        }
        let now = entries(own, worktree, index).await?;
        // A link is one line, the commit that it is on. A file that took the place of one, or
        // gave its place to one, is named above.
        for (path, (mode, hash)) in &now {
            let before = base.get(path);
            if mode != LINK || before.is_some_and(|(of, was)| of == LINK && was == hash) {
                continue;
            }
            let was_link = before.is_some_and(|(of, _)| of == LINK);
            if before.is_none() || was_link {
                against.files += 1;
                against.added += 1;
                against.removed += u64::from(was_link);
            }
            against.links.push(Differs {
                letter: 'M',
                link: Some(Link {
                    was_link,
                    commit: String::from_utf8_lossy(hash).into_owned(),
                }),
                path: String::from_utf8_lossy(path).into_owned(),
            });
        }
        for (path, (mode, _)) in &base {
            if mode == LINK && !now.contains_key(path) {
                against.files += 1;
                against.removed += 1;
            }
        }
        Ok(against)
    }

    /// Gives the index the paths that `stage` would have. It holds those of `base` now.
    async fn take_paths(&self, base: &Entries, is_long: bool) -> Result<()> {
        // Of an empty file, in both kinds of repository. For a path that the commit doesn't have,
        // Git only takes it as "something is there", and reads the file.
        let (empty, none) = if is_long {
            (
                "473a0f4c3be8a93681a267e3b1e9a7dcda1185436fe141f7749120a303721813",
                "0".repeat(64),
            )
        } else {
            ("e69de29bb2d1d6434b8b29ae775ad8c2e48c5391", "0".repeat(40))
        };
        let mut lines = Vec::new();
        let mut line = |mode: &[u8], hash: &[u8], path: &[u8]| {
            for part in [mode, b" ", hash, b"\t", path, b"\0"] {
                lines.extend_from_slice(part);
            }
        };
        // Those that go are first, so that a file can take the place of a folder.
        for path in base.keys() {
            if !self.files.contains(path) && !self.links.contains_key(path) {
                line(b"0", none.as_bytes(), path);
            }
        }
        for path in &self.files {
            if base.get(path).is_none_or(|(mode, _)| mode == LINK) {
                line(b"100644", empty.as_bytes(), path);
            }
        }
        for (path, hash) in &self.links {
            line(LINK, hash, path);
        }
        if lines.is_empty() {
            return Ok(());
        }
        let file = self.own.folder().join("paths");
        fs::write(&file, lines).map_err(at(&file))?;
        let mut update = self.own.staged(&self.worktree, &self.index);
        update.args(["update-index", "-z", "--index-info"]);
        update.stdin(Stdio::from(File::open(&file).map_err(at(&file))?));
        self.own.output(update).await?;
        Ok(())
    }
}

/// For each path, its mode and hash.
type Entries = BTreeMap<Vec<u8>, (Vec<u8>, Vec<u8>)>;

async fn entries(own: &Own, worktree: &Path, index: &Path) -> Result<Entries> {
    let mut list = own.staged(worktree, index);
    list.args(["ls-files", "-z", "--stage"]);
    let listed = own.printed(list).await?;
    let entries = listed.split(|byte| *byte == 0).filter_map(|entry| {
        let tab = entry.iter().position(|byte| *byte == b'\t')?;
        let mut about = entry[..tab].split(|byte| *byte == b' ');
        let (mode, hash) = (about.next()?, about.next()?);
        Some((entry[tab + 1..].to_vec(), (mode.to_vec(), hash.to_vec())))
    });
    Ok(entries.collect())
}

/// Whether there is a file or a link at this path, in folders and behind no link, as Git sees it.
fn is_file(worktree: &Path, path: &[u8]) -> bool {
    let mut at = worktree.to_owned();
    let mut parts = path.split(|byte| *byte == b'/').peekable();
    while let Some(part) = parts.next() {
        at.push(OsStr::from_bytes(part));
        let Ok(about) = fs::symlink_metadata(&at) else {
            return false;
        };
        if parts.peek().is_none() {
            return about.is_file() || about.is_symlink();
        }
        if !about.is_dir() {
            return false;
        }
    }
    false
}

fn os(path: &[u8]) -> std::ffi::OsString {
    OsStr::from_bytes(path).to_owned()
}

fn number(text: &[u8]) -> u64 {
    std::str::from_utf8(text)
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(0)
}
