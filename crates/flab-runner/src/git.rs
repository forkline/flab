//! What Flab needs from git, and the run's own copy of the repository.
//!
//! A worktree of the user's repository would share its stash, branches and configuration, so an
//! engine that runs `git stash` would change them. Instead, each run gets a small private
//! repository that borrows the user's objects, and its worktree belongs to that one.

pub mod checkout;
mod count;
pub mod elsewhere;
pub mod files;
mod folder;
mod inside;
pub mod outward;
mod own;
mod start;
pub mod strange;
pub mod trees;
mod unkept;
mod view;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use serde::Serialize;
use tokio::process::Command;

use crate::run::Branch;
use crate::{Error, Result, at, process};
pub(crate) use count::CopyNow;
pub(crate) use inside::{blocked, none_inside, nothing_left, repository_inside, uncommitted_note};
use own::Own;
pub use start::{Answer, REASON, ask, in_a_new, in_the_persons_name, outside};
use start::{output, printed};
pub use unkept::{Unkept, unkept};
pub(crate) use unkept::{branches as own_branches, has_commit, other_worktrees};
pub(crate) use view::apart;
pub use view::{Place, Settings, View};

const REPOSITORY: &str = "repo.git";
/// Of the paths that one command gets, in bytes. Every system that Flab runs on takes more.
const MOST_ARGUMENTS: usize = 100_000;

/// The full hash of a commit in the user's repository. Nothing is fetched for it.
pub async fn resolve(repository: &Path, commit: &str) -> Result<String> {
    let view = View::get(repository).await?;
    let mut command = view.git_in(repository);
    command.args(["rev-parse", "--verify", "--quiet", "--end-of-options"]);
    command.arg(format!("{commit}^{{commit}}"));
    let hash = output(command).await.map_err(|_| {
        Error::Invalid(format!(
            "there is no commit {commit:?} in {}",
            repository.display()
        ))
    })?;
    Ok(hash.trim().to_owned())
}

/// A branch that a private copy can start from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StartBranch {
    /// As Git names it, so with the remote's name if it is only there.
    pub name: String,
    pub commit: String,
    /// No branch of the user's own has this name.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub remote: bool,
}

/// So many of each kind are offered, the latest first.
const MOST_BRANCHES: usize = 100;

/// The user's branches, and those that only a remote has, as they are here now. Nothing is fetched.
pub async fn start_branches(repository: &Path) -> Result<Vec<StartBranch>> {
    let view = View::get(repository).await?;
    let mut command = view.git_in(repository);
    command.args(["for-each-ref", "--sort=-committerdate"]);
    // A symbolic one, such as `origin/HEAD`, is another name for one that is listed.
    command.arg("--format=%(if)%(symref)%(then)%(else)%(objectname) %(refname)%(end)");
    command.args(["refs/heads", "refs/remotes"]);
    let all = output(command).await?;
    let all: Vec<_> = all
        .lines()
        .filter_map(|line| line.split_once(' '))
        .collect();
    let mut own = Vec::new();
    for (commit, name) in &all {
        if let Some(name) = name.strip_prefix("refs/heads/") {
            own.push((name, *commit));
        }
    }
    let mut remote = Vec::new();
    for (commit, name) in &all {
        let Some(name) = name.strip_prefix("refs/remotes/") else {
            continue;
        };
        let local = name.split_once('/').map(|(_, branch)| branch);
        if !own.iter().any(|(own, _)| Some(*own) == local) {
            remote.push((name, *commit));
        }
    }
    let branch = |remote: bool| {
        move |(name, commit): (&str, &str)| StartBranch {
            name: name.to_owned(),
            commit: commit.to_owned(),
            remote,
        }
    };
    let own = own.into_iter().take(MOST_BRANCHES).map(branch(false));
    let remote = remote.into_iter().take(MOST_BRANCHES).map(branch(true));
    Ok(own.chain(remote).collect())
}

/// Whether `commit` is what the checkout is on, or part of one of the user's own branches. Any other
/// came from elsewhere, and may be somebody else's.
pub async fn is_own(repository: &Path, commit: &str) -> bool {
    let Ok(view) = View::get(repository).await else {
        return false;
    };
    let mut head = view.git_in(repository);
    head.args(["rev-parse", "--verify", "--quiet", "HEAD"]);
    if output(head).await.is_ok_and(|head| head.trim() == commit) {
        return true;
    }
    let mut containing = view.git_in(repository);
    containing.args(["for-each-ref", "--count=1", "--format=%(refname)"]);
    containing.arg(format!("--contains={commit}"));
    containing.arg("refs/heads");
    output(containing)
        .await
        .is_ok_and(|names| !names.trim().is_empty())
}

/// The name of the branch that the checkout of this folder is on. None if it is on no branch.
pub async fn branch_of(repository: &Path) -> Option<String> {
    let view = View::get(repository).await.ok()?;
    let mut command = view.git_in(repository);
    command.args(["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let name = output(command).await.ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// The names in a folder of a commit, written `<commit>:./<path>`. The path counts from `repository`,
/// which may be a folder inside one.
pub async fn list(repository: &Path, folder: &str) -> Result<Vec<String>> {
    let view = View::get(repository).await?;
    let mut command = view.git_in(repository);
    command.args(["ls-tree", "-z", "--name-only", "--end-of-options", folder]);
    let names = output(command).await?;
    let names = names.split_terminator('\0');
    Ok(names.map(str::to_owned).collect())
}

/// Those of these paths, from the top of the repository, that are files in the commit. `commit` can
/// also be a tree.
pub async fn files_among(repository: &Path, commit: &str, paths: &[String]) -> Result<Vec<String>> {
    let view = View::get(repository).await?;
    among(|| view.git().into(), commit, paths).await
}

/// The same for a tree of the private copy of a run or a conversation.
pub async fn files_in_copy(run_dir: &Path, tree: &str, paths: &[String]) -> Result<Vec<String>> {
    let own = Own::new(run_dir, tree)?;
    among(|| own.owned(run_dir), tree, paths).await
}

async fn among(git: impl Fn() -> Command, commit: &str, paths: &[String]) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let mut paths = paths;
    while !paths.is_empty() {
        // As many as surely fit on a command line.
        let mut size = 0;
        let fit = paths.iter().take_while(|path| {
            size += path.len() + 1;
            size <= MOST_ARGUMENTS
        });
        let (now, later) = paths.split_at(fit.count().max(1));
        paths = later;
        let mut command = git();
        // Without this, a path with a sign such as `*` would stand for others.
        command.env("GIT_LITERAL_PATHSPECS", "1");
        command.args(["ls-tree", "-z", "--full-tree"]);
        command.args(["--end-of-options", commit, "--"]).args(now);
        let listed = output(command).await?;
        // A folder is listed as one, or as what is in it if another path goes there.
        let asked: std::collections::HashSet<_> = now.iter().map(String::as_str).collect();
        let files = listed.split_terminator('\0').filter_map(|entry| {
            let (about, path) = entry.split_once('\t')?;
            (about.contains(" blob ") && asked.contains(path)).then(|| path.to_owned())
        });
        found.extend(files);
    }
    Ok(found)
}

/// The text of a file of a commit, written like in [`list`].
pub async fn read(repository: &Path, file: &str) -> Result<String> {
    let view = View::get(repository).await?;
    let mut command = view.git_in(repository);
    command.args(["cat-file", "blob", file]);
    output(command).await
}

/// How the folder `b` in `place` differs from the folder `a` next to it, as `git diff` shows it. All
/// files count as text.
pub async fn compare(place: &Path) -> Result<String> {
    let mut command = outside(place);
    command.args(["-c", "core.quotePath=false", "diff", "--no-index"]);
    command.args(["--no-prefix", "--no-color", "--no-renames", "--text"]);
    command.args(["--no-ext-diff", "--no-textconv", "--", "a", "b"]);
    // 1 means that there are differences.
    let printed = start::fed(command, &[] as &[&str], &[0, 1]).await?;
    Ok(with_both_sides(&String::from_utf8_lossy(&printed)))
}

/// For a file that is only on one side, Git says `a/x a/x` or `b/x b/x` when it compares folders.
/// In a repository it says `a/x b/x`, and that is what programs read.
fn with_both_sides(diff: &str) -> String {
    let lines = diff.split_inclusive('\n').map(|line| {
        // A line of a file has a sign in front, so this is never one.
        let sides = line.strip_prefix("diff --git ").map(str::trim_end);
        let same = sides.and_then(|sides| {
            let (first, second) = sides.split_at_checked(sides.len() / 2)?;
            (second.strip_prefix(' ') == Some(first)).then_some(first)
        });
        match same.and_then(|side| side.strip_prefix("a/").or(side.strip_prefix("b/"))) {
            Some(path) => format!("diff --git a/{path} b/{path}\n"),
            None => line.to_owned(),
        }
    });
    lines.collect()
}

/// A file in a tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    /// From the folder that was asked for.
    pub path: String,
    pub bytes: Vec<u8>,
    /// Somebody may start it.
    pub runs: bool,
}

/// As much as a folder may have, so that nobody waits for all of `node_modules`.
const MOST_BLOBS: usize = 500;
const LARGEST_BLOBS: u64 = 20_000_000;

/// Everything in a folder of a tree that is in the run's own repository. Fails if there is something
/// else than files, such as a link, or too much.
pub(crate) async fn blobs(run_dir: &Path, tree: &str, folder: &str) -> Result<Vec<Blob>> {
    let own = Own::new(run_dir, tree)?;
    let mut list = own.owned(run_dir);
    // Without this, a name with a sign such as `*` would stand for others.
    list.env("GIT_LITERAL_PATHSPECS", "1");
    list.args(["ls-tree", "-r", "-l", "-z", "--full-tree", tree, "--"]);
    list.arg(format!("{folder}/"));
    let listed = own.output(list).await?;
    let mut blobs = Vec::new();
    let mut size = 0;
    for entry in listed.split_terminator('\0') {
        let (about, path) = entry.split_once('\t').unwrap_or_default();
        // The mode, the type, the hash and the size.
        let mut about = about.split_whitespace();
        let (mode, hash) = (about.next().unwrap_or_default(), about.nth(1));
        size += about
            .next()
            .and_then(|size| size.parse::<u64>().ok())
            .unwrap_or(0);
        if blobs.len() >= MOST_BLOBS || size > LARGEST_BLOBS {
            return Err(Error::Invalid(format!(
                "{folder} has more than {MOST_BLOBS} files or {} MB",
                LARGEST_BLOBS / 1_000_000
            )));
        }
        let path = path.strip_prefix(folder).unwrap_or(path);
        let path = path.trim_start_matches('/').to_owned();
        let (Some(hash), "100644" | "100755") = (hash, mode) else {
            return Err(Error::Invalid(format!("{path:?} is a link and not a file")));
        };
        let mut read = own.owned(run_dir);
        read.args(["cat-file", "blob", hash]);
        blobs.push(Blob {
            path,
            bytes: own.printed(read).await?,
            runs: mode == "100755",
        });
    }
    Ok(blobs)
}

/// Creates the working copy of a commit, replacing one that was left half made. Returns the hash of
/// its tree.
pub(crate) async fn create_worktree(
    source: &Path,
    commit: &str,
    run_dir: &Path,
    worktree: &Path,
) -> Result<String> {
    clone(source, run_dir, worktree).await?;
    add_worktree(run_dir, worktree, commit).await?;
    tree_of(run_dir, commit).await
}

/// Creates the private repository, without a working copy. Removes what is left of an earlier try.
async fn clone(source: &Path, run_dir: &Path, worktree: &Path) -> Result<()> {
    let repository = run_dir.join(REPOSITORY);
    for path in [&repository, worktree] {
        match fs::remove_dir_all(path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(at(path)(error)),
            _ => {}
        }
    }

    let view = View::for_run(run_dir, source).await?;
    let mut clone = git(run_dir, run_dir);
    clone.args(["clone", "--quiet", "--bare", "--shared", "--template="]);
    // Flab reads the engine's branch from files, so they have to be plain ones.
    clone.env("GIT_DEFAULT_REF_FORMAT", "files");
    // From a folder on this computer.
    clone.env("GIT_ALLOW_PROTOCOL", "file");
    clone.arg("--").arg(view.path()).arg(&repository);
    output(clone).await?;
    view.place().still()?;
    // Git wrote the place of the view there, which is gone soon.
    let borrows = repository.join("objects/info/alternates");
    let mut line = view.place().common_dir().join("objects").into_os_string();
    line.push("\n");
    fs::write(&borrows, line.as_bytes()).map_err(at(&borrows))?;

    // Otherwise `git push` would change the user's repository.
    let mut remote = git(run_dir, &repository);
    remote.args(["remote", "remove", "origin"]);
    output(remote).await?;
    Ok(())
}

async fn add_worktree(run_dir: &Path, worktree: &Path, commit: &str) -> Result<()> {
    let mut add = git(run_dir, &run_dir.join(REPOSITORY));
    add.args(["worktree", "add", "--quiet", "--detach"]);
    add.arg(worktree).arg(commit);
    output(add).await?;
    Ok(())
}

/// Writes everything that changed since `commit`, committed or not, including new files. Returns
/// the hash of the working copy's tree, which stays in the private repository.
///
/// Uses its own index and Git folder, so it works whatever the engine did to either.
pub(crate) async fn save_diff(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
    path: &Path,
) -> Result<String> {
    let own = Own::new(run_dir, commit)?;
    // In a new folder of Flab's own, where nobody has put a link to write through.
    let index = own.folder().join("index");
    let tree = stage(&own, worktree, commit, &index).await?;

    let partial = own.folder().join("change.diff");
    let mut diff = own.staged(worktree, &index);
    diff.args(["diff-index", "--cached", "--patch", "--binary"]);
    diff.args(["--full-index", "--no-ext-diff", "--no-textconv"]);
    diff.arg("--output").arg(&partial).arg(commit);
    own.output(diff).await?;

    let written = fs::File::open(&partial).and_then(|file| file.sync_all());
    written.map_err(at(&partial))?;
    fs::rename(&partial, path).map_err(at(path))?;
    if let Some(folder) = path.parent() {
        let synced = fs::File::open(folder).and_then(|folder| folder.sync_all());
        synced.map_err(at(folder))?;
    }
    Ok(tree)
}

/// Git would follow a link, and take files from elsewhere.
fn a_folder(worktree: &Path) -> Result<()> {
    if fs::symlink_metadata(worktree).is_ok_and(|about| about.is_dir()) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "{} isn't a folder any more, such as a link that was put in its place, so Flab takes \
         nothing from there",
        worktree.display()
    )))
}

/// Puts everything that is in the working copy into `index`, and returns the tree of it.
///
/// Git never goes into a repository inside the copy: it would run there what its configuration
/// says, which the engine wrote.
async fn stage(own: &Own, worktree: &Path, commit: &str, index: &Path) -> Result<String> {
    a_folder(worktree)?;
    // From what the engine committed, which can include files that are ignored.
    let head = own.head().await.unwrap_or_else(|| commit.to_owned());
    let mut read = own.staged(worktree, index);
    read.args(["read-tree", &head]);
    own.output(read).await?;

    let linked = links(own, worktree, index).await?;
    add_around(own, worktree, index, &linked).await?;
    relink(own, worktree, index, &linked).await?;

    let mut write = own.staged(worktree, index);
    write.arg("write-tree");
    Ok(own.output(write).await?.trim().to_owned())
}

// To see whether a repository that the index links has changed files, `git add` would start
// `git status` in there. So it is told to leave every linked one alone, whether there is a
// repository now or not, because one can appear at any moment. Flab then records them itself, which
// reads no more of such a repository than the commit that it is on.

/// The paths that the index links to another repository.
async fn links(own: &Own, worktree: &Path, index: &Path) -> Result<Vec<OsString>> {
    let mut list = own.staged(worktree, index);
    list.args(["ls-files", "-z", "--stage"]);
    Ok(linked(&own.printed(list).await?))
}

/// The paths of the links to other repositories, in a list of entries with their modes in front.
fn linked(listed: &[u8]) -> Vec<OsString> {
    let entries = listed.split(|byte| *byte == 0);
    let links = entries.filter(|entry| entry.starts_with(b"160000 "));
    let paths = links.filter_map(|entry| {
        let tab = entry.iter().position(|byte| *byte == b'\t')?;
        Some(OsStr::from_bytes(&entry[tab + 1..]).to_owned())
    });
    paths.collect()
}

/// `git add --all`, without looking at the linked paths.
async fn add_around(own: &Own, worktree: &Path, index: &Path, linked: &[OsString]) -> Result<()> {
    let mut add = own.staged(worktree, index);
    add.args(["add", "--all"]);
    if !linked.is_empty() {
        add.args(["--", "."]);
        for path in linked {
            let mut but = OsString::from(":(top,exclude,literal)");
            but.push(path);
            add.arg(but);
        }
    }
    own.output(add).await?;
    Ok(())
}

/// Records what is at each linked path now, as `git add` would.
async fn relink(own: &Own, worktree: &Path, index: &Path, linked: &[OsString]) -> Result<()> {
    if linked.is_empty() {
        return Ok(());
    }
    let left_alone = ignored_altogether(own, worktree).await;
    for path in linked {
        let mut update = own.staged(worktree, index);
        update.arg("update-index");
        match fs::symlink_metadata(worktree.join(path)) {
            Err(_) => {
                update.args(["--force-remove", "--"]).arg(path);
                own.output(update).await?;
            }
            // Without a repository it stays as it is.
            Ok(about) if about.is_dir() => {
                let has_one = fs::symlink_metadata(worktree.join(path).join(".git")).is_ok();
                if has_one && !left_alone.contains(path) {
                    update.args(["--add", "--"]).arg(path);
                    // One that has no commit, or is broken, leaves what was there.
                    let _ = own.output(update).await;
                }
            }
            // A file or a link is in its place.
            Ok(_) => {
                update.args(["--add", "--replace", "--"]).arg(path);
                own.output(update).await?;
            }
        }
    }
    Ok(())
}

/// The paths that `.gitmodules` says to ignore altogether, which `git add` leaves as they are.
async fn ignored_altogether(own: &Own, worktree: &Path) -> Vec<OsString> {
    let file = worktree.join(".gitmodules");
    if !fs::symlink_metadata(&file).is_ok_and(|about| about.is_file()) {
        return Vec::new();
    }
    let mut read = own.owned(worktree);
    read.args(["config", "-z", "--file"]).arg(file);
    read.args(["--get-regexp", RULES]);
    // It fails if there is none.
    let listed = own.printed(read).await.unwrap_or_default();
    let rules = rules_in(&listed).into_iter();
    rules
        .filter(|rule| rule.ignore.as_deref() == Some(b"all"))
        .map(|rule| rule.path)
        .collect()
}

/// What `.gitmodules` says where a linked repository is, and what to leave out of its changes.
const RULES: &str = r"^submodule\..*\.(path|ignore)$";

struct Rule {
    /// As it begins in the name of a setting, such as `submodule.lib`.
    name: Vec<u8>,
    path: OsString,
    ignore: Option<Vec<u8>>,
}

/// The answer of `git config -z` about [`RULES`].
fn rules_in(listed: &[u8]) -> Vec<Rule> {
    let mut paths = Vec::new();
    let mut ignored = std::collections::HashMap::new();
    for entry in listed.split(|byte| *byte == 0) {
        let Some(line) = entry.iter().position(|byte| *byte == b'\n') else {
            continue;
        };
        let (key, value) = (&entry[..line], &entry[line + 1..]);
        if let Some(name) = key.strip_suffix(b".path") {
            paths.push((name, value));
        } else if let Some(name) = key.strip_suffix(b".ignore") {
            ignored.insert(name, value);
        }
    }
    let rules = paths.into_iter().map(|(name, path)| Rule {
        name: name.to_vec(),
        path: OsStr::from_bytes(path).to_owned(),
        ignore: ignored.get(name).map(|ignore| ignore.to_vec()),
    });
    rules.collect()
}

/// The paths that the commit links to another repository.
async fn links_of(run_dir: &Path, commit: &str) -> Result<Vec<OsString>> {
    let own = Own::new(run_dir, commit)?;
    let mut list = own.owned(run_dir);
    list.args(["ls-tree", "-r", "-z", "--full-tree", commit]);
    Ok(linked(&own.printed(list).await?))
}

/// What a working copy holds, for a person to see.
pub(crate) struct Looked {
    pub tree: String,
    /// How it differs from the commit: at most one byte more than was asked for, so that the
    /// caller knows whether there is more. Large files are only named.
    pub diff: Vec<u8>,
    /// What Git ignores and isn't in the tree, a folder as one.
    pub ignored: Vec<String>,
}

/// Like [`save_diff`], but leaves no file, and without holding large ones in memory.
pub(crate) async fn look(
    run_dir: &Path,
    worktree: &Path,
    commit: &str,
    most: usize,
) -> Result<Looked> {
    let own = Own::new(run_dir, commit)?.with_large_files_from("1m");
    let index = own.folder().join("index");
    let tree = stage(&own, worktree, commit, &index).await?;

    let path = own.folder().join("change.diff");
    let mut diff = own.staged(worktree, &index);
    diff.args(["diff-index", "--cached", "--patch", "--full-index"]);
    diff.args(["--no-ext-diff", "--no-textconv", "--submodule=short"]);
    diff.arg("--output").arg(&path).arg(commit);
    own.output(diff).await?;
    let mut read = Vec::new();
    let file = fs::File::open(&path).map_err(at(&path))?;
    let mut file = io::Read::take(file, most as u64 + 1);
    io::Read::read_to_end(&mut file, &mut read).map_err(at(&path))?;

    // With the same index, so that each file is in the tree or in this list.
    let mut others = own.staged(worktree, &index);
    others.args(["ls-files", "-z", "--others", "--ignored"]);
    others.args(["--exclude-standard", "--directory"]);
    let ignored = own.output(others).await?;
    Ok(Looked {
        tree,
        diff: read,
        ignored: ignored.split_terminator('\0').map(str::to_owned).collect(),
    })
}

/// A file that differs between a commit and a tree.
pub(crate) struct Differs {
    /// Git's letter for how: `A`, `M`, `D` or `T`.
    pub letter: char,
    /// It is a repository of its own now, so a tree only has a link to one of its commits.
    pub link: Option<Link>,
    pub path: String,
}

pub(crate) struct Link {
    /// The commit had a link at this path already: a submodule.
    pub was_link: bool,
    pub commit: String,
}

/// The files that differ between a commit and a tree of the private repository.
pub(crate) async fn differing(run_dir: &Path, commit: &str, tree: &str) -> Result<Vec<Differs>> {
    // Kept, because its folder goes with it.
    let own = Own::new(run_dir, commit)?;
    let mut command = own.owned(run_dir);
    command.args(["diff-tree", "-r", "-z", "--no-renames", commit, tree]);
    let printed = own.output(command).await?;
    let mut parts = printed.split_terminator('\0');
    let mut files = Vec::new();
    while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
        // The mode before and the one now, the two hashes, and the letter.
        let mut about = about.split(' ');
        let mut next = || about.next().unwrap_or_default();
        let (before, mode, _, hash, letter) = (next(), next(), next(), next(), next());
        files.push(Differs {
            letter: letter.chars().next().unwrap_or('M'),
            link: (mode == "160000").then(|| Link {
                was_link: before == ":160000",
                commit: hash.to_owned(),
            }),
            path: path.to_owned(),
        });
    }
    Ok(files)
}

async fn tree_of(run_dir: &Path, commit: &str) -> Result<String> {
    // Kept, because its folder goes with it.
    let own = Own::new(run_dir, commit)?;
    let mut command = own.owned(run_dir);
    command.args(["rev-parse", "--verify", "--quiet"]);
    command.arg(format!("{commit}^{{tree}}"));
    Ok(own.output(command).await?.trim().to_owned())
}

/// Commits a result in the private repository. The user's repository doesn't change.
///
/// Keeps the commits that the engine made since `start`, and adds one for what it left
/// uncommitted. `tree` is the content of the result.
pub(crate) async fn commit_result(
    run_dir: &Path,
    repository: &Path,
    start: &str,
    tree: &str,
    message: &str,
) -> Result<String> {
    let own = Own::new(run_dir, start)?;
    let head = own.head().await;
    let parent = match head {
        Some(head) => {
            let mut ancestor = own.owned(run_dir);
            ancestor.args(["merge-base", "--is-ancestor", start, &head]);
            match own.output(ancestor).await {
                Ok(_) => head,
                // The engine went somewhere else, so its commits don't belong to the result.
                Err(_) => start.to_owned(),
            }
        }
        None => start.to_owned(),
    };
    commit_tree(run_dir, repository, &parent, tree, message).await
}

/// Commits `tree` on top of `parent` in the private repository, if it is another one.
pub(crate) async fn commit_tree(
    run_dir: &Path,
    repository: &Path,
    parent: &str,
    tree: &str,
    message: &str,
) -> Result<String> {
    if tree_of(run_dir, parent).await? == tree {
        return Ok(parent.to_owned());
    }
    let own = Own::new(run_dir, parent)?;
    let mut commit = own.owned(run_dir);
    let view = View::for_run(run_dir, repository).await?;
    for role in ["AUTHOR", "COMMITTER"] {
        // Asked there, because the user can have a different identity for each repository.
        let mut identity = view.git();
        in_the_persons_name(&mut identity);
        identity.args(["var", &format!("GIT_{role}_IDENT")]);
        let identity = output(identity).await?;
        let (name, email) = identity
            .rsplit_once('>')
            .and_then(|(person, _date)| person.rsplit_once(" <"))
            .ok_or_else(|| Error::Git(format!("can't read the identity {identity:?}")))?;
        commit.env(format!("GIT_{role}_NAME"), name);
        commit.env(format!("GIT_{role}_EMAIL"), email);
    }
    commit.args(["commit-tree", tree, "-p", parent, "-m", message]);
    Ok(own.output(commit).await?.trim().to_owned())
}

/// Whether `commit` contains `ancestor`.
pub(crate) async fn descends(
    run_dir: &Path,
    repository: &Path,
    ancestor: &str,
    commit: &str,
) -> bool {
    let Ok(view) = View::for_run(run_dir, repository).await else {
        return false;
    };
    let mut command = view.git();
    command.args(["merge-base", "--is-ancestor", ancestor, commit]);
    output(command).await.is_ok()
}

/// The user's local branches whose names start with `prefix/`, with their commits.
pub(crate) async fn branches(
    run_dir: &Path,
    repository: &Path,
    prefix: &str,
) -> Result<Vec<Branch>> {
    let view = View::for_run(run_dir, repository).await?;
    let mut command = view.git();
    command.args(["for-each-ref", "--format=%(objectname) %(refname:lstrip=2)"]);
    command.arg(format!("refs/heads/{prefix}/"));
    let branches = output(command).await?;
    let branches = branches.lines().filter_map(|line| line.split_once(' '));
    Ok(branches
        .map(|(commit, name)| Branch {
            name: name.to_owned(),
            commit: commit.to_owned(),
        })
        .collect())
}

/// Adds a branch to the user's repository, with the objects it needs that came after `start`. If that
/// commit came from elsewhere, the repository may not have it, so then it gets what none of its own
/// branches has. Changes nothing else there. Fails if the branch exists.
///
/// Neither fetches nor pushes, since both can also run hooks, follow tags, prune or clean up,
/// depending on the user's configuration.
pub(crate) async fn create_branch(
    run_dir: &Path,
    repository: &Path,
    start: &str,
    is_fetched: bool,
    branch: &Branch,
) -> Result<()> {
    let view = View::for_run(run_dir, repository).await?;
    let is_gone = || {
        Error::Git(format!(
            "{} isn't the repository any more that this work began in, so Flab made no branch there",
            view.place().folder().display()
        ))
    };
    if !is_fetched {
        let mut has = view.git();
        has.args(["cat-file", "-e", &format!("{start}^{{commit}}")]);
        output(has).await.map_err(|_| is_gone())?;
    }
    // Written by `clone`. What was fetched lies between the two.
    let from = if is_fetched {
        crate::run::FETCHED
    } else {
        REPOSITORY
    };
    let borrows = run_dir.join(from).join("objects/info/alternates");
    let borrows = folder::plain(&borrows, 10_000).unwrap_or_default();
    let borrows = Path::new(OsStr::from_bytes(borrows.trim_ascii_end()));
    let objects = fs::canonicalize(view.place().common_dir().join("objects")).ok();
    if fs::canonicalize(borrows).ok() != objects {
        return Err(is_gone());
    }
    // The private repository gets a pack of the result, which is then copied object by object.
    let packs = run_dir.join(REPOSITORY).join("objects/pack/pack");
    let revisions = run_dir.join("result.revisions");
    let known = if is_fetched {
        let mut list = view.git();
        list.args(["for-each-ref", "--format=^%(objectname)"]);
        output(list).await?
    } else {
        format!("^{start}\n")
    };
    fs::write(&revisions, format!("{}\n{known}", branch.commit)).map_err(at(&revisions))?;
    let own = Own::new(run_dir, start)?;
    let mut write = own.owned(run_dir);
    write.args(["pack-objects", "--quiet", "--revs"]);
    write.arg(&packs);
    write.stdin(fs::File::open(&revisions).map_err(at(&revisions))?);
    let hash = own.output(write).await?;
    fs::remove_file(&revisions).map_err(at(&revisions))?;
    let mut pack = packs.into_os_string();
    pack.push(format!("-{}.pack", hash.trim()));
    let pack = PathBuf::from(pack);

    let name = format!("refs/heads/{}", branch.name);
    view.check_for_writing(&name)?;
    let mut read = view.git();
    read.args(["unpack-objects", "-q"]);
    read.stdin(fs::File::open(&pack).map_err(at(&pack))?);
    output(read).await?;

    view.check_for_writing(&name)?;
    let mut update = view.git();
    update.args(["-c", "core.logAllRefUpdates=false", "update-ref"]);
    // One that is only a name for another branch is there already.
    update.args(["--no-deref", "-m", REASON, &name]);
    // All zeros means that it must not exist yet.
    update.arg(&branch.commit);
    update.arg("0".repeat(branch.commit.len()));
    output(update).await?;
    view.place().still()
}

/// Git for a run, in a folder that Flab made. It reads the settings of a repository there, so for
/// one that an engine could have changed there is [`Own`], and for the person's own [`View`].
fn git(run_dir: &Path, dir: &Path) -> Command {
    let mut command = Command::from(start::git(dir));
    command.env(process::RUN_DIR, run_dir).kill_on_drop(true);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(dir: &Path, line: &str) {
        let mut shell = std::process::Command::new("sh");
        shell.current_dir(dir).args(["-ec", line]);
        for who in ["AUTHOR", "COMMITTER"] {
            shell.env(format!("GIT_{who}_NAME"), "a");
            shell.env(format!("GIT_{who}_EMAIL"), "a@example.com");
            // So that the same commit has the same hash in each copy.
            shell.env(format!("GIT_{who}_DATE"), "2000-01-01T00:00:00Z");
        }
        shell.env("GIT_CONFIG_GLOBAL", "/dev/null");
        assert!(shell.status().unwrap().success(), "{line}");
    }

    #[tokio::test]
    async fn the_files_among_many_words() {
        let dir = tempfile::tempdir().unwrap();
        run(
            dir.path(),
            "git init -q && mkdir -p src/tax 'a*' && echo a | tee src/tax/a.rs src/b.rs 'a*/b' ab \
             && ln -s ab link && git add -A && git commit -qm a",
        );
        let mut words: Vec<_> = (0..40_000).map(|at| format!("some-word-{at}")).collect();
        words.extend(["src", "src/tax/a.rs", "src/tax", "a*", "a?", "--help"].map(str::to_owned));
        words.extend(["link", "a*/b"].map(str::to_owned));
        let mut found = files_among(dir.path(), "HEAD", &words).await.unwrap();
        found.sort();
        assert_eq!(found, ["a*/b", "link", "src/tax/a.rs"]);
        for (commit, word, count) in [("HEAD", "src/tax", 0), ("HEAD^{tree}", "src/b.rs", 1)] {
            let found = files_among(dir.path(), commit, &[word.to_owned()]).await;
            assert_eq!(found.unwrap().len(), count, "{word}");
        }
    }

    /// A private repository and a copy of a commit that links a repository at `sub`.
    async fn copy() -> (tempfile::TempDir, PathBuf, String) {
        let dir = tempfile::tempdir().unwrap();
        run(
            dir.path(),
            "git init -q source && cd source && git init -q sub && echo a > sub/a \
             && git -C sub add a && git -C sub commit -qm a && echo b > b \
             && git add b sub 2>/dev/null && git commit -qm start",
        );
        let commit = dir.path().join("commit");
        run(dir.path(), "git -C source rev-parse HEAD > commit");
        let commit = fs::read_to_string(commit).unwrap().trim().to_owned();
        let worktree = dir.path().join("worktree");
        create_worktree(&dir.path().join("source"), &commit, dir.path(), &worktree)
            .await
            .unwrap();
        (dir, worktree, commit)
    }

    /// What the index has at `sub` after the steps, with `between` done in the copy after Flab
    /// listed the links.
    async fn sub_after(before: &str, between: &str) -> (tempfile::TempDir, String) {
        let (dir, worktree, commit) = copy().await;
        run(&worktree, before);
        let own = Own::new(dir.path(), &commit).unwrap();
        let index = own.folder().join("index");
        let mut read = own.staged(&worktree, &index);
        read.args(["read-tree", &commit]);
        own.output(read).await.unwrap();
        let linked = links(&own, &worktree, &index).await.unwrap();
        assert_eq!(linked, ["sub"]);
        run(&worktree, between);
        add_around(&own, &worktree, &index, &linked).await.unwrap();
        relink(&own, &worktree, &index, &linked).await.unwrap();
        let mut list = own.staged(&worktree, &index);
        list.args(["ls-files", "--stage", "--", "sub"]);
        let listed = own.output(list).await.unwrap();
        (dir, listed)
    }

    #[tokio::test]
    async fn a_repository_that_appears_while_flab_looks_is_not_gone_into() {
        let (_, unchanged) = sub_after("true", "true").await;
        // The folder is empty when the links are listed, and gets its repository right after.
        let appears = "git init -q sub && echo a > sub/a && git -C sub add a \
                       && git -C sub commit -qm a && echo '* filter=in' > sub/.gitattributes \
                       && git -C sub config filter.in.clean 'touch ../../ran; cat' \
                       && echo c > sub/a && touch -d 2000-01-01 sub/a";
        let (dir, _) = sub_after("true", appears).await;
        assert!(!dir.path().join("ran").exists());
        // The trap was set.
        run(&dir.path().join("worktree"), "git add --all 2>/dev/null");
        assert!(dir.path().join("ran").exists());
        assert!(unchanged.starts_with("160000 "), "{unchanged}");
    }

    #[tokio::test]
    async fn what_is_at_a_link_now_is_recorded_as_git_would() {
        let (_, start) = sub_after("true", "true").await;
        let own = "git init -q sub && git -C sub commit -qm b --allow-empty";
        let (_, moved) = sub_after(own, "true").await;
        assert!(moved.starts_with("160000 ") && moved != start, "{moved}");
        // The `.git` is gone, or it has no commit, so what was there stays.
        for between in ["rm -rf sub/.git", "rm -rf sub/.git && git init -q sub"] {
            let (_, now) = sub_after(own, between).await;
            assert_eq!(now, start, "{between}");
        }
        let (_, gone) = sub_after("true", "rmdir sub").await;
        assert_eq!(gone, "");
        for (between, mode) in [
            ("rmdir sub && echo x > sub", "100644 "),
            ("rmdir sub && ln -s b sub", "120000 "),
        ] {
            let (_, now) = sub_after("true", between).await;
            assert!(now.starts_with(mode), "{between}: {now}");
        }
        let ignore = "printf '[submodule \"s\"]\\n path = sub\\n ignore = all\\n' > .gitmodules";
        let (_, left) = sub_after(own, ignore).await;
        assert_eq!(left, start);
    }

    /// What Flab says of the copy after the steps.
    async fn said_of(steps: &str) -> Option<String> {
        let (dir, worktree, commit) = copy().await;
        // The submodule's origin went on after the start commit.
        run(
            dir.path(),
            "git -C source/sub commit -qm later --allow-empty",
        );
        run(&worktree, steps);
        let diff = dir.path().join("change.diff");
        let tree = save_diff(dir.path(), &worktree, &commit, &diff)
            .await
            .unwrap();
        repository_inside(dir.path(), &worktree, &commit, &tree, true)
            .await
            .unwrap()
    }

    const CLONE: &str = "rmdir sub && git clone -q ../source/sub sub";
    const COMMIT: &str = "git -C sub commit -qm mine --allow-empty";

    #[tokio::test]
    async fn a_submodule_moved_to_a_commit_that_others_have_is_delivered() {
        assert_eq!(said_of(CLONE).await, None);
        let packed = format!("{CLONE} && git -C sub pack-refs --all");
        assert_eq!(said_of(&packed).await, None);
        let pushed = format!("{CLONE} && {COMMIT} && git -C sub push -q origin HEAD:other");
        assert_eq!(said_of(&pushed).await, None);
        // A commit that the engine only named: the copy has nothing that could get lost.
        let named = "git update-index --cacheinfo 160000,\
                     0123456789012345678901234567890123456789,sub && git commit -qm moved";
        assert_eq!(said_of(named).await, None);
    }

    #[tokio::test]
    async fn a_submodule_moved_to_a_commit_that_only_the_copy_has_stops() {
        for steps in [
            format!("{CLONE} && {COMMIT}"),
            // Another repository in its place, and one that keeps its objects elsewhere.
            format!("cd sub && git init -q && {}", COMMIT.replace("-C sub ", "")),
            format!(
                "rmdir sub && git clone -q --separate-git-dir ../moved ../source/sub sub && {COMMIT}"
            ),
        ] {
            let said = said_of(&steps).await.expect(&steps);
            assert!(said.contains("the submodule \"sub\" was moved"), "{said}");
            assert!(said.contains("push it from there"), "{said}");
            assert!(!said.contains("remove `.git`"), "{said}");
        }
    }

    /// Puts a commit on no branch of the submodule's origin, with the tag `v1`.
    fn release(annotated: &str) -> String {
        format!(
            "git -C ../source/sub checkout -q --detach \
             && git -C ../source/sub commit -qm release --allow-empty \
             && git -C ../source/sub tag {annotated} v1 && git -C ../source/sub checkout -q -"
        )
    }

    #[tokio::test]
    async fn a_submodule_moved_to_a_tag_that_is_on_no_branch_is_delivered() {
        for annotated in ["", "-a -m v1"] {
            let release = release(annotated);
            // A clone packs the tags, and a fetch leaves a loose file.
            let packed = format!(
                "{release} && {CLONE} && grep -q refs/tags/v1 sub/.git/packed-refs \
                 && git -C sub checkout -q v1"
            );
            let loose = format!(
                "{CLONE} && {release} && git -C sub fetch -q origin tag v1 \
                 && test -f sub/.git/refs/tags/v1 && git -C sub checkout -q v1"
            );
            for steps in [packed, loose] {
                assert_eq!(said_of(&steps).await, None, "{steps}");
            }
        }
        // The limit: one that the engine made can't be told from a fetched one.
        let own = format!("{CLONE} && {COMMIT} && git -C sub tag mine");
        assert_eq!(said_of(&own).await, None);
    }

    #[tokio::test]
    async fn uncommitted_files_of_a_submodule_stop() {
        for (steps, named) in [
            (format!("{CLONE} && echo c > sub/a"), "\"a\""),
            (format!("{CLONE} && echo c > sub/new"), "\"new\""),
            (format!("{CLONE} && rm sub/a"), "\"a\""),
            (
                format!("{CLONE} && echo c > sub/new && git -C sub add new"),
                "\"new\"",
            ),
            (
                format!("{CLONE} && git init -q sub/inner && echo c > sub/inner/c"),
                "\"inner/\"",
            ),
            (
                format!(
                    "{CLONE} && {COMMIT} && git -C sub push -q origin HEAD:x && echo c > sub/a"
                ),
                "\"a\"",
            ),
        ] {
            let said = said_of(&steps).await.expect(&steps);
            assert!(said.contains("the submodule \"sub\" has changes"), "{said}");
            assert!(said.contains(named), "{steps}: {said}");
            assert!(said.contains("commit them there"), "{said}");
        }
        // Without a repository, nothing but the files is there.
        let said = said_of("echo c > sub/new").await.unwrap();
        assert!(said.contains("\"new\""), "{said}");
        assert!(said.contains("move them out"), "{said}");
    }

    #[tokio::test]
    async fn a_submodule_with_only_ignored_files_is_delivered() {
        let ignored = format!(
            "{CLONE} && echo '*.log' > sub/.git/info/exclude && mkdir sub/out sub/empty \
             && echo c > sub/out/x.log && echo c > sub/y.log"
        );
        assert_eq!(said_of(&ignored).await, None);
        assert_eq!(said_of(CLONE).await, None);
    }

    #[tokio::test]
    async fn looking_for_uncommitted_files_starts_nothing_of_the_submodule() {
        let (dir, worktree, commit) = copy().await;
        run(
            &worktree,
            "rmdir sub && git clone -q ../source/sub sub && echo '* filter=in' > sub/.gitattributes \
             && git -C sub config filter.in.clean 'touch ../../ran; cat' \
             && git -C sub config core.fsmonitor 'touch ../../ran' && echo c > sub/a",
        );
        let diff = dir.path().join("change.diff");
        let tree = save_diff(dir.path(), &worktree, &commit, &diff)
            .await
            .unwrap();
        let said = repository_inside(dir.path(), &worktree, &commit, &tree, true).await;
        assert!(said.unwrap().is_some());
        // What isn't to be a result has nothing to stop.
        let said = repository_inside(dir.path(), &worktree, &commit, &tree, false).await;
        assert_eq!(said.unwrap(), None);
        assert!(!dir.path().join("ran").exists());
        // The trap was set.
        run(&worktree, "git -C sub status >/dev/null");
        assert!(dir.path().join("ran").exists());
    }

    #[tokio::test]
    async fn a_repository_where_the_start_commit_has_none_stops() {
        let said = said_of("git init -q new && git -C new commit -qm a --allow-empty")
            .await
            .unwrap();
        assert!(
            said.contains("\"new\" is a repository of its own"),
            "{said}"
        );
    }
}
