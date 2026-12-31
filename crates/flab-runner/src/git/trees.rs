//! What the folder of a conversation held at a moment, as a Git tree in a repository of Flab's own.
//! See `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.
//!
//! The agent wrote in that folder, so Git runs nothing there: no `git add`, no index of it, and no
//! filter, attribute, hook or configuration. Git only lists the files, by its ignore rules, and
//! hashes them as their bytes are.
//!
//! Nothing is written into another repository, not even the date of a file in it. So its objects
//! are read, but never there when something is written: Git sets the date of one that it would
//! write again.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::Instant;

use super::inside::git_dirs;
use super::own::head_named;
use super::{git, printed};
use crate::{Error, Result, at};

/// The repository, in the folder of the conversation.
pub const TREES: &str = "trees.git";

/// A larger file is named, and not kept.
const LARGEST: u64 = 5_000_000;
/// As large as the trees of one conversation can get.
const MOST: u64 = 1_000_000_000;
/// As many things can be named that aren't in a tree.
const MOST_LEFT_OUT: usize = 1_000;
/// As many files are hashed at once, between two looks at the time.
const AT_ONCE: usize = 500;

/// The folder to keep a tree of.
pub(crate) struct Folder {
    pub top: PathBuf,
    /// The commit whose files are in the tree whatever an ignore rule says.
    pub tracked: Option<String>,
    /// Where the objects of that commit are.
    pub objects: Option<PathBuf>,
    /// An `info/exclude` whose rules count there.
    pub excluded: Option<PathBuf>,
    /// Whether its hashes are SHA-256.
    pub sha256: bool,
}

/// Something in the folder that isn't in the tree, apart from what Git ignores: a file over 5 MB
/// or one that can't be read, and a repository inside the folder, whose path ends with a `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    pub path: String,
    /// Changes when a large file does, as far as its size and time tell.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stamp: String,
}

/// A tree that was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Taken {
    pub tree: String,
    pub left_out: Vec<LeftOut>,
}

/// What the last tree had at a path.
#[derive(Clone, PartialEq)]
struct Known {
    mode: String,
    hash: String,
    /// The size, times and number of the file, if they are enough to know that its content is
    /// still this one.
    stamp: String,
}

#[derive(Default)]
struct Cache {
    /// The last tree, and nothing if it wasn't made to the end.
    tree: String,
    tracked: String,
    files: BTreeMap<Vec<u8>, Known>,
}

impl Cache {
    fn load(path: &Path) -> Self {
        let text = fs::read(path).unwrap_or_default();
        let mut parts = text.split(|byte| *byte == 0);
        let word = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut cache = Self {
            tree: parts.next().map(word).unwrap_or_default(),
            tracked: parts.next().map(word).unwrap_or_default(),
            files: BTreeMap::new(),
        };
        while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
            let about = word(about);
            let mut about = about.splitn(3, ' ');
            let mut next = || about.next().unwrap_or_default().to_owned();
            let known = Known {
                mode: next(),
                hash: next(),
                stamp: next(),
            };
            cache.files.insert(path.to_vec(), known);
        }
        cache
    }

    fn save(&self, path: &Path) -> Result<()> {
        let mut text = format!("{}\0{}\0", self.tree, self.tracked).into_bytes();
        for (path, known) in &self.files {
            let about = format!("{} {} {}\0", known.mode, known.hash, known.stamp);
            text.extend_from_slice(about.as_bytes());
            text.extend_from_slice(path);
            text.push(0);
        }
        write_whole(path, &text)
    }
}

/// Writes a file in one step, through no link that is in its place.
fn write_whole(path: &Path, content: &[u8]) -> Result<()> {
    let folder = path.parent().expect("it is in the repository");
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    file.write_all(content).map_err(at(path))?;
    file.persist(path).map_err(|error| at(path)(error.error))?;
    Ok(())
}

/// A file or a link, as a look without following it sees it.
struct Found {
    mode: &'static str,
    size: u64,
    modified: i128,
    stamp: String,
}

/// Looks at each path. Nothing for one that is gone, is a folder or is behind a link. `None` in it
/// for one that is neither a file nor a link.
fn look_at(top: &Path, paths: &[Vec<u8>]) -> Vec<Option<Option<Found>>> {
    let mut folders: HashMap<&[u8], bool> = HashMap::new();
    let mut is_folder = |folder| {
        *folders.entry(folder).or_insert_with_key(|folder| {
            let about = fs::symlink_metadata(top.join(OsStr::from_bytes(folder)));
            about.is_ok_and(|about| about.is_dir())
        })
    };
    let look = paths.iter().map(|path| {
        let slashes = path.iter().enumerate().filter(|(_, byte)| **byte == b'/');
        for (end, _) in slashes {
            if !is_folder(&path[..end]) {
                return None;
            }
        }
        let about = fs::symlink_metadata(top.join(OsStr::from_bytes(path))).ok()?;
        if about.is_dir() {
            return None;
        }
        let mode = if about.is_symlink() {
            "120000"
        } else if !about.is_file() {
            return Some(None);
        } else if about.mode() & 0o100 != 0 {
            "100755"
        } else {
            "100644"
        };
        let nanos =
            |seconds: i64, nanos: i64| i128::from(seconds) * 1_000_000_000 + i128::from(nanos);
        let modified = nanos(about.mtime(), about.mtime_nsec());
        let changed = nanos(about.ctime(), about.ctime_nsec());
        Some(Some(Found {
            mode,
            size: about.size(),
            modified: modified.max(changed),
            stamp: format!(
                "{} {modified} {changed} {} {mode}",
                about.size(),
                about.ino()
            ),
        }))
    });
    look.collect()
}

/// The stamp to remember, if another content since `started` would surely have other times. A file
/// system that keeps whole seconds needs more room.
fn settled(found: &Found, started: i128) -> String {
    let whole = found.modified % 1_000_000_000 == 0;
    let room = if whole { 2_000_000_000 } else { 100_000_000 };
    if found.modified < started - room {
        found.stamp.clone()
    } else {
        String::new()
    }
}

/// Whether Git can open it, without following a link or waiting for a pipe.
fn opens(path: &Path) -> bool {
    let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
    let mut options = OpenOptions::new();
    options.read(true).custom_flags(flags.bits().cast_signed());
    options.open(path).is_ok()
}

/// In the quotes that Git reads.
fn quoted(path: &[u8]) -> Vec<u8> {
    let mut quoted = vec![b'"'];
    for byte in path {
        match byte {
            b'"' | b'\\' => quoted.extend([b'\\', *byte]),
            b'\n' => quoted.extend(b"\\n"),
            _ => quoted.push(*byte),
        }
    }
    quoted.push(b'"');
    quoted
}

/// A person's checkout, as far as trees of it need to know. Only reads from it.
pub(crate) async fn checkout(run_dir: &Path, folder: &Path) -> Result<Folder> {
    let missing = || Error::Invalid(format!("{} isn't in a Git repository", folder.display()));
    let top = parsed(run_dir, folder, &["--show-toplevel"]).await;
    let top = top.map_err(|_| missing())?;
    let common = parsed(run_dir, folder, &["--git-common-dir"]).await?;
    let format = parsed(run_dir, folder, &["--show-object-format"]).await?;
    // Missing before the first commit.
    let head = parsed(run_dir, folder, &["--verify", "--quiet", "HEAD^{commit}"]).await;
    Ok(Folder {
        top,
        tracked: head.ok().and_then(|head| Some(head.to_str()?.to_owned())),
        objects: Some(common.join("objects")),
        excluded: Some(common.join("info/exclude")),
        sha256: format.as_os_str() == "sha256",
    })
}

/// What `rev-parse` says, which can be a path with any bytes.
async fn parsed(run_dir: &Path, folder: &Path, args: &[&str]) -> Result<PathBuf> {
    let mut command = git(run_dir, folder);
    command
        .args(["rev-parse", "--path-format=absolute"])
        .args(args);
    let mut printed = printed(command).await?;
    printed.truncate(printed.len().saturating_sub(1));
    Ok(PathBuf::from(OsString::from_vec(printed)))
}

pub(crate) struct Store {
    /// The folder of the conversation.
    dir: PathBuf,
    path: PathBuf,
}

impl Store {
    pub(crate) fn new(dir: &Path) -> Self {
        // Git starts also in the folder itself, from where a relative one would lead elsewhere.
        let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        Self {
            path: dir.join(TREES),
            dir,
        }
    }

    pub(crate) fn exists(&self) -> bool {
        fs::symlink_metadata(&self.path).is_ok_and(|about| about.is_dir())
    }

    /// Creates what is missing, and writes its configuration anew, as for each Git folder that
    /// Flab writes.
    fn prepare(&self, sha256: bool) -> Result<()> {
        for name in ["", "objects", "refs", "info"] {
            let path = self.path.join(name);
            match fs::create_dir(&path) {
                Err(error) if error.kind() != io::ErrorKind::AlreadyExists => {
                    return Err(at(&path)(error));
                }
                _ => {}
            }
            // A link in its place would lead Git elsewhere.
            if !fs::symlink_metadata(&path).is_ok_and(|about| about.is_dir()) {
                return Err(Error::Invalid(format!("{} isn't a folder", path.display())));
            }
        }
        let format = if sha256 {
            "repositoryformatversion = 1\n[extensions]\nobjectformat = sha256"
        } else {
            "repositoryformatversion = 0"
        };
        let config = format!("[core]\nbare = false\n{format}\n");
        write_whole(&self.path.join("config"), config.as_bytes())?;
        write_whole(&self.path.join("HEAD"), b"ref: refs/heads/none\n")
    }

    /// Git on this repository, which reads also the objects in `borrowed`.
    fn git(&self, borrowed: Option<&Path>) -> Command {
        let mut command = git(&self.dir, &self.dir);
        command.args(["-c", "core.splitIndex=false", "-c", "core.quotePath=false"]);
        command
            .env("GIT_DIR", &self.path)
            .env("GIT_INDEX_FILE", self.path.join("index"))
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_NO_LAZY_FETCH", "1");
        if let Some(borrowed) = borrowed {
            let mut path = borrowed.as_os_str().as_bytes().to_vec();
            // Otherwise a colon in the name would end it.
            if path.contains(&b':') || path.starts_with(b"\"") {
                path = quoted(&path);
            }
            command.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", OsString::from_vec(path));
        }
        command
    }

    /// Feeds a command, and returns what it prints.
    async fn fed(&self, mut command: Command, input: Vec<u8>) -> Result<Vec<u8>> {
        let failed = |error: io::Error| Error::Git(error.to_string());
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(failed)?;
        let mut stdin = child.stdin.take().expect("it was piped");
        let write = async move {
            stdin.write_all(&input).await?;
            stdin.shutdown().await
        };
        // Both at once, because it may print while it still reads. If it ended early, it says why.
        let (_, output) = tokio::join!(write, child.wait_with_output());
        let output = output.map_err(failed)?;
        if output.status.success() {
            return Ok(output.stdout);
        }
        let message = String::from_utf8_lossy(&output.stderr);
        Err(Error::Git(message.trim().to_owned()))
    }

    /// The paths of a commit, with their modes and hashes. None if it can't be read.
    async fn files_of(
        &self,
        borrowed: Option<&Path>,
        commit: &str,
    ) -> BTreeMap<Vec<u8>, (String, String)> {
        let mut list = self.git(borrowed);
        list.args([
            "ls-tree",
            "-r",
            "-z",
            "--full-tree",
            "--end-of-options",
            commit,
        ]);
        let listed = printed(list).await.unwrap_or_default();
        let entries = listed.split(|byte| *byte == 0).filter_map(|entry| {
            let tab = entry.iter().position(|byte| *byte == b'\t')?;
            let mut about = std::str::from_utf8(&entry[..tab]).ok()?.split(' ');
            let (mode, _, hash) = (about.next()?, about.next()?, about.next()?);
            let about = (mode.to_owned(), hash.to_owned());
            Some((entry[tab + 1..].to_vec(), about))
        });
        entries.collect()
    }

    /// Remembers what a private copy has as it was made, before anything works there, so that the
    /// first tree reads only what changed. `left` are the ignored files that were copied into it.
    pub(crate) async fn begin(&self, folder: &Folder, left: &[String]) -> Result<()> {
        self.prepare(folder.sha256)?;
        let ignored: String = left.iter().map(|name| format!("{name}\0")).collect();
        write_whole(&self.path.join("ignored"), ignored.as_bytes())?;
        let Some(commit) = &folder.tracked else {
            return Ok(());
        };
        let tracked = self.files_of(folder.objects.as_deref(), commit).await;
        let paths: Vec<_> = tracked.keys().cloned().collect();
        let mut cache = Cache {
            tracked: commit.clone(),
            ..Cache::default()
        };
        let found = look_at(&folder.top, &paths);
        for (path, found) in paths.into_iter().zip(found) {
            if let Some(Some(Found { stamp, .. })) = found {
                let (mode, hash) = tracked[&path].clone();
                cache.files.insert(path, Known { mode, hash, stamp });
            }
        }
        cache.save(&self.path.join("files"))
    }

    /// Keeps a tree of what the folder holds now. Stops reading at `until`, and remembers what it
    /// read, so that the next time has less to do.
    pub(crate) async fn take(&self, folder: &Folder, until: Instant) -> Result<Taken> {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let started = since.map_or(0, |since| since.as_nanos().cast_signed());
        // Not through a link that was put in its place.
        if !fs::symlink_metadata(&folder.top).is_ok_and(|about| about.is_dir()) {
            return Err(Error::Invalid("the folder isn't there".into()));
        }
        self.prepare(folder.sha256)?;
        let excluded = folder
            .excluded
            .as_deref()
            .filter(|path| fs::symlink_metadata(path).is_ok_and(|about| about.is_file()));
        let excluded = excluded.map(fs::read).and_then(io::Result::ok);
        write_whole(
            &self.path.join("info/exclude"),
            &excluded.unwrap_or_default(),
        )?;

        let borrowed = folder.objects.as_deref();
        let cache = Cache::load(&self.path.join("files"));
        let tracked = match &folder.tracked {
            Some(commit) => self.files_of(borrowed, commit).await,
            None => BTreeMap::new(),
        };
        let (mut paths, repositories) = self.listed(&folder.top).await?;
        let linked = |mode: &String| mode == "160000";
        paths.extend(
            tracked
                .iter()
                .filter(|(_, (mode, _))| !linked(mode))
                .map(|(path, _)| path.clone()),
        );
        let paths: Vec<_> = paths.into_iter().collect();

        // Both sides of a change are kept, so that it can be shown whatever becomes of the
        // repository that they came from.
        let mut copy = BTreeSet::new();
        let mut files = BTreeMap::new();
        let mut left_out = Vec::new();
        let mut leave = |path: &[u8], stamp: String| {
            let path = String::from_utf8_lossy(path).into_owned();
            left_out.push(LeftOut { path, stamp });
        };
        for path in repositories
            .iter()
            .filter(|path| !tracked.contains_key(*path))
        {
            leave(&[path.as_slice(), b"/"].concat(), String::new());
        }
        let (mut links, mut changed, mut new) = (Vec::new(), Vec::new(), 0);
        let found = look_at(&folder.top, &paths);
        for (path, found) in paths.into_iter().zip(found) {
            let Some(found) = found else {
                // It is gone, or a folder is in its place.
                let gone = tracked.get(&path).filter(|(mode, _)| !linked(mode));
                copy.extend(gone.map(|(_, hash)| hash.clone()));
                continue;
            };
            let Some(found) = found else {
                leave(&path, String::new());
                continue;
            };
            match cache.files.get(&path) {
                Some(known) if known.stamp == found.stamp => {
                    files.insert(path, known.clone());
                }
                _ if found.size > LARGEST => {
                    leave(&path, format!("{} {}", found.size, found.modified));
                }
                _ if found.mode == "120000" => links.push((path, found)),
                _ if !opens(&folder.top.join(OsStr::from_bytes(&path))) => {
                    leave(&path, String::new());
                }
                _ => {
                    new += found.size;
                    changed.push((path, found));
                }
            }
        }
        if left_out.len() > MOST_LEFT_OUT {
            return Err(Error::Invalid(format!(
                "more than {MOST_LEFT_OUT} files are too large or can't be read"
            )));
        }
        // A repository that the commit links is the commit that it is on, read from its files.
        for (path, (mode, hash)) in tracked.iter().filter(|(_, (mode, _))| linked(mode)) {
            let inner = folder.top.join(OsStr::from_bytes(path));
            if fs::symlink_metadata(&inner).is_ok_and(|about| about.is_dir()) {
                let head = git_dirs(&inner).and_then(|(of, common)| head_named(&of, &common));
                let known = Known {
                    mode: mode.clone(),
                    hash: head.unwrap_or_else(|| hash.clone()),
                    stamp: String::new(),
                };
                files.insert(path.clone(), known);
            }
        }
        // What could be new in the trees, at most.
        if size_of(&self.path) + new > MOST {
            return Err(Error::Invalid(format!(
                "the trees of this conversation would take more than {} GB. Is a folder of built \
                 files missing from .gitignore?",
                MOST / 1_000_000_000
            )));
        }

        for (path, found) in links {
            let target = fs::read_link(folder.top.join(OsStr::from_bytes(&path)));
            let mut write = self.git(None);
            write.args(["hash-object", "-w", "--stdin"]);
            let target = target.map(|target| target.into_os_string().into_vec());
            let hash = self.fed(write, target.unwrap_or_default()).await?;
            let hash = String::from_utf8_lossy(&hash).trim().to_owned();
            if let Some((_, before)) = tracked.get(&path)
                && *before != hash
            {
                copy.insert(before.clone());
            }
            let known = Known {
                mode: found.mode.into(),
                hash,
                stamp: settled(&found, started),
            };
            files.insert(path, known);
        }
        let mut complete = true;
        for some in changed.chunks(AT_ONCE) {
            if Instant::now() >= until {
                complete = false;
                break;
            }
            // What the commit has stays there. Only the others are stored.
            let committed: Vec<_> = some
                .iter()
                .filter(|(path, _)| tracked.contains_key(path))
                .map(|(path, _)| path.as_slice())
                .collect();
            let hashes = self.hashes(&folder.top, &committed, false).await?;
            let same: HashMap<_, _> = committed
                .into_iter()
                .zip(hashes)
                .filter(|(path, hash)| tracked[*path].1 == *hash)
                .collect();
            let others: Vec<_> = some
                .iter()
                .map(|(path, _)| path.as_slice())
                .filter(|path| !same.contains_key(path))
                .collect();
            let mut stored = self.hashes(&folder.top, &others, true).await?.into_iter();
            for (path, found) in some {
                let hash = match same.get(path.as_slice()) {
                    Some(hash) => hash.clone(),
                    None => {
                        copy.extend(tracked.get(path).map(|(_, hash)| hash.clone()));
                        stored.next().expect("Git prints a hash for each")
                    }
                };
                let known = Known {
                    mode: found.mode.into(),
                    hash,
                    stamp: settled(found, started),
                };
                files.insert(path.clone(), known);
            }
        }
        // What the commit before had and this one doesn't may be in no branch any more.
        if let Some(commit) = &folder.tracked
            && !cache.tracked.is_empty()
            && cache.tracked != *commit
        {
            for (path, (mode, hash)) in self.files_of(borrowed, &cache.tracked).await {
                if !linked(&mode) && tracked.get(&path).is_none_or(|(_, now)| *now != hash) {
                    copy.insert(hash);
                }
            }
        }
        self.copy_in(borrowed, &copy).await;

        // Unchanged, so the last tree is the one for this too.
        let same = !cache.tree.is_empty()
            && cache.files.len() == files.len()
            && cache
                .files
                .iter()
                .zip(&files)
                .all(|((a, x), (b, y))| a == b && x.mode == y.mode && x.hash == y.hash);
        let tree = match (complete, same) {
            (false, _) => String::new(),
            (true, true) => cache.tree,
            (true, false) => self.write_tree(&files).await?,
        };
        let cache = Cache {
            tree: tree.clone(),
            tracked: folder.tracked.clone().unwrap_or_default(),
            files,
        };
        cache.save(&self.path.join("files"))?;
        if !complete {
            return Err(Error::Invalid(
                "reading the files took too long. What was read is remembered".into(),
            ));
        }
        Ok(Taken { tree, left_out })
    }

    /// The files that aren't ignored, and the repositories inside the folder. What Git ignored
    /// when the first tree was taken stays out, whatever the rules say since.
    async fn listed(&self, top: &Path) -> Result<(BTreeSet<Vec<u8>>, Vec<Vec<u8>>)> {
        let mut status = self.git(None);
        status.current_dir(top);
        status.args(["--no-optional-locks", "status", "--porcelain", "-z"]);
        status.args([
            "--untracked-files=all",
            "--no-renames",
            "--ignored=matching",
        ]);
        // No index, so that every file counts as new.
        status
            .env("GIT_WORK_TREE", top)
            .env("GIT_INDEX_FILE", self.path.join("none"));
        let listed = printed(status).await?;
        let entries = listed.split(|byte| *byte == 0);
        let of = |sign: &'static [u8]| {
            entries
                .clone()
                .filter_map(move |entry| entry.strip_prefix(sign))
        };
        let path = self.path.join("ignored");
        let ignored = match fs::read(&path) {
            Ok(ignored) => ignored,
            Err(_) => {
                let ignored: Vec<u8> = of(b"!! ").flat_map(|path| [path, b"\0"].concat()).collect();
                write_whole(&path, &ignored)?;
                ignored
            }
        };
        let ignored: BTreeSet<&[u8]> = ignored.split(|byte| *byte == 0).collect();
        // It, or a folder that it is in.
        let stays_out = |path: &[u8]| {
            let mut slashes = path.iter().enumerate().filter(|(_, byte)| **byte == b'/');
            ignored.contains(path) || slashes.any(|(end, _)| ignored.contains(&path[..=end]))
        };
        let (mut files, mut repositories) = (BTreeSet::new(), Vec::new());
        for path in of(b"?? ").filter(|path| !stays_out(path)) {
            match path.strip_suffix(b"/") {
                // A repository is listed as its folder.
                Some(folder) => repositories.push(folder.to_vec()),
                None => {
                    files.insert(path.to_vec());
                }
            }
        }
        Ok((files, repositories))
    }

    /// The hashes of these files as their bytes are, in the same order. With `keep`, they are
    /// stored too.
    async fn hashes(&self, top: &Path, paths: &[&[u8]], keep: bool) -> Result<Vec<String>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut hash = self.git(None);
        hash.current_dir(top);
        hash.args(["hash-object", "--no-filters", "--stdin-paths"]);
        if keep {
            hash.arg("-w");
        }
        let list = paths
            .iter()
            .flat_map(|path| [&quoted(path)[..], b"\n"].concat());
        let printed = self.fed(hash, list.collect()).await?;
        let printed = String::from_utf8_lossy(&printed);
        Ok(printed.lines().map(str::to_owned).collect())
    }

    /// Copies these objects from the borrowed ones. What can't be copied is said when it is
    /// missed.
    async fn copy_in(&self, borrowed: Option<&Path>, hashes: &BTreeSet<String>) {
        // Only loose objects are written here.
        let is_missing = |hash: &&String| {
            let (folder, name) = hash.split_at(2);
            !self.path.join("objects").join(folder).join(name).exists()
        };
        let list: String = hashes
            .iter()
            .filter(is_missing)
            .map(|hash| format!("{hash}\n"))
            .collect();
        if borrowed.is_none() || list.is_empty() {
            return;
        }
        let mut pack = self.git(borrowed);
        pack.args(["pack-objects", "--quiet", "--stdout"]);
        let Ok(pack) = self.fed(pack, list.into_bytes()).await else {
            return;
        };
        let mut unpack = self.git(None);
        unpack.args(["unpack-objects", "-q"]);
        let _ = self.fed(unpack, pack).await;
    }

    async fn write_tree(&self, files: &BTreeMap<Vec<u8>, Known>) -> Result<String> {
        match fs::remove_file(self.path.join("index")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                return Err(at(&self.path)(error));
            }
            _ => {}
        }
        let mut lines = Vec::new();
        for (path, known) in files {
            let about = format!("{} {}\t", known.mode, known.hash);
            lines.extend_from_slice(about.as_bytes());
            lines.extend_from_slice(path);
            lines.push(0);
        }
        let mut update = self.git(None);
        update.args(["update-index", "-z", "--index-info"]);
        self.fed(update, lines).await?;
        let mut write = self.git(None);
        // What didn't change stays where it is.
        write.args(["write-tree", "--missing-ok"]);
        let tree = printed(write).await?;
        Ok(String::from_utf8_lossy(&tree).trim().to_owned())
    }

    /// The paths that differ between two trees, with Git's letter for how. Needs no content.
    pub(crate) async fn differing(
        &self,
        borrowed: Option<&Path>,
        from: &str,
        to: &str,
    ) -> Result<Vec<(Vec<u8>, char)>> {
        let mut command = self.git(borrowed);
        command.args([
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--end-of-options",
            from,
            to,
        ]);
        let printed = printed(command).await?;
        let mut parts = printed.split(|byte| *byte == 0);
        let mut files = Vec::new();
        while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
            let letter = about.last().copied().unwrap_or(b'M');
            files.push((path.to_vec(), char::from(letter)));
        }
        Ok(files)
    }

    /// The lines that are new and gone in each file that differs. None for a binary one. Fails if
    /// a content isn't there any more.
    pub(crate) async fn lines(
        &self,
        borrowed: Option<&Path>,
        from: &str,
        to: &str,
    ) -> Result<HashMap<String, Option<(u64, u64)>>> {
        let mut command = self.git(borrowed);
        command.args(["diff-tree", "-r", "-z", "--no-renames", "--numstat"]);
        command.args([
            "--no-ext-diff",
            "--no-textconv",
            "--end-of-options",
            from,
            to,
        ]);
        let printed = printed(command).await?;
        let lines = printed.split(|byte| *byte == 0).filter_map(|entry| {
            let mut parts = entry.splitn(3, |byte| *byte == b'\t');
            let mut number = || std::str::from_utf8(parts.next()?).ok()?.parse().ok();
            let (added, removed): (Option<u64>, Option<u64>) = (number(), number());
            let path = String::from_utf8_lossy(parts.next()?).into_owned();
            Some((path, added.zip(removed)))
        });
        Ok(lines.collect())
    }

    /// The change between two trees as `git diff` shows it, without the paths in `except`. If it
    /// is longer than `most`, the files that fit, and `true`.
    pub(crate) async fn patch(
        &self,
        borrowed: Option<&Path>,
        from: &str,
        to: &str,
        except: &BTreeSet<&str>,
        most: usize,
    ) -> Result<(String, bool)> {
        let output = tempfile::NamedTempFile::new_in(&self.path).map_err(at(&self.path))?;
        let mut command = self.git(borrowed);
        command.args(["diff-tree", "-r", "-p", "--no-renames", "--submodule=short"]);
        command.args(["--no-ext-diff", "--no-textconv", "--no-color"]);
        command.args(["--src-prefix=a/", "--dst-prefix=b/"]);
        command.arg("--output").arg(output.path());
        command.args(["--end-of-options", from, to]);
        if !except.is_empty() {
            command.args(["--", "."]);
            command.args(
                except
                    .iter()
                    .map(|path| format!(":(top,exclude,literal){path}")),
            );
        }
        printed(command).await?;
        let mut patch = Vec::new();
        let file = fs::File::open(output.path()).map_err(at(output.path()))?;
        let read = file.take(most as u64 + 1).read_to_end(&mut patch);
        read.map_err(at(output.path()))?;
        let cut = patch.len() > most;
        if cut {
            let next = b"\ndiff --git ";
            patch.truncate(most);
            let last = patch.windows(next.len()).rposition(|window| window == next);
            patch.truncate(last.map_or(0, |end| end + 1));
        }
        Ok((String::from_utf8_lossy(&patch).into_owned(), cut))
    }
}

fn size_of(folder: &Path) -> u64 {
    let mut size = 0;
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            // Neither of these follows a link.
            match entry.metadata() {
                Ok(about) if about.is_dir() => folders.push(entry.path()),
                Ok(about) => size += about.len(),
                Err(_) => {}
            }
        }
    }
    size
}
