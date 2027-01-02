//! Flab without a UI: work items, runs and their history. See `docs/architecture.md`.
//!
//! [`Core`] has every operation. [`http`] offers them to other programs. Nothing that has to last is
//! only in memory, so several processes can use the same data folder at once, such as `flab serve` and
//! `flab run`:
//!
//! ```text
//! settings.json     where things are on this machine, written by you. The Setup page sets single
//!                   values after you saw the difference. See [`ready`]
//! flab.db            an index of the work items and the runs, and before an upgrade a copy of it
//! token             what a program needs to use the API
//! engine-checks.json  what each engine said when somebody had Flab try it. See [`ready`]
//! engine-check-*/     where an engine works while it is tried or asked about itself, and gone
//!                   afterwards
//! first-steps-closed  there if the person doesn't want "First steps" any more
//! app/              what Flab's own window keeps. See `docs/decisions/0108-the-desktop-app.md`.
//!                   `menu.log` there says what went wrong when Flab was started from the menu
//! serving/          the ports that Flab is served on
//! work/<id>.jsonl   everything about one work item, a line for each change
//! notes/<id>.jsonl  the notes of a goal, with every version. See [`notes`]
//! entries.db        an index of the entries of conversations
//! runs/<id>/        everything about one run. The runner writes it.
//! conversations/<id>/  everything about one conversation. See `flab_runner::talk`
//! drafts/           what somebody types into a file of the Flab repository, before they save it
//! looks/<id>/       a branch from elsewhere that somebody looked at, for a day. See [`branches`]
//! records/          what tools share, a file for each thing. See [`records`]
//! journal/          what tools told each other, and which actions were asked for. See [`journal`]
//! stored/           what each tool keeps for itself. See [`stored`]
//! tools/<name>/     what Flab built from the tools in your Flab repository
//! previews/<name>/  tools that aren't saved yet
//! asked/<id>/       what an agent that makes a tool starts from
//! copies/           which of your tools take the place of one of Flab's
//! off.json          what the person turned off on this computer
//! attention.json    what the person did with each conversation. See [`Attention`]
//! chosen-modes.json  the mode that the person chose last for each engine
//! added/            extensions of others: their files, and what the person said yes to
//! extensions.yaml   those that come from a folder of this computer
//! approvals/        the commands and links of tools, and the connections, that a person allowed
//! running/          a folder for each command of a tool, as long as it runs
//! ```

pub mod actions;
mod agent;
mod along;
mod attention;
pub mod automations;
pub mod blocks;
mod branches;
mod changes;
mod chosen_modes;
mod conversations;
mod day;
mod definition_guide;
mod definitions;
pub mod desktop;
mod editor;
pub mod elsewhere;
mod end_of_day;
pub mod engine_models;
mod entries;
mod error;
mod files;
mod folder;
mod goal;
pub mod http;
mod index;
pub mod interface;
pub mod journal;
mod lines;
mod looking;
mod map;
pub mod model;
mod next;
mod note_agents;
mod notes;
mod off;
mod outdated;
mod outward;
mod page_look;
mod pictures;
pub mod places;
mod preparing;
pub mod private;
mod product_notes;
#[cfg(test)]
mod program;
mod query;
pub mod queue;
pub mod ready;
pub mod records;
mod removal;
pub mod repository;
mod runner;
mod search;
mod secret;
mod sentence;
mod serving;
mod sign_in;
pub mod stored;
pub mod telling;
pub mod terminals;
mod there;
pub mod tickets;
pub mod tools;
mod when;
mod work;
mod work_file;
mod works_on;

use std::collections::BTreeMap;
use std::collections::HashSet;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::ops::{Deref, DerefMut};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use flab_factory::Limits;
use flab_runner::asker::{Asker, Who, Worker};
use flab_runner::run::{self, Request, RunResult, State};
use jiff::Timestamp;
use serde::Deserialize;
use tokio::sync::watch;

pub use agent::{Agent, Part, TalkAgent};
pub use along::{Along, LeftOut, NewAlong, cards};
pub use attention::{Attended, Attention, Done, Fact, Later};
pub use branches::{Look, NewLook, NewOf, TicketOf};
pub use changes::Change;
pub use conversations::{
    BeginsElsewhere, BeginsHere, ChangeConversation, ChoosePreparing, Chosen, Conversation,
    ConversationFilter, ConversationSummary, Conversations, Details, EngineAbout, Engines, GoAside,
    GoBack, Named, NewBranch, NewConversation, NewMessage, NewPlace, Reply, RepositoryStarts, Stop,
    StopAgent, Stopping, UndoBack, Waiting, Where, may_talk, state_name,
};
pub use day::{Day, DayFile};
pub use definition_guide::DEFINITIONS;
pub use editor::{Editor, Editors, Opened};
pub use end_of_day::{
    EndOfDay, Finish, FinishState, Own, OwnDay, OwnPlace, OwnTime, Press, SetOwn, Start,
};
pub use entries::{EntryFilter, News, Page, Part as EntryPart};
pub use error::{Error, Result};
pub use files::FileFilter;
pub use flab_runner::remove::Left;
use goal::GoalStart;
pub use looking::{Looking, NewLooking};
pub use next::{
    ASK_FOR_NOTE, ASK_FOR_SUMMARY, Asked, From as NextFrom, InCopy, Made, Make, NewNext,
    NewSummary, NextLook, Summary as NextSummary,
};
use note_agents::NotesFor;
pub use note_agents::{NewNotes, NewNotesLook, NoteLine, NotesBefore, NotesThen};
pub use notes::{ChangeNotes, Notes, NotesFilter, Version, WRITES, may_write};
pub use off::{Extension, Off};
pub use outward::{
    Check, Checks, Comment, GitLook, HookAbout, NewChecks, NewCommitPress, NewFailures, NewGitLook,
    NewPullRequest, NewPush, PullRequest, RemoteAbout, Seen, Step, StepKind, StepState,
};
pub use page_look::{LOOK, LOOK_BROWSER, LookAt, LookedAt};
pub use preparing::Preparing;
pub use product_notes::{NoteList, NoteShown, NoteSummary};
pub use query::{Answer, Moment, Row};
pub use removal::{CopyChange, CopyRemoved, LeftOver, Loses, LosesCopy, Removal, Sure};
pub use search::{Found, FoundIn, Hit, Piece, SearchFilter};
pub use sentence::Understood;
pub use serving::Serving;
pub use sign_in::{Key, LINK_LIFE, Link};
pub use when::When;
pub use work::{ChangeWork, Due, NewWork, WorkFilter};

use definitions::Settings;
use entries::{Entries, Followed};
use error::at;
use folder::{Limit, Origin, WorkThen};
use index::Index;
use model::{Changes, Content, Product, Ref, Run, Summary};
use search::Search;

/// How long an engine may take for one turn, in seconds.
const TURN_TIMEOUT: u64 = 60 * 60;
/// How long each command may take, in seconds.
const COMMAND_TIMEOUT: u64 = 30 * 60;

/// The search index, once it is open.
struct MappedMutexGuard<'a, T>(MutexGuard<'a, Option<T>>);

impl<T> Deref for MappedMutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.0.as_ref().expect("it was opened")
    }
}

impl<T> DerefMut for MappedMutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.0.as_mut().expect("it was opened")
    }
}

/// Every operation, for whoever asks: a person, a tool or an agent.
#[derive(Clone)]
pub struct Core {
    shared: Arc<Shared>,
}

struct Shared {
    data: PathBuf,
    runner: Vec<OsString>,
    /// Engines that are installed on this computer. One in the settings with the same name wins.
    found: BTreeMap<String, Vec<String>>,
    index: Mutex<Index>,
    /// Not the same lock, because it is used many times a second while somebody follows.
    entries: Mutex<Entries>,
    /// Opened when somebody searches or asks for sizes, which most commands don't.
    search: Mutex<Option<Search>>,
    /// The conversations whose removal somebody pressed and that is being done.
    pressed: Mutex<HashSet<String>>,
    /// The engines that are being asked something right now, by name.
    busy_engines: Mutex<HashSet<String>>,
    /// What engines are being asked about themselves, by their command.
    asking_about: Mutex<conversations::AskingAbout>,
    /// The removals that failed when Flab tried to finish them.
    retries: Mutex<removal::Retries>,
    followed: Mutex<Followed>,
    /// Somebody follows a conversation that nobody followed before.
    follows: watch::Sender<()>,
    /// Held while a run of a branch from elsewhere is started.
    checking: tokio::sync::Mutex<()>,
    /// Held while a folder dialog is open.
    choosing: Arc<tokio::sync::Mutex<()>>,
    /// What the pages that are open here say that the person looks at.
    looking: Mutex<Looking>,
}

/// Which runs to list. Without a filter, all of them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub product: Option<String>,
    /// The id of a work item.
    pub work: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewRun {
    /// The id of a work item. Otherwise `text` creates one.
    pub work: Option<String>,
    pub text: Option<String>,
    /// By default, the one of the work item.
    pub product: Option<String>,
    /// `name` or `name@commit`. By default, the one that the product names.
    pub factory: Option<String>,
    /// Where to start from, by default the `HEAD` of the product's repository.
    pub commit: Option<String>,
    /// Limits for this run alone. Each one that is given takes the place of the factory's.
    pub limits: Option<NewLimits>,
    /// The branch from elsewhere that a person looked at, instead of `work`, `text` and `commit`. Then
    /// the factory is [`branches::FACTORY`] by default, and not the one of the product.
    pub of: Option<NewOf>,
    /// Any text that is new for each run a person wants. Asking twice with the same key starts one
    /// run, so a client that got no reply can safely ask again.
    pub key: Option<String>,
    /// About the notes of the product.
    pub notes: NewNotes,
}

/// In the words of `factory.yaml`, such as `cost: 10 USD` and `time: 2h`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewLimits {
    pub cost: Option<String>,
    pub tokens: Option<u64>,
    pub time: Option<String>,
    pub visits: Option<u64>,
}

impl NewLimits {
    fn read(&self) -> Result<Limits> {
        let given = [
            ("cost", self.cost.clone()),
            ("tokens", self.tokens.map(|count| count.to_string())),
            ("time", self.time.clone()),
            ("visits", self.visits.map(|count| count.to_string())),
        ];
        let given: Vec<_> = given
            .into_iter()
            .filter_map(|(name, value)| Some((name, value?)))
            .collect();
        flab_factory::parse_limits(&given).map_err(Error::Invalid)
    }

    /// Those that are given take the place of the others.
    fn apply(given: &Limits, to: &mut Limits) {
        to.cost = given.cost.clone().or(to.cost.take());
        to.tokens = given.tokens.or(to.tokens);
        to.time = given.time.or(to.time);
        to.visits = given.visits.or(to.visits);
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAnswer {
    /// The id of the question, so that a late answer can't end up at another one.
    pub question: u32,
    /// One of its options.
    pub answer: String,
    /// Something to tell the next worker.
    pub message: Option<String>,
}

enum Begun {
    New(Box<Run>),
    /// The id of the run that an earlier request with the same key started.
    Before(String),
}

/// The variable that names the data folder.
pub const DATA_DIR: &str = "FLAB_DATA_DIR";

/// `$FLAB_DATA_DIR`, or `flab` in the user's data folder.
pub fn data_dir() -> Result<PathBuf> {
    let full = |name| {
        let path = env::var_os(name).map(PathBuf::from);
        path.filter(|path| path.is_absolute())
    };
    if let Some(chosen) = env::var_os(DATA_DIR).filter(|chosen| !chosen.is_empty()) {
        return std::path::absolute(&chosen).map_err(at(Path::new(&chosen)));
    }
    full("XDG_DATA_HOME")
        .or_else(|| Some(full("HOME")?.join(".local/share")))
        .map(|data| data.join("flab"))
        .ok_or_else(|| Error::Failed("set FLAB_DATA_DIR or HOME to a full path".to_owned()))
}

impl Core {
    /// Opens the data folder, creating it if needed. `runner` is the command that works on a run. It
    /// gets `resume <folder>`, or `answer <folder> <question> <answer>` with the message on stdin.
    /// After that comes `--by <asker>`, as JSON, unless this is the start of the run.
    ///
    /// Starts nothing: a run without a runner stays as it is until someone resumes it.
    pub fn open(data: &Path, runner: Vec<OsString>) -> Result<Self> {
        Self::open_with(data, runner, BTreeMap::new())
    }

    /// As [`Self::open`], with the engines that were found on this computer.
    pub fn open_with(
        data: &Path,
        runner: Vec<OsString>,
        found: BTreeMap<String, Vec<String>>,
    ) -> Result<Self> {
        let mut private = DirBuilder::new();
        private.recursive(true).mode(0o700);
        private.create(data).map_err(at(data))?;
        // Everything is in here, so this one check keeps other users out.
        let mode = fs::metadata(data).map_err(at(data))?.permissions().mode();
        if mode & 0o077 != 0 {
            let data = data.display();
            return Err(Error::Failed(format!(
                "other users can open {data}. Close it with: chmod 700 '{data}'"
            )));
        }
        let data = data.canonicalize().map_err(at(data))?;
        let index = Index::open(&data.join("flab.db"))?;
        let entries = Entries::open(&data.join("entries.db"))?;
        Ok(Self {
            shared: Arc::new(Shared {
                data,
                runner,
                found,
                index: Mutex::new(index),
                entries: Mutex::new(entries),
                search: Mutex::default(),
                pressed: Mutex::default(),
                busy_engines: Mutex::default(),
                asking_about: Mutex::default(),
                retries: Mutex::default(),
                followed: Mutex::default(),
                follows: watch::Sender::new(()),
                checking: tokio::sync::Mutex::default(),
                choosing: Arc::default(),
                looking: Mutex::default(),
            }),
        })
    }

    pub fn data(&self) -> &Path {
        &self.shared.data
    }

    /// The folder of a run, which holds everything about it.
    pub fn folder(&self, run: &str) -> Result<PathBuf> {
        // Only a name that was found in the folder is used as a path.
        if self.index()?.has_run(run)? {
            Ok(self.runs_dir().join(run))
        } else {
            Err(Error::NotFound(format!("there is no run {run:?}")))
        }
    }

    /// The run or the conversation that this folder belongs to, in words, if it is one of this data
    /// folder.
    pub fn work_in(&self, dir: &OsStr) -> Option<String> {
        let dir = Path::new(dir).canonicalize().ok()?;
        let all = [
            ("run", self.runs_dir()),
            ("conversation", self.conversations_dir()),
        ];
        all.into_iter().find_map(|(what, all)| {
            let name = dir.strip_prefix(all).ok()?.to_str()?;
            (!name.is_empty()).then(|| format!("{what} {name}"))
        })
    }

    fn runs_dir(&self) -> PathBuf {
        self.data().join("runs")
    }

    fn work_dir(&self) -> PathBuf {
        self.data().join("work")
    }

    fn pressed<T>(&self, work: impl FnOnce(&mut HashSet<String>) -> T) -> T {
        work(
            &mut self
                .shared
                .pressed
                .lock()
                .expect("nobody panics while it is held"),
        )
    }

    /// The index, brought up to date with the files.
    fn index(&self) -> Result<MutexGuard<'_, Index>> {
        let mut index = self.unsynced_index();
        index.sync()?;
        let gone = std::mem::take(&mut index.gone);
        if !gone.is_empty() {
            self.entry_index()?.forget(&gone)?;
        }
        Ok(index)
    }

    fn entry_index(&self) -> Result<MutexGuard<'_, Entries>> {
        let entries = self.shared.entries.lock();
        Ok(entries.unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    fn search_index(&self) -> Result<MappedMutexGuard<'_, Search>> {
        let search = self.shared.search.lock();
        let mut search = search.unwrap_or_else(|poisoned| poisoned.into_inner());
        if search.is_none() {
            *search = Some(Search::open(&self.data().join("search.db"))?);
        }
        Ok(MappedMutexGuard(search))
    }

    fn busy_engines(&self) -> MutexGuard<'_, HashSet<String>> {
        let busy = self.shared.busy_engines.lock();
        busy.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn followed(&self) -> MutexGuard<'_, Followed> {
        let followed = self.shared.followed.lock();
        followed.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// For what has nothing to do with work items or runs.
    fn unsynced_index(&self) -> MutexGuard<'_, Index> {
        let index = self.shared.index.lock();
        // A panic can't leave it half changed, because an open transaction is rolled back.
        index.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn settings(&self) -> Result<Settings> {
        let mut settings = Settings::load(&self.data().join("settings.json"))?;
        for (name, command) in &self.shared.found {
            settings
                .engines
                .entry(name.clone())
                .or_insert_with(|| command.clone());
        }
        Ok(settings)
    }

    /// The Flab repository, if this machine has one.
    pub fn flab_folder(&self) -> Result<Option<PathBuf>> {
        Ok(self.settings()?.flab_folder())
    }

    /// In order of their names. One with mistakes in its file is there too, with its problems.
    pub fn list_products(&self) -> Result<Vec<Product>> {
        let settings = self.settings()?;
        let names = settings.products()?;
        names
            .iter()
            .map(|name| self.describe(&settings, name))
            .collect()
    }

    pub fn product(&self, name: &str) -> Result<Product> {
        let settings = self.settings()?;
        match settings.product(name) {
            // Mistakes in its file are part of the answer.
            Err(error) if !settings.products()?.iter().any(|known| known == name) => Err(error),
            _ => self.describe(&settings, name),
        }
    }

    fn describe(&self, settings: &Settings, name: &str) -> Result<Product> {
        let mut problems = Vec::new();
        let mut keep = |error: Error| problems.push(error.to_string());
        let product = settings.product(name).map_err(&mut keep).ok();
        let repository = product.as_ref().and_then(|product| {
            let repository = settings.repository_of(product);
            repository.map_err(&mut keep).ok()
        });
        let is_there = repository.is_some_and(Path::is_dir);
        if let Some(missing) = repository.filter(|_| !is_there) {
            problems.push(format!("there is no folder {}", missing.display()));
        }
        let runs = self.index()?.runs(Some(name), None)?;
        Ok(Product {
            reference: Ref::product(name),
            name: name.to_owned(),
            factory: product
                .and_then(|product| product.factory)
                .map(|version| format!("{}@{}", version.factory, version.commit)),
            repository_known: is_there,
            problems,
            runs: runs.into_iter().map(|run| run.reference).collect(),
        })
    }

    /// The newest first.
    pub fn list_runs(&self, filter: &Filter) -> Result<Vec<Summary>> {
        let (product, work) = (filter.product.as_deref(), filter.work.as_deref());
        let mut runs = self.index()?.runs(product, work)?;
        let places = self.places()?;
        for run in &mut runs {
            run.repository = places.of_run(run.product.as_deref(), run.of.as_ref());
        }
        Ok(runs)
    }

    pub fn run(&self, id: &str) -> Result<Run> {
        let mut run = folder::read(&self.folder(id)?, id).run;
        let summary = &run.summary;
        run.summary.repository = self
            .places()?
            .of_run(summary.product.as_deref(), summary.of.as_ref());
        for agent in run.visits.iter_mut().flat_map(|visit| &mut visit.agents) {
            agent.repository.clone_from(&run.summary.repository);
        }
        Ok(run)
    }

    /// Reads at most `limit` bytes of some evidence, given the id in its reference:
    /// `<run>/<attempt>/<name>`.
    pub fn evidence(&self, id: &str, offset: u64, limit: u64) -> Result<Content> {
        let (run, _) = id.split_once('/').unwrap_or((id, ""));
        if self.index()?.has_conversation(run)? {
            return self.long(id, offset, limit);
        }
        self.content(run, id, offset, limit)
    }

    /// The same, of runs only: for whoever may read evidence and no conversations. The answer for a
    /// conversation is the one for something that isn't there.
    pub fn evidence_of_run(&self, id: &str, offset: u64, limit: u64) -> Result<Content> {
        let (run, _) = id.split_once('/').unwrap_or((id, ""));
        if !self.index()?.has_run(run)? {
            return Err(Error::NotFound(format!(
                "there is no run {run:?}. Evidence of a conversation also needs flab/conversation"
            )));
        }
        self.content(run, id, offset, limit)
    }

    fn content(&self, run: &str, id: &str, offset: u64, limit: u64) -> Result<Content> {
        let limit = Limit {
            bytes: limit,
            lines: usize::MAX,
        };
        folder::content(&self.folder(run)?, run, id, offset, limit)
    }

    /// What changed after a cursor. Without one, only says where to go on from.
    pub fn changes(&self, after: Option<&str>) -> Result<Changes> {
        self.index()?.changes(after)
    }

    /// Starts a run and returns once its runner works on it.
    pub async fn start(&self, new: NewRun, by: Asker) -> Result<Run> {
        may_change(&by)?;
        if let Some(of) = new.of.clone() {
            return self.start_of(new, &of, by).await;
        }
        if !new.notes.ticked.is_empty() && by.who != Who::Person {
            let message = "only you can tick a note, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let existing = match &new.key {
            Some(key) => self.index()?.run_of(key)?,
            None => None,
        };
        if let Some(existing) = existing {
            return self.same_run(&existing, &new);
        }

        let mut goal_of = None;
        let mut put = Vec::new();
        let work = match (&new.work, &new.text) {
            (Some(id), None) => {
                let work = self.work(id)?;
                goal_of = Some(work.clone());
                put.clone_from(&work.product_notes);
                if run::title(&work.text).is_empty() {
                    let message = format!("the text of work item {id} can't be read");
                    return Err(Error::Invalid(message));
                }
                WorkThen::from(work)
            }
            (None, Some(text)) => WorkThen {
                reference: Ref::work(&new_id()?),
                title: work::title(text)?.to_owned(),
                text: text.clone(),
                product: new.product.clone(),
                created: Timestamp::now(),
                created_by: Some(by.clone()),
                source: None,
            },
            _ => {
                let message = "give either `work`, the id of a work item, or `text` for a new one";
                return Err(Error::Invalid(message.to_owned()));
            }
        };
        // Before anything is read, so that a mistake in them is said first.
        let limits = new.limits.as_ref().map(NewLimits::read).transpose()?;
        let product = new.product.as_ref().or(work.product.as_ref());
        let product = product.ok_or_else(|| Error::Invalid("choose a `product`".to_owned()))?;

        let settings = self.settings()?;
        let product = settings.product(product)?;
        let repository = settings.repository_of(&product)?.to_owned();
        let (mut factory, factory_commit) =
            settings.factory(new.factory.as_deref(), &product).await?;
        if let Some(limits) = &limits {
            NewLimits::apply(limits, &mut factory.limits);
        }
        let mut commit = new.commit.clone().unwrap_or_else(|| "HEAD".to_owned());
        let said = format!("{}\n{}", work.title, work.text);
        let mut goal = None;
        if let Some(work) = &goal_of {
            let starts = GoalStart {
                folder: &repository,
                repositories: &product.repositories,
                commit: &commit,
                is_stranger: None,
            };
            let (of, at) = self.goal_for_workers(work, &starts).await?;
            (goal, commit) = (of, at.unwrap_or(commit));
        }
        // Without an agent, nobody would read them.
        let notes = match factory.has_agents() {
            false => None,
            true => {
                self.notes_for_workers(&NotesFor {
                    product: &product,
                    repository: product.repositories.first().map_or("", String::as_str),
                    folder: Some(&repository),
                    commit: &commit,
                    copy: None,
                    text: &said,
                    item: &put,
                    changed: &[],
                    wanted: &new.notes,
                    is_stranger: None,
                })
                .await?
            }
        };
        let notes = match notes {
            Some((then, text, at)) => {
                commit = at.unwrap_or(commit);
                Some((then, text))
            }
            None => None,
        };
        let (notes_then, notes) = notes.unzip();
        let request = Request {
            prepare: self.preparation(&product, &repository)?,
            factory,
            checks: product.checks.clone(),
            repository,
            commit,
            notes,
            work_item: work::for_workers(&work)?,
            goal: goal.as_ref().map(|goal| goal.text.clone()),
            engines: settings.engines,
            turn_timeout_seconds: TURN_TIMEOUT,
            command_timeout_seconds: COMMAND_TIMEOUT,
            allowed_commands: Vec::new(),
            continue_counts_all_stages: true,
            is_fetched: false,
        };

        let origin = Origin {
            goal,
            notes: notes_then,
            work: Some(work),
            product: Some(product.name),
            tool: None,
            of: None,
            stranger: None,
            factory_commit,
            created: Timestamp::now(),
            started_by: Some(by),
            key: new.key.clone(),
        };
        match self.begin(request, &origin, None).await? {
            Begun::New(run) => Ok(*run),
            Begun::Before(id) => self.same_run(&id, &new),
        }
    }

    /// Prepares a run and starts it, unless there is one with the same key. With `fetched`, its commit
    /// is in that repository, which the run takes.
    async fn begin(
        &self,
        request: Request,
        origin: &Origin,
        fetched: Option<&Path>,
    ) -> Result<Begun> {
        // Prepared out of sight, so that a run is either complete or not there at all.
        let runs = self.runs_dir();
        let hidden = tempfile::Builder::new().prefix(".new-").tempdir_in(&runs);
        let hidden = hidden.map_err(at(&runs))?;
        let prepared = hidden.path().join("run");
        run::create_from(request, &prepared, fetched).await?;
        origin.save(&prepared)?;
        let id = new_id()?;
        let key = origin.key.as_deref();
        let added = self.index()?.add_run(&id, &prepared, key)?;
        if added != id {
            return Ok(Begun::Before(added));
        }
        match self.launch(&id, &["resume"], "").await {
            Ok(run) => Ok(Begun::New(Box::new(run))),
            Err(error) => Err(Error::Failed(format!(
                "run {id} was created, but not started: {error}"
            ))),
        }
    }

    /// This program itself, for a check that needs it.
    fn program(&self) -> Option<&Path> {
        self.shared.runner.first().map(Path::new)
    }

    /// This program as a command for a shell, or its name if Flab doesn't know where it is.
    pub(crate) fn program_in_shell(&self) -> String {
        match self.program().and_then(Path::to_str) {
            Some(program) => format!("'{}'", program.replace('\'', r"'\''")),
            None => "flab".to_owned(),
        }
    }

    /// The run that an earlier request with the same key started.
    fn same_run(&self, id: &str, new: &NewRun) -> Result<Run> {
        let run = self.run(id)?;
        // As it was then. The item may have changed since, and the request is still the same.
        let work = Origin::load(&self.folder(id)?).ok();
        let work = work.and_then(|origin| origin.work);
        let same = |wanted: &Option<String>, actual: Option<&String>| {
            wanted.is_none() || wanted.as_ref() == actual
        };
        let same_limits = match new.limits.as_ref().map(NewLimits::read).transpose()? {
            Some(wanted) => {
                let mut limits = Request::load(&self.folder(id)?)?.factory.limits;
                let before = limits.clone();
                NewLimits::apply(&wanted, &mut limits);
                limits == before
            }
            None => true,
        };
        if same_limits
            && same(&new.text, work.as_ref().map(|work| &work.text))
            && same(&new.work, work.as_ref().map(|work| &work.reference.id))
            && same(&new.product, run.summary.product.as_ref())
        {
            Ok(run)
        } else {
            let message =
                format!("the key was already used for run {id}, which is a different one");
            Err(Error::Conflict(message))
        }
    }

    /// Answers the question that a run waits for, and returns once a runner works on.
    pub async fn answer(&self, id: &str, new: NewAnswer, by: &Asker) -> Result<Run> {
        may_change(by)?;
        self.may_go_on(id, by)?;
        // The runner checks this again. Here it explains a mistake without starting one.
        run::check_answer(&self.folder(id)?, new.question, &new.answer)?;
        let question = new.question.to_string();
        let args = ["answer", &question, &new.answer, "--by", &json(by)];
        let message = new.message.unwrap_or_default();
        self.launch(id, &args, &message).await
    }

    /// Continues a run that has no runner although it has work to do.
    pub async fn resume(&self, id: &str, by: &Asker) -> Result<Run> {
        may_change(by)?;
        self.may_go_on(id, by)?;
        let reason = match run::inspect(&self.folder(id)?)?.state {
            State::Queued | State::Unknown => {
                return self.launch(id, &["resume", "--by", &json(by)], "").await;
            }
            State::Running => "is already running",
            State::Waiting { .. } => "waits for an answer",
            State::Finished { .. } => "has already ended",
        };
        Err(Error::Conflict(format!("run {id} {reason}")))
    }

    /// Asks a run to stop, and returns once it did.
    ///
    /// Whoever holds the run does that: its runner if there is one, and otherwise this process.
    pub async fn cancel(&self, id: &str, by: &Asker) -> Result<Run> {
        may_change(by)?;
        let folder = self.folder(id)?;
        let already_ended = |state: &State| matches!(state, State::Finished { result, .. } if *result != RunResult::Cancelled);
        if already_ended(&run::inspect(&folder)?.state) {
            return Err(Error::Conflict(format!("run {id} has already ended")));
        }
        run::cancel(&folder, by).await?;
        self.run(id)
    }

    async fn launch(&self, id: &str, args: &[&str], input: &str) -> Result<Run> {
        let folder = self.folder(id)?;
        runner::launch(&self.shared.runner, &folder, args, input).await?;
        self.run(id)
    }
}

/// Every operation that changes something asks this first, whichever way the request came in. By
/// default, an agent in a run only reads, and only through [`Agent`].
fn may_change(by: &Asker) -> Result<()> {
    match by.who {
        Who::Agent(Worker::Turn(_)) => Err(Error::NotAllowed(
            "an agent in a run can only read what belongs to its own run".to_owned(),
        )),
        // What it can write has operations of its own: see `goal`.
        Who::Agent(Worker::Conversation { .. }) => Err(Error::NotAllowed(
            "an agent in a conversation can only use the operations that Flab gives it".to_owned(),
        )),
        Who::Person | Who::Tool { .. } | Who::Account | Who::Flab => Ok(()),
    }
}

fn json(by: &Asker) -> String {
    serde_json::to_string(by).expect("it is valid JSON")
}

/// Eight characters that are easy to read and type. There are 2^40 of them.
fn new_id() -> Result<String> {
    const LETTERS: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
    let letter = |byte: u8| LETTERS[usize::from(byte % 32)] as char;
    Ok(random::<8>()?.into_iter().map(letter).collect())
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|error| Error::Failed(format!("no random numbers: {error}")))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use flab_runner::asker::{Through, Turn};

    use super::*;

    #[tokio::test]
    async fn an_agent_changes_nothing_whichever_way_it_asks() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        let turn = Turn {
            run: "abc".into(),
            stage: "build".into(),
            visit: 1,
            attempt: 1,
        };
        let talks = Worker::Conversation {
            conversation: "abc".into(),
        };
        let ways = [Through::Mcp, Through::Api, Through::Command, Through::Page];
        let ways = ways.into_iter().flat_map(|through| {
            [Worker::Turn(turn.clone()), talks.clone()].map(|worker| (worker, through))
        });
        for (worker, through) in ways {
            let agent = Asker {
                who: Who::Agent(worker),
                through: Some(through),
            };
            let answer = NewAnswer {
                question: 1,
                answer: "accept".into(),
                message: None,
            };
            let new = NewWork {
                text: "Fix it".into(),
                ..NewWork::default()
            };
            for result in [
                core.create_work(new, &agent),
                core.change_work("abc", ChangeWork::default(), &agent),
                core.close_work("abc", &agent),
                core.reopen_work("abc", &agent),
            ] {
                assert!(matches!(result, Err(Error::NotAllowed(_))), "{result:?}");
            }
            for result in [
                core.start(NewRun::default(), agent.clone()).await,
                core.answer("abc", answer, &agent).await,
                core.resume("abc", &agent).await,
                core.cancel("abc", &agent).await,
            ] {
                assert!(matches!(result, Err(Error::NotAllowed(_))), "{result:?}");
            }
        }
        assert_eq!(core.list_work(&WorkFilter::default()).unwrap(), []);
    }
}
