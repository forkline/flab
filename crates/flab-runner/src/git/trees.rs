//! What the folder of a conversation held at a moment, as a Git tree in a repository of Flab's own.
//! See `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.
//!
//! The agent wrote in that folder, so Git runs nothing there: no `git add`, no index of it, and no
//! filter, attribute, hook or configuration. Git only lists the files, by its ignore rules. Flab
//! copies them, each opened part by part without following a link, and Git hashes the copies as
//! their bytes are.
//!
//! Nothing is written into another repository, not even the date of a file in it. So its objects
//! are read, but never there when something is written: Git sets the date of one that it would
//! write again.

mod read;
mod restore;
mod show;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::Instant;

use super::view::{apart, file_named};
use super::{Place, View, folder, git, start};
use crate::{Error, Result, at};
use read::{Copied, Look, Reader, inventory, is_plain};
pub use restore::Left;
pub(crate) use show::Difference;

/// The repository, in the folder of the conversation.
pub const TREES: &str = "trees.git";

/// A larger file is named, and not kept.
const LARGEST: u64 = 5_000_000;
/// As large as the trees of one conversation can get.
const MOST: u64 = 1_000_000_000;
/// As many things can be named that aren't in a tree.
const MOST_LEFT_OUT: usize = 1_000;
/// As many files are read at once, and as much of them, between two looks at the time.
const AT_ONCE: usize = 500;
const MUCH_AT_ONCE: u64 = 64_000_000;
/// As much of a list of ignored files as Flab takes over.
const MOST_RULES: u64 = 1_000_000;
/// How the name of a folder begins that is only there for one use.
const WORK: &str = "work-";
/// The mode of a repository that a commit links.
const LINKED: &str = "160000";

/// Until when something may be read. Whoever waits for it can make it earlier.
pub(crate) struct Pace(Mutex<Instant>);

impl Pace {
    pub(crate) fn new(limit: Duration) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Instant::now() + limit)))
    }

    pub(crate) fn until(&self) -> Instant {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends after this at the latest.
    pub(crate) fn shorten(&self, limit: Duration) {
        let mut until = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *until = (*until).min(Instant::now() + limit);
    }

    fn is_over(&self) -> bool {
        Instant::now() >= self.until()
    }
}

/// Ends what still reads on another thread when nobody waits for it any more.
struct Ends(Arc<Pace>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.shorten(Duration::ZERO);
    }
}

/// Whether the file at this path usually holds a secret, by its name. Such a file is in no tree,
/// also if Git doesn't ignore it or the commit has it.
pub(crate) fn is_private(path: &[u8]) -> bool {
    let name = path.rsplit(|byte| *byte == b'/').next().unwrap_or(path);
    flab_factory::is_private_name(&String::from_utf8_lossy(name))
}

/// Whether `folder` is the home folder or has it inside, however either of them is written.
fn covers_home(folder: &Path, home: &Path) -> bool {
    let Ok(folder) = fs::metadata(folder) else {
        return false;
    };
    // Where its links and `..` lead.
    let Ok(home) = fs::canonicalize(home) else {
        return false;
    };
    home.ancestors().any(|one| {
        // The same folder, also through a mount.
        let one = fs::metadata(one);
        one.is_ok_and(|one| one.dev() == folder.dev() && one.ino() == folder.ino())
    })
}

/// The folder to keep a tree of.
#[derive(Clone)]
pub(crate) struct Folder {
    pub top: PathBuf,
    /// The commit that it is on.
    pub tracked: Option<String>,
    /// Whether its hashes are SHA-256.
    pub sha256: bool,
    /// The Git folder with the objects of that commit, and with an `info/exclude` that counts.
    pub repository: Option<PathBuf>,
    /// The repository of a person's own folder, to see that it stays the same one.
    pub place: Option<Place>,
    /// The list of ignored files that the settings of the repository name. Without one, the
    /// person's own counts.
    pub excludes: Option<PathBuf>,
    /// The conversation began with that commit, and not with the first tree.
    pub is_copy: bool,
}

/// Something in the folder that isn't in the tree, apart from what Git ignores: a file over 5 MB
/// or one that can't be read, and a folder that isn't looked into, whose path ends with a `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    pub path: String,
    /// The bytes of the path in hex, if `path` can't say them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<String>,
    /// Changes when a large file does, as far as its size and time tell.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stamp: String,
}

impl LeftOut {
    fn new(path: &[u8], stamp: String) -> Self {
        let bytes = str::from_utf8(path).is_err().then(|| {
            path.iter().fold(String::new(), |mut all, byte| {
                write!(all, "{byte:02x}").expect("a string takes all");
                all
            })
        });
        Self {
            path: String::from_utf8_lossy(path).into_owned(),
            bytes,
            stamp,
        }
    }

    /// The path, byte for byte.
    pub(crate) fn name(&self) -> Vec<u8> {
        let exact = self.bytes.as_deref().and_then(|hex| {
            let pairs = hex.as_bytes().chunks(2);
            let bytes = pairs.map(|pair| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok());
            bytes.collect::<Option<Vec<u8>>>()
        });
        exact.unwrap_or_else(|| self.path.clone().into_bytes())
    }
}

/// A tree that was kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Taken {
    pub tree: String,
    /// The commit that the folder was on, and the top of its files.
    pub commit: Option<String>,
    pub top: PathBuf,
    pub left_out: Vec<LeftOut>,
}

/// The files of a commit or a tree, with their modes and hashes.
type Files = BTreeMap<Vec<u8>, (String, String)>;

/// What Flab read at a path.
#[derive(Clone, PartialEq)]
struct Known {
    mode: String,
    hash: String,
    /// See [`read::Found::stamp`]. Empty if it isn't enough to know that the content is still this
    /// one.
    stamp: String,
}

/// What was read before, so that only what changed is read again.
#[derive(Default)]
struct Cache(BTreeMap<Vec<u8>, Known>);

impl Cache {
    fn load(path: &Path) -> Self {
        let text = fs::read(path).unwrap_or_default();
        let mut parts = text.split(|byte| *byte == 0);
        let mut files = BTreeMap::new();
        while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
            let about = String::from_utf8_lossy(about);
            let mut about = about.splitn(3, ' ');
            let mut next = || about.next().unwrap_or_default().to_owned();
            let known = Known {
                mode: next(),
                hash: next(),
                stamp: next(),
            };
            files.insert(path.to_vec(), known);
        }
        Self(files)
    }

    fn save(&self, path: &Path) -> Result<()> {
        let mut text = Vec::new();
        for (path, known) in &self.0 {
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

/// A list with a zero after each name.
fn list_of<'a>(names: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    let mut list = Vec::new();
    for name in names {
        list.extend_from_slice(name);
        list.push(0);
    }
    list
}

fn names_in(list: &[u8]) -> BTreeSet<Vec<u8>> {
    let names = list
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty());
    names.map(<[u8]>::to_vec).collect()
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

/// How many of these go together, by their number and their sizes. At least one.
fn fit(sizes: impl Iterator<Item = u64>) -> usize {
    let mut all = 0;
    let fit = sizes.take(AT_ONCE).take_while(|size| {
        all += size;
        all <= MUCH_AT_ONCE
    });
    fit.count().max(1)
}

/// A person's own folder in the repository that it belonged to when the conversation began: `top`
/// and `git_dir` are from then. It fails if the folder belongs to another one now.
pub(crate) async fn checkout(
    path: &Path,
    top: Option<&Path>,
    git_dir: Option<&Path>,
) -> Result<Folder> {
    let place = same_place(path, top, git_dir).await?;
    let view = apart(move || View::open(place)).await?;
    let tracked = view.commit().await?;
    let place = view.place();
    let settings = place.settings();
    let excludes = settings.get("core.excludesfile");
    Ok(Folder {
        top: place.folder().to_owned(),
        tracked,
        sha256: settings.get("extensions.objectformat") == Some("sha256"),
        repository: Some(place.common_dir().to_owned()),
        excludes: excludes.map(|value| file_named(value, place.top()).into()),
        place: Some(place.clone()),
        is_copy: false,
    })
}

/// The repository of such a folder, without a question to Git about its commits.
pub(crate) async fn same_place(
    path: &Path,
    top: Option<&Path>,
    git_dir: Option<&Path>,
) -> Result<Place> {
    let (Some(top), Some(git_dir)) = (top, git_dir) else {
        return Err(Error::Invalid(format!(
            "when the conversation began, Flab noted no Git repository for {}",
            path.display()
        )));
    };
    let asked = path.to_owned();
    let now = apart(move || Place::of(&asked)).await?;
    now.filter(|now| now.top() == Some(top) && now.git_dir() == git_dir)
        .ok_or_else(|| {
            Error::Invalid(format!(
                "{} isn't in the Git repository any more in which the conversation began",
                path.display()
            ))
        })
}

/// The list of ignored files that the settings of a repository name, for a copy of it.
pub(crate) async fn excludes_of(repository: &Path) -> Option<PathBuf> {
    let repository = repository.to_owned();
    let place = apart(move || Place::of(&repository)).await.ok()??;
    let value = place.settings().get("core.excludesfile")?;
    Some(file_named(value, place.top()).into())
}

/// Something to do apart from the thread that listens, such as reading many files.
struct Ready {
    /// For this use alone. It goes with the last one who has it.
    work: Arc<folder::Folder>,
    cache: Cache,
    stored: HashSet<String>,
    size: u64,
}

#[derive(Clone)]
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

    /// The configuration, for each kind of hashes.
    fn config(sha256: bool) -> String {
        let format = if sha256 {
            "repositoryformatversion = 1\n[extensions]\nobjectformat = sha256"
        } else {
            "repositoryformatversion = 0"
        };
        format!("[core]\nbare = false\n{format}\n")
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
        }
        write_whole(&self.path.join("config"), Self::config(sha256).as_bytes())?;
        write_whole(&self.path.join("HEAD"), b"ref: refs/heads/none\n")?;
        self.check()
    }

    /// Fails if it isn't a repository as Flab makes it, in which Git could be led elsewhere.
    fn check(&self) -> Result<()> {
        let strange =
            |path: &Path, why: &str| Err(Error::Invalid(format!("{} {why}", path.display())));
        for name in ["", "objects", "refs", "info"] {
            let path = self.path.join(name);
            if !fs::symlink_metadata(&path).is_ok_and(|about| about.is_dir()) {
                return strange(&path, "isn't a folder");
            }
        }
        for name in ["commondir", "objects/info/alternates"] {
            let path = self.path.join(name);
            if fs::symlink_metadata(&path).is_ok() {
                return strange(&path, "isn't from Flab, so it doesn't use this repository");
            }
        }
        let path = self.path.join("config");
        let config = folder::plain(&path, MOST_RULES).unwrap_or_default();
        if ![false, true]
            .map(|sha256| Self::config(sha256).into_bytes())
            .contains(&config)
        {
            return strange(&path, "isn't as Flab wrote it");
        }
        Ok(())
    }

    /// Git on this repository, which reads also the objects in `borrowed`.
    fn git(&self, borrowed: Option<&Path>) -> Command {
        let mut command = git(&self.dir, &self.dir);
        command.args(["-c", "core.splitIndex=false", "-c", "core.quotePath=false"]);
        // Names are as they were found. Flab looked at them, and Git writes no file here.
        command.args([
            "-c",
            "core.protectNTFS=false",
            "-c",
            "core.protectHFS=false",
        ]);
        command
            .env("GIT_DIR", &self.path)
            // No command uses it that doesn't name another.
            .env("GIT_INDEX_FILE", self.path.join("none"));
        if let Some(borrowed) = borrowed {
            lends(&mut command, &[borrowed]);
        }
        command
    }

    /// Feeds a command, and returns what it prints.
    async fn fed(&self, mut command: Command, input: Vec<u8>) -> Result<Vec<u8>> {
        let failed = |error: io::Error| Error::Git(error.to_string());
        start::check(command.as_std())?;
        command
            .kill_on_drop(true)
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

    /// What a commit or a tree has. With `sizes`, the sizes of the files too.
    async fn listing(
        &self,
        borrowed: Option<&Path>,
        of: &str,
        sizes: bool,
    ) -> Result<(Files, HashMap<String, u64>)> {
        self.listing_with(self.git(borrowed), of, sizes).await
    }

    async fn listing_with(
        &self,
        mut list: Command,
        of: &str,
        sizes: bool,
    ) -> Result<(Files, HashMap<String, u64>)> {
        list.args(["ls-tree", "-r", "-z", "--full-tree"]);
        if sizes {
            list.arg("-l");
        }
        list.args(["--end-of-options", of]);
        let listed = start::printed(list).await?;
        let (mut files, mut known) = (Files::new(), HashMap::new());
        for entry in listed
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let strange = || Error::Git("it printed a list that Flab can't read".to_owned());
            let tab = entry.iter().position(|byte| *byte == b'\t');
            let (about, path) = entry.split_at(tab.ok_or_else(strange)?);
            let about = str::from_utf8(about).map_err(|_| strange())?;
            let mut about = about.split_ascii_whitespace();
            let (mode, hash) = (about.next(), about.nth(1));
            let (mode, hash) = mode.zip(hash).ok_or_else(strange)?;
            if let Some(size) = about.next().and_then(|size| size.parse().ok()) {
                known.insert(hash.to_owned(), size);
            }
            files.insert(path[1..].to_vec(), (mode.to_owned(), hash.to_owned()));
        }
        Ok((files, known))
    }

    /// What the commit has, and the names that the first commit had. A failure isn't a commit with
    /// nothing in it.
    async fn tracked(&self, folder: &Folder) -> Result<(Files, BTreeSet<Vec<u8>>)> {
        let objects = folder.repository.as_ref().map(|at| at.join("objects"));
        let tracked = match &folder.tracked {
            Some(commit) => self.listing(objects.as_deref(), commit, false).await?.0,
            None => Files::new(),
        };
        let path = self.path.join("first");
        let first = match fs::read(&path) {
            Ok(first) => names_in(&first),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                write_whole(&path, &list_of(tracked.keys().map(Vec::as_slice)))?;
                tracked.keys().cloned().collect()
            }
            Err(error) => return Err(at(&path)(error)),
        };
        Ok((tracked, first))
    }

    /// Writes down once what counts for the whole conversation, and takes over the rules of now.
    fn take_over(&self, folder: &Folder) -> Result<()> {
        // `first` is written right after this, so a setting from later doesn't count.
        if let Some(excludes) = &folder.excludes
            && !self.path.join("first").exists()
        {
            let rules = folder::plain_behind_a_link(excludes, MOST_RULES);
            write_whole(&self.path.join("excludes"), &rules.unwrap_or_default())?;
        }
        let mut rules = None;
        if let Some(repository) = &folder.repository {
            let objects = repository.join("objects");
            folder::check_files(folder::read_in(&objects))?;
            let lent = self.path.join("lenders");
            if fs::symlink_metadata(&lent).is_err() {
                write_whole(&lent, &lenders(&objects))?;
            }
            self.same_lenders(&objects)?;
            rules = folder::plain(&repository.join("info/exclude"), MOST_RULES);
        }
        write_whole(&self.path.join("info/exclude"), &rules.unwrap_or_default())
    }

    /// Fails if the repository reads the objects of others than when the conversation began.
    fn same_lenders(&self, objects: &Path) -> Result<()> {
        let path = self.path.join("lenders");
        if fs::read(&path).map_err(at(&path))? == lenders(objects) {
            return Ok(());
        }
        Err(Error::Invalid(format!(
            "{} names other repositories than when the conversation began",
            objects.join("info/alternates").display()
        )))
    }

    /// The objects of a repository, if what Flab noted of it still holds.
    pub(crate) fn may_read(&self, repository: &Path) -> Result<PathBuf> {
        let objects = repository.join("objects");
        folder::check_files(folder::read_in(&objects))?;
        if self.path.join("lenders").exists() {
            self.same_lenders(&objects)?;
        }
        Ok(objects)
    }

    /// The part of the folder that is Flab's own data, if it is in there.
    fn own_part(&self, top: &Path) -> Option<Vec<u8>> {
        let dir = fs::canonicalize(&self.dir).ok()?;
        // A conversation's folder is `conversations/<id>` in the data folder.
        let own = dir.ancestors().take(3);
        let inside = own.filter_map(|own| own.strip_prefix(top).ok());
        let outermost = inside.filter(|own| *own != Path::new("")).last()?;
        Some([outermost.as_os_str().as_bytes(), b"/"].concat())
    }

    /// Remembers what a private copy has as it was made, before anything works there, and keeps
    /// the first tree of it. `left` are the ignored files that were copied into it.
    pub(crate) async fn begin(
        &self,
        folder: &Folder,
        left: &[String],
        pace: &Arc<Pace>,
    ) -> Result<Taken> {
        let (store, sha256) = (self.clone(), folder.sha256);
        let ignored = list_of(left.iter().map(String::as_bytes));
        apart(move || {
            store.prepare(sha256)?;
            write_whole(&store.path.join("ignored"), &ignored)
        })
        .await?;
        if let Some(commit) = &folder.tracked {
            let objects = folder.repository.as_ref().map(|at| at.join("objects"));
            let listed = self.listing(objects.as_deref(), commit, true).await?;
            let (store, top, pace) = (self.clone(), folder.top.clone(), pace.clone());
            apart(move || store.note(&top, listed, &pace)).await?;
        }
        self.take(folder, pace).await
    }

    /// A file as large as the one of the commit is that one, because Git just wrote it. Any other
    /// was changed by a filter or its line ends, so it is read.
    fn note(
        &self,
        top: &Path,
        (files, sizes): (Files, HashMap<String, u64>),
        pace: &Pace,
    ) -> Result<()> {
        let mut reader = Reader::new(top)?;
        let mut cache = Cache::default();
        for (path, (mode, hash)) in files {
            if pace.is_over() {
                break;
            }
            if !is_plain(&path) {
                continue;
            }
            if let Look::Is(found) = reader.look(&path)
                && found.mode == mode
                && sizes.get(&hash) == Some(&found.size)
            {
                let stamp = found.stamp;
                cache.0.insert(path, Known { mode, hash, stamp });
            }
        }
        cache.save(&self.path.join("files"))
    }

    /// Keeps a tree of what the folder holds now. Stops reading when the time is over, and
    /// remembers what it read, so that the next time has less to do.
    pub(crate) async fn take(&self, folder: &Folder, pace: &Arc<Pace>) -> Result<Taken> {
        let _ends = Ends(pace.clone());
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let started = since.map_or(0, |since| since.as_nanos().cast_signed());
        let (store, about) = (self.clone(), folder.clone());
        let mut ready = apart(move || store.ready(&about)).await?;
        let objects = folder.repository.as_ref().map(|at| at.join("objects"));
        let borrowed = objects.as_deref();

        let (tracked, first) = self.tracked(folder).await?;
        let (mut paths, mut left_out) = self.listed(folder, &tracked).await?;
        let own = self.own_part(&folder.top);
        // What the first commit had counts whatever an ignore rule says. What was added since in
        // spite of one doesn't.
        for path in tracked.keys().filter(|path| first.contains(*path)) {
            let is_own = own.as_ref().is_some_and(|own| path.starts_with(own));
            if tracked[path].0 != LINKED && !is_own {
                paths.insert(path.clone());
            }
        }

        // By their names, also those of the commit. They are looked at, and never read.
        let (private, paths): (BTreeSet<_>, BTreeSet<_>) =
            paths.into_iter().partition(|path| is_private(path));

        let (top, looking) = (folder.top.clone(), pace.clone());
        let (mut reader, looked) = apart(move || {
            let mut reader = Reader::new(&top)?;
            let mut looked = Vec::new();
            for path in private.into_iter().chain(paths) {
                if looking.is_over() {
                    return Err(Error::Invalid("looking at all files took too long".into()));
                }
                let look = if is_plain(&path) {
                    reader.look(&path)
                } else {
                    Look::Strange
                };
                looked.push((path, look));
            }
            Ok((reader, looked))
        })
        .await?;

        let mut files = BTreeMap::new();
        let (mut unread, mut new) = (Vec::new(), 0);
        let mut secrets = Vec::new();
        for (path, look) in looked {
            if is_private(&path) {
                match look {
                    Look::Nothing => {}
                    Look::Strange => secrets.push(LeftOut::new(&path, String::new())),
                    Look::Is(found) => {
                        let stamp = format!("{} {}", found.size, found.modified);
                        secrets.push(LeftOut::new(&path, stamp));
                    }
                }
                continue;
            }
            let found = match look {
                // It is gone, or a folder or a link on the way is in its place.
                Look::Nothing => continue,
                Look::Strange => {
                    left_out.push(LeftOut::new(&path, String::new()));
                    continue;
                }
                Look::Is(found) => found,
            };
            if found.size > LARGEST {
                let stamp = format!("{} {}", found.size, found.modified);
                left_out.push(LeftOut::new(&path, stamp));
                continue;
            }
            let has = |hash: &String| {
                let committed = tracked.get(&path).is_some_and(|(_, is)| is == hash);
                committed || ready.stored.contains(hash)
            };
            match ready.cache.0.get(&path) {
                // Its content has to be somewhere, also when the folder is on another commit.
                Some(known) if known.stamp == found.stamp && has(&known.hash) => {
                    files.insert(path, known.clone());
                }
                _ => {
                    if !tracked.contains_key(&path) {
                        new += found.size;
                    }
                    unread.push((path, found.size));
                }
            }
        }
        check_left_out(&left_out)?;
        check_size(ready.size + new)?;
        for (path, (mode, hash)) in tracked.iter().filter(|(_, (mode, _))| mode == LINKED) {
            let (look, top) = (path.clone(), folder.top.clone());
            let common = folder.repository.clone();
            let (back, is_there, view) = apart(move || {
                let mut reader = reader;
                let is_there = is_plain(&look) && reader.has_folder(&look);
                let view = is_there.then(|| linked(&top, &look, common.as_deref()));
                Ok((reader, is_there, view.flatten()))
            })
            .await?;
            reader = back;
            let inside = [path.as_slice(), b"/"].concat();
            let has_files = || {
                let mut after = files.range::<Vec<u8>, _>(&inside..);
                after
                    .next()
                    .is_some_and(|(next, _)| next.starts_with(&inside))
            };
            if !is_there || has_files() {
                continue;
            }
            // Without a repository that is surely the linked one, it counts as unchanged.
            let now = match view {
                Some(view) => view.commit().await.ok().flatten(),
                None => None,
            };
            let now = now.filter(|now| now.len() == hash.len());
            let known = Known {
                mode: mode.clone(),
                hash: now.unwrap_or_else(|| hash.clone()),
                stamp: String::new(),
            };
            files.insert(path.clone(), known);
        }

        let mut rest = unread.as_slice();
        while !rest.is_empty() && !pace.is_over() {
            let (some, later) = rest.split_at(fit(rest.iter().map(|(_, size)| *size)));
            let paths: Vec<_> = some.iter().map(|(path, _)| path.clone()).collect();
            let (work, reading) = (ready.work.clone(), pace.clone());
            let (back, paths, copied) = apart(move || {
                let mut reader = reader;
                let copied = reader.copy(&paths, work.path(), started, &reading)?;
                Ok((reader, paths, copied))
            })
            .await?;
            reader = back;
            let done = copied.len();
            self.store(
                &tracked,
                &mut ready,
                paths,
                copied,
                &mut files,
                &mut left_out,
            )
            .await?;
            if done < some.len() {
                break;
            }
            rest = later;
        }
        check_left_out(&left_out)?;
        // They don't count for the limit: a repository can have many certificates for its tests.
        secrets.truncate(MOST_LEFT_OUT);
        left_out.append(&mut secrets);
        let is_complete = rest.is_empty();
        let cache = Cache(files);
        cache.save(&self.path.join("files"))?;
        if let Some(place) = folder.place.clone() {
            apart(move || place.still()).await?;
        }
        if let Some(objects) = borrowed {
            self.same_lenders(objects)?;
        }
        if !is_complete {
            return Err(Error::Invalid(
                "reading the files took too long. What was read is remembered".into(),
            ));
        }

        let kept = self.path.join("kept");
        let last = match fs::read_to_string(&kept) {
            Ok(tree) => Some((
                Some(tree.clone()),
                self.listing(None, &tree, false).await?.0,
            )),
            Err(_) if folder.is_copy => Some((None, tracked)),
            Err(_) => None,
        };
        let is_same = |before: &Files| {
            before.len() == cache.0.len()
                && before
                    .iter()
                    .zip(&cache.0)
                    .all(|((path, (mode, hash)), (is, now))| {
                        path == is && *mode == now.mode && *hash == now.hash
                    })
        };
        let tree = match &last {
            Some((Some(tree), before)) if is_same(before) => tree.clone(),
            _ => {
                let tree = self.write_tree(ready.work.path(), &cache.0).await?;
                // Both sides of a change are kept, so that it can be shown whatever becomes of
                // the repository that they came from.
                let mut has_both = true;
                if let Some((_, before)) = last {
                    let gone = before.into_iter().filter_map(|(path, (mode, hash))| {
                        let is_now = cache.0.get(&path).is_some_and(|now| now.hash == hash);
                        (mode != LINKED && !is_now && !is_private(&path)).then_some(hash)
                    });
                    has_both = self.copy_in(borrowed, gone.collect(), &ready, pace).await?;
                }
                // Otherwise the next one looks again for what this one had no time for.
                if has_both {
                    write_whole(&kept, tree.as_bytes())?;
                }
                tree
            }
        };
        Ok(Taken {
            tree,
            commit: folder.tracked.clone(),
            top: folder.top.clone(),
            left_out,
        })
    }

    /// What has to be there before anything is read.
    fn ready(&self, folder: &Folder) -> Result<Ready> {
        // Not through a link that was put in its place.
        if !fs::symlink_metadata(&folder.top).is_ok_and(|about| about.is_dir()) {
            return Err(Error::Invalid("the folder isn't there".into()));
        }
        // Git ignores little there, so private files would get into Flab's data folder.
        if std::env::home_dir().is_some_and(|home| covers_home(&folder.top, &home)) {
            return Err(Error::Invalid(
                "the folder is your home folder or contains it, so a tree of it would copy your \
                 private files"
                    .into(),
            ));
        }
        self.prepare(folder.sha256)?;
        self.take_over(folder)?;
        folder::clear(&self.path, WORK);
        let (stored, size) = inventory(&self.path.join("objects"));
        Ok(Ready {
            work: Arc::new(folder::Folder::new_in(&self.path, WORK)?),
            cache: Cache::load(&self.path.join("files")),
            stored,
            size,
        })
    }

    /// Stores what was copied, apart from what the commit has as it is.
    async fn store(
        &self,
        tracked: &Files,
        ready: &mut Ready,
        paths: Vec<Vec<u8>>,
        copied: Vec<Copied>,
        files: &mut BTreeMap<Vec<u8>, Known>,
        left_out: &mut Vec<LeftOut>,
    ) -> Result<()> {
        let (mut committed, mut others) = (Vec::new(), Vec::new());
        for (number, (path, copied)) in paths.into_iter().zip(copied).enumerate() {
            match copied {
                Copied::Nothing => {}
                Copied::Left(stamp) => left_out.push(LeftOut::new(&path, stamp)),
                Copied::Is { mode, size, stamp } => {
                    let known = Known {
                        mode: mode.to_owned(),
                        hash: String::new(),
                        stamp,
                    };
                    let one = (number, path, size, known);
                    if tracked.contains_key(&one.1) {
                        committed.push(one);
                    } else {
                        others.push(one);
                    }
                }
            }
        }
        let work = ready.work.path();
        let numbers: Vec<_> = committed.iter().map(|one| one.0).collect();
        let hashes = self.hashes(work, &numbers, false).await?;
        for (one, hash) in committed.into_iter().zip(hashes) {
            if tracked[&one.1].1 == hash || ready.stored.contains(&hash) {
                let known = Known { hash, ..one.3 };
                files.insert(one.1, known);
            } else {
                others.push(one);
            }
        }
        ready.size += others.iter().map(|one| one.2).sum::<u64>();
        check_size(ready.size)?;
        let numbers: Vec<_> = others.iter().map(|one| one.0).collect();
        let hashes = self.hashes(work, &numbers, true).await?;
        for ((_, path, _, known), hash) in others.into_iter().zip(hashes) {
            ready.stored.insert(hash.clone());
            files.insert(path, Known { hash, ..known });
        }
        Ok(())
    }

    /// The files that aren't ignored, and what is in the folder that Flab doesn't look into. What
    /// Git ignored when the first tree was taken stays out, whatever the rules say since.
    async fn listed(
        &self,
        folder: &Folder,
        tracked: &Files,
    ) -> Result<(BTreeSet<Vec<u8>>, Vec<LeftOut>)> {
        let mut status = self.git(None);
        status.current_dir(&folder.top);
        let excludes = self.path.join("excludes");
        if excludes.exists() {
            let mut setting = OsString::from("core.excludesFile=");
            setting.push(&excludes);
            status.arg("-c").arg(setting);
        }
        status.args(["--no-optional-locks", "status", "--porcelain", "-z"]);
        status.args([
            "--untracked-files=all",
            "--no-renames",
            "--ignored=matching",
            "--ignore-submodules=dirty",
        ]);
        // There is no index, so every file counts as new.
        status.env("GIT_WORK_TREE", &folder.top);
        let listed = start::printed(status).await?;
        let entries = listed.split(|byte| *byte == 0);
        let of = |sign: &'static [u8]| {
            entries
                .clone()
                .filter_map(move |entry| entry.strip_prefix(sign))
        };
        let path = self.path.join("ignored");
        let ignored = match fs::read(&path) {
            Ok(ignored) => ignored,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let ignored = list_of(of(b"!! "));
                write_whole(&path, &ignored)?;
                ignored
            }
            Err(error) => return Err(at(&path)(error)),
        };
        let ignored: HashSet<&[u8]> = ignored.split(|byte| *byte == 0).collect();
        // It, or a folder that it is in.
        let stays_out = |path: &[u8]| {
            let mut slashes = path.iter().enumerate().filter(|(_, byte)| **byte == b'/');
            ignored.contains(path) || slashes.any(|(end, _)| ignored.contains(&path[..=end]))
        };
        let own = self.own_part(&folder.top);
        let (mut files, mut left_out) = (BTreeSet::new(), Vec::new());
        let mut has_own = false;
        for path in of(b"?? ").filter(|path| !stays_out(path)) {
            if own.as_ref().is_some_and(|own| path.starts_with(own)) {
                has_own = true;
                continue;
            }
            match path.strip_suffix(b"/") {
                // A repository is listed as its folder. One that the commit links is in the tree.
                Some(inner) if tracked.get(inner).is_some_and(|(mode, _)| mode == LINKED) => {}
                Some(_) => left_out.push(LeftOut::new(path, String::new())),
                None => {
                    files.insert(path.to_vec());
                }
            }
        }
        if let Some(own) = own.filter(|_| has_own) {
            left_out.push(LeftOut::new(&own, String::new()));
        }
        Ok((files, left_out))
    }

    /// The hashes of the files with these numbers as their bytes are, in the same order. With
    /// `keep`, they are stored too.
    async fn hashes(&self, work: &Path, numbers: &[usize], keep: bool) -> Result<Vec<String>> {
        if numbers.is_empty() {
            return Ok(Vec::new());
        }
        let mut hash = self.git(None);
        hash.current_dir(work);
        hash.args(["hash-object", "--no-filters", "--stdin-paths"]);
        if keep {
            hash.arg("-w");
        }
        let list = numbers.iter().fold(String::new(), |mut list, number| {
            writeln!(list, "{number}").expect("a string takes all");
            list
        });
        let printed = self.fed(hash, list.into_bytes()).await?;
        let printed = String::from_utf8_lossy(&printed);
        let hashes: Vec<_> = printed.lines().map(str::to_owned).collect();
        if hashes.len() != numbers.len() {
            return Err(Error::Git("it didn't hash all files".to_owned()));
        }
        Ok(hashes)
    }

    /// Which of these are files that can be read, with their sizes.
    async fn sizes(
        &self,
        borrowed: Option<&Path>,
        hashes: impl IntoIterator<Item = &str>,
    ) -> Result<HashMap<String, u64>> {
        let mut list = String::new();
        for hash in hashes {
            list.push_str(hash);
            list.push('\n');
        }
        if list.is_empty() {
            return Ok(HashMap::new());
        }
        let mut check = self.git(borrowed);
        check.args(["cat-file", "--batch-check"]);
        let printed = self.fed(check, list.into_bytes()).await?;
        let printed = String::from_utf8_lossy(&printed);
        let found = printed.lines().filter_map(|line| {
            let (hash, about) = line.split_once(' ')?;
            let size = about.strip_prefix("blob ")?.parse().ok()?;
            Some((hash.to_owned(), size))
        });
        Ok(found.collect())
    }

    /// Copies these objects from the borrowed ones, as far as they are there and there is room. One
    /// that is missing or broken keeps no other from being copied, and is named when a change
    /// needs it. `false` if there was no time for all.
    async fn copy_in(
        &self,
        borrowed: Option<&Path>,
        hashes: BTreeSet<String>,
        ready: &Ready,
        pace: &Pace,
    ) -> Result<bool> {
        let Some(borrowed) = borrowed else {
            return Ok(true);
        };
        let missing = hashes.iter().filter(|hash| !ready.stored.contains(*hash));
        let found = self
            .sizes(Some(borrowed), missing.map(String::as_str))
            .await?;
        let mut all = ready.size;
        let found: Vec<_> = found
            .into_iter()
            .filter(|(_, size)| {
                let fits = *size <= LARGEST && all + size <= MOST;
                all += if fits { *size } else { 0 };
                fits
            })
            .collect();
        let mut rest = found.as_slice();
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let (some, later) = rest.split_at(fit(rest.iter().map(|(_, size)| *size)));
            parts.push(some);
            rest = later;
        }
        while let Some(some) = parts.pop() {
            if pace.is_over() {
                return Ok(false);
            }
            if self.move_in(&[borrowed], some).await.is_err() && some.len() > 1 {
                let (one, other) = some.split_at(some.len() / 2);
                parts.extend([one, other]);
            }
        }
        Ok(true)
    }

    async fn move_in(&self, borrowed: &[&Path], some: &[(String, u64)]) -> Result<()> {
        let list: String = some.iter().map(|(hash, _)| format!("{hash}\n")).collect();
        let mut pack = self.git(None);
        lends(&mut pack, borrowed);
        pack.args(["pack-objects", "--quiet", "--stdout"]);
        let pack = self.fed(pack, list.into_bytes()).await?;
        let mut unpack = self.git(None);
        unpack.args(["unpack-objects", "-q"]);
        self.fed(unpack, pack).await?;
        Ok(())
    }

    /// The index is new and in a folder of this use alone, so nothing that was left behind stands
    /// in the way.
    async fn write_tree(&self, work: &Path, files: &BTreeMap<Vec<u8>, Known>) -> Result<String> {
        let mut lines = Vec::new();
        for (path, known) in files {
            let about = format!("{} {}\t", known.mode, known.hash);
            lines.extend_from_slice(about.as_bytes());
            lines.extend_from_slice(path);
            lines.push(0);
        }
        let index = work.join("index");
        let mut update = self.git(None);
        update.env("GIT_INDEX_FILE", &index);
        update.args(["update-index", "--replace", "-z", "--index-info"]);
        self.fed(update, lines).await?;
        let mut write = self.git(None);
        write.env("GIT_INDEX_FILE", &index);
        // What didn't change stays where it is.
        write.args(["write-tree", "--missing-ok"]);
        Ok(start::output(write).await?.trim().to_owned())
    }
}

/// Lets a command read the objects in these folders too.
fn lends(command: &mut Command, from: &[&Path]) {
    let mut all = Vec::new();
    for path in from {
        if !all.is_empty() {
            all.push(b':');
        }
        let path = path.as_os_str().as_bytes();
        // Otherwise a colon in the name would end it.
        if path.contains(&b':') || path.starts_with(b"\"") {
            all.extend(quoted(path));
        } else {
            all.extend_from_slice(path);
        }
    }
    command.env("GIT_ALTERNATE_OBJECT_DIRECTORIES", OsString::from_vec(all));
}

/// Which other folders of objects a repository reads. `-` if there is no such list.
fn lenders(objects: &Path) -> Vec<u8> {
    let path = objects.join("info/alternates");
    folder::plain_behind_a_link(&path, MOST_RULES).unwrap_or_else(|| b"-".to_vec())
}

/// The repository that a commit links, if the one in this folder is surely it: with its files there,
/// and its Git folder inside this folder or this repository.
fn linked(top: &Path, path: &[u8], common: Option<&Path>) -> Option<View> {
    let inner = fs::canonicalize(top.join(OsStr::from_bytes(path))).ok()?;
    let place = Place::at(&inner).ok()??;
    let is_ours = |place: &Path| {
        place.starts_with(top) || common.is_some_and(|common| place.starts_with(common))
    };
    let is_it = place.top() == Some(&inner)
        && [&inner, place.git_dir(), place.common_dir()]
            .into_iter()
            .all(is_ours);
    is_it.then(|| View::open(place).ok()).flatten()
}

fn check_left_out(left_out: &[LeftOut]) -> Result<()> {
    if left_out.len() <= MOST_LEFT_OUT {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "more than {MOST_LEFT_OUT} files are too large or can't be read"
    )))
}

/// What could be new in the trees counts as large as it is in the folder.
fn check_size(size: u64) -> Result<()> {
    if size <= MOST {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "the trees of this conversation would take more than {} GB. Is a folder of built files \
         missing from .gitignore?",
        MOST / 1_000_000_000
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_only_gets_shorter() {
        let pace = Pace::new(Duration::from_secs(60));
        let until = pace.until();
        pace.shorten(Duration::from_secs(90));
        assert_eq!(pace.until(), until);
        drop(Ends(pace.clone()));
        assert!(pace.is_over());
    }

    #[test]
    fn the_home_folder_is_known_however_it_is_written() {
        let all = tempfile::tempdir().unwrap();
        let path = |name: &str| all.path().join(name);
        fs::create_dir_all(path("people/home/project")).unwrap();
        fs::create_dir(path("beside")).unwrap();
        std::os::unix::fs::symlink(path("people/home"), path("link")).unwrap();
        std::os::unix::fs::symlink(path("people"), path("all")).unwrap();
        let homes = [
            "people/home",
            "people/home/",
            "people/home/project/..",
            "beside/../people/home",
            "link",
            "all/home",
        ];
        for home in homes.map(path) {
            for folder in ["people/home", "people", "link", "all/home", "all", ""] {
                assert!(covers_home(&path(folder), &home), "{folder} {home:?}");
            }
            for folder in ["people/home/project", "beside", "link/project"] {
                assert!(!covers_home(&path(folder), &home), "{folder} {home:?}");
            }
        }
    }

    #[test]
    fn a_name_that_isnt_text_stays_exact() {
        for name in [&b"a b"[..], b"odd\xffname", "ü".as_bytes()] {
            let one = LeftOut::new(name, String::new());
            assert_eq!(one.name(), name);
            assert_eq!(one.bytes.is_some(), str::from_utf8(name).is_err());
        }
    }

    #[test]
    fn a_part_has_as_much_as_fits_and_at_least_one() {
        assert_eq!(fit([1; 2_000].into_iter()), AT_ONCE);
        assert_eq!(fit([MUCH_AT_ONCE, 1].into_iter()), 1);
        assert_eq!(fit([MUCH_AT_ONCE + 1].into_iter()), 1);
    }

    /// A store, and another one whose objects it borrows.
    fn two(all: &Path) -> (Store, Store) {
        let [one, other] = ["one", "other"].map(|name| {
            let dir = all.join(name);
            fs::create_dir(&dir).unwrap();
            let store = Store::new(&dir);
            store.prepare(false).unwrap();
            store
        });
        (one, other)
    }

    #[tokio::test]
    async fn old_contents_are_copied_as_far_as_there_is_room() {
        let all = tempfile::tempdir().unwrap();
        let (store, other) = two(all.path());
        let work = Arc::new(folder::Folder::new_in(&store.path, WORK).unwrap());
        for (name, text) in [("0", "one\n"), ("1", "much longer than that\n")] {
            fs::write(work.path().join(name), text).unwrap();
        }
        let hashes = other.hashes(work.path(), &[0, 1], true).await.unwrap();
        let ready = Ready {
            work,
            cache: Cache::default(),
            stored: HashSet::new(),
            size: MOST - 10,
        };
        let objects = other.path.join("objects");
        let pace = Pace::new(Duration::from_secs(60));
        let wanted = hashes.iter().cloned().collect();
        let copied = store.copy_in(Some(&objects), wanted, &ready, &pace).await;
        assert!(copied.unwrap());
        let (stored, _) = inventory(&store.path.join("objects"));
        assert_eq!(stored, HashSet::from([hashes[0].clone()]));
    }

    #[test]
    fn a_repository_that_leads_elsewhere_isnt_used() {
        for (name, text) in [
            ("commondir", "../other"),
            ("objects/info/alternates", "/"),
            ("config", "[include]\npath = other\n"),
        ] {
            let all = tempfile::tempdir().unwrap();
            let (store, _) = two(all.path());
            store.check().unwrap();
            let path = store.path.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            store.check().unwrap_err();
        }
    }

    /// What the files have, and what they take on the disk, in kB.
    fn space(path: &Path) -> [u64; 2] {
        let run = |program: &str, args: &[&str]| {
            let mut command = std::process::Command::new(program);
            String::from_utf8(command.args(args).arg(path).output().unwrap().stdout).unwrap()
        };
        // Some file systems know it only then.
        run("sync", &["-f"]);
        [&["-sk", "--apparent-size"][..], &["-sk"]].map(|args| {
            let printed = run("du", args);
            printed.split('\t').next().unwrap().parse().unwrap()
        })
    }

    /// Measures what a tree costs. See `docs/experiments/0161-what-a-tree-after-each-turn-costs.md`.
    #[tokio::test]
    #[ignore = "it measures, and takes a while"]
    async fn what_a_tree_costs() {
        let folders = std::env::var("FOLDERS").map_or(2, |folders| folders.parse().unwrap());
        let all = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(all.path()).unwrap();
        let top = root.join("project");
        let write = |number: usize, text: &str| {
            let path = top.join(format!("d{}/f{}", number / 100, number % 100));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let line = |line| format!("{text} {number} {}\n", (number + line) * 7_919 % 99_991);
            fs::write(path, (0..200).map(line).collect::<String>()).unwrap();
        };
        (0..folders * 100).for_each(|number| write(number, "line"));
        for args in [
            &["init", "--quiet"][..],
            &["add", "."],
            &["commit", "--quiet", "--message=All"],
        ] {
            let mut git = std::process::Command::new("git");
            git.env("HOME", &root)
                .envs(["AUTHOR", "COMMITTER"].map(|who| (format!("GIT_{who}_NAME"), "Test")))
                .envs(["AUTHOR", "COMMITTER"].map(|who| (format!("GIT_{who}_EMAIL"), "")))
                .current_dir(&top)
                .args(args);
            assert!(git.status().unwrap().success());
        }

        let pace = || Pace::new(Duration::from_secs(600));
        println!("{} files", folders * 100);
        for is_copy in [false, true] {
            // As the commit has them.
            (0..200).for_each(|number| write(number, "line"));
            let dir = root.join(format!("conversation-{is_copy}"));
            fs::create_dir(&dir).unwrap();
            let store = Store::new(&dir);
            for (what, changed) in [
                ("the first tree", 0..0),
                ("nothing changed", 0..0),
                ("1 file changed", 0..1),
                ("100 files changed", 100..200),
            ] {
                for number in changed {
                    write(number, &format!("new {is_copy}"));
                }
                // A file that was just written is read twice.
                tokio::time::sleep(Duration::from_secs(1)).await;
                let since = Instant::now();
                let folder = checkout(&top, Some(&top), Some(&top.join(".git")))
                    .await
                    .unwrap();
                let folder = Folder { is_copy, ..folder };
                if is_copy && !store.exists() {
                    store.begin(&folder, &[], &pace()).await.unwrap();
                } else {
                    store.take(&folder, &pace()).await.unwrap();
                }
                let (took, [size, disk]) = (since.elapsed().as_millis(), space(&store.path));
                println!("private copy: {is_copy}, {what}: {took} ms, {size} kB, {disk} on disk");
            }
        }
    }
}
