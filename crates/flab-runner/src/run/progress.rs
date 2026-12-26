//! What the record of a run adds up to, and what has to happen next.
//!
//! The next step depends only on the record and the request. A runner that takes over after a crash
//! therefore decides exactly what the previous one would have.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flab_factory::{FAILED, Money, PASSED, Target, Work};
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;

use super::prompt::chosen_outcome;
use super::report::{
    About, Allowed, Answer, Branch, Limit, Question, Report, RunResult, State, Usage, Visit,
};
use super::request::Request;
use crate::agents::{Agents, Speaker};
use crate::asker::Asker;
use crate::record::{self, Event, History};
use crate::{Cost, Error, Outcome, Result, Tokens};

const CONTINUE: &str = "continue";
const RETRY: &str = "retry";
const STOP: &str = "stop";

/// What the runner has to do next.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Start a stage. This is its nth visit.
    Enter(String, u64),
    /// Work on the current stage: one engine turn, one command, or its checks.
    Attempt,
    Ask(Question),
    FinishStage(String),
    /// Leave the result, which is this tree, as a branch in the user's repository.
    Deliver(String),
    FinishRun(RunResult, Option<String>),
    /// Nothing: the run has finished, or waits for an answer.
    Rest,
}

pub struct Progress<'a> {
    pub request: &'a Request,
    /// The latest attempt.
    pub attempt: History,
    pub visits: Vec<Visit>,
    pub current: Current,
    pub diff: Option<PathBuf>,
    /// The content of the starting commit and of the working copy, as git trees.
    trees: Option<(String, String)>,
    /// The branch that was about to be created.
    pub planned: Option<Branch>,
    branch: Option<Branch>,
    undelivered: Option<String>,
    /// What a person added to an answer, for the next worker that gets a prompt.
    pub advice: Option<String>,
    question: Option<Question>,
    questions: u32,
    /// Why a person chose not to go on.
    stop: Option<String>,
    end: Option<(RunResult, Option<String>, Option<Asker>)>,

    sessions: Vec<Session>,
    open_session: Option<usize>,
    loading: bool,
    message: Message,
    /// For each visit.
    agents: Vec<Agents>,

    spent: Spent,
    /// For each visit.
    spent_by: Vec<Spent>,
    turn: Turn,
    /// The last sign of life of an attempt that hasn't ended.
    clock: Option<Timestamp>,
    allowed_from: Allowance,
}

/// More about the current visit.
#[derive(Default)]
pub struct Current {
    /// The latest request for permission that has no answer yet.
    asked: Option<Value>,
    /// The worker got its prompt, or was about to.
    pub prompted: bool,
    /// How the latest attempt ended. The outer value is missing if there was none, and the inner
    /// one if it was interrupted.
    pub last: Option<Option<(Outcome, Option<String>)>>,
    /// The latest attempt started a command that Flab runs: that of a `run` stage, or a check.
    command_started: bool,
    /// How many turns ended without a valid outcome.
    unclear: u32,
    /// The working copy when the visit started.
    tree: Option<String>,
    /// A person allowed another attempt.
    granted: bool,
}

/// A conversation with an engine.
pub struct Session {
    pub id: String,
    /// The index of the visit it started in.
    pub visit: usize,
    worker: String,
    /// The working copy changed in one of its turns.
    worked: bool,
    /// It got a prompt. Otherwise it holds nothing worth continuing.
    prompted: bool,
    /// The engine couldn't load it.
    lost: bool,
    cost: Price,
}

/// The message that the engine is writing.
#[derive(Default)]
struct Message {
    id: Option<String>,
    text: String,
}

#[derive(Default)]
struct Spent {
    tokens: Tokens,
    tokens_unknown: bool,
    incomplete: bool,
    time: Duration,
    /// Only for a visit. What a run cost depends on its sessions.
    cost: Price,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Price {
    #[default]
    Nothing,
    Known(Money),
    Unknown,
}

#[derive(Default, PartialEq, Eq)]
enum Turn {
    /// Its usage was recorded, or there is no turn.
    #[default]
    Settled,
    Sent,
    Ended,
}

/// How much was used when a person last allowed more. Limits count from here.
#[derive(Default)]
struct Allowance {
    cost: u64,
    tokens: u64,
    time: Duration,
    visits: BTreeMap<String, u64>,
    /// A person accepted that the spending can't be measured.
    unmeasured: bool,
}

impl<'a> Progress<'a> {
    pub fn load(run_dir: &Path, request: &'a Request) -> Result<Self> {
        Ok(Self::of(request, record::read(run_dir)?))
    }

    /// The content of the starting commit and of the working copy, once there is one.
    pub fn trees(&self) -> Option<(&str, &str)> {
        let (start, now) = self.trees.as_ref()?;
        Some((start, now))
    }

    pub fn of(request: &'a Request, events: impl IntoIterator<Item = (Timestamp, Event)>) -> Self {
        let mut progress = Self {
            request,
            attempt: History::default(),
            visits: Vec::new(),
            current: Current::default(),
            diff: None,
            trees: None,
            planned: None,
            branch: None,
            undelivered: None,
            advice: None,
            question: None,
            questions: 0,
            stop: None,
            end: None,
            sessions: Vec::new(),
            open_session: None,
            loading: false,
            message: Message::default(),
            agents: Vec::new(),
            spent: Spent::default(),
            spent_by: Vec::new(),
            turn: Turn::default(),
            clock: None,
            allowed_from: Allowance::default(),
        };
        for (at, event) in events {
            progress.add(at, &event);
            progress.attempt.add(at, event);
        }
        progress
    }

    fn add(&mut self, at: Timestamp, event: &Event) {
        // The time between a crash and the next runner doesn't count.
        if matches!(event, Event::RunnerStarted { .. }) {
            self.clock = None;
        }
        if let Some(clock) = self.clock {
            let passed = Duration::try_from(at.duration_since(clock)).unwrap_or_default();
            self.spend(|spent| spent.time += passed);
            self.clock = Some(at);
        }
        match event {
            Event::StageStarted { stage, visit } => {
                self.current = Current {
                    tree: self.trees.as_ref().map(|(_, now)| now.clone()),
                    ..Current::default()
                };
                self.visits.push(Visit {
                    stage: stage.clone(),
                    visit: *visit,
                    outcome: None,
                    attempts: Vec::new(),
                    session: None,
                    without_tools: false,
                    said: Vec::new(),
                    refused: Vec::new(),
                    checks: Vec::new(),
                    answer: None,
                    agents: Vec::new(),
                    usage: Usage::default(),
                });
                self.agents.push(Agents::default());
                self.spent_by.push(Spent::default());
            }
            Event::QuestionAsked(question) => {
                self.questions = question.id;
                self.question = Some(question.clone());
            }
            Event::QuestionAnswered {
                answer,
                message,
                by,
                ..
            } => self.add_answer(answer, message.as_deref(), by.as_ref()),
            Event::BranchCreating(branch) => self.planned = Some(branch.clone()),
            Event::BranchCreated(branch) => self.branch = Some(branch.clone()),
            Event::BranchFailed { reason } => {
                self.undelivered = Some(reason.clone());
                self.current.granted = false;
            }
            Event::RunFinished { result, reason, by } => {
                self.end = Some((*result, reason.clone(), by.clone()));
            }
            _ => {}
        }
        // Everything else belongs to a stage.
        let (Some(visit), Some(agents)) = (self.visits.last_mut(), self.agents.last_mut()) else {
            return;
        };
        match event {
            Event::StageFinished { outcome, .. } => visit.outcome = Some(outcome.clone()),
            Event::AttemptStarted { attempt, .. } => {
                visit.attempts.push(*attempt);
                visit.checks.clear();
                // Those of an earlier attempt ended with its engine.
                agents.lose_all();
                self.clock = Some(at);
                self.open_session = None;
                self.loading = false;
                self.current.last = Some(None);
                self.current.command_started = false;
                self.current.granted = false;
            }
            Event::ToolsMissing { .. } => visit.without_tools = true,
            Event::PermissionAsked { request } => self.current.asked = Some(request.clone()),
            Event::PermissionAnswering { option, .. } => {
                if let Some(asked) = self.current.asked.take() {
                    let options = asked["options"].as_array().into_iter().flatten();
                    let allowed = options
                        .filter(|one| {
                            one["kind"]
                                .as_str()
                                .is_some_and(|kind| kind.starts_with("allow"))
                        })
                        .any(|one| one["optionId"].as_str() == option.as_deref());
                    if !allowed && visit.refused.len() < 20 {
                        let title = asked["toolCall"]["title"].as_str().unwrap_or("a tool call");
                        visit.refused.push(title.chars().take(200).collect());
                    }
                }
            }
            Event::SessionLoading { .. } => self.loading = true,
            Event::SessionOpened { session } => {
                visit.session = Some(session.clone());
                agents.open(session);
                self.open_session(session);
            }
            Event::PromptSending { .. } => {
                self.current.prompted = true;
                self.advice = None;
                self.message = Message::default();
                agents.prompt();
                let unsettled = self.turn != Turn::Settled;
                self.spend(|spent| spent.incomplete |= unsettled);
                self.turn = Turn::Sent;
                if let Some(session) = self.open_session {
                    self.sessions[session].prompted = true;
                }
            }
            Event::EngineNotified {
                method,
                params,
                replay: false,
            } => {
                if agents.hear(at, method, params) == Speaker::Main {
                    self.message.add(&params["update"]);
                }
            }
            Event::EngineExited { .. } => agents.lose_all(),
            Event::TurnEnded { .. } => self.turn = Turn::Ended,
            Event::Usage(usage) => self.add_usage(usage),
            Event::WorktreeCreated { tree, .. } => {
                self.trees = Some((tree.clone(), tree.clone()));
                self.current.tree = Some(tree.clone());
            }
            Event::DiffSaved { path, tree } => {
                self.diff = Some(path.clone());
                if let Some((_, now)) = &mut self.trees {
                    now.clone_from(tree);
                }
                if let Some(session) = self.open_session {
                    self.sessions[session].worked |= self.current.tree.as_ref() != Some(tree);
                }
            }
            Event::CheckStarting { .. } => self.current.command_started = true,
            Event::CheckFinished(result) => visit.checks.push(result.clone()),
            Event::Finished { outcome, reason } => {
                self.clock = None;
                self.current.last = Some(Some((*outcome, reason.clone())));
                if let Outcome::Passed | Outcome::Failed | Outcome::Unchecked = outcome
                    && !self.message.text.trim().is_empty()
                {
                    let text = std::mem::take(&mut self.message.text);
                    visit.said.push(text.trim().to_owned());
                }
                if *outcome == Outcome::Unchecked {
                    self.current.unclear += 1;
                }
                if *outcome == Outcome::Error && self.loading {
                    self.lose_session();
                }
            }
            _ => {}
        }
    }

    fn add_answer(&mut self, answer: &str, message: Option<&str>, by: Option<&Asker>) {
        let Some(question) = self.question.take() else {
            return;
        };
        if question.about == About::Stage {
            if let Some(visit) = self.visits.last_mut() {
                visit.answer = Some(Answer {
                    answer: answer.to_owned(),
                    message: message.map(str::to_owned),
                    by: by.cloned(),
                });
            }
            return;
        }
        if answer == STOP {
            let because = message.map(|message| format!(" ({message})"));
            self.stop = Some(format!(
                "a person chose to stop{} when asked: {}",
                because.unwrap_or_default(),
                question.text
            ));
            return;
        }
        self.current.granted = true;
        self.current.unclear = 0;
        if let Some(message) = message {
            self.advice = Some(message.to_owned());
        }
        if let About::Limits(limits) = question.about {
            for limit in limits {
                self.allow_more(limit, &question.stage);
            }
        }
    }

    fn allow_more(&mut self, limit: Limit, stage: &str) {
        match limit {
            Limit::Cost => match self.cost() {
                Price::Known(money) => self.allowed_from.cost = money.micros,
                Price::Nothing | Price::Unknown => self.allowed_from.unmeasured = true,
            },
            Limit::Tokens if self.spent.tokens_unknown => self.allowed_from.unmeasured = true,
            Limit::Tokens => self.allowed_from.tokens = self.spent.tokens.total,
            Limit::Time => self.allowed_from.time = self.spent.time,
            Limit::Visits => {
                if self.request.continue_counts_all_stages {
                    // Give as much again to every stage, so one round of work asks once.
                    // A stage that hasn't been asked about must not get fewer visits than before.
                    let mut stages: std::collections::BTreeSet<String> = self
                        .visits
                        .iter()
                        .map(|visit| visit.stage.clone())
                        .collect();
                    stages.insert(stage.to_owned());
                    for stage_name in stages {
                        let visits = self.visits_of(&stage_name);
                        self.allowed_from.visits.insert(stage_name, visits);
                    }
                } else {
                    // Old runs: "continue" gives as much again only to the stage that was asked.
                    let visits = self.visits_of(stage);
                    self.allowed_from.visits.insert(stage.to_owned(), visits);
                }
            }
        }
    }

    fn open_session(&mut self, id: &str) {
        let visit = self.visits.len() - 1;
        let Some(worker) = self.worker_of(visit).map(str::to_owned) else {
            return;
        };
        let known = |session: &Session| session.worker == worker && session.id == id;
        let index = self.sessions.iter().rposition(known);
        self.open_session = index.filter(|_| self.loading).or_else(|| {
            self.sessions.push(Session {
                id: id.to_owned(),
                visit,
                worker,
                worked: false,
                prompted: false,
                lost: false,
                cost: Price::Nothing,
            });
            Some(self.sessions.len() - 1)
        });
        self.loading = false;
    }

    /// Without this, trying again would fail in the same way forever.
    fn lose_session(&mut self) {
        if let Some(session) = self.session_index() {
            self.sessions[session].lost = true;
        }
    }

    fn add_usage(&mut self, usage: &crate::Usage) {
        let turn = std::mem::take(&mut self.turn);
        if turn == Turn::Settled {
            return;
        }
        let cut_short = turn == Turn::Sent;
        // No engine says how many tokens the agents used that its agent started.
        let helped = self.agents.last().is_some_and(Agents::helped);
        self.spend(|spent| {
            spent.incomplete |= cut_short || helped;
            match &usage.tokens {
                Some(tokens) => spent.tokens.add(tokens),
                None => spent.tokens_unknown |= !cut_short,
            }
        });
        let Some(session) = self.open_session else {
            return;
        };
        let used_nothing = usage.tokens.as_ref().is_some_and(|used| used.total == 0);
        let cost = match &usage.session_cost {
            Some(cost) => Price::Known(money(cost)),
            None if used_nothing || cut_short => return,
            None => Price::Unknown,
        };
        let before = std::mem::replace(&mut self.sessions[session].cost, cost.clone());
        if let Some(visit) = self.spent_by.last_mut() {
            visit.cost = std::mem::take(&mut visit.cost).plus(cost.since(before));
        }
    }

    /// Counts something for the run and for the current visit.
    fn spend(&mut self, add: impl Fn(&mut Spent)) {
        add(&mut self.spent);
        self.spent_by.last_mut().map(add);
    }

    /// What the whole run cost. Unknown as soon as part of it is.
    fn cost(&self) -> Price {
        let costs = self.sessions.iter().map(|session| session.cost.clone());
        costs.fold(Price::Nothing, Price::plus)
    }

    /// The session that the current stage's worker continues. Without one, it starts fresh.
    ///
    /// A worker gets its work back if it changed the working copy before, or if its own stage sends
    /// it back. One that only looked, such as a reviewer, looks with fresh eyes each time.
    pub fn session(&self) -> Option<&Session> {
        Some(&self.sessions[self.session_index()?])
    }

    fn session_index(&self) -> Option<usize> {
        let visit = self.visits.len().checked_sub(1)?;
        let worker = self.worker_of(visit)?;
        let sent_back = visit > 0 && self.worker_of(visit - 1) == Some(worker);
        self.sessions.iter().rposition(|session| {
            session.worker == worker
                && session.prompted
                && !session.lost
                && (session.worked || sent_back || session.visit == visit)
        })
    }

    /// The worker of the nth visit, if the stage has one.
    fn worker_of(&self, visit: usize) -> Option<&'a str> {
        match &self.request.stage(&self.visits[visit].stage).work {
            Work::Worker { worker, .. } => Some(worker),
            _ => None,
        }
    }

    /// Whether the current stage only has checks, and nothing but them ran in the working copy. Then
    /// it is made again before they run again: what they left there isn't the code that they are
    /// about, and could make them pass.
    pub fn checks_start_over(&self) -> bool {
        let stage = self.stage();
        let mut visits = self.visits.iter();
        matches!(stage.work, Work::Checks { .. })
            && visits.all(|visit| {
                visit.stage == stage.name
                    || matches!(self.request.stage(&visit.stage).work, Work::Ask { .. })
            })
    }

    /// The definition of the current stage.
    pub fn stage(&self) -> &'a flab_factory::Stage {
        let visit = self.visits.last().expect("a stage was started");
        self.request.stage(&visit.stage)
    }

    pub fn has_ended(&self) -> bool {
        self.end.is_some()
    }

    /// Whether this is an answer to the question that is open now.
    pub fn check_answer(&self, question: u32, answer: &str) -> Result<()> {
        if question == 0 || question > self.questions {
            return Err(Error::Invalid(format!("there is no question {question}")));
        }
        let open = self.question.as_ref().filter(|open| open.id == question);
        let open = open.filter(|_| !self.has_ended());
        let options = &open.ok_or(Error::Outdated(question))?.options;
        if options.iter().any(|option| option == answer) {
            Ok(())
        } else {
            Err(Error::Invalid(format!(
                "`{answer}` doesn't answer question {question}. The options are {}",
                options.join(", ")
            )))
        }
    }

    pub fn next(&self) -> Step {
        if self.has_ended() || self.question.is_some() {
            return Step::Rest;
        }
        if let Some(reason) = &self.stop {
            return Step::FinishRun(RunResult::Failed, Some(reason.clone()));
        }
        let Some(visit) = self.visits.last() else {
            return self.enter(&self.request.factory.start);
        };
        let stage = self.request.stage(&visit.stage);
        let Some(outcome) = &visit.outcome else {
            return self.work(stage, visit);
        };
        match stage.target(outcome) {
            Some(Target::Stage(next)) => self.enter(next),
            Some(Target::Done) => self.deliver(&stage.name),
            Some(Target::Stopped) => Step::FinishRun(
                RunResult::Failed,
                Some(format!("stage `{}` ended with `{outcome}`", stage.name)),
            ),
            None => unreachable!("only outcomes that the stage has are recorded"),
        }
    }

    fn deliver(&self, stage: &str) -> Step {
        let done = Step::FinishRun(RunResult::Succeeded, None);
        if self.branch.is_some() {
            return done;
        }
        if let Some(reason) = &self.undelivered
            && !self.current.granted
        {
            let text = format!("The result couldn't be saved as a branch: {reason}. Try again?");
            return self.ask(stage, About::Trouble, text, &[RETRY, STOP]);
        }
        match &self.trees {
            Some((start, now)) if start != now => Step::Deliver(now.clone()),
            // Nothing changed, so there is no result to leave.
            _ => done,
        }
    }

    fn enter(&self, name: &str) -> Step {
        let visits = self.visits_of(name);
        let allowed_from = self.allowed_from.visits.get(name).copied();
        let mut reached = match self.request.stage(name).work {
            // Asking a person spends nothing.
            Work::Ask { .. } => Vec::new(),
            _ => self.reached(),
        };
        if visits - allowed_from.unwrap_or(0) >= self.request.factory.limits.visits() {
            reached.push(Limit::Visits);
        }
        if reached.is_empty() {
            Step::Enter(name.to_owned(), visits + 1)
        } else {
            self.ask_about_limits(name, reached)
        }
    }

    /// What to do in a stage that has no outcome yet.
    fn work(&self, stage: &flab_factory::Stage, visit: &Visit) -> Step {
        let interrupted = match &stage.work {
            Work::Ask { question } => {
                return match &visit.answer {
                    Some(answer) => Step::FinishStage(answer.answer.clone()),
                    None => {
                        let options = stage.next.iter().map(|route| route.outcome.as_str());
                        let options: Vec<_> = options.collect();
                        self.ask(&stage.name, About::Stage, question.clone(), &options)
                    }
                };
            }
            Work::Run { command } => Some(format!(
                "The command of stage `{}` was interrupted, so its result is unknown: \
                 `{command}`. Run it again?",
                stage.name
            )),
            Work::Checks { checks } => Some(format!(
                "The checks of stage `{}` were interrupted, so their result is unknown: {}. Run \
                 them again?",
                stage.name,
                checks.join(", ")
            )),
            Work::Worker { .. } | Work::Foreman { .. } => None,
        };

        let name = &stage.name;
        let last = self.current.last.as_ref().and_then(Option::as_ref);
        let trouble = match last {
            Some((Outcome::Passed, _)) => return Step::FinishStage(PASSED.to_owned()),
            Some((Outcome::Failed, _)) => return Step::FinishStage(FAILED.to_owned()),
            Some((Outcome::Unchecked, _)) => {
                let said = visit.said.last().map_or("", String::as_str);
                if let Some(outcome) = chosen_outcome(stage, said) {
                    return Step::FinishStage(outcome.to_owned());
                }
                // After the first time, the worker gets a reminder.
                (self.current.unclear > 1).then(|| {
                    format!(
                        "Stage `{name}` didn't end with a valid outcome, not even after a \
                         reminder. Try again?"
                    )
                })
            }
            Some((Outcome::Error | Outcome::TimedOut, reason)) => {
                let reason = reason.as_deref().unwrap_or("something broke");
                Some(format!(
                    "Stage `{name}` couldn't finish: {reason}. Try again?"
                ))
            }
            Some((Outcome::Cancelled, _)) | None => None,
        };
        let granted = self.current.granted;
        if let Some(text) = trouble.filter(|_| !granted) {
            return self.ask(name, About::Trouble, text, &[RETRY, STOP]);
        }
        let reached = self.reached();
        if !reached.is_empty() {
            return self.ask_about_limits(name, reached);
        }
        // Unlike an engine, a command can't look at what it did before.
        if let Some(text) = interrupted
            && self.current.command_started
            && !granted
        {
            return self.ask(name, About::Trouble, text, &[RETRY, STOP]);
        }
        Step::Attempt
    }

    fn ask(&self, stage: &str, about: About, text: String, options: &[&str]) -> Step {
        Step::Ask(Question {
            id: self.questions + 1,
            about,
            stage: stage.to_owned(),
            text,
            options: options.iter().map(|&option| option.to_owned()).collect(),
        })
    }

    fn ask_about_limits(&self, stage: &str, reached: Vec<Limit>) -> Step {
        let limits = &self.request.factory.limits;
        let from = &self.allowed_from;
        let mut text = String::new();
        let least = if self.spent.incomplete {
            "at least "
        } else {
            ""
        };
        for limit in &reached {
            text += &match limit {
                Limit::Cost => {
                    let limit = limits.cost.as_ref().expect("a limit that was reached");
                    let allowed = Money {
                        micros: from.cost.saturating_add(limit.micros),
                        ..limit.clone()
                    };
                    match self.cost() {
                        Price::Known(used) if used.currency == limit.currency => {
                            format!("The run cost {least}{used} and may cost {allowed}. ")
                        }
                        Price::Known(used) => {
                            format!("The run cost {used}, which can't be compared to {allowed}. ")
                        }
                        Price::Nothing | Price::Unknown => format!(
                            "The cost of the run is unknown, so Flab can't keep it below {allowed}. "
                        ),
                    }
                }
                Limit::Tokens if self.spent.tokens_unknown => {
                    "It is unknown how many tokens the run used, so Flab can't limit them. ".into()
                }
                Limit::Tokens => format!(
                    "The run used {least}{} tokens and may use {}. ",
                    self.spent.tokens.total,
                    from.tokens
                        .saturating_add(limits.tokens.unwrap_or_default())
                ),
                Limit::Time => format!(
                    "The run worked for {} and may work for {}. ",
                    show(self.spent.time),
                    show(from.time.saturating_add(limits.time.unwrap_or_default()))
                ),
                Limit::Visits => {
                    let visits = self.visits_of(stage);
                    format!("Stage `{stage}` ran {visits} times and may not run again. ")
                }
            };
        }

        // What "continue" does, in plain words. For visits, say the real number of more times.
        // For cost, tokens and time, keep the original wording. If both are reached, say both.
        let visits_reached = reached.contains(&Limit::Visits);
        let every_stage = visits_reached && self.request.continue_counts_all_stages;
        let others = reached.iter().any(|limit| *limit != Limit::Visits);
        let more = match limits.visits() {
            1 => "once more".to_owned(),
            visits => format!("{visits} more times"),
        };
        let stage_part = if every_stage {
            format!("every stage may run {more}")
        } else {
            format!("`{stage}` may run {more}")
        };
        if visits_reached && others {
            text += &format!(
                "Continue, so that {stage_part}, and everything else as much again, or stop?"
            );
        } else if visits_reached {
            text += &format!("Continue, so that {stage_part}, or stop?");
        } else {
            text += "Continue with as much again, or stop?";
        }

        self.ask(stage, About::Limits(reached), text, &[CONTINUE, STOP])
    }

    fn visits_of(&self, stage: &str) -> u64 {
        let visits = self.visits.iter().filter(|visit| visit.stage == stage);
        visits.count() as u64
    }

    /// The limits of the whole run that were reached. If there are spending limits and none of them
    /// can be measured, nothing would ever stop the run, so they count as reached.
    fn reached(&self) -> Vec<Limit> {
        let limits = &self.request.factory.limits;
        let from = &self.allowed_from;
        // The inner value is missing if it can't be measured.
        let cost = limits.cost.as_ref().map(|limit| match self.cost() {
            Price::Nothing => Some(false),
            Price::Known(used) if used.currency == limit.currency => {
                Some(used.micros.saturating_sub(from.cost) >= limit.micros)
            }
            Price::Known(_) | Price::Unknown => None,
        });
        let tokens = limits.tokens.map(|limit| {
            let used = self.spent.tokens.total - from.tokens;
            (!self.spent.tokens_unknown).then_some(used >= limit)
        });
        let blind = !from.unmeasured
            && (cost.is_some() || tokens.is_some())
            && [cost, tokens].iter().flatten().all(Option::is_none);
        let time = self.time_left().is_some_and(|left| left.is_zero());

        [
            (Limit::Cost, cost.map(|reached| reached.unwrap_or(blind))),
            (
                Limit::Tokens,
                tokens.map(|reached| reached.unwrap_or(blind)),
            ),
            (Limit::Time, Some(time)),
        ]
        .into_iter()
        .filter(|(_, reached)| *reached == Some(true))
        .map(|(limit, _)| limit)
        .collect()
    }

    /// How long the run may still work, if there is a limit.
    pub fn time_left(&self) -> Option<Duration> {
        let limit = self.request.factory.limits.time?;
        let used = self.spent.time.saturating_sub(self.allowed_from.time);
        Some(limit.saturating_sub(used))
    }

    /// What the limits come to now.
    fn allowed(&self) -> Allowed {
        let limits = &self.request.factory.limits;
        let from = &self.allowed_from;
        let visits = self.request.factory.stages.iter().map(|stage| {
            let before = from.visits.get(&stage.name).copied().unwrap_or(0);
            (stage.name.clone(), before.saturating_add(limits.visits()))
        });
        Allowed {
            cost: limits.cost.as_ref().map(|limit| {
                let money = Money {
                    micros: from.cost.saturating_add(limit.micros),
                    currency: limit.currency.clone(),
                };
                let shown = money.shown();
                Cost {
                    amount: shown.amount,
                    currency: shown.currency,
                }
            }),
            tokens: limits.tokens.map(|limit| from.tokens.saturating_add(limit)),
            seconds: limits
                .time
                .map(|limit| from.time.saturating_add(limit).as_secs()),
            visits: visits.collect(),
            unmeasured: from.unmeasured,
        }
    }

    /// `alive` says whether a runner is working on it.
    pub fn report(mut self, alive: bool) -> Report {
        let allowed = self.allowed();
        self.spent.cost = self.cost();
        // The turn that is going on belongs to the latest visit.
        let unsettled = self.turn != Turn::Settled;
        self.spend(|spent| spent.incomplete |= unsettled);
        for (visit, spent) in self.visits.iter_mut().zip(self.spent_by) {
            visit.usage = spent.usage();
        }
        for (visit, mut agents) in self.visits.iter_mut().zip(self.agents) {
            if !alive {
                agents.lose_all();
            }
            visit.agents = agents.into_list();
        }
        let state = match (self.end, self.question) {
            (Some((result, reason, cancelled_by)), _) => State::Finished {
                result,
                reason,
                cancelled_by,
            },
            (None, Some(question)) => State::Waiting { question },
            (None, None) if alive => State::Running,
            (None, None) if self.visits.is_empty() => State::Queued,
            (None, None) => State::Unknown,
        };
        let mut unknown = self.attempt.report(alive).unknown;
        if let (Some(planned), None, None) = (&self.planned, &self.branch, &self.undelivered) {
            unknown.push(format!("branch: {}", planned.name));
        }
        Report {
            state,
            factory: self.request.factory.name.clone(),
            visits: self.visits,
            usage: self.spent.usage(),
            allowed,
            diff: self.diff,
            branch: self.branch,
            unknown,
        }
    }
}

impl Spent {
    fn usage(self) -> Usage {
        let cost = match self.cost {
            Price::Known(money) => Some(Cost {
                amount: money.micros as f64 / 1e6,
                currency: money.currency,
            }),
            Price::Nothing | Price::Unknown => None,
        };
        Usage {
            tokens: (!self.tokens_unknown).then_some(self.tokens),
            cost,
            incomplete: self.incomplete,
            seconds: self.time.as_secs_f64(),
        }
    }
}

impl Price {
    /// Unknown as soon as part of it is.
    fn plus(self, other: Self) -> Self {
        match (self, other) {
            (total, Self::Nothing) => total,
            (Self::Nothing, other) => other,
            (Self::Known(total), Self::Known(other)) if total.currency == other.currency => {
                Self::Known(Money {
                    micros: total.micros.saturating_add(other.micros),
                    ..total
                })
            }
            _ => Self::Unknown,
        }
    }

    /// What was added since a session cost `before`.
    fn since(self, before: Self) -> Self {
        match (self, before) {
            (now, Self::Nothing) => now,
            (Self::Known(now), Self::Known(before)) if now.currency == before.currency => {
                Self::Known(Money {
                    micros: now.micros.saturating_sub(before.micros),
                    ..now
                })
            }
            _ => Self::Unknown,
        }
    }
}

impl Message {
    /// Keeps only the text of the last message, which starts after the last tool call.
    fn add(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("tool_call") => *self = Self::default(),
            Some("agent_message_chunk") => {
                let id = update["messageId"].as_str();
                if id != self.id.as_deref() {
                    self.text.clear();
                    self.id = id.map(str::to_owned);
                }
                self.text += update["content"]["text"].as_str().unwrap_or_default();
            }
            _ => {}
        }
    }
}

/// Exact, so that adding up many small costs doesn't miss a limit.
fn money(cost: &Cost) -> Money {
    Money {
        // Negative or absurd amounts end up at the closest valid one.
        micros: (cost.amount * 1e6).round() as u64,
        currency: cost.currency.clone(),
    }
}

/// Like `1h 30m`, in whole seconds unless it is shorter than that.
fn show(time: Duration) -> String {
    let whole = Duration::from_secs(time.as_secs());
    let time = if whole.is_zero() { time } else { whole };
    let time = SignedDuration::try_from(time).unwrap_or(SignedDuration::MAX);
    format!("{time:#}")
}
