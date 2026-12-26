//! What the operations return, for any client.

use std::collections::BTreeMap;
use std::path::PathBuf;

use flab_factory::ShownLimits;
use flab_runner::asker::{self, Asker};
use flab_runner::run::{Allowed, Answer, Branch, Question, Span, State, Usage};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use crate::map::{Ability, MapAgent};
use crate::when::When;

/// Points at one thing in the shared model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ref {
    pub connection: String,
    pub kind: String,
    pub id: String,
}

impl Ref {
    pub(crate) fn local(kind: &str, id: String) -> Self {
        Self {
            connection: "local".to_owned(),
            kind: kind.to_owned(),
            id,
        }
    }

    pub(crate) fn work(id: &str) -> Self {
        Self::local("flab/work", id.to_owned())
    }

    pub(crate) fn run(id: &str) -> Self {
        Self::local("flab/run", id.to_owned())
    }

    pub(crate) fn conversation(id: &str) -> Self {
        Self::local("flab/conversation", id.to_owned())
    }

    pub(crate) fn product(name: &str) -> Self {
        Self::local("flab/product", name.to_owned())
    }

    /// `path` is relative to the run's evidence folder.
    pub(crate) fn evidence(run: &str, path: &str) -> Self {
        Self::local("flab/evidence", format!("{run}/{path}"))
    }
}

/// Something you build, as your Flab repository describes it now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Product {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub name: String,
    /// The one used unless another is chosen, as it is written there, such as `feature@4f1c2ab`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factory: Option<String>,
    /// Whether this computer has a copy of its repository. Without one, no run can start.
    pub repository_known: bool,
    /// What a person has to repair before a run can start.
    pub problems: Vec<String>,
    /// The newest first.
    pub runs: Vec<Ref>,
}

/// One piece of intent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    #[serde(rename = "ref")]
    pub reference: Ref,
    /// The first line of the text that says something.
    pub title: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Missing only if the start of its file is damaged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created: Option<Timestamp>,
    /// Missing if it isn't known, as in items from before Flab wrote it down.
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_by: Option<Asker>,
    /// What it was made from. Missing if a person just wrote it down. Nobody can change it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
    pub state: WorkState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_step: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_for: Option<Waiting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_again: Option<When>,
    /// The id of the work item that this one is below. Only there if both files agree: otherwise the
    /// item stands alone, and `problems` says why. See `docs/decisions/0104-a-goal-and-its-notes.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_of: Option<String>,
    /// Things elsewhere that belong to it, such as a foreman at a service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// The notes of products that a person put on it, as `<product>/<name>`. Its agents get them in
    /// full. See `docs/decisions/0106-notes-of-a-product.md`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub product_notes: Vec<String>,
    /// How many items are below it. Counted at each look, and missing if there are none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<Below>,
    /// The addresses of the repositories that it is in. See [`crate::places`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repository: Vec<String>,
    /// Missing if nobody has written or allowed any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<NotesNow>,
    /// The last change. Missing if there was none, also below.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Timestamp>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub changed_by: Option<Asker>,
    /// Goes up with each change. Whoever changes the item says which one they saw.
    pub revision: u64,
    /// The run that may have finished the work: it succeeded, no other run is open or ended later,
    /// and nobody has changed the item since. Only a person or a program closes it, never Flab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_suggested_by: Option<Ref>,
    /// What is wrong with the item's file, so that nobody mistakes the rest for the whole truth.
    pub problems: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkState {
    Open,
    Closed,
}

/// What is known of a goal's notes without reading them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotesNow {
    /// How often they were changed.
    pub revision: u64,
    /// Whether conversations on this goal can change them, and add items below it.
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Timestamp>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub changed_by: Option<Asker>,
}

/// The goal of a run, as it was when the run started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalThen {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub title: String,
    /// Which version of its notes the workers got. Missing if there were none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_revision: Option<u64>,
    /// What the workers got about the goal and of its notes, word for word.
    pub text: String,
}

/// How far a work item with others below it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Below {
    pub open: u32,
    pub closed: u32,
}

/// Something elsewhere that belongs to a work item. Only a person adds one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// A web address.
    pub url: String,
    pub title: String,
    /// The connection that knows the thing, and the id that it has there. Both or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// What a newer Flab says about it, which stays when the list is written again.
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

/// The thing that a work item was made from, such as a ticket or an entry in a log.
///
/// Other people may have written that thing, and the item's text with it. So whoever hands the text on
/// treats it as information. See `docs/decisions/0032-work-items-in-files.md#what-it-was-made-from`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Such as `tickets/ticket`.
    pub kind: String,
    /// Such as `acme/shop#318`.
    pub id: String,
    /// Where a person can look at it on the web.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Who wrote the text of the item when it was made, if it came from a conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<Wrote>,
    /// The conversation that it came from was deleted. Only said when one work item is read.
    #[serde(
        default,
        skip_deserializing,
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub gone: bool,
}

/// Who wrote a text that was made from a conversation. See
/// `docs/decisions/0057-the-field-is-flabs.md#next-step-makes-work`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wrote {
    /// Flab put it together from the conversation.
    Flab,
    /// The engine wrote it, and the person didn't change it.
    Engine,
    /// The person wrote it, or changed it.
    Person,
}

/// Why nobody can go on with a work item now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Waiting {
    Person { name: String },
    Deployment { name: String },
    Date { date: When },
    Text { text: String },
}

/// One change of a work item, with what it said before.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WorkChange {
    /// The revision that it made.
    pub revision: u64,
    pub at: Timestamp,
    /// `work.created` or `work.changed`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Missing if it isn't known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
    /// By the name that the field has in [`Work`].
    pub fields: BTreeMap<String, Edit>,
}

/// Without `before`, the field had no value. Without `after`, it was removed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Edit {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<Value>,
}

/// The tool that somebody asked an agent for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskedTool {
    /// Its folder in the working copy. A new one gets its real name when a person keeps it.
    pub name: String,
    pub new: bool,
}

/// The branch or pull request that a run checks, as it was when a person looked at it. It is one
/// commit, so nothing about the run says anything about a newer one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Of {
    /// Its address, such as `github.com/acme/shop`.
    pub repository: String,
    /// `refs/heads/<branch>` or `refs/pull/<number>/head`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The full hash.
    pub commit: String,
    /// The address of the pull request, if a connection knew it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Who opened the pull request. Others may have written what is in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_by: Option<String>,
    #[serde(default)]
    pub from: OpenedFrom,
    /// The repository that has the branch, such as `robin/shop`, if it is another one. Whoever can
    /// push there decides what comes next, and not whoever opened the pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_repository: Option<String>,
}

/// Who somebody is to the person, as a connection said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenedFrom {
    You,
    Team,
    Outside,
    Bot,
    #[default]
    #[serde(other)]
    Unknown,
}

impl OpenedFrom {
    /// Not known counts as one.
    pub fn is_stranger(self) -> bool {
        !matches!(self, Self::You | Self::Team)
    }
}

/// A run, as shown in a list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub title: String,
    #[serde(flatten)]
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work: Option<Ref>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// The addresses of the repositories that it is in. See [`crate::places`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repository: Vec<String>,
    /// An agent makes or changes this tool, instead of working on a product.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<AskedTool>,
    /// It works on this branch from elsewhere. Then it has a work item only if one was made from that
    /// pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Of>,
    /// What the product's checks say about the commit in `of`: all of them passed, or one failed. One
    /// that is missing, or didn't end by itself, has no result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_here: Option<Status>,
    /// The factory and the full hash of its commit, such as `feature@4f1c2ab...`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factory: Option<String>,
    /// The full hash of the commit it started from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<Timestamp>,
    /// Missing if it isn't known, as in runs from before Flab wrote it down.
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub started_by: Option<Asker>,
    /// When it finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    /// What is wrong with the run's folder, so that nobody mistakes the rest for the whole truth.
    pub problems: Vec<String>,
}

/// Everything that is known about a run.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Run {
    #[serde(flatten)]
    pub summary: Summary,
    /// The first stage of its factory. Missing if the run's folder can't be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// The stages of its factory, in the order they were written, also those it never got to.
    pub stages: Vec<Stage>,
    pub usage: Usage,
    /// Those of its factory, or the ones that it was started with. Missing like `start`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limits: Option<ShownLimits>,
    /// What it may use in all, with what `continue` allowed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed: Option<Allowed>,
    /// In the order they happened.
    pub visits: Vec<Visit>,
    /// Every question that was answered, also about limits and trouble, in order.
    pub answers: Vec<Answered>,
    /// When a question was open, in order. The one that is still open has no end.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<Span>,
    /// Each time that someone had it go on after its runner was gone.
    pub resumed: Vec<Resumed>,
    /// The result in the product's repository.
    pub branch: Option<Branch>,
    /// What the workers were told about the goal of the work item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<GoalThen>,
    /// Actions that started and whose result was never seen.
    pub unknown: Vec<String>,
    /// Files in the diff that a person should know about before accepting: binary or larger than
    /// 1 MB. Empty when there are none, or when the run isn't waiting.
    #[serde(default)]
    pub warning: Vec<FileWarning>,
    /// What happened in the visit that led to a limit question. Empty when there is no such
    /// question, or when the core couldn't work it out.
    #[serde(default)]
    pub context: Vec<ContextEntry>,
}

/// A file in the diff that is binary or larger than 1 MB.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FileWarning {
    /// The name of the file, with control characters shown as escape codes.
    pub name: String,
    /// Its size in bytes, if known.
    pub size: Option<u64>,
    /// Whether the file is binary.
    pub binary: bool,
}

/// What happened in the visit that led to a limit question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ContextEntry {
    /// The stage whose visit led to the question.
    pub stage: String,
    /// What the worker said last, if it was a worker stage and it said something.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<ShownText>,
    /// Checks that failed, with the end of their output.
    #[serde(default)]
    pub failed_checks: Vec<FailedCheck>,
}

/// A piece of text from an agent or a command, shown with control characters as escape codes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShownText {
    /// The text, possibly shortened.
    pub text: String,
    /// Whether the text was shortened.
    pub shortened: bool,
    /// Where the whole text is, if it was shortened. Relative to the run folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_at: Option<String>,
}

/// A check that failed, with the end of its output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FailedCheck {
    pub name: String,
    pub output: ShownText,
}

/// One stage of a factory, as the run pinned it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Stage {
    pub name: String,
    #[serde(flatten)]
    pub does: Does,
    pub next: Vec<Route>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Does {
    Worker {
        worker: String,
        engine: String,
        /// Missing if the engine chooses.
        #[serde(skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        checks: Vec<String>,
    },
    /// Only the checks of the product, without an agent.
    Checks {
        checks: Vec<String>,
    },
    Run {
        command: String,
    },
    Ask {
        question: String,
    },
    Foreman {
        foreman: String,
        workers: Vec<String>,
    },
}

/// Where one outcome of a stage leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Route {
    pub outcome: String,
    /// The name of a stage, `done` or `stopped`.
    pub to: String,
}

/// One time that a stage ran.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Visit {
    pub stage: String,
    pub state: VisitState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<Timestamp>,
    /// When it had its outcome, or the run ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
    /// Time spent working. Missing if a person decides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// Missing if no engine worked on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Its agent began without Flab's tools, because the engine didn't take them in time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub without_tools: bool,
    /// The last message of each engine turn.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<String>,
    /// What its agent asked leave for and didn't get.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
    /// From the latest attempt. If a person decides, it is what there was to decide on.
    pub evidence: Vec<Evidence>,
    /// What its agent asked Flab for, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<Operation>,
    /// The agent of the stage first, then those that it started and that those started, as far
    /// as the engine told. Empty if no engine worked on it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<MapAgent>,
}

/// A question to a person, with its answer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answered {
    pub question: Question,
    #[serde(flatten)]
    pub answer: Answer,
    pub at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resumed {
    pub at: Timestamp,
    pub by: Asker,
}

/// Something that an agent asked Flab for during its turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operation {
    pub at: Timestamp,
    /// Such as `read_evidence`.
    pub operation: String,
    /// What it was about, in the agent's words. It may not exist.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Why Flab didn't do it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitState {
    Running,
    Waiting,
    /// Without an outcome, the run ended first.
    Finished,
    Unknown,
}

/// A reference to evidence, with what it is about.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evidence {
    #[serde(flatten)]
    pub reference: Ref,
    #[serde(flatten)]
    pub about: About,
    /// As recorded, relative to the run folder. Not safe to open as it is.
    #[serde(skip)]
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum About {
    /// Everything that changed since the starting commit.
    Diff,
    /// A check, or the command of a `run` stage.
    Check {
        name: String,
        status: Status,
        #[serde(skip_serializing_if = "Option::is_none")]
        seconds: Option<f64>,
    },
    Log {
        name: String,
    },
}

impl About {
    pub(crate) fn with(self, text: String) -> Body {
        match self {
            Self::Diff => Body::Diff { patch: text },
            Self::Check {
                name,
                status,
                seconds,
            } => Body::Check {
                name,
                status,
                seconds,
                log: text,
            },
            Self::Log { name } => Body::Log { name, text },
        }
    }
}

/// The same as [`About`], with what is in the evidence.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    Diff {
        patch: String,
    },
    Check {
        name: String,
        status: Status,
        #[serde(skip_serializing_if = "Option::is_none")]
        seconds: Option<f64>,
        log: String,
    },
    Log {
        name: String,
        text: String,
    },
}

impl Body {
    pub(crate) fn into_text(self) -> String {
        match self {
            Self::Diff { patch } => patch,
            Self::Check { log, .. } => log,
            Self::Log { text, .. } => text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Passed,
    Failed,
    /// It has no result, or not yet.
    Unknown,
}

/// A part of some evidence. Bytes that aren't UTF-8 are replaced.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Content {
    #[serde(flatten)]
    pub reference: Ref,
    /// Its text is only this part.
    #[serde(flatten)]
    pub body: Body,
    /// Of the whole file, in bytes.
    pub size: u64,
    /// Where this part starts, in bytes.
    pub offset: u64,
    /// Where the next part starts. Missing if this is the end.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<u64>,
}

/// Something was created, changed or removed. Read it to find out what it is like now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    /// Such as `run.changed`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub at: Timestamp,
    /// Asking for changes after this one misses none and repeats none.
    pub cursor: String,
}

/// What changed since a cursor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// The cursor was missing, or comes from an index that was rebuilt since. Read everything
    /// again, and then go on from the new cursor.
    pub reset: bool,
    pub cursor: String,
    pub changes: Vec<Change>,
}
