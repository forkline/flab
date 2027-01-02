//! The runner of a conversation. It holds the engine, sends what waits, and writes down what happens.
//!
//! What to do next always comes from the files. In memory there is only what can't be in a file: the
//! engine, and what is on its way.

use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::RequestPermissionRequest;
use jiff::Timestamp;
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use tokio::time::{Instant, sleep, timeout};
use tokio_util::sync::CancellationToken;

use super::choices::Choices;
use super::form;
use super::pictures::{PICTURES, Picture, WithBytes, get as get_picture};
use super::said::{self, BeginsIn, Fork, Pen, Place, Prompt, What, keep_steps_out, prompt};
use super::same;
use super::shows::Shows;
use super::state::{Answer, Closing, Talk, allows_once, stop_came_to};
use super::turns;
use super::wide::Wide;
use crate::access::{self, Access, Server};
use crate::agents::StopState;
use crate::engine::{
    self, Asked, Connected, Deletion, End, Engine, Keep, NoSession, Session, Steered, TurnEnd,
    Wanted, internal,
};
use crate::git::checkout::{self, Copied};
use crate::git::trees::{Left, LeftOut, Pace, Store, Taken};
use crate::harness::{ENGINE_ENDED, by_command, opencode};
use crate::models::{self, FULL_ACCESS, Spot};
use crate::prepare;
use crate::record::{
    self, Event, Going, Joined, Mode, Moment, Recorder, Settled, Stopped, TREE_FORMAT, TreeMoment,
};
use crate::rest::Live;
use crate::run::{Branch, Content, Leave, leave_branch, short_name};
use crate::{Error, Result, at, git};

/// How often the runner looks at what people said.
const POLL: Duration = Duration::from_millis(50);
/// How often it asks whether the main agent still works, before it sends the next message.
const ASK: Duration = Duration::from_millis(200);
/// How long the engine may take to say it. An engine that hangs must not keep "Stop" from working.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long the engine may take to end a turn after "Stop".
const STOP: Duration = Duration::from_secs(5);
/// How long the engine may take to say whether it takes a message into the turn.
const ADD: Duration = Duration::from_secs(15);
/// For how long reading what was said may fail, again and again, before the runner gives up.
const UNREADABLE: Duration = Duration::from_secs(10);
/// How long the engine may take to say that an agent which somebody stopped has stopped, with
/// those below it.
const AGENT_STOP: Duration = Duration::from_secs(15);
/// How long the engine may take to delete its sessions, with its start.
const FORGET: Duration = Duration::from_secs(30);
/// For how long a message waits for trees of the folder before it goes out, at most.
const BEFORE: Duration = Duration::from_secs(5);
/// How much of that the first tree of a private copy may take. The engine hasn't started yet.
const BEGIN: Duration = Duration::from_secs(3);
/// How long reading for a tree may take when nobody waits for it.
const AFTER: Duration = Duration::from_secs(60);

/// A runner whose folder was removed, or replaced by another one, ends after this at the latest.
pub const LOOK: Duration = Duration::from_secs(10);

/// What a runner needs besides the folder.
pub struct Context {
    /// Stops the runner. Whatever works then is interrupted.
    pub shutdown: CancellationToken,
    /// How long an engine stays that nobody uses. Without it, it stays until something else ends it.
    pub idle: Option<Duration>,
    /// How the engine gets Flab's operations. Without it, it has none.
    pub server: Option<Server>,
    /// Whether the engine's model gets a list of tasks, as Flab's settings say.
    pub lists: bool,
    /// How often it looks whether its folder is still there, such as [`LOOK`].
    pub look: Duration,
}

/// Works on a conversation until nobody has used it for a while. Does nothing if another runner
/// already works on it.
pub async fn work(dir: &Path, context: &Context) -> Result<()> {
    let dir = std::fs::canonicalize(dir).map_err(at(dir))?;
    loop {
        let recorder = match Recorder::open(&dir) {
            Ok(recorder) => recorder,
            // It reads everything that was said before it gives the lock back, or right after.
            Err(Error::AlreadyRunning(_)) => return Ok(()),
            Err(error) => return Err(error),
        };
        let mut runner = Runner::new(recorder, context)?;
        let shutdown = runner.shutdown.clone();
        let (recorder, stop) = (runner.recorder.clone(), shutdown.clone());
        // Without its folder, nobody sees what it does and nobody can tell it to end.
        let watch = async move {
            gone_twice(context.look, || recorder.is_gone()).await;
            stop.cancel();
            std::future::pending::<()>().await;
        };
        tokio::select! {
            worked = runner.work() => worked?,
            () = watch => {}
        }
        let more = runner.end()?;
        if !more || shutdown.is_cancelled() {
            return Ok(());
        }
    }
}

struct Runner<'a> {
    dir: PathBuf,
    /// The engine writes with it too.
    recorder: Arc<Recorder>,
    talk: Talk,
    context: &'a Context,
    /// Ends the engine, and then the runner.
    shutdown: CancellationToken,
    /// For how long the next message has waited for trees already.
    waited: Duration,
    /// Flab's full access just said yes to something, so the engine goes on.
    allowed: bool,
}

/// Until when to read for a tree that somebody waits for: a little less, so that what was read can
/// be remembered.
fn reading(left: Duration) -> Duration {
    left.saturating_sub(Duration::from_secs(1)).max(left / 2)
}

/// Whether the person chose that agents are told about `flab` blocks. A file that can't be read says
/// no, so that an engine gets what it got before.
fn tells_blocks(dir: &Path) -> bool {
    // The conversation's folder is `conversations/<id>` in the data folder.
    let choices = dir.ancestors().nth(2).map(Choices::load);
    choices.is_some_and(|choices| match choices {
        Ok(choices) => choices.tell_agents_about_blocks,
        Err(error) => {
            eprintln!("{error}");
            false
        }
    })
}

/// Returns when two looks in a row say that it is gone, so that one bad moment doesn't count.
async fn gone_twice(look: Duration, mut is_gone: impl FnMut() -> bool) {
    let mut was_gone = false;
    loop {
        sleep(look).await;
        let gone = is_gone();
        if was_gone && gone {
            return;
        }
        was_gone = gone;
    }
}

/// Something that the engine waits for.
struct Request {
    /// In `events.jsonl`.
    id: String,
    what: Wanted,
    responder: acp::v1::Responder<Value>,
}

/// Why the runner lets go of an engine that could go on.
enum Why {
    /// Nobody used it.
    Idle,
    /// Somebody removes it, or its copy.
    Closed,
    /// "Stop" can't be done in another way.
    Stop,
    /// Nothing was sent, because of this.
    Held(String),
}

/// The parts of the work with an engine that take a while. None of them needs the runner itself, so
/// it can go on listening.
type Pending<'a, T> = Option<Pin<Box<dyn Future<Output = T> + 'a>>>;
/// A tree that is being taken, and until when.
type Taking = (Pin<Box<dyn Future<Output = Result<Taken>>>>, Arc<Pace>);

/// A "Stop" for one agent that is under way.
struct OneStop<'a> {
    /// The id of the line that asked for it.
    line: String,
    agent: String,
    /// The one that the engine is asked to stop now: one below it, or it.
    now: Option<String>,
    /// The engine's answer to that, which isn't its end yet.
    call: Pending<'a, std::result::Result<(), String>>,
    until: Instant,
}

/// The next answer of the engine to one of these.
async fn answered(stops: &mut [OneStop<'_>]) -> (usize, std::result::Result<(), String>) {
    std::future::poll_fn(|context| {
        for (at, one) in stops.iter_mut().enumerate() {
            if let Some(call) = &mut one.call
                && let Poll::Ready(came) = call.as_mut().poll(context)
            {
                one.call = None;
                return Poll::Ready((at, came));
            }
        }
        Poll::Pending
    })
    .await
}

/// Makes a folder inside the conversation's own, and never that one again.
fn make_dir(path: &Path) -> std::io::Result<()> {
    match std::fs::create_dir(path) {
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        made => made,
    }
}

async fn done<T>(pending: &mut Pending<'_, T>) -> T {
    match pending {
        Some(future) => {
            let value = future.await;
            *pending = None;
            value
        }
        None => std::future::pending().await,
    }
}

impl<'a> Runner<'a> {
    fn new(recorder: Recorder, context: &'a Context) -> Result<Self> {
        let dir = recorder.run_dir().to_owned();
        let talk = Talk::load(&dir)?;
        let was_busy = talk.is_busy();
        // The engine of a runner that died may still be there, and its key would work again.
        access::revoke(&dir)?;
        let mut runner = Self {
            dir,
            recorder: Arc::new(recorder),
            talk,
            context,
            shutdown: context.shutdown.child_token(),
            waited: Duration::ZERO,
            allowed: false,
        };
        runner.record(Event::RunnerStarted {
            runner_pid: std::process::id(),
            by: None,
        })?;
        if was_busy {
            runner.interrupted("the runner went away")?;
        }
        // Whoever wanted to stop something has what they wanted.
        runner.finish_stops()?;
        runner.finish_agent_stops()?;
        Ok(runner)
    }

    /// Lets the next runner begin, and says whether there is something to do again.
    ///
    /// Whoever writes a message looks for a runner after that. If they still saw this one, their
    /// message is here now. If not, they start another one.
    fn end(mut self) -> Result<bool> {
        self.recorder.release();
        self.read()?;
        let talk = &self.talk;
        let chosen = talk.unprepared && talk.prepare_choice().is_some();
        Ok(talk.next_message().is_some()
            || talk.next_back().is_some()
            || talk.aside_is_due()
            || talk.next_branch().is_some()
            || talk.has_to_forget()
            || chosen && talk.closing().is_none())
    }

    /// Everything goes through the file, so that memory never says something else.
    ///
    /// Fails if it can't be read back, as when the folder was removed or moved. The runner would not
    /// see what it did, and do it again without an end.
    fn record(&mut self, event: Event) -> Result<()> {
        let before = self.talk.recorded();
        self.recorder.record(event)?;
        self.read()?;
        if self.talk.recorded() == before {
            let gone = "what was written can't be read back, so the runner ends";
            return Err(at(&self.dir.join(record::EVENTS))(std::io::Error::other(
                gone,
            )));
        }
        Ok(())
    }

    /// Goes on only with everything read. One read that fails must not end a healthy engine, and
    /// nothing may be done from what is half known, so it waits here.
    fn read(&mut self) -> Result<()> {
        let started = Instant::now();
        let lines = loop {
            match self.talk.read() {
                Ok(lines) => break lines,
                Err(error) if started.elapsed() > UNREADABLE => return Err(error),
                Err(_) => std::thread::sleep(POLL),
            }
        };
        for line in lines {
            eprintln!("this version of Flab doesn't understand, and ignores: {line}");
        }
        Ok(())
    }

    fn interrupted(&mut self, reason: &str) -> Result<()> {
        self.record(Event::TurnInterrupted {
            turn: self.talk.turn(),
            reason: reason.to_owned(),
            unsent: false,
        })
    }

    /// The same for an engine that ended by itself while it still kept the message, in the words
    /// of one that could still answer.
    fn interrupted_unsent(&mut self, reason: &str) -> Result<()> {
        const UNSENT: &str = "Your message wasn't sent: ";
        // An engine that could still answer may have begun with them.
        let reason = reason.strip_prefix(UNSENT).unwrap_or(reason);
        self.record(Event::TurnInterrupted {
            turn: self.talk.turn(),
            reason: format!("{UNSENT}{reason}"),
            unsent: true,
        })
    }

    fn finish_stops(&mut self) -> Result<()> {
        let stops: Vec<_> = self.talk.open_stops().map(str::to_owned).collect();
        for stop in stops {
            self.record(Event::Stopped { stop })?;
        }
        Ok(())
    }

    /// Where the engine is gone, nothing more comes of a "Stop" for one of its agents.
    fn finish_agent_stops(&mut self) -> Result<()> {
        let asked = self.talk.asked_agent_stops();
        let asked: Vec<_> = asked
            .map(|(line, agent)| (line.to_owned(), agent.to_owned()))
            .collect();
        for (line, agent) in asked {
            let state = self.talk.agent_state(&agent);
            let came = state.and_then(stop_came_to).unwrap_or(StopState::Lost);
            self.agent_stop_ended(line, agent, came, None)?;
        }
        Ok(())
    }

    fn agent_stop_ended(
        &mut self,
        stop: String,
        agent: String,
        came: StopState,
        why: Option<String>,
    ) -> Result<()> {
        self.record(Event::AgentStopEnded {
            stop,
            agent,
            came,
            why,
        })
    }

    /// Takes what a person asked to stop, writes down how it ended, and asks the engine for the
    /// next agent: the lowest one first, because one that ends wakes whoever started it.
    fn stop_agents<'s>(
        &mut self,
        session: &'s Session<'_>,
        stops: &mut Vec<OneStop<'s>>,
        open: &mut Vec<Request>,
    ) -> acp::Result<()> {
        let asked = self.talk.asked_agent_stops();
        let asked = asked.filter(|(line, _)| stops.iter().all(|one| one.line != *line));
        let asked: Vec<_> = asked
            .map(|(line, agent)| (line.to_owned(), agent.to_owned()))
            .collect();
        for (line, agent) in asked {
            self.record(Event::AgentStopping {
                stop: line.clone(),
                agent: agent.clone(),
            })
            .map_err(internal)?;
            stops.push(OneStop {
                line,
                agent,
                now: None,
                call: None,
                until: Instant::now() + AGENT_STOP,
            });
        }
        let mut at = 0;
        while let Some(one) = stops.get_mut(at) {
            let state = self.talk.agent_state(&one.agent);
            let came = match state {
                Some(state) => stop_came_to(state),
                None => Some(StopState::Lost),
            };
            let came =
                came.or_else(|| (one.until <= Instant::now()).then_some(StopState::NoAnswer));
            if let Some(came) = came {
                let OneStop { line, agent, .. } = stops.remove(at);
                self.agent_stop_ended(line, agent, came, None)
                    .map_err(internal)?;
                continue;
            }
            let has_ended = |agent: &String| {
                let state = self.talk.agent_state(agent);
                state.is_none_or(|state| stop_came_to(state).is_some())
            };
            if one.now.as_ref().is_none_or(has_ended) {
                let below = self.talk.working_below(&one.agent);
                let next = below
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| one.agent.clone());
                one.call = Some(Box::pin(session.stop_agent(&next)));
                one.now = Some(next);
            }
            // Nobody answers what it asks. Sent after the request above, so that it doesn't go on.
            if let Some(now) = one.now.clone() {
                self.cancel_asked_by(&now, open)?;
            }
            at += 1;
        }
        Ok(())
    }

    fn cancel_asked_by(&mut self, agent: &str, open: &mut Vec<Request>) -> acp::Result<()> {
        for request in std::mem::take(open) {
            if self.talk.asked_by(&request.id) == Some(agent) {
                self.finish(request, None)?;
            } else {
                open.push(request);
            }
        }
        Ok(())
    }

    /// The engine answered. If it refused, that ends the "Stop", unless the agent has ended in the
    /// meantime, which says more.
    fn agent_answered(
        &mut self,
        stops: &mut Vec<OneStop<'_>>,
        at: usize,
        came: std::result::Result<(), String>,
    ) -> acp::Result<()> {
        let Err(why) = came else {
            return Ok(());
        };
        self.read().map_err(internal)?;
        let Some(one) = stops.get(at) else {
            return Ok(());
        };
        let ended = |agent: &str| {
            let state = self.talk.agent_state(agent);
            state.is_none_or(|state| stop_came_to(state).is_some())
        };
        // It ended by itself, which is why the engine said no. The next look sees what is left.
        if one.now.as_deref().is_none_or(ended) || ended(&one.agent) {
            return Ok(());
        }
        let OneStop { line, agent, .. } = stops.remove(at);
        self.agent_stop_ended(line, agent, StopState::Refused, Some(why))
            .map_err(internal)
    }

    /// Nothing goes out until something new is said after so many lines.
    fn hold(&mut self, reason: &str, lines: usize) -> Result<()> {
        if self.talk.next_message().is_none() {
            return Ok(());
        }
        let reason = reason.to_owned();
        self.record(Event::MessagesHeld { reason, lines })
    }

    /// Goes on as long as something can be sent.
    async fn work(&mut self) -> Result<()> {
        loop {
            // Whatever a step did, a signal and the look at the folder get their turn.
            tokio::task::yield_now().await;
            self.read()?;
            if self.shutdown.is_cancelled() {
                return Ok(());
            }
            if self.talk.closing().is_some() {
                if self.talk.has_to_forget() {
                    self.forget().await?;
                }
                return Ok(());
            }
            if self.talk.next_back().is_some() {
                self.go_back().await?;
                continue;
            }
            if self.talk.aside_is_due() {
                self.bring_aside().await?;
                continue;
            }
            if self.talk.next_branch().is_some() {
                self.make_branch().await?;
                continue;
            }
            // A choice about the copy is acted on also where no message waits.
            let chosen = self.talk.unprepared && self.talk.prepare_choice().is_some();
            if !chosen && self.talk.next_message().is_none() {
                return Ok(());
            }
            let lines = self.talk.lines();
            if !self.talk.has_place
                && let Some(reason) = self.make_place().await?
            {
                self.hold(&reason, lines)?;
                self.finish_stops()?;
                continue;
            }
            let folder = self.folder();
            // A copy is Flab's own folder, so a link in its place isn't it.
            let there = match self.talk.about.place {
                Place::Copy { .. } => std::fs::symlink_metadata(&folder),
                _ => std::fs::metadata(&folder),
            };
            if !there.is_ok_and(|about| about.is_dir()) {
                // Another one in its place would look as if nothing had happened.
                self.hold(&format!("the folder {} is gone", folder.display()), lines)?;
                self.finish_stops()?;
                continue;
            }
            if !self.prepare(lines).await? || self.talk.next_message().is_none() {
                continue;
            }
            self.with_engine(lines).await?;
        }
    }

    /// Starts the engine for no other reason than to have it delete its sessions.
    async fn forget(&mut self) -> Result<()> {
        let logs = self.dir.join("engine");
        make_dir(&logs).map_err(at(&logs))?;
        let recorder = self.recorder.clone();
        let command = self.talk.about.engine.command.clone();
        let sessions = self.deletions();
        // The copy may be gone, and then the engine starts beside it.
        let mut folder = self.folder();
        if !folder.is_dir() {
            folder = self.dir.clone();
        }
        let engine = Engine {
            recorder: &recorder,
            command: &command,
            folder: &folder,
            log: PathBuf::from(format!("engine/{}.log", self.talk.engines + 1)),
            forms: false,
            blocks: false,
            keeps: None,
            lists: false,
        };
        let shutdown = self.shutdown.clone();
        let stop = async {
            tokio::select! {
                () = shutdown.cancelled() => Stopped::Cancelled,
                () = sleep(FORGET) => Stopped::Timeout,
            }
        };
        let live = Live::default();
        let take = |_: Asked| Err(internal("nobody is asked anything while it is deleted"));
        let work = async |engine: Connected<'_>| engine.delete_sessions(&sessions).await;
        let end = engine.hold(&live, &take, stop, work).await?;
        self.read()?;
        let failed = match end {
            End::Done(()) | End::Stopped(Stopped::Cancelled) => return Ok(()),
            End::Stopped(_) => "the engine didn't answer in time".to_owned(),
            End::Failed(reason) | End::NotStarted(reason) => reason,
        };
        self.keep(&failed)
    }

    fn deletions(&self) -> Vec<Deletion> {
        let all = self.talk.sessions_left();
        all.map(|session| Deletion {
            session: session.to_owned(),
            asked_before: self.talk.was_asked_to_delete(session),
        })
        .collect()
    }

    /// Says that the engine still has what it didn't delete.
    fn keep(&mut self, reason: &str) -> Result<()> {
        let left: Vec<_> = self.talk.sessions_left().map(str::to_owned).collect();
        for session in left {
            let reason = reason.to_owned();
            // One that was asked already may have deleted it.
            self.record(if self.talk.was_asked_to_delete(&session) {
                Event::SessionUnknown { session }
            } else {
                Event::SessionKept { session, reason }
            })?;
        }
        Ok(())
    }

    /// The folder in which the engine works.
    fn folder(&self) -> PathBuf {
        self.talk.about.place.folder(&self.dir)
    }

    /// Makes the private copy or the empty folder. Says why if it can't.
    async fn make_place(&mut self) -> Result<Option<String>> {
        let folder = self.folder();
        let (repository, commit, taken, included) = match self.talk.about.place.clone() {
            Place::Copy {
                repository,
                commit,
                taken,
                included,
            } => (repository, commit, taken, included),
            Place::Folder { .. } => return Ok(None),
            Place::Empty => {
                return match make_dir(&folder) {
                    Ok(()) => Ok(None),
                    Err(error) => Ok(Some(at(&folder)(error).to_string())),
                };
            }
        };
        self.record(Event::WorktreeCreating {
            repository: repository.clone(),
            commit: commit.clone(),
        })?;
        let dir = self.dir.clone();
        let shutdown = self.shutdown.clone();
        let copy = checkout::create_copy(&repository, &commit, &taken, &included, &dir, &folder);
        let made = tokio::select! {
            made = copy => made,
            stopped = self.stop_before_sending() => return stopped.map(Some),
            () = shutdown.cancelled() => return Ok(Some("the runner was told to stop".into())),
        };
        match made {
            Ok(Copied {
                tree,
                base,
                included,
            }) => {
                self.record(Event::WorktreeCreated {
                    tree,
                    base,
                    included,
                })?;
                self.begin_trees().await
            }
            Err(error) => Ok(Some(error.to_string())),
        }
    }

    /// Runs what the product names to prepare the private copy, before the first engine begins in
    /// it. False if it didn't go through: then the messages wait, and no engine starts before a
    /// person says how to go on.
    async fn prepare(&mut self, lines: usize) -> Result<bool> {
        if !self.talk.unprepared {
            return Ok(true);
        }
        let mut was_asked = false;
        if let Some((said, skips)) = self.talk.prepare_choice() {
            let said = said.to_owned();
            self.record(Event::PrepareAnswered { said })?;
            if skips {
                self.record(Event::PrepareDone { skipped: true })?;
                return Ok(true);
            }
            was_asked = true;
        } else if let Some(failed) = self.talk.prepare_failed() {
            let reason = failed.reason.clone();
            return self.unprepared(lines, &reason);
        }
        let Some(preparation) = self.talk.preparation().cloned() else {
            self.record(Event::PrepareDone { skipped: true })?;
            return Ok(true);
        };
        if let Some(reason) = preparation.ask.filter(|_| !was_asked) {
            self.record(Event::PrepareFailed {
                command: None,
                reason: reason.clone(),
            })?;
            return self.unprepared(lines, &reason);
        }
        let logs = self.dir.join("prepare");
        make_dir(&logs).map_err(at(&logs))?;
        let limit = preparation.timeout_seconds;
        for command in &preparation.commands {
            // A new name for each one, also after another try.
            let output = PathBuf::from(format!("prepare/{}.log", self.talk.recorded() + 1));
            self.record(Event::PrepareStarting {
                command: command.clone(),
                output: output.clone(),
            })?;
            let (dir, folder) = (self.dir.clone(), self.folder());
            let path = dir.join(&output);
            let shutdown = self.shutdown.clone();
            let stop = async {
                tokio::select! {
                    stopped = self.stop_preparing() => stopped.map(Some),
                    () = shutdown.cancelled() => Ok(None),
                }
            };
            let (ran, stopped) = prepare::run(command, &dir, &folder, &path, limit, stop).await?;
            self.record(Event::PrepareFinished {
                command: command.clone(),
                exit_code: ran.exit_code,
                stopped: ran.stopped,
                output,
                end: ran.end.clone(),
            })?;
            let failure = match stopped.transpose()? {
                // The runner was told to stop. The next one tries again.
                Some(None) => return Ok(false),
                Some(Some(_)) => Some(format!("you stopped `{command}`")),
                None => ran.failure(command, limit),
            };
            if let Some(reason) = failure {
                self.record(Event::PrepareFailed {
                    command: Some(command.clone()),
                    reason: reason.clone(),
                })?;
                return self.unprepared(lines, &reason);
            }
        }
        self.record(Event::PrepareDone { skipped: false })?;
        Ok(true)
    }

    /// Done once the person stops what prepares the copy, or removes what it is part of.
    async fn stop_preparing(&mut self) -> Result<()> {
        loop {
            self.read()?;
            if self.talk.closing().is_some() {
                return Ok(());
            }
            if self.talk.open_stops().next().is_some() {
                if self.talk.next_message().is_none() {
                    return Ok(());
                }
                // "Stop and send" leaves what waits, and no turn is there that it could end.
                self.finish_stops()?;
            }
            sleep(POLL).await;
        }
    }

    fn unprepared(&mut self, lines: usize, reason: &str) -> Result<bool> {
        self.hold(&format!("the copy isn't prepared: {reason}"), lines)?;
        self.finish_stops()?;
        Ok(false)
    }

    /// Keeps the first tree of the private copy that was just made. Says why if the message doesn't
    /// go out any more.
    async fn begin_trees(&mut self) -> Result<Option<String>> {
        let (since, pace) = (Instant::now(), Pace::new(BEGIN));
        let base = self.talk.base().map(str::to_owned);
        let place = self.talk.about.place.clone();
        let begun = turns::begin(self.dir.clone(), place, base, pace);
        let shutdown = self.shutdown.clone();
        let begun = tokio::select! {
            begun = begun => begun,
            stopped = self.stop_before_sending() => return stopped.map(Some),
            () = shutdown.cancelled() => return Ok(Some("the runner was told to stop".into())),
        };
        self.waited += since.elapsed();
        match begun {
            Some(Ok(taken)) => {
                let moment = Moment::After;
                self.kept(Ok(taken), vec![TreeMoment { turn: 0, moment }], false)?;
            }
            Some(Err(error)) => eprintln!("flab: the new copy has no tree of its own: {error}"),
            None => {}
        }
        Ok(None)
    }

    /// A tree of the folder as it is now, which reads for `limit` at most.
    fn taking(&self, limit: Duration) -> Taking {
        let base = self.talk.base().map(str::to_owned);
        let place = self.talk.about.place.clone();
        let pace = Pace::new(limit);
        if self.recorder.is_gone() {
            let gone = Error::Invalid("the conversation's folder isn't there any more".into());
            return (Box::pin(std::future::ready(Err(gone))), pace);
        }
        let taking = turns::take(self.dir.clone(), place, base, pace.clone());
        (Box::pin(taking), pace)
    }

    /// Writes down the tree that was taken, or why there is none, for all that asked for it. `busy`
    /// says whether something worked while it was taken.
    fn kept(&mut self, taken: Result<Taken>, moments: Vec<TreeMoment>, busy: bool) -> Result<()> {
        // Then the tree went with the folder, and the runner ends by itself.
        if self.recorder.is_gone() {
            return Ok(());
        }
        self.record(match taken {
            Ok(taken) => Event::TreeKept {
                version: TREE_FORMAT,
                moments,
                tree: taken.tree,
                commit: taken.commit,
                top: taken.top.to_str().map(str::to_owned),
                busy,
                left_out: taken.left_out,
            },
            Err(error) => Event::TreeFailed {
                moments,
                reason: error.to_string(),
            },
        })
    }

    /// Keeps the tree after a turn whose engine has ended, and listens meanwhile. Whoever waits
    /// for something else waits as long as before a message, and no longer.
    async fn take_after(&mut self) -> Result<()> {
        let (mut taking, pace) = self.taking(AFTER);
        let shutdown = self.shutdown.clone();
        let busy = self.talk.is_busy();
        let mut waits: Option<Instant> = None;
        let ended = |why: &str| Err(Error::Invalid(why.to_owned()));
        let taken = loop {
            tokio::select! {
                taken = &mut taking => break taken,
                () = shutdown.cancelled() => break ended("the runner was told to stop"),
                () = sleep(POLL) => {}
            }
            self.read()?;
            if self.talk.closing().is_some() {
                break ended("the conversation was closed");
            }
            // Nothing works any more, so this is what they wanted.
            self.finish_stops()?;
            let is_waiting =
                self.talk.next_message().is_some() || self.talk.next_branch().is_some();
            if is_waiting && waits.is_none() {
                waits = Some(Instant::now());
                pace.shorten(reading(BEFORE.saturating_sub(self.waited)));
            }
        };
        if let Some(since) = waits {
            self.waited += since.elapsed();
        }
        let (turn, moment) = (self.talk.turn(), Moment::After);
        self.kept(taken, vec![TreeMoment { turn, moment }], busy)
    }

    /// Takes the conversation back, or undoes that. What is to happen is written down before any
    /// file changes, so that after a stop in the middle it is done again.
    async fn go_back(&mut self) -> Result<()> {
        let Some(said) = self.talk.next_back() else {
            return Ok(());
        };
        let (said, what) = (said.id.clone(), said.what.clone());
        // A step reads these files and this repository, so none begins while they change. One that
        // began just before ends in a few minutes at the latest.
        let _no_steps = loop {
            if let Some(held) = keep_steps_out(&self.dir)? {
                break held;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        let going = match self.talk.going(&said) {
            Some(going) => going.clone(),
            None => match self.plan_back(&said, &what).await {
                Ok(going) => {
                    self.record(Event::BackStarting(Box::new(going.clone())))?;
                    going
                }
                Err(error) => {
                    let reason = error.to_string();
                    return self.record(Event::BackFailed { said, reason });
                }
            },
        };
        let (expected, its_left_out) = going
            .from
            .as_ref()
            .map_or((&going.keep, &going.keep_left_out), |(tree, out)| {
                (tree, out)
            });
        let trees = (expected.as_str(), going.to.as_str());
        let left_out = (&its_left_out[..], &going.to_left_out[..]);
        let left = match self.restore(trees, left_out, &going.skip).await {
            Ok(left) => left,
            Err(error) => {
                let reason = format!(
                    "{error}. Some files may have changed. What was there is kept, and nothing \
                     else is lost"
                );
                return self.record(Event::BackFailed { said, reason });
            }
        };
        let (tree, left_out) = match self.take_tree().await {
            Ok(taken) => (Some(taken.tree), taken.left_out),
            Err(error) => {
                eprintln!("flab: no tree was kept after going back: {error}");
                (None, Vec::new())
            }
        };
        self.record(Event::BackDone {
            said,
            left,
            tree,
            left_out,
        })
    }

    /// Everything that going back needs, before anything is changed: the files as they are now are
    /// kept, and the engine copied its history.
    async fn plan_back(&mut self, said: &str, what: &What) -> Result<Going> {
        let refused = |why: String| Error::Refused(why);
        let (mut from, mut skip) = (None, Vec::new());
        let (turn, to, to_left_out, mut session, mut fork, cut) = match what {
            What::Back { before } => {
                let turn = self.talk.turn_of(before);
                let turn = turn.ok_or_else(|| refused(format!("no message {before} was sent")))?;
                let (to, to_left_out) = turns::files_before(&self.dir, turn)?;
                let cut = self
                    .talk
                    .cut(Some(turn), Timestamp::now())
                    .map_err(refused)?;
                (Some(turn), to, to_left_out, None, None, cut)
            }
            What::Undo { back } => {
                let before = self.talk.before_going(back).ok_or_else(|| {
                    refused("Flab didn't keep what it would need to undo this".to_owned())
                })?;
                (from, skip) = (Some(before.went), before.left_as_it_was);
                let (to, to_left_out) = before.keep;
                (None, to, to_left_out, before.session, before.fork, None)
            }
            _ => return Err(refused("this doesn't ask to go back".to_owned())),
        };
        let now = self.take_tree().await.map_err(|error| {
            refused(format!(
                "Flab couldn't keep what is there now, so it changed nothing: {error}"
            ))
        })?;
        match cut {
            None => {}
            Some(cut) if self.talk.harness_id() == Some("claude") => fork = Some(cut),
            Some(cut) => session = Some(self.copy_of(&cut, None).await?),
        }
        let also = match turn {
            Some(turn) => self.also(turn, &now, &to).await?,
            None => Vec::new(),
        };
        Ok(Going {
            said: said.to_owned(),
            turn,
            keep: now.tree,
            keep_left_out: now.left_out,
            from,
            skip,
            to,
            to_left_out,
            session,
            fork,
            also,
        })
    }

    /// The files that going back to before `turn` changes although no turn had changed them last.
    async fn also(&self, turn: u32, now: &Taken, to: &str) -> Result<Vec<String>> {
        let outside = turns::changed_outside(&self.dir, turn, (&now.tree, &now.left_out)).await?;
        let store = Store::new(&self.dir);
        let borrowed = turns::borrowed(&store, &self.dir, &self.talk.about.place).await;
        let changes = store.differing(borrowed.as_deref(), &now.tree, to).await?;
        let changes = changes.iter().map(|one| String::from_utf8_lossy(&one.path));
        let also = changes.filter(|path| outside.contains(path.as_ref()));
        Ok(also.map(std::borrow::Cow::into_owned).collect())
    }

    /// Has OpenCode copy a session. It stays in its folder without `folder`.
    async fn copy_of(&self, fork: &Fork, folder: Option<&Path>) -> Result<String> {
        let work = self.dir.join("fork");
        make_dir(&work).map_err(at(&work))?;
        let command = &self.talk.about.engine.command;
        let copied = opencode::fork(command, &work, &fork.session, fork.before, folder).await;
        let _ = std::fs::remove_dir_all(&work);
        copied.map_err(Error::Refused)
    }

    /// A tree of the folder as it is now.
    async fn take_tree(&self) -> Result<Taken> {
        let (taking, _) = self.taking(AFTER);
        taking.await
    }

    /// Makes the files of the folder, as far as they are as the tree `now` says, as `to` has them.
    async fn restore(
        &self,
        (now, to): (&str, &str),
        left_out: (&[LeftOut], &[LeftOut]),
        skip: &[String],
    ) -> Result<Vec<Left>> {
        let place = self.talk.about.place.clone();
        if matches!(place, Place::Folder { .. }) {
            return Err(Error::Refused(
                "Flab changes no file in your own folder".to_owned(),
            ));
        }
        let folder = turns::folder(&self.dir, &place, self.talk.base()).await?;
        let store = Store::new(&self.dir);
        let borrowed = turns::borrowed(&store, &self.dir, &place).await;
        let scratch = self.dir.join("restore");
        store
            .restore(
                borrowed.as_deref(),
                &folder,
                (now, to),
                (left_out, skip),
                &scratch,
            )
            .await
    }

    /// Makes what a conversation that went on aside begins with: its folder, the files in it, and
    /// for OpenCode its copy of the history. After a stop in the middle it goes on from there.
    async fn bring_aside(&mut self) -> Result<()> {
        let Some(from) = self.talk.about.from.clone() else {
            return Ok(());
        };
        let lines = self.talk.lines();
        let failed = |reason: String| Event::AsideFailed { reason, lines };
        if !self.talk.is_brought() {
            if !self.talk.has_place
                && let Some(reason) = self.make_place().await?
            {
                return self.record(failed(reason));
            }
            let brought = async {
                let now = self.take_tree().await?;
                let left_out = (&now.left_out[..], &[][..]);
                self.restore((&now.tree, &from.tree), left_out, &[]).await
            };
            // What isn't in the new copy's own trees has nothing to do with what is brought.
            let left = match brought.await {
                Ok(left) => left,
                Err(error) => return self.record(failed(error.to_string())),
            };
            let taken = self.take_tree().await;
            let moment = Moment::After;
            self.kept(taken, vec![TreeMoment { turn: 0, moment }], false)?;
            self.record(Event::AsideBrought { left })?;
        }
        if self.talk.lacks_aside()
            && let Some(history) = &from.history
        {
            let folder = self.folder();
            match self.copy_of(history, Some(&folder)).await {
                Ok(session) => {
                    let from = history.session.clone();
                    self.record(Event::SessionForked { session, from })?;
                }
                Err(error) => return self.record(failed(error.to_string())),
            }
        }
        Ok(())
    }

    /// Leaves the private copy as a branch in the person's repository.
    async fn make_branch(&mut self) -> Result<()> {
        let event = match self.create_branch().await {
            Ok(branch) => Event::BranchCreated(branch),
            Err(error @ (Error::Git(_) | Error::Invalid(_) | Error::File { .. })) => {
                let reason = error.to_string();
                Event::BranchFailed { reason }
            }
            Err(error) => return Err(error),
        };
        self.record(event)
    }

    async fn create_branch(&self) -> Result<Branch> {
        let Place::Copy {
            repository, commit, ..
        } = &self.talk.about.place
        else {
            return Err(Error::Invalid("there is no private copy".into()));
        };
        let (title, asked, planned) = self.talk.next_branch().expect("somebody asked for one");
        let mut name = short_name(&title);
        if name.is_empty() {
            name.push_str("conversation");
        }
        let leave = Leave {
            repository,
            start: commit,
            is_fetched: false,
            title: &title,
            name: &name,
        };
        if let Some(planned) = planned {
            return leave_branch(&self.recorder, &leave, Content::Planned(planned)).await;
        }
        // One commit, however it was asked for: without the engine's, nothing gets out that it
        // committed and removed again.
        let tree = match asked {
            Some(tree) => tree.to_owned(),
            None => {
                let diff = self.dir.join("branch.diff");
                let tree = git::save_diff(&self.dir, &self.folder(), commit, &diff).await?;
                std::fs::remove_file(&diff).map_err(at(&diff))?;
                tree
            }
        };
        let files = git::differing(&self.dir, commit, &tree).await?;
        git::nothing_left(&self.dir, &self.folder(), commit, &files).await?;
        leave_branch(&self.recorder, &leave, Content::Only(&tree)).await
    }

    /// Waits for a "Stop" that leaves nothing to send, while a message is about to go out. Returns
    /// why it didn't.
    async fn stop_before_sending(&mut self) -> Result<String> {
        loop {
            self.read()?;
            if self.talk.open_stops().next().is_some() {
                if self.talk.next_message().is_none() {
                    return Ok("you stopped before it was sent".into());
                }
                // "Stop and send" leaves what waits, and there is no turn yet that it could end.
                self.finish_stops()?;
            }
            sleep(POLL).await;
        }
    }

    /// Starts the engine and works with it until it ends, for whatever reason.
    ///
    /// `lines` is how much was said when this try began.
    async fn with_engine(&mut self, lines: usize) -> Result<()> {
        let logs = self.dir.join("engine");
        make_dir(&logs).map_err(at(&logs))?;
        let recorder = self.recorder.clone();
        let command = self.talk.about.engine.command.clone();
        let folder = self.folder();
        // Read at each start of an engine, and without `flab mcp` there is nothing to tell it with.
        let blocks = self.context.server.is_some() && tells_blocks(&self.dir);
        // Only for a conversation of Flab, whose folder is in its data folder.
        let data = self.context.server.as_ref();
        let data = data.and_then(|_| models::data_of(&self.dir).map(Path::to_owned));
        let spot = Spot::from(&self.talk.about.place);
        let engine = Engine {
            recorder: &recorder,
            command: &command,
            folder: &folder,
            log: PathBuf::from(format!("engine/{}.log", self.talk.engines + 1)),
            forms: true,
            blocks,
            keeps: data.as_deref().map(|data| Keep {
                data,
                spot: Some(&spot),
                mode_later: true,
            }),
            lists: self.context.lists,
        };
        let live = Live::default();
        let turn = self.talk.turn();
        let shutdown = self.shutdown.clone();
        let stop = async {
            shutdown.cancelled().await;
            Stopped::Cancelled
        };
        let (ask, mut asked) = unbounded_channel();
        let take = |request: Asked| {
            live.asks(&request.params);
            ask.send(request).map_err(internal)
        };
        // The key is there as long as this engine is, over all its turns.
        let access = self.context.server.clone();
        let access = access
            .map(|server| Access::grant_talk(&self.dir, server, &self.talk.about.id, blocks))
            .transpose()?;
        let work = async |engine: Connected<'_>| {
            self.use_engine(engine, access.as_ref(), &live, &mut asked)
                .await
        };
        let end = engine.hold(&live, &take, stop, work).await;
        drop(access);
        let end = end?;

        // As it was before the engine ended, because the end isn't read yet.
        let (open, busy) = (self.talk.has_open_turn(), self.talk.is_busy());
        self.read()?;
        // All that is written by now was written for that turn, also what the runner hadn't read
        // yet: nothing says before this that the engine is gone.
        let said = self.talk.lines();
        self.finish_agent_stops()?;
        let ending = self.talk.closing().is_some() || self.shutdown.is_cancelled();
        match end {
            End::Done(Why::Idle | Why::Closed) => {}
            End::Done(Why::Stop) => {
                if open {
                    self.interrupted("the engine didn't end the turn when you stopped it")?;
                }
                self.finish_stops()?;
            }
            End::Done(Why::Held(reason)) => {
                self.hold(&reason, lines)?;
                self.finish_stops()?;
            }
            End::Stopped(_) if busy => self.interrupted("the runner was told to stop")?,
            End::Stopped(_) => {}
            End::Failed(reason) | End::NotStarted(reason) => {
                if busy {
                    // Only its last word counts. If it may have said more, the message may have
                    // arrived.
                    if open && live.heard_all() && self.talk.is_kept() {
                        self.interrupted_unsent(&reason)?;
                    } else {
                        self.interrupted(&reason)?;
                    }
                    // What waits was written for the end of that turn, and not for half of it.
                    self.hold(&reason, said)?;
                } else if self.talk.turn() == turn {
                    // Otherwise this would go on for ever.
                    self.hold(&reason, lines)?;
                }
                // An engine that worked and ended between two turns is just started again.
            }
        }
        // A turn that was cut short, also by "Stop", has no tree of its end yet. Nothing that
        // was sent before this engine gets one now, because much may have happened since.
        if !ending && self.talk.turn() > turn && self.talk.lacks_tree {
            self.take_after().await?;
        }
        Ok(())
    }

    async fn use_engine(
        &mut self,
        engine: Connected<'_>,
        access: Option<&Access>,
        live: &Live,
        asked: &mut UnboundedReceiver<Asked>,
    ) -> acp::Result<Why> {
        let session = self.talk.session().map(str::to_owned);
        let had_mode = self.talk.mode().is_some() && !self.talk.takes_own_mode();
        let fork = self.talk.fork().cloned().filter(|_| session.is_none());
        let may = self.talk.may_ask_nothing();
        let opened = {
            let opening = engine.open(session.as_deref(), had_mode, may, fork.as_ref(), access);
            let mut opening = std::pin::pin!(opening);
            loop {
                tokio::select! {
                    opened = &mut opening => break opened,
                    stopped = self.stop_before_sending() => {
                        return Ok(Why::Held(stopped.map_err(internal)?));
                    }
                    Some(request) = asked.recv() => {
                        // Nobody asked for anything yet, and the engine may wait for this.
                        let mut open = Vec::new();
                        self.take(request, &mut open, None)?;
                        self.cancel_all(&mut open)?;
                    }
                }
            }
        };
        let mut session = match opened {
            Ok(session) => session,
            Err(NoSession::Failed(error)) => return Err(error),
            Err(NoSession::Lost(reason)) => {
                let session = session.unwrap_or_default();
                let why = format!("the engine can't load this conversation: {reason}");
                let lost = Event::SessionLost { session, reason };
                self.record(lost).map_err(internal)?;
                return Ok(Why::Held(why));
            }
        };
        session.learn_to_ask().await;
        let needed_model = self.needs_model(&session);
        // Before one that somebody chose is set. With another model it is known after that is set.
        if !needed_model {
            session.keep_mode();
        }
        if let Some(why) = self.restore_mode(&session).await? {
            return Ok(Why::Held(why));
        }
        // An engine that starts again has its own. The chosen one is set before the next message,
        // or already for the mode. Until then the record keeps the one before, so that it names each
        // change once.
        if !needed_model {
            // So is the effort.
            let needs_effort = self.needs_effort(&session);
            let before = self.talk.effort().map(str::to_owned);
            self.record(Event::ModelSet {
                model: session.model(),
                effort: before.filter(|_| needs_effort).or_else(|| session.effort()),
            })
            .map_err(internal)?;
        }
        self.converse(&session, live, asked).await
    }

    /// A resumed session can start in the mode of the engine's settings, so the conversation's
    /// is set again, also one that never asks: the person chose it for this conversation. If the
    /// engine doesn't take it, this says why: the conversation keeps its mode, and nothing goes out
    /// in the other one until the person chooses. Before the first message goes out, one that the
    /// person began in the field gets its first mode here. Any other begins in the engine's own, and
    /// the message waits if the person read about another one.
    async fn restore_mode(&mut self, session: &Session<'_>) -> acp::Result<Option<String>> {
        let takes_own = self.talk.takes_own_mode();
        if !takes_own
            && let Some(had) = self.talk.mode().cloned()
            && session.mode().is_some_and(|now| now.mode != had.mode)
        {
            // The one that a person chose since is set before the next message, and until then the
            // record keeps the one before.
            if self.talk.wanted_mode().is_some() {
                self.offers_now(session, had)?;
                return Ok(None);
            }
            let name = had.name.as_deref().unwrap_or(&had.mode);
            let name = models::in_quotes(name, 100);
            let refused = format!("the engine doesn't go back to the mode “{name}”");
            // Flab's own lies over one of the engine.
            let within = self.talk.within().map(str::to_owned);
            let within = within.filter(|mode| !session.is_in(mode));
            let mut why = match within {
                Some(mode) => self.enter_mode(session, &mode, &refused).await?,
                None => None,
            };
            if why.is_none() {
                why = self.enter_mode(session, &had.mode, &refused).await?;
            }
            if why.is_some() {
                self.offers_now(session, had)?;
                return Ok(why);
            }
        }
        // With another model it may have other modes, so then this waits until that is set.
        if !self.needs_model(session) {
            self.enter_first_mode(session).await?;
        }
        let mode = session.mode();
        if mode.is_some() || (takes_own && self.talk.mode().is_some()) {
            self.record(Event::ModeSet {
                mode,
                modes: session.modes(),
                within: session.within(),
                chosen: None,
            })
            .map_err(internal)?;
        }
        Ok(None)
    }

    /// The mode of a conversation that the person began in Flab's field without choosing one there:
    /// the one that they chose last, or the usual one. If the engine doesn't take it, such as where
    /// an organisation switches it off, the conversation begins in the engine's own, and nothing is
    /// held for that. Says whether the engine was asked.
    async fn enter_first_mode(&mut self, session: &Session<'_>) -> acp::Result<bool> {
        let first = match self.talk.begins_in() {
            Some(BeginsIn::Last { mode }) => {
                let is_it = |one: &Mode| match mode.as_str() {
                    // The engine can have one of its own by now.
                    FULL_ACCESS => one.asks.as_deref() == Some("never"),
                    mode => one.mode == mode,
                };
                session.modes().into_iter().find(is_it)
            }
            Some(BeginsIn::Usual {}) => session.usual_mode(),
            Some(BeginsIn::Own {}) | None => None,
        };
        let first = first.filter(|one| !session.is_in(&one.mode) && self.talk.read_about(one));
        let Some(first) = first else {
            return Ok(false);
        };
        let set = session.set_mode(&first.mode).await;
        if session.is_closed() {
            return Err(closed());
        }
        if let Err(error) = set {
            engine::report(&self.recorder, &error);
        }
        Ok(true)
    }

    /// Writes down what the session offers now, for a conversation that keeps this mode. One that was
    /// just refused must not stay among those that a person can choose.
    fn offers_now(&mut self, session: &Session<'_>, keeps: Mode) -> acp::Result<()> {
        let modes = session.modes();
        // The engine can have changed its own by then, as for another model.
        if modes == self.talk.modes() && self.talk.mode() == Some(&keeps) {
            return Ok(());
        }
        self.record(Event::ModeSet {
            within: self.talk.within().map(str::to_owned),
            mode: Some(keeps),
            modes,
            chosen: None,
        })
        .map_err(internal)
    }

    /// Tells the engine a mode, and returns why it isn't in it then. An engine can have a mode only
    /// with some models, so what it refuses is tried again with the model of the conversation.
    async fn enter_mode(
        &mut self,
        session: &Session<'_>,
        mode: &str,
        refused: &str,
    ) -> acp::Result<Option<String>> {
        let mut set = session.set_mode(mode).await;
        if set.is_err() && !session.is_closed() && self.needs_model(session) {
            if let Some(why) = self.enter_model(session).await? {
                return Ok(Some(why));
            }
            set = session.set_mode(mode).await;
        }
        if session.is_closed() {
            return Err(closed());
        }
        let reason = set
            .err()
            .map(|error| engine::report(&self.recorder, &error));
        Ok(reason.map(|reason| format!("{refused} ({reason})")))
    }

    /// Whether the engine uses another model than the one that a person chose.
    fn needs_model(&self, session: &Session<'_>) -> bool {
        let wanted = self.talk.wanted_model();
        wanted.is_some() && session.model().as_deref() != wanted
    }

    /// Tells the engine the model that a person chose, and returns why it doesn't take it.
    async fn enter_model(&mut self, session: &Session<'_>) -> acp::Result<Option<String>> {
        let Some(wanted) = self.talk.wanted_model().map(str::to_owned) else {
            return Ok(None);
        };
        let set = session.set_model(&wanted).await;
        if session.is_closed() {
            return Err(closed());
        }
        if let Err(error) = set {
            let reason = engine::report(&self.recorder, &error);
            // The page knows these words, and says what to do.
            return Ok(Some(format!(
                "the engine doesn't take the model “{wanted}” ({reason})"
            )));
        }
        self.record_model(session)?;
        Ok(None)
    }

    fn record_model(&mut self, session: &Session<'_>) -> acp::Result<()> {
        self.record(Event::ModelSet {
            model: session.model(),
            effort: session.effort(),
        })
        .map_err(internal)
    }

    /// Whether the engine uses another level of effort than the one that a person chose. A model
    /// without levels needs none.
    fn needs_effort(&self, session: &Session<'_>) -> bool {
        let (wanted, now) = (self.talk.wanted_effort(), session.effort());
        wanted.is_some() && now.is_some() && now.as_deref() != wanted
    }

    /// Tells the engine the level of effort that a person chose, and returns why it doesn't take it.
    async fn enter_effort(&mut self, session: &Session<'_>) -> acp::Result<Option<String>> {
        let Some(wanted) = self.talk.wanted_effort().map(str::to_owned) else {
            return Ok(None);
        };
        let set = session.set_effort(&wanted).await;
        if session.is_closed() {
            return Err(closed());
        }
        if let Err(error) = set {
            let reason = engine::report(&self.recorder, &error);
            let wanted = models::in_quotes(&wanted, 100);
            // The page knows these words, and says what to do.
            return Ok(Some(format!(
                "the engine doesn't take the effort “{wanted}” ({reason})"
            )));
        }
        self.record_model(session)?;
        Ok(None)
    }

    /// Tells the engine the mode, the model and the effort that a person chose since the last message.
    /// `false` if it doesn't take them, and then nothing is sent.
    async fn take_choices(&mut self, session: &Session<'_>) -> acp::Result<bool> {
        let chosen = self.talk.wanted_mode();
        let chosen = chosen.map(|(from, mode)| (from.to_owned(), mode.to_owned()));
        let mode = chosen.as_ref().map(|(_, mode)| mode.as_str());
        let needs_model = self.needs_model(session);
        if mode.is_none() && !needs_model && !self.needs_effort(session) {
            return Ok(true);
        }
        let lines = self.talk.lines();
        let before = session.mode();
        let mut why = self.enter_both(session, mode).await?;
        // Somebody who wanted to be asked nothing loses nothing if a new conversation begins in the
        // engine's own mode, so it doesn't wait for them.
        let begins_without = self.talk.turn() == 0
            && self.talk.may_ask_nothing()
            && mode.is_some_and(|mode| !session.is_in(mode) && session.is_full_access(mode));
        if why.is_some() && begins_without {
            why = self.enter_both(session, None).await?;
        }
        // While the message waits for another model, the field says the mode in which it then goes.
        if why.is_some() && self.talk.takes_own_mode() {
            self.enter_first_mode(session).await?;
        }
        let is_in = begins_without || mode.is_none_or(|mode| session.is_in(mode));
        let changed = needs_model && session.modes() != self.talk.modes();
        if (chosen.is_some() && is_in) || session.mode() != before || (why.is_none() && changed) {
            // A choice that the engine didn't take stays open, so nothing goes out without it.
            let from = chosen.filter(|_| is_in).map(|(from, _)| from);
            self.record(Event::ModeSet {
                mode: session.mode(),
                modes: session.modes(),
                within: session.within(),
                chosen: from,
            })
            .map_err(internal)?;
        } else if why.is_some()
            && let Some(mode) = self.talk.mode().cloned()
        {
            self.offers_now(session, mode)?;
        }
        // The levels are those of the model, so it comes last.
        let why = match why {
            None if self.needs_effort(session) => self.enter_effort(session).await?,
            why => why,
        };
        let Some(why) = why else { return Ok(true) };
        self.hold(&why, lines).map_err(internal)?;
        Ok(false)
    }

    /// The mode goes first, because it can come with a model of its own. The model can take it away
    /// again, so it is looked at once more.
    async fn enter_both(
        &mut self,
        session: &Session<'_>,
        mode: Option<&str>,
    ) -> acp::Result<Option<String>> {
        let name = models::in_quotes(mode.unwrap_or_default(), 100);
        for _ in 0..2 {
            if let Some(mode) = mode
                && !session.is_in(mode)
            {
                let refused = format!("the engine doesn't take the mode “{name}”");
                let why = self.enter_mode(session, mode, &refused).await?;
                if why.is_some() {
                    return Ok(why);
                }
            }
            if !self.needs_model(session) {
                return Ok(None);
            }
            let why = self.enter_model(session).await?;
            if why.is_some() {
                return Ok(why);
            }
        }
        let mode = mode.filter(|mode| !session.is_in(mode));
        Ok(mode.map(|_| {
            format!("the engine doesn't take the mode “{name}” (it has none with the chosen model)")
        }))
    }

    /// Sends messages one after the other, and listens all the time.
    async fn converse(
        &mut self,
        session: &Session<'_>,
        live: &Live,
        asked: &mut UnboundedReceiver<Asked>,
    ) -> acp::Result<Why> {
        let mut open: Vec<Request> = Vec::new();
        // The agents that somebody stops.
        let mut stops = Vec::new();
        let mut turn: Pending<'_, acp::Result<TurnEnd>> = None;
        // A message on its way into that turn.
        let mut adding: Pending<'_, (Adding, Steered)> = None;
        // After a turn, while something may still work.
        let mut rest: Pending<'_, Settled> = None;
        // When the engine has to have ended the turn that somebody stopped.
        let mut stopping: Option<Instant> = None;
        // What the engine did up to here is already in the state.
        let mut seen = live.sign();
        let mut ask_at = Instant::now();
        let mut used = Instant::now();
        // The tree that is being taken, what it is for, and whether something worked meanwhile.
        let mut keeping: Pending<'_, Result<Taken>> = None;
        let mut pace = Pace::new(Duration::ZERO);
        let mut wanted: Vec<TreeMoment> = Vec::new();
        let mut worked = false;
        // The message that waited when that tree was begun.
        let mut sees: Option<String> = None;
        // The turn about to begin that has its tree, or goes without one, and for which message.
        let mut ready: Option<(u32, String)> = None;
        // The message that waits for its tree, and until when.
        let mut waits: Option<(String, Instant)> = None;
        let (mut ended, mut was_busy) = (false, self.talk.is_busy());
        loop {
            self.read().map_err(internal)?;
            for (message, turn) in self.talk.left_in_the_engine() {
                self.record(Event::MessageAdded {
                    message,
                    turn,
                    became: Joined::Kept,
                    why: None,
                })
                .map_err(internal)?;
            }
            // Only when nothing works, so there is nothing to end but the engine.
            if let Some(closing) = self.talk.closing() {
                if closing == Closing::Delete {
                    let sessions = self.deletions();
                    if timeout(FORGET, session.delete_sessions(&sessions))
                        .await
                        .is_err()
                    {
                        self.read().map_err(internal)?;
                        let reason = "the engine didn't answer in time";
                        self.keep(reason).map_err(internal)?;
                    }
                }
                return Ok(Why::Closed);
            }
            self.hear_mode(session)?;
            while let Ok(request) = asked.try_recv() {
                self.take(request, &mut open, Some(session))?;
            }
            if self.answer(&mut open)? | std::mem::take(&mut self.allowed) {
                live.expect();
                // The silence until now says nothing about what works.
                rest = rest
                    .map(|_| -> Pin<Box<dyn Future<Output = _>>> { Box::pin(session.settle()) });
            }
            if stopping.is_some() {
                self.cancel_all(&mut open)?;
            }
            self.stop_agents(session, &mut stops, &mut open)?;
            if stopping.is_none() && self.talk.open_stops().next().is_some() {
                let asks = !open.is_empty();
                if turn.is_some() {
                    session.cancel()?;
                    self.cancel_all(&mut open)?;
                    stopping = Some(Instant::now() + STOP);
                } else if rest.is_some() || asks || self.talk.runs_on() {
                    self.cancel_all(&mut open)?;
                    // No engine has a way to stop what works outside a turn.
                    return Ok(Why::Stop);
                } else {
                    self.finish_stops().map_err(internal)?;
                }
            }
            if turn.is_some()
                && adding.is_none()
                && stopping.is_none()
                && let Some((about, Prompt { text, typed }, pictures)) = self.add_next(session)?
            {
                adding = Some(Box::pin(async move {
                    let steer = session.steer(&about.message, &text, typed, &pictures);
                    let came = timeout(ADD, steer).await.unwrap_or(Steered::Unsure);
                    (about, came)
                }));
            }
            let is_free = turn.is_none() && rest.is_none() && open.is_empty();
            // The engine ends, because its history is about to be another one.
            if is_free && keeping.is_none() && self.talk.next_back().is_some() {
                return Ok(Why::Idle);
            }
            if is_free && self.talk.next_branch().is_some() {
                self.make_branch().await.map_err(internal)?;
                used = Instant::now();
            }
            // What worked is over, so this is what it left.
            let busy = turn.is_some() || self.talk.is_busy();
            if std::mem::take(&mut ended) || (was_busy && !busy) {
                wanted.retain(|one| one.moment == Moment::Before);
                let (turn, moment) = (self.talk.turn(), Moment::After);
                let (taking, its_pace) = self.taking(AFTER);
                if let Some((_, until)) = waits.as_ref().filter(|_| !wanted.is_empty()) {
                    its_pace.shorten(reading(until.saturating_duration_since(Instant::now())));
                }
                wanted.push(TreeMoment { turn, moment });
                sees = self.talk.next_message().map(|said| said.id.clone());
                (keeping, pace, worked) = (Some(taking), its_pace, false);
                ready = None;
            }
            was_busy = busy;
            worked |= busy;
            let waiting = self.talk.next_message().map(|said| said.id.clone());
            // What a person wrote before a message is in a tree only if that was begun when the
            // message was there. No other one is the tree from before it.
            if sees != waiting {
                wanted.retain(|one| one.moment == Moment::After);
            }
            // A tree for a message that is no longer about to go out is out of date.
            if waiting.is_none() {
                ready = None;
            }
            // One that the turn didn't take goes before those that were written after it.
            let can_send = turn.is_none() && adding.is_none() && !self.talk.goes_on();
            let due = can_send && waiting.is_some() && ask_at <= Instant::now();
            let next = self.talk.turn() + 1;
            let for_it = waiting.clone().map(|message| (next, message));
            if due && ready != for_it {
                let before = TreeMoment {
                    turn: next,
                    moment: Moment::Before,
                };
                let until = match &waits {
                    Some((message, until)) if Some(message) == waiting.as_ref() => *until,
                    _ => {
                        let left = BEFORE.saturating_sub(self.waited);
                        // One that goes on already gets as long.
                        if keeping.is_some() {
                            pace.shorten(reading(left));
                        }
                        let until = Instant::now() + left;
                        waits = waiting.clone().map(|message| (message, until));
                        until
                    }
                };
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    keeping = None;
                    if !wanted.contains(&before) {
                        wanted.push(before);
                    }
                    let slow = format!("it took more than {} seconds", BEFORE.as_secs());
                    let slow = Err(Error::Invalid(slow));
                    self.kept(slow, std::mem::take(&mut wanted), worked)
                        .map_err(internal)?;
                    ready = for_it;
                } else if keeping.is_none() {
                    let (taking, its_pace) = self.taking(reading(left));
                    (keeping, pace, worked) = (Some(taking), its_pace, busy);
                    sees.clone_from(&waiting);
                    wanted.push(before);
                } else if sees == waiting && !wanted.contains(&before) {
                    wanted.push(before);
                }
                // Else an older one goes on. It is kept for what it was begun for, and then one
                // for this message is begun.
            } else if due {
                used = Instant::now();
                match self.send_next(session, live).await? {
                    Next::Sent(Prompt { text, typed }, pictures) => {
                        turn = Some(Box::pin(async move {
                            session.prompt(&text, typed, &pictures).await
                        }));
                        rest = None;
                        self.waited = Duration::ZERO;
                    }
                    Next::Nothing => {}
                    Next::MainWorks => {
                        // What it does until the message goes out isn't part of that turn.
                        (ready, waits) = (None, None);
                        ask_at = Instant::now() + ASK;
                        if rest.is_none() {
                            let unasked = !session.can_ask();
                            self.record(Event::AgentsWaiting { unasked })
                                .map_err(internal)?;
                            rest = Some(Box::pin(session.settle()));
                        }
                    }
                }
            }
            tokio::select! {
                end = done(&mut turn) => {
                    // They came before the end, so the record says it like that.
                    while let Ok(request) = asked.try_recv() {
                        self.take(request, &mut open, Some(session))?;
                    }
                    // The same counts for an answer that is there already.
                    let came = tokio::select! {
                        biased;
                        came = done(&mut adding) => Some(came),
                        () = std::future::ready(()) => None,
                    };
                    if let Some((about, came)) = came {
                        self.end_adding(about, came)?;
                    }
                    seen = live.sign();
                    used = Instant::now();
                    ended = true;
                    let settled = end.as_ref().is_ok_and(|end| end.settled);
                    self.end_turn(end, session, live)?;
                    if stopping.take().is_some() {
                        // What the engine said before its answer.
                        self.read().map_err(internal)?;
                        if self.talk.runs_on() || !is_quiet(session, live).await {
                            return Ok(Why::Stop);
                        }
                        self.finish_stops().map_err(internal)?;
                    } else if live.helped() {
                        let unasked = !session.can_ask();
                            self.record(Event::AgentsWaiting { unasked }).map_err(internal)?;
                        rest = Some(if settled {
                            Box::pin(std::future::ready(Settled::Engine))
                        } else {
                            Box::pin(session.settle())
                        });
                    }
                }
                (about, came) = done(&mut adding) => self.end_adding(about, came)?,
                // Nobody is done who waits for an answer.
                by = done(&mut rest), if open.is_empty() => {
                    seen = live.sign();
                    used = Instant::now();
                    self.record(Event::AgentsSettled { by }).map_err(internal)?;
                }
                () = live.wakes(seen), if turn.is_none() && rest.is_none() => {
                    let unasked = !session.can_ask();
                            self.record(Event::AgentsWaiting { unasked }).map_err(internal)?;
                    rest = Some(Box::pin(session.settle()));
                }
                Some(request) = asked.recv() => {
                    self.take(request, &mut open, Some(session))?;
                }
                (at, came) = answered(&mut stops) => self.agent_answered(&mut stops, at, came)?,
                taken = done(&mut keeping) => {
                    let before = wanted.iter().find(|one| one.moment == Moment::Before);
                    if let Some(before) = before {
                        ready = sees.clone().map(|message| (before.turn, message));
                    }
                    self.kept(taken, std::mem::take(&mut wanted), worked).map_err(internal)?;
                }
                () = sleep(POLL) => {}
            }
            if stopping.is_some_and(|until| until <= Instant::now()) {
                return Ok(Why::Stop);
            }
            let used = live.heard().map_or(used, |heard| heard.max(used));
            if let Some(idle) = self.context.idle
                && turn.is_none()
                && adding.is_none()
                && rest.is_none()
                && keeping.is_none()
                && stops.is_empty()
                && open.is_empty()
                && !self.talk.runs_on()
                && self.talk.next_message().is_none()
                && session.can_come_back()
                && used.elapsed() >= idle
            {
                self.record(Event::EngineIdle).map_err(internal)?;
                return Ok(Why::Idle);
            }
        }
    }

    /// Flab's own full access needs nothing of the engine, so a person who ends it or begins it in
    /// the middle of a turn has it at once. The engine gets its own mode before the next message, as
    /// always.
    fn hear_mode(&mut self, session: &Session<'_>) -> acp::Result<()> {
        let Some((from, wanted)) = self.talk.wanted_mode() else {
            return Ok(());
        };
        let (from, wanted) = (from.to_owned(), wanted.to_owned());
        match wanted == FULL_ACCESS {
            true if !session.allows_itself() && session.can_allow_at_once() => {
                session.allow_at_once();
            }
            false if session.allows_itself() => session.end_full_access(),
            _ => return Ok(()),
        }
        self.record(Event::ModeSet {
            mode: session.mode(),
            modes: session.modes(),
            within: session.within(),
            chosen: session.is_in(&wanted).then_some(from),
        })
        .map_err(internal)
    }

    /// The option of a request that Flab's full access chooses by itself. Not after "Stop", and only
    /// what Flab knows as an approval: everything else is for the person.
    fn allows(&self, request: &Value, session: &Session<'_>) -> Option<String> {
        let is_on = session.allows_itself()
            && self.talk.is_allowed_all()
            && self.talk.may_ask_nothing()
            && self.talk.open_stops().next().is_none();
        let option = is_on.then(|| allows_once(request)).flatten();
        option.map(str::to_owned)
    }

    /// Writes down what the engine wants to know. Without a session, it is still opening.
    fn take(
        &mut self,
        asked: Asked,
        open: &mut Vec<Request>,
        session: Option<&Session<'_>>,
    ) -> acp::Result<()> {
        let Asked {
            what,
            params,
            responder,
        } = asked;
        let is_valid = match what {
            Wanted::Permission => {
                serde_json::from_value::<RequestPermissionRequest>(params.clone()).is_ok()
            }
            Wanted::Form => form::fields(&params).is_some(),
        };
        if !is_valid {
            return responder.respond_with_error(acp::Error::invalid_params());
        }
        if what == Wanted::Permission
            && let Some(session) = session
            && !responder.cancellation().is_cancelled()
        {
            // So that nobody chooses to be asked between the look and the answer.
            let _pen = Pen::take(&self.dir).map_err(internal)?;
            self.read().map_err(internal)?;
            self.hear_mode(session)?;
            if let Some(option) = self.allows(&params, session) {
                let response = engine::chosen(Some(&option));
                let request = params;
                self.record(Event::PermissionAllowed { request, option })
                    .map_err(internal)?;
                self.allowed = true;
                return responder.respond(response);
            }
        }
        let id = self.talk.next_request();
        open.push(Request {
            id: id.clone(),
            what,
            responder,
        });
        self.record(match what {
            Wanted::Permission => {
                let folder = self.folder();
                let command = self.talk.about.engine.command.clone();
                let leads_away = same::leads_away(&params, &folder);
                Event::PermissionWaiting {
                    id,
                    leads_away,
                    wide: Wide::of(&params, &folder).filter(|_| !leads_away),
                    shows: Some(Shows::of(&params, &folder, by_command(&command))),
                    request: params,
                }
            }
            Wanted::Form => Event::FormWaiting {
                id,
                request: params,
            },
        })
        .map_err(internal)
    }

    /// Passes on what people said to these, now or earlier. Returns whether there was something.
    fn answer(&mut self, open: &mut Vec<Request>) -> acp::Result<bool> {
        let mut answered = false;
        for request in std::mem::take(open) {
            if request.responder.cancellation().is_cancelled() {
                // The engine doesn't want to know it any more.
                self.finish(request, None)?;
            } else if self.talk.answer(&request.id).is_none() {
                open.push(request);
            } else {
                // Until this is written down, somebody could take back what they allowed.
                let _pen = Pen::take(&self.dir).map_err(internal)?;
                self.read().map_err(internal)?;
                let answer = self.talk.answer(&request.id);
                match answer.map(|(by, answer)| (by.to_owned(), answer)) {
                    None => open.push(request),
                    answer => {
                        self.finish(request, answer)?;
                        answered = true;
                    }
                }
            }
        }
        Ok(answered)
    }

    /// After "Stop", as ACP asks.
    fn cancel_all(&mut self, open: &mut Vec<Request>) -> acp::Result<()> {
        for request in open.drain(..) {
            self.finish(request, None)?;
        }
        Ok(())
    }

    /// Without an answer, it is cancelled.
    fn finish(&mut self, request: Request, answer: Option<(String, Answer)>) -> acp::Result<()> {
        let Request {
            id,
            what,
            responder,
        } = request;
        let (answer, given) = answer.unzip();
        let (event, response) = match what {
            Wanted::Permission => {
                let option = match given {
                    Some(Answer::Permission(option)) => option,
                    _ => None,
                };
                let response = engine::chosen(option.as_deref());
                let request = Some(id);
                let event = Event::PermissionAnswering {
                    option,
                    request,
                    answer,
                };
                (event, response)
            }
            Wanted::Form => {
                let (action, response) = match given {
                    Some(Answer::Form(Some(values))) => {
                        ("accept", json!({"action": "accept", "content": values}))
                    }
                    Some(_) => ("decline", json!({"action": "decline"})),
                    None => ("cancel", json!({"action": "cancel"})),
                };
                let event = Event::FormAnswering {
                    request: id,
                    action: action.to_owned(),
                    answer,
                };
                (event, response)
            }
        };
        self.record(event).map_err(internal)?;
        responder.respond(response)
    }

    /// Writes down that the next message goes out, and returns what the engine gets.
    async fn send_next(&mut self, session: &Session<'_>, live: &Live) -> acp::Result<Next> {
        if !self.take_choices(session).await? {
            return Ok(Next::Nothing);
        }
        if self.talk.takes_own_mode() {
            session.keep_mode();
            if self.enter_first_mode(session).await? {
                self.record(Event::ModeSet {
                    mode: session.mode(),
                    modes: session.modes(),
                    within: session.within(),
                    chosen: None,
                })
                .map_err(internal)?;
            }
        }
        // OpenCode doesn't pass on the main agent's words if a message comes while it goes on by
        // itself. See `docs/experiments/0028-writing-while-agents-work.md`.
        match timeout(PATIENCE, session.works()).await {
            Ok(Some(true)) => {
                live.reacts();
                return Ok(Next::MainWorks);
            }
            // It doesn't work yet, but it will in a moment.
            Ok(Some(false)) if live.is_told() => return Ok(Next::MainWorks),
            // No answer is no "no". The wait for the main agent asks again, and "Stop" ends it.
            Err(_) => return Ok(Next::MainWorks),
            _ => {}
        }
        if session.is_closed() {
            // It certainly doesn't arrive, so it must not look as if it had been sent.
            return Err(closed());
        }

        let (mode, modes) = (session.mode(), session.modes());
        if let Some(why) = self.talk.unexpected(mode.as_ref(), &modes) {
            let lines = self.talk.lines();
            self.hold(&why, lines).map_err(internal)?;
            return Ok(Next::Nothing);
        }

        let _pen = Pen::take(&self.dir).map_err(internal)?;
        // Nobody can take it back from here on. What was said until now still counts.
        self.read().map_err(internal)?;
        let next = self.talk.next_message();
        let next = next.filter(|_| self.talk.open_stops().next().is_none() && !self.talk.goes_on());
        let Some(What::Message {
            text,
            along,
            pictures,
            ..
        }) = next.map(|said| said.what.clone())
        else {
            return Ok(Next::Nothing);
        };
        let message = next.map(|said| said.id.clone()).unwrap_or_default();
        let pictures = match self.load_pictures(session, &pictures) {
            Ok(pictures) => pictures,
            // Without them it would be another message, so it waits for the person.
            Err(why) => {
                let lines = self.talk.lines();
                self.hold(&why, lines).map_err(internal)?;
                return Ok(Next::Nothing);
            }
        };
        let turn = self.talk.turn() + 1;
        let mark = said::mark().map_err(internal)?;
        let prompt = prompt(&message, &text, &along, &mark);
        self.record(Event::MessageSending { message, turn })
            .map_err(internal)?;
        Ok(Next::Sent(prompt, pictures))
    }

    /// Writes down that a message goes into the turn that works, if there is one to add, and returns
    /// what the engine gets.
    fn add_next(
        &mut self,
        session: &Session<'_>,
    ) -> acp::Result<Option<(Adding, Prompt, Vec<WithBytes>)>> {
        if self.talk.next_to_add().is_none() {
            return Ok(None);
        }
        let _pen = Pen::take(&self.dir).map_err(internal)?;
        // Nobody can take it back from here on.
        self.read().map_err(internal)?;
        let next = self.talk.next_to_add();
        let Some((message, what)) = next.map(|said| (said.id.clone(), said.what.clone())) else {
            return Ok(None);
        };
        let What::Message {
            text,
            along,
            pictures,
            ..
        } = what
        else {
            return Ok(None);
        };
        let turn = self.talk.turn();
        let pictures = match self.load_pictures(session, &pictures) {
            Ok(pictures) => pictures,
            Err(why) => {
                self.record(Event::MessageAdded {
                    message,
                    turn,
                    became: Joined::Waits,
                    why: Some(why),
                })
                .map_err(internal)?;
                return Ok(None);
            }
        };
        let mark = said::mark().map_err(internal)?;
        let prompt = prompt(&message, &text, &along, &mark);
        let about = Adding { message, turn };
        self.record(Event::MessageAdding {
            message: about.message.clone(),
            turn,
        })
        .map_err(internal)?;
        Ok(Some((about, prompt, pictures)))
    }

    /// Writes down whether the turn took a message.
    fn end_adding(&mut self, about: Adding, came: Steered) -> acp::Result<()> {
        // So that nobody takes it back between the look and the line.
        let _pen = Pen::take(&self.dir).map_err(internal)?;
        self.read().map_err(internal)?;
        let Adding { message, turn } = about;
        let (became, why) = match came {
            Steered::Taken => (Joined::Added, None),
            Steered::Unsure => (Joined::Unsure, None),
            // It was on its way when somebody pressed "Stop".
            Steered::NotTaken if self.talk.is_taken_back(&message) => (Joined::TakenBack, None),
            Steered::NotTaken => {
                let why = "the engine didn't take it into this turn";
                (Joined::Waits, Some(why.to_owned()))
            }
        };
        self.record(Event::MessageAdded {
            message,
            turn,
            became,
            why,
        })
        .map_err(internal)
    }

    /// The bytes of the pictures of a message, or why it can't be sent with them.
    fn load_pictures(
        &self,
        session: &Session<'_>,
        pictures: &[Picture],
    ) -> std::result::Result<Vec<WithBytes>, String> {
        if pictures.is_empty() {
            return Ok(Vec::new());
        }
        session.takes_pictures().map_err(str::to_owned)?;
        let folder = self.dir.join(PICTURES);
        let load = |picture: &Picture| {
            let found = get_picture(&folder, &picture.id).map_err(|error| error.to_string())?;
            found.ok_or_else(|| format!("the picture {} of your message is gone", picture.id))
        };
        pictures.iter().map(load).collect()
    }

    fn end_turn(
        &mut self,
        end: acp::Result<TurnEnd>,
        session: &Session<'_>,
        live: &Live,
    ) -> acp::Result<()> {
        let (stop_reason, error, tokens) = match end {
            Ok(end) => (end.reason(), None, end.tokens),
            // Its last word. The closing of its connection can be heard later than this answer, and
            // what waits must not be sent into an engine that has ended.
            Err(error) if i32::from(error.code) == ENGINE_ENDED => {
                live.closed();
                return Err(error);
            }
            Err(error) if session.is_closed() || acp::is_incoming_transport_closed(&error) => {
                return Err(error);
            }
            Err(error) => {
                if let Some(limit) = session.limit_in(&error) {
                    let until = limit.until;
                    self.record(Event::LimitReached { until })
                        .map_err(internal)?;
                }
                let mut words = engine::report(&self.recorder, &error);
                if self.talk.a_picture_may_be_why() && !has_another_reason(&error) {
                    say_of_the_picture(&mut words);
                }
                ("error".to_owned(), Some(words), None)
            }
        };
        self.record(Event::TurnEnded {
            stop_reason,
            error,
            turn: Some(self.talk.turn()),
        })
        .map_err(internal)?;
        live.end(tokens);
        let usage = engine::usage(live);
        self.record(Event::Usage(usage)).map_err(internal)
    }
}

/// ACP's code for a sign-in that is missing or no longer works.
const AUTH_REQUIRED: i32 = -32000;

/// Whether the engine says in the fields of its error that a sign-in or a limit is why, so that no
/// picture is. Its words are never read for this. Flab's adapter for Claude Code sends words only.
fn has_another_reason(error: &acp::Error) -> bool {
    let data = error.data.as_ref();
    let field = |name: &str| data.and_then(|data| data.get(name));
    let name = field("errorName").and_then(|name| name.as_str());
    i32::from(error.code) == AUTH_REQUIRED
        || field("status").and_then(|status| status.as_u64()) == Some(429)
        || field("retryAfterMs").is_some()
        || field(flab_claude::LIMIT).is_some()
        || name.is_some_and(|name| name == "provider.quota" || name.ends_with("-limit"))
}

/// Adds to the engine's words what a person can do if a picture is why the turn failed. Flab can't
/// know whether it is.
fn say_of_the_picture(words: &mut String) {
    if !words.ends_with(['.', '!', '?']) {
        words.push('.');
    }
    words.push_str(
        " A picture in this conversation may be the reason: it's sent again with each message, and \
         a new conversation goes on without it.",
    );
}

/// A message on its way into a turn.
struct Adding {
    message: String,
    /// The number of the turn.
    turn: u32,
}

/// What came of the look for something to send.
enum Next {
    /// This text has to go out now, with these pictures.
    Sent(Prompt, Vec<WithBytes>),
    Nothing,
    /// It has to wait for the main agent.
    MainWorks,
}

/// Whether surely nothing works any more after a turn that was stopped.
async fn is_quiet(session: &Session<'_>, live: &Live) -> bool {
    if !live.helped() {
        return true;
    }
    !live.may_work() && timeout(PATIENCE, session.works()).await == Ok(Some(false))
}

fn closed() -> acp::Error {
    internal("the engine closed the connection")
}

#[cfg(test)]
mod tests {
    use super::super::{Conversation, create, has_runner, said, say};
    use super::*;

    #[tokio::test]
    async fn one_look_that_finds_nothing_is_not_enough() {
        let mut looks = [true, false, true, false, true, true].into_iter();
        gone_twice(Duration::ZERO, || {
            looks.next().expect("it ends at the sixth look")
        })
        .await;
        assert_eq!(looks.next(), None);
    }
    use crate::asker::Asker;

    #[test]
    fn a_message_in_the_last_moment_of_a_runner_is_seen() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().join("c");
        let about = Conversation {
            prepare: None,
            id: "c".into(),
            at: jiff::Timestamp::now(),
            by: None,
            product: None,
            place: Place::Empty,
            automation: None,
            makes: None,
            asked: None,
            from: None,
            engine: said::Engine {
                name: "x".into(),
                command: vec!["x".into()],
                model: None,
                effort: None,
                mode: None,
                shown_mode: None,
                begins: None,
            },
        };
        create(&dir, &about).unwrap();
        assert!(!has_runner(&dir).unwrap());
        let context = Context {
            shutdown: CancellationToken::new(),
            idle: None,
            server: None,
            lists: true,
            look: LOOK,
        };
        let runner = || Runner::new(Recorder::open(&dir).unwrap(), &context).unwrap();
        let first = runner();
        assert!(!first.end().unwrap());
        assert!(!has_runner(&dir).unwrap());

        let second = runner();
        assert!(second.talk.next_message().is_none());
        let message = What::Message {
            text: "Just in time".into(),
            along: Vec::new(),
            pictures: Vec::new(),
            add: false,
        };
        say(&dir, &Asker::command(), None, vec![message]).unwrap();
        // So nobody else starts a runner.
        assert!(has_runner(&dir).unwrap());
        assert!(second.end().unwrap());
    }
}
