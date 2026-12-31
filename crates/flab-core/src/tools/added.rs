//! Extensions of others: which of them count, and their files. See
//! `docs/decisions/0072-what-an-extension-is-made-of.md#adding`.
//!
//! Two things have to be there before anything of one is loaded: its line in `extensions.yaml`, and
//! the yes of this person for exactly the content of its files. In the data folder:
//!
//! ```text
//! extensions.yaml                 the lines for folders of this computer
//! added/files/<content>/          the files of one version, by the hash of all of them
//! added/yes/<author>~<name>.json  what this person said yes to
//! added/seen/<hash>.json          what a commit has, so that nobody fetches it twice
//! added/lock                      whoever changes any of this
//! ```

mod change;
pub(super) mod parts;

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use flab_factory::{ADDED_FILE, AddedConnector, AddedLine, Origin, Problem, read_added};
use flab_runner::asker::Asker;
use flab_runner::git::strange::{self, Files, Names};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Found, Tools, files_of, hex, is_off, lock, on_disk};
use crate::error::at;
use crate::{Core, Error, Result};

pub use change::{
    AddedAnswer, AddedList, AddedOne, AddedPlan, AddedQuestion, AddedState, Broken, ChangeAdded,
    Listed as AddedListed, Updated,
};
pub use parts::{AddedPart, SomeoneElses, Starts};

const PLACE: &str = "added";
/// The list of a person is far smaller.
const LARGEST_LIST: u64 = 1_000_000;
/// How often to look whether the files of what counts are still the same.
const LOOK_AGAIN: Duration = Duration::from_secs(2);
/// How long the files stay that a person looked at and didn't say yes to.
const UNUSED: Duration = Duration::from_secs(24 * 60 * 60);

/// What counted at the last look.
pub(super) struct Known {
    /// Tells two states of the files apart that say what counts.
    lists: String,
    /// The same for the files of the extensions.
    files: String,
    looked: Instant,
    now: Arc<Now>,
}

/// What counts now.
#[derive(Debug, Default)]
pub(super) struct Now {
    pub lines: Vec<Line>,
    pub loaded: Vec<Loaded>,
    pub problems: Vec<Problem>,
}

/// A line of one of the two files.
#[derive(Debug)]
pub(super) struct Line {
    pub line: AddedLine,
    /// It is in the file of this computer.
    pub here: bool,
    /// What the person said yes to, if it was for this address.
    pub yes: Option<Yes>,
    /// The files of that yes are here, and as they were then.
    pub whole: bool,
    /// Another line has the same name, and the person said yes to that one or to none.
    pub other: bool,
}

/// An extension that counts.
#[derive(Clone, Debug)]
pub(super) struct Loaded {
    pub name: String,
    pub from: String,
    pub folder: PathBuf,
    /// By their full names.
    pub tools: Vec<(String, PathBuf)>,
    pub connectors: Vec<(String, PathBuf)>,
}

/// See [`Tools::added_as_listed`].
#[derive(Debug, Default)]
pub(super) struct AsListed {
    /// With whether it is only on this computer.
    pub names: Vec<(String, bool)>,
    pub problems: Vec<Problem>,
}

/// The file in `yes`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Yes {
    pub from: String,
    pub commit: String,
    #[serde(default)]
    pub tag: Option<String>,
    /// Stands for all its files.
    pub content: String,
    pub at: Timestamp,
    pub by: Asker,
}

/// The file in `seen`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Seen {
    pub from: String,
    pub commit: String,
    pub content: String,
    /// What stayed out, and what each is.
    pub left: Vec<(String, String)>,
    /// A branch or a tag had this commit when Flab got it.
    #[serde(default)]
    pub named: bool,
}

impl Yes {
    fn is_for(&self, origin: &Origin) -> bool {
        match Origin::parse(&self.from) {
            _ if self.from.starts_with('/') => self.from == origin.text(),
            Ok((from, _)) => from.is_same(origin),
            Err(_) => false,
        }
    }
}

/// The extension that a tool or a connector with this full name is of. Nothing for Flab's and the
/// person's.
pub(super) fn extension_of(name: &str) -> Option<&str> {
    let is_one = flab_factory::is_added_name(name);
    is_one.then(|| name.split('.').next().unwrap_or(name))
}

impl Tools {
    pub(super) fn added_folder(&self) -> PathBuf {
        self.shared.core.data().join(PLACE)
    }

    /// The tools of others that count now. The ones that are off are among them.
    pub(super) fn added_tools(&self) -> (Vec<Found>, Vec<Problem>) {
        let now = self.added_now();
        let tools = now.loaded.iter().flat_map(|one| &one.tools);
        let tools = tools.map(|(name, folder)| Found {
            name: name.clone(),
            folder: folder.clone(),
            own: None,
        });
        (tools.collect(), now.problems.clone())
    }

    /// The connectors of others that count now and aren't off.
    pub(super) fn added_connectors(&self) -> Vec<AddedConnector> {
        let (now, off) = (self.added_now(), self.off());
        let on = now.loaded.iter().filter(|one| !is_off(&off, &one.name));
        let connectors = on.flat_map(|one| {
            one.connectors.iter().map(|(name, folder)| AddedConnector {
                name: name.clone(),
                folder: folder.clone(),
                extension: one.name.clone(),
                from: one.from.clone(),
            })
        });
        connectors.collect()
    }

    /// What the two lists name, also with `--safe`, for the recovery screen.
    pub(super) fn added_as_listed(&self) -> AsListed {
        let mut listed = AsListed::default();
        let flab = self.shared.core.flab_folder().ok().flatten();
        let lists = [(flab.as_deref(), false), (Some(self.core().data()), true)];
        for (folder, here) in lists {
            let Some(folder) = folder else { continue };
            let (lines, problems) = list_in(folder, here);
            listed.problems.extend(problems);
            let names = lines.into_iter().map(|line| (line.name, here));
            listed.names.extend(names);
        }
        listed
    }

    /// Looks at the lists again if they changed, and now and then at the files.
    pub(super) fn added_now(&self) -> Arc<Now> {
        if self.is_safe() {
            return Arc::default();
        }
        let lists = self.stamp_of_lists();
        let mut known = lock(&self.shared.added);
        if let Some(known) = known.as_mut().filter(|known| known.lists == lists) {
            if known.looked.elapsed() < LOOK_AGAIN {
                return known.now.clone();
            }
            if known.files == stamp_of_files(&known.now) {
                known.looked = Instant::now();
                return known.now.clone();
            }
        }
        let now = Arc::new(self.read_what_counts());
        *known = Some(Known {
            lists,
            files: stamp_of_files(&now),
            looked: Instant::now(),
            now: now.clone(),
        });
        now
    }

    pub(super) fn forget_what_counts(&self) {
        *lock(&self.shared.added) = None;
    }

    fn stamp_of_lists(&self) -> String {
        let flab = self.shared.core.flab_folder().ok().flatten();
        let data = self.shared.core.data();
        let lists = [
            flab.map(|flab| flab.join(ADDED_FILE)),
            Some(data.join(ADDED_FILE)),
            Some(self.added_folder().join("yes")),
        ];
        let stamps = lists.iter().flatten().map(|path| {
            let about = fs::symlink_metadata(path).ok();
            let about = about.map(|it| (it.size(), it.mtime(), it.mtime_nsec(), it.ino()));
            format!("{} {about:?}", path.display())
        });
        stamps.collect::<Vec<_>>().join("\n")
    }

    fn read_what_counts(&self) -> Now {
        what_counts(self.core())
    }

    fn yes_file(&self, name: &str) -> PathBuf {
        yes_file(self.core(), name)
    }

    /// Without a file that can be read, nobody said yes.
    pub(super) fn yes(&self, name: &str) -> Option<Yes> {
        yes_of(self.core(), name)
    }

    fn say_yes(&self, name: &str, yes: &Yes) -> Result<()> {
        write_json(&self.yes_file(name), yes)
    }

    fn take_yes_back(&self, name: &str) -> Result<()> {
        let file = self.yes_file(name);
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(&file)(error)),
            _ => Ok(()),
        }
    }

    fn got_file(&self, from: &str, commit: &str) -> PathBuf {
        let name = hex(&Sha256::digest(format!("{from}\0{commit}"))[..16]);
        self.added_folder()
            .join("seen")
            .join(format!("{name}.json"))
    }

    /// What this commit has, if it's here already.
    pub(super) fn got(&self, from: &str, commit: &str) -> Option<Seen> {
        let seen = fs::read(self.got_file(from, commit)).ok()?;
        let seen: Seen = serde_json::from_slice(&seen).ok()?;
        let is_it = seen.from == from && seen.commit == commit && self.has_files(&seen.content);
        is_it.then_some(seen)
    }

    pub(super) fn files_folder(&self, content: &str) -> PathBuf {
        files_folder(self.core(), content)
    }

    /// Whether this folder is in one of the versions, and all of that one is as it was.
    pub(super) fn is_as_agreed(&self, folder: &Path) -> bool {
        self.agreed_files(folder).is_some()
    }

    /// The files in this folder of one of the versions, if all of that one is as it was.
    pub(super) fn agreed_files(&self, folder: &Path) -> Option<BTreeMap<String, Vec<u8>>> {
        let inside = folder
            .strip_prefix(self.added_folder().join("files"))
            .ok()?;
        let mut parts = inside.iter();
        let mut files = self.files_as_kept(parts.next()?.to_str()?)?;
        for part in parts {
            let start = format!("{}/", part.to_str()?);
            let within = files.into_iter();
            files = within
                .filter_map(|(path, bytes)| Some((path.strip_prefix(&start)?.to_owned(), bytes)))
                .collect();
        }
        Some(files)
    }

    /// Whether these files are here, and nobody changed them.
    pub(super) fn has_files(&self, content: &str) -> bool {
        self.files_as_kept(content).is_some()
    }

    fn files_as_kept(&self, content: &str) -> Option<BTreeMap<String, Vec<u8>>> {
        files_as_kept(self.core(), content)
    }

    /// Keeps the files under the hash of their content, and what the commit has. A folder has no
    /// commit, and its content stands for it.
    fn keep_files(
        &self,
        from: &str,
        commit: Option<String>,
        named: bool,
        files: &Files,
    ) -> Result<Seen> {
        let content = content_of(&files.files);
        let place = self.files_folder(&content);
        let _one = self.hold_added()?;
        self.forget_unused()?;
        if !self.has_files(&content) {
            // Somebody changed what is in there.
            if place.exists() {
                fs::remove_dir_all(&place).map_err(at(&place))?;
            }
            let around = place.parent().expect("it is in a folder");
            fs::create_dir_all(around).map_err(at(around))?;
            let new = tempfile::Builder::new()
                .prefix(strange::PLACE)
                .tempdir_in(around)
                .map_err(at(around))?;
            for (path, bytes) in &files.files {
                let path = new.path().join(path);
                let folder = path.parent().expect("it is in a folder");
                fs::create_dir_all(folder).map_err(at(folder))?;
                let mut options = File::options();
                // Nothing here is ever started or written to.
                options.write(true).create_new(true).mode(0o444);
                let file = options.open(&path);
                let written = file.and_then(|mut file| file.write_all(bytes));
                written.map_err(at(&path))?;
            }
            fs::rename(new.path(), &place).map_err(at(&place))?;
        }
        let seen = Seen {
            from: from.to_owned(),
            commit: commit.unwrap_or_else(|| content.clone()),
            content,
            named,
            left: files
                .left
                .iter()
                .map(|(path, what)| (path.clone(), (*what).to_owned()))
                .collect(),
        };
        write_json(&self.got_file(&seen.from, &seen.commit), &seen)?;
        Ok(seen)
    }

    /// Only one Flab at a time changes what is kept.
    pub(super) fn hold_added(&self) -> Result<File> {
        let folder = self.added_folder();
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let path = folder.join("lock");
        let mut options = File::options();
        let file = options.create(true).append(true).open(&path);
        let file = file.map_err(at(&path))?;
        file.lock().map_err(at(&path))?;
        Ok(file)
    }

    /// Forgets what nobody said yes to, a day after somebody looked at it.
    fn forget_unused(&self) -> Result<()> {
        let folder = self.added_folder();
        let entries = |name: &str| {
            let entries = fs::read_dir(folder.join(name)).into_iter().flatten();
            entries.flatten().map(|entry| entry.path())
        };
        let read = |path: PathBuf| fs::read(path).ok();
        let yes = entries("yes").filter_map(read);
        let yes = yes.filter_map(|json| serde_json::from_slice::<Yes>(&json).ok());
        let mut used: Vec<_> = yes.map(|yes| yes.content).collect();
        for path in entries("seen") {
            let seen = read(path.clone());
            let seen = seen.and_then(|json| serde_json::from_slice::<Seen>(&json).ok());
            match seen.filter(|seen| used.contains(&seen.content) || !is_old(&path)) {
                Some(seen) => used.push(seen.content),
                None => fs::remove_file(&path).map_err(at(&path))?,
            }
        }
        // What a crash left behind is among both.
        for path in entries("files").chain(entries("")) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let is_one = name.len() == 64 || name.starts_with(strange::PLACE);
            if is_one && !used.iter().any(|used| *used == name) && is_old(&path) {
                fs::remove_dir_all(&path).map_err(at(&path))?;
            }
        }
        Ok(())
    }
}

fn is_old(path: &Path) -> bool {
    let changed = fs::metadata(path).and_then(|about| about.modified());
    changed.is_ok_and(|changed| changed < SystemTime::now() - UNUSED)
}

fn stamp_of_files(now: &Now) -> String {
    let mut hash = Sha256::new();
    for one in &now.loaded {
        hash.update(format!("{:?}", files_of(&one.folder)));
    }
    hex(&hash.finalize())
}

/// The lines in this folder, and what is wrong with the file.
fn yes_file(core: &Core, name: &str) -> PathBuf {
    let folder = core.data().join(PLACE).join("yes");
    folder.join(format!("{}.json", on_disk(name)))
}

fn yes_of(core: &Core, name: &str) -> Option<Yes> {
    serde_json::from_slice(&fs::read(yes_file(core, name)).ok()?).ok()
}

fn files_folder(core: &Core, content: &str) -> PathBuf {
    core.data().join(PLACE).join("files").join(content)
}

fn files_as_kept(core: &Core, content: &str) -> Option<BTreeMap<String, Vec<u8>>> {
    let is_hash = content.len() == 64 && content.bytes().all(|byte| byte.is_ascii_hexdigit());
    let read = is_hash.then(|| read_folder(&files_folder(core, content)).ok());
    let read = read.flatten().filter(|files| files.left.is_empty())?;
    (content_of(&read.files) == content).then_some(read.files)
}

fn what_counts(core: &Core) -> Now {
    let mut now = Now::default();
    let flab = core.flab_folder().ok().flatten();
    let lists = [(flab.as_deref(), false), (Some(core.data()), true)];
    for (folder, here) in lists {
        let Some(folder) = folder else { continue };
        let (lines, problems) = list_in(folder, here);
        now.problems.extend(problems);
        now.lines.extend(lines.into_iter().map(|line| {
            let yes = yes_of(core, &line.name).filter(|yes| yes.is_for(&line.origin));
            let whole = yes
                .as_ref()
                .is_some_and(|yes| files_as_kept(core, &yes.content).is_some());
            Line {
                line,
                here,
                yes,
                whole,
                other: false,
            }
        }));
    }
    for place in 0..now.lines.len() {
        let one = &now.lines[place];
        let name = one.line.name.clone();
        let is_twin = |other: &&Line| other.line.name == name;
        if one.yes.is_some() || now.lines.iter().filter(is_twin).count() < 2 {
            continue;
        }
        now.problems.push(Problem {
            file: ADDED_FILE.into(),
            line: Some(one.line.line),
            message: format!(
                "Two addresses here would both be called {name}, so only the one that you \
                 said yes to is used."
            ),
            fix: "Remove one of the two lines.".to_owned(),
        });
        now.lines[place].other = true;
    }
    for line in &now.lines {
        let Some(yes) = line.yes.as_ref().filter(|_| line.whole) else {
            continue;
        };
        let folder = files_folder(core, &yes.content);
        let contents = parts::contents(&folder, &line.line.name);
        now.loaded.push(Loaded {
            name: line.line.name.clone(),
            from: line.line.origin.text(),
            folder,
            tools: contents.tools,
            connectors: contents.connectors,
        });
    }
    now
}

/// The tools of the extensions of others that count and aren't off, each by its name and folder.
/// For an agent, which has no [`Tools`] to ask.
pub(super) fn loaded_tools(core: &Core) -> Vec<(String, PathBuf)> {
    let off = core.off().unwrap_or_default();
    let now = what_counts(core);
    let on = now.loaded.into_iter().flat_map(|one| one.tools);
    on.filter(|(name, _)| !is_off(&off, name)).collect()
}

fn list_in(folder: &Path, here: bool) -> (Vec<AddedLine>, Vec<Problem>) {
    let shown = if here {
        folder.join(ADDED_FILE)
    } else {
        ADDED_FILE.into()
    };
    match read_list(folder) {
        Ok(text) => read_added(&text.unwrap_or_default(), &shown, here),
        Err(error) => {
            let problem = Problem {
                file: shown,
                line: None,
                message: format!("This list of extensions can't be read: {error}."),
                fix: "Repair the file. Until then, nothing in it is loaded.".to_owned(),
            };
            (Vec::new(), vec![problem])
        }
    }
}

/// The text of the list in this folder. Nothing if there is none.
pub(super) fn read_list(folder: &Path) -> Result<Option<String>> {
    let file = folder.join(ADDED_FILE);
    let about = match fs::symlink_metadata(&file) {
        Ok(about) => about,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(at(&file)(error)),
    };
    if !about.is_file() || about.len() > LARGEST_LIST {
        let message = format!("{ADDED_FILE} isn't a small file of text");
        return Err(Error::Conflict(message));
    }
    let bytes = fs::read(&file).map_err(at(&file))?;
    let text = String::from_utf8(bytes);
    text.map(Some)
        .map_err(|_| Error::Conflict(format!("{ADDED_FILE} isn't text in UTF-8")))
}

fn write_json(path: &Path, what: &impl Serialize) -> Result<()> {
    let json = serde_json::to_vec_pretty(what).map_err(|error| Error::Failed(error.to_string()))?;
    write_whole(path, &json)
}

/// Complete before it gets its name, so that nobody ever finds a half.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let folder = path.parent().expect("it is in a folder");
    fs::create_dir_all(folder).map_err(at(folder))?;
    let mut new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    new.write_all(bytes).map_err(at(path))?;
    new.persist(path).map_err(|error| at(path)(error.error))?;
    Ok(())
}

/// Another text for every other content: a path, a byte or a file more.
fn content_of(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hash = Sha256::new();
    for (path, bytes) in files {
        for part in [path.as_bytes(), bytes] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    hex(&hash.finalize())
}

/// The files in a folder of this computer, by the same rules as those of a commit.
pub(super) fn read_folder(root: &Path) -> Result<Files> {
    let mut files = Files::default();
    let mut names = Names::default();
    let mut whole = 0;
    let mut folders = vec![String::new()];
    while let Some(inside) = folders.pop() {
        let folder = root.join(&inside);
        let mut entries = Vec::new();
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            entries.push(entry.map_err(at(&folder))?);
            if entries.len() + folders.len() + files.files.len() > strange::MOST_FILES {
                strange::check_size("", 0, 0, strange::MOST_FILES + 1)?;
            }
        }
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let name = entry.file_name();
            let shown = name.to_string_lossy();
            if strange::is_left_out(&shown) {
                continue;
            }
            let mut path = inside.clone().into_bytes();
            if !path.is_empty() {
                path.push(b'/');
            }
            path.extend(name.as_encoded_bytes());
            let kind = entry.file_type().map_err(at(&entry.path()))?;
            if kind.is_dir() {
                // Its own name is looked at with the files in it.
                let path = String::from_utf8(path);
                folders.push(path.map_err(|_| {
                    Error::Invalid(format!("the name of the folder {shown:?} isn't text"))
                })?);
                continue;
            }
            let path = names.take(&path)?;
            if !kind.is_file() {
                let what = if kind.is_symlink() {
                    "a link"
                } else {
                    "no file"
                };
                files.left.push((path, what));
                continue;
            }
            let file = File::open(entry.path()).map_err(at(&entry.path()))?;
            let mut bytes = Vec::new();
            let read = file.take(strange::LARGEST_FILE + 1).read_to_end(&mut bytes);
            read.map_err(at(&entry.path()))?;
            whole += bytes.len() as u64;
            strange::check_size(&path, bytes.len() as u64, whole, files.files.len() + 1)?;
            files.files.insert(path, bytes);
        }
    }
    Ok(files)
}
