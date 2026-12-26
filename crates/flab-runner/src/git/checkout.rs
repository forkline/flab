//! A person's checkout, and what goes from it into the private copy of a conversation. See
//! `docs/decisions/0055-where-a-conversation-works.md`.
//!
//! Nothing here writes into the checkout, its index or its `.git`. Git gets an index of its own, and
//! its objects go to the private repository.

use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::{REPOSITORY, add_worktree, clone, commit_result, git, output, printed, tree_of};
use crate::{Error, Result, at};

/// Names ignored files that go along. Other tools read it too.
const INCLUDE: &str = ".worktreeinclude";
/// What the commit is called that has the files that were taken along.
const TAKEN: &str = "Your changes that weren't committed";

/// What a checkout looks like now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Checkout {
    /// The folder at its top, which a conversation has to name as its repository.
    pub repository: PathBuf,
    /// The full hash of the commit that it is on.
    pub commit: String,
    /// The files that aren't committed.
    pub changed: Vec<Changed>,
    /// The ignored files that [`INCLUDE`] names. Their content can be secret.
    pub included: Vec<Included>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Changed {
    /// From the top of the checkout.
    pub path: String,
    pub change: Change,
    /// Missing if there is no file any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// Why it can't be taken along.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stays: Option<Stays>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    New,
    Changed,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stays {
    /// It can lead out of the copy.
    Link,
    /// A repository inside this one.
    Repository,
    /// The name isn't UTF-8.
    Name,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Included {
    pub path: String,
    pub size: u64,
}

/// What a private copy has besides the commit.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Copied {
    /// The hash of the tree.
    pub tree: String,
    /// The commit with the files that were taken along, if there are any.
    pub base: Option<String>,
    /// The ignored files that are in it.
    pub included: Vec<String>,
}

/// Looks at the checkout that this folder is in. Fails with [`Error::Invalid`] if there is none that
/// can be copied.
pub async fn look(folder: &Path) -> Result<Checkout> {
    let cannot = |why: &str| Error::Invalid(format!("{} {why}", folder.display()));
    let mut top = git(folder, folder);
    top.args(["rev-parse", "--show-toplevel"]);
    // The words below are English.
    top.env("LC_ALL", "C");
    let mut top = printed(top).await.map_err(|error| match error {
        Error::Git(reason) if reason.contains("work tree") => {
            cannot("is a Git repository without files")
        }
        Error::Git(reason) if reason.contains("not a git repository") => {
            cannot("isn't in a Git repository")
        }
        error => error,
    })?;
    top.truncate(top.len().saturating_sub(1));
    let top = PathBuf::from(OsStr::from_bytes(&top));
    let mut head = git(&top, &top);
    head.args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
    let commit = output(head)
        .await
        .map_err(|_| cannot("has no commit yet"))?;

    let changed = changed(&top).await?;
    let names = included(&top).await?.into_iter();
    let included = names.filter_map(|path| {
        let size = fs::symlink_metadata(top.join(&path)).ok()?.size();
        Some(Included { path, size })
    });
    Ok(Checkout {
        commit: commit.trim().to_owned(),
        changed,
        included: included.collect(),
        repository: top,
    })
}

async fn changed(top: &Path) -> Result<Vec<Changed>> {
    let mut status = git(top, top);
    // An index that is refreshed would be written.
    status.args(["--no-optional-locks", "status", "--porcelain=v2", "-z"]);
    status.args(["--untracked-files=all", "--no-renames", "--no-ahead-behind"]);
    let listed = printed(status).await?;
    let mut changed = Vec::new();
    for entry in listed.split(|byte| *byte == 0) {
        let Some((change, is_repository, path)) = parse(entry) else {
            continue;
        };
        let about = match change {
            Change::Removed => None,
            _ => fs::symlink_metadata(top.join(OsStr::from_bytes(path))).ok(),
        };
        let name = str::from_utf8(path);
        let stays = if is_repository {
            Some(Stays::Repository)
        } else if about.as_ref().is_some_and(fs::Metadata::is_symlink) {
            Some(Stays::Link)
        } else {
            name.is_err().then_some(Stays::Name)
        };
        changed.push(Changed {
            path: String::from_utf8_lossy(path).into_owned(),
            change,
            size: about.map(|about| about.size()),
            stays,
        });
    }
    Ok(changed)
}

/// An entry of `git status --porcelain=v2`: what happened, whether it is a repository, and the path.
fn parse(entry: &[u8]) -> Option<(Change, bool, &[u8])> {
    let kind = entry.first()?;
    // Before the path are the state, whether it is a submodule, the modes and the hashes. The last
    // mode is the one of the file as it is now.
    let (fields, now) = match kind {
        b'1' => (9, 5),
        // In the middle of a merge, there are three sides.
        b'u' => (11, 6),
        b'?' => {
            let path = entry.get(2..)?;
            return Some((Change::New, path.ends_with(b"/"), path));
        }
        _ => return None,
    };
    let fields: Vec<_> = entry.splitn(fields, |byte| *byte == b' ').collect();
    let is_missing = |mode: &[u8]| mode == b"000000";
    let (before, now) = (*fields.get(3)?, *fields.get(now)?);
    let change = match (is_missing(before), is_missing(now)) {
        // It was only in the index.
        (true, true) if *kind == b'1' => return None,
        (_, true) => Change::Removed,
        (true, false) if *kind == b'1' => Change::New,
        _ => Change::Changed,
    };
    let is_repository = fields.get(2)?.starts_with(b"S");
    Some((change, is_repository, fields.last()?))
}

/// The files that Git ignores and [`INCLUDE`] names. Without links, and without names that can't be
/// written into a list of ignored files.
async fn included(top: &Path) -> Result<Vec<String>> {
    let list = top.join(INCLUDE);
    if !fs::symlink_metadata(&list).is_ok_and(|about| about.is_file()) {
        return Ok(Vec::new());
    }
    let mut named = git(top, top);
    named.args(["ls-files", "-z", "--others", "--ignored"]);
    named.arg("--exclude-from").arg(&list);
    let named = names(&printed(named).await?);
    let ignored = ignored(git(top, top), &named).await?;
    let files = ignored.into_iter().filter(|name| {
        let is_file = |about: fs::Metadata| about.is_file();
        fs::symlink_metadata(top.join(name)).is_ok_and(is_file) && !name.contains(['\n', '\r'])
    });
    Ok(files.collect())
}

/// Those of these files that Git ignores. One that is committed isn't ignored.
async fn ignored(mut check: Command, names: &[String]) -> Result<Vec<String>> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    check.args(["check-ignore", "-z", "--stdin"]);
    // 1 means that there are none.
    let printed = fed(check, names, &[0, 1]).await?;
    Ok(self::names(&printed))
}

fn names(list: &[u8]) -> Vec<String> {
    let names = list.split(|byte| *byte == 0);
    let names = names.filter(|name| !name.is_empty() && !name.ends_with(b"/"));
    names
        .filter_map(|name| Some(str::from_utf8(name).ok()?.to_owned()))
        .collect()
}

/// Gives a command a list of names, each with a zero after it, and returns what it prints.
async fn fed(mut command: Command, names: &[String], good: &[i32]) -> Result<Vec<u8>> {
    let failed = |error: io::Error| Error::Git(error.to_string());
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = command.stderr(Stdio::piped()).spawn().map_err(failed)?;
    let mut stdin = child.stdin.take().expect("it was piped");
    let write = async move {
        for name in names {
            stdin.write_all(name.as_bytes()).await?;
            stdin.write_all(b"\0").await?;
        }
        stdin.shutdown().await
    };
    // Both at once, because it may print while it still reads. If it ended early, it says why.
    let (_, output) = tokio::join!(write, child.wait_with_output());
    let output = output.map_err(failed)?;
    if output
        .status
        .code()
        .is_some_and(|code| good.contains(&code))
    {
        return Ok(output.stdout);
    }
    let message = String::from_utf8_lossy(&output.stderr);
    Err(Error::Git(message.trim().to_owned()))
}

/// Creates the private copy of a conversation, replacing one that was left half made: the commit,
/// the files in `take` as they are now in one more commit, and the ignored files in `include`.
pub(crate) async fn create_copy(
    checkout: &Path,
    commit: &str,
    take: &[String],
    include: &[String],
    run_dir: &Path,
    worktree: &Path,
) -> Result<Copied> {
    clone(checkout, run_dir, worktree).await?;
    let base = if take.is_empty() {
        commit.to_owned()
    } else {
        let tree = take_along(checkout, commit, take, run_dir).await?;
        commit_result(run_dir, checkout, commit, &tree, TAKEN).await?
    };
    add_worktree(run_dir, worktree, &base).await?;
    let included = copy_ignored(checkout, include, run_dir, worktree).await?;
    Ok(Copied {
        tree: tree_of(run_dir, &base).await?,
        base: (base != commit).then_some(base),
        included,
    })
}

/// Writes these files of the checkout into the private repository, on top of the commit. Returns the
/// tree.
async fn take_along(
    checkout: &Path,
    commit: &str,
    take: &[String],
    run_dir: &Path,
) -> Result<String> {
    let index = run_dir.join("taken.index");
    let repository = run_dir.join(REPOSITORY);
    // In the checkout, so that its settings count, such as for line ends.
    let in_checkout = || {
        let mut command = git(run_dir, checkout);
        // Otherwise a part of the index could go into the checkout's `.git`.
        command.args(["-c", "core.splitIndex=false"]);
        command
            .env("GIT_INDEX_FILE", &index)
            .env("GIT_OBJECT_DIRECTORY", repository.join("objects"));
        command
    };
    let mut read = in_checkout();
    read.args(["read-tree", commit]);
    output(read).await?;

    let secret = ignored(in_checkout(), take).await?;
    if let Some(name) = secret.first() {
        return Err(Error::Invalid(format!("{name:?} is ignored by Git")));
    }
    // If Git finds an object that it would write in the checkout's own store, it sets the date of
    // that file there. So for a moment, the private repository doesn't know that store.
    let borrows = repository.join("objects/info/alternates");
    let aside = repository.join("objects/info/alternates.aside");
    fs::rename(&borrows, &aside).map_err(at(&borrows))?;
    let mut add = in_checkout();
    add.args(["update-index", "-z", "--add", "--remove", "--replace"]);
    add.arg("--stdin");
    fed(add, take, &[0]).await?;
    let mut write = in_checkout();
    // Without it, Git misses the files that didn't change.
    write.args(["write-tree", "--missing-ok"]);
    let tree = output(write).await?.trim().to_owned();
    fs::rename(&aside, &borrows).map_err(at(&borrows))?;
    fs::remove_file(&index).map_err(at(&index))?;

    // Looked at in the result, because a file can become a link at any moment.
    let mut compare = git(run_dir, &repository);
    compare.args(["diff-tree", "-r", "-z", "--no-renames"]);
    compare.args([&format!("{commit}^{{tree}}"), &tree]);
    let changes = output(compare).await?;
    let mut changes = changes.split_terminator('\0');
    while let (Some(about), Some(name)) = (changes.next(), changes.next()) {
        // The mode before, and then the one now.
        let mode = about.split(' ').nth(1).unwrap_or_default();
        if !matches!(mode, "100644" | "100755" | "000000") {
            return Err(Error::Invalid(format!(
                "{name:?} is a link or a repository, and can't be taken along"
            )));
        }
    }
    Ok(tree)
}

/// Copies those of the files that are still ignored and named in [`INCLUDE`]. In the copy they are
/// ignored too, or they would become part of a branch.
async fn copy_ignored(
    checkout: &Path,
    include: &[String],
    run_dir: &Path,
    worktree: &Path,
) -> Result<Vec<String>> {
    if include.is_empty() {
        return Ok(Vec::new());
    }
    let wanted: HashSet<_> = include.iter().collect();
    let mut names = included(checkout).await?;
    names.retain(|name| wanted.contains(name) && stays_inside(worktree, Path::new(name)));

    let info = run_dir.join(REPOSITORY).join("info");
    fs::create_dir_all(&info).map_err(at(&info))?;
    let file = info.join("exclude");
    let lines: String = names.iter().map(|name| exactly(name)).collect();
    fs::write(&file, lines).map_err(at(&file))?;
    // The commit's own rules are stronger, and can say that one of them isn't ignored.
    let names = ignored(git(run_dir, worktree), &names).await?;

    let mut copied = Vec::new();
    for name in names {
        let (from, to) = (checkout.join(&name), worktree.join(&name));
        let copying = tokio::task::spawn_blocking(move || copy(&from, &to));
        let done = copying.await.expect("copying doesn't panic");
        done.map_err(at(&checkout.join(&name)))?;
        copied.push(name);
    }
    Ok(copied)
}

/// A line for `info/exclude` that means this file and no other.
fn exactly(name: &str) -> String {
    let mut line = String::from("/");
    for char in name.chars() {
        if matches!(char, '\\' | '*' | '?' | '[' | ' ') {
            line.push('\\');
        }
        line.push(char);
    }
    line.push('\n');
    line
}

/// Whether no folder on the way to this file is a link, and nothing is there yet.
fn stays_inside(top: &Path, name: &Path) -> bool {
    let is_plain = |part| matches!(part, Component::Normal(_));
    if !name.components().all(is_plain) || fs::symlink_metadata(top.join(name)).is_ok() {
        return false;
    }
    let mut folders = name.ancestors().skip(1);
    folders.all(|folder| match fs::symlink_metadata(top.join(folder)) {
        Ok(about) => about.is_dir(),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    })
}

/// Copies a file with its permissions. Never follows a link, and never overwrites anything.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.read(true);
    options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed());
    let mut source = options.open(from)?;
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut options = OpenOptions::new();
    // Nobody else can read it, not even for a moment.
    let mut target: File = options.write(true).create_new(true).mode(0o600).open(to)?;
    io::copy(&mut source, &mut target)?;
    target.flush()?;
    let mode = source.metadata()?.permissions().mode() & 0o777;
    target.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_of_git_says_what_happened_to_the_file() {
        let hashes = "aaaa bbbb";
        for (entry, expected) in [
            (
                format!("1 .M N... 100644 100644 100644 {hashes} a b"),
                Some((Change::Changed, false, "a b")),
            ),
            (
                format!("1 AM N... 000000 100644 100644 {hashes} a"),
                Some((Change::New, false, "a")),
            ),
            (format!("1 AD N... 000000 100644 000000 {hashes} a"), None),
            (
                format!("1 .D N... 100644 100644 000000 {hashes} a"),
                Some((Change::Removed, false, "a")),
            ),
            (
                format!("1 .M SCMU 160000 160000 160000 {hashes} a"),
                Some((Change::Changed, true, "a")),
            ),
            (
                format!("u UU N... 100644 100644 100644 100644 {hashes} cccc a\nb"),
                Some((Change::Changed, false, "a\nb")),
            ),
            (
                format!("u UD N... 100644 100644 000000 000000 {hashes} cccc a"),
                Some((Change::Removed, false, "a")),
            ),
            ("? a b".into(), Some((Change::New, false, "a b"))),
            ("? a/".into(), Some((Change::New, true, "a/"))),
            (String::new(), None),
        ] {
            let found = parse(entry.as_bytes());
            let expected = expected.map(|(change, is, path)| (change, is, path.as_bytes()));
            assert_eq!(found, expected, "{entry:?}");
        }
    }

    #[test]
    fn a_name_becomes_a_rule_for_only_that_file() {
        assert_eq!(exactly("a/.env"), "/a/.env\n");
        assert_eq!(exactly("#a *[1]?\\ "), "/#a\\ \\*\\[1]\\?\\\\\\ \n");
    }
}
