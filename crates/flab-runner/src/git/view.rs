//! The repository of somebody else's folder, as Flab's Git sees it. See
//! `docs/decisions/0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing`.
//!
//! Flab's Git goes by the person's settings and not by those of a folder: Flab finds the repository
//! itself ([`Place`]), reads its settings as a file, and gives Git a folder with settings of its own
//! ([`View`]), which has the harmless ones. Everything else there is a link into the repository, so
//! what Git writes gets there, with Git's own locks. The person's own settings count as everywhere.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, symlink};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::Once;

use super::folder::{self, Folder};
use super::start;
use crate::{Error, Result, at, process};

/// How the name of a folder for a view begins.
const PREFIX: &str = "view-";
/// Settings larger than this aren't written by hand, and not by a program either.
const MOST_SETTINGS: u64 = 10_000_000;
/// As long as a line with a path can be.
const MOST_LINE: u64 = 10_000;

/// The settings of a folder that count for Flab's Git. None names a program.
/// One that isn't here has no effect, so a new one of Git doesn't either.
const KEPT: [&str; 26] = [
    // How the files are written, and which count as changed.
    "core.autocrlf",
    "core.eol",
    "core.safecrlf",
    "core.ignorecase",
    "core.filemode",
    "core.symlinks",
    "core.precomposeunicode",
    "core.trustctime",
    "core.checkstat",
    "core.sparsecheckout",
    "core.sparsecheckoutcone",
    "index.sparse",
    // Who may read what Git writes, and whether it keeps a log.
    "core.sharedrepository",
    "core.logallrefupdates",
    // Who commits.
    "user.name",
    "user.email",
    "user.useconfigonly",
    "author.name",
    "author.email",
    "committer.name",
    "committer.email",
    "i18n.commitencoding",
    // These are files that Git only reads. Checked and written by `file_named`.
    "core.excludesfile",
    "core.attributesfile",
    // The format of the repository, checked by `format`.
    "extensions.objectformat",
    "extensions.refstorage",
];
/// The same for settings that have a name in the middle. They are only words for `git remote`: what
/// Flab does with an address, it checks.
const KEPT_NAMED: [(&str, &str); 2] = [("remote.", ".url"), ("url.", ".insteadof")];

/// What else a repository may say of its format. None of it changes what Flab does.
const HARMLESS_FORMATS: [&str; 7] = [
    "extensions.noop",
    "extensions.noop-v1",
    "extensions.partialclone",
    "extensions.preciousobjects",
    "extensions.relativeworktrees",
    "extensions.submodulepathconfig",
    "extensions.worktreeconfig",
];

/// What the settings of a repository say. Only words: nothing of it counts by being here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings(Vec<(String, String)>);

impl Settings {
    /// `linked` is the Git folder of a linked worktree, if it is one.
    fn read(common: &Path, git_dir: &Path, is_linked: bool) -> Result<Self> {
        let mut all = Self::of_file(&common.join("config"))?;
        let has_more = all.is_on("extensions.worktreeconfig");
        if is_linked {
            // These two are only about the main one.
            all.0
                .retain(|(name, _)| name != "core.worktree" && name != "core.bare");
        }
        if has_more {
            all.0
                .extend(Self::of_file(&git_dir.join("config.worktree"))?.0);
        }
        Ok(all)
    }

    /// Git splits the text, but doesn't follow it anywhere.
    fn of_file(path: &Path) -> Result<Self> {
        if fs::symlink_metadata(path).is_err() {
            return Ok(Self::default());
        }
        let text = folder::plain_behind_a_link(path, MOST_SETTINGS)
            .ok_or_else(|| refused(path, "isn't a file with settings that Flab can read"))?;
        let mut list = nowhere();
        list.args(["config", "--file", "-", "--list", "-z", "--no-includes"]);
        let listed = start::ask(list, Some(&text))?.good();
        let listed = listed.map_err(|error| match error {
            Error::Git(why) => refused(path, &format!("has settings that Git can't read: {why}")),
            error => error,
        })?;
        Ok(Self::parse(&listed))
    }

    /// The answer of `git config --list -z`.
    pub(super) fn parse(listed: &[u8]) -> Self {
        let listed = String::from_utf8_lossy(listed);
        let entries = listed.split_terminator('\0').map(|entry| {
            // One without a value means yes.
            let (name, value) = entry.split_once('\n').unwrap_or((entry, "true"));
            (name.to_owned(), value.to_owned())
        });
        Self(entries.collect())
    }

    /// Names are in lower case, apart from the part in the middle.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }

    pub fn get(&self, wanted: &str) -> Option<&str> {
        let mut found = self.iter().filter(|(name, _)| *name == wanted);
        found.next_back().map(|(_, value)| value)
    }

    pub fn is_on(&self, wanted: &str) -> bool {
        self.get(wanted).is_some_and(|value| {
            let value = value.to_ascii_lowercase();
            matches!(value.as_str(), "true" | "yes" | "on")
                || value.parse::<i64>().is_ok_and(|number| number != 0)
        })
    }

    /// Whether they name other files with settings. These don't count.
    pub(super) fn has_more_elsewhere(&self) -> bool {
        let mut names = self.iter().map(|(name, _)| name);
        names.any(|name| name.starts_with("include.") || name.starts_with("includeif."))
    }

    /// Whether objects are missing here on purpose, to be fetched when they are needed.
    pub(super) fn is_partial(&self) -> bool {
        self.iter().any(|(name, _)| {
            let of_remote = name.starts_with("remote.")
                && (name.ends_with(".promisor") || name.ends_with(".partialclonefilter"));
            of_remote || name == "extensions.partialclone"
        })
    }

    /// Refuses a format that Git would refuse too, or that this Flab doesn't know.
    fn check_format(&self, place: &Path) -> Result<()> {
        let unknown = |what: &str| {
            Err(refused(
                place,
                &format!("is a repository with {what}, which Flab doesn't know"),
            ))
        };
        let version = self.get("core.repositoryformatversion").unwrap_or("0");
        let is_new = match version.trim() {
            "0" => false,
            "1" => true,
            other => return unknown(&format!("the format {other:?}")),
        };
        for (name, value) in self
            .iter()
            .filter(|(name, _)| name.starts_with("extensions."))
        {
            let is_known = match name {
                "extensions.objectformat" => is_new && matches!(value, "sha1" | "sha256"),
                "extensions.refstorage" => is_new && matches!(value, "files" | "reftable"),
                _ => !is_new || HARMLESS_FORMATS.contains(&name),
            };
            if !is_known {
                return unknown(&format!("{name} = {value:?}"));
            }
        }
        Ok(())
    }

    /// The text of the settings that Git gets.
    fn kept(&self, top: Option<&Path>) -> String {
        let mut text = String::new();
        let is_new = self.get("core.repositoryformatversion").map(str::trim) == Some("1");
        for (name, value) in [
            (
                "core.repositoryformatversion",
                if is_new { "1" } else { "0" },
            ),
            ("core.bare", if top.is_none() { "true" } else { "false" }),
            ("core.hookspath", "/dev/null"),
            ("core.fsmonitor", "false"),
        ] {
            add(&mut text, name, value);
        }
        for (name, value) in self.iter() {
            let is_named = KEPT_NAMED
                .iter()
                .any(|(start, end)| name.starts_with(start) && name.ends_with(end));
            if matches!(name, "core.excludesfile" | "core.attributesfile") {
                add(&mut text, name, &file_named(value, top));
            } else if name.starts_with("extensions.") && !is_new {
                // Git doesn't look at them either.
            } else if is_named || KEPT.contains(&name) {
                add(&mut text, name, value);
            }
        }
        text
    }
}

/// Adds a setting to the text of a file, so that it can't mean anything else.
fn add(text: &mut String, name: &str, value: &str) {
    let Some((section, rest)) = name.split_once('.') else {
        return;
    };
    let (middle, key) = match rest.rsplit_once('.') {
        Some((middle, key)) => (Some(middle), key),
        None => (None, rest),
    };
    let is_plain = |text: &str| !text.contains(|c: char| c.is_control() && c != '\n' && c != '\t');
    if !is_plain(value) || middle.is_some_and(|middle| middle.contains(char::is_control)) {
        return;
    }
    let quoted = |text: &str| text.replace('\\', r"\\").replace('"', "\\\"");
    let value = quoted(value).replace('\n', "\\n").replace('\t', "\\t");
    let middle = middle.map_or(String::new(), |middle| format!(" \"{}\"", quoted(middle)));
    writeln!(text, "[{section}{middle}]\n\t{key} = \"{value}\"").expect("a string takes all");
}

/// The file that a setting names, as Git would find it. Something else than a file would keep Git
/// waiting, so then there is none.
pub(super) fn file_named(value: &str, top: Option<&Path>) -> String {
    let value = value.strip_prefix(":(optional)").unwrap_or(value);
    let path = match value.strip_prefix("~/") {
        Some(rest) => std::env::home_dir().map(|home| home.join(rest)),
        None => Some(top.unwrap_or(Path::new("/")).join(value)),
    };
    let path = path.filter(|path| fs::metadata(path).is_ok_and(|about| about.is_file()));
    let path = path.and_then(|path| path.into_os_string().into_string().ok());
    path.unwrap_or_else(|| "/dev/null".to_owned())
}

/// Git without any repository.
fn nowhere() -> Command {
    start::outside(Path::new("/"))
}

fn refused(path: &Path, why: &str) -> Error {
    Error::Invalid(format!("{} {why}", path.display()))
}

/// Something that would make it another repository or another folder if it changed.
type Mark = (PathBuf, Option<(u64, u64)>, Option<Vec<u8>>);

/// Where a repository is, found without asking its settings where to go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The folder at the top of its files. None if it has no files.
    top: Option<PathBuf>,
    /// What belongs to this checkout alone, such as its index.
    git_dir: PathBuf,
    /// What all checkouts of the repository have in common, such as the branches.
    common: PathBuf,
    settings: Settings,
    marks: Vec<Mark>,
}

impl Place {
    /// The repository that a folder belongs to: the one at the folder, or else the next one further
    /// up. None if there is none at all. Reads files, so it blocks.
    ///
    /// It fails if there is one that can't be used, and says why. Git would go on further up then,
    /// and take another repository. Nobody can see whether a folder without a `.git` had one before,
    /// so work that began in a repository looks for its commits there before it writes.
    pub fn of(folder: &Path) -> Result<Option<Self>> {
        if fs::metadata(folder).is_err_and(|error| is_missing(&error)) {
            return Err(refused(folder, "does not exist"));
        }
        let real = fs::canonicalize(folder).map_err(at(folder))?;
        let device = fs::metadata(&real).map_err(at(folder))?.dev();
        let across = std::env::var_os("GIT_DISCOVERY_ACROSS_FILESYSTEM");
        let across = across.is_some_and(|value| !value.is_empty() && value != "0");
        let ceilings = std::env::var_os("GIT_CEILING_DIRECTORIES").unwrap_or_default();
        let ceilings: Vec<_> = std::env::split_paths(&ceilings)
            .filter(|ceiling| ceiling.is_absolute())
            .map(|ceiling| fs::canonicalize(&ceiling).unwrap_or(ceiling))
            .collect();
        for dir in real.ancestors() {
            if dir != real {
                let is_other = || fs::metadata(dir).is_ok_and(|about| about.dev() != device);
                if ceilings.iter().any(|ceiling| ceiling == dir) || (!across && is_other()) {
                    return Ok(None);
                }
            }
            if let Some(place) = Self::at(dir)? {
                return Ok(Some(place));
            }
        }
        Ok(None)
    }

    /// The repository exactly at this folder, which is a real path.
    pub fn at(dir: &Path) -> Result<Option<Self>> {
        let entry = dir.join(".git");
        let about = match fs::symlink_metadata(&entry) {
            Ok(about) => about,
            Err(error) if is_missing(&error) => return Self::without_files(dir),
            Err(error) => return Err(at(&entry)(error)),
        };
        let broken = |why: &str| {
            refused(
                dir,
                &format!(
                    "has a `.git` that {why}. Flab doesn't use another repository in its place, so \
                     repair it, or remove it if it isn't needed"
                ),
            )
        };
        let real = fs::canonicalize(&entry).map_err(|_| broken("leads nowhere"))?;
        let kind = fs::metadata(&real).map_err(at(&entry))?;
        let git_dir = if kind.is_dir() {
            real
        } else if about.is_symlink() {
            // Each checkout has such a file of its own.
            return Err(belongs(dir, real.parent().unwrap_or(&real)));
        } else {
            let text = folder::plain(&entry, MOST_LINE);
            let text = text.ok_or_else(|| broken("is neither a folder nor a short file"))?;
            let path = text.strip_prefix(b"gitdir: ");
            let path = path.ok_or_else(|| broken("doesn't say where the repository is"))?;
            let path = dir.join(OsStr::from_bytes(path.trim_ascii_end()));
            fs::canonicalize(path).map_err(|_| broken("leads to a folder that isn't there"))?
        };
        let has_moved = git_dir != entry;
        let Some(place) = Self::with(Some(dir), git_dir)? else {
            return Err(broken("isn't a Git repository"));
        };
        if has_moved {
            place.is_for(dir, &entry)?;
        }
        place.check(&entry)?;
        Ok(Some(place))
    }

    /// A folder that is a repository itself, such as a bare one.
    fn without_files(dir: &Path) -> Result<Option<Self>> {
        let Some(place) = Self::with(None, dir.to_owned())? else {
            return Ok(None);
        };
        place.check(dir)?;
        Ok(Some(place))
    }

    /// None if `git_dir` isn't the folder of a repository, by the same signs that Git goes by.
    fn with(top: Option<&Path>, git_dir: PathBuf) -> Result<Option<Self>> {
        let head = folder::plain_behind_a_link(&git_dir.join("HEAD"), MOST_LINE);
        let Some(head) = head else {
            return Ok(None);
        };
        let head = head.trim_ascii();
        let is_ref = head
            .strip_prefix(b"ref:")
            .is_some_and(|name| name.trim_ascii_start().starts_with(b"refs/"));
        if !is_ref && !(head.len() >= 40 && head.iter().all(u8::is_ascii_hexdigit)) {
            return Ok(None);
        }
        let named = git_dir.join("commondir");
        let is_linked = fs::symlink_metadata(&named).is_ok();
        let common = if is_linked {
            let path = folder::plain(&named, MOST_LINE);
            let path = path.map(|path| git_dir.join(OsStr::from_bytes(path.trim_ascii_end())));
            let real = path.and_then(|path| fs::canonicalize(path).ok());
            // Git puts it nowhere else.
            let real = real.filter(|real| git_dir.parent() == Some(&real.join("worktrees")));
            real.ok_or_else(|| refused(&named, "doesn't lead to the repository around it"))?
        } else {
            git_dir.clone()
        };
        if !common.join("objects").is_dir() || !common.join("refs").is_dir() {
            return Ok(None);
        }
        let settings = Settings::read(&common, &git_dir, is_linked)?;
        settings.check_format(&common)?;
        let top = top.filter(|_| !settings.is_on("core.bare"));
        let mut place = Self {
            top: top.map(Path::to_owned),
            git_dir,
            common,
            settings,
            marks: Vec::new(),
        };
        place.marks = place.look();
        if let (Some(top), Some(named)) = (top, place.settings.get("core.worktree")) {
            let real = fs::canonicalize(place.git_dir.join(named));
            if !real.is_ok_and(|real| real == top) {
                return Err(refused(
                    top,
                    &format!(
                        "has a repository whose settings name {named:?} as the folder of its files \
                         (`core.worktree`). Flab only works with files at the place of their \
                         repository"
                    ),
                ));
            }
        }
        Ok(Some(place))
    }

    /// Whether the Git folder, which is somewhere else, is there for the files in `dir`.
    fn is_for(&self, dir: &Path, entry: &Path) -> Result<()> {
        if self.git_dir != self.common {
            let named = self.git_dir.join("gitdir");
            let path = folder::plain(&named, MOST_LINE).unwrap_or_default();
            let path = self.git_dir.join(OsStr::from_bytes(path.trim_ascii_end()));
            // If nothing is there, somebody only moved the worktree.
            return match fs::canonicalize(&path) {
                Ok(real) if real != entry => Err(belongs(dir, path.parent().unwrap_or(&path))),
                _ => Ok(()),
            };
        }
        // One that was only put elsewhere has another name. A submodule says whose it is.
        let is_beside_others = self.git_dir.file_name() == Some(OsStr::new(".git"));
        if is_beside_others && self.settings.get("core.worktree").is_none() {
            let other = self.git_dir.parent().unwrap_or(&self.git_dir);
            return Err(belongs(dir, other));
        }
        Ok(())
    }

    /// What Git checks too before it uses a repository, and that nothing in it would keep Git
    /// waiting.
    fn check(&self, entry: &Path) -> Result<()> {
        let of_all = [
            "config",
            "packed-refs",
            "shallow",
            "info/attributes",
            "info/exclude",
        ];
        let of_this = ["HEAD", "index", "info/sparse-checkout"];
        let of_all = of_all.map(|name| self.common.join(name));
        let of_this = of_this.map(|name| self.git_dir.join(name));
        let objects = folder::read_in(&self.common.join("objects"));
        folder::check_files(of_all.into_iter().chain(of_this).chain(objects))?;

        let me = rustix::process::geteuid().as_raw();
        let mut mine = vec![me];
        if me == 0 {
            // Whoever asked for the rights of the administrator.
            let by = std::env::var("SUDO_UID");
            mine.extend(by.ok().and_then(|id| id.parse::<u32>().ok()));
        }
        let asked = [self.folder(), &self.git_dir, entry];
        let is_mine = asked
            .iter()
            .all(|path| fs::symlink_metadata(path).is_ok_and(|about| mine.contains(&about.uid())));
        // Git's own way of trying this without another user.
        let is_test = std::env::var_os("GIT_TEST_ASSUME_DIFFERENT_OWNER");
        let is_test = is_test.is_some_and(|value| value == "1" || value == "true");
        if (is_mine && !is_test) || self.is_allowed()? {
            return Ok(());
        }
        let folder = self.folder().display();
        Err(Error::Invalid(format!(
            "{folder} belongs to somebody else. If you trust it, say so with `git config --global \
             --add safe.directory {folder}`"
        )))
    }

    /// Whether the person said that this folder of somebody else is good.
    fn is_allowed(&self) -> Result<bool> {
        let mut list = nowhere();
        list.args(["config", "-z", "--type=path", "--get-all", "safe.directory"]);
        // It fails if there is none.
        let listed = start::ask(list, None)?.good().unwrap_or_default();
        let mut is_allowed = false;
        for value in listed.split_inclusive(|byte| *byte == 0) {
            let value = value.strip_suffix(b"\0").unwrap_or(value);
            let real = |path: &[u8]| {
                let path = Path::new(OsStr::from_bytes(path));
                fs::canonicalize(path).unwrap_or(path.to_owned())
            };
            is_allowed = match value {
                // It takes back what was said before.
                b"" => false,
                b"*" => true,
                _ if is_allowed => true,
                _ => match value.strip_suffix(b"/*") {
                    Some(above) => self.folder().starts_with(real(above)),
                    None => real(value) == self.folder(),
                },
            };
        }
        Ok(is_allowed)
    }

    /// The folder at the top of its files. None if it has no files.
    pub fn top(&self) -> Option<&Path> {
        self.top.as_deref()
    }

    /// The top of its files, or the Git folder of a repository without files.
    pub fn folder(&self) -> &Path {
        self.top.as_deref().unwrap_or(&self.git_dir)
    }

    /// Where Git keeps what belongs to this checkout alone, such as its index.
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    /// Where Git keeps what all checkouts of the repository have in common, such as the branches.
    pub fn common_dir(&self) -> &Path {
        &self.common
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    fn look(&self) -> Vec<Mark> {
        let mark = |path: PathBuf| {
            let about = fs::symlink_metadata(&path).ok();
            let is_file = about.as_ref().is_some_and(fs::Metadata::is_file);
            let text = is_file.then(|| folder::plain(&path, MOST_LINE)).flatten();
            let id = about.map(|about| (about.dev(), about.ino()));
            (path, id, text)
        };
        let mut paths = Vec::new();
        if let Some(top) = &self.top {
            paths.extend([top.clone(), top.join(".git")]);
        }
        paths.push(self.git_dir.clone());
        if self.git_dir != self.common {
            paths.extend(["commondir", "gitdir"].map(|name| self.git_dir.join(name)));
        }
        paths.push(self.common.clone());
        paths.extend(["objects", "refs"].map(|name| self.common.join(name)));
        paths.into_iter().map(mark).collect()
    }

    /// Whether the folder still belongs to this repository, and nothing leads elsewhere since. Its
    /// files, commits and settings may have changed.
    pub fn is_still_there(&self) -> bool {
        self.look() == self.marks
    }

    /// Fails if it isn't.
    pub fn still(&self) -> Result<()> {
        if self.is_still_there() {
            return Ok(());
        }
        Err(refused(
            self.folder(),
            "got another repository while Flab worked with it, so Flab stopped",
        ))
    }
}

fn is_missing(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn belongs(dir: &Path, other: &Path) -> Error {
    refused(
        dir,
        &format!(
            "has a `.git` that belongs to {}. If somebody moved or copied a worktree, `git worktree \
             repair` there puts it right",
            other.display()
        ),
    )
}

/// What Git gets instead of the repository's own settings. Its folder goes with it.
pub struct View {
    place: Place,
    folder: Folder,
    run_dir: Option<PathBuf>,
}

impl View {
    /// Blocks for a moment.
    pub fn open(place: Place) -> Result<Self> {
        static CLEAR: Once = Once::new();
        let views = folder_for_views()?;
        CLEAR.call_once(|| folder::clear(&views, PREFIX));
        let folder = Folder::new_in(&views, PREFIX)?;
        let write = |name: &str, text: &[u8]| {
            let path = folder.path().join(name);
            fs::write(&path, text).map_err(at(&path))
        };
        write("config", place.settings.kept(place.top()).as_bytes())?;
        // For who takes this for a whole repository, such as a clone.
        let head = place.git_dir.join("HEAD");
        let head = folder::plain_behind_a_link(&head, MOST_LINE).unwrap_or_default();
        write("HEAD", &head)?;
        let view = Self {
            place,
            folder,
            run_dir: None,
        };
        // Also those that aren't there yet, so that Git writes them in the right place.
        for name in [
            "objects",
            "refs",
            "packed-refs",
            "shallow",
            "info",
            "logs",
            "worktrees",
        ] {
            view.link(name)?;
        }
        if view.place.common.join("reftable").is_dir() {
            view.link("reftable")?;
        }
        // Where Git LFS keeps what it cleaned. With a link in there, it gets an empty place.
        let lfs = view.place.common.join("lfs");
        if lfs.is_dir() && folder::check_lfs(&lfs).is_ok() {
            view.link("lfs")?;
        }
        Ok(view)
    }

    /// The view of the repository that a folder belongs to.
    pub fn of(folder: &Path) -> Result<Self> {
        let none = || refused(folder, "isn't in a Git repository");
        Self::open(Place::of(folder)?.ok_or_else(none)?)
    }

    /// The same, without blocking.
    pub async fn get(folder: &Path) -> Result<Self> {
        let folder = folder.to_owned();
        apart(move || Self::of(&folder)).await
    }

    /// The same for a run, which everything that it starts belongs to. If there is none that Flab can
    /// use, that is as if Git couldn't.
    pub(super) async fn for_run(run_dir: &Path, folder: &Path) -> Result<Self> {
        let mut view = Self::get(folder).await.map_err(|error| match error {
            Error::Invalid(why) => Error::Git(why),
            error => error,
        })?;
        view.run_dir = Some(run_dir.to_owned());
        Ok(view)
    }

    fn link(&self, name: &str) -> Result<()> {
        let link = self.folder.path().join(name);
        symlink(self.place.common.join(name), &link).map_err(at(&link))
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// The folder that is a repository for who only reads it.
    pub(super) fn path(&self) -> &Path {
        self.folder.path()
    }

    /// Git at the top of the files.
    pub fn git(&self) -> Command {
        self.git_in(self.place.folder())
    }

    /// Git in a folder of the repository.
    pub fn git_in(&self, dir: &Path) -> Command {
        let mut command = start::git(dir);
        command
            .env("GIT_DIR", &self.place.git_dir)
            .env("GIT_COMMON_DIR", self.folder.path())
            // It would change which commits come before another. There is none with this name.
            .env("GIT_GRAFT_FILE", self.folder.path().join("no-grafts"));
        if let Some(top) = &self.place.top {
            command.env("GIT_WORK_TREE", top);
        }
        if let Some(run_dir) = &self.run_dir {
            command.env(process::RUN_DIR, run_dir);
        }
        command
    }

    /// The commit that the checkout is on. None if it has none yet.
    pub async fn commit(&self) -> Result<Option<String>> {
        let mut parse = self.git();
        parse.args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
        match start::output(parse).await {
            Ok(commit) => Ok(Some(commit.trim().to_owned())),
            // It says nothing if there is none.
            Err(Error::Git(said)) if said.is_empty() => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Makes sure that what Git writes for a new commit on `name` stays in the repository. `name` is
    /// `HEAD`, or a branch with `refs/heads/` in front. Before each use that writes, and
    /// [`Place::still`] after it.
    pub fn check_for_writing(&self, name: &str) -> Result<()> {
        self.place.still()?;
        folder::check_objects(&self.place.common.join("objects"))?;
        for dir in [&self.place.common, &self.place.git_dir] {
            for name in ["HEAD", "index", "packed-refs", "logs/HEAD"] {
                check_parts(dir, Path::new(name))?;
            }
            // The branches and their log, if Git keeps them in tables.
            let tables = dir.join("reftable");
            folder::check_written(&tables)?;
            for table in fs::read_dir(&tables).into_iter().flatten() {
                folder::check_written(&table.map_err(at(&tables))?.path())?;
            }
        }
        self.check_ref(name)?;
        // Git can't make a folder at the end of a link.
        if self.place.top.is_some() {
            make(&self.place.common.join("logs"))?;
        }
        Ok(())
    }

    /// Checks each part of the way to a branch and to its log. `HEAD` names one, and a branch can name
    /// another one.
    fn check_ref(&self, name: &str) -> Result<()> {
        let mut name = PathBuf::from(name);
        for _ in 0..=5 {
            let is_head = name == Path::new("HEAD");
            let parts = || name.components();
            let is_inside = parts().all(|part| matches!(part, Component::Normal(_)));
            if !is_head && !(is_inside && name.starts_with("refs/heads")) {
                let why = format!("names the branch {}, which Flab can't use", name.display());
                return Err(refused(self.place.folder(), &why));
            }
            let (common, own) = (&self.place.common, &self.place.git_dir);
            for dir in [common, own] {
                check_parts(dir, &name)?;
                check_parts(dir, &Path::new("logs").join(&name))?;
            }
            let text = if is_head { own } else { common }.join(&name);
            let text = folder::plain(&text, MOST_LINE).unwrap_or_default();
            let Some(next) = text.strip_prefix(b"ref:") else {
                return Ok(());
            };
            name = PathBuf::from(OsStr::from_bytes(next.trim_ascii()));
        }
        Err(refused(
            self.place.folder(),
            "has a branch that names another one, and so on, without an end",
        ))
    }

    /// The filters that the person's own settings have. Nobody else's run.
    fn filters(&self) -> Command {
        let mut list = self.git();
        list.args(["config", "-z", "--name-only", "--get-regexp"]);
        list.arg(r"^filter\..*\.(clean|smudge|process)$");
        list
    }

    /// Asks which filter each file has, for names with a zero after each.
    fn filters_of_files(&self) -> Command {
        let mut check = self.git();
        check.args(["check-attr", "-z", "--stdin", "filter"]);
        check
    }

    /// Those of these files, from the top, that have a filter which only the settings of the folder
    /// name. It doesn't run, so nobody can say what Git would store for them.
    pub fn unfiltered(&self, names: &[String]) -> Result<BTreeSet<String>> {
        let filters = Filters::here(&self.place.settings);
        if names.is_empty() || (filters.here.is_empty() && !filters.has_more) {
            return Ok(BTreeSet::new());
        }
        // It fails if there is none.
        let own = start::ask(self.filters(), None)?.good().unwrap_or_default();
        let mut input = Vec::new();
        for name in names {
            input.extend_from_slice(name.as_bytes());
            input.push(0);
        }
        let of_files = start::ask(self.filters_of_files(), Some(&input))?.good()?;
        let own: BTreeSet<_> = own.split(|byte| *byte == 0).filter_map(filter_in).collect();
        let is_lost = |filter: &str| {
            let is_word = matches!(filter, "unspecified" | "set" | "unset" | "");
            !is_word && !own.contains(filter) && (filters.has_more || filters.here.contains(filter))
        };
        Ok(attributes_in(&of_files)
            .filter(|(_, filter)| is_lost(filter))
            .map(|(name, _)| name)
            .collect())
    }

    /// Git LFS keeps what it cleaned in a folder of the repository, which it makes when it needs it.
    /// So it has to be there before the view is used for files that it cleans.
    pub fn prepare_filters(&self, names: &[String]) -> Result<()> {
        let lfs = self.place.common.join("lfs");
        if names.is_empty() || self.folder.path().join("lfs").exists() {
            return folder::check_lfs(&lfs);
        }
        let mut input = Vec::new();
        for name in names {
            input.extend_from_slice(name.as_bytes());
            input.push(0);
        }
        let of_files = start::ask(self.filters_of_files(), Some(&input))?.good()?;
        if attributes_in(&of_files).any(|(_, filter)| filter == "lfs") {
            folder::check_lfs(&lfs)?;
            make(&lfs)?;
            self.link("lfs")?;
        }
        Ok(())
    }
}

/// Runs something that blocks in a place where that's fine. Work that hadn't begun when Flab stops
/// never begins, which is an ordinary error. A panic of the work goes on here.
pub(crate) async fn apart<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            Err(_) => Err(Error::Git("Flab is stopping, so this didn't begin".into())),
        },
    }
}

struct Filters {
    /// Those that the settings of the folder name.
    here: BTreeSet<String>,
    /// There can be others, in files that the settings name.
    has_more: bool,
}

impl Filters {
    fn here(settings: &Settings) -> Self {
        let names = settings.iter().map(|(name, _)| name.as_bytes());
        Self {
            here: names.filter_map(filter_in).collect(),
            has_more: settings.has_more_elsewhere(),
        }
    }
}

/// The name of the filter in the name of a setting such as `filter.lfs.clean`.
fn filter_in(setting: &[u8]) -> Option<String> {
    let setting = str::from_utf8(setting).ok()?;
    let (name, kind) = setting.strip_prefix("filter.")?.rsplit_once('.')?;
    matches!(kind, "clean" | "smudge" | "process").then(|| name.to_owned())
}

/// The names and values in an answer of `git check-attr -z`.
fn attributes_in(answer: &[u8]) -> impl Iterator<Item = (String, String)> {
    let parts: Vec<_> = answer
        .split(|byte| *byte == 0)
        .map(|part| String::from_utf8_lossy(part).into_owned())
        .collect();
    let mut parts = parts.into_iter();
    std::iter::from_fn(move || {
        let (name, _, value) = (parts.next()?, parts.next()?, parts.next()?);
        Some((name, value))
    })
}

/// Checks a path in a Git folder, and each folder on the way to it.
fn check_parts(dir: &Path, path: &Path) -> Result<()> {
    let ways: Vec<_> = path
        .ancestors()
        .filter(|way| *way != Path::new(""))
        .collect();
    let mut from_the_top = ways.iter().rev();
    from_the_top.try_for_each(|way| folder::check_written(&dir.join(way)))
}

fn make(folder: &Path) -> Result<()> {
    match fs::create_dir(folder) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => Err(at(folder)(error)),
        _ => Ok(()),
    }
}

/// Where views are for as long as they are used: in the memory of the computer if it has such a
/// place for the person. Not in the system's folder for temporary files, where an engine can often
/// write even if it can write nowhere else.
fn folder_for_views() -> Result<PathBuf> {
    let set = |name: &str| {
        let path = PathBuf::from(std::env::var_os(name)?);
        path.is_absolute().then_some(path)
    };
    let cache = || set("XDG_CACHE_HOME").or_else(|| Some(std::env::home_dir()?.join(".cache")));
    let mut last = None;
    for place in [set("XDG_RUNTIME_DIR"), cache()].into_iter().flatten() {
        let folder = place.join("flab").join("views");
        let mut builder = fs::DirBuilder::new();
        let made = builder.recursive(true).mode(0o700).create(&folder);
        match made.and_then(|()| {
            rustix::fs::access(&folder, rustix::fs::Access::WRITE_OK).map_err(Into::into)
        }) {
            Ok(()) => return Ok(folder),
            Err(error) => last = Some(at(&folder)(error)),
        }
    }
    let none = || Error::Invalid("there is no folder for temporary files: $HOME isn't set".into());
    Err(last.unwrap_or_else(none))
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn run(dir: &Path, line: &str) -> String {
        let mut shell = Command::new("sh");
        shell.current_dir(dir).args(["-ec", line]);
        for who in ["AUTHOR", "COMMITTER"] {
            shell.env(format!("GIT_{who}_NAME"), "a");
            shell.env(format!("GIT_{who}_EMAIL"), "a@example.com");
        }
        shell.env("GIT_CONFIG_GLOBAL", "/dev/null");
        let output = shell.output().unwrap();
        assert!(output.status.success(), "{line}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn repository(init: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let line = "git init -q -b main . && echo a > a && git add a && git commit -qm a";
        run(dir.path(), &line.replace("init", &format!("init {init}")));
        dir
    }

    #[tokio::test]
    async fn work_that_never_begins_because_flab_stops_is_an_ordinary_error() {
        let stopped = tokio::runtime::Runtime::new().unwrap();
        let there = stopped.handle().clone();
        stopped.shutdown_background();
        let _there = there.enter();
        let done = apart(|| Ok(())).await;
        assert!(matches!(done, Err(Error::Git(why)) if why.contains("stopping")));
    }

    #[tokio::test]
    #[should_panic(expected = "the work broke")]
    async fn a_panic_of_the_work_still_shows() {
        let _ = apart(|| -> Result<()> { panic!("the work broke") }).await;
    }

    fn ask(view: &View, args: &[&str]) -> Result<String> {
        let mut command = view.git();
        command.args(args);
        let printed = start::ask(command, None)?.good()?;
        Ok(String::from_utf8(printed).unwrap().trim().to_owned())
    }

    /// Whether everything that the view has is still a link where it was one.
    fn has_its_links(view: &View) -> bool {
        ["objects", "refs", "packed-refs", "logs"]
            .iter()
            .all(|name| {
                fs::symlink_metadata(view.path().join(name)).is_ok_and(|about| about.is_symlink())
            })
    }

    fn assert_writes_get_there(init: &str) {
        let dir = repository(init);
        let head = run(dir.path(), "git rev-parse HEAD");
        let view = View::of(dir.path()).unwrap();
        view.check_for_writing("HEAD").unwrap();
        for name in ["one", "two", "three"] {
            ask(&view, &["update-ref", &format!("refs/heads/{name}"), &head]).unwrap();
        }
        // It replaces a file that wasn't there before, and then one that was.
        ask(&view, &["pack-refs", "--all"]).unwrap();
        ask(&view, &["update-ref", "-d", "refs/heads/one"]).unwrap();
        run(
            dir.path(),
            "git update-ref refs/heads/four HEAD && git pack-refs --all",
        );
        ask(&view, &["update-ref", "-d", "refs/heads/two"]).unwrap();
        let names = "git for-each-ref --format='%(refname:short)' refs/heads";
        assert_eq!(run(dir.path(), names), "four\nmain\nthree");
        let commit = ask(&view, &["commit-tree", "-m", "b", "HEAD^{tree}"]);
        // Who commits may not be known here.
        if let Ok(commit) = commit {
            run(dir.path(), &format!("git cat-file -e {commit}"));
        }
        assert!(has_its_links(&view));
        view.place().still().unwrap();
        run(dir.path(), "git fsck --strict");
    }

    #[test]
    fn what_git_writes_gets_into_the_repository() {
        assert_writes_get_there("");
    }

    #[test]
    fn so_does_it_with_refs_in_tables() {
        let version = run(Path::new("/"), "git version");
        let mut numbers = version.trim_start_matches("git version ").split('.');
        let mut next = || {
            numbers
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(0)
        };
        if (next(), next()) < (2, 45) {
            eprintln!("skipped: {version} doesn't know refs in tables");
            return;
        }
        assert_writes_get_there("--ref-format=reftable");
    }

    #[test]
    fn a_lock_of_the_persons_git_counts() {
        let dir = repository("");
        let view = View::of(dir.path()).unwrap();
        view.check_for_writing("HEAD").unwrap();
        let set = ["update-ref", "refs/heads/x", "HEAD"];
        for (lock, args) in [
            (".git/refs/heads/x.lock", set.as_slice()),
            (".git/packed-refs.lock", &["pack-refs", "--all"]),
        ] {
            let lock = dir.path().join(lock);
            fs::write(&lock, "").unwrap();
            ask(&view, args).unwrap_err();
            fs::remove_file(&lock).unwrap();
            ask(&view, args).unwrap();
        }
    }

    #[test]
    fn both_can_write_at_the_same_time() {
        let dir = repository("");
        let view = View::of(dir.path()).unwrap();
        view.check_for_writing("HEAD").unwrap();
        ask(&view, &["update-ref", "refs/heads/gone", "HEAD"]).unwrap();
        ask(&view, &["pack-refs", "--all"]).unwrap();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let line = "for i in $(seq 20); do git update-ref refs/heads/theirs-$i HEAD; done";
                run(dir.path(), line);
            });
            for at in 0..20 {
                ask(
                    &view,
                    &["update-ref", &format!("refs/heads/ours-{at}"), "HEAD"],
                )
                .unwrap();
            }
            ask(&view, &["update-ref", "-d", "refs/heads/gone"]).unwrap();
        });
        let count = run(dir.path(), "git for-each-ref refs/heads | wc -l");
        assert_eq!(count, "41");
        assert!(has_its_links(&view));
        run(dir.path(), "git fsck --strict");
    }

    #[test]
    fn nothing_is_written_through_a_link_in_the_repository() {
        for name in ["objects", "refs"] {
            let dir = repository("");
            run(
                dir.path(),
                &format!("mv .git/{name} else && ln -s ../else .git/{name}"),
            );
            let view = View::of(dir.path()).unwrap();
            ask(&view, &["rev-parse", "HEAD"]).unwrap();
            let error = view.check_for_writing("HEAD").unwrap_err().to_string();
            assert!(error.contains("is a link"), "{error}");
        }
    }

    #[test]
    fn a_name_that_leads_to_another_branch_is_followed() {
        let links =
            "mkdir else && mkdir .git/refs/heads/a && ln -s ../../../else .git/refs/heads/a/b";
        for (line, words) in [
            (
                "echo 'ref: refs/heads/a/b/c' > .git/refs/heads/x",
                "is a link",
            ),
            (
                "echo 'ref: refs/heads/a/b/c' > .git/refs/heads/y; \
                 echo 'ref: refs/heads/y' > .git/refs/heads/x",
                "is a link",
            ),
            (
                "echo 'ref: refs/heads/x' > .git/refs/heads/x",
                "without an end",
            ),
            (
                "echo 'ref: refs/heads/../../../else/c' > .git/refs/heads/x",
                "can't use",
            ),
        ] {
            let dir = repository("");
            run(dir.path(), &format!("{links}; {line}"));
            let view = View::of(dir.path()).unwrap();
            view.check_for_writing("HEAD").unwrap();
            let error = view.check_for_writing("refs/heads/x").unwrap_err();
            assert!(error.to_string().contains(words), "{line}: {error}");
        }
    }

    #[test]
    fn a_filter_writes_nothing_through_a_link() {
        for link in ["lfs", "lfs/objects", "lfs/tmp", "lfs/objects/ab"] {
            let dir = repository("");
            fs::create_dir(dir.path().join("else")).unwrap();
            let link = dir.path().join(".git").join(link);
            fs::create_dir_all(link.parent().unwrap()).unwrap();
            symlink(dir.path().join("else"), &link).unwrap();
            run(dir.path(), "echo '*.big filter=lfs' > .gitattributes");
            let view = View::of(dir.path()).unwrap();
            assert!(!view.path().join("lfs").exists(), "{link:?}");
            let error = view.prepare_filters(&["a.big".to_owned()]).unwrap_err();
            assert!(error.to_string().contains("is a link"), "{error}");
        }
    }

    #[test]
    fn a_repository_that_became_another_one_is_noticed() {
        for change in [
            "mv .git old && git init -q",
            "mv .git old && echo 'gitdir: old' > .git",
            "cp -r .git/objects else && mv .git/objects old && ln -s ../else .git/objects",
            "mv .git/refs old && cp -r old .git/refs",
        ] {
            let dir = repository("");
            let place = Place::of(dir.path()).unwrap().unwrap();
            run(
                dir.path(),
                "echo b > b && git add b && git commit -qm b && git branch c",
            );
            run(dir.path(), "git config user.name b && git gc -q");
            assert!(place.is_still_there(), "an ordinary change");
            run(dir.path(), change);
            assert!(!place.is_still_there(), "{change}");
            place.still().unwrap_err();
        }
    }

    #[test]
    fn the_folder_of_a_view_goes_with_it() {
        let dir = repository("");
        let view = View::of(dir.path()).unwrap();
        let path = view.path().to_owned();
        ask(&view, &["no-such-command"]).unwrap_err();
        assert!(path.is_dir());
        drop(view);
        assert!(!path.exists());
        // What its links led to is still there.
        run(dir.path(), "git fsck --strict");
    }

    #[tokio::test]
    async fn it_also_goes_after_a_command_that_took_too_long() {
        let dir = repository("");
        let view = View::get(dir.path()).await.unwrap();
        let path = view.path().to_owned();
        let look = async move {
            let mut wait = view.git();
            // It waits for what nobody writes.
            wait.args(["cat-file", "--batch"]);
            wait.stdin(std::process::Stdio::piped());
            start::printed_within(wait, std::time::Duration::from_millis(50)).await
        };
        let _ = look.await;
        assert!(!path.exists());
    }

    #[test]
    fn a_folder_that_was_left_behind_is_cleared() {
        let place = tempfile::tempdir().unwrap();
        let make = |name: &str, is_old: bool| {
            let folder = place.path().join(name);
            fs::create_dir(&folder).unwrap();
            let lock = fs::File::create(folder.join(folder::LOCK)).unwrap();
            if is_old {
                lock.set_modified(SystemTime::now() - 2 * folder::NEW)
                    .unwrap();
            }
            (folder, lock)
        };
        let target = place.path().join("target");
        fs::write(&target, "a").unwrap();
        let (old, _) = make("view-old", true);
        symlink(&target, old.join("link")).unwrap();
        let (new, _) = make("view-new", false);
        let (other, _) = make("other", true);
        let (used, lock) = make("view-used", true);
        lock.lock().unwrap();
        folder::clear(place.path(), PREFIX);
        assert!(!old.exists() && target.exists());
        assert!(new.exists() && other.exists() && used.exists());
    }

    #[test]
    fn a_setting_can_only_mean_itself() {
        let odd = "a \"b\" \\ c\n[core]\n\tfsmonitor = x\t; # d";
        let entries = [
            ("core.repositoryformatversion", "0"),
            ("user.name", odd),
            ("remote.x\"]\\y.url", "https://example.com/a"),
            ("remote.x\n[core.url", "no"),
            ("core.fsmonitor", "touch a"),
            ("filter.x.clean", "touch a"),
            ("extensions.worktreeconfig", "true"),
        ];
        let entries = entries.map(|(name, value)| (name.to_owned(), value.to_owned()));
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("config");
        fs::write(&path, Settings(entries.into()).kept(None)).unwrap();
        let read = Settings::of_file(&path).unwrap();
        let read: Vec<_> = read.iter().collect();
        assert_eq!(
            read,
            [
                ("core.repositoryformatversion", "0"),
                ("core.bare", "true"),
                ("core.hookspath", "/dev/null"),
                ("core.fsmonitor", "false"),
                ("user.name", odd),
                ("remote.x\"]\\y.url", "https://example.com/a"),
            ]
        );
    }

    #[test]
    fn a_format_that_flab_does_not_know_is_refused() {
        for (line, what) in [
            ("git config core.repositoryFormatVersion 2", "\"2\""),
            (
                "git config core.repositoryFormatVersion 1 && git config extensions.new x",
                "extensions.new",
            ),
            (
                "git config core.repositoryFormatVersion 1 \
                 && git config extensions.refStorage files:///else",
                "extensions.refstorage",
            ),
        ] {
            let dir = repository("");
            run(dir.path(), line);
            let error = Place::of(dir.path()).unwrap_err().to_string();
            assert!(error.contains(what), "{error}");
        }
    }
}
