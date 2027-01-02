//! Runs a whole factory: moves the work from stage to stage until it ends or needs a person.
//!
//! The run folder holds what [the crate](crate) describes, with `run.json` instead of
//! `stage.json`. The working copy is shared by all stages. Every engine turn, every command of a
//! `run` stage and every round of a stage that only has checks is an attempt with a number of its
//! own, and with its own folder in `evidence/`.
//! A file called `cancel` asks the runner to cancel, and says who wants that.
//!
//! A run that ends in `done` leaves its result as a branch in the user's repository. Nothing else
//! there ever changes.
//!
//! Nothing is kept in memory between steps: each one is decided from the record alone. That is what
//! makes a run survive its runner, and why it needs no process while it waits for a person.

mod progress;
mod prompt;
mod report;
mod request;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use flab_factory::Work as StageWork;
use tokio_util::sync::CancellationToken;

pub use report::{
    About, Allowed, Answer, Branch, Limit, Question, Report, RunResult, State, Usage, Visit,
};
pub(crate) use request::short_name;
pub use request::{Request, title};

pub use crate::access::{
    Given, KEY as AGENT_KEY, NOTE as AGENT_NOTE, Server, claimed_run, say_listed, talk_of, turn_of,
};
pub use crate::agents::{
    Agent, AgentState, AgentStop, Span, SpanState, StopState, is_about_agents,
};
pub use crate::process::RUN_DIR;
pub use crate::record::{Events, is_locked as has_runner, read_from as events};

use crate::access;
use crate::asker::{Asker, Turn};
use crate::record::{self, Event, History, Recorder};
use crate::{Check, End, Error, Outcome, Result, Stopped, Work, at, git};
use progress::{Progress, Step};

/// Asks the runner to cancel. Only the runner that holds the lock writes to the record, so anyone
/// else leaves this file, with an [`Asker`] in it. It is empty in runs from before Flab knew that.
const CANCEL: &str = "cancel";
/// In the folder of a run whose commit came from elsewhere: a private repository that has it, and
/// borrows the rest from the user's.
pub const FETCHED: &str = "fetched.git";
/// The first part of the names of the branches with results.
const PREFIX: &str = "flab";
const POLL: Duration = Duration::from_millis(50);
/// How long a cancel waits for the runner that works on the run. It stops its engine and its
/// checks within seconds, so after this long something keeps it.
const CANCELLING: Duration = Duration::from_secs(2 * 60);
/// How long an answer waits for the runner that asked, which shows the question before it is gone.
const ENDING: Duration = Duration::from_secs(5);
/// The record rounds to milliseconds. This makes sure that a time limit that was reached also looks
/// like it there.
const TIME_MARGIN: Duration = Duration::from_millis(5);

/// What a runner needs besides the run folder.
pub struct Context {
    /// Stops the runner. That doesn't cancel the run, which can be resumed later.
    pub shutdown: CancellationToken,
    /// What the agents of the run can use of Flab. Without it, they work without Flab.
    pub server: Option<Server>,
}

/// Prepares a run in a new folder, which must not exist yet. It stays queued until [`resume`].
///
/// Fails if the factory needs something that is missing, such as a check that the product doesn't
/// define.
pub async fn create(request: Request, run_dir: &Path) -> Result<Report> {
    create_from(request, run_dir, None).await
}

/// Like [`create`]. With `fetched`, the commit is in that private repository, which becomes a part of
/// the run.
pub async fn create_from(
    mut request: Request,
    run_dir: &Path,
    fetched: Option<&Path>,
) -> Result<Report> {
    request.validate()?;
    let repository = fs::canonicalize(&request.repository).map_err(at(&request.repository))?;
    request.repository = repository;
    let source = fetched.unwrap_or(&request.repository);
    request.commit = git::resolve(source, &request.commit).await?;
    request.is_fetched = fetched.is_some();

    let run_dir = crate::create_run_dir(run_dir, &request.repository)?;
    if let Some(fetched) = fetched {
        fs::rename(fetched, run_dir.join(FETCHED)).map_err(at(fetched))?;
    }
    // First, because opening the record syncs the folder.
    request.save(&run_dir)?;
    let _recorder = Recorder::open(&run_dir)?;
    Ok(Progress::load(&run_dir, &request)?.report(false))
}

/// Works on a run until it ends or needs a person. Does nothing if that is already so.
///
/// Stages that finished are not repeated. One that was interrupted continues in the same session.
/// `by` is who asked for that, unless this is the first runner of the run.
pub async fn resume(run_dir: &Path, by: Option<Asker>, context: &Context) -> Result<Report> {
    let (run_dir, request) = open(run_dir)?;
    let progress = Progress::load(&run_dir, &request)?;
    if progress.next() == Step::Rest && !run_dir.join(CANCEL).exists() {
        return inspect(&run_dir);
    }
    drive(Recorder::open(&run_dir)?, &request, by, context).await
}

/// Answers the question that a run waits for, then works on like [`resume`]. `message` is passed
/// on to the next worker.
///
/// Fails without changing anything if `question` isn't the one that is open.
pub async fn answer(
    run_dir: &Path,
    question: u32,
    answer: &str,
    message: Option<String>,
    by: Asker,
    context: &Context,
) -> Result<Report> {
    let (run_dir, request) = open(run_dir)?;
    // First without the lock, so that a late answer is told why even while the run works.
    check_answer(&run_dir, question, answer)?;
    let start = Instant::now();
    let recorder = loop {
        match Recorder::open(&run_dir) {
            Err(Error::AlreadyRunning(_)) if start.elapsed() < ENDING => {
                tokio::time::sleep(POLL).await;
                // Someone else may have answered first, and works on.
                check_answer(&run_dir, question, answer)?;
            }
            opened => break opened?,
        }
    };
    Progress::load(&run_dir, &request)?.check_answer(question, answer)?;
    recorder.record(Event::QuestionAnswered {
        question,
        answer: answer.to_owned(),
        message: message.filter(|message| !message.trim().is_empty()),
        by: Some(by),
    })?;
    drive(recorder, &request, None, context).await
}

/// Fails if this isn't an answer to the question that is open now. Changes nothing.
pub fn check_answer(run_dir: &Path, question: u32, answer: &str) -> Result<()> {
    let (run_dir, request) = open(run_dir)?;
    Progress::load(&run_dir, &request)?.check_answer(question, answer)
}

/// Cancels a run, whether or not a runner is working on it, and waits until everything stopped.
/// A run that already ended stays as it is. It doesn't wait for ever: a runner that doesn't stop
/// is left alone, still asked to.
pub async fn cancel(run_dir: &Path, by: &Asker) -> Result<Report> {
    let (run_dir, request) = open(run_dir)?;
    if Progress::load(&run_dir, &request)?.has_ended() {
        return inspect(&run_dir);
    }
    ask_to_cancel(&run_dir, by)?;
    // It only writes the end. No agent works on it any more.
    let context = Context {
        shutdown: CancellationToken::new(),
        server: None,
    };
    let recorder = once_free(&run_dir, CANCELLING).await?;
    drive(recorder, &request, None, &context).await
}

/// The right to write to the record, once the runner that has it lets go.
async fn once_free(run_dir: &Path, limit: Duration) -> Result<Recorder> {
    let started = Instant::now();
    loop {
        match Recorder::open(run_dir) {
            Err(Error::AlreadyRunning(_)) if started.elapsed() < limit => {
                tokio::time::sleep(POLL).await;
            }
            Err(Error::AlreadyRunning(_)) => {
                return Err(Error::StillRunning(limit.as_secs()));
            }
            opened => return opened,
        }
    }
}

/// The file gets its name once it is complete. If two ask at the same time, one of them counts.
fn ask_to_cancel(run_dir: &Path, by: &Asker) -> Result<()> {
    static ASKED: AtomicU32 = AtomicU32::new(0);
    let path = run_dir.join(CANCEL);
    if path.exists() {
        return Ok(());
    }
    let number = ASKED.fetch_add(1, Ordering::Relaxed);
    let own = run_dir.join(format!("cancel.{}-{number}", std::process::id()));
    let json = serde_json::to_vec(by).expect("it is valid JSON");
    fs::write(&own, json).map_err(at(&own))?;
    fs::rename(&own, &path).map_err(at(&path))
}

fn who_cancelled(run_dir: &Path) -> Option<Asker> {
    serde_json::from_slice(&fs::read(run_dir.join(CANCEL)).ok()?).ok()
}

/// Reads what is known about a run, whether or not its runner is alive. Changes nothing.
pub fn inspect(run_dir: &Path) -> Result<Report> {
    let request = Request::load(run_dir)?;
    // The lock comes first: a runner that finishes in between has then written everything.
    let alive = record::is_locked(run_dir)?;
    Ok(Progress::load(run_dir, &request)?.report(alive))
}

/// The files of one folder of the working copy, at the start of a run and when they were last saved.
/// Nothing if no stage has worked yet.
pub async fn files(run_dir: &Path, folder: &str) -> Result<Option<[Vec<git::Blob>; 2]>> {
    let (run_dir, request) = open(run_dir)?;
    let progress = Progress::load(&run_dir, &request)?;
    let Some((start, now)) = progress.trees() else {
        return Ok(None);
    };
    let start = git::blobs(&run_dir, start, folder).await?;
    Ok(Some([start, git::blobs(&run_dir, now, folder).await?]))
}

fn open(run_dir: &Path) -> Result<(PathBuf, Request)> {
    let run_dir = fs::canonicalize(run_dir).map_err(at(run_dir))?;
    let request = Request::load(&run_dir)?;
    Ok((run_dir, request))
}

async fn drive(
    recorder: Recorder,
    request: &Request,
    by: Option<Asker>,
    context: &Context,
) -> Result<Report> {
    let run_dir = recorder.run_dir().to_owned();
    access::revoke(&run_dir)?;
    if !Progress::load(&run_dir, request)?.has_ended() {
        recorder.record(Event::RunnerStarted {
            runner_pid: std::process::id(),
            by,
        })?;
    }
    while !context.shutdown.is_cancelled() {
        let progress = Progress::load(&run_dir, request)?;
        if !progress.has_ended() && run_dir.join(CANCEL).exists() {
            recorder.record(Event::RunFinished {
                result: RunResult::Cancelled,
                reason: None,
                by: who_cancelled(&run_dir),
            })?;
            break;
        }
        match progress.next() {
            Step::Enter(stage, visit) => recorder.record(Event::StageStarted { stage, visit })?,
            Step::Attempt => attempt(&recorder, &progress, context).await?,
            Step::Ask(question) => recorder.record(Event::QuestionAsked(question))?,
            Step::FinishStage(outcome) => recorder.record(Event::StageFinished {
                stage: progress.stage().name.clone(),
                outcome,
            })?,
            Step::FinishRun(result, reason) => {
                recorder.record(Event::RunFinished {
                    result,
                    reason,
                    by: None,
                })?;
            }
            Step::Deliver(tree) => deliver(&recorder, &progress, &tree).await?,
            Step::Rest => break,
        }
    }
    // Not `inspect`: this runner still holds the lock, but it has stopped working.
    Ok(Progress::load(&run_dir, request)?.report(false))
}

/// Leaves the result as a new branch in the user's repository.
async fn deliver(recorder: &Recorder, progress: &Progress<'_>, tree: &str) -> Result<()> {
    // No tree like that is saved any more, but a run of an earlier version may wait with one.
    let (run_dir, start) = (recorder.run_dir(), &progress.request.commit);
    let inside =
        git::repository_inside(run_dir, &run_dir.join("worktree"), start, tree, true).await;
    match inside {
        Ok(None) => {}
        Ok(Some(reason)) | Err(Error::Git(reason)) => {
            return recorder.record(Event::BranchFailed { reason });
        }
        Err(error) => return Err(error),
    }
    match create_branch(recorder, progress, tree).await {
        Ok(branch) => recorder.record(Event::BranchCreated(branch)),
        Err(Error::Git(reason)) => recorder.record(Event::BranchFailed { reason }),
        Err(error) => Err(error),
    }
}

async fn create_branch(recorder: &Recorder, progress: &Progress<'_>, tree: &str) -> Result<Branch> {
    let request = progress.request;
    let result = Leave {
        repository: &request.repository,
        start: &request.commit,
        is_fetched: request.is_fetched,
        title: request.title(),
        name: &request.short_name(),
    };
    let content = match &progress.planned {
        Some(planned) => Content::Planned(planned),
        None => Content::Tree(tree),
    };
    leave_branch(recorder, &result, content).await
}

/// What becomes a branch in the user's repository.
pub(crate) struct Leave<'a> {
    pub repository: &'a Path,
    /// The commit that the work began with, which is in the repository already, unless it is fetched.
    pub start: &'a str,
    pub is_fetched: bool,
    /// Of the commit, if one is needed.
    pub title: &'a str,
    /// Without the part before the slash.
    pub name: &'a str,
}

pub(crate) enum Content<'a> {
    /// An earlier runner wanted to create this one, and may have.
    Planned(&'a Branch),
    /// This content, on top of the engine's commits.
    Tree(&'a str),
    /// One commit with this content, so that nothing else gets into the person's repository.
    Only(&'a str),
}

/// Creates the branch, with a number after its name if there is such a one.
pub(crate) async fn leave_branch(
    recorder: &Recorder,
    leave: &Leave<'_>,
    content: Content<'_>,
) -> Result<Branch> {
    let run_dir = recorder.run_dir();
    let (repository, start) = (leave.repository, leave.start);
    let existing = git::branches(run_dir, repository, PREFIX).await?;

    let commit = match content {
        Content::Planned(planned) => {
            // An earlier runner may have created it without getting to record that.
            if let Some(found) = existing.iter().find(|branch| branch.name == planned.name)
                && git::descends(run_dir, repository, &planned.commit, &found.commit).await
            {
                return Ok(planned.clone());
            }
            planned.commit.clone()
        }
        Content::Tree(tree) => {
            git::commit_result(run_dir, repository, start, tree, leave.title).await?
        }
        Content::Only(tree) => {
            git::commit_tree(run_dir, repository, start, tree, leave.title).await?
        }
    };
    let branch = Branch {
        name: free_name(leave.name, &existing),
        commit,
    };
    recorder.record(Event::BranchCreating(branch.clone()))?;
    git::create_branch(run_dir, repository, start, leave.is_fetched, &branch).await?;
    Ok(branch)
}

/// Adds a number to the name if there is such a branch. In git, `flab/a` and `flab/a/b` can't both
/// exist.
fn free_name(short: &str, existing: &[Branch]) -> String {
    let taken = |name: &str| {
        existing.iter().any(|branch| {
            let rest = branch.name.strip_prefix(name);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    let names = (1u32..).map(|number| match number {
        1 => format!("{PREFIX}/{short}"),
        _ => format!("{PREFIX}/{short}-{number}"),
    });
    names
        .into_iter()
        .find(|name| !taken(name))
        .expect("there are only so many branches")
}

/// One engine turn with its checks, or one command.
async fn attempt(recorder: &Recorder, progress: &Progress<'_>, context: &Context) -> Result<()> {
    let run_dir = recorder.run_dir();
    let stage = progress.stage();
    let prompt = prompt::write(progress, run_dir)?;
    let number = progress.attempt.attempt + 1;
    let turn = Turn {
        run: name(run_dir),
        stage: stage.name.clone(),
        visit: progress.visits.last().map_or(0, |visit| visit.visit),
        attempt: number,
    };
    let mut attempt = progress.request.attempt(stage, prompt);
    if progress.request.is_fetched {
        attempt.repository = run_dir.join(FETCHED);
    }
    let mut history = History::default();
    history.has_worktree = progress.attempt.has_worktree && !progress.checks_start_over();
    history.session = progress.session().map(|session| session.id.clone());
    history.prompted = history.session.is_some();

    let evidence = crate::start_attempt(recorder, number)?;
    let stop = CancellationToken::new();
    let work = Work {
        stage: &attempt,
        recorder,
        worktree: run_dir.join("worktree"),
        evidence,
        cancel: stop.clone(),
        access: context.server.clone().map(|server| (server, turn)),
    };
    let work = async {
        match &stage.work {
            StageWork::Run { command } => {
                let command = Check {
                    name: stage.name.clone(),
                    command: command.clone(),
                    timeout_seconds: progress.request.command_timeout_seconds,
                };
                run_command(&work, &history, &command).await
            }
            StageWork::Checks { .. } => work.only_checks(&history).await,
            _ => work.run(&history, &attempt.prompt).await,
        }
    };
    tokio::pin!(work);
    let (outcome, reason) = tokio::select! {
        end = &mut work => end?,
        why = interruption(run_dir, &context.shutdown, progress.time_left()) => {
            stop.cancel();
            // It may have ended by itself at the last moment.
            let (outcome, reason) = work.await?;
            let why = (outcome == Outcome::Cancelled).then(|| why.to_owned());
            (outcome, reason.or(why))
        }
    };
    recorder.record(Event::Finished { outcome, reason })
}

/// A run is called like its folder.
fn name(run_dir: &Path) -> String {
    let name = run_dir.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Waits until the work has to stop, and says why.
async fn interruption(
    run_dir: &Path,
    shutdown: &CancellationToken,
    time_left: Option<Duration>,
) -> &'static str {
    let out_of_time = async {
        match time_left {
            Some(left) => tokio::time::sleep(left.saturating_add(TIME_MARGIN)).await,
            None => std::future::pending().await,
        }
    };
    let cancelled = async {
        while !run_dir.join(CANCEL).exists() {
            tokio::time::sleep(POLL).await;
        }
    };
    tokio::select! {
        () = shutdown.cancelled() => "the runner was told to stop",
        () = cancelled => "the run was cancelled",
        () = out_of_time => "the run reached its time limit",
    }
}

/// The command of a `run` stage. It is recorded like a check, with the name of the stage.
///
/// Its exit code is the outcome. Without one, there is no outcome.
async fn run_command(work: &Work<'_>, history: &History, command: &Check) -> Result<End> {
    if !history.has_worktree
        && let Some(end) = work.create_worktree().await?
    {
        return Ok(end);
    }
    let result = match work.run_check(command).await? {
        Ok(result) => result,
        Err(error) => {
            let reason = format!("could not run the command: {error}");
            return Ok((Outcome::Error, Some(reason)));
        }
    };
    let end = match (result.stopped, result.exit_code) {
        (Some(Stopped::Cancelled), _) => (Outcome::Cancelled, None),
        (Some(Stopped::Timeout), _) => {
            let seconds = command.timeout_seconds;
            let reason = format!("the command took more than {seconds} s");
            (Outcome::TimedOut, Some(reason))
        }
        (None, Some(0)) => (Outcome::Passed, None),
        (None, Some(_)) => (Outcome::Failed, None),
        (None, None) => (Outcome::Error, Some("a signal ended the command".into())),
    };
    work.recorder.record(Event::CheckFinished(result))?;
    Ok(match work.save_diff(end.0 == Outcome::Passed).await? {
        Ok(()) => end,
        Err(error) => (Outcome::Error, Some(error)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test holds the record, as a runner does that never gets to the cancel.
    #[tokio::test]
    async fn a_cancel_does_not_wait_for_ever_for_a_runner_that_keeps_on() {
        let dir = tempfile::tempdir().unwrap();
        let held = Recorder::open(dir.path()).unwrap();
        let limit = Duration::from_millis(200);
        let error = once_free(dir.path(), limit).await.err().unwrap();
        assert!(error.to_string().contains("hasn't stopped"), "{error}");
        drop(held);
        once_free(dir.path(), limit).await.unwrap();
    }
}
