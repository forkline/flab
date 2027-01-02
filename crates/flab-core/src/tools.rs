//! The tools of the person: found in their Flab repository, built, and built again when they change.
//! See `docs/decisions/0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them`.
//!
//! What was built is in the data folder, so the last version that worked survives a mistake and a
//! restart:
//!
//! ```text
//! tools/<name>/state.json         what Flab saw last, and what was wrong with it
//! tools/<name>/<version>/tool.json   what this version may do
//! tools/<name>/<version>/files/   its page
//! tools/<name>/<version>/commands/   the files that its commands use
//! previews/<name>/<version>/      the same for a panel that isn't saved yet
//! copies/<name>.json              says that this tool takes the place of one of Flab's
//! added/                          extensions of others, see `tools/added.rs`
//! ```
//!
//! A tool of the person is called by its folder in here. One of somebody else has its full name, such
//! as `acme/tasks.board`, and `~` in the place of `/` in the names of folders and files.

mod added;
mod asks;
mod automations;
mod changes;
mod commands;
mod connections;
mod connectors;
mod edit;
mod extensions;
mod factories;
mod links;
mod process;
mod product_notes;
mod share;
mod shown;
mod there;
mod workspaces;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use flab_build::Builder;
use flab_extension::Host;
use flab_factory::{Installed, Problem, Registry, TOOL_FILE, Tool, check_tool_name};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, Semaphore, watch};
use tokio::task::JoinSet;

use crate::error::at;
use crate::interface::{Bytes, read_inside};
use crate::model::Ref;
use crate::off::{Extension, Off};
use crate::{Core, Error, Result, index, secret};
use flab_extension::SourceMap;

pub const KIND: &str = "flab/tool";
/// How often to look at the files while somebody wants to know.
const LOOK: Duration = Duration::from_millis(100);
/// How long nothing has to change before a tool is built. An editor saves in several steps.
const SETTLED: Duration = Duration::from_millis(80);
/// How long nothing has to change before Flab says that a tool has a mistake or is gone.
const SURE: Duration = Duration::from_millis(400);
/// How long somebody who asked counts as interested.
const INTEREST: Duration = Duration::from_secs(5);
const AT_ONCE: usize = 3;
/// A form can be open for a day.
const PREVIEW_LIFE: Duration = Duration::from_secs(24 * 60 * 60);
/// Folders count too. Without `node_modules` and hidden files.
const MOST_FILES: usize = 2_000;
const STATE_FILE: &str = "state.json";
const NEW: &str = ".new-";

pub use added::{
    AddedAnswer, AddedList, AddedListed, AddedOne, AddedPart, AddedPlan, AddedQuestion, AddedState,
    Broken, ChangeAdded, SomeoneElses, Starts, Updated,
};
pub use asks::{MadeIn, Maker, NewAsk, guide};
pub use automations::Automations;
pub use changes::{Answer as ChangeAnswer, NewChange, Presses};
pub(crate) use commands::{Approval, approvals_in, change_approvals_in, forget_maker, text_of};
pub use commands::{CountsFor, Prepared, Question, Ran, Ready, StoppedBy, Values};
pub(crate) use connections::forget_ids_of;
pub use connections::{
    Agents, Look, Mine, Named, NewConnection, ReadyConnection, ReadyConnector, ReadyProgram,
    Repository, Saved, SetUp, Share, Wanted, WouldAllow,
};
pub use edit::{Draft, Edit, Edited, Plan, Preview};
pub(crate) use edit::{check_name, may_edit};
pub use extensions::{Extensions, Installed as InstalledExtension};
pub use factories::{Listed, NewDraft, SaveFactory, Shown};
pub use process::IN_TOOL;
pub use product_notes::{ConfirmNote, SaveNote, SavedNote};
pub use share::{
    Author, Companion, Licence, ShareAnswer, ShareList, ShareQuestion, ShareRequest, Shareable,
    SharedFile,
};
pub use shown::{Decided, InTalk, Replace, SHOW, ShownTool};
pub(crate) use shown::{FILE as SHOWN_FILE, is_record as is_shown_record, read as shown_in};
pub use there::ThereEntries;
pub use workspaces::{
    Arrangement, Change, DraftChange, DraftKept, FileEdit, KeepDraft, ListedWorkspace,
    NewWorkspace, Order, OrderChange, PanelSettings, READ_WORKSPACE, Refused, RemovedWorkspace,
    SHOW_WORKSPACE, SetSettings, TakeBack, TalkWorkspace, Tick, WishNew, WorkspaceEdit,
    WorkspaceSaved, WorkspaceWish, Workspaces, YourValue, Yours,
};
pub(crate) use workspaces::{DRAFT_FILES, draft_summary, forget_draft, set_in as set_workspace_in};

/// The tools that didn't come with Flab. Cloning it is cheap.
#[derive(Clone)]
pub struct Tools {
    shared: Arc<Shared>,
}

struct Shared {
    core: Core,
    builder: Builder,
    /// Runs what connectors in TypeScript have.
    host: Host,
    /// Says which library the builder uses, so that another one builds everything again.
    library: String,
    /// Folders of tools besides the one in the Flab repository.
    more: Vec<PathBuf>,
    /// Only what comes with Flab, whatever the Flab repository has.
    safe: bool,
    token: String,
    seen: Mutex<HashMap<String, Seen>>,
    interest: Mutex<Option<Instant>>,
    wanted: Notify,
    news: watch::Sender<()>,
    room: Semaphore,
    /// Whoever changes the Flab repository.
    editing: Mutex<()>,
    connections: connections::Shared,
    there: there::Shared,
    /// The agents that something is on its way to.
    on_its_way: Mutex<HashSet<(String, String)>>,
    /// The panels without code in the files of workspaces, as of a state of their folder.
    file_panels: Mutex<FilePanels>,
    workspaces: Mutex<workspaces::Watched>,
    /// Whoever changes what the data folder keeps about a workspace.
    opening: Mutex<()>,
    /// Held while the workspaces are read, from the list of their files to what is kept of each.
    /// One that goes on with an older list would keep again what another one has just forgotten.
    reading: Mutex<()>,
    /// What counts of the extensions of others, as of a state of the files that say it.
    added: Mutex<Option<added::Known>>,
}

/// What this process knows about a tool. Losing it only means looking again.
struct Seen {
    /// Tells two states of its files apart. `None` if the folder is gone.
    stamp: Option<String>,
    since: Instant,
    building: bool,
    /// What was wrong with the files as they are now, until it's sure enough to be said.
    failed: Option<Vec<Problem>>,
    /// The files as they are now are dealt with.
    done: bool,
}

/// The file `state.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    stamp: Option<String>,
    /// Where the tool was. The last version of another folder isn't this tool's.
    folder: PathBuf,
    /// The last version that worked.
    version: Option<String>,
    /// Pages can still be loading this one.
    previous: Option<String>,
    problems: Vec<Problem>,
}

type FilePanels = (String, Vec<(String, PathBuf, Option<Box<Tool>>)>);

/// A folder that is, or should be, a tool.
struct Found {
    name: String,
    folder: PathBuf,
    /// A panel without code that a file of a workspace holds. `folder` is then that file.
    own: Option<Box<Tool>>,
}

/// Everything there is to know about the tools of the person.
#[derive(Debug, Serialize)]
pub struct List {
    /// Where to put a new one. `None` if Flab doesn't know the Flab repository.
    pub folder: Option<PathBuf>,
    pub tools: Vec<Value>,
    /// The kinds and actions that all of them add.
    #[serde(flatten)]
    pub adds: Registry,
    /// What isn't about one tool.
    pub problems: Vec<Problem>,
    /// Flab runs with `--safe`, so none of the person's are here.
    pub safe: bool,
}

/// A place in the source of a tool.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub file: String,
    pub line: usize,
}

/// What a tool may do, for the page. `from` comes from where the tool was found, and never from the
/// tool.
pub fn manifest(owner: &str, folder: &str, tool: &Tool) -> Value {
    let named = |pairs: &[(String, String)]| pairs.iter().cloned().collect::<BTreeMap<_, _>>();
    let mut manifest = json!({
        "name": format!("{owner}/{folder}"),
        "title": tool.title,
        "from": match owner {
            "flab" => "flab",
            "local" => "repository",
            _ => "added",
        },
        "wide": tool.wide,
        "talks": tool.talks,
        "inputs": named(&tool.inputs),
        "selects": named(&tool.selects),
        "reads": tool.reads,
        "writes": tool.writes,
        "requests": tool.requests,
        "events": tool.events,
        "listens": tool.listens,
        "commands": commands::texts(tool),
    });
    if !tool.settings.is_empty() {
        manifest["settings"] = json!(declared_settings(tool));
    }
    manifest
}

/// What can be set, in the order of the file, for the form.
fn declared_settings(tool: &Tool) -> Vec<Value> {
    let settings = tool.settings.iter();
    settings
        .map(|(name, setting)| {
            let mut about = json!(setting);
            about["name"] = json!(name);
            about
        })
        .collect()
}

/// What the library needs to show a tool without code. It has the same words as `extension.yaml`.
fn panel_page(tool: &Tool) -> Option<Value> {
    let named = |pairs: &[(String, String)]| pairs.iter().cloned().collect::<BTreeMap<_, _>>();
    let mut page = json!(tool.panel.as_ref()?);
    page["title"] = json!(tool.title);
    page["inputs"] = json!(named(&tool.inputs));
    page["selects"] = json!(named(&tool.selects));
    if !tool.settings.is_empty() {
        let settings = tool.settings.iter().cloned();
        page["settings"] = json!(settings.collect::<BTreeMap<_, _>>());
    }
    Some(page)
}

impl Tools {
    /// `library` is another text for every other library that `builder` uses. `more` are folders of
    /// tools besides the one in the Flab repository.
    pub fn new(
        core: Core,
        builder: Builder,
        host: Host,
        library: String,
        more: Vec<PathBuf>,
        token: String,
        safe: bool,
    ) -> Result<Self> {
        for folder in &more {
            if !folder.is_dir() {
                let message = format!("there is no folder of tools at {}", folder.display());
                return Err(Error::Invalid(message));
            }
        }
        Ok(Self {
            shared: Arc::new(Shared {
                core,
                builder,
                host,
                library,
                more,
                safe,
                token,
                seen: Mutex::default(),
                interest: Mutex::default(),
                wanted: Notify::new(),
                news: watch::Sender::new(()),
                room: Semaphore::new(AT_ONCE),
                editing: Mutex::default(),
                connections: connections::Shared::default(),
                there: there::Shared::default(),
                on_its_way: Mutex::default(),
                file_panels: Mutex::default(),
                workspaces: Mutex::default(),
                opening: Mutex::default(),
                reading: Mutex::default(),
                added: Mutex::default(),
            }),
        })
    }

    /// Whether this Flab was started with only its own tools, connectors and workspaces.
    pub fn is_safe(&self) -> bool {
        self.shared.safe
    }

    /// What is off. If that can't be read, nothing is.
    pub(crate) fn off(&self) -> Off {
        self.shared.core.off().unwrap_or_default()
    }

    /// Somebody wants to know about changes for the next few seconds.
    pub fn want(&self) {
        *lock(&self.shared.interest) = Some(Instant::now());
        self.shared.wanted.notify_one();
    }

    /// Hears when something was announced.
    pub fn news(&self) -> watch::Receiver<()> {
        self.shared.news.subscribe()
    }

    /// Looks at the files and builds what changed, as long as somebody wants to know. Dropping this
    /// stops the builds.
    pub async fn watch(self) {
        let mut builds = JoinSet::new();
        loop {
            let interest = *lock(&self.shared.interest);
            if interest.is_none_or(|since| since.elapsed() > INTEREST) {
                self.shared.wanted.notified().await;
            }
            let tools = self.clone();
            let due = tokio::task::spawn_blocking(move || tools.look()).await;
            let tools = self.clone();
            let _ = tokio::task::spawn_blocking(move || tools.look_at_workspaces()).await;
            // Without the disk or the database there is nothing to do but to look again.
            for found in due.ok().and_then(Result::ok).unwrap_or_default() {
                builds.spawn(self.clone().build(found));
            }
            while builds.try_join_next().is_some() {}
            tokio::time::sleep(LOOK).await;
        }
    }

    fn dir(&self) -> PathBuf {
        self.shared.core.data().join("tools")
    }

    /// Where the versions of a tool are.
    fn place_of(&self, name: &str) -> PathBuf {
        self.dir().join(on_disk(name))
    }

    fn previews(&self) -> PathBuf {
        self.shared.core.data().join("previews")
    }

    /// Compares every tool with how it was the last time. Returns those that have to be built.
    fn look(&self) -> Result<Vec<Found>> {
        // Nothing of the person's is looked at, so what is known of it stays as it is.
        if self.shared.safe {
            return Ok(Vec::new());
        }
        let (mut found, _) = self.find()?;
        found.extend(self.file_panels()?);
        // One that is off isn't built. What was built of it stays for when it is on again.
        let off = self.off();
        found.retain(|tool| !is_off(&off, &tool.name));
        let mut now: HashMap<String, Option<String>> = HashMap::new();
        for tool in &found {
            now.insert(tool.name.clone(), Some(self.stamp(tool)));
        }
        let mut seen = lock(&self.shared.seen);
        // Also those that were there before this process started.
        let known = fs::read_dir(self.dir()).into_iter().flatten().flatten();
        let known = known.filter_map(|entry| entry.file_name().into_string().ok());
        let known = known.map(|name| name.replace('~', "/"));
        for name in known.chain(seen.keys().cloned().collect::<Vec<_>>()) {
            now.entry(name).or_insert(None);
        }
        now.retain(|name, _| !is_off(&off, name));

        let (mut due, mut sure) = (Vec::new(), Vec::new());
        for (name, stamp) in now {
            let tool = found.iter().find(|tool| tool.name == name);
            let folder = tool.map(|tool| tool.folder.clone()).unwrap_or_default();
            let own = tool.and_then(|tool| tool.own.clone());
            let one = seen.entry(name.clone()).or_insert_with(|| {
                let state = self.state(&name);
                Seen {
                    done: state.stamp == stamp && self.has_version(&name, &state),
                    stamp: stamp.clone(),
                    since: Instant::now(),
                    building: false,
                    failed: None,
                }
            });
            if one.stamp != stamp {
                one.stamp = stamp;
                one.since = Instant::now();
                one.failed = None;
                one.done = false;
            }
            if one.done || one.building || one.since.elapsed() < SETTLED {
                continue;
            }
            if one.stamp.is_some() && one.failed.is_none() {
                one.building = true;
                due.push(Found { name, folder, own });
            } else if one.since.elapsed() >= SURE {
                one.done = true;
                sure.push((
                    name,
                    folder,
                    one.stamp.clone(),
                    one.failed.take().unwrap_or_default(),
                ));
            }
        }
        drop(seen);
        for (name, folder, stamp, problems) in sure {
            self.publish(&name, &folder, stamp, None, problems)?;
        }
        Ok(due)
    }

    async fn build(self, found: Found) {
        let _room = self.shared.room.acquire().await;
        let before = lock(&self.shared.seen)
            .get(&found.name)
            .and_then(|one| one.stamp.clone());
        let built = self.make(&found).await;
        let tools = self.clone();
        let finished = tokio::task::spawn_blocking(move || {
            let stamp = Some(tools.stamp(&found));
            let mut seen = lock(&tools.shared.seen);
            let Some(one) = seen.get_mut(&found.name) else {
                return;
            };
            match built {
                // Something was saved meanwhile, so nobody knows which files went into this.
                _ if stamp != before || one.stamp != before => {}
                Ok(version) => {
                    one.done = true;
                    drop(seen);
                    let _ = tools.publish(&found.name, &found.folder, stamp, Some(version), vec![]);
                    seen = lock(&tools.shared.seen);
                }
                Err(problems) => one.failed = Some(problems),
            }
            // Only now, because `publish` removes old versions, and would take the next one for one.
            if let Some(one) = seen.get_mut(&found.name) {
                one.building = false;
            }
        });
        let _ = finished.await;
    }

    /// Reads and builds a tool, and puts the result in its place. Returns the name of the version.
    async fn make(&self, found: &Found) -> std::result::Result<String, Vec<Problem>> {
        let Found { name, folder, own } = found;
        // The folder that the builder works in. A panel in a file has that of the workspaces.
        // One that is only the person's may have no such folder yet.
        let empty = self.shared.core.data().join("no-folder");
        let folder = match own {
            Some(_) => match folder.parent() {
                Some(there) if there.is_dir() => there,
                _ => {
                    let _ = fs::create_dir_all(&empty);
                    empty.as_path()
                }
            },
            None => folder,
        };
        if let Some(problem) = own.is_none().then(|| check_folder(folder)).flatten() {
            return Err(vec![problem]);
        }
        // The files of one of somebody else are in a folder whose name says nothing.
        let shown = if is_added(name) {
            PathBuf::from(name)
        } else {
            shown(folder)
        };
        let named = |problems: Vec<Problem>| {
            let mut problems = problems;
            for problem in &mut problems {
                let file = problem.file.strip_prefix(folder);
                problem.file = shown.join(file.unwrap_or(&problem.file));
            }
            problems
        };
        let tool = match own {
            Some(own) => Tool::clone(own),
            None => Tool::load(folder).map_err(named)?,
        };
        let failed = |error: Error| {
            vec![Problem {
                file: shown.clone(),
                line: None,
                message: format!("Flab can't keep this tool: {error}."),
                fix: "Check that there is space left, and that Flab may write there.".to_owned(),
            }]
        };
        let dir = self.place_of(name);
        let new = fs::create_dir_all(&dir)
            .and_then(|()| tempfile::Builder::new().prefix(NEW).tempdir_in(&dir))
            .map_err(|error| failed(at(&dir)(error)))?;
        let files = new.path().join("files");
        fs::create_dir(&files).map_err(|error| failed(at(&files)(error)))?;
        let builder = &self.shared.builder;
        let built = match panel_page(&tool) {
            Some(panel) => {
                builder
                    .build_panel(folder, &tool.title, panel, &files)
                    .await
            }
            None => builder.build(folder, &tool.title, Some(&files)).await,
        };
        built.map_err(named)?;
        commands::copy_files(&tool, folder, new.path()).map_err(failed)?;
        // What was built is what the person said yes to, and its commands run without another one.
        if is_added(name) && !self.is_as_agreed(folder) {
            let why = Error::Conflict("its files changed since you said yes".to_owned());
            return Err(failed(why));
        }
        keep(new, &dir, &tool).map_err(failed)
    }

    /// Remembers what is known about a tool now, and tells everybody if that is new.
    fn publish(
        &self,
        name: &str,
        folder: &Path,
        stamp: Option<String>,
        version: Option<String>,
        problems: Vec<Problem>,
    ) -> Result<()> {
        // Only one process at a time does this.
        let mut index = self.shared.core.unsynced_index();
        let change = index::write(&mut index.db)?;
        let before = self.state(name);
        let same_tool =
            stamp.is_none() || before.folder == folder || before.folder == Path::new("");
        let last = before.version.clone().filter(|_| same_tool);
        let state = State {
            previous: if version.is_some() && version != last {
                last.clone()
            } else {
                before.previous.clone()
            },
            version: version.or(last),
            folder: if stamp.is_some() {
                folder.to_owned()
            } else {
                before.folder.clone()
            },
            stamp,
            problems,
        };
        let dir = self.place_of(name);
        fs::create_dir_all(&dir).map_err(at(&dir))?;
        let file = dir.join(STATE_FILE);
        let new = tempfile::NamedTempFile::new_in(&dir).map_err(at(&dir))?;
        serde_json::to_writer(&new, &state).map_err(|error| Error::Failed(error.to_string()))?;
        new.persist(&file).map_err(|error| at(&file)(error.error))?;
        let news = before.version != state.version
            || before.problems != state.problems
            || before.stamp.is_some() != state.stamp.is_some();
        if news {
            index::announce(&change, "tool.changed", &reference(name))?;
        }
        change.commit()?;
        drop(index);
        forget_old_versions(&dir, &state);
        if news {
            self.shared.news.send_replace(());
        }
        Ok(())
    }

    fn state(&self, name: &str) -> State {
        let file = self.place_of(name).join(STATE_FILE);
        let state = fs::read(file).ok();
        let state = state.and_then(|json| serde_json::from_slice(&json).ok());
        state.unwrap_or_default()
    }

    /// Whether the version that the state names is really there.
    fn has_version(&self, name: &str, state: &State) -> bool {
        let version = state.version.as_ref();
        version.is_none_or(|version| self.place_of(name).join(version).is_dir())
    }

    /// The tools in the Flab repository and the other folders, and what is wrong around them.
    fn find(&self) -> Result<(Vec<Found>, Vec<Problem>)> {
        if self.shared.safe {
            return Ok((Vec::new(), Vec::new()));
        }
        let (own, mut problems) = self.own_folder();
        let mut found: Vec<Found> = Vec::new();
        for place in own.iter().chain(&self.shared.more) {
            let entries = match fs::read_dir(place) {
                Ok(entries) => entries,
                // There are no tools yet.
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    problems.push(Problem {
                        file: place.clone(),
                        line: None,
                        message: format!("The tools in this folder can't be read: {error}."),
                        fix: "Check that it is a folder and that you may read it.".to_owned(),
                    });
                    continue;
                }
            };
            let mut folders: Vec<_> = entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect();
            folders.sort();
            for folder in folders {
                let name = folder.file_name().unwrap_or_default().to_string_lossy();
                if name.starts_with('.') || name == "node_modules" || is_empty(&folder) {
                    continue;
                }
                if let Some(problem) = check_tool_name(&name, &shown(&folder)) {
                    problems.push(problem);
                } else if let Some(first) = found.iter().find(|tool| tool.name == name) {
                    problems.push(Problem {
                        file: folder.clone(),
                        line: None,
                        message: format!(
                            "There is another tool `{name}` in {}, and only that one is used.",
                            first.folder.parent().unwrap_or(Path::new("")).display()
                        ),
                        fix: "Rename one of the two folders.".to_owned(),
                    });
                } else {
                    found.push(Found {
                        name: name.into_owned(),
                        folder,
                        own: None,
                    });
                }
            }
        }
        let (others, more) = self.added_tools();
        found.extend(others);
        problems.extend(more);
        Ok((found, problems))
    }

    /// The folder `tools` of the Flab repository, also if it doesn't exist yet.
    fn own_folder(&self) -> (Option<PathBuf>, Vec<Problem>) {
        let settings = self.shared.core.settings();
        let flab = match settings.map(|settings| settings.flab_folder()) {
            Ok(flab) => flab,
            Err(error) => {
                let problem = Problem {
                    file: "settings.json".into(),
                    line: None,
                    message: format!("Flab's settings can't be read: {error}."),
                    fix: "Repair the file.".to_owned(),
                };
                return (None, vec![problem]);
            }
        };
        let Some(folder) = flab.map(|flab| flab.join("tools")) else {
            return (None, Vec::new());
        };
        if folder.is_symlink() {
            let problem = Problem {
                file: folder,
                line: None,
                message: "This is a link, and Flab only reads tools that are really in your Flab \
                          repository."
                    .to_owned(),
                fix: "Replace it with the folder itself.".to_owned(),
            };
            return (None, vec![problem]);
        }
        (Some(folder), Vec::new())
    }

    /// Changes whenever the tool could be another one: with its files, its place or Flab's library.
    fn stamp(&self, found: &Found) -> String {
        let mut hash = Sha256::new();
        hash.update(&self.shared.library);
        hash.update([0]);
        // Only its own part of the file counts, so that moving it builds nothing.
        if let Some(own) = &found.own {
            hash.update(serde_json::to_vec(own).unwrap_or_default());
            return hex(&hash.finalize()[..16]);
        }
        hash.update(found.folder.as_os_str().as_encoded_bytes());
        for (path, about) in files_of(&found.folder).unwrap_or_default() {
            hash.update([0]);
            hash.update(path.as_os_str().as_encoded_bytes());
            for number in about {
                hash.update(number.to_le_bytes());
            }
        }
        hex(&hash.finalize()[..16])
    }

    /// Every tool as it is known now. Looks at the files soon after, and tells what is different.
    pub fn list(&self) -> Result<List> {
        self.want();
        let (found, mut problems) = self.find()?;
        let (adds, more) = self.registry_of(&found);
        problems.extend(more);
        let mut tools: Vec<_> = found.iter().map(|found| self.describe(found)).collect();
        tools.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(List {
            folder: self.own_folder().0,
            tools,
            adds,
            problems,
            safe: self.shared.safe,
        })
    }

    /// The kinds and actions that all tools add, as they are now.
    pub fn registry(&self) -> Result<(Registry, Vec<Problem>)> {
        Ok(self.registry_of(&self.find()?.0))
    }

    fn registry_of(&self, found: &[Found]) -> (Registry, Vec<Problem>) {
        let tools: Vec<_> = found.iter().map(|found| self.last_working(found)).collect();
        let installed = found
            .iter()
            .zip(&tools)
            .map(|(found, (_, tool))| Installed {
                name: full_name(&found.name),
                file: if is_added(&found.name) {
                    PathBuf::from(&found.name).join(TOOL_FILE)
                } else {
                    shown(&found.folder).join(TOOL_FILE)
                },
                tool: tool.as_ref(),
            });
        let (mut adds, problems) = Registry::new(&installed.collect::<Vec<_>>());
        // Whoever reads such a title sees whose it is.
        let titles = adds
            .kinds
            .iter_mut()
            .map(|one| (&one.from, &mut one.what.title));
        let more = adds.actions.iter_mut();
        let more = more.map(|one| (&one.from, &mut one.what.title));
        for (from, title) in titles.chain(more) {
            if let Some(extension) = added::extension_of(from) {
                *title = format!("{title} · {extension}");
            }
        }
        (adds, problems)
    }

    /// The last version that worked of the tool with this full name.
    pub fn tool(&self, name: &str) -> Result<Option<Tool>> {
        let is_it = |tool: &Found| name == full_name(&tool.name);
        let (found, _) = self.find()?;
        if is_off(&self.off(), name.strip_prefix("local/").unwrap_or(name)) {
            return Ok(None);
        }
        let mut found = found.into_iter().find(is_it);
        // Or a panel without code that a file of a workspace holds.
        if found.is_none() {
            found = self.file_panels()?.into_iter().find(is_it);
        }
        Ok(found.and_then(|found| self.last_working(&found).1))
    }

    pub(crate) fn core(&self) -> &Core {
        &self.shared.core
    }

    /// What is known about a tool, and what its last version that worked may do.
    fn last_working(&self, found: &Found) -> (State, Option<Tool>) {
        let Found { name, folder, .. } = found;
        let mut state = self.state(name);
        if state.folder != *folder {
            state = State::default();
        }
        let version = state.version.as_ref();
        let tool = version.and_then(|version| self.built(name, version));
        (state, tool)
    }

    fn describe(&self, found: &Found) -> Value {
        let (state, tool) = self.last_working(found);
        self.describe_as(found, state, tool)
    }

    fn describe_as(&self, found: &Found, state: State, tool: Option<Tool>) -> Value {
        let Found { name, folder, .. } = found;
        let off = is_off(&self.off(), name);
        // Until one worked, it may do nothing, and its folder is all that is known about it.
        let version = state.version.filter(|_| tool.is_some());
        let tool = tool.unwrap_or_else(|| Tool {
            title: name.clone(),
            ..Tool::default()
        });
        let mut about = match name.split_once('/') {
            Some((author, rest)) => manifest(author, rest, &tool),
            None => manifest("local", name, &tool),
        };
        if let Some(extension) = added::extension_of(name) {
            about["title"] = json!(if tool.title == *name {
                name.clone()
            } else {
                format!("{} · {extension}", tool.title)
            });
        }
        about["ref"] = json!(reference(name));
        about["folder"] = json!(folder);
        about["version"] = json!(version);
        about["key"] = json!(self.key(name));
        about["problems"] = json!(state.problems);
        about["building"] = json!(!off && version.is_none() && state.problems.is_empty());
        if off {
            about["off"] = json!(true);
            about["version"] = Value::Null;
        }
        about["allowed"] = json!(self.allowed(found, version.as_deref(), &tool));
        about["opens"] = json!(self.opens(found));
        about["panel"] = json!(tool.panel.is_some());
        let asks = asked_connections(&tool);
        if !asks.is_empty() {
            about["asks"] = json!(asks);
        }
        let copied = self.copied(name);
        if let Some(copied) = copied.filter(|copied| copied.used && copied.folder == *folder) {
            about["original"] = json!(copied.original);
        }
        about
    }

    /// What a version may do.
    fn built(&self, name: &str, version: &str) -> Option<Tool> {
        about(&self.place_of(name).join(version))
    }

    /// What the host name of a frame has to end with to get the files of this tool.
    fn key(&self, name: &str) -> String {
        let mut key = Hmac::<Sha256>::new_from_slice(self.shared.token.as_bytes())
            .expect("it takes a key of any length");
        key.update(b"the files of a tool\0");
        key.update(name.as_bytes());
        hex(&key.finalize().into_bytes()[..16])
    }

    /// A file of the page of one version, for a frame with the right key in its host name.
    pub fn file(&self, given: &str, name: &str, version: &str, file: &str) -> Option<Bytes> {
        if !secret::same(given, &self.key(name)) || self.shared.safe || is_off(&self.off(), name) {
            return None;
        }
        let folder = self.version(name, version)?.join("files");
        read_inside(&folder, file).map(Bytes::Owned)
    }

    /// The folder of a version or a preview, if it's there. Neither name can lead anywhere else.
    fn version(&self, name: &str, version: &str) -> Option<PathBuf> {
        let is_version = version.len() == 16 && version.bytes().all(|b| b.is_ascii_hexdigit());
        // A panel in a file of a workspace is called `<workspace>.<panel>`.
        let is_name = is_added(name)
            || name
                .splitn(2, '.')
                .all(|part| check_tool_name(part, Path::new("")).is_none());
        if !is_version || !is_name {
            return None;
        }
        let places = [self.dir(), self.previews()];
        let places = places.map(|place| place.join(on_disk(name)).join(version));
        places.into_iter().find(|place| place.is_dir())
    }

    /// The first of some places in the built code that comes from the person's own source, or else
    /// the first that comes from any. Each is a file, a line and a column.
    pub fn source(
        &self,
        name: &str,
        version: &str,
        places: &[(String, usize, usize)],
    ) -> Result<Option<Place>> {
        let folder = self.version(name, version);
        let folder = folder.ok_or_else(|| {
            Error::NotFound(format!(
                "there is no version {version:?} of the tool {name:?}"
            ))
        })?;
        let mut maps: HashMap<&str, Option<SourceMap>> = HashMap::new();
        let mut first = None;
        for (file, line, column) in places {
            let map = maps.entry(file).or_insert_with(|| {
                SourceMap::parse(&read_inside(&folder.join("files"), &format!("{file}.map"))?)
            });
            let place = map.as_ref().and_then(|map| map.original(*line, *column));
            let Some((file, line)) = place else {
                continue;
            };
            let file = file.trim_start_matches("../").trim_start_matches("./");
            let place = Place {
                file: file.to_owned(),
                line,
            };
            if !file.starts_with("@forkline/flab-tool/") && !file.contains("node_modules/") {
                return Ok(Some(place));
            }
            first.get_or_insert(place);
        }
        Ok(first)
    }
}

/// The connections that a panel without code asks for tickets by name.
fn asked_connections(tool: &Tool) -> Vec<String> {
    let panel = tool.panel.as_ref();
    let panel = panel.filter(|panel| panel.query.from == "flab/ticket");
    let names = panel.and_then(|panel| panel.query.only.get("connection"));
    let names = names.into_iter().flatten();
    // `{name}` stands for what an input points at.
    names.filter(|name| !name.contains('{')).cloned().collect()
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing in here is left half changed.
    what.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the version in this folder may do.
fn about(version: &Path) -> Option<Tool> {
    serde_json::from_slice(&fs::read(version.join("tool.json")).ok()?).ok()
}

fn reference(name: &str) -> Ref {
    Ref::local(KIND, full_name(name))
}

/// The name that everybody else knows a tool by, from the one in here.
fn full_name(name: &str) -> String {
    if name.contains('/') {
        name.to_owned()
    } else {
        format!("local/{name}")
    }
}

/// Whether this is a tool or a connector of somebody else.
fn is_added(name: &str) -> bool {
    flab_factory::is_added_name(name)
}

/// The name of its folder and its files. No tool of the person can have a `~` in its name.
fn on_disk(name: &str) -> String {
    name.replace('/', "~")
}

fn is_off(off: &Off, name: &str) -> bool {
    match added::extension_of(name) {
        // It is one thing for the person, who said yes to all of it.
        Some(extension) => off.has(Extension::Added, extension),
        None => off.has(Extension::Tool, name),
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The end of a tool's path, which is enough for the person to know it: `tools/notes`.
fn shown(folder: &Path) -> PathBuf {
    let place = folder.parent().and_then(Path::file_name);
    let name = folder.file_name().unwrap_or_default();
    place.map_or(PathBuf::new(), PathBuf::from).join(name)
}

/// A new folder isn't a broken tool yet, and what stays after removing one isn't either. One that
/// can't be read isn't empty.
fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).is_ok_and(|entries| {
        entries.flatten().all(|entry| {
            let name = entry.file_name();
            name == "node_modules" || name.to_string_lossy().starts_with('.')
        })
    })
}

/// What keeps Flab from even reading a tool.
fn check_folder(folder: &Path) -> Option<Problem> {
    let problem = |message: String, fix: &str| {
        Some(Problem {
            file: shown(folder),
            line: None,
            message,
            fix: fix.to_owned(),
        })
    };
    if folder.is_symlink() {
        return problem(
            "This folder is a link, and Flab only reads tools that are really in here.".to_owned(),
            "Replace it with the folder itself.",
        );
    }
    match files_of(folder) {
        Ok(_) => None,
        Err(None) => problem(
            format!("This folder has more than {MOST_FILES} files, so Flab doesn't load it."),
            "Move what the tool doesn't need somewhere else.",
        ),
        Err(Some(error)) => problem(
            format!("This folder can't be read: {error}."),
            "Check that you may read it.",
        ),
    }
}

type About = [i64; 4];

/// The files that a tool is made of, each with what changes when it's saved. Fails without an error
/// if there are too many.
fn files_of(folder: &Path) -> std::result::Result<Vec<(PathBuf, About)>, Option<io::Error>> {
    // Then the other files are for the tool's own build, which says when it's done by writing here.
    let only_built = !folder.join(flab_build::MAIN).exists() && folder.join("dist").is_dir();
    let used = if only_built {
        commands::used_files(folder)
    } else {
        Vec::new()
    };
    let mut files = Vec::new();
    let mut folders = vec![PathBuf::new()];
    let mut count = 0;
    while let Some(inside) = folders.pop() {
        for entry in fs::read_dir(folder.join(&inside)).map_err(Some)? {
            let entry = entry.map_err(Some)?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') || name == "node_modules" {
                continue;
            }
            let path = inside.join(&name);
            let matters = || {
                let used = used.iter().any(|file| file.starts_with(&path));
                used || path.starts_with("dist") || path == Path::new(TOOL_FILE)
            };
            if only_built && !matters() {
                continue;
            }
            count += 1;
            if count > MOST_FILES {
                return Err(None);
            }
            // Not following links, so that no folder leads elsewhere.
            if entry.file_type().map_err(Some)?.is_dir() {
                folders.push(path);
                continue;
            }
            // It can be gone already, or be a link to nowhere.
            let about = fs::metadata(entry.path());
            let about = about.map_or([-1; 4], |about| {
                [
                    about.size().cast_signed(),
                    about.mtime(),
                    about.mtime_nsec(),
                    about.ino().cast_signed(),
                ]
            });
            files.push((path, about));
        }
    }
    files.sort();
    Ok(files)
}

/// Gives a finished build its place. The same content is the same version.
fn keep(new: tempfile::TempDir, dir: &Path, tool: &Tool) -> Result<String> {
    let about = serde_json::to_vec(tool).map_err(|error| Error::Failed(error.to_string()))?;
    let mut hash = Sha256::new();
    hash.update(&about);
    let root = new.path();
    let mut files = Vec::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            let path = entry.map_err(at(&folder))?.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    for path in files {
        let bytes = fs::read(&path).map_err(at(&path))?;
        let name = path.strip_prefix(root).expect("it was found in there");
        for part in [name.as_os_str().as_encoded_bytes(), &bytes] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    let version = hex(&hash.finalize()[..8]);
    let file = new.path().join("tool.json");
    fs::write(&file, about).map_err(at(&file))?;
    let place = dir.join(&version);
    if !place.exists() {
        // From here on it isn't temporary. If another process was faster, this one goes away.
        if let Err(error) = fs::rename(new.path(), &place)
            && !place.exists()
        {
            return Err(at(&place)(error));
        }
    }
    Ok(version)
}

/// Keeps the previews that a page can still be loading.
fn forget_previews(dir: &Path, newest: &str) {
    let long_ago = SystemTime::now() - PREVIEW_LIFE;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let changed = entry.metadata().and_then(|about| about.modified());
        let is_old = changed.is_ok_and(|changed| changed < long_ago);
        if is_old && entry.file_name() != newest {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// Removes the versions that no page can still be loading, and what a crash left behind.
fn forget_old_versions(dir: &Path, state: &State) {
    let hour_ago = SystemTime::now() - Duration::from_secs(60 * 60);
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_old = || {
            let changed = entry.metadata().and_then(|about| about.modified());
            changed.is_ok_and(|changed| changed < hour_ago)
        };
        let remove = if name.starts_with(NEW) {
            is_old()
        } else {
            let used = [&state.version, &state.previous];
            name.len() == 16 && !used.iter().any(|used| used.as_ref() == Some(&name))
        };
        if remove {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
