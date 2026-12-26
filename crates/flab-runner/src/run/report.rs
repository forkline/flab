use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::agents::Agent;
use crate::asker::{self, Asker};
use crate::{CheckResult, Cost, Tokens};

/// What is known about a run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    #[serde(flatten)]
    pub state: State,
    pub factory: String,
    /// Every time a stage was started, in order. The last one is the current one.
    pub visits: Vec<Visit>,
    pub usage: Usage,
    /// What it may use in all, with what `continue` allowed.
    pub allowed: Allowed,
    /// Everything that changed since the starting commit, when it was last saved. Relative to the
    /// run folder.
    pub diff: Option<PathBuf>,
    /// The result in the user's repository, if the run succeeded and changed anything.
    pub branch: Option<Branch>,
    /// Actions of the latest attempt that started and whose result was never seen.
    pub unknown: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum State {
    /// Created, and nothing happened yet.
    Queued,
    Running,
    /// A person has to answer. No process is needed until then.
    Waiting {
        question: Question,
    },
    Finished {
        result: RunResult,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        /// Missing if nobody cancelled it, or if that isn't known.
        #[serde(
            default,
            deserialize_with = "asker::if_known",
            skip_serializing_if = "Option::is_none"
        )]
        cancelled_by: Option<Asker>,
    },
    /// The runner is gone and the run didn't end. It can be resumed.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunResult {
    /// The factory led to `done`.
    Succeeded,
    /// The factory led to `stopped`, or a person chose not to go on.
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branch {
    pub name: String,
    /// The full hash. The branch may have moved on since Flab created it.
    pub commit: String,
}

/// Something a person has to decide before the run can go on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// Counts up from 1. An answer names it, so a late answer can't end up at another question.
    pub id: u32,
    pub about: About,
    /// The stage that is held up.
    pub stage: String,
    pub text: String,
    /// What can be answered.
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum About {
    /// The factory asks. The answer is the stage's outcome.
    Stage,
    /// These limits were reached. `continue` allows as much again.
    Limits(Vec<Limit>),
    /// Something broke, which says nothing about the work. `retry` runs the stage again.
    Trouble,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    Cost,
    Tokens,
    Time,
    Visits,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Answer {
    pub answer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Missing if it isn't known, as in records from before Flab wrote it down.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
}

/// One time that a stage ran.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Visit {
    pub stage: String,
    /// Counts up from 1 for each stage.
    pub visit: u64,
    /// Missing while the stage hasn't finished.
    pub outcome: Option<String>,
    /// There is one for each engine turn or command. Their evidence is in `evidence/<attempt>`.
    pub attempts: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Its agent began a turn without Flab's tools: the engine didn't take them in time.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub without_tools: bool,
    /// The last message of each turn that ended.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<String>,
    /// What its agent asked leave for and didn't get, by the title of the call.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
    /// The checks of the latest attempt that finished, or the command of a `run` stage.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<CheckResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
    /// The agents that its agent started, and those that they started, in the order in which the
    /// engine told about them. Empty if there were none, or if it didn't tell.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<Agent>,
    /// What this visit alone used.
    pub usage: Usage,
}

/// What a run or a visit used, as far as the engines said.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Usage {
    /// Missing if an engine didn't say.
    pub tokens: Option<Tokens>,
    /// Missing if it is unknown, or if nothing was used yet.
    pub cost: Option<Cost>,
    /// More was used than this: a turn is going on or was cut short, or its agent started others.
    /// Engines don't say what those used.
    pub incomplete: bool,
    /// Time spent working. Waiting for a person doesn't count.
    pub seconds: f64,
}

/// What a run may use in all. A limit that is missing isn't set.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Allowed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    /// Time spent working.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// How often each stage of the factory may run.
    pub visits: BTreeMap<String, u64>,
    /// A person accepted that the spending can't be measured.
    pub unmeasured: bool,
}
