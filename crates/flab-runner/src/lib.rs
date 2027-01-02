//! Runs one stage of a factory, or a whole one with [`run`]. See `docs/stack.md`, section
//! "Runners".
//!
//! A run is a folder. The runner writes down what it is about to do, does it, and writes down
//! what it saw, so the folder tells the truth even if the runner is killed:
//!
//! ```text
//! stage.json        what was asked, with the commit pinned. A whole run has a run.json instead.
//! events.jsonl      append-only record, one event per line
//! lock              held while a runner is alive
//! agent.json        during a turn: whose turn it is, and a hash of the key that its agent has
//! repo.git/         private repository that borrows the user's objects
//! fetched.git/      the same, with a commit that came from elsewhere. Then `repo.git` borrows from it
//! worktree/         the working copy the engine changes
//! evidence/<n>/     diff.patch, check-<name>.log, prepare-<n>.log and engine.log of attempt n
//! ```
//!
//! A conversation is a folder too, with other files. See [`talk`].

mod access;
mod agents;
pub mod asker;
mod engine;
pub mod git;
pub mod harness;
mod models;
mod prepare;
mod probe;
mod process;
#[cfg(test)]
#[path = "../tests/program/mod.rs"]
mod program;
mod record;
pub mod remove;
mod rest;
pub mod run;
mod stage;
pub mod talk;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub use harness::Description;
pub use models::{
    Begins, FULL_ACCESS, ForPerson, LONGEST_MODEL, Model, Offered, Spot, in_quotes, is_model,
    is_one_step, offered,
};
pub use prepare::Preparation;
pub use probe::{Answered, Unanswered, Why, try_engine};
pub use process::{GIT_VARIABLES, leave_no_core_dumps};
pub use record::{
    CheckResult, Cost, Event, Mode, Opened, Outcome, Report, Settled, State, Stopped, Tokens, Usage,
};
pub use stage::{Check, Permissions, Stage};
pub use tokio_util::sync::CancellationToken;

use access::{Access, Server};
use agent_client_protocol::v1::schema::StopReason;
use engine::End as TurnEnd;
use record::{History, Recorder};
use tokio::signal::unix::{SignalKind, signal};

/// The runner could not do its job. What happens to the work itself, such as a crashed engine or
/// a failing check, is an [`Outcome`] instead.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("another runner is working on {0}")]
    AlreadyRunning(PathBuf),
    /// A cancel that the runner didn't get to in time, after so many seconds.
    #[error(
        "the run was asked to stop, and its runner hasn't stopped after {0} seconds. Flab doesn't \
         force it. The wish stays, so it stops as soon as it can"
    )]
    StillRunning(u64),
    #[error("question {0} is no longer open, so nothing changed")]
    Outdated(u32),
    /// Not in the state that a conversation is in now.
    #[error("{0}, so nothing changed")]
    Refused(String),
    #[error("git: {0}")]
    Git(String),
    #[error("could not stop process {id}: {source}")]
    Unstoppable { id: u32, source: io::Error },
    #[error("{path}: {source}")]
    File { path: PathBuf, source: io::Error },
}

pub type Result<T> = std::result::Result<T, Error>;

/// Turns an I/O error into an [`Error`] that names the file.
fn at(path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |source| Error::File {
        path: path.to_owned(),
        source,
    }
}

/// A token that is cancelled when this process receives SIGINT or SIGTERM.
pub fn cancel_on_signal() -> io::Result<CancellationToken> {
    let cancel = CancellationToken::new();
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let token = cancel.clone();
    tokio::spawn(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
        token.cancel();
    });
    Ok(cancel)
}

/// Runs a stage in a new folder, which must not exist yet.
pub async fn start(mut stage: Stage, run_dir: &Path, cancel: CancellationToken) -> Result<Report> {
    stage.validate()?;
    stage.repository = fs::canonicalize(&stage.repository).map_err(at(&stage.repository))?;
    stage.commit = git::resolve(&stage.repository, &stage.commit).await?;

    let run_dir = create_run_dir(run_dir, &stage.repository)?;
    // First, because opening the record syncs the folder.
    stage.save(&run_dir)?;
    let recorder = Recorder::open(&run_dir)?;
    let prompt = stage.prompt.clone();
    attempt(&stage, &recorder, History::default(), prompt, cancel).await
}

/// Creates the folder of a run, which must not exist yet, and returns its full path.
fn create_run_dir(run_dir: &Path, repository: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(run_dir).map_err(at(run_dir))?;
    let parent = absolute
        .parent()
        .ok_or_else(|| Error::Invalid("the run folder needs a parent".into()))?;
    // Compared without symbolic links, and before creating anything.
    let existing = parent.ancestors().find_map(|dir| dir.canonicalize().ok());
    if existing.is_some_and(|dir| dir.starts_with(repository)) {
        return Err(Error::Invalid(
            "the run folder can't be inside the repository".into(),
        ));
    }
    fs::create_dir_all(parent).map_err(at(parent))?;
    fs::create_dir(run_dir).map_err(at(run_dir))?;
    fs::canonicalize(run_dir).map_err(at(run_dir))
}

/// Works on an existing run again: after its runner died, or to send the work back.
///
/// The engine continues the same session. `message` is what to tell it, by default the original
/// prompt. If results were lost, the engine is told which ones first.
pub async fn resume(
    run_dir: &Path,
    message: Option<String>,
    cancel: CancellationToken,
) -> Result<Report> {
    let run_dir = fs::canonicalize(run_dir).map_err(at(run_dir))?;
    let stage = Stage::load(&run_dir)?;
    let recorder = Recorder::open(&run_dir)?;
    let history = History::load(&run_dir)?;
    let mut prompt = String::new();
    if history.prompted {
        prompt += &interruption(&history);
    }
    prompt += message.as_ref().unwrap_or(&stage.prompt);

    attempt(&stage, &recorder, history, prompt, cancel).await
}

/// What to tell the engine about the end of the last attempt. Empty if nothing was lost.
fn interruption(history: &History) -> String {
    let report = history.report(false);
    let mut text = String::new();
    if report.state == State::Interrupted {
        text += "The previous attempt was interrupted.\n";
    }
    if !report.unknown.is_empty() {
        text += "It is unknown whether these finished, so check before you continue:\n";
        for action in &report.unknown {
            text += &format!("- {action}\n");
        }
    }
    if !text.is_empty() {
        text.push('\n');
    }
    text
}

/// Reads what is known about a run, whether or not its runner is alive. Changes nothing.
pub fn inspect(run_dir: &Path) -> Result<Report> {
    // The lock comes first: a runner that finishes in between has then written everything.
    let alive = record::is_locked(run_dir)?;
    Ok(History::load(run_dir)?.report(alive))
}

async fn attempt(
    stage: &Stage,
    recorder: &Recorder,
    history: History,
    prompt: String,
    cancel: CancellationToken,
) -> Result<Report> {
    let evidence = start_attempt(recorder, history.attempt + 1)?;
    let work = Work {
        stage,
        recorder,
        worktree: recorder.run_dir().join("worktree"),
        evidence,
        cancel,
        access: None,
    };
    let (outcome, reason) = work.run(&history, &prompt).await?;
    recorder.record(Event::Finished { outcome, reason })?;
    Ok(History::load(recorder.run_dir())?.report(true))
}

/// Records a new attempt and creates the folder for its evidence, which it returns relative to the
/// run folder.
fn start_attempt(recorder: &Recorder, number: u32) -> Result<PathBuf> {
    recorder.record(Event::AttemptStarted {
        attempt: number,
        runner_pid: std::process::id(),
    })?;
    let evidence = PathBuf::from("evidence").join(number.to_string());
    let path = recorder.run_dir().join(&evidence);
    fs::create_dir_all(&path).map_err(at(&path))?;
    Ok(evidence)
}

/// One attempt at a stage.
struct Work<'a> {
    stage: &'a Stage,
    recorder: &'a Recorder,
    worktree: PathBuf,
    /// Relative to the run folder, so the record survives moving it.
    evidence: PathBuf,
    cancel: CancellationToken,
    /// What the engine gets of Flab, and whose turn it is.
    access: Option<(Server, asker::Turn)>,
}

type End = (Outcome, Option<String>);

impl Work<'_> {
    async fn run(&self, history: &History, prompt: &str) -> Result<End> {
        if !history.has_worktree
            && let Some(end) = self.create_worktree().await?
        {
            return Ok(end);
        }

        // A session that never got a prompt holds nothing worth continuing.
        let session = history.session.as_deref().filter(|_| history.prompted);
        let access = self.access.clone();
        let access =
            access.map(|(server, turn)| Access::grant(self.recorder.run_dir(), server, turn));
        let access = access.transpose()?;
        let turn = engine::Turn {
            stage: self.stage,
            recorder: self.recorder,
            worktree: &self.worktree,
            log: self.evidence.join("engine.log"),
            session,
            prompt,
            access: access.as_ref(),
        };
        let end = turn.run(&self.cancel).await?;
        // From here on, its key doesn't work any more.
        drop(access);

        // Only the end of a turn that went well can become a result.
        let result = matches!(end, TurnEnd::Done(StopReason::EndTurn));
        if let Err(error) = self.save_diff(result).await? {
            return Ok((Outcome::Error, Some(error)));
        }
        match end {
            TurnEnd::Done(StopReason::EndTurn) => self.run_checks().await,
            TurnEnd::Done(reason) => Ok((
                Outcome::Error,
                Some(format!("the engine stopped early: {reason:?}")),
            )),
            TurnEnd::Failed(reason) | TurnEnd::NotStarted(reason) => {
                Ok((Outcome::Error, Some(reason)))
            }
            TurnEnd::Stopped(Stopped::Cancelled) => Ok((Outcome::Cancelled, None)),
            TurnEnd::Stopped(Stopped::Timeout) => Ok((
                Outcome::TimedOut,
                Some(format!(
                    "the engine took more than {} s",
                    self.stage.timeout_seconds
                )),
            )),
        }
    }

    async fn create_worktree(&self) -> Result<Option<End>> {
        self.recorder.record(Event::WorktreeCreating {
            repository: self.stage.repository.clone(),
            commit: self.stage.commit.clone(),
        })?;
        let Stage {
            repository, commit, ..
        } = self.stage;
        let run_dir = self.recorder.run_dir();
        let created = tokio::select! {
            created = git::create_worktree(repository, commit, run_dir, &self.worktree) => created,
            () = self.cancel.cancelled() => return Ok(Some((Outcome::Cancelled, None))),
        };
        match created {
            Ok(tree) => self.recorder.record(Event::WorktreeCreated {
                tree,
                base: None,
                included: Vec::new(),
            })?,
            Err(error) => return Ok(Some((Outcome::Error, Some(error.to_string())))),
        }
        self.prepare_worktree().await
    }

    /// Runs what the product names to prepare the copy. An engine or a check only begins once all
    /// of it went well, also after a retry, which makes the copy anew.
    async fn prepare_worktree(&self) -> Result<Option<End>> {
        let Some(preparation) = &self.stage.prepare else {
            return Ok(None);
        };
        let limit = preparation.timeout_seconds;
        for (number, command) in preparation.commands.iter().enumerate() {
            let output = self.evidence.join(format!("prepare-{}.log", number + 1));
            self.recorder.record(Event::PrepareStarting {
                command: command.clone(),
                output: output.clone(),
            })?;
            let run_dir = self.recorder.run_dir();
            let path = run_dir.join(&output);
            let cancelled = self.cancel.cancelled();
            let (ran, cancelled) =
                prepare::run(command, run_dir, &self.worktree, &path, limit, cancelled).await?;
            self.recorder.record(Event::PrepareFinished {
                command: command.clone(),
                exit_code: ran.exit_code,
                stopped: ran.stopped,
                output,
                end: ran.end.clone(),
            })?;
            if cancelled.is_some() {
                return Ok(Some((Outcome::Cancelled, None)));
            }
            if let Some(failure) = ran.failure(command, limit) {
                let reason = format!("{failure}, and it prepares the copy");
                self.recorder.record(Event::PrepareFailed {
                    command: Some(command.clone()),
                    reason: reason.clone(),
                })?;
                let reason = format!("{reason}. Its last lines:\n{}", ran.last_lines());
                return Ok(Some((Outcome::Error, Some(reason))));
            }
        }
        self.recorder
            .record(Event::PrepareDone { skipped: false })?;
        Ok(None)
    }

    /// The inner error is git's, and is about the work rather than the record.
    async fn save_diff(&self, result: bool) -> Result<std::result::Result<(), String>> {
        let path = self.evidence.join("diff.patch");
        self.recorder.record(Event::DiffSaving)?;
        let saved = git::save_diff(
            self.recorder.run_dir(),
            &self.worktree,
            &self.stage.commit,
            &self.recorder.run_dir().join(&path),
        )
        .await;
        let tree = match saved {
            Ok(tree) => tree,
            Err(error) => return Ok(Err(format!("could not save the diff: {error}"))),
        };
        // Before any check runs or anyone reviews: they would judge files that no branch gets.
        let run_dir = self.recorder.run_dir();
        let commit = &self.stage.commit;
        match git::repository_inside(run_dir, &self.worktree, commit, &tree, result).await {
            Ok(None) => self.recorder.record(Event::DiffSaved { path, tree })?,
            Ok(Some(inside)) => return Ok(Err(inside)),
            Err(error) => return Ok(Err(format!("could not save the diff: {error}"))),
        }
        Ok(Ok(()))
    }

    /// Runs every check, even after one fails, so the engine gets all the feedback at once.
    async fn run_checks(&self) -> Result<End> {
        let mut failed = Vec::new();
        for check in &self.stage.checks {
            let result = match self.run_check(check).await? {
                Ok(result) => result,
                Err(error) => {
                    let reason = format!("could not run check {}: {error}", check.name);
                    return Ok((Outcome::Error, Some(reason)));
                }
            };
            let passed = result.passed();
            let cancelled = result.stopped == Some(Stopped::Cancelled);
            self.recorder.record(Event::CheckFinished(result))?;
            if cancelled {
                return Ok((Outcome::Cancelled, None));
            }
            if !passed {
                failed.push(check.name.as_str());
            }
        }
        Ok(if self.stage.checks.is_empty() {
            (Outcome::Unchecked, None)
        } else if failed.is_empty() {
            (Outcome::Passed, None)
        } else {
            (
                Outcome::Failed,
                Some(format!("failed checks: {}", failed.join(", "))),
            )
        })
    }

    /// A stage without an agent. What the checks leave in the working copy isn't work of anybody,
    /// so it is no diff and never a branch.
    ///
    /// Only an exit code says that something fails. A check that ended in another way says nothing
    /// about the code, and nobody is there to look into it, so a person is asked.
    async fn only_checks(&self, history: &History) -> Result<End> {
        if !history.has_worktree
            && let Some(end) = self.create_worktree().await?
        {
            return Ok(end);
        }
        let mut failed = Vec::new();
        let mut unclear = None;
        for check in &self.stage.checks {
            let name = &check.name;
            let result = match self.run_check(check).await? {
                Ok(result) => result,
                Err(error) => {
                    let reason = format!("could not run check {name}: {error}");
                    return Ok((Outcome::Error, Some(reason)));
                }
            };
            let end = match (result.stopped, result.exit_code) {
                (Some(Stopped::Cancelled), _) => Some((Outcome::Cancelled, None)),
                (Some(Stopped::Timeout), _) => {
                    let seconds = check.timeout_seconds;
                    let reason = format!("check {name} took more than {seconds} s");
                    Some((Outcome::TimedOut, Some(reason)))
                }
                (None, None) => {
                    let reason = format!("a signal ended check {name}");
                    Some((Outcome::Error, Some(reason)))
                }
                (None, Some(0)) => None,
                (None, Some(_)) => {
                    failed.push(name.as_str());
                    None
                }
            };
            self.recorder.record(Event::CheckFinished(result))?;
            if matches!(end, Some((Outcome::Cancelled, _))) {
                return Ok((Outcome::Cancelled, None));
            }
            unclear = unclear.or(end);
        }
        Ok(if !failed.is_empty() {
            let reason = format!("failed checks: {}", failed.join(", "));
            (Outcome::Failed, Some(reason))
        } else {
            unclear.unwrap_or((Outcome::Passed, None))
        })
    }

    async fn run_check(&self, check: &Check) -> Result<io::Result<CheckResult>> {
        let output = self.evidence.join(format!("check-{}.log", check.name));
        self.recorder.record(Event::CheckStarting {
            name: check.name.clone(),
            command: check.command.clone(),
            output: output.clone(),
        })?;
        let log = self.recorder.create_file(&output)?;
        let log_too = log.try_clone().map_err(at(&output))?;

        let mut command = process::command("sh", self.recorder.run_dir(), &self.worktree);
        command
            .args(["-c", &check.command])
            .stdout(log)
            .stderr(log_too);
        let mut process = match process::Process::spawn(command) {
            Ok(process) => process,
            Err(error) => return Ok(Err(error)),
        };
        let stopped = tokio::select! {
            _ = process.wait() => None,
            () = tokio::time::sleep(Duration::from_secs(check.timeout_seconds)) => Some(Stopped::Timeout),
            () = self.cancel.cancelled() => Some(Stopped::Cancelled),
        };
        let id = process.id();
        let status = process
            .stop(Duration::ZERO)
            .await
            .map_err(|source| Error::Unstoppable { id, source })?;
        Ok(Ok(CheckResult {
            name: check.name.clone(),
            exit_code: status.code(),
            stopped,
            output,
        }))
    }
}
