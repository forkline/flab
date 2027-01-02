//! What a private copy holds now, for a person who is about to make a branch or a run out of it. See
//! `docs/decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once`.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::said::{Conversation, Place};
use super::state::Talk;
use crate::{Result, git};

/// As much of the change as is shown.
const DIFF: usize = 100_000;
/// How many ignored files are named.
const IGNORED: usize = 50;
/// How many files of the change are named.
const FILES: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CopyLook {
    /// The person's repository.
    pub repository: std::path::PathBuf,
    /// The commit that the copy was made from.
    pub start: String,
    /// Says what all files of the copy hold now, and so whether it changed since a look.
    pub tree: String,
    /// What is different from `start`. A branch has exactly these.
    pub files: Vec<CopyFile>,
    /// How many more there are.
    pub more_files: usize,
    /// All of those that the person took along, also the ones that `files` doesn't name.
    pub taken: Vec<String>,
    /// The change as `git diff` shows it, or its beginning.
    pub diff: String,
    /// There is more of the change than `diff` has.
    pub cut: bool,
    /// What Git ignores in the copy, which no branch gets.
    pub ignored: Vec<String>,
    /// How many more there are.
    pub more_ignored: usize,
    /// Why no branch can be made as the copy is: a submodule has files that aren't committed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uncommitted: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CopyFile {
    pub path: String,
    /// `added`, `changed` or `removed`.
    pub change: &'static str,
    /// The person had changed it and took it along.
    pub yours: bool,
    /// It is there and its name is one of those that usually hold a secret.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

/// Looks at the copy. Nothing if there is none, or not yet. Writes only into the private repository,
/// and only if nothing works there, which the caller has to make sure of.
pub async fn look(dir: &Path) -> Result<Option<CopyLook>> {
    look_in(dir, dir).await
}

/// The same for a copy that was moved: `from` has `worktree` and `repo.git`, and `dir` is the
/// conversation.
pub async fn look_in(dir: &Path, from: &Path) -> Result<Option<CopyLook>> {
    let about = Conversation::load(dir)?;
    let Place::Copy {
        repository,
        commit,
        taken,
        ..
    } = about.place
    else {
        return Ok(None);
    };
    let worktree = from.join("worktree");
    // What is in its place is refused below, if it isn't the folder.
    if fs::symlink_metadata(&worktree).is_err() {
        return Ok(None);
    }
    let looked = git::look(from, &worktree, &commit, DIFF).await?;
    let mut diff = looked.diff;
    let cut = diff.len() > DIFF;
    diff.truncate(DIFF);
    let mut files = git::differing(from, &commit, &looked.tree).await?;
    git::none_inside(from, &worktree, &files).await?;
    let taken: Vec<_> = files
        .iter()
        .filter(|file| taken.contains(&file.path))
        .map(|file| file.path.clone())
        .collect();
    let is_private = |path: &str| {
        let name = path.rsplit('/').next().unwrap_or(path);
        flab_factory::is_private_name(name)
    };
    let more_files = files.len().saturating_sub(FILES);
    if more_files > 0 {
        // These are named in any case.
        files.sort_by_key(|file| !is_private(&file.path));
    }
    files.truncate(FILES);
    let files = files.into_iter().map(|file| CopyFile {
        change: match file.letter {
            'A' => "added",
            'D' => "removed",
            _ => "changed",
        },
        yours: taken.contains(&file.path),
        private: file.letter != 'D' && is_private(&file.path),
        path: file.path,
    });
    let files = files.collect();
    let mut ignored = looked.ignored;
    let more_ignored = ignored.len().saturating_sub(IGNORED);
    ignored.truncate(IGNORED);
    let uncommitted = git::uncommitted_note(from, &worktree, &commit).await;
    Ok(Some(CopyLook {
        repository,
        start: commit,
        tree: looked.tree,
        files,
        more_files,
        taken,
        diff: String::from_utf8_lossy(&diff).into_owned(),
        cut,
        ignored,
        more_ignored,
        uncommitted,
    }))
}

/// How much a private copy holds that no branch has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Held {
    /// Those that a commit made now would have: all that is different from where the copy began, or
    /// from the newest branch or commit that was made of it.
    pub files: usize,
    pub added: u64,
    pub removed: u64,
    /// The person's repository has a branch that was made from the copy, without this.
    pub partly: bool,
    /// Why no branch can be made of the copy as it is, so that something in it can't be kept.
    pub blocked: Option<String>,
    /// Why it isn't known whether a branch has it.
    pub unsure: Option<String>,
}

/// Counts it in the copy as it is now. All zero if the copy holds no change, or is as the
/// conversation began, or a branch that Flab made from it is in the person's repository and has
/// exactly what it holds. Nothing if it isn't a copy, or there is none yet.
///
/// `committed` are the commits that the person made out of it, which count like those branches.
///
/// It stores no content, so it can be asked often. Nothing may work there, which the caller has to
/// make sure of.
pub async fn held(dir: &Path, committed: &[String]) -> Result<Option<Held>> {
    let (has_place, report) = {
        let (talk, alive) = Talk::look(dir)?;
        (talk.has_place, talk.report(alive))
    };
    if !has_place {
        return Ok(None);
    }
    let Place::Copy {
        repository, commit, ..
    } = &report.place
    else {
        return Ok(None);
    };
    let worktree = dir.join("worktree");
    let copy = git::CopyNow::open(dir, &worktree, commit).await?;
    let now = copy.against(commit).await?;
    let blocked = git::blocked(dir, &worktree, commit, &now.links, copy.repositories()).await?;
    if blocked.is_none() {
        if now.files == 0 {
            return Ok(Some(Held::default()));
        }
        // Only what the person took along, as it was.
        if let Some(base) = &report.base
            && copy.against(base).await?.files == 0
        {
            return Ok(Some(Held::default()));
        }
    }
    let (mut now, mut partly, mut unsure) = (now, false, None);
    let branches = report.branches.iter().rev();
    let branches = branches.filter_map(|asked| Some(&asked.branch.as_ref()?.commit));
    for kept in committed.iter().rev().chain(branches) {
        match git::has_commit(dir, repository, kept).await {
            Ok(false) => {}
            Ok(true) => {
                let rest = copy.against(kept).await?;
                if blocked.is_none() && rest.files == 0 {
                    return Ok(Some(Held::default()));
                }
                // The next commit goes on top of the newest one.
                if !partly {
                    now = rest;
                }
                partly = true;
            }
            Err(error) => unsure = Some(error.to_string()),
        }
    }
    Ok(Some(Held {
        files: now.files,
        added: now.added,
        removed: now.removed,
        partly,
        blocked,
        unsure,
    }))
}

/// A working copy that the engine made beside Flab's own. What is in it is in no branch that Flab
/// makes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Elsewhere {
    pub folder: String,
    /// Brings its commits into the person's repository, as a branch of Flab's that no branch there
    /// has the name of, so that nothing of theirs moves. Missing if it has no commit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub get: Option<String>,
}

/// Those of a private copy, as far as the files say. Nothing is started for it.
pub fn elsewhere(dir: &Path) -> Vec<Elsewhere> {
    let Ok(about) = Conversation::load(dir) else {
        return Vec::new();
    };
    let Place::Copy { repository, .. } = about.place else {
        return Vec::new();
    };
    let quoted = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let own = dir.join("repo.git");
    let branches = git::own_branches(&own).unwrap_or_default();
    let all = git::other_worktrees(dir).unwrap_or_default().into_iter();
    all.filter_map(|other| {
        let head = own.join("worktrees").join(&other.name).join("HEAD");
        let head = fs::read_to_string(head).ok()?;
        let head = head.trim();
        let (commit, name) = match head.strip_prefix("ref: refs/heads/") {
            Some(branch) => {
                let tip = branches.iter().find(|(name, _)| name == branch);
                (tip.map(|(_, commit)| commit.as_str()), branch)
            }
            None => (Some(head), other.name.as_str()),
        };
        let commit = commit.filter(|one| one.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let get = commit.and_then(|commit| {
            // With the commit in its name, such a branch can only be one that this made before.
            let to = format!("refs/heads/flab/{}/{name}-{}", about.id, commit.get(..8)?);
            Some(format!(
                "git -C {} fetch --no-tags {} {}",
                quoted(&repository.to_string_lossy()),
                quoted(&own.to_string_lossy()),
                quoted(&format!("{commit}:{to}")),
            ))
        });
        Some(Elsewhere {
            folder: other.folder.to_string_lossy().into_owned(),
            get,
        })
    })
    .collect()
}

/// Where the changes of a copy are kept when the copy goes.
pub const KEPT_DIFF: &str = "removed-copy.diff";

/// Keeps everything that is different from the commit that the copy in `from` was made from as a
/// patch in the conversation `dir`, with all of it and nothing cut. With `again`, it takes the
/// place of one that is there. Returns how many files it has. Writes nothing if there is no copy
/// or no difference. Nothing may work there.
pub async fn keep(dir: &Path, from: &Path, again: bool) -> Result<Option<usize>> {
    let Some(look) = look_in(dir, from).await? else {
        return Ok(None);
    };
    let files = look.files.len() + look.more_files;
    let path = dir.join(KEPT_DIFF);
    let is_there = fs::symlink_metadata(&path).is_ok_and(|about| about.is_file());
    if files > 0 && (again || !is_there) {
        let worktree = from.join("worktree");
        git::save_diff(from, &worktree, &look.start, &path).await?;
    }
    Ok(Some(files))
}

/// What the copy in `from` holds that no patch of its files has. Nothing if it isn't a copy.
pub async fn unkept(dir: &Path, from: &Path) -> Result<Option<git::Unkept>> {
    let about = Conversation::load(dir)?;
    let Place::Copy {
        repository, commit, ..
    } = about.place
    else {
        return Ok(None);
    };
    let base = super::inspect(dir)?.base;
    let unkept = git::unkept(from, &repository, &commit, base.as_deref());
    Ok(Some(unkept.await))
}
