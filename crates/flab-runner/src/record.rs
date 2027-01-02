//! The append-only record of a run, and what can be concluded from it.
//!
//! Each event is one line, written with a single unbuffered write. A killed runner can at worst
//! leave an incomplete last line, which readers skip.
//!
//! Losing power is different: it can lose everything that wasn't synced to the device. That is done
//! only for the events that [`Event::must_last`] lists, and each time for everything before them too.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use jiff::{Timestamp, Unit};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use crate::agents::StopState;
use crate::agents::{AgentState, Agents, Speaker};
use crate::asker::{self, Asker};
use crate::git::trees::{Left, LeftOut};
use crate::harness::{self, Description};
use crate::run::{Branch, Question, RunResult};
use crate::talk::{Fork, Shows, Wide};
use crate::{Error, Result, at};

pub const EVENTS: &str = "events.jsonl";
const LOCK: &str = "lock";

/// Something the runner is about to do (`...ing`) or has seen happen.
/// The mode that a session had when it was opened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub at: Timestamp,
    #[serde(flatten)]
    pub mode: Mode,
    /// What it can be changed to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Mode>,
}

/// The mode that an engine says it uses, with what it says about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    /// The engine's own word for it.
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the engine says that it does, in one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// How much it asks, if the engine says it in Flab's words: `changes`, `files` or `never`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    /// The engine uses an API key, so the person pays for what is used.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub paid: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
#[non_exhaustive]
pub enum Event {
    /// For whole runs and conversations: a runner took over. Whatever was going on before has ended.
    #[serde(rename = "runner.started")]
    RunnerStarted {
        runner_pid: u32,
        /// Who asked to go on, if the run had no runner any more.
        #[serde(
            default,
            deserialize_with = "asker::if_known",
            skip_serializing_if = "Option::is_none"
        )]
        by: Option<Asker>,
    },
    #[serde(rename = "stage.started")]
    StageStarted { stage: String, visit: u64 },
    #[serde(rename = "stage.finished")]
    StageFinished { stage: String, outcome: String },
    /// The run waits for a person.
    #[serde(rename = "question.asked")]
    QuestionAsked(Question),
    #[serde(rename = "question.answered")]
    QuestionAnswered {
        question: u32,
        answer: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
        #[serde(
            default,
            deserialize_with = "asker::if_known",
            skip_serializing_if = "Option::is_none"
        )]
        by: Option<Asker>,
    },
    /// The result is about to appear in the user's repository.
    #[serde(rename = "branch.creating")]
    BranchCreating(Branch),
    #[serde(rename = "branch.created")]
    BranchCreated(Branch),
    #[serde(rename = "branch.failed")]
    BranchFailed { reason: String },
    #[serde(rename = "run.finished")]
    RunFinished {
        result: RunResult,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Who cancelled it.
        #[serde(
            default,
            deserialize_with = "asker::if_known",
            skip_serializing_if = "Option::is_none"
        )]
        by: Option<Asker>,
    },

    #[serde(rename = "attempt.started")]
    AttemptStarted { attempt: u32, runner_pid: u32 },

    #[serde(rename = "worktree.creating")]
    WorktreeCreating { repository: PathBuf, commit: String },
    #[serde(rename = "worktree.created")]
    WorktreeCreated {
        /// The content of the working copy, as the hash of a git tree.
        tree: String,
        /// Only in a conversation: the commit with the files that were taken along.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
        /// Only in a conversation: the ignored files that were copied.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        included: Vec<String>,
    },

    /// A command that prepares the private copy. The product names it, and a person allowed it.
    #[serde(rename = "prepare.starting")]
    PrepareStarting { command: String, output: PathBuf },
    #[serde(rename = "prepare.finished")]
    PrepareFinished {
        command: String,
        /// Missing if a signal ended it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit_code: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped: Option<Stopped>,
        output: PathBuf,
        /// The end of what it printed.
        end: String,
    },
    /// The copy isn't prepared, and no engine begins in it before somebody says how to go on.
    #[serde(rename = "prepare.failed")]
    PrepareFailed {
        /// Missing if none was started.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        reason: String,
    },
    /// Only in a conversation: the runner acts on this line of what a person said.
    #[serde(rename = "prepare.answered")]
    PrepareAnswered { said: String },
    /// All commands went well, or a person chose to go on without them.
    #[serde(rename = "prepare.done")]
    PrepareDone {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        skipped: bool,
    },

    /// Only in a conversation: what its folder held, as a tree in its `trees.git`.
    #[serde(rename = "tree.kept")]
    TreeKept {
        /// The version of this event, [`TREE_FORMAT`] now.
        version: u32,
        /// What it was taken for. The end of a turn and the start of the next one can be the same.
        moments: Vec<TreeMoment>,
        tree: String,
        /// The commit that the folder was on. None if it has no repository, or no commit yet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
        /// The top folder of what is in the tree.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        top: Option<String>,
        /// Something still worked while it was taken.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        busy: bool,
        /// What is in the folder and not in the tree, apart from what Git ignores.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<LeftOut>,
    },
    /// No tree could be kept there, and why.
    #[serde(rename = "tree.failed")]
    TreeFailed {
        moments: Vec<TreeMoment>,
        reason: String,
    },

    #[serde(rename = "engine.starting")]
    EngineStarting {
        command: Vec<String>,
        log: PathBuf,
        /// Only in a conversation: this engine is told that it can write `flab` blocks, through
        /// Flab's server. `tools.missing` says if it didn't take that server in time.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        blocks: bool,
    },
    #[serde(rename = "engine.started")]
    EngineStarted { pid: u32 },
    /// The runner closes the connection, and stops the engine if it doesn't exit by itself.
    #[serde(rename = "engine.stopping")]
    EngineStopping,
    /// Without an exit code, a signal ended it.
    #[serde(rename = "engine.exited")]
    EngineExited { exit_code: Option<i32> },

    #[serde(rename = "session.creating")]
    SessionCreating,
    #[serde(rename = "session.loading")]
    SessionLoading { session: String },
    #[serde(rename = "session.opened")]
    SessionOpened { session: String },
    /// In a conversation: the engine made a copy of a session, which the conversation goes on
    /// with.
    #[serde(rename = "session.forked")]
    SessionForked { session: String, from: String },
    /// In a conversation: going back, or undoing that, is about to change the files. Done again
    /// after a stop in the middle, it comes to the same.
    #[serde(rename = "back.starting")]
    BackStarting(Box<Going>),
    /// The files are as that wanted them, but for those in `left`.
    #[serde(rename = "back.done")]
    BackDone {
        /// The line that asked for it.
        said: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left: Vec<Left>,
        /// The tree of the folder after it, if one could be kept.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tree: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<LeftOut>,
    },
    #[serde(rename = "back.failed")]
    BackFailed { said: String, reason: String },
    /// In a conversation that went on aside: the files that it began with are in its folder.
    #[serde(rename = "aside.brought")]
    AsideBrought {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left: Vec<Left>,
    },
    /// They aren't, or the engine couldn't copy its history. It is tried again after something new
    /// is said, and `lines` is how much was said before that.
    #[serde(rename = "aside.failed")]
    AsideFailed { reason: String, lines: usize },
    /// What the engine of the session that was just opened is, and what it can do.
    #[serde(rename = "session.described")]
    SessionDescribed {
        #[serde(
            default,
            deserialize_with = "harness::if_readable",
            skip_serializing_if = "Option::is_none"
        )]
        harness: Option<Description>,
    },
    /// The engine didn't list Flab's operations in time. It got its prompt without them.
    #[serde(rename = "tools.missing")]
    ToolsMissing { waited_seconds: u64 },
    #[serde(rename = "model.setting")]
    ModelSetting { model: String },
    #[serde(rename = "effort.setting")]
    EffortSetting { effort: String },
    #[serde(rename = "mode.setting")]
    ModeSetting { mode: String },
    /// The mode the engine says it uses.
    #[serde(rename = "mode.set")]
    ModeSet {
        #[serde(flatten)]
        mode: Option<Mode>,
        /// All that the engine offers.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        modes: Vec<Mode>,
        /// The id of the line in which a person chose it, if this is because of one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen: Option<String>,
        /// Only with Flab's own full access: the mode of the engine over which it lies, if the engine
        /// has modes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        within: Option<String>,
    },
    /// The model the engine says it uses, and how much effort it takes, if that model has levels.
    #[serde(rename = "model.set")]
    ModelSet {
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
    },

    #[serde(rename = "prompt.sending")]
    PromptSending { text: String },
    /// A message from the engine, exactly as it came.
    #[serde(rename = "engine.notified")]
    EngineNotified {
        method: String,
        params: Value,
        /// The engine is repeating history while it loads a session. That is its own account of
        /// what happened, and it can be wrong, so nothing is concluded from it.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        replay: bool,
    },
    #[serde(rename = "permission.asked")]
    PermissionAsked { request: Value },
    /// Without an option, the request is cancelled.
    #[serde(rename = "permission.answering")]
    PermissionAnswering {
        option: Option<String>,
        /// Only in a conversation: which one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        request: Option<String>,
        /// What somebody said that decided it, which can be long ago. Without it, nobody answered.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
    },
    #[serde(rename = "turn.ended")]
    TurnEnded {
        /// In ACP's words, or `error` if the engine answered with one.
        stop_reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        /// Only in a conversation: which one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        turn: Option<u32>,
    },
    /// Only in a conversation: the prompt ran into a limit of the engine. The `turn.ended` with
    /// its error follows.
    #[serde(rename = "limit.reached")]
    LimitReached {
        /// When it counts until, if the engine named a time.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<Timestamp>,
    },
    /// The turn ended, but agents that it started may still work. The runner waits for them.
    #[serde(rename = "agents.waiting")]
    AgentsWaiting {
        /// The engine can't be asked whether they still work.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unasked: bool,
    },
    /// Now all of them are quiet, and the main agent too.
    #[serde(rename = "agents.settled")]
    AgentsSettled { by: Settled },
    #[serde(rename = "usage")]
    Usage(Usage),

    /// Only in conversations, as all until `engine.idle`. This message of a person is about to go
    /// out, which begins a turn. It is never sent a second time.
    #[serde(rename = "message.sending")]
    MessageSending { message: String, turn: u32 },
    /// This one is about to go into the turn that works, and begins none. It is never sent a second
    /// time, unless [`Event::MessageAdded`] says that the turn didn't take it.
    #[serde(rename = "message.adding")]
    MessageAdding { message: String, turn: u32 },
    /// What is now known of it. There can be more than one of these for a message.
    #[serde(rename = "message.added")]
    MessageAdded {
        message: String,
        turn: u32,
        became: Joined,
        /// Only if it waits.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The engine is about to be asked to stop one agent, as the line `stop` of `said.jsonl`
    /// says, and before it those below that agent.
    #[serde(rename = "agent.stopping")]
    AgentStopping { stop: String, agent: String },
    /// What came of that line. Never `stopping`.
    #[serde(rename = "agent.stop_ended")]
    AgentStopEnded {
        stop: String,
        agent: String,
        came: StopState,
        /// The engine's words, if it refused.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The messages that wait can't go out. None of them was sent. The runner tries again when
    /// something new is said, and a new runner tries again too.
    #[serde(rename = "messages.held")]
    MessagesHeld {
        reason: String,
        /// How many lines of `said.jsonl` there were.
        lines: usize,
    },
    /// The engine can't go on without permission. As it came.
    #[serde(rename = "permission.waiting")]
    PermissionWaiting {
        id: String,
        request: Value,
        /// A path of it led somewhere else than its text says, when it came.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        leads_away: bool,
        /// What "Allow in this conversation" counts for, if it is more than the same request.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wide: Option<Wide>,
        /// Where its files were, and what its settings mean, for whoever shows it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shows: Option<Shows>,
    },
    /// The engine asked for permission, and Flab's own full access is about to say yes to it, this
    /// once. Nobody was asked. `request` is as it came, and `option` is the one of it that counts.
    #[serde(rename = "permission.allowed")]
    PermissionAllowed { request: Value, option: String },
    /// It wants to know something. As it came.
    #[serde(rename = "form.waiting")]
    FormWaiting { id: String, request: Value },
    /// The answer to a form is about to go out. `action` is ACP's: `accept`, `decline` or `cancel`.
    #[serde(rename = "form.answering")]
    FormAnswering {
        request: String,
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<String>,
    },
    /// Something worked, and nobody will see its end.
    #[serde(rename = "turn.interrupted")]
    TurnInterrupted {
        turn: u32,
        reason: String,
        /// The engine never passed the turn's message on, which is known for sure.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        unsent: bool,
    },
    /// What a person asked for with "Stop" is done: nothing works any more.
    #[serde(rename = "stopped")]
    Stopped { stop: String },
    /// The engine can't load the session of this conversation.
    #[serde(rename = "session.lost")]
    SessionLost { session: String, reason: String },
    /// Nobody used the engine for a while, so it ends. The next message starts it again.
    #[serde(rename = "engine.idle")]
    EngineIdle,
    /// A conversation is being deleted, and the engine is about to be asked to delete its session.
    #[serde(rename = "session.deleting")]
    SessionDeleting { session: String },
    /// It was asked, and nobody knows what came of it.
    #[serde(rename = "session.unknown")]
    SessionUnknown { session: String },
    /// A conversation is being deleted, and the engine deleted its session of it.
    #[serde(rename = "session.deleted")]
    SessionDeleted { session: String },
    /// The engine didn't delete it, so it still has it.
    #[serde(rename = "session.kept")]
    SessionKept { session: String, reason: String },

    /// The engine answered with an error that has more than the words that a person gets. It is
    /// here for whoever looks into it.
    #[serde(rename = "engine.error")]
    EngineError { message: String, data: Value },

    #[serde(rename = "diff.saving")]
    DiffSaving,
    #[serde(rename = "diff.saved")]
    DiffSaved {
        path: PathBuf,
        /// The content of the working copy, as the hash of a git tree.
        tree: String,
    },
    #[serde(rename = "check.starting")]
    CheckStarting {
        name: String,
        command: String,
        output: PathBuf,
    },
    #[serde(rename = "check.finished")]
    CheckFinished(CheckResult),

    /// The attempt ended.
    #[serde(rename = "finished")]
    Finished {
        outcome: Outcome,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
}

impl Event {
    /// Whether losing this event to a power cut would make Flab repeat something it shouldn't, or
    /// forget what a person did.
    fn must_last(&self) -> bool {
        matches!(
            self,
            // What was decided.
            Self::StageFinished { .. }
                | Self::QuestionAsked(_)
                | Self::QuestionAnswered { .. }
                | Self::RunFinished { .. }
                | Self::Finished { .. }
                // What may be about to change something outside the run folder.
                | Self::CheckStarting { .. }
                | Self::BranchCreating(_)
                // What changes files, and what an engine has to be asked to delete.
                | Self::BackStarting(_)
                | Self::BackDone { .. }
                | Self::BackFailed { .. }
                | Self::AsideBrought { .. }
                | Self::SessionForked { .. }
                // What was sent, and what came of it.
                | Self::MessageSending { .. }
                | Self::MessageAdding { .. }
                | Self::MessageAdded { .. }
                | Self::AgentStopping { .. }
                | Self::AgentStopEnded { .. }
                | Self::TurnEnded { turn: Some(_), .. }
                | Self::TurnInterrupted { .. }
                | Self::Stopped { .. }
                // What the engine was allowed.
                | Self::PermissionAnswering { request: Some(_), .. }
                | Self::PermissionAllowed { .. }
                | Self::FormAnswering { .. }
        )
    }
}

/// What became of a message that was to be added to the turn that works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Joined {
    /// The engine has it. Most engines never say when the model gets it.
    Added,
    /// The model got it in the middle of its work.
    Read,
    /// The model was about to end, so it answers this one afterwards, in the same turn of Flab.
    Next,
    /// "Stop" came first, and the model never gets it.
    TakenBack,
    /// "Stop" came, and the engine keeps it. If the model didn't get it until then, it does with the
    /// next message.
    Kept,
    /// The turn didn't take it, so it waits for the end of the turn as any other.
    Waits,
    /// Nobody knows whether it arrived.
    Unsure,
}

impl Joined {
    /// Whether the engine has it, or may have it. Then Flab doesn't send it again.
    pub fn is_out(self) -> bool {
        !matches!(self, Self::Waits | Self::TakenBack)
    }

    /// What holds if this is heard after `before`. The engine can say what the model got before the
    /// runner wrote down that the engine has it.
    pub(crate) fn after(self, before: Option<Self>) -> Self {
        match (before, self) {
            (
                Some(known @ (Self::Read | Self::Next | Self::TakenBack)),
                Self::Added | Self::Unsure,
            ) => known,
            _ => self,
        }
    }

    /// What an engine says about a message that it got, in an update of its session.
    pub(crate) fn said_in(update: &Value) -> Option<(&str, Self)> {
        let steered = &update["_meta"]["flab/steered"];
        let became = match steered["state"].as_str()? {
            "read" => Self::Read,
            "next" => Self::Next,
            "taken_back" => Self::TakenBack,
            _ => return None,
        };
        Some((steered["message"].as_str()?, became))
    }
}

/// Going back in a conversation, or undoing that.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Going {
    /// The line that asked for it.
    pub said: String,
    /// The first turn that is left behind. Missing for an undo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<u32>,
    /// The tree of the files as they are before it, which keeps what is changed.
    pub keep: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep_left_out: Vec<LeftOut>,
    /// What the folder is expected to hold, if not `keep`. Only what still is so is changed. An
    /// undo expects what going back was to make of the files, so that it takes back nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<(String, Vec<LeftOut>)>,
    /// What an undo doesn't touch: what going back didn't change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skip: Vec<String>,
    /// The tree that the files go to.
    pub to: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub to_left_out: Vec<LeftOut>,
    /// The session of the engine that it goes on with. Without one, and without `fork`, a new
    /// one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// The copy that the engine makes when it opens the next session.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fork: Option<Fork>,
    /// Files among them that changed while no turn ran, as a person changes them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
}

/// The version of [`Event::TreeKept`] that this Flab writes, and the latest that it understands.
pub const TREE_FORMAT: u32 = 1;

/// What a tree was taken for. The turn 0 is the private copy as it was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeMoment {
    pub turn: u32,
    pub moment: Moment,
}

/// When a tree was taken: just before a message was sent, or after what it began was over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moment {
    Before,
    After,
}

/// How an attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// Every check passed.
    Passed,
    /// At least one check did not pass.
    Failed,
    /// The engine finished and there was no check to judge its work.
    Unchecked,
    TimedOut,
    Cancelled,
    /// Something broke, such as the engine. Says nothing about the work.
    Error,
}

/// Why the runner thinks that no agent works any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Settled {
    /// The engine said so when asked.
    Engine,
    /// The engine can't be asked, and nothing happened for a while.
    Silence,
}

/// Why the runner stopped something before it was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stopped {
    Timeout,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    pub name: String,
    /// Missing if a signal ended it.
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Stopped>,
    /// Relative to the run folder.
    pub output: PathBuf,
}

impl CheckResult {
    pub fn passed(&self) -> bool {
        self.exit_code == Some(0) && self.stopped.is_none()
    }
}

/// What an attempt used, as far as the engine said. A missing value is unknown, not zero.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub tokens: Option<Tokens>,
    /// Of the whole session, including earlier attempts.
    pub session_cost: Option<Cost>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    pub total: u64,
}

impl Tokens {
    pub(crate) fn add(&mut self, other: &Self) {
        self.input += other.input;
        self.output += other.output;
        self.total += other.total;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    Running,
    /// The runner is gone and never wrote how the attempt ended.
    Interrupted,
    Finished {
        outcome: Outcome,
        reason: Option<String>,
    },
}

/// What is known about a run. Apart from `session`, it describes the latest attempt.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub state: State,
    pub attempt: u32,
    /// The engine's name for the session.
    pub session: Option<String>,
    /// The checks that finished.
    pub checks: Vec<CheckResult>,
    /// Relative to the run folder.
    pub diff: Option<PathBuf>,
    pub usage: Usage,
    /// Actions that started and whose result was never seen.
    pub unknown: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Line {
    at: Timestamp,
    #[serde(flatten)]
    event: Event,
}

/// Writes events. Holds the run's lock for as long as it lives.
pub struct Recorder {
    run_dir: PathBuf,
    events: Mutex<File>,
    broken: CancellationToken,
    _lock: File,
}

impl Recorder {
    pub fn open(run_dir: &Path) -> Result<Self> {
        let lock = lock(run_dir)?;
        let path = run_dir.join(EVENTS);
        let mut events = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(at(&path))?;
        // Keeps an incomplete last line from swallowing the next event. Readers skip empty lines.
        events.write_all(b"\n").map_err(at(&path))?;
        // A synced file is still lost if its folder doesn't list it, or if that folder is lost. Here
        // and not when the run is created, because the core moves a new run to its place afterwards.
        sync_folder(run_dir)?;
        if let Some(parent) = run_dir.parent() {
            sync_folder(parent)?;
        }
        Ok(Self {
            run_dir: run_dir.to_owned(),
            events: Mutex::new(events),
            broken: CancellationToken::new(),
            _lock: lock,
        })
    }

    pub fn run_dir(&self) -> &Path {
        &self.run_dir
    }

    /// Resolves once an event could not be written. Work must stop then.
    pub async fn broken(&self) {
        self.broken.cancelled().await;
    }

    /// Appends an event, and waits for the device if it [must last](Event::must_last). After a
    /// failure every later call fails too, so nobody carries on without a record.
    pub fn record(&self, event: Event) -> Result<()> {
        let must_last = event.must_last();
        let now = Timestamp::now();
        let line = Line {
            at: now.round(Unit::Millisecond).unwrap_or(now),
            event,
        };
        let mut json = serde_json::to_vec(&line).expect("an event is valid JSON");
        json.push(b'\n');

        let mut events = self.events.lock().expect("writing does not panic");
        let written = if self.broken.is_cancelled() {
            Err(io::Error::other("an earlier event could not be written"))
        } else if must_last {
            events.write_all(&json).and_then(|()| events.sync_data())
        } else {
            events.write_all(&json)
        };
        written.map_err(|error| {
            self.broken.cancel();
            at(&self.run_dir.join(EVENTS))(error)
        })
    }

    /// Lets the next runner begin. Nothing may be recorded after this.
    ///
    /// Closing the file isn't enough: a process that is just starting can have a copy of it for a
    /// moment, and then it would look as if someone still worked here.
    pub fn release(&self) {
        let _ = self._lock.unlock();
    }

    /// Whether the folder that this runner holds the lock of is surely not at its place any more:
    /// somebody removed it, or put another one there. A look that fails for another reason, such as
    /// a disk that doesn't answer, says nothing.
    pub fn is_gone(&self) -> bool {
        match std::fs::symlink_metadata(self.run_dir.join(LOCK)) {
            // While the lock is open, no other file can get its number.
            Ok(now) => self
                ._lock
                .metadata()
                .is_ok_and(|held| (held.dev(), held.ino()) != (now.dev(), now.ino())),
            Err(error) => matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ),
        }
    }

    /// Creates an evidence file. Evidence is never overwritten.
    pub fn create_file(&self, path: &Path) -> Result<File> {
        let path = self.run_dir.join(path);
        File::create_new(&path).map_err(at(&path))
    }
}

/// Writes a JSON file in one step and syncs its content, so it is either complete or missing.
pub fn write_whole(path: &Path, content: &[u8]) -> Result<()> {
    let partial = path.with_extension("json.partial");
    let mut file = File::create(&partial).map_err(at(&partial))?;
    let written = file.write_all(content).and_then(|()| file.sync_data());
    written.map_err(at(&partial))?;
    fs::rename(&partial, path).map_err(at(path))
}

/// Makes sure that the device knows which files are in a folder.
pub fn sync_folder(path: &Path) -> Result<()> {
    match File::open(path).and_then(|folder| folder.sync_all()) {
        // Some file systems can't do this for a folder.
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
        synced => synced.map_err(at(path)),
    }
}

fn lock(run_dir: &Path) -> Result<File> {
    let path = run_dir.join(LOCK);
    let file = File::create(&path).map_err(at(&path))?;
    // `is_locked` holds the lock for an instant, which must not look like another runner.
    for _ in 0..20 {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
            Err(TryLockError::Error(error)) => return Err(at(&path)(error)),
        }
    }
    Err(Error::AlreadyRunning(run_dir.to_owned()))
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.release();
    }
}

/// The events so far and when they happened.
///
/// Skips lines it can't read: one cut short by a crash, or an event from a newer Flab.
pub fn read(run_dir: &Path) -> Result<Vec<(Timestamp, Event)>> {
    Ok(read_from(run_dir, 0)?.events)
}

/// A part of the record.
pub struct Events {
    pub events: Vec<(Timestamp, Event)>,
    /// How many lines can't be read. While a runner is alive, the last one may still be written.
    pub unreadable: usize,
}

/// Like [`read`], but starts at this byte.
pub fn read_from(run_dir: &Path, start: u64) -> Result<Events> {
    let path = run_dir.join(EVENTS);
    let mut bytes = Vec::new();
    let mut file = File::open(&path).map_err(at(&path))?;
    file.seek(SeekFrom::Start(start)).map_err(at(&path))?;
    file.read_to_end(&mut bytes).map_err(at(&path))?;
    let events: Vec<_> = parse(&bytes).collect();
    let lines = bytes.split(|byte| *byte == b'\n');
    let unreadable = lines.filter(|line| !line.is_empty()).count() - events.len();
    Ok(Events { events, unreadable })
}

pub fn parse(bytes: &[u8]) -> impl Iterator<Item = (Timestamp, Event)> {
    bytes
        .split(|byte| *byte == b'\n')
        .filter_map(|line| serde_json::from_slice::<Line>(line).ok())
        .map(|line| (line.at, line.event))
}

/// Takes the lock that a runner holds, so that none can begin until the file is closed.
pub fn hold(run_dir: &Path) -> Result<Option<File>> {
    let path = run_dir.join(LOCK);
    let mut options = OpenOptions::new();
    let options = options.create(true).truncate(false).write(true);
    let file = options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits().cast_signed());
    let file = file.open(&path).map_err(at(&path))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(at(&path)(error)),
    }
}

/// Whether a runner is alive. The system releases the lock however the runner ends.
pub fn is_locked(run_dir: &Path) -> Result<bool> {
    let path = run_dir.join(LOCK);
    let file = File::open(&path).map_err(at(&path))?;
    match file.try_lock_shared() {
        Ok(()) => Ok(false),
        Err(TryLockError::WouldBlock) => Ok(true),
        Err(TryLockError::Error(error)) => Err(at(&path)(error)),
    }
}

/// What the events so far add up to.
#[derive(Default)]
pub struct History {
    pub attempt: u32,
    pub has_worktree: bool,
    pub session: Option<String>,
    /// A prompt was sent to the session, or was about to be.
    pub prompted: bool,
    turn_open: bool,
    agents: Agents,
    tool_calls: Vec<ToolCall>,
    open_check: Option<String>,
    checks: Vec<CheckResult>,
    diff: Option<PathBuf>,
    usage: Usage,
    end: Option<(Outcome, Option<String>)>,
}

struct ToolCall {
    /// Two agents can use the same id.
    speaker: Speaker,
    id: String,
    title: String,
    open: bool,
}

impl History {
    pub fn load(run_dir: &Path) -> Result<Self> {
        Ok(Self::of(read(run_dir)?))
    }

    fn of(events: impl IntoIterator<Item = (Timestamp, Event)>) -> Self {
        let mut history = Self::default();
        for (at, event) in events {
            history.add(at, event);
        }
        history
    }

    pub fn add(&mut self, at: Timestamp, event: Event) {
        match event {
            Event::AttemptStarted { attempt, .. } => {
                *self = Self {
                    attempt,
                    has_worktree: self.has_worktree,
                    session: self.session.take(),
                    prompted: self.prompted,
                    ..Self::default()
                }
            }
            // A copy that isn't prepared is made again.
            Event::WorktreeCreated { .. } | Event::PrepareDone { .. } => self.has_worktree = true,
            Event::PrepareStarting { .. } => self.has_worktree = false,
            Event::SessionOpened { session } => {
                self.agents.open(&session);
                self.session = Some(session);
            }
            Event::PromptSending { .. } => {
                self.prompted = true;
                self.turn_open = true;
            }
            Event::EngineNotified {
                method,
                params,
                replay: false,
            } => {
                let speaker = self.agents.hear(at, &method, &params);
                self.add_update(speaker, &params["update"]);
            }
            Event::TurnEnded { .. } | Event::AgentsSettled { .. } => self.turn_open = false,
            Event::AgentsWaiting { .. } => self.turn_open = true,
            Event::EngineExited { .. } => self.agents.lose_all(),
            Event::Usage(usage) => self.usage = usage,
            Event::DiffSaved { path, .. } => self.diff = Some(path),
            Event::CheckStarting { name, .. } => self.open_check = Some(name),
            Event::CheckFinished(result) => {
                self.open_check = None;
                self.checks.push(result);
            }
            Event::Finished { outcome, reason } => self.end = Some((outcome, reason)),
            _ => {}
        }
    }

    /// Follows tool calls. Updates carry only what changed.
    fn add_update(&mut self, speaker: Speaker, update: &Value) {
        let kind = update["sessionUpdate"].as_str();
        if speaker == Speaker::Nobody {
            return;
        }
        let (Some("tool_call" | "tool_call_update"), Some(id)) =
            (kind, update["toolCallId"].as_str())
        else {
            return;
        };
        let mut calls = self.tool_calls.iter();
        let index = calls.position(|call| call.id == id && call.speaker == speaker);
        let index = index.unwrap_or_else(|| {
            self.tool_calls.push(ToolCall {
                speaker,
                id: id.to_owned(),
                title: id.to_owned(),
                open: true,
            });
            self.tool_calls.len() - 1
        });
        let call = &mut self.tool_calls[index];
        if let Some(title) = update["title"].as_str() {
            call.title = title.to_owned();
        }
        if let Some(status) = update["status"].as_str() {
            call.open = !matches!(status, "completed" | "failed");
        }
    }

    pub fn report(&self, alive: bool) -> Report {
        let state = match &self.end {
            Some((outcome, reason)) => State::Finished {
                outcome: *outcome,
                reason: reason.clone(),
            },
            None if alive => State::Running,
            None => State::Interrupted,
        };
        let open_calls = self.tool_calls.iter().filter(|call| call.open);
        let turn = self.turn_open.then(|| "the engine's turn".to_owned());
        let calls = open_calls.map(|call| format!("tool call: {}", call.title));
        // One that still works isn't unknown while its runner lives.
        let agents = self.agents.list().filter(|agent| match agent.state {
            AgentState::Unknown => true,
            AgentState::Starting | AgentState::Working | AgentState::Asking => !alive,
            _ => false,
        });
        let agents = agents.map(|agent| {
            let name = agent.title.as_ref().unwrap_or(&agent.id);
            format!("agent: {name}")
        });
        let check = self.open_check.iter().map(|name| format!("check: {name}"));
        Report {
            state,
            attempt: self.attempt,
            session: self.session.clone(),
            checks: self.checks.clone(),
            diff: self.diff.clone(),
            usage: self.usage.clone(),
            unknown: {
                let started = turn.into_iter().chain(agents).chain(calls);
                started.chain(check).collect()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn update(id: &str, status: &str, replay: bool) -> Event {
        Event::EngineNotified {
            method: "session/update".into(),
            params: json!({"update": {
                "sessionUpdate": "tool_call_update", "toolCallId": id, "title": id, "status": status,
            }}),
            replay,
        }
    }

    #[test]
    fn a_folder_that_cannot_be_looked_at_is_not_gone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("one");
        fs::create_dir(&folder).unwrap();
        let recorder = Recorder::open(&folder).unwrap();
        let mode = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode));
        // The look fails, as it would with a disk that doesn't answer.
        mode(0o000).unwrap();
        let gone = recorder.is_gone();
        mode(0o700).unwrap();
        assert!(!gone);
        fs::rename(&folder, dir.path().join("away")).unwrap();
        assert!(recorder.is_gone());
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(LOCK), "").unwrap();
        assert!(recorder.is_gone());
    }

    fn events() -> Vec<Event> {
        let check = |name: &str, exit_code| {
            Event::CheckFinished(CheckResult {
                name: name.into(),
                exit_code: Some(exit_code),
                stopped: None,
                output: "x".into(),
            })
        };
        vec![
            Event::AttemptStarted {
                attempt: 1,
                runner_pid: 1,
            },
            Event::WorktreeCreated {
                tree: "x".into(),
                base: None,
                included: Vec::new(),
            },
            Event::SessionOpened {
                session: "s".into(),
            },
            Event::PromptSending {
                text: "añade".into(),
            },
            update("done", "completed", false),
            update("lost", "in_progress", false),
            Event::TurnEnded {
                stop_reason: "end_turn".into(),
                error: None,
                turn: None,
            },
            Event::CheckStarting {
                name: "test".into(),
                command: "x".into(),
                output: "x".into(),
            },
            check("test", 0),
            Event::Finished {
                outcome: Outcome::Passed,
                reason: None,
            },
        ]
    }

    #[test]
    fn a_record_cut_at_any_byte_is_readable_and_claims_nothing_extra() {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::open(dir.path()).unwrap();
        for event in events() {
            recorder.record(event).unwrap();
        }
        let bytes = fs::read(dir.path().join(EVENTS)).unwrap();

        let complete = |cut: usize| {
            let text = String::from_utf8_lossy(&bytes[..cut]).into_owned();
            text.contains(r#""outcome":"passed"}"#)
        };
        for cut in 0..=bytes.len() {
            let report = History::of(parse(&bytes[..cut])).report(false);
            assert_eq!(
                report.state != State::Interrupted,
                complete(cut),
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn an_incomplete_line_does_not_damage_the_next_event() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(EVENTS), br#"{"at":"2026-01-01T"#).unwrap();
        let recorder = Recorder::open(dir.path()).unwrap();
        recorder
            .record(Event::AttemptStarted {
                attempt: 7,
                runner_pid: 1,
            })
            .unwrap();
        assert_eq!(History::load(dir.path()).unwrap().attempt, 7);
    }

    #[test]
    fn a_replayed_tool_call_changes_nothing() {
        let mut history = History::default();
        history.add(Timestamp::UNIX_EPOCH, update("dead", "in_progress", true));
        assert!(history.report(false).unknown.is_empty());
    }

    #[test]
    fn a_description_never_makes_its_line_unreadable() {
        let line = |harness: &str| {
            let line = format!(
                r#"{{"at":"2026-01-01T00:00:00Z","type":"session.described","harness":{harness}}}"#
            );
            let (_, event) = parse(line.as_bytes()).next().expect("it is readable");
            let Event::SessionDescribed { harness } = event else {
                panic!("{event:?}")
            };
            harness
        };
        for unreadable in ["5", r#""x""#, "null"] {
            assert_eq!(line(unreadable), None, "{unreadable}");
        }
        assert_eq!(line(r#"{"name":[]}"#), Some(Description::default()));
        let newer = r#"{"name":"A","operations":{"fly":{"state":"soon"}},"wings":2}"#;
        let written = serde_json::to_value(line(newer).unwrap()).unwrap();
        assert_eq!(written["operations"]["fly"]["state"], "soon");
        assert_eq!(written["wings"], 2);
    }

    #[test]
    fn unfinished_actions_are_unknown() {
        let mut history = History::default();
        for event in events().into_iter().take(8) {
            history.add(Timestamp::UNIX_EPOCH, event);
        }
        assert_eq!(
            history.report(false).unknown,
            ["tool call: lost", "check: test"]
        );
    }

    #[test]
    fn only_one_runner_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::open(dir.path()).unwrap();
        assert!(is_locked(dir.path()).unwrap());
        assert!(matches!(
            Recorder::open(dir.path()),
            Err(Error::AlreadyRunning(_))
        ));
        drop(recorder);
        assert!(!is_locked(dir.path()).unwrap());
    }

    #[test]
    fn a_dropped_recorder_leaves_no_lock_while_programs_start() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let dir = tempfile::tempdir().unwrap();
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    while !done.load(Ordering::Relaxed) {
                        std::process::Command::new("true").status().unwrap();
                    }
                });
            }
            let left = (0..200).find(|_| {
                drop(Recorder::open(dir.path()).unwrap());
                is_locked(dir.path()).unwrap()
            });
            // Before the assertion, so that the threads end also if it fails.
            done.store(true, Ordering::Relaxed);
            assert_eq!(left, None);
        });
    }
}
