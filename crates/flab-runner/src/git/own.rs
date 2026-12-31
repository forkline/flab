//! A Git folder of Flab's own for a private copy. See `docs/decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once`.
//!
//! An engine can write whatever it likes into the configuration of its private repository, also a
//! command that Git would then run for Flab, such as a filter. So Flab's Git never reads that
//! configuration. It gets a new folder each time, with a configuration that Flab wrote, which borrows
//! the objects of the private repository. The person's own configuration counts as everywhere.

use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{OpenOptionsExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;

use super::{REPOSITORY, git};
use crate::{Error, Result, at};

/// What Git does on a copy takes seconds, also with files of hundreds of MB. Much longer means that
/// something keeps it from going on, such as a named pipe where it expects a file.
const LIMIT: Duration = Duration::from_secs(5 * 60);
/// How such a folder's name begins.
const PREFIX: &str = ".flab-git-";
/// The file in it that stays locked as long as the folder is used.
const LOCK: &str = "lock";
/// No folder is this new and left behind, and one that is may not be locked yet.
const NEW: Duration = Duration::from_secs(60);
/// As much of a list of ignored files as Flab takes over.
const MOST_EXCLUDED: u64 = 1_000_000;

pub(super) struct Own {
    /// Removed with this.
    folder: tempfile::TempDir,
    /// Released after the folder is gone.
    _lock: File,
    limit: Duration,
    run_dir: PathBuf,
    large: Option<&'static str>,
}

impl Own {
    /// `like` is a hash of the repository, which says which kind of hashes it has.
    pub(super) fn new(run_dir: &Path, like: &str) -> Result<Self> {
        Self::create(run_dir, like, true)
    }

    /// The same, but what Git writes for it stays in the folder and goes with it. It still reads
    /// the objects of the private repository.
    pub(super) fn keeping_nothing(run_dir: &Path, like: &str) -> Result<Self> {
        Self::create(run_dir, like, false)
    }

    fn create(run_dir: &Path, like: &str, keeps: bool) -> Result<Self> {
        clear(run_dir);
        let folder = tempfile::Builder::new().prefix(PREFIX).tempdir_in(run_dir);
        let folder = folder.map_err(at(run_dir))?;
        let path = folder.path().join(LOCK);
        let lock = File::create(&path).map_err(at(&path))?;
        lock.lock().map_err(at(&path))?;
        let (own, theirs) = (folder.path(), run_dir.join(REPOSITORY));
        let write = |name: &str, text: &[u8]| {
            let path = own.join(name);
            fs::write(&path, text).map_err(at(&path))
        };
        let format = if like.len() == 64 {
            "repositoryformatversion = 1\n[extensions]\nobjectformat = sha256"
        } else {
            "repositoryformatversion = 0"
        };
        write(
            "config",
            format!("[core]\nbare = false\n{format}\n").as_bytes(),
        )?;
        // Nothing that is asked here goes by its own branch.
        write("HEAD", b"ref: refs/heads/none\n")?;
        for name in ["refs", "info"] {
            let path = own.join(name);
            fs::create_dir(&path).map_err(at(&path))?;
        }
        // What Flab wrote there for ignored files that are in the copy. Without it, they would
        // become part of a branch.
        if let Some(excluded) = plain(&theirs.join("info/exclude")) {
            write("info/exclude", &excluded)?;
        }
        // A filter such as Git LFS keeps what it cleaned next to the objects.
        let shared: &[&str] = if keeps {
            let lfs = theirs.join("lfs");
            match fs::create_dir(&lfs) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                    return Err(at(&lfs)(error));
                }
                _ => {}
            }
            &["objects", "lfs", "shallow"]
        } else {
            let info = own.join("objects/info");
            fs::create_dir_all(&info).map_err(at(&info))?;
            let mut borrowed = theirs.join("objects").into_os_string().into_vec();
            borrowed.push(b'\n');
            write("objects/info/alternates", &borrowed)?;
            &["shallow"]
        };
        for name in shared {
            if *name != "shallow" || theirs.join(name).exists() {
                let link = own.join(name);
                symlink(theirs.join(name), &link).map_err(at(&link))?;
            }
        }
        Ok(Self {
            folder,
            _lock: lock,
            limit: LIMIT,
            run_dir: run_dir.to_owned(),
            large: None,
        })
    }

    #[cfg(test)]
    pub(super) fn with_limit(mut self, limit: Duration) -> Self {
        self.limit = limit;
        self
    }

    /// A place for files that are only needed as long as this.
    pub(super) fn folder(&self) -> &Path {
        self.folder.path()
    }

    /// Runs a command of this folder, and returns what it prints. One that takes too long is
    /// stopped: that process, which Flab started, and no other.
    pub(super) async fn printed(&self, mut command: Command) -> Result<Vec<u8>> {
        // Dropping what waits for it stops it.
        command.kill_on_drop(true);
        let Ok(output) = tokio::time::timeout(self.limit, command.output()).await else {
            return Err(Error::Git(format!(
                "Git didn't finish within {} seconds, so Flab stopped it. Something in the copy \
                 may keep it from going on, such as a named pipe",
                self.limit.as_secs()
            )));
        };
        let output = output.map_err(|error| Error::Git(error.to_string()))?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let message = String::from_utf8_lossy(&output.stderr);
        Err(Error::Git(message.trim().to_owned()))
    }

    pub(super) async fn output(&self, command: Command) -> Result<String> {
        let printed = self.printed(command).await?;
        Ok(String::from_utf8_lossy(&printed).into_owned())
    }

    /// Files from this size on are streamed, and count as binary.
    pub(super) fn with_large_files_from(mut self, size: &'static str) -> Self {
        self.large = Some(size);
        self
    }

    /// Git with this folder, started in `dir`.
    pub(super) fn owned(&self, dir: &Path) -> Command {
        let mut command = git(&self.run_dir, dir);
        if let Some(size) = self.large {
            command.args(["-c", &format!("core.bigFileThreshold={size}")]);
        }
        command
            .env("GIT_DIR", self.folder.path())
            // A replacement in the private repository would change what a hash stands for.
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            // Nothing is fetched for a look, whatever a configuration says of a partial clone.
            .env("GIT_NO_LAZY_FETCH", "1");
        command
    }

    /// For the working copy, with `index` as its index.
    pub(super) fn staged(&self, worktree: &Path, index: &Path) -> Command {
        let mut command = self.owned(worktree);
        command
            .env("GIT_WORK_TREE", worktree)
            .env("GIT_INDEX_FILE", index);
        command
    }

    /// A command that compares the files of the working copy with `index`, such as `diff-files`.
    /// Each of these goes through here, or through the one below.
    ///
    /// Without the option, Git would start `git status` inside a repository that the index links,
    /// and run what the configuration there says, which the engine wrote.
    pub(super) fn compared(&self, worktree: &Path, index: &Path, command: &str) -> Command {
        let mut compared = self.staged(worktree, index);
        compared.args([command, "--ignore-submodules=dirty"]);
        compared
    }

    /// The same, and it says nothing of a link that is new, on another commit or gone, whatever
    /// `.gitmodules` says of it. Git doesn't look into any then.
    pub(super) fn compared_apart_from_links(
        &self,
        worktree: &Path,
        index: &Path,
        command: &str,
    ) -> Command {
        let mut compared = self.staged(worktree, index);
        compared.args([command, "--ignore-submodules=all"]);
        compared
    }

    /// The commit that the working copy is on, whatever the engine did to its `.git` file. Read
    /// from the files, so that Git doesn't need the engine's configuration for it.
    pub(super) async fn head(&self) -> Option<String> {
        self.head_of("worktree").await
    }

    /// The same for a working copy that the private repository has under this name.
    pub(super) async fn head_of(&self, name: &str) -> Option<String> {
        let repository = self.run_dir.join(REPOSITORY);
        let at = head_named(&repository.join("worktrees").join(name), &repository)?;
        let mut command = self.owned(&self.run_dir);
        command.args(["rev-parse", "--verify", "--quiet"]);
        command.arg(format!("{at}^{{commit}}"));
        Some(self.output(command).await.ok()?.trim().to_owned())
    }
}

/// The hash that `HEAD` in the Git folder `of` names, with the branches that are in `repository`.
pub(super) fn head_named(of: &Path, repository: &Path) -> Option<String> {
    let mut at = text(&of.join("HEAD"))?;
    // A branch can name another one.
    for _ in 0..5 {
        let Some(name) = at.strip_prefix("ref: ") else {
            break;
        };
        let inside = Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if !inside || !name.starts_with("refs/") {
            return None;
        }
        at = text(&repository.join(name)).or_else(|| {
            let packed = text(&repository.join("packed-refs"))?;
            let line = packed
                .lines()
                .find(|line| line.ends_with(&format!(" {name}")))?;
            Some(line.split(' ').next()?.to_owned())
        })?;
    }
    let is_hash = !at.is_empty() && at.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_hash.then_some(at)
}

/// Removes the folders that an earlier Flab left, because it was stopped while it used them. Only
/// its own: each has a file that stays locked while it is used.
fn clear(run_dir: &Path) {
    let Ok(entries) = fs::read_dir(run_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(PREFIX) {
            continue;
        }
        let Some(lock) = open_file(&entry.path().join(LOCK)) else {
            continue;
        };
        let age = lock.metadata().and_then(|about| about.modified());
        let is_old = age.is_ok_and(|at| at.elapsed().is_ok_and(|age| age > NEW));
        if is_old && lock.try_lock().is_ok() {
            // What doesn't go now goes another time.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Opens it if it is a file. The engine can put a named pipe there, which would wait for somebody
/// to write into it, also one that appears right after the look.
fn open_file(path: &Path) -> Option<File> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    let mut options = fs::OpenOptions::new();
    options.read(true).custom_flags(flags.bits().cast_signed());
    options.open(path).ok()
}

/// What a file holds, if it is a file and not too large. The engine can put anything there.
fn plain(path: &Path) -> Option<Vec<u8>> {
    let about = fs::symlink_metadata(path).ok()?;
    let fits = about.is_file() && about.len() <= MOST_EXCLUDED;
    fits.then(|| fs::read(path).ok()).flatten()
}

fn text(path: &Path) -> Option<String> {
    Some(String::from_utf8(plain(path)?).ok()?.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn repository() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let mut init = std::process::Command::new("git");
        init.args(["init", "--quiet", "--bare"]);
        init.arg(dir.path().join(REPOSITORY));
        assert!(init.status().unwrap().success());
        dir
    }

    #[tokio::test]
    async fn git_that_cannot_go_on_is_stopped_with_the_reason() {
        let dir = repository();
        let worktree = dir.path().join("worktree");
        fs::create_dir(&worktree).unwrap();
        // Git waits for somebody to write into it.
        rustix::fs::mknodat(
            rustix::fs::CWD,
            worktree.join(".gitattributes"),
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            0,
        )
        .unwrap();
        fs::write(worktree.join("a"), "a").unwrap();
        let own = Own::new(dir.path(), "").unwrap();
        let own = own.with_limit(Duration::from_secs(1));
        let mut add = own.staged(&worktree, &dir.path().join("index"));
        add.args(["add", "--all"]);
        let error = own.output(add).await.unwrap_err().to_string();
        assert!(error.contains("within 1 seconds"), "{error}");
    }

    #[test]
    fn folders_that_were_left_behind_are_removed_and_those_in_use_are_not() {
        let dir = repository();
        let folder = |name: &str| {
            let path = dir.path().join(name);
            fs::create_dir(&path).unwrap();
            let lock = File::create(path.join(LOCK)).unwrap();
            lock.set_modified(SystemTime::now() - 2 * NEW).unwrap();
            (path, lock)
        };
        let (left, _) = folder(".flab-git-left");
        let (used, lock) = folder(".flab-git-used");
        lock.lock().unwrap();
        let (other, _) = folder(".git-of-someone");
        let pipe = dir.path().join(".flab-git-pipe");
        fs::create_dir(&pipe).unwrap();
        rustix::fs::mknodat(
            rustix::fs::CWD,
            pipe.join(LOCK),
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            0,
        )
        .unwrap();
        let new = dir.path().join(".flab-git-new");
        fs::create_dir(&new).unwrap();
        File::create(new.join(LOCK)).unwrap();
        let own = Own::new(dir.path(), "").unwrap();
        assert!(!left.exists());
        assert!(used.exists() && other.exists() && new.exists() && pipe.exists());
        assert!(own.folder().exists());
    }
}
