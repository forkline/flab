//! What a private copy holds that a patch of its files doesn't have: commits, stashes and what is
//! inside of repositories in the copy. See `docs/decisions/0088-finding-and-deleting.md`.
//!
//! The engine wrote all of this. Git never goes into a repository inside of the copy, which would
//! start what its configuration says. Where something can't be read, that is said, and never that
//! there is nothing.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::Serialize;

use super::own::Own;
use super::{REPOSITORY, View, links_of};
use crate::{Error, Result, at};

/// How many of each are named.
const NAMED: usize = 20;
/// More objects than these aren't looked at.
const OBJECTS: usize = 100_000;
/// And not more files for repositories among them.
const ENTRIES: usize = 500_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Unkept {
    /// Folders with a repository inside, from the top of the copy. Nobody looks what is changed in
    /// there.
    pub repositories: Vec<String>,
    pub more_repositories: usize,
    /// The messages of the stash entries.
    pub stashes: Vec<String>,
    pub more_stashes: usize,
    /// The titles of the commits that were made in the copy and that the person's repository
    /// doesn't have.
    pub commits: Vec<String>,
    pub more_commits: usize,
    /// Files of which the index has a version that the file doesn't have, so that no patch of the
    /// files has it.
    pub staged: Vec<String>,
    pub more_staged: usize,
    /// What isn't committed in other working copies of the private repository, such as one that
    /// the engine made with `git worktree add`: the folder, and in it the file.
    pub worktrees: Vec<String>,
    pub more_worktrees: usize,
    /// Annotated tags, each with the first line of its message.
    pub tags: Vec<String>,
    pub more_tags: usize,
    /// Why it isn't known what else there is.
    pub unsure: Option<String>,
    /// The hashes of all of the commits and stashes, which say whether something changed.
    #[serde(skip)]
    pub hashes: Vec<String>,
}

/// `from` has `worktree` and `repo.git`, `theirs` is the person's repository, and `start` is the
/// commit that the copy was made from. `base` is the commit that Flab made on it for what was taken
/// along, if it made one.
pub async fn unkept(from: &Path, theirs: &Path, start: &str, base: Option<&str>) -> Unkept {
    let mut found = Unkept::default();
    let main = from.join("worktree");
    if let Err(error) = repositories(from, &main, "", start, &mut found).await {
        unsure(&mut found, &error);
    }
    if let Err(error) = commits(from, theirs, start, base, &mut found).await {
        unsure(&mut found, &error);
    }
    if let Err(error) = staged(from, Some(&main), "worktree", "", start, &mut found).await {
        unsure(&mut found, &error);
    }
    // After the commits, because a look writes files into the private repository.
    if let Err(error) = others(from, start, &mut found).await {
        unsure(&mut found, &error);
    }
    found
}

fn unsure(found: &mut Unkept, why: &dyn std::fmt::Display) {
    found.unsure.get_or_insert_with(|| why.to_string());
}

/// What is at a path, without following a link. Nothing only if there is surely nothing.
fn about(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(about) => Ok(Some(about)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(at(path)(error)),
    }
}

fn named(all: impl IntoIterator<Item = String>, names: &mut Vec<String>, more: &mut usize) {
    for one in all {
        if names.len() < NAMED {
            names.push(one);
        } else {
            *more += 1;
        }
    }
}

/// A working copy other than Flab's own, which is inside of what would be removed.
pub(crate) struct Other {
    /// The name that the private repository has for it.
    pub name: String,
    pub folder: PathBuf,
    /// The folder as it is named to a person, from the folder of the conversation.
    pub shown: String,
}

/// Those that are there. One whose folder is gone has no files to lose, and one outside of `from`
/// stays.
pub(crate) fn other_worktrees(from: &Path) -> Result<Vec<Other>> {
    let all = registered(from)?.into_iter();
    let mut all: Vec<_> = all
        .filter_map(|(name, folder)| match folder {
            Folder::Inside(folder, shown) => Some(Other {
                name,
                folder,
                shown,
            }),
            Folder::Elsewhere(_) => None,
        })
        .collect();
    all.sort_by(|one, other| one.shown.cmp(&other.shown));
    Ok(all)
}

enum Folder {
    /// In what would be removed, with its name from there.
    Inside(PathBuf, String),
    /// Outside of it, or gone, as the record names it.
    Elsewhere(String),
}

/// All working copies but Flab's own that the private repository has a record of. Each has its own
/// index there, which goes with the repository wherever its files are.
fn registered(from: &Path) -> Result<Vec<(String, Folder)>> {
    let registered = from.join(REPOSITORY).join("worktrees");
    if about(&registered)?.is_none() {
        return Ok(Vec::new());
    }
    let inside = fs::canonicalize(from).map_err(at(from))?;
    let mut all = Vec::new();
    for entry in fs::read_dir(&registered).map_err(at(&registered))? {
        let entry = entry.map_err(at(&registered))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "worktree" {
            continue;
        }
        let Some(link) = text(&entry.path().join("gitdir"))? else {
            let message = format!("{} has no `gitdir`", entry.path().display());
            return Err(Error::Invalid(message));
        };
        let link = entry.path().join(link.trim_end_matches('\n'));
        let Some(folder) = link.parent() else {
            continue;
        };
        let named = folder.to_string_lossy().into_owned();
        // As the path is now, because the engine wrote it and it can lead anywhere.
        let folder = match fs::canonicalize(folder) {
            Ok(folder) => folder,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                all.push((name, Folder::Elsewhere(named)));
                continue;
            }
            Err(error) => return Err(at(folder)(error)),
        };
        let folder = match folder.strip_prefix(&inside) {
            Ok(rest) if rest.as_os_str().is_empty() || rest == Path::new("worktree") => continue,
            Ok(rest) => {
                let shown = rest.to_string_lossy().into_owned();
                Folder::Inside(folder, shown)
            }
            Err(_) => Folder::Elsewhere(named),
        };
        all.push((name, folder));
    }
    all.sort_by(|one, other| one.0.cmp(&other.0));
    Ok(all)
}

async fn others(from: &Path, start: &str, found: &mut Unkept) -> Result<()> {
    for other in other_worktrees(from)? {
        let Other {
            name,
            folder,
            shown,
        } = other;
        let prefix = format!("{shown}/");
        let Some(head) = Own::new(from, start)?.head_of(&name).await else {
            unsure(found, &format!("what {shown} is on can't be read"));
            continue;
        };
        let looked = match super::look(from, &folder, &head, 0).await {
            Ok(looked) => looked,
            Err(error) => {
                unsure(found, &error);
                continue;
            }
        };
        let files = super::differing(from, &head, &looked.tree).await?;
        if !files.is_empty() || !looked.ignored.is_empty() {
            found.hashes.push(looked.tree);
        }
        let files = files.into_iter().map(|file| file.path);
        let all = files
            .chain(looked.ignored)
            .map(|path| format!("{prefix}{path}"));
        named(all, &mut found.worktrees, &mut found.more_worktrees);
        repositories(from, &folder, &prefix, &head, found).await?;
        staged(from, Some(&folder), &name, &prefix, &head, found).await?;
    }
    // What is staged in the rest. Their files stay or are gone, and nothing is looked at there.
    for (name, folder) in registered(from)? {
        if let Folder::Elsewhere(folder) = folder {
            let prefix = format!("{folder}/");
            staged(from, None, &name, &prefix, start, found).await?;
        }
    }
    Ok(())
}

async fn repositories(
    from: &Path,
    worktree: &Path,
    prefix: &str,
    start: &str,
    found: &mut Unkept,
) -> Result<()> {
    if !about(worktree)?.is_some_and(|about| about.is_dir()) {
        return Ok(());
    }
    let mut inside = BTreeSet::new();
    let mut folders = vec![PathBuf::new()];
    let mut entries = 0;
    while let Some(folder) = folders.pop() {
        let listed = match fs::read_dir(worktree.join(&folder)) {
            Ok(listed) => listed,
            Err(error) => {
                unsure(found, &at(&worktree.join(&folder))(error));
                continue;
            }
        };
        for entry in listed {
            entries += 1;
            if entries > ENTRIES {
                unsure(found, &"the copy has too many files to look through");
                folders.clear();
                break;
            }
            let entry = entry.map_err(at(worktree))?;
            // Neither of these follows a link.
            let kind = entry.file_type().map_err(at(worktree))?;
            if entry.file_name() == ".git" {
                // At the top, a file is how the copy belongs to its own repository.
                if !folder.as_os_str().is_empty() || kind.is_dir() {
                    inside.insert(folder.clone());
                }
            } else if kind.is_dir() {
                folders.push(folder.join(entry.file_name()));
            }
        }
    }
    // What is in a folder that Git records as a repository, although there is none, is left out of
    // every patch too.
    for link in links_of(from, start).await? {
        let path = worktree.join(&link);
        if !about(&path)?.is_some_and(|about| about.is_dir()) {
            continue;
        }
        if fs::read_dir(&path).map_err(at(&path))?.next().is_some() {
            inside.insert(PathBuf::from(link));
        }
    }
    let inside = inside.into_iter().map(|path| {
        let shown = path.to_string_lossy().into_owned();
        if shown.is_empty() {
            format!("{prefix}.")
        } else {
            format!("{prefix}{shown}")
        }
    });
    named(
        inside,
        &mut found.repositories,
        &mut found.more_repositories,
    );
    Ok(())
}

/// What the copy's index holds and its file doesn't, or no longer does. Without `worktree`, the
/// files aren't looked at, and all that is staged counts.
async fn staged(
    from: &Path,
    worktree: Option<&Path>,
    name: &str,
    prefix: &str,
    start: &str,
    found: &mut Unkept,
) -> Result<()> {
    let index = from
        .join(REPOSITORY)
        .join("worktrees")
        .join(name)
        .join("index");
    let Some(of_index) = about(&index)? else {
        return Ok(());
    };
    if !of_index.is_file() {
        return Err(Error::Invalid(format!("{} isn't a file", index.display())));
    }
    let own = Own::new(from, start)?;
    // A copy, so that the engine's own index stays as it is.
    let copy = own.folder().join("staged");
    fs::copy(&index, &copy).map_err(at(&index))?;
    let is_folder = |folder: &&Path| {
        let about = about(folder).ok().flatten();
        about.is_some_and(|about| about.is_dir())
    };
    let there = worktree.filter(is_folder);
    let beside = there.unwrap_or(from);
    let head = own.head_of(name).await;
    let head = head.unwrap_or_else(|| start.to_owned());

    let mut differ = own.staged(beside, &copy);
    differ.args(["diff-index", "--cached", "--no-renames", "-z", &head]);
    // For each, what it was and what it is, and then its path.
    let differ = own.output(differ).await?;
    let mut parts = differ.split_terminator('\0');
    let mut staged = Vec::new();
    while let (Some(what), Some(path)) = (parts.next(), parts.next()) {
        staged.push((what.to_owned(), path.to_owned()));
    }
    if let Some(worktree) = there
        && !staged.is_empty()
    {
        let mut refresh = own.staged(worktree, &copy);
        refresh.args(["update-index", "-q", "--unmerged", "--refresh"]);
        own.output(refresh).await?;
        let mut changed = own.compared(worktree, &copy, "diff-files");
        changed.args(["--name-only", "--no-renames", "-z"]);
        let changed = own.output(changed).await?;
        let changed: HashSet<_> = changed.split_terminator('\0').collect();
        staged.retain(|(_, path)| changed.contains(path.as_str()));
    }
    found
        .hashes
        .extend(staged.iter().map(|(what, _)| what.clone()));
    let paths = staged
        .into_iter()
        .map(|(_, path)| format!("{prefix}{path}"));
    named(paths, &mut found.staged, &mut found.more_staged);
    Ok(())
}

/// A file of the private repository as text, if it is a file and not too large.
fn text(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(at(path)(error)),
        Ok(about) if about.is_file() && about.len() < 10_000_000 => {
            let bytes = fs::read(path).map_err(at(path))?;
            Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
        }
        Ok(_) => Err(Error::Invalid(format!(
            "{} isn't a file that Flab reads",
            path.display()
        ))),
    }
}

/// The hashes of the objects that are in the private repository itself, and not borrowed from the
/// person's. Those are what was made in the copy.
async fn own_objects(own: &Own, from: &Path) -> Result<Vec<String>> {
    let objects = from.join(REPOSITORY).join("objects");
    let mut all = HashSet::new();
    for folder in fs::read_dir(&objects).map_err(at(&objects))? {
        let folder = folder.map_err(at(&objects))?;
        let Some(start) = folder.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if start.len() == 2 {
            for file in fs::read_dir(folder.path()).map_err(at(&objects))? {
                let name = file.map_err(at(&objects))?.file_name();
                all.insert(format!("{start}{}", name.to_string_lossy()));
                too_many(all.len())?;
            }
        }
    }
    let packs = objects.join("pack");
    let listed = match fs::read_dir(&packs) {
        Ok(listed) => Some(listed),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(at(&packs)(error)),
    };
    for file in listed.into_iter().flatten() {
        let path = file.map_err(at(&packs))?.path();
        if path.extension().is_none_or(|end| end != "idx") {
            continue;
        }
        if !fs::symlink_metadata(&path).is_ok_and(|about| about.is_file()) {
            return Err(Error::Invalid(format!("{} isn't a file", path.display())));
        }
        let index = File::open(&path).map_err(at(&path))?;
        let mut show = own.owned(from);
        show.arg("show-index").stdin(Stdio::from(index));
        // Where it is in the pack, the hash, and a checksum.
        for line in own.output(show).await?.lines() {
            all.extend(line.split(' ').nth(1).map(str::to_owned));
            too_many(all.len())?;
        }
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_unstable();
    Ok(all)
}

fn too_many(objects: usize) -> Result<()> {
    if objects <= OBJECTS {
        return Ok(());
    }
    Err(Error::Invalid(
        "the copy's repository has too much in it to look through".to_owned(),
    ))
}

/// A file with one of these on each line, for a command to read.
fn listed(own: &Own, hashes: &[String]) -> Result<Stdio> {
    let path = own.folder().join("hashes");
    let mut lines = hashes.join("\n");
    lines.push('\n');
    fs::write(&path, lines).map_err(at(&path))?;
    Ok(Stdio::from(File::open(&path).map_err(at(&path))?))
}

/// The branches of the private repository and the commit of each.
pub(crate) fn branches(repository: &Path) -> Result<Vec<(String, String)>> {
    let mut all = BTreeMap::new();
    if let Some(packed) = text(&repository.join("packed-refs"))? {
        for line in packed.lines() {
            if let Some((hash, name)) = line.split_once(" refs/heads/") {
                all.insert(name.to_owned(), hash.to_owned());
            }
        }
    }
    let heads = repository.join("refs/heads");
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        let Some(path) = Some(heads.join(&folder)).filter(|path| path.is_dir()) else {
            continue;
        };
        for entry in fs::read_dir(&path).map_err(at(&path))? {
            let entry = entry.map_err(at(&path))?;
            let name = folder.join(entry.file_name());
            if entry.file_type().map_err(at(&path))?.is_dir() {
                folders.push(name);
            } else if let Some(hash) = text(&entry.path())? {
                all.insert(name.to_string_lossy().into_owned(), hash.trim().to_owned());
            }
        }
    }
    Ok(all.into_iter().collect())
}

/// Those that no ref of the person's repository names: what is written in one goes with the copy.
async fn lost_tags(
    own: &Own,
    from: &Path,
    theirs: &Path,
    tags: &[String],
    found: &mut Unkept,
) -> Result<()> {
    if tags.is_empty() {
        return Ok(());
    }
    let there = async {
        let view = View::for_run(from, theirs).await?;
        let mut named_there = view.git();
        named_there.args(["for-each-ref", "--format=%(objectname)"]);
        own.output(named_there.into()).await
    };
    let there = match there.await {
        Ok(there) => there,
        // Then all of them are named, which may be more than are lost.
        Err(error) => {
            unsure(found, &error);
            String::new()
        }
    };
    let there: HashSet<_> = there.lines().collect();
    let lost: Vec<_> = tags
        .iter()
        .filter(|tag| !there.contains(tag.as_str()))
        .collect();
    let mut titles = Vec::new();
    for tag in lost.iter().take(NAMED) {
        let mut show = own.owned(from);
        show.args(["cat-file", "tag", tag]);
        let text = own.output(show).await?;
        let (head, message) = text.split_once("\n\n").unwrap_or((&text, ""));
        let name = head.lines().find_map(|line| line.strip_prefix("tag "));
        let title = message.lines().next().unwrap_or_default();
        titles.push(format!("{}: {title}", name.unwrap_or("a tag")));
    }
    found.hashes.extend(lost.iter().map(|tag| (*tag).clone()));
    let unread = lost.len() - titles.len();
    named(titles, &mut found.tags, &mut found.more_tags);
    found.more_tags += unread;
    Ok(())
}

/// Those of these commits that no branch, tag or other ref of the person's repository has. Where
/// that can't be told, a commit counts as not there, and the reason is given.
async fn not_theirs(
    own: &Own,
    from: &Path,
    theirs: &Path,
    hashes: Vec<String>,
) -> Result<(Vec<String>, Option<Error>)> {
    let view = match View::for_run(from, theirs).await {
        Ok(view) => view,
        // Then all of them are named, which may be more than are lost.
        Err(error) => return Ok((hashes, Some(error))),
    };
    let mut there = view.git();
    there.args(["cat-file", "--batch-check=%(objectname)"]);
    there.stdin(listed(own, &hashes)?);
    let there = match own.output(there.into()).await {
        Ok(there) => there,
        Err(error) => return Ok((hashes, Some(error))),
    };
    let (gone, here): (Vec<_>, Vec<_>) = there.lines().partition(|line| line.ends_with(" missing"));
    let mut lost: Vec<_> = gone
        .iter()
        .filter_map(|line| Some(line.strip_suffix(" missing")?.to_owned()))
        .collect();
    // Being there isn't enough: Git removes what no branch has.
    let mut why = None;
    if !here.is_empty() {
        let mut reach = view.git();
        reach.args(["rev-list", "--stdin", "--not", "--all"]);
        let here: Vec<_> = here.into_iter().map(str::to_owned).collect();
        reach.stdin(listed(own, &here)?);
        match own.output(reach.into()).await {
            Ok(alone) => lost.extend(
                here.into_iter()
                    .filter(|hash| alone.lines().any(|one| one == hash)),
            ),
            Err(error) => {
                why = Some(error);
                lost.extend(here);
            }
        }
    }
    Ok((lost, why))
}

/// Whether the person's repository still has this commit of the copy in `from`, as removing the
/// copy sees it. It fails if that can't be told.
pub(crate) async fn has_commit(from: &Path, theirs: &Path, commit: &str) -> Result<bool> {
    let own = Own::new(from, commit)?;
    let (lost, why) = not_theirs(&own, from, theirs, vec![commit.to_owned()]).await?;
    why.map_or(Ok(lost.is_empty()), Err)
}

async fn commits(
    from: &Path,
    theirs: &Path,
    start: &str,
    base: Option<&str>,
    found: &mut Unkept,
) -> Result<()> {
    let repository = from.join(REPOSITORY);
    if about(&repository)?.is_none() {
        return Ok(());
    }
    let own = Own::new(from, start)?;
    let mut hashes = own_objects(&own, from).await?;

    // The newest is the last line. Without the log, there is at most one.
    let mut stashes = Vec::new();
    if let Some(log) = text(&repository.join("logs/refs/stash"))? {
        for line in log.lines().rev() {
            let (about, message) = line.split_once('\t').unwrap_or((line, ""));
            let hash = about.split(' ').nth(1).unwrap_or_default();
            stashes.push((hash.to_owned(), message.to_owned()));
        }
    } else if let Some(hash) = text(&repository.join("refs/stash"))? {
        stashes.push((hash.trim().to_owned(), "a stash".to_owned()));
    }

    if !hashes.is_empty() {
        let mut kinds = own.owned(from);
        kinds.args(["cat-file", "--batch-check=%(objectname) %(objecttype)"]);
        kinds.stdin(listed(&own, &hashes)?);
        let kinds = own.output(kinds).await?;
        // It is in the folder, so it is there and Git can't read it.
        if kinds.lines().any(|line| line.ends_with(" missing")) {
            unsure(
                found,
                &"some of what is in the copy's repository can't be read",
            );
        }
        let tags = kinds.lines().filter_map(|line| line.strip_suffix(" tag"));
        let tags: Vec<_> = tags.map(str::to_owned).collect();
        lost_tags(&own, from, theirs, &tags, found).await?;
        hashes = kinds
            .lines()
            .filter_map(|line| Some(line.strip_suffix(" commit")?.to_owned()))
            .collect();
    }
    // Such as a branch that was made from here.
    if !hashes.is_empty() {
        let (lost, why) = not_theirs(&own, from, theirs, hashes).await?;
        if let Some(why) = why {
            unsure(found, &why);
        }
        hashes = lost;
    }

    let mut commits = Vec::new();
    if !hashes.is_empty() {
        let mut log = own.owned(from);
        log.args(["log", "--no-walk", "--stdin", "--no-show-signature"]);
        log.arg("--format=%H%x00%P%x00%s");
        log.stdin(listed(&own, &hashes)?);
        for line in own.output(log).await?.lines() {
            let mut parts = line.split('\0');
            if let (Some(hash), Some(parents), Some(title)) =
                (parts.next(), parts.next(), parts.next())
            {
                commits.push((hash.to_owned(), parents.to_owned(), title.to_owned()));
            }
        }
    }
    // A stash is a commit, with others for what was in the index and what was new.
    let mut of_stashes = HashSet::new();
    for (stash, _) in &stashes {
        of_stashes.insert(stash.clone());
        if let Some((_, parents, _)) = commits.iter().find(|(hash, ..)| hash == stash) {
            of_stashes.extend(parents.split(' ').skip(1).map(str::to_owned));
        }
    }
    // Not the one that Flab made, which is the person's own changes as they were.
    commits.retain(|(hash, ..)| Some(hash.as_str()) != base && !of_stashes.contains(hash));

    found
        .hashes
        .extend(commits.iter().map(|(hash, ..)| hash.clone()));
    found
        .hashes
        .extend(stashes.iter().map(|(hash, _)| hash.clone()));
    // With the branch that has it, so that one can be told from another. Read from the files,
    // because Flab's look has no branches of its own.
    let mut branch_of = HashMap::new();
    for (branch, tip) in branches(&repository)? {
        let mut from_tip = vec![tip];
        while let Some(hash) = from_tip.pop() {
            let Some((_, parents, _)) = commits.iter().find(|(one, ..)| *one == hash) else {
                continue;
            };
            if let Entry::Vacant(free) = branch_of.entry(hash.clone()) {
                from_tip.extend(parents.split(' ').map(str::to_owned));
                free.insert(branch.clone());
            }
        }
    }
    let titles = commits
        .into_iter()
        .map(|(hash, _, title)| match branch_of.get(&hash) {
            Some(branch) => format!("{title} (branch {branch})"),
            None => title,
        });
    named(titles, &mut found.commits, &mut found.more_commits);
    let messages = stashes.into_iter().map(|(_, message)| message);
    named(messages, &mut found.stashes, &mut found.more_stashes);
    Ok(())
}
