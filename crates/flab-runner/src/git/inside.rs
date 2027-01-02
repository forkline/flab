//! Repositories inside the copy, of which a tree only has a link to one commit.
//!
//! A link that the start commit has at that path is a submodule. Moving it to a commit that others
//! have is a change like any other. Every other link would leave work behind in the copy, and so
//! would files of a submodule that no commit of it has.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use super::own::{Own, head_named};
use super::{Differs, differing, links, links_of};
use crate::{Error, Result};

/// Why a link must not get out of the copy.
enum Why {
    /// The start commit has no repository there.
    Made,
    /// A submodule that was moved to a commit which only the copy has.
    Unsent(String),
    /// A submodule with files that no commit of it has.
    Uncommitted {
        files: Vec<String>,
        has_repository: bool,
    },
}

/// How many of such files are named.
const NAMED: usize = 3;

impl Why {
    fn says(&self, path: &str) -> String {
        match self {
            Why::Made => format!(
                "{path:?} is a repository of its own inside the copy. A branch would only get a \
                 link to it, and none of its files"
            ),
            Why::Unsent(commit) => format!(
                "the submodule {path:?} was moved to the commit {}, which is only in the copy. A \
                 branch would name a commit that nobody else has, and it would go with the copy",
                commit.get(..12).unwrap_or(commit)
            ),
            Why::Uncommitted { files, .. } => {
                let named: Vec<_> = files.iter().take(NAMED).map(|f| format!("{f:?}")).collect();
                let more = match files.len() - named.len() {
                    0 => String::new(),
                    more => format!(" and {more} more"),
                };
                format!(
                    "the submodule {path:?} has changes that aren't committed: {}{more}. A branch \
                     only gets a link to one of its commits, so they would go with the copy",
                    named.join(", ")
                )
            }
        }
    }

    fn advice(&self, folder: &Path) -> String {
        let folder = folder.display();
        match self {
            Why::Made => format!(
                "They are still in {folder}: to make them part of the result, remove `.git` \
                 there, and to keep them out, move the folder away"
            ),
            Why::Unsent(_) => format!(
                "It is still in {folder}: push it from there to where the submodule comes from, \
                 or check out the commit that the submodule had"
            ),
            Why::Uncommitted {
                has_repository: true,
                ..
            } => format!(
                "They are still in {folder}: commit them there and push that commit to where the \
                 submodule comes from, or undo them"
            ),
            Why::Uncommitted { .. } => format!(
                "They are still in {folder}, which has no repository: move them out of that folder"
            ),
        }
    }
}

/// The first link that would leave something behind, with its path from the top of the copy.
async fn first_link(
    run_dir: &Path,
    worktree: &Path,
    files: &[Differs],
) -> Result<Option<(String, Why)>> {
    for file in files {
        let Some(link) = &file.link else {
            continue;
        };
        if !link.was_link {
            return Ok(Some((file.path.clone(), Why::Made)));
        }
        if only_here(run_dir, &worktree.join(&file.path), &link.commit).await? {
            return Ok(Some((file.path.clone(), Why::Unsent(link.commit.clone()))));
        }
    }
    Ok(None)
}

/// The first submodule of `commit` with files that no commit of it has, also one that is on the
/// same commit as before, which no list of changed files has.
async fn first_uncommitted(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
) -> Result<Option<(String, Why)>> {
    for path in links_of(run_dir, commit).await? {
        let folder = worktree.join(&path);
        let files = uncommitted(run_dir, &folder, commit).await?;
        if !files.is_empty() {
            let why = Why::Uncommitted {
                files,
                has_repository: git_dirs(&folder).is_some(),
            };
            return Ok(Some((path.to_string_lossy().into_owned(), why)));
        }
    }
    Ok(None)
}

/// Fails if the files have a link that would leave something behind in the copy.
pub(crate) async fn none_inside(run_dir: &Path, worktree: &Path, files: &[Differs]) -> Result<()> {
    match first_link(run_dir, worktree, files).await? {
        None => Ok(()),
        Some((path, why)) => Err(Error::Invalid(why.says(&path))),
    }
}

/// Why no branch can be made of the copy as it is, if there is a reason: the one that making it
/// gives. `links` are those that are new or moved, and `repositories` those that nothing links.
pub(crate) async fn blocked(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
    links: &[Differs],
    repositories: &[String],
) -> Result<Option<String>> {
    if let Some(path) = repositories.first() {
        return Ok(Some(Why::Made.says(path)));
    }
    let found = match first_link(run_dir, worktree, links).await? {
        None => first_uncommitted(run_dir, worktree, commit).await?,
        found => found,
    };
    Ok(found.map(|(path, why)| why.says(&path)))
}

/// Like [`none_inside`], for a branch: also fails if a submodule of `commit` has files that the
/// branch wouldn't get.
pub(crate) async fn nothing_left(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
    files: &[Differs],
) -> Result<()> {
    none_inside(run_dir, worktree, files).await?;
    match first_uncommitted(run_dir, worktree, commit).await? {
        None => Ok(()),
        Some((path, why)) => Err(Error::Invalid(why.says(&path))),
    }
}

fn with_advice(worktree: &Path, (path, why): (String, Why)) -> String {
    let folder = worktree.join(&path);
    format!("{}. {}", why.says(&path), why.advice(&folder))
}

/// What a person should know of a copy that is only looked at: a submodule of `commit` has files
/// that no branch would get.
pub(crate) async fn uncommitted_note(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
) -> Option<String> {
    match first_uncommitted(run_dir, worktree, commit).await {
        Ok(found) => found.map(|found| with_advice(worktree, found)),
        Err(error) => Some(format!(
            "Flab can't tell whether a submodule has files that aren't committed: {error}"
        )),
    }
}

/// Says so if the tree has a link that would leave something behind, where the work still is, and
/// what a person can do about it. If the tree is to be a `result`, the same for files of a
/// submodule that aren't committed.
pub(crate) async fn repository_inside(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
    tree: &str,
    result: bool,
) -> Result<Option<String>> {
    let files = differing(run_dir, commit, tree).await?;
    let mut found = first_link(run_dir, worktree, &files).await?;
    if found.is_none() && result {
        found = first_uncommitted(run_dir, worktree, commit).await?;
    }
    Ok(found.map(|found| with_advice(worktree, found)))
}

/// The files of the submodule in `folder`, and of those inside it, that differ from the commit that
/// each is on, or that it doesn't have. Ignored ones don't count. Without a repository, every file
/// counts.
///
/// Git compares with an index and a Git folder of Flab's own, so it starts nothing that the
/// repository there says. Only its objects and the files that name its commit and what it ignores
/// are read.
async fn uncommitted(run_dir: &Path, folder: &Path, like: &str) -> Result<Vec<String>> {
    let mut found = BTreeSet::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(inner) = folders.pop() {
        let top = folder.join(&inner);
        // A link or a file in its place is a change of the copy itself.
        if !fs::symlink_metadata(&top).is_ok_and(|about| about.is_dir()) {
            continue;
        }
        let own = Own::new(run_dir, like)?;
        let index = own.folder().join("index");
        let git_dirs = git_dirs(&top);
        let objects = git_dirs.as_ref().map(|(_, common)| common.join("objects"));
        let there = |mut command: tokio::process::Command| {
            if let Some(objects) = &objects {
                command.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects);
            }
            command
        };
        let head = git_dirs
            .as_ref()
            .and_then(|(of, common)| head_named(of, common));
        let mut names = Vec::new();
        if let Some(head) = head {
            let mut read = there(own.staged(&top, &index));
            read.args(["read-tree", &head]);
            own.output(read).await?;
            let mut refresh = there(own.staged(&top, &index));
            refresh.args(["update-index", "-q", "--unmerged", "--refresh"]);
            own.output(refresh).await?;
            let mut changed = there(own.compared(&top, &index, "diff-files"));
            changed.args(["--name-only", "--no-renames", "-z"]);
            names = own.printed(changed).await?;
            for link in links(&own, &top, &index).await? {
                folders.push(inner.join(link));
            }
        }
        let mut others = there(own.staged(&top, &index));
        others.args(["ls-files", "-z", "--others", "--exclude-standard"]);
        others.args(["--directory", "--no-empty-directory"]);
        if let Some((_, common)) = &git_dirs {
            let excluded = common.join("info/exclude");
            if fs::metadata(&excluded).is_ok_and(|about| about.is_file()) {
                others.arg("--exclude-from").arg(excluded);
            }
        }
        names.extend(own.printed(others).await?);
        for name in names
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
        {
            let name = inner.join(OsStr::from_bytes(name));
            found.insert(name.to_string_lossy().into_owned());
        }
    }
    Ok(found.into_iter().collect())
}

/// Whether the repository in `folder` has the commit, and none of the branches that it fetched
/// and none of its tags does. Only its objects and the files that name those are read, never its
/// configuration, which the engine can write.
async fn only_here(run_dir: &Path, folder: &Path, commit: &str) -> Result<bool> {
    let Some((_, git_dir)) = git_dirs(folder) else {
        return Ok(false);
    };
    let own = Own::new(run_dir, commit)?;
    let command = || {
        let mut command = own.owned(run_dir);
        command.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", git_dir.join("objects"));
        // Without it, Git would miss the parents that a shallow clone doesn't have.
        if git_dir.join("shallow").is_file() {
            command.env("GIT_SHALLOW_FILE", git_dir.join("shallow"));
        }
        command
    };
    let mut there = command();
    there.args(["cat-file", "-e", &format!("{commit}^{{commit}}")]);
    if own.output(there).await.is_err() {
        return Ok(false);
    }
    let mut walk = command();
    walk.args([
        "rev-list",
        "--ignore-missing",
        "--max-count=1",
        commit,
        "--not",
    ]);
    walk.args(others_have(&git_dir));
    Ok(!own.output(walk).await?.trim().is_empty())
}

/// The Git folder of the working copy in `folder`, and the one of its repository.
pub(super) fn git_dirs(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot = folder.join(".git");
    let git_dir = if fs::metadata(&dot).ok()?.is_dir() {
        dot
    } else {
        folder.join(line_of(&dot)?.strip_prefix("gitdir: ")?)
    };
    // A further working copy of a repository keeps the objects with that one.
    match line_of(&git_dir.join("commondir")) {
        Some(common) => {
            let common = git_dir.join(common);
            Some((git_dir, common))
        }
        None => Some((git_dir.clone(), git_dir)),
    }
}

/// The first line of a plain file.
fn line_of(path: &Path) -> Option<String> {
    // Reading anything else, such as a pipe, might never end.
    if !fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    Some(text.lines().next()?.to_owned())
}

/// What the fetched branches and the tags name. A tag that was made in the copy looks like a
/// fetched one in these files, so it counts too.
fn others_have(git_dir: &Path) -> BTreeSet<String> {
    let is_hash = |text: &str| text.len() >= 40 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let mut found = BTreeSet::new();
    let packed = git_dir.join("packed-refs");
    if packed.is_file() {
        for line in fs::read_to_string(packed).unwrap_or_default().lines() {
            if let Some((hash, name)) = line.split_once(' ')
                && (name.starts_with("refs/remotes/") || name.starts_with("refs/tags/"))
                && is_hash(hash)
            {
                found.insert(hash.to_owned());
            }
        }
    }
    let mut folders = vec![git_dir.join("refs/remotes"), git_dir.join("refs/tags")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(entry.path());
            } else if let Some(hash) = line_of(&entry.path()).filter(|line| is_hash(line)) {
                found.insert(hash);
            }
        }
    }
    found
}
