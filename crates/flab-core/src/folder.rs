//! Reads the folder of a run, which is the only truth about it.
//!
//! Next to what the runner writes, there is an `origin.json` that says where the run comes from, a
//! `runner.log` with what its runners complained about, and an `operations.jsonl` with what its agents
//! asked Flab for.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};
use std::time::Duration;

use flab_factory::{Factory, Target, Work as StageWork};
use flab_runner::asker::{self, Asker, Turn};
use flab_runner::run::{
    self, About as RunAbout, AgentState, Answer, Request, RunResult, Span, SpanState, State, Usage,
};
use flab_runner::{CheckResult, Event, Stopped};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::NotesThen;
use crate::error::at;
use crate::map::{StageAgent, of_visit};
use crate::model::{
    About, Answered, AskedTool, Content, ContextEntry, Does, Evidence, FailedCheck, FileWarning,
    GoalThen, Of, Operation, Ref, Resumed, Route, Run, ShownText, Source, Stage, Status, Summary,
    Visit, VisitState, Work,
};
use crate::{Error, Result};

/// Files larger than this are warned about.
const LARGE_FILE: u64 = 1_048_576;

const ORIGIN: &str = "origin.json";
const EVIDENCE: &str = "evidence";
const OPERATIONS: &str = "operations.jsonl";
/// What the runners of this run complained about.
pub const LOG: &str = "runner.log";

/// A work item as it was when a run started.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorkThen {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub title: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    pub created: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub created_by: Option<Asker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
}

/// Where a run comes from. The runner doesn't need to know.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Origin {
    /// A copy. If the item has no file, Flab makes one from this. Otherwise the file counts. Missing if
    /// the run is about a branch that no work item was made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<WorkThen>,
    /// The goal that the item was for then, and what the workers read about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<GoalThen>,
    /// Which notes of the product the run can read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<NotesThen>,
    /// Missing if the run is about a tool.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Somebody asked an agent for it. Then there is no work item, and `work` only has the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<AskedTool>,
    /// The branch from elsewhere that the run works on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Of>,
    /// That branch is a stranger's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stranger: Option<Stranger>,
    /// The commit of the Flab repository that the factory was read from. For Flab's own factory, the
    /// version of Flab.
    pub factory_commit: String,
    pub created: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub started_by: Option<Asker>,
    /// The client's own name for the request, if it gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Stranger {
    /// The default branch of the repository then. What is in it isn't a stranger's any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_branch: Option<String>,
}

impl From<Work> for WorkThen {
    fn from(work: Work) -> Self {
        Self {
            reference: work.reference,
            title: work.title,
            text: work.text,
            product: work.product,
            created: work.created.unwrap_or_else(Timestamp::now),
            created_by: work.created_by,
            source: work.source,
        }
    }
}

impl Origin {
    /// An earlier version of Flab only noted who opened the pull request.
    pub fn stranger(&self) -> Option<Stranger> {
        let is_known = |of: &&Of| of.from.is_stranger();
        let known = self.of.as_ref().filter(is_known);
        self.stranger.clone().or(known.map(|_| Stranger::default()))
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let path = dir.join(ORIGIN);
        let json = serde_json::to_vec_pretty(self).expect("an origin is valid JSON");
        fs::write(&path, json).map_err(at(&path))
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(ORIGIN);
        let json = fs::read(&path).map_err(at(&path))?;
        serde_json::from_slice(&json)
            .map_err(|error| Error::Failed(format!("{}: {error}", path.display())))
    }
}

pub struct Folder {
    pub origin: Option<Origin>,
    pub run: Run,
    /// The number of events, except for what the engine says. More of them mean that the run got
    /// further.
    pub steps: usize,
}

/// Differs whenever something in the folder may have changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    /// How long the record was.
    pub length: u64,
    record: String,
    others: String,
}

pub fn stamp(dir: &Path) -> Stamp {
    stamp_with(dir, &["run.json", ORIGIN, LOG, OPERATIONS])
}

fn stamp_with(dir: &Path, others: &[&str]) -> Stamp {
    let file = |name: &str| {
        let file = fs::metadata(dir.join(name)).ok();
        file.map(|file| (file.len(), file.modified().ok()))
    };
    let record = file("events.jsonl");
    let others: Vec<_> = others.iter().map(|name| file(name)).collect();
    Stamp {
        length: record.map_or(0, |(length, _)| length),
        record: format!("{record:?}"),
        others: format!("{:?} {others:?}", run::has_runner(dir).ok()),
    }
}

/// The same for the folder of a conversation.
pub fn talk_stamp(dir: &Path) -> Stamp {
    let others = [
        "conversation.json",
        "said.jsonl",
        crate::removal::COPY_REMOVED,
        crate::works_on::FILE,
        crate::tools::SHOWN_FILE,
        crate::tools::DRAFT_FILES[0],
    ];
    let mut stamp = stamp_with(dir, &others);
    // Only then, so that every other conversation keeps its stamp.
    if crate::removal::is_removing(dir) {
        stamp.others.push_str(" removing");
    }
    stamp
}

/// Whether all that happened between these stamps, and after byte `heard` of the record, is that the
/// engine said something. That is by far the most frequent event, and changes nothing here, unless
/// it's about the agents that others started, or about what the summary itself says.
pub fn only_talk(dir: &Path, before: &Stamp, now: &Stamp, heard: u64) -> bool {
    let of_a_conversation = dir.join("conversation.json").exists();
    before.others == now.others
        && now.length > before.length
        && run::events(dir, heard).is_ok_and(|new| {
            new.unreadable == 0
                && new.events.iter().all(|(_, event)| {
                    is_talk(event) && !(of_a_conversation && may_set_tasks(event))
                })
        })
}

/// Whether a conversation's list of tasks can be another one after this: ACP's `plan`, or the end
/// of a tool call, which is how OpenCode sets its list. That end doesn't name the tool. A run shows
/// no list, and reading one is dearer than reading what is new in a conversation.
fn may_set_tasks(event: &Event) -> bool {
    let Event::EngineNotified {
        params,
        replay: false,
        ..
    } = event
    else {
        return false;
    };
    let update = &params["update"];
    match update["sessionUpdate"].as_str() {
        Some("plan") => true,
        Some("tool_call_update") => update["status"] == "completed",
        _ => false,
    }
}

fn is_talk(event: &Event) -> bool {
    match event {
        Event::EngineNotified {
            method,
            params,
            replay,
        } => *replay || !(run::is_about_agents(method, params) || is_about_the_summary(params)),
        _ => false,
    }
}

/// What the engine says beside its words, and a conversation shows outside of its entries: what
/// runs after a turn, the tokens of a turn that it began by itself, its mode, its commands, its
/// title and how full its context is, which can come after the turn.
fn is_about_the_summary(params: &serde_json::Value) -> bool {
    let update = &params["update"];
    let meta = &update["_meta"];
    let kind = update["sessionUpdate"].as_str();
    !meta["flab/running"].is_null()
        || !meta["flab/tokens"].is_null()
        || matches!(
            kind,
            Some("config_option_update" | "available_commands_update" | "usage_update")
        )
        // Also with `null`, which takes the title away.
        || kind == Some("session_info_update") && update.get("title").is_some()
}

/// Reads as much as possible. What can't be read is listed as a problem of the run.
pub fn read(dir: &Path, id: &str) -> Folder {
    let mut problems = Vec::new();
    let mut keep = |error: Error| problems.push(error.to_string());
    let origin = Origin::load(dir).map_err(&mut keep).ok();
    let request = Request::load(dir).map_err(|error| keep(error.into())).ok();
    // The report comes first, so the events are at least as new.
    let report = request.as_ref().and_then(|_| {
        let report = run::inspect(dir).map_err(|error| keep(error.into()));
        report.ok()
    });
    let record = report.as_ref().and_then(|_| {
        let record = run::events(dir, 0).map_err(|error| keep(error.into()));
        record.ok()
    });

    let state = report
        .as_ref()
        .map_or(State::Unknown, |report| report.state.clone());
    if let Some(record) = &record
        && record.unreadable > 0
        && state != State::Running
    {
        problems.push(match record.unreadable {
            1 => "one line of the record can't be read".to_owned(),
            count => format!("{count} lines of the record can't be read"),
        });
    }

    if state == State::Unknown
        && let Ok(log) = fs::read_to_string(dir.join(LOG))
        && let Some(last) = log.lines().rfind(|line| !line.trim().is_empty())
    {
        problems.push(format!("a runner said: {last}"));
    }

    let events = record.map(|record| record.events).unwrap_or_default();
    let is_waiting = matches!(state, State::Waiting { .. });
    let limit_context = if is_waiting {
        let report_visits = report.as_ref().map_or(&[] as &[_], |r| r.visits.as_slice());
        context_of(&state, dir, report_visits)
    } else {
        Vec::new()
    };
    let work = origin.as_ref().and_then(|origin| origin.work.as_ref());
    let title = match (work, &request) {
        (Some(work), _) => work.title.clone(),
        (None, Some(request)) => run::title(&request.work_item).to_owned(),
        (None, None) => "Unreadable run".to_owned(),
    };
    let of = origin.as_ref().and_then(|origin| origin.of.clone());
    let checked_here = of.as_ref().map(|_| {
        let known = request.as_ref().zip(report.as_ref());
        known.map_or(Status::Unknown, |(request, report)| {
            checked_here(request, &report.visits)
        })
    });
    let start = request
        .as_ref()
        .map(|request| request.factory.start.clone());
    let stages = request
        .as_ref()
        .map_or_else(Vec::new, |request| stages(&request.factory));
    let limits = request
        .as_ref()
        .map(|request| request.factory.limits.shown());
    let factory = request.as_ref().zip(origin.as_ref());
    let summary = Summary {
        repository: Vec::new(),
        reference: Ref::run(id),
        title,
        work: origin
            .as_ref()
            .filter(|origin| origin.tool.is_none())
            .and_then(|origin| Some(origin.work.as_ref()?.reference.clone())),
        product: origin.as_ref().and_then(|origin| origin.product.clone()),
        tool: origin.as_ref().and_then(|origin| origin.tool.clone()),
        of,
        checked_here,
        factory: factory
            .map(|(request, origin)| format!("{}@{}", request.factory.name, origin.factory_commit)),
        commit: request.map(|request| request.commit),
        created: origin.as_ref().map(|origin| origin.created),
        started_by: origin.as_ref().and_then(|origin| origin.started_by.clone()),
        ended: events
            .iter()
            .rev()
            .find_map(|(at, event)| matches!(event, Event::RunFinished { .. }).then_some(*at)),
        state,
        problems,
    };

    let operations = operations(dir);
    let steps = events.iter().filter(|(_, event)| !is_talk(event)).count() + operations.len();
    let file_warnings = if is_waiting {
        warning(dir, &events)
    } else {
        Vec::new()
    };
    let goal = origin.as_ref().and_then(|origin| origin.goal.clone());
    let run = match report {
        Some(report) => Run {
            visits: visits(
                id,
                &stages,
                &report,
                &events,
                &evidence(id, &events, &stages),
                &operations,
            ),
            answers: answers(&events),
            asked: asked(&events),
            resumed: resumed(&events),
            summary,
            start,
            stages,
            usage: report.usage,
            limits,
            allowed: Some(report.allowed),
            branch: report.branch,
            goal,
            unknown: report.unknown,
            warning: file_warnings,
            context: limit_context,
        },
        None => Run {
            summary,
            start,
            stages,
            usage: Usage::default(),
            limits,
            allowed: None,
            visits: Vec::new(),
            answers: Vec::new(),
            asked: Vec::new(),
            resumed: Vec::new(),
            branch: None,
            goal,
            unknown: Vec::new(),
            warning: file_warnings,
            context: limit_context,
        },
    };
    Folder { origin, run, steps }
}

/// What the checks of the product say about the commit that a run began with.
///
/// Only those count that ran before anybody could change the working copy. All of them have to have
/// passed, each by itself, whatever the factory asks for.
fn checked_here(request: &Request, visits: &[run::Visit]) -> Status {
    let mut results: HashMap<&str, &CheckResult> = HashMap::new();
    for visit in visits {
        let stage = request.factory.stage(&visit.stage);
        match stage.map(|stage| &stage.work) {
            Some(StageWork::Checks { .. }) => {
                let last = visit
                    .checks
                    .iter()
                    .map(|check| (check.name.as_str(), check));
                results.extend(last);
            }
            Some(StageWork::Ask { .. }) => {}
            _ => break,
        }
    }
    let result = |name: &str| {
        results
            .get(name)
            .map_or(Status::Unknown, |it| by_itself(it))
    };
    let mut all = request.checks.iter().map(|check| result(&check.name));
    if all.clone().any(|status| status == Status::Failed) {
        Status::Failed
    } else if !request.checks.is_empty() && all.all(|status| status == Status::Passed) {
        Status::Passed
    } else {
        Status::Unknown
    }
}

/// What the run pinned, without the prompts.
fn stages(factory: &Factory) -> Vec<Stage> {
    let stages = factory.stages.iter().map(|stage| Stage {
        name: stage.name.clone(),
        does: match &stage.work {
            StageWork::Worker { worker, checks } => {
                let settings = factory.workers.get(worker);
                Does::Worker {
                    worker: worker.clone(),
                    engine: settings.map_or_else(String::new, |worker| worker.engine.clone()),
                    model: settings.and_then(|worker| worker.model.clone()),
                    checks: checks.clone(),
                }
            }
            StageWork::Checks { checks } => Does::Checks {
                checks: checks.clone(),
            },
            StageWork::Run { command } => Does::Run {
                command: command.clone(),
            },
            StageWork::Ask { question } => Does::Ask {
                question: question.clone(),
            },
            StageWork::Foreman {
                foreman, workers, ..
            } => Does::Foreman {
                foreman: foreman.clone(),
                workers: workers.clone(),
            },
        },
        next: stage
            .next
            .iter()
            .map(|route| Route {
                outcome: route.outcome.clone(),
                to: match &route.to {
                    Target::Stage(name) => name.clone(),
                    Target::Done => "done".to_owned(),
                    Target::Stopped => "stopped".to_owned(),
                },
            })
            .collect(),
    });
    stages.collect()
}

/// The state of the agent of a stage. Without an outcome, the record says why only if somebody
/// cancelled the run. Otherwise the engine may have failed, or nobody saw it end.
fn stage_agent(visit: VisitState, has_outcome: bool, was_cancelled: bool) -> AgentState {
    match visit {
        VisitState::Running => AgentState::Working,
        VisitState::Waiting => AgentState::Waiting,
        VisitState::Finished if has_outcome => AgentState::Done,
        VisitState::Finished if was_cancelled => AgentState::Stopped,
        VisitState::Finished | VisitState::Unknown => AgentState::Unknown,
    }
}

fn is_cancelled(state: &State) -> bool {
    matches!(
        state,
        State::Finished {
            result: RunResult::Cancelled,
            ..
        }
    )
}

fn visits(
    run: &str,
    stages: &[Stage],
    report: &run::Report,
    events: &[(Timestamp, Event)],
    evidence: &[(u32, Evidence)],
    operations: &[Recorded],
) -> Vec<Visit> {
    let mut started = events
        .iter()
        .filter_map(|(at, event)| matches!(event, Event::StageStarted { .. }).then_some(*at));
    // A stage ends when it says so, or with the run.
    let mut ends = Vec::new();
    for (at, event) in events {
        match event {
            Event::StageStarted { .. } => ends.push(None),
            Event::StageFinished { .. } | Event::RunFinished { .. } => {
                if let Some(end) = ends.last_mut() {
                    end.get_or_insert(*at);
                }
            }
            _ => {}
        }
    }
    let mut latest_diff = None;
    let visits = report.visits.iter().enumerate().map(|(index, visit)| {
        let is_current = index + 1 == report.visits.len();
        let state = match &report.state {
            _ if visit.outcome.is_some() || !is_current => VisitState::Finished,
            State::Running => VisitState::Running,
            State::Waiting { .. } => VisitState::Waiting,
            State::Finished { .. } => VisitState::Finished,
            State::Queued | State::Unknown => VisitState::Unknown,
        };
        let from_attempt = |wanted: u32| {
            let found = evidence
                .iter()
                .filter(move |(attempt, _)| *attempt == wanted);
            found.map(|(_, evidence)| evidence.clone())
        };
        let evidence: Vec<_> = match visit.attempts.last() {
            Some(attempt) => from_attempt(*attempt).collect(),
            None => latest_diff.iter().cloned().collect(),
        };
        if let Some(diff) = evidence.iter().find(|one| one.about == About::Diff) {
            latest_diff = Some(diff.clone());
        }
        let started = started.next();
        let ended = ends.get(index).copied().flatten();
        let worker = stages.iter().find(|one| one.name == visit.stage);
        let agents = match (worker.map(|stage| &stage.does), &visit.session) {
            (Some(Does::Worker { worker, .. }), Some(_)) => {
                let main = StageAgent {
                    run,
                    stage: &visit.stage,
                    visit: visit.visit,
                    worker,
                    state: stage_agent(
                        state,
                        visit.outcome.is_some(),
                        is_current && is_cancelled(&report.state),
                    ),
                    started,
                    ended,
                    cost: visit.usage.cost.clone(),
                };
                of_visit(main, &visit.agents)
            }
            _ => Vec::new(),
        };
        Visit {
            stage: visit.stage.clone(),
            state,
            started,
            ended,
            outcome: visit.outcome.clone(),
            seconds: (!visit.attempts.is_empty()).then_some(visit.usage.seconds),
            usage: visit.session.is_some().then(|| visit.usage.clone()),
            without_tools: visit.without_tools,
            said: visit.said.clone(),
            refused: visit.refused.clone(),
            answer: visit.answer.clone(),
            evidence,
            operations: operations
                .iter()
                .filter(|one| visit.attempts.contains(&one.turn.attempt))
                .map(|one| one.operation.clone())
                .collect(),
            agents,
        }
    });
    visits.collect()
}

fn answers(events: &[(Timestamp, Event)]) -> Vec<Answered> {
    let mut asked = None;
    let answers = events.iter().filter_map(|(at, event)| match event {
        Event::QuestionAsked(question) => {
            asked = Some(question);
            None
        }
        Event::QuestionAnswered {
            answer,
            message,
            by,
            ..
        } => Some(Answered {
            question: asked.take()?.clone(),
            answer: Answer {
                answer: answer.clone(),
                message: message.clone(),
                by: by.clone(),
            },
            at: *at,
        }),
        _ => None,
    });
    answers.collect()
}

/// When a question was open. A runner that is gone doesn't close it: it waits for the next one.
fn asked(events: &[(Timestamp, Event)]) -> Vec<Span> {
    let mut all: Vec<Span> = Vec::new();
    for (at, event) in events {
        match event {
            Event::QuestionAsked(_) => all.push(Span {
                state: SpanState::Asking,
                from: *at,
                to: None,
            }),
            Event::QuestionAnswered { .. } | Event::RunFinished { .. } => {
                if let Some(span) = all.last_mut() {
                    span.to.get_or_insert(*at);
                }
            }
            _ => {}
        }
    }
    all
}

fn resumed(events: &[(Timestamp, Event)]) -> Vec<Resumed> {
    let resumed = events.iter().filter_map(|(at, event)| match event {
        Event::RunnerStarted { by: Some(by), .. } => Some(Resumed {
            at: *at,
            by: by.clone(),
        }),
        _ => None,
    });
    resumed.collect()
}

/// A line in `operations.jsonl`.
#[derive(Serialize, Deserialize)]
struct Recorded {
    #[serde(flatten)]
    turn: Turn,
    #[serde(flatten)]
    operation: Operation,
}

/// Writes down what an agent asked for. Not in the runner's record, which only the runner writes.
///
/// Each line is one write at the end of the file, so several servers can do this at once.
pub fn record_operation(dir: &Path, turn: Turn, operation: Operation) -> Result<()> {
    let path = dir.join(OPERATIONS);
    let mut line = serde_json::to_vec(&Recorded { turn, operation }).expect("it is valid JSON");
    line.push(b'\n');
    let file = OpenOptions::new().create(true).append(true).open(&path);
    let written = file.and_then(|mut file| file.write_all(&line));
    written.map_err(at(&path))
}

/// The same for the engine of a conversation, which has no stages.
pub fn record_talk_operation(dir: &Path, operation: Operation) -> Result<()> {
    let path = dir.join(OPERATIONS);
    let mut line = serde_json::to_vec(&operation).expect("it is valid JSON");
    line.push(b'\n');
    let file = OpenOptions::new().create(true).append(true).open(&path);
    let written = file.and_then(|mut file| file.write_all(&line));
    written.map_err(at(&path))
}

/// How often the engine of a conversation called this operation since then, also in vain.
pub fn talk_operations(dir: &Path, operation: &str, since: Timestamp) -> usize {
    let text = fs::read(dir.join(OPERATIONS)).unwrap_or_default();
    let lines = text.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| serde_json::from_slice::<Operation>(line).ok())
        .filter(|one| one.operation == operation && one.at > since)
        .count()
}

/// Skips lines it can't read.
fn operations(dir: &Path) -> Vec<Recorded> {
    let text = fs::read(dir.join(OPERATIONS)).unwrap_or_default();
    let lines = text.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect()
}

/// All evidence that the record mentions, with the number of its attempt.
fn evidence(run: &str, events: &[(Timestamp, Event)], stages: &[Stage]) -> Vec<(u32, Evidence)> {
    let mut found: Vec<(u32, Evidence)> = Vec::new();
    let mut only_checks = false;
    let mut attempt = 0;
    let mut check_started = None;
    for (at, event) in events {
        let (path, about) = match event {
            Event::StageStarted { stage, .. } => {
                let now = stages.iter().find(|one| one.name == *stage);
                only_checks = now.is_some_and(|now| matches!(now.does, Does::Checks { .. }));
                continue;
            }
            Event::AttemptStarted {
                attempt: number, ..
            } => {
                attempt = *number;
                continue;
            }
            Event::EngineStarting { log, .. } => {
                let name = "engine".to_owned();
                (log, About::Log { name })
            }
            Event::DiffSaved { path, .. } => (path, About::Diff),
            Event::CheckStarting { name, output, .. } => {
                check_started = Some(*at);
                let about = About::Check {
                    name: name.clone(),
                    status: Status::Unknown,
                    seconds: None,
                };
                (output, about)
            }
            Event::CheckFinished(result) => {
                let last = found.last_mut().map(|(_, evidence)| &mut evidence.about);
                if let Some(About::Check {
                    status, seconds, ..
                }) = last
                {
                    *status = if only_checks {
                        by_itself(result)
                    } else {
                        status_of(result)
                    };
                    let passed = check_started.map(|started| at.duration_since(started));
                    let passed = passed.and_then(|passed| Duration::try_from(passed).ok());
                    *seconds = passed.map(|passed| passed.as_secs_f64());
                }
                continue;
            }
            _ => continue,
        };
        let name = path.strip_prefix(EVIDENCE).unwrap_or(path);
        let evidence = Evidence {
            reference: Ref::evidence(run, &name.to_string_lossy()),
            about,
            path: path.clone(),
        };
        found.push((attempt, evidence));
    }
    found
}

/// What happened in the visit that led to a limit question, worked out from the evidence.
///
/// For a worker that sent the work back, what it said last. For failed checks, the name of each
/// and the end of its output. Text is shown with hidden characters as escape codes, and long text
/// is shortened: what a worker said keeps its beginning, and a check output keeps its end.
fn context_of(state: &State, dir: &Path, report_visits: &[run::Visit]) -> Vec<ContextEntry> {
    let State::Waiting { question } = state else {
        return Vec::new();
    };
    let RunAbout::Limits(_) = &question.about else {
        return Vec::new();
    };

    // The visit that led to the question is the last one that ended, whatever its stage is:
    // when a review sends the work back and build reaches its limit, the question is about
    // build, but the reason is what the review said.
    let Some(last_visit) = report_visits.iter().rev().find(|v| v.outcome.is_some()) else {
        return Vec::new();
    };

    let mut entry = ContextEntry {
        stage: last_visit.stage.clone(),
        said: None,
        failed_checks: Vec::new(),
    };

    // What the worker said last: keep its beginning, and say where the whole text is.
    if let Some(last_said) = last_visit.said.last() {
        entry.said = Some(show_text(last_said, Some("events.jsonl"), Keep::Beginning));
    }

    // Failed checks with the end of their output.
    for check in &last_visit.checks {
        if !check.passed() {
            let output_path = dir.join(&check.output);
            let tail = read_tail(&output_path, SHOWN_BYTES);
            let full_at = check.output.to_string_lossy();
            let mut output = show_text(&tail.text, Some(&full_at), Keep::End);
            if tail.shortened {
                output.shortened = true;
                output.full_at = Some(full_at.into_owned());
            }
            entry.failed_checks.push(FailedCheck {
                name: check.name.clone(),
                output,
            });
        }
    }

    if entry.said.is_some() || !entry.failed_checks.is_empty() {
        vec![entry]
    } else {
        Vec::new()
    }
}

/// As much of a text as the context shows. A review often begins with an introduction.
const SHOWN_CHARS: usize = 3000;
/// As much of a check output as is read for that. A character has up to four bytes.
const SHOWN_BYTES: usize = 4 * SHOWN_CHARS;

struct Tail {
    text: String,
    shortened: bool,
}

/// Reads the last `max_bytes` of a file, without reading the whole thing.
fn read_tail(path: &Path, max_bytes: usize) -> Tail {
    let Ok(mut file) = File::open(path) else {
        return Tail {
            text: String::new(),
            shortened: false,
        };
    };
    let Ok(len) = file.metadata().map(|m| m.len()) else {
        return Tail {
            text: String::new(),
            shortened: false,
        };
    };
    let len = len as usize;
    if len <= max_bytes {
        let mut data = Vec::with_capacity(len);
        let _ = file.read_to_end(&mut data);
        return Tail {
            text: String::from_utf8_lossy(&data).into_owned(),
            shortened: false,
        };
    }
    let _ = file.seek(SeekFrom::End(-(max_bytes as i64)));
    let mut data = Vec::with_capacity(max_bytes);
    let _ = file.read_to_end(&mut data);
    // Skip leading continuation bytes so the slice starts at a character boundary.
    let start = data
        .iter()
        .position(|&b| !(0x80..0xC0).contains(&b))
        .unwrap_or(0);
    Tail {
        text: String::from_utf8_lossy(&data[start..]).into_owned(),
        shortened: true,
    }
}

/// Whether to keep the beginning or the end of a long piece of text.
enum Keep {
    Beginning,
    End,
}

/// Shows text with hidden characters as escape codes, shortened to at most `SHOWN_CHARS` characters.
///
/// What a worker said keeps its beginning; a check output keeps its end. When shortened, it says
/// where the whole text is.
fn show_text(text: &str, full_at: Option<&str>, keep: Keep) -> ShownText {
    let cleaned = escape_hidden(text);
    let count = cleaned.chars().count();
    if count <= SHOWN_CHARS {
        return ShownText {
            text: cleaned,
            shortened: false,
            full_at: None,
        };
    }
    let piece: String = match keep {
        Keep::Beginning => cleaned.chars().take(SHOWN_CHARS).collect(),
        Keep::End => cleaned.chars().skip(count - SHOWN_CHARS).collect(),
    };
    ShownText {
        text: piece,
        shortened: true,
        full_at: full_at.map(str::to_owned),
    }
}

/// Replaces hidden characters with their escape codes, but keeps line breaks and tabs.
///
/// Other control characters, directional marks, zero-width characters and other invisible
/// formatting are escaped as `\u{XX}`.
fn escape_hidden(text: &str) -> String {
    escape(text, &['\n', '\t'])
}

pub(crate) fn escape(text: &str, kept: &[char]) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if should_escape(ch) && !kept.contains(&ch) {
            out.push_str(&format!("\\u{{{:X}}}", ch as u32));
        } else {
            out.push(ch);
        }
    }
    out
}

/// Without a worker, nobody looks into a check that didn't end by itself. So it has no result.
fn by_itself(result: &CheckResult) -> Status {
    match (result.stopped, result.exit_code) {
        (Some(_), _) | (None, None) => Status::Unknown,
        (None, Some(0)) => Status::Passed,
        (None, Some(_)) => Status::Failed,
    }
}

fn status_of(result: &CheckResult) -> Status {
    match result.stopped {
        Some(Stopped::Cancelled) => Status::Unknown,
        _ if result.passed() => Status::Passed,
        _ => Status::Failed,
    }
}

/// Binary or large files in the newest diff, for a warning next to the question.
///
/// A deleted binary file is no reason to warn. The content of such a file is never included.
fn warning(dir: &Path, events: &[(Timestamp, Event)]) -> Vec<FileWarning> {
    let Some(diff_path) = events.iter().rev().find_map(|(_, event)| match event {
        Event::DiffSaved { path, .. } => Some(path.clone()),
        _ => None,
    }) else {
        return Vec::new();
    };
    let diff = match fs::read(dir.join(&diff_path)) {
        Ok(diff) => diff,
        Err(_) => return Vec::new(),
    };
    if diff.is_empty() {
        return Vec::new();
    }
    let worktree = dir.join("worktree");
    problematic_files(&diff, &worktree)
}

/// Finds binary or large new files in a git diff.
fn problematic_files(diff: &[u8], worktree: &Path) -> Vec<FileWarning> {
    let mut warnings = Vec::new();
    let lines: Vec<&[u8]> = diff.split(|byte| *byte == b'\n').collect();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        let name = match file_name(line) {
            Ok(name) => name,
            Err(raw) => {
                // If we can't parse the name, show the line as-is
                i += 1;
                // Check if this looks like a diff line we should warn about
                if raw.starts_with("diff --git ") {
                    warnings.push(FileWarning {
                        name: raw,
                        size: None,
                        binary: false,
                    });
                }
                continue;
            }
        };
        i += 1;

        let mut is_new = false;
        let mut is_deleted = false;
        let mut is_binary = false;
        let mut binary_size = None;

        // Read the header lines of this file's section.
        while i < lines.len() {
            let line = lines[i];
            if line.starts_with(b"diff --git ") {
                break;
            }
            if line.starts_with(b"new file mode ") {
                is_new = true;
            } else if line.starts_with(b"deleted file mode ") {
                is_deleted = true;
            } else if line.trim_ascii_end() == b"GIT binary patch" {
                is_binary = true;
                // Take the size from the first literal line after this (ignore delta)
                i += 1;
                while i < lines.len() {
                    let next = lines[i];
                    if next.starts_with(b"diff --git ") {
                        break;
                    }
                    if binary_size.is_none() && next.starts_with(b"literal ") {
                        binary_size = size_from(next);
                    }
                    // Stop when we hit the next section or content
                    if next.starts_with(b"literal ") || next.starts_with(b"delta ") {
                        i += 1;
                        // Skip the binary content
                        while i < lines.len() {
                            let content = lines[i];
                            if content.starts_with(b"diff --git ")
                                || content.starts_with(b"literal ")
                                || content.starts_with(b"delta ")
                            {
                                break;
                            }
                            i += 1;
                        }
                        break;
                    }
                    i += 1;
                }
                continue;
            } else if line.starts_with(b"@@") {
                // Skip the hunk content.
                i += 1;
                while i < lines.len() && !lines[i].starts_with(b"diff --git ") {
                    i += 1;
                }
                break;
            }
            i += 1;
        }

        if is_deleted {
            continue;
        }

        let escaped = escape_name(&name);
        if is_binary {
            let size = binary_size.or_else(|| file_size(worktree, &name));
            warnings.push(FileWarning {
                name: escaped,
                size,
                binary: true,
            });
        } else if is_new
            && let Some(size) = file_size(worktree, &name)
            && size > LARGE_FILE
        {
            warnings.push(FileWarning {
                name: escaped,
                size: Some(size),
                binary: false,
            });
        }
    }
    warnings
}

/// The file name from a `diff --git a/... b/...` line.
///
/// Git quotes names with spaces, non-ASCII, or hidden characters using C-style escapes.
/// Returns Err with the raw line if the name can't be parsed.
fn file_name(line: &[u8]) -> std::result::Result<String, String> {
    let line_str =
        std::str::from_utf8(line).map_err(|_| String::from_utf8_lossy(line).into_owned())?;
    let rest = line_str
        .strip_prefix("diff --git ")
        .ok_or_else(|| line_str.to_owned())?;

    // Git quotes names with special characters: "a/path" "b/path"
    if let Some(inner) = rest.strip_prefix('"') {
        // Find the closing quote for the first path
        let mut chars = inner.chars().peekable();
        let mut a_path = String::new();
        let mut escaped = false;

        for ch in chars.by_ref() {
            if escaped {
                a_path.push(ch);
                escaped = false;
            } else if ch == '\\' {
                a_path.push(ch);
                escaped = true;
            } else if ch == '"' {
                break;
            } else {
                a_path.push(ch);
            }
        }

        // Skip space and opening quote for second path
        let remaining: String = chars.collect();
        let remaining = remaining.trim_start();
        if !remaining.starts_with("\"b/") {
            return Err(line_str.to_owned());
        }

        let b_path = remaining
            .strip_prefix("\"b/")
            .ok_or_else(|| line_str.to_owned())?;
        let b_path = b_path
            .strip_suffix('"')
            .ok_or_else(|| line_str.to_owned())?;

        // Decode C-style escapes
        decode_git_path(b_path).ok_or_else(|| line_str.to_owned())
    } else {
        // Unquoted path: split at the last " b/"
        let (_a, name) = rest.rsplit_once(" b/").ok_or_else(|| line_str.to_owned())?;
        Ok(name.to_owned())
    }
}

/// Decodes a Git-quoted path with C-style escapes.
fn decode_git_path(path: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chars = path.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => bytes.push(b'\n'),
                Some('t') => bytes.push(b'\t'),
                Some('"') => bytes.push(b'"'),
                Some('\\') => bytes.push(b'\\'),
                Some(c) if c.is_ascii_digit() => {
                    // Octal escape: \NNN
                    let mut octal = String::from(c);
                    for _ in 0..2 {
                        if let Some(&next) = chars.peek() {
                            if next.is_ascii_digit() && next < '8' {
                                octal.push(next);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                    }
                    let byte = u8::from_str_radix(&octal, 8).ok()?;
                    bytes.push(byte);
                }
                _ => return None,
            }
        } else {
            // Regular character - encode as UTF-8
            let mut buf = [0u8; 4];
            bytes.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        }
    }

    String::from_utf8(bytes).ok()
}

/// The size from a `literal <size>` line.
fn size_from(line: &[u8]) -> Option<u64> {
    let line = std::str::from_utf8(line).ok()?;
    let rest = line.strip_prefix("literal ")?.trim();
    rest.parse().ok()
}

/// The size of a file in the worktree, or None if it can't be read.
fn file_size(worktree: &Path, name: &str) -> Option<u64> {
    let path = worktree.join(name);
    fs::metadata(&path).ok().map(|m| m.len())
}

/// Shows control and other hidden characters as their escape code.
///
/// Matches the categories in `ui/shell/src/visibly.ts`:
/// - Cc: Control characters
/// - Cf: Format characters (includes U+200B, U+202E, etc.)
/// - Default_Ignorable_Code_Point
/// - Zl: Line separator
/// - Zp: Paragraph separator
fn escape_name(name: &str) -> String {
    // A name with a line break could look like another line of the warning.
    escape(name, &[])
}

/// Whether a character should be escaped in a file name.
fn should_escape(ch: char) -> bool {
    let cp = ch as u32;

    // Cc: Control characters (U+0000-U+001F, U+007F-U+009F)
    if cp <= 0x1F || (0x7F..=0x9F).contains(&cp) {
        return true;
    }

    // Zl: Line separator (U+2028)
    // Zp: Paragraph separator (U+2029)
    if cp == 0x2028 || cp == 0x2029 {
        return true;
    }

    // Cf: Format characters
    // U+061C: Arabic Letter Mark
    // U+17B4, U+17B5: Khmer vowel inherent
    // U+180B-U+180F: Mongolian free variation selectors
    // U+200B-U+200F: Zero-width and direction marks
    // U+202A-U+202E: Directional formatting
    // U+2060-U+206F: Invisible operators
    // U+FEFF: BOM / zero-width no-break space
    // U+FFF9-U+FFFB: Interlinear annotation
    // U+E0000-U+E0FFF: Tags
    if cp == 0x061C
        || cp == 0x17B4
        || cp == 0x17B5
        || (0x180B..=0x180F).contains(&cp)
        || (0x200B..=0x200F).contains(&cp)
        || (0x202A..=0x202E).contains(&cp)
        || (0x2060..=0x206F).contains(&cp)
        || cp == 0xFEFF
        || (0xFFF9..=0xFFFB).contains(&cp)
        || (0xE0000..=0xE0FFF).contains(&cp)
    {
        return true;
    }

    // Default_Ignorable_Code_Point
    // U+00AD: Soft hyphen
    // U+034F: Combining Grapheme Joiner
    // U+115F, U+1160: Hangul fillers
    // U+180E: Mongolian vowel separator
    // U+3164: Hangul filler
    // U+FE00-U+FE0F: Variation Selectors
    // U+FFA0: Halfwidth Hangul filler
    if cp == 0x00AD
        || cp == 0x034F
        || cp == 0x115F
        || cp == 0x1160
        || cp == 0x180E
        || cp == 0x3164
        || (0xFE00..=0xFE0F).contains(&cp)
        || cp == 0xFFA0
    {
        return true;
    }

    false
}

/// How much to read at once.
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub bytes: u64,
    pub lines: usize,
}

/// Reads a part of some evidence. `id` is the one in its reference.
///
/// The id is only compared with what the record mentions, and never used as a path.
pub fn content(dir: &Path, run: &str, id: &str, offset: u64, limit: Limit) -> Result<Content> {
    let events = run::events(dir, 0)?.events;
    let stages = Request::load(dir).map(|request| stages(&request.factory));
    let mut evidence = evidence(run, &events, &stages.unwrap_or_default()).into_iter();
    let (_, evidence) = evidence
        .find(|(_, evidence)| evidence.reference.id == id)
        .ok_or_else(|| Error::NotFound(format!("run {run} has no evidence {id:?}")))?;
    let mut file = open(dir, &evidence.path)?;

    let path = dir.join(&evidence.path);
    let size = file.metadata().map_err(at(&path))?.len();
    let offset = offset.min(size);
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(offset)).map_err(at(&path))?;
    file.take(limit.bytes)
        .read_to_end(&mut bytes)
        .map_err(at(&path))?;
    if offset + (bytes.len() as u64) < size {
        bytes.truncate(end_of_part(&bytes));
    }
    if let Some(end) = end_of_line(&bytes, limit.lines) {
        bytes.truncate(end);
    }
    let end = offset + bytes.len() as u64;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Content {
        reference: evidence.reference,
        body: evidence.about.with(text),
        size,
        offset,
        next: (end < size && !bytes.is_empty()).then_some(end),
    })
}

/// How large some evidence is, in bytes.
pub fn size(dir: &Path, evidence: &Evidence) -> Result<u64> {
    let file = open(dir, &evidence.path)?.metadata();
    Ok(file.map_err(at(&evidence.path))?.len())
}

/// Where to cut a part that isn't the last one: after a line, or else after a character.
pub fn end_of_part(bytes: &[u8]) -> usize {
    if let Some(newline) = bytes.iter().rposition(|byte| *byte == b'\n') {
        return newline + 1;
    }
    match std::str::from_utf8(bytes) {
        // The last character isn't complete.
        Err(error) if error.error_len().is_none() && error.valid_up_to() > 0 => error.valid_up_to(),
        _ => bytes.len(),
    }
}

/// Where this many lines end, if there is more after them.
pub fn end_of_line(bytes: &[u8], lines: usize) -> Option<usize> {
    let mut ends = bytes.iter().enumerate().filter(|(_, byte)| **byte == b'\n');
    let end = ends.nth(lines.checked_sub(1)?)?.0 + 1;
    (end < bytes.len()).then_some(end)
}

/// Opens evidence for reading. The engine can write to the run folder, so neither the recorded path
/// nor the file is trusted to stay inside.
fn open(dir: &Path, path: &Path) -> Result<File> {
    let gone = || Error::NotFound(format!("{} is missing", path.display()));
    let mut parts = path.components();
    let inside = parts.next() == Some(Component::Normal(EVIDENCE.as_ref()))
        && parts.all(|part| matches!(part, Component::Normal(_)));
    let folder = dir.join(EVIDENCE).canonicalize().map_err(|_| gone())?;
    let real = dir.join(path).canonicalize().map_err(|_| gone())?;
    if !inside || !real.starts_with(&folder) || !real.is_file() {
        return Err(Error::Invalid(format!(
            "{} isn't a file in the run's evidence, so Flab doesn't open it",
            path.display()
        )));
    }
    File::open(&real).map_err(at(&real))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_visit_without_an_outcome_is_stopped_only_if_somebody_cancelled_the_run() {
        let of = |has_outcome, cancelled| stage_agent(VisitState::Finished, has_outcome, cancelled);
        assert_eq!(of(true, false), AgentState::Done);
        assert_eq!(of(false, true), AgentState::Stopped);
        assert_eq!(of(false, false), AgentState::Unknown);
    }

    #[test]
    fn only_files_inside_the_evidence_folder_are_opened() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        fs::create_dir_all(dir.join("evidence/1")).unwrap();
        fs::write(dir.join("secret"), "").unwrap();
        fs::write(dir.join("evidence/1/diff.patch"), "").unwrap();
        symlink(dir.join("secret"), dir.join("evidence/1/link")).unwrap();

        assert!(open(dir, Path::new("evidence/1/diff.patch")).is_ok());
        let absolute = dir.join("secret");
        for path in [
            Path::new("evidence/../secret"),
            Path::new("evidence/1/link"),
            Path::new("evidence/1"),
            Path::new("secret"),
            &absolute,
        ] {
            assert!(
                matches!(open(dir, path), Err(Error::Invalid(_))),
                "{path:?}"
            );
        }
        let missing = open(dir, Path::new("evidence/2/diff.patch"));
        assert!(matches!(missing, Err(Error::NotFound(_))));
    }

    #[test]
    fn only_what_the_engine_says_is_talk() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let add = |event: &str| {
            let line = format!("{{\"at\":\"2026-01-01T00:00:00Z\",\"type\":{event}}}\n");
            let mut record = fs::read(dir.join("events.jsonl")).unwrap_or_default();
            record.extend(line.as_bytes());
            fs::write(dir.join("events.jsonl"), record).unwrap();
            stamp(dir)
        };
        let start = add(r#""diff.saving""#);
        let talk = add(r#""engine.notified","method":"session/update","params":{}"#);
        assert!(only_talk(dir, &start, &talk, start.length));
        let agent = add(
            r#""engine.notified","method":"opencode/session/child_update","params":{"type":"status"}"#,
        );
        assert!(!only_talk(dir, &talk, &agent, talk.length));
        // The record got shorter.
        assert!(!only_talk(dir, &talk, &start, start.length));
        let step = add(r#""engine.stopping""#);
        assert!(!only_talk(dir, &start, &step, talk.length));
        fs::write(dir.join("run.json"), "").unwrap();
        let more = add(r#""engine.notified","method":"session/update","params":{}"#);
        assert!(!only_talk(dir, &step, &more, step.length));
        // What can set a list of tasks is talk in a run, and not in a conversation.
        for (update, sets) in [
            (r#"{"sessionUpdate":"plan","entries":[]}"#, true),
            (
                r#"{"sessionUpdate":"tool_call_update","status":"completed"}"#,
                true,
            ),
            (
                r#"{"sessionUpdate":"tool_call_update","status":"in_progress"}"#,
                false,
            ),
        ] {
            let before = stamp(dir);
            let now = add(&format!(
                r#""engine.notified","method":"session/update","params":{{"update":{update}}}"#
            ));
            assert!(only_talk(dir, &before, &now, before.length), "{update}");
            fs::write(dir.join("conversation.json"), "").unwrap();
            assert_eq!(
                only_talk(dir, &before, &now, before.length),
                !sets,
                "{update}"
            );
            fs::remove_file(dir.join("conversation.json")).unwrap();
        }
        // What a conversation says outside of its entries.
        let mut before = stamp(dir);
        for update in [
            r#"{"sessionUpdate":"session_info_update","_meta":{"flab/running":{"by_itself":false,"commands":[]}}}"#,
            r#"{"sessionUpdate":"usage_update","_meta":{"flab/tokens":{"input":1,"output":1,"total":2}}}"#,
            r#"{"sessionUpdate":"config_option_update","configOptions":[]}"#,
            r#"{"sessionUpdate":"available_commands_update","availableCommands":[]}"#,
            r#"{"sessionUpdate":"usage_update","used":1,"size":2}"#,
            r#"{"sessionUpdate":"session_info_update","title":"Round the totals"}"#,
            r#"{"sessionUpdate":"session_info_update","title":null}"#,
        ] {
            let now = add(&format!(
                r#""engine.notified","method":"session/update","params":{{"update":{update}}}"#
            ));
            assert!(!only_talk(dir, &before, &now, before.length), "{update}");
            before = now;
        }
        for update in [
            r#"{"sessionUpdate":"agent_message_chunk"}"#,
            r#"{"sessionUpdate":"session_info_update","_meta":{"flab/queued":1}}"#,
        ] {
            let now = add(&format!(
                r#""engine.notified","method":"session/update","params":{{"update":{update}}}"#
            ));
            assert!(only_talk(dir, &before, &now, before.length), "{update}");
            before = now;
        }
    }

    #[test]
    fn a_part_ends_after_a_line_or_a_character() {
        assert_eq!(end_of_part(b"one\ntwo\nthr"), 8);
        assert_eq!(end_of_part("añ".as_bytes()), 3);
        assert_eq!(end_of_part(&"añ".as_bytes()[..2]), 1);
        assert_eq!(end_of_part(b"\xff\xff"), 2);
        assert_eq!(end_of_line(b"one\ntwo\nthree\n", 2), Some(8));
        for whole in [&b"one\ntwo\n"[..], b"one\n", b"one", b""] {
            assert_eq!(end_of_line(whole, 2), None);
        }
    }

    #[test]
    fn binary_and_large_files_are_found_in_a_diff() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        // A large text file in the worktree.
        fs::write(worktree.join("big.txt"), "x".repeat(2_000_000)).unwrap();
        // A small text file that shouldn't trigger a warning.
        fs::write(worktree.join("small.txt"), "hi").unwrap();

        let diff = b"\
diff --git a/core.1 b/core.1\n\
new file mode 100644\n\
index 000..47a\n\
GIT binary patch\n\
literal 8556544\n\
zcmb<-^>JfjWMqH=76v\n\
\n\
literal 0\n\
HcmV?d00001\n\
\n\
diff --git a/big.txt b/big.txt\n\
new file mode 100644\n\
index 000..abc\n\
--- /dev/null\n\
+++ b/big.txt\n\
@@ -0,0 +1,1 @@\
+x\n\
diff --git a/small.txt b/small.txt\n\
new file mode 100644\n\
index 000..def\n\
--- /dev/null\n\
+++ b/small.txt\n\
@@ -0,0 +1,1 @@\
+hi\n\
diff --git a/gone.bin b/gone.bin\n\
deleted file mode 100644\n\
index 123..000\n\
GIT binary patch\n\
literal 0\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0].name, "core.1");
        assert!(warnings[0].binary);
        assert_eq!(warnings[0].size, Some(8_556_544));
        assert_eq!(warnings[1].name, "big.txt");
        assert!(!warnings[1].binary);
        assert_eq!(warnings[1].size, Some(2_000_000));
    }

    #[test]
    fn file_names_with_spaces_are_parsed() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        fs::write(worktree.join("my file.bin"), vec![0; 2_000_000]).unwrap();

        let diff = b"\
diff --git a/my file.bin b/my file.bin\n\
new file mode 100644\n\
index 000..abc\n\
GIT binary patch\n\
literal 2000000\n\
zcmb<-^>JfjWMqH=76v\n\
\n\
literal 0\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].name, "my file.bin");
        assert!(warnings[0].binary);
        assert_eq!(warnings[0].size, Some(2_000_000));
    }

    #[test]
    fn file_names_with_non_ascii_are_parsed_from_quoted_form() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        // Create a file with non-ASCII name
        fs::write(worktree.join("tête.bin"), vec![0; 2_000_000]).unwrap();

        // Git quotes this as: "a/t\303\252te.bin" "b/t\303\252te.bin"
        // \303\252 is octal for 0xC3 0xAA which is UTF-8 for ê
        let diff = b"\
diff --git \"a/t\\303\\252te.bin\" \"b/t\\303\\252te.bin\"\n\
new file mode 100644\n\
index 000..abc\n\
GIT binary patch\n\
literal 2000000\n\
zcmb<-^>JfjWMqH=76v\n\
\n\
literal 0\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].name, "tête.bin");
        assert!(warnings[0].binary);
        assert_eq!(warnings[0].size, Some(2_000_000));
    }

    #[test]
    fn delta_is_ignored_and_uses_worktree_size() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        fs::write(worktree.join("changed.bin"), vec![0; 3_000_000]).unwrap();

        // Git can write delta first (the encoded difference, not the file size),
        // then literal (the old file). We should ignore delta and use worktree.
        let diff = b"\
diff --git a/changed.bin b/changed.bin\n\
index 123..456 100644\n\
GIT binary patch\n\
delta 23\n\
zcmb<-^>JfjWMqH=76v\n\
\n\
literal 1000000\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].name, "changed.bin");
        assert!(warnings[0].binary);
        // Should use worktree size (3000000), not delta (23) or literal (1000000)
        assert_eq!(warnings[0].size, Some(3_000_000));
    }

    #[test]
    fn literal_zero_is_a_known_size() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        // Create an empty file
        fs::write(worktree.join("empty.bin"), b"").unwrap();

        let diff = b"\
diff --git a/empty.bin b/empty.bin\n\
new file mode 100644\n\
index 000..abc\n\
GIT binary patch\n\
literal 0\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].name, "empty.bin");
        assert!(warnings[0].binary);
        // literal 0 means the file is known to be 0 bytes
        assert_eq!(warnings[0].size, Some(0));
    }

    #[test]
    fn unknown_size_when_only_delta_and_file_missing() {
        let dir = tempfile::tempdir().unwrap();
        let worktree = dir.path().join("worktree");
        fs::create_dir_all(&worktree).unwrap();
        // Don't create the file in the worktree

        // A binary patch with only a delta line (which we ignore) and no file in worktree
        let diff = b"\
diff --git a/missing.bin b/missing.bin\n\
new file mode 100644\n\
index 000..abc\n\
GIT binary patch\n\
delta 1234\n\
HcmV?d00001\n\
";
        let warnings = problematic_files(diff, &worktree);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].name, "missing.bin");
        assert!(warnings[0].binary);
        // Delta is ignored, file doesn't exist in worktree, so size is unknown
        assert_eq!(warnings[0].size, None);
    }

    #[test]
    fn control_characters_in_file_names_are_escaped() {
        assert_eq!(escape_name("normal.txt"), "normal.txt");
        assert_eq!(escape_name("has\ttab"), "has\\u{9}tab");
        assert_eq!(escape_name("has\nnewline"), "has\\u{A}newline");
        assert_eq!(escape_name("has\u{7F}del"), "has\\u{7F}del");
    }

    #[test]
    fn hidden_unicode_characters_are_escaped() {
        // U+200B: Zero-width space
        assert_eq!(escape_name("has\u{200B}zwsp"), "has\\u{200B}zwsp");
        // U+202E: Right-to-left override
        assert_eq!(escape_name("has\u{202E}rlo"), "has\\u{202E}rlo");
        // U+FEFF: BOM / zero-width no-break space
        assert_eq!(escape_name("has\u{FEFF}bom"), "has\\u{FEFF}bom");
        // U+2028: Line separator
        assert_eq!(escape_name("has\u{2028}ls"), "has\\u{2028}ls");
        // U+2029: Paragraph separator
        assert_eq!(escape_name("has\u{2029}ps"), "has\\u{2029}ps");
        // U+00AD: Soft hyphen
        assert_eq!(escape_name("has\u{AD}shy"), "has\\u{AD}shy");
        // U+061C: Arabic Letter Mark
        assert_eq!(escape_name("has\u{61C}alm"), "has\\u{61C}alm");
        // U+034F: Combining Grapheme Joiner
        assert_eq!(escape_name("has\u{34F}cgj"), "has\\u{34F}cgj");
        // U+115F: Hangul filler
        assert_eq!(escape_name("has\u{115F}hf"), "has\\u{115F}hf");
        // U+FE00: Variation Selector-1
        assert_eq!(escape_name("has\u{FE00}vs"), "has\\u{FE00}vs");
        // U+E0001: Language tag
        assert_eq!(escape_name("has\u{E0001}tag"), "has\\u{E0001}tag");
    }

    #[test]
    fn hidden_characters_become_escape_codes() {
        // Line breaks and tabs stay as they are.
        assert_eq!(escape_hidden("hello\nworld"), "hello\nworld");
        assert_eq!(escape_hidden("tab\there"), "tab\there");
        // Control characters become their escape code.
        assert_eq!(escape_hidden("bell\u{0007}"), "bell\\u{7}");
        assert_eq!(escape_hidden("escape\u{001B}"), "escape\\u{1B}");
        assert_eq!(escape_hidden("\r\n"), "\\u{D}\n");
        // So do the hidden characters that change the direction of text or have no width.
        assert_eq!(escape_hidden("has\u{200B}zwsp"), "has\\u{200B}zwsp");
        assert_eq!(escape_hidden("has\u{202E}rlo"), "has\\u{202E}rlo");
    }

    #[test]
    fn read_tail_keeps_the_end_and_respects_character_boundaries() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("out.log");

        // A file that fits whole: all of it, and not shortened.
        fs::write(&file, "Hello 世界 World").unwrap();
        let tail = read_tail(&file, 100);
        assert!(!tail.shortened);
        assert_eq!(tail.text, "Hello 世界 World");

        // A file that does not fit: its end, without half a character.
        fs::write(&file, format!("{}end", "x".repeat(5000))).unwrap();
        let tail = read_tail(&file, 100);
        assert!(tail.shortened);
        assert!(tail.text.ends_with("end"));
        assert!(tail.text.len() <= 100);

        // Cutting between a character's bytes drops the piece, never half of it.
        fs::write(&file, "Hello 世界 World").unwrap();
        let tail = read_tail(&file, 5);
        assert!(tail.shortened);
        assert_eq!(tail.text, "World");
    }

    fn limits_waiting(stage: &str) -> State {
        State::Waiting {
            question: flab_runner::run::Question {
                id: 1,
                about: flab_runner::run::About::Limits(vec![flab_runner::run::Limit::Visits]),
                stage: stage.to_owned(),
                text: String::new(),
                options: vec!["continue".to_owned(), "stop".to_owned()],
            },
        }
    }

    fn visit(
        stage: &str,
        outcome: Option<&str>,
        said: Vec<&str>,
        checks: Vec<flab_runner::CheckResult>,
    ) -> flab_runner::run::Visit {
        flab_runner::run::Visit {
            stage: stage.to_owned(),
            visit: 1,
            outcome: outcome.map(str::to_owned),
            attempts: vec![],
            session: None,
            without_tools: false,
            refused: Vec::new(),
            said: said.into_iter().map(str::to_owned).collect(),
            checks,
            answer: None,
            agents: vec![],
            usage: flab_runner::run::Usage::default(),
        }
    }

    #[test]
    fn the_context_takes_the_visit_that_led_to_the_question() {
        // A review sends the work back, and then build reaches its limit. The question is about
        // build, but what led to it is what the review said, so that is the visit to show.
        let state = limits_waiting("build");
        let visits = vec![
            visit("build", Some("passed"), vec![], vec![]),
            visit(
                "review",
                Some("changes"),
                vec!["The sizes are wrong."],
                vec![],
            ),
        ];
        let temp = tempfile::tempdir().unwrap();

        let context = context_of(&state, temp.path(), &visits);

        assert_eq!(context.len(), 1, "{context:#?}");
        assert_eq!(context[0].stage, "review");
        let said = context[0].said.as_ref().expect("the review said something");
        assert_eq!(said.text, "The sizes are wrong.");
        assert!(!said.shortened);
    }

    #[test]
    fn the_context_shows_the_end_of_a_failed_check() {
        // The output is longer than what fits: people need its end, and it says where the whole
        // thing is.
        let temp = tempfile::tempdir().unwrap();
        let output = "evidence/check-test.log";
        let long = format!("HEAD-MARKER\n{}\nTAIL-MARKER\n", "filler ".repeat(1000));
        let output_path = temp.path().join(output);
        fs::create_dir_all(output_path.parent().unwrap()).unwrap();
        fs::write(&output_path, &long).unwrap();
        let state = limits_waiting("build");
        let visits = vec![visit(
            "build",
            Some("failed"),
            vec![],
            vec![flab_runner::CheckResult {
                name: "test".to_owned(),
                exit_code: Some(1),
                stopped: None,
                output: std::path::PathBuf::from(output),
            }],
        )];

        let context = context_of(&state, temp.path(), &visits);

        assert_eq!(context.len(), 1, "{context:#?}");
        let check = &context[0].failed_checks[0];
        assert_eq!(check.name, "test");
        assert!(check.output.text.contains("TAIL-MARKER"));
        assert!(!check.output.text.contains("HEAD-MARKER"));
        assert!(check.output.shortened);
        assert_eq!(check.output.full_at.as_deref(), Some(output));
    }

    #[test]
    fn the_context_says_where_a_long_word_from_a_worker_is() {
        // What a worker said keeps its beginning, and says where the whole text is.
        let state = limits_waiting("build");
        let long = format!("HEAD-MARKER {} TAIL-MARKER", "f".repeat(4000));
        let visits = vec![visit("review", Some("changes"), vec![&long], vec![])];
        let temp = tempfile::tempdir().unwrap();

        let context = context_of(&state, temp.path(), &visits);

        assert_eq!(context.len(), 1, "{context:#?}");
        let said = context[0].said.as_ref().expect("the review said something");
        assert!(said.text.starts_with("HEAD-MARKER"));
        assert!(!said.text.contains("TAIL-MARKER"));
        assert!(said.shortened);
        assert_eq!(said.full_at.as_deref(), Some("events.jsonl"));
    }

    #[test]
    fn the_context_of_another_question_is_empty() {
        let state = State::Waiting {
            question: flab_runner::run::Question {
                id: 1,
                about: flab_runner::run::About::Stage,
                stage: "build".to_owned(),
                text: String::new(),
                options: vec![],
            },
        };
        let temp = tempfile::tempdir().unwrap();

        let context = context_of(&state, temp.path(), &[]);

        assert!(context.is_empty());
    }

    #[test]
    fn a_short_check_output_has_no_pointer() {
        // Only shortened text says where the whole thing is.
        let temp = tempfile::tempdir().unwrap();
        let output = "evidence/check-test.log";
        let output_path = temp.path().join(output);
        fs::create_dir_all(output_path.parent().unwrap()).unwrap();
        fs::write(&output_path, "all fine here\n").unwrap();
        let state = limits_waiting("build");
        let visits = vec![visit(
            "build",
            Some("failed"),
            vec![],
            vec![flab_runner::CheckResult {
                name: "test".to_owned(),
                exit_code: Some(1),
                stopped: None,
                output: std::path::PathBuf::from(output),
            }],
        )];

        let context = context_of(&state, temp.path(), &visits);

        assert_eq!(context.len(), 1, "{context:#?}");
        let check = &context[0].failed_checks[0];
        assert!(!check.output.shortened);
        assert_eq!(check.output.text, "all fine here\n");
        assert_eq!(check.output.full_at, None);
    }
}
