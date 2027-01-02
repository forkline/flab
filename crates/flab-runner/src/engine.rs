//! Talking to an engine over the Agent Client Protocol: starting it, turns, and ending it. The only
//! module that sends ACP. [`Turn`] is all three at once, for a stage of a run.

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    CancelNotification, ClientCapabilities, ClientSessionCapabilities, CompactionCapabilities,
    ContentBlock, DeleteSessionRequest, ElicitationCapabilities, ElicitationFormCapabilities,
    EnvVariable, ImageContent, InitializeRequest, LoadSessionRequest, McpServer, McpServerStdio,
    Meta, NewSessionRequest, PermissionOptionKind, PromptRequest, RequestPermissionRequest,
    SessionConfigKind, SessionConfigOption, SessionConfigSelect, SessionConfigSelectOption,
    SessionConfigSelectOptions, SetSessionConfigOptionRequest, StopReason, SubagentCapabilities,
};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use crate::access::{self, Access};
use crate::agents;
use crate::harness::{self, Can, Description, Harness, ListSwitch};
use crate::models;
use crate::process::{self, Process};
use crate::record::{Cost, Event, Mode, Recorder, Settled, Stopped, Tokens, Usage};
use crate::rest::Live;
use crate::talk::{Fork, WithBytes};
use crate::{CancellationToken, Error, Permissions, Result, Stage};

/// How long an engine may take to exit once its connection is closed.
const EXIT_GRACE: Duration = Duration::from_secs(3);
/// How long to keep reading after the engine exited. Its children may hold the pipe open.
const DRAIN: Duration = Duration::from_millis(500);
/// How to start an engine, and where it works.
pub struct Engine<'a> {
    pub recorder: &'a Recorder,
    /// The command that speaks ACP on stdin and stdout.
    pub command: &'a [String],
    pub folder: &'a Path,
    /// Where the engine's stderr goes, relative to the run folder.
    pub log: PathBuf,
    /// Someone can fill in a form.
    pub forms: bool,
    /// Flab's server tells it that it can write `flab` blocks. For the record.
    pub blocks: bool,
    pub keeps: Option<Keep<'a>>,
    /// It is the engine of a conversation, and its model gets a list of tasks: the switch for
    /// that in Flab's settings isn't off. See [`harness::list_of_tasks`].
    pub lists: bool,
}

/// To keep which models an engine offers and in which mode it begins. See [`crate::models`].
#[derive(Clone, Copy)]
pub struct Keep<'a> {
    /// Flab's data folder.
    pub data: &'a Path,
    /// Where the engine works, if that says something about later sessions.
    pub spot: Option<&'a models::Spot>,
    /// The mode in which a new session begins is kept by [`Session::keep_mode`], and not when it is
    /// opened: another model can bring another mode.
    pub mode_later: bool,
}

/// How the time with an engine ended.
pub enum End<T> {
    Done(T),
    Stopped(Stopped),
    /// The engine crashed, or answered with an error.
    Failed(String),
    /// There is no such program, for example.
    NotStarted(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    Permission,
    Form,
}

/// Something that the engine wants an answer to.
pub struct Asked {
    pub what: Wanted,
    /// As it came.
    pub params: Value,
    pub responder: acp::v1::Responder<Value>,
}

impl Engine<'_> {
    /// Starts the engine, does `work` with it until that is done or `stop` says so, and ends it.
    /// Whatever happens, the engine itself is not running afterwards.
    ///
    /// All that the engine says is recorded as long as it runs, also between two turns. What it asks
    /// goes to `asked`, which must not wait, because nothing else is heard in that time.
    pub async fn hold<T>(
        &self,
        live: &Live,
        asked: &(dyn Fn(Asked) -> acp::Result<()> + Sync),
        stop: impl Future<Output = Stopped>,
        work: impl AsyncFnOnce(Connected<'_>) -> acp::Result<T>,
    ) -> Result<End<T>> {
        let run_dir = self.recorder.run_dir();
        let (now, program) = match harness::look_up(self.command, self.folder) {
            None => (Cow::Borrowed(self.command), None),
            Some(Ok((command, program))) => (Cow::Owned(command), Some(program)),
            Some(Err(why)) => {
                return Ok(End::NotStarted(format!(
                    "could not start the engine: {why}"
                )));
            }
        };
        self.recorder.record(Event::EngineStarting {
            command: now.to_vec(),
            log: self.log.clone(),
            blocks: self.blocks,
        })?;
        let list = self.lists.then(|| harness::list_of_tasks(self.command));
        let list = list.flatten();
        let mut command = process::command(&now[0], run_dir, self.folder);
        let added = list.iter().flat_map(|list| &list.variables);
        command.envs(added.map(|(name, value)| (name, value)));
        command
            .args(&now[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(self.recorder.create_file(&self.log)?);
        let mut process = match Process::spawn(command) {
            Ok(process) => process,
            Err(error) => {
                let program = &now[0];
                return Ok(End::NotStarted(format!(
                    "could not start {program}: {error}"
                )));
            }
        };
        self.recorder
            .record(Event::EngineStarted { pid: process.id() })?;

        let keeps = self.keeps.map(|keep| Keeps {
            keep,
            command: self.command,
            path: program.or_else(|| models::program_path(&now[0])),
        });

        let (stdin, stdout) = process.take_pipes().expect("both were piped");
        let transport = acp::ByteStreams::new(stdin.compat_write(), stdout.compat());
        // The connection is dropped at the end of this statement, which closes the engine's stdin.
        let end = tokio::select! {
            result = self.connect(transport, live, asked, keeps, list, work) => match result {
                Ok(done) => End::Done(done),
                Err(error) => {
                    // The library says this only after everything before it was handled.
                    if acp::is_incoming_transport_closed(&error) {
                        live.closed();
                    }
                    End::Failed(report(self.recorder, &error))
                }
            },
            () = exited(&mut process) => End::Failed("the engine exited".into()),
            why = stop => End::Stopped(why),
            // The next event fails with the reason.
            () = self.recorder.broken() => End::Failed("the record can't be written".into()),
        };

        self.recorder.record(Event::EngineStopping)?;
        let id = process.id();
        let status = process
            .stop(EXIT_GRACE)
            .await
            .map_err(|source| Error::Unstoppable { id, source })?;
        let exit_code = status.code();
        self.recorder.record(Event::EngineExited { exit_code })?;

        Ok(match end {
            End::Failed(reason) if !status.success() => End::Failed(format!("{reason} ({status})")),
            end => end,
        })
    }

    async fn connect<T>(
        &self,
        transport: impl acp::ConnectTo<acp::Client> + 'static,
        live: &Live,
        asked: &(dyn Fn(Asked) -> acp::Result<()> + Sync),
        keeps: Option<Keeps<'_>>,
        list: Option<ListSwitch>,
        work: impl AsyncFnOnce(Connected<'_>) -> acp::Result<T>,
    ) -> acp::Result<T> {
        let recorder = self.recorder;
        let replaying = &AtomicBool::new(false);
        let settings = Settings::default();
        let told = settings.clone();

        acp::Client
            .v1()
            .name("flab")
            // Untyped, to record messages exactly and to accept kinds this ACP version lacks.
            .on_receive_request(
                async move |message: acp::UntypedMessage, responder, _connection| {
                    let (method, params) = message.into_parts();
                    let what = match method.as_str() {
                        "session/request_permission" => Wanted::Permission,
                        "elicitation/create" if self.forms => Wanted::Form,
                        _ => return responder.respond_with_error(acp::Error::method_not_found()),
                    };
                    asked(Asked {
                        what,
                        params,
                        responder,
                    })
                },
                acp::on_receive_request!(),
            )
            .on_receive_notification(
                async move |message: acp::UntypedMessage, _connection| {
                    let replay = replaying.load(Ordering::SeqCst);
                    if !replay {
                        live.hear(&message.method, &message.params);
                    }
                    let (method, mut params) = message.into_parts();
                    told.hear(&method, &params);
                    leave_out_pictures(&mut params);
                    let event = Event::EngineNotified {
                        method,
                        params,
                        replay,
                    };
                    recorder.record(event).map_err(internal)
                },
                acp::on_receive_notification!(),
            )
            .connect_with(transport, async |engine: ConnectionTo<acp::Agent>| {
                work(Connected {
                    engine,
                    recorder,
                    folder: self.folder,
                    live,
                    replaying,
                    settings,
                    forms: self.forms,
                    keeps,
                    list,
                })
                .await
            })
            .await
    }
}

/// The mode, the model and so on of the open session, with what each can be changed to: what the
/// engine said last. It says so in its answers, and by itself when it changes one, as when a plan is
/// approved. Both are heard in the order in which they come.
#[derive(Clone, Default)]
struct Settings(Arc<Mutex<Told>>);

#[derive(Default)]
struct Told {
    session: Option<String>,
    options: Option<Vec<SessionConfigOption>>,
    /// Flab's full access is on, and the mode that the engine had when it began: nothing if it has
    /// none. In any other mode of the engine it doesn't count.
    within: Option<Option<String>>,
}

impl Told {
    /// What the engine says now. If it left the mode in which it had full access, only the person
    /// gives that again.
    fn hear(&mut self, options: Vec<SessionConfigOption>) {
        let now = mode_of(Some(&options)).map(|mode| mode.mode);
        self.options = Some(options);
        self.within.take_if(|within| *within != now);
    }
}

impl Settings {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.0.lock().expect("no panic while locked")
    }

    /// The answer that opens this session.
    fn open(&self, session: String, options: Option<Vec<SessionConfigOption>>) {
        *self.told() = Told {
            session: Some(session),
            options,
            within: None,
        };
    }

    /// Those of subagents have settings of their own. What comes before the answer that opens the
    /// session doesn't count: while one is loaded, that is its history, and the answer says what it
    /// uses now.
    fn hear(&self, method: &str, params: &Value) {
        let mut told = self.told();
        if method == "session/update"
            && told.session.is_some()
            && params["sessionId"].as_str() == told.session.as_deref()
            && let Some(options) = options_in(&params["update"])
        {
            told.hear(options);
        }
    }
}

/// What a message is for the engine: the words, then the pictures.
fn content(text: &str, pictures: &[WithBytes]) -> Vec<ContentBlock> {
    // Claude takes no empty text.
    let words = (!text.is_empty() || pictures.is_empty()).then(|| ContentBlock::from(text));
    let pictures = pictures.iter().map(|picture| {
        let data = BASE64.encode(&picture.bytes);
        ContentBlock::Image(ImageContent::new(data, picture.about.mime.clone()))
    });
    words.into_iter().chain(pictures).collect()
}

/// An engine can repeat your message with its pictures, each time that it loads the session, and
/// those that a tool gave, in the call's content and again in its raw output. Flab has the first ones
/// and shows none of the others, so the record keeps what was said without their bytes, or it would
/// grow by all of them again with each start.
fn leave_out_pictures(params: &mut Value) {
    let Some(update) = params.get_mut("update") else {
        return;
    };
    match update["sessionUpdate"].as_str() {
        Some("user_message_chunk") if update["content"]["type"] == "image" => {
            update["content"]["data"] = "".into();
        }
        Some("tool_call" | "tool_call_update") => {
            for part in ["content", "rawOutput"] {
                if let Some(part) = update.get_mut(part) {
                    without_pictures(part);
                }
            }
        }
        _ => {}
    }
}

/// Empties what is a picture in Base64, or an address that has one in it.
fn without_pictures(value: &mut Value) {
    match value {
        Value::Array(all) => all.iter_mut().for_each(without_pictures),
        Value::Object(all) => {
            if all.get("type").is_some_and(|kind| kind == "image")
                && let Some(data @ Value::String(_)) = all.get_mut("data")
            {
                *data = "".into();
            }
            all.values_mut().for_each(without_pictures);
        }
        Value::String(text) if text.starts_with("data:image/") => text.clear(),
        _ => {}
    }
}

/// Sends a request. `hear` gets the answer before anything that the engine says after it.
async fn ask<Asks>(
    engine: &ConnectionTo<acp::Agent>,
    request: Asks,
    hear: impl FnOnce(&Asks::Response) + Send + 'static,
) -> acp::Result<Asks::Response>
where
    Asks: acp::JsonRpcRequest,
    Asks::Response: Send + 'static,
{
    let (pass, answer) = oneshot::channel();
    let request = engine.prepare_request(request);
    request.on_receiving_result(async move |result| {
        if let Ok(answer) = &result {
            hear(answer);
        }
        // Nobody waits for it any more if the conversation was stopped.
        let _ = pass.send(result);
        Ok(())
    })?;
    let gone = |_| internal("the engine ended before it answered");
    answer.await.map_err(gone)?
}

/// An engine that runs, without a session.
pub struct Connected<'a> {
    engine: ConnectionTo<acp::Agent>,
    recorder: &'a Recorder,
    folder: &'a Path,
    live: &'a Live,
    replaying: &'a AtomicBool,
    settings: Settings,
    forms: bool,
    keeps: Option<Keeps<'a>>,
    list: Option<ListSwitch>,
}

/// Where to keep which models the engine offers, and what tells it apart.
struct Keeps<'a> {
    keep: Keep<'a>,
    command: &'a [String],
    path: Option<PathBuf>,
}

/// Why there is no session.
pub enum NoSession {
    /// The engine said that it can't load the one that was asked for.
    Lost(String),
    Failed(acp::Error),
}

impl From<acp::Error> for NoSession {
    fn from(error: acp::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<NoSession> for acp::Error {
    fn from(why: NoSession) -> Self {
        match why {
            NoSession::Lost(reason) => internal(reason),
            NoSession::Failed(error) => error,
        }
    }
}

impl<'a> Connected<'a> {
    /// Agrees with the engine on what both can do, and opens a session: this one, or a new one.
    /// `had_mode` says that the conversation of a new one had a mode in an earlier session, and
    /// `fork` that a new one begins as a copy, which only Claude Code's adapter takes.
    /// `may_ask_nothing` is for a conversation of the person's own: the mode that asks nothing can be
    /// chosen in it, and the session doesn't begin in that one because of this.
    pub async fn open(
        self,
        session: Option<&str>,
        had_mode: bool,
        may_ask_nothing: bool,
        fork: Option<&Fork>,
        access: Option<&Access>,
    ) -> std::result::Result<Session<'a>, NoSession> {
        let engine = self.engine;
        let record = |event| self.recorder.record(event).map_err(internal);

        // For ACP's form of subagents, a client has to leave their sessions alone: no prompt, no
        // loading, no setting. It may only answer their requests. The runner keeps to that.
        let mut capabilities = ClientCapabilities::new()
            .subagents(SubagentCapabilities::new())
            .meta(harness::client_options());
        if self.forms {
            let forms = ElicitationFormCapabilities::new();
            capabilities = capabilities.elicitation(ElicitationCapabilities::new().form(forms));
        }
        // With this, an engine says when it shortens what it remembers.
        let compaction = ClientSessionCapabilities::new().compaction(CompactionCapabilities::new());
        capabilities = capabilities.session(compaction);
        let initialize =
            InitializeRequest::new(ProtocolVersion::V1).client_capabilities(capabilities);
        let about = engine.send_request(initialize).block_task().await?;
        let (harness, mut description) = harness::describe(&about);

        let servers = access.map(servers).unwrap_or_default();
        let is_new = session.is_none();
        let (id, options, meta) = if let Some(session) = session {
            if let Err(reason) = description.require(harness::CONTINUE_SESSION) {
                return Err(NoSession::Lost(reason.to_owned()));
            }
            record(Event::SessionLoading {
                session: session.to_owned(),
            })?;
            self.replaying.store(true, Ordering::SeqCst);
            let load = LoadSessionRequest::new(session.to_owned(), self.folder);
            let mut load = load.mcp_servers(servers);
            if may_ask_nothing {
                let may = (flab_claude::MAY_ASK_NOTHING.to_owned(), true.into());
                load = load.meta(Meta::from_iter([may]));
            }
            let (settings, id) = (self.settings.clone(), session.to_owned());
            let loaded = ask(&engine, load, move |loaded| {
                settings.open(id, loaded.config_options.clone());
            });
            let loaded = loaded.await;
            let loaded = loaded.map_err(|error| {
                if engine.is_incoming_closed() || acp::is_incoming_transport_closed(&error) {
                    NoSession::Failed(error)
                } else {
                    NoSession::Lost(report(self.recorder, &error))
                }
            })?;
            self.replaying.store(false, Ordering::SeqCst);
            (session.to_owned(), loaded.config_options, loaded.meta)
        } else {
            record(Event::SessionCreating)?;
            let mut new = NewSessionRequest::new(self.folder).mcp_servers(servers);
            let mut meta = Meta::new();
            if had_mode {
                meta.insert("flab/hadMode".to_owned(), true.into());
            }
            if may_ask_nothing {
                meta.insert(flab_claude::MAY_ASK_NOTHING.to_owned(), true.into());
            }
            if let Some(fork) = fork {
                let copy = json!({"from": fork.session, "at": fork.at});
                meta.insert(flab_claude::FORK.to_owned(), copy);
            }
            if !meta.is_empty() {
                new = new.meta(meta);
            }
            let settings = self.settings.clone();
            let created = ask(&engine, new, move |created| {
                let options = created.config_options.clone();
                settings.open(created.session_id.to_string(), options);
            });
            let created = created.await?;
            let id = created.session_id.to_string();
            (id, created.config_options, created.meta)
        };
        record(Event::SessionOpened {
            session: id.clone(),
        })?;
        harness::opened(harness, &mut description, meta.as_ref(), options.as_deref());
        let own_mode = meta
            .as_ref()
            .and_then(|meta| meta.get(flab_claude::OWN_MODE));
        let own_mode = own_mode.and_then(Value::as_str).map(str::to_owned);
        harness::listed(harness, &mut description, self.list.as_ref());
        record(Event::SessionDescribed {
            harness: Some(description.clone()),
        })?;
        self.live.open(&id);
        let keeps = self.keeps.as_ref();
        let keeps = keeps.map(|one| (one.keep, one.command));
        let later = keeps.filter(|(keep, _)| is_new && keep.mode_later);
        if let Some(keeps) = self.keeps {
            let info = about.agent_info.as_ref();
            let heard = models::Heard {
                command: keeps.command,
                spot: keeps.keep.spot,
                path: keeps.path,
                version: info.map(|info| format!("{} {}", info.name, info.version)),
                options: options.as_deref(),
                is_new,
                mode_later: keeps.keep.mode_later,
            };
            models::keep(keeps.keep.data, heard);
        }
        let unlisted = access.filter(|access| !access.is_listed());
        if let Some((access, (limit, read))) = unlisted.zip(harness.waits_for_tools()) {
            match tokio::time::timeout(limit, access.listed()).await {
                Ok(()) => tokio::time::sleep(read).await,
                Err(_) => record(Event::ToolsMissing {
                    waited_seconds: limit.as_secs(),
                })?,
            }
        }
        let has_free = harness.has_full_access()
            || modes_of(options.as_deref())
                .iter()
                .any(|mode| mode.asks.as_deref() == Some("never"));
        Ok(Session {
            id,
            engine,
            recorder: self.recorder,
            folder: self.folder,
            live: self.live,
            settings: self.settings,
            harness,
            description,
            can_ask: false,
            opened: Mutex::default(),
            keeps_mode: Mutex::new(later),
            own_mode,
            may_ask_nothing,
            gives_full_access: may_ask_nothing && !has_free,
            keeps,
            sets_effort: AtomicBool::new(!is_new),
        })
    }
}

impl Connected<'_> {
    /// Agrees with the engine, and has it delete these sessions. Says for each what came of it.
    pub async fn delete_sessions(self, sessions: &[Deletion]) -> acp::Result<()> {
        let initialize = InitializeRequest::new(ProtocolVersion::V1);
        let about = self.engine.send_request(initialize).block_task().await?;
        let (_, description) = harness::describe(&about);
        delete_sessions(&self.engine, &description, self.recorder, sessions).await
    }
}

/// A session that the engine is to delete.
pub struct Deletion {
    pub session: String,
    /// It was asked before, and nothing is known of what came of it.
    pub asked_before: bool,
}

/// Only with an engine that says that it can. It deletes those of the agents below them too.
async fn delete_sessions(
    engine: &ConnectionTo<acp::Agent>,
    description: &Description,
    recorder: &Recorder,
    sessions: &[Deletion],
) -> acp::Result<()> {
    let can = description.require(harness::DELETE_SESSION);
    for Deletion {
        session,
        asked_before,
    } in sessions
    {
        let done = if let Err(why) = can {
            Err(why.to_owned())
        } else {
            let asking = session.clone();
            let asking = Event::SessionDeleting { session: asking };
            recorder.record(asking).map_err(internal)?;
            let delete = DeleteSessionRequest::new(session.clone());
            let done = engine.send_request(delete).block_task().await;
            done.map(drop).map_err(|error| report(recorder, &error))
        };
        let session = session.clone();
        let event = match done {
            Ok(()) => Event::SessionDeleted { session },
            // It may say no because it deleted it the first time.
            Err(_) if *asked_before => Event::SessionUnknown { session },
            Err(reason) => Event::SessionKept { session, reason },
        };
        recorder.record(event).map_err(internal)?;
    }
    Ok(())
}

/// An open session. It can have many turns.
pub struct Session<'a> {
    /// The engine's name for it.
    pub id: String,
    engine: ConnectionTo<acp::Agent>,
    recorder: &'a Recorder,
    folder: &'a Path,
    live: &'a Live,
    settings: Settings,
    harness: &'static dyn Harness,
    description: Description,
    /// The engine can say who works.
    can_ask: bool,
    /// Sessions of subagents that this client opened, to ask about them.
    opened: Mutex<HashSet<String>>,
    /// Where the mode in which it began is still to be kept, for this command.
    keeps_mode: Mutex<Option<(Keep<'a>, &'a [String])>>,
    /// The mode that the person's own settings of the engine name, if it says so.
    own_mode: Option<String>,
    /// It was opened for a conversation in which the person may choose the mode that asks nothing.
    may_ask_nothing: bool,
    /// The same, for an engine without such a mode. Flab has one for it, and answers what it asks.
    gives_full_access: bool,
    /// Where to keep which levels of effort its models have.
    keeps: Option<(Keep<'a>, &'a [String])>,
    /// Somebody chose a level, now or in an earlier process, so the one that it uses isn't its own.
    sets_effort: AtomicBool,
}

/// The answer to a prompt.
///
/// OpenCode adds the tokens of the turn. That was never a stable part of ACP, and the library
/// dropped it for a new kind of update that OpenCode doesn't send yet. So Flab reads it itself.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PromptAnswer {
    stop_reason: StopReason,
    #[serde(default)]
    usage: Value,
    #[serde(rename = "_meta", default)]
    meta: Value,
}

/// How a turn ended, as the engine says.
pub struct TurnEnd {
    pub reason: StopReason,
    pub tokens: Option<Tokens>,
    /// The engine says that nothing of it works any more, so there is nothing to wait for.
    pub settled: bool,
}

impl TurnEnd {
    /// In ACP's words.
    pub fn reason(&self) -> String {
        let reason = serde_json::to_value(self.reason).ok();
        let reason = reason.as_ref().and_then(Value::as_str);
        reason.unwrap_or("unknown").to_owned()
    }
}

impl Session<'_> {
    /// What the engine said last about them, also by itself.
    fn options(&self) -> Option<Vec<SessionConfigOption>> {
        self.settings.told().options.clone()
    }

    /// What the description denies isn't asked of the engine, and is refused with its reason.
    fn refuse_denied(&self, operation: &str) -> acp::Result<()> {
        let said = self.description.operations.get(operation);
        match said.is_some_and(|said| said.state == Can::Cannot) {
            true => self.description.require(operation).map_err(internal),
            false => Ok(()),
        }
    }

    pub async fn set_mode(&self, wanted: &str) -> acp::Result<()> {
        let wanted = &*self.really(wanted);
        if self.gives_full_access && wanted == models::FULL_ACCESS {
            return self.begin_full_access().await;
        }
        // Also if the engine then refuses the other one: somebody doesn't want it any more.
        self.end_full_access();
        if self.is_in(wanted) && wanted == models::AS_IT_IS {
            return Ok(());
        }
        self.refuse_denied(harness::CHOOSE_MODE)?;
        let modes = available(self.options().as_deref(), "mode");
        if !modes.iter().any(|mode| mode == wanted) {
            if wanted == models::FULL_ACCESS {
                let why =
                    "there is full access only in a conversation that you began on Flab's page";
                return Err(internal(why));
            }
            if let Some(why) = self.harness.why_not_in(wanted) {
                return Err(internal(why));
            }
            let modes = match modes.as_slice() {
                [] => "it has none".to_owned(),
                modes => format!("it has {}", modes.join(", ")),
            };
            return Err(internal(format!(
                "this engine has no mode `{wanted}`: {modes}"
            )));
        }
        self.record(Event::ModeSetting {
            mode: wanted.to_owned(),
        })?;
        self.set("mode", wanted).await
    }

    /// What a word of Flab for a mode means in this session. It stands for the engine's own full
    /// access, if that has it after all, and for the mode that the engine is in.
    fn really(&self, wanted: &str) -> String {
        let free = || {
            self.mode_that_asks("never")
                .filter(|_| self.may_ask_nothing)
        };
        let real = match wanted {
            models::FULL_ACCESS if !self.gives_full_access => free(),
            models::AS_IT_IS => self.engine_mode().map(|now| now.mode),
            _ => None,
        };
        real.unwrap_or_else(|| wanted.to_owned())
    }

    /// Flab's full access lies over a mode of the engine. In one that only plans, nothing is allowed
    /// by itself, so it leaves that.
    async fn begin_full_access(&self) -> acp::Result<()> {
        if !self.can_allow_at_once() {
            let modes = self.engine_modes().into_iter();
            let mut other = modes.filter(|one| !models::is_one_step(&one.mode));
            let other = other.next().ok_or_else(|| {
                internal("this engine only plans, and Flab gives full access only for work")
            })?;
            self.refuse_denied(harness::CHOOSE_MODE)?;
            self.record(Event::ModeSetting {
                mode: other.mode.clone(),
            })?;
            self.set("mode", &other.mode).await?;
        }
        self.allow_at_once();
        Ok(())
    }

    /// Whether Flab's full access can begin without a change of the engine's mode.
    pub fn can_allow_at_once(&self) -> bool {
        let now = self.engine_mode();
        self.gives_full_access && !now.is_some_and(|now| models::is_one_step(&now.mode))
    }

    /// Begins it, in the mode in which the engine is. See [`Session::can_allow_at_once`].
    pub fn allow_at_once(&self) {
        let mut told = self.settings.told();
        let now = mode_of(told.options.as_deref());
        told.within = Some(now.map(|now| now.mode));
    }

    /// From now on the person decides again what the engine asks.
    pub fn end_full_access(&self) {
        self.settings.told().within = None;
    }

    /// Whether Flab says yes now to what the engine asks before it runs something.
    pub fn allows_itself(&self) -> bool {
        self.gives_full_access && self.settings.told().within.is_some()
    }

    /// The mode of the engine over which Flab's full access lies.
    pub fn within(&self) -> Option<String> {
        self.settings.told().within.clone().flatten()
    }

    /// A mode that says of itself that it asks only about more than this.
    pub fn mode_that_asks(&self, about: &str) -> Option<String> {
        let options = self.options();
        let choices = choices_of(select(options.as_deref(), "mode")?);
        let asks = |choice: &&SessionConfigSelectOption| {
            let meta = choice.meta.as_ref();
            meta.and_then(|meta| meta.get("flab/asks"))
                .and_then(Value::as_str)
                == Some(about)
        };
        choices
            .into_iter()
            .find(asks)
            .map(|choice| choice.value.to_string())
    }

    /// Whether the mode that it is in now does more by itself than writing files. An engine says so.
    fn works_alone(&self) -> bool {
        self.mode()
            .is_some_and(|mode| mode.asks.as_deref() == Some("never"))
            || current_choice(self.options().as_deref(), "mode")
                .and_then(|choice| choice.meta.as_ref())
                .is_some_and(|meta| meta.get("flab/alone") == Some(&Value::Bool(true)))
    }

    /// The mode that the session is in: the one the engine says it uses, or Flab's over it.
    pub fn mode(&self) -> Option<Mode> {
        if self.allows_itself() {
            return Some(models::full_access());
        }
        let own = || self.gives_full_access.then(models::as_it_is);
        self.engine_mode().or_else(own)
    }

    fn engine_mode(&self) -> Option<Mode> {
        mode_of(self.options().as_deref())
    }

    /// All that it can be changed to.
    pub fn modes(&self) -> Vec<Mode> {
        let modes = self.engine_modes();
        match self.gives_full_access {
            true => models::with_full_access(modes),
            false => modes,
        }
    }

    fn engine_modes(&self) -> Vec<Mode> {
        modes_of(self.options().as_deref())
    }

    pub async fn set_model(&self, wanted: &str) -> acp::Result<()> {
        self.refuse_denied(harness::CHOOSE_MODEL)?;
        self.record(Event::ModelSetting {
            model: wanted.to_owned(),
        })?;
        self.set("model", wanted).await?;
        self.keep_efforts();
        Ok(())
    }

    /// Only a level that the engine names for the model that it uses now. Claude Code answers
    /// another one with success, and changes nothing. A model without levels has nothing to set.
    pub async fn set_effort(&self, wanted: &str) -> acp::Result<()> {
        let levels = self.efforts();
        if !levels.iter().any(|one| one.value == wanted) {
            let levels: Vec<_> = levels.into_iter().map(|one| one.value).collect();
            return Err(internal(format!(
                "it has {} with this model",
                levels.join(", ")
            )));
        }
        self.record(Event::EffortSetting {
            effort: wanted.to_owned(),
        })?;
        self.sets_effort.store(true, Ordering::Relaxed);
        self.set("effort", wanted).await
    }

    /// The level the engine says it uses. Nothing if its model has none.
    pub fn effort(&self) -> Option<String> {
        current(self.options().as_deref(), "effort").filter(|one| models::fits(one))
    }

    /// The levels of the model that it uses now.
    fn efforts(&self) -> Vec<models::Effort> {
        models::efforts_of(self.options().as_deref())
    }

    /// Keeps the levels of the model that it uses now, because some engines only say those.
    fn keep_efforts(&self) {
        let Some(((keep, command), model)) = self.keeps.zip(self.model()) else {
            return;
        };
        let is_own = !self.sets_effort.load(Ordering::Relaxed);
        let usual = self.effort().filter(|_| is_own);
        models::keep_efforts(keep.data, command, &model, self.efforts(), usual);
    }

    /// Sets the mode and the model that a stage names. Both are in force then, or this says why
    /// not.
    ///
    /// The mode goes first, because it can come with a model of its own. An engine can also have a
    /// mode only with some models. So one that it refuses is tried again with the model, and one
    /// that is gone by then is set again, which says the reason.
    async fn set_up(&self, mode: Option<&str>, model: Option<&str>) -> acp::Result<()> {
        if let Some(mode) = mode {
            let set = self.set_mode(mode).await;
            if model.is_none() || self.is_closed() {
                return set;
            }
        }
        if let Some(model) = model {
            self.set_model(model).await?;
        }
        if let Some(mode) = mode
            && !self.is_in(mode)
        {
            self.set_mode(mode).await?;
            if model.is_some() && self.model().as_deref() != model {
                let model = model.unwrap_or_default();
                let why = format!("this engine has no mode `{mode}` with the model `{model}`");
                return Err(internal(why));
            }
        }
        Ok(())
    }

    /// Whether the engine says that it is in this mode.
    pub fn is_in(&self, mode: &str) -> bool {
        let mode = self.really(mode);
        self.mode().is_some_and(|now| now.mode == mode)
    }

    /// The model the engine says it uses.
    pub fn model(&self) -> Option<String> {
        current(self.options().as_deref(), "model")
    }

    async fn set(&self, name: &str, wanted: &str) -> acp::Result<()> {
        let set = SetSessionConfigOptionRequest::new(self.id.clone(), name.to_owned(), wanted);
        let settings = self.settings.clone();
        let set = ask(&self.engine, set, move |set| {
            settings.told().hear(set.config_options.clone());
        });
        let got = current(Some(&set.await?.config_options), name);
        if got.as_deref() == Some(wanted) {
            return Ok(());
        }
        Err(internal(format!("asked for {name} {wanted}, got {got:?}")))
    }

    /// Keeps the mode in which it is now as the one of the engine's settings, once. For a new session
    /// that has its model, and in which nobody chose a mode.
    pub fn keep_mode(&self) {
        let later = self
            .keeps_mode
            .lock()
            .expect("no panic while locked")
            .take();
        if let Some((keep, command)) = later {
            let now = models::Begins {
                mode: self.engine_mode(),
                modes: self.engine_modes(),
                for_person: self.may_ask_nothing.then(|| {
                    Box::new(models::ForPerson {
                        mode: self.usual_mode(),
                        modes: self.modes(),
                    })
                }),
            };
            models::keep_mode(keep.data, command, keep.spot, now);
        }
    }

    /// The mode for a conversation that the person begins, if they chose none so far: the one that
    /// their own settings of the engine name, or else the one that asks nothing, or else the one in
    /// which the engine begins. If their settings have it begin with a plan, that is what they want. See `docs/decisions/0057-the-field-is-flabs.md`.
    pub fn usual_mode(&self) -> Option<Mode> {
        if self.gives_full_access && !self.allows_itself() && !self.can_allow_at_once() {
            return self.mode();
        }
        let mut modes = self.modes();
        let own = modes
            .iter()
            .position(|one| Some(&one.mode) == self.own_mode.as_ref());
        let free = || {
            modes
                .iter()
                .position(|one| one.asks.as_deref() == Some("never"))
        };
        match own.or_else(free) {
            Some(at) => Some(modes.swap_remove(at)),
            None => self.mode(),
        }
    }

    /// Whether this is the mode of this engine that asks nothing, also while it doesn't offer it.
    pub fn is_full_access(&self, mode: &str) -> bool {
        let known = self.harness.before_it_is_heard().mode;
        mode == models::FULL_ACCESS
            || known.is_some_and(|one| one.mode == mode)
            || self.mode_that_asks("never").as_deref() == Some(mode)
    }

    /// Finds out whether the engine can say who works. Only before the first prompt: nothing works
    /// yet, so an engine that says something else can't be asked.
    pub async fn learn_to_ask(&mut self) {
        self.can_ask = self.description.require(harness::SAY_IF_WORKING).is_ok()
            && works(&self.engine, self.harness, &self.id).await == Some(false);
    }

    /// Whether the engine can say who works.
    pub fn can_ask(&self) -> bool {
        self.can_ask
    }

    /// Whether the main agent works now. Nothing if the engine can't say it.
    pub async fn works(&self) -> Option<bool> {
        if !self.can_ask {
            return None;
        }
        works(&self.engine, self.harness, &self.id).await
    }

    /// Has the engine delete this session, if it offers that. Whether it did.
    pub async fn delete(&self) -> bool {
        if self.description.require(harness::DELETE_SESSION).is_err() {
            return false;
        }
        let delete = DeleteSessionRequest::new(self.id.clone());
        self.engine.send_request(delete).block_task().await.is_ok()
    }

    /// Has the engine delete sessions that this conversation made, this one or earlier ones.
    pub async fn delete_sessions(&self, sessions: &[Deletion]) -> acp::Result<()> {
        delete_sessions(&self.engine, &self.description, self.recorder, sessions).await
    }

    /// The engine can load this session again after it ended.
    pub fn can_come_back(&self) -> bool {
        self.description.require(harness::CONTINUE_SESSION).is_ok()
    }

    /// The engine closed its side, so nothing that is sent now arrives.
    pub fn is_closed(&self) -> bool {
        self.engine.is_incoming_closed()
    }

    /// Asks the engine to end the turn. It answers the prompt then, and other agents work on.
    pub fn cancel(&self) -> acp::Result<()> {
        self.engine
            .send_notification(CancelNotification::new(self.id.clone()))
    }

    /// The limit that a prompt ran into, if the error says in its fields that it did.
    pub(crate) fn limit_in(&self, error: &acp::Error) -> Option<harness::Limit> {
        self.harness.limit_in(error)
    }

    /// Why it can't be sent pictures, if it didn't say that it takes them.
    pub fn takes_pictures(&self) -> std::result::Result<(), &str> {
        self.description.require(harness::TAKE_PICTURES)
    }

    /// Adds a message to the turn that is going on, and waits only until the engine has it. What the
    /// engine says of it later names `message`.
    pub async fn steer(
        &self,
        message: &str,
        text: &str,
        typed: bool,
        pictures: &[WithBytes],
    ) -> Steered {
        let Some(method) = self.harness.steering() else {
            return Steered::NotTaken;
        };
        let prompt = PromptRequest::new(self.id.clone(), content(text, pictures));
        let Ok(mut prompt) = serde_json::to_value(prompt) else {
            return Steered::NotTaken;
        };
        prompt["_meta"] = json!({"flab/message": message});
        if typed {
            prompt["_meta"]["flab/typed"] = true.into();
        }
        match request(&self.engine, method, prompt).await {
            Ok(answer) if answer["outcome"] == "injected" => Steered::Taken,
            Ok(answer) if answer["outcome"] == "promptRequired" => Steered::NotTaken,
            // It looked at what it got and refused, so it kept nothing.
            Err(error) if matches!(i32::from(error.code), -32602 | -32601) => Steered::NotTaken,
            _ => Steered::Unsure,
        }
    }

    /// Asks the engine to stop this one agent, now, and returns its answer to come. That it
    /// answered doesn't say that the agent has stopped.
    pub fn stop_agent(
        &self,
        agent: &str,
    ) -> impl Future<Output = std::result::Result<(), String>> + '_ {
        let sent = self.harness.stopping_agent(&self.id, agent);
        let sent = sent.ok_or_else(acp::Error::method_not_found);
        let sent = sent.and_then(|(method, params)| {
            let message = acp::UntypedMessage::new(method, params)?;
            Ok(self.engine.send_request(message))
        });
        // Closing it can close its session, so the next question about it opens that again.
        let mut opened = self.opened.lock().expect("no panic while locked");
        opened.remove(agent);
        let recorder = self.recorder;
        async move {
            let answer = match sent {
                Ok(sent) => sent.block_task().await,
                Err(error) => Err(error),
            };
            answer.map(drop).map_err(|error| report(recorder, &error))
        }
    }

    /// Sends a prompt and waits for the end of the turn. Other agents may work on after it. `typed`
    /// is said to the engine, which must not take other words for a command.
    pub async fn prompt(
        &self,
        text: &str,
        typed: bool,
        pictures: &[WithBytes],
    ) -> acp::Result<TurnEnd> {
        let prompt = PromptRequest::new(self.id.clone(), content(text, pictures));
        let mut prompt = serde_json::to_value(prompt).map_err(internal)?;
        if typed {
            prompt["_meta"] = json!({"flab/typed": true});
        }
        // Untyped, because the library's own answer has no tokens.
        let prompt = acp::UntypedMessage::new("session/prompt", prompt)?;
        let answer = self.engine.send_request(prompt).block_task().await?;
        let answer: PromptAnswer = serde_json::from_value(answer).map_err(internal)?;
        Ok(TurnEnd {
            reason: answer.stop_reason,
            tokens: agents::tokens(&answer.usage),
            settled: answer.meta["flab/settled"] == true,
        })
    }

    /// Waits until no agent works any more, the main one included.
    pub async fn settle(&self) -> Settled {
        let main = self.id.as_str();
        let ask = |session: String| async move {
            if !self.can_ask {
                return None;
            }
            let is_new = |opened: &mut HashSet<_>| opened.insert(session.clone());
            if session != main
                && is_new(&mut self.opened.lock().expect("no panic while locked"))
                && let Some((method, params)) = self.harness.open_to_ask(&session, self.folder)
            {
                request(&self.engine, method, params).await.ok()?;
            }
            works(&self.engine, self.harness, &session).await
        };
        self.live.settle(main, ask).await
    }

    fn record(&self, event: Event) -> acp::Result<()> {
        self.recorder.record(event).map_err(internal)
    }
}

/// What became of a message that was to be added to a turn, as far as the engine's answer says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Steered {
    Taken,
    /// The engine certainly doesn't have it.
    NotTaken,
    /// It may have it, so it must not be sent again.
    Unsure,
}

/// The one turn of an attempt at a stage.
pub struct Turn<'a> {
    pub stage: &'a Stage,
    pub recorder: &'a Recorder,
    pub worktree: &'a Path,
    /// Where the engine's stderr goes, relative to the run folder.
    pub log: PathBuf,
    /// The session to continue. Without it, a new one starts.
    pub session: Option<&'a str>,
    pub prompt: &'a str,
    /// What the engine gets of Flab.
    pub access: Option<&'a Access>,
}

impl Turn<'_> {
    /// Starts the engine, sends the prompt and waits for the end of the turn, and of all agents that
    /// were started in it. Whatever happens, the engine itself is not running afterwards.
    pub async fn run(&self, cancel: &CancellationToken) -> Result<End<StopReason>> {
        let engine = Engine {
            recorder: self.recorder,
            command: &self.stage.engine,
            folder: self.worktree,
            log: self.log.clone(),
            forms: false,
            blocks: false,
            // Only for a run that Flab started, whose folder is in its data folder.
            keeps: self
                .access
                .and_then(|_| models::data_of(self.recorder.run_dir()))
                .map(|data| Keep {
                    data,
                    spot: None,
                    mode_later: false,
                }),
            // A stage of a run gets the engine as it is.
            lists: false,
        };
        let live = Live::default();
        let refused = Mutex::new(None);
        let asked = |asked| {
            let title = answer(&self.stage.permissions, self.worktree, asked, self.recorder)?;
            if title.is_some() {
                *refused.lock().expect("no panic while locked") = title;
            }
            Ok(())
        };
        let stop = async {
            let limit = Duration::from_secs(self.stage.timeout_seconds);
            tokio::select! {
                () = tokio::time::sleep(limit) => Stopped::Timeout,
                () = cancel.cancelled() => Stopped::Cancelled,
            }
        };
        let work = async |engine: Connected<'_>| self.work(engine, &live, &refused).await;
        let end = engine.hold(&live, &asked, stop, work).await?;
        if !matches!(end, End::NotStarted(_)) {
            self.recorder.record(Event::Usage(usage(&live)))?;
        }
        Ok(end)
    }

    /// `refused` is the title of the last request that was refused.
    async fn work(
        &self,
        engine: Connected<'_>,
        live: &Live,
        refused: &Mutex<Option<String>>,
    ) -> acp::Result<StopReason> {
        let record = |event| self.recorder.record(event).map_err(internal);
        let mut session = engine
            .open(self.session, false, false, None, self.access)
            .await?;
        // Nobody is there to say yes, so an engine that names a mode in which it writes files
        // without asking gets that. If the person has set up one that asks even less, it stays.
        let model = self.stage.model.as_deref();
        let usual = || session.mode_that_asks("files");
        let keeps = self.stage.mode.is_none() && self.stage.own_mode && session.works_alone();
        if keeps {
            let own = session.mode().map(|own| own.mode);
            session.set_up(None, model).await?;
            // An engine can have a mode only with some models, and leaves it for another one.
            if !own.is_some_and(|own| session.is_in(&own))
                && let Some(usual) = usual()
            {
                session.set_up(Some(&usual), model).await?;
            }
        } else {
            let mode = self.stage.mode.clone().or_else(usual);
            session.set_up(mode.as_deref(), model).await?;
        }
        record(Event::ModeSet {
            within: None,
            mode: session.mode(),
            modes: Vec::new(),
            chosen: None,
        })?;
        record(Event::ModelSet {
            model: session.model(),
            effort: session.effort(),
        })?;

        session.learn_to_ask().await;
        let mut prompt = self.prompt.to_owned();
        let mut went_on = 0;
        let (end, had_agents) = loop {
            record(Event::PromptSending {
                text: prompt.clone(),
            })?;
            let end = session.prompt(&prompt, false, &[]).await?;
            record(Event::TurnEnded {
                stop_reason: end.reason(),
                error: None,
                turn: None,
            })?;
            let had_agents = live.end(end.tokens.clone());
            let refused = refused.lock().expect("no panic while locked").take();
            // OpenCode ends its turn after a no, and Claude Code goes on by itself.
            match refused {
                Some(title) if end.reason == StopReason::Cancelled && went_on < GOES_ON => {
                    went_on += 1;
                    record(Event::Usage(usage(live)))?;
                    prompt = without(&title);
                }
                _ => break (end, had_agents),
            }
        };
        if had_agents && end.reason == StopReason::EndTurn {
            let unasked = !session.can_ask;
            record(Event::AgentsWaiting { unasked })?;
            let by = if end.settled {
                Settled::Engine
            } else {
                session.settle().await
            };
            record(Event::AgentsSettled { by })?;
        }
        Ok(end.reason)
    }
}

/// How often a turn goes on after an engine ended it because something was refused. An agent that
/// only tries the same again has to come to an end.
const GOES_ON: u32 = 5;

/// What the engine hears then.
fn without(title: &str) -> String {
    format!(
        "This was refused, because nobody is here to allow it: {title}\n\nGo on with the task \
         without it. If that isn't possible, say what is missing."
    )
}

/// Asks the engine whether a session works now. Nothing if it can't say.
async fn works(
    engine: &ConnectionTo<acp::Agent>,
    harness: &dyn Harness,
    session: &str,
) -> Option<bool> {
    let (method, params) = harness.question(session)?;
    harness.answer(request(engine, method, params).await)
}

async fn request(
    engine: &ConnectionTo<acp::Agent>,
    method: &str,
    params: Value,
) -> acp::Result<Value> {
    let message = acp::UntypedMessage::new(method, params)?;
    engine.send_request(message).block_task().await
}

/// Flab's operations, for `session/new` and `session/load`. An engine doesn't remember them.
///
/// The key goes to the engine over its stdin, and from there to the server in a variable.
/// Arguments wouldn't do, because every user of the computer can see them. The record says
/// nothing about it.
fn servers(access: &Access) -> Vec<McpServer> {
    let Access {
        server, key, note, ..
    } = access;
    let env = server
        .env
        .iter()
        .map(|(name, value)| (name.as_str(), value));
    let note = note.to_string_lossy().into_owned();
    let env = env.map(|(name, value)| (name, value.as_str()));
    let env = env.chain([(access::KEY, key.as_str()), (access::NOTE, note.as_str())]);
    let env = env.map(|(name, value)| EnvVariable::new(name, value));
    let stdio = McpServerStdio::new("flab", &server.command[0])
        .args(server.command[1..].to_vec())
        .env(env.collect());
    vec![McpServer::Stdio(stdio)]
}

async fn exited(process: &mut Process) {
    let _ = process.wait().await;
    tokio::time::sleep(DRAIN).await;
}

/// The answer in a run, where nobody is there to ask. `folder` is where the engine works. Returns
/// the title of the request if it is refused.
fn answer(
    permissions: &Permissions,
    folder: &Path,
    asked: Asked,
    recorder: &Recorder,
) -> acp::Result<Option<String>> {
    let Ok(request) = serde_json::from_value::<RequestPermissionRequest>(asked.params) else {
        let error = acp::Error::invalid_params();
        asked.responder.respond_with_error(error)?;
        return Ok(None);
    };
    let known = serde_json::to_value(&request).map_err(internal)?;
    let allowed = match permissions {
        Permissions::Allow => true,
        Permissions::Reject => false,
        Permissions::Commands(commands) => runs_one_of(&known["toolCall"], commands, folder),
    };
    let title = known["toolCall"]["title"].as_str().unwrap_or("a tool call");
    let title = title.chars().take(500).collect();
    let event = Event::PermissionAsked { request: known };
    recorder.record(event).map_err(internal)?;

    let wanted = match allowed {
        true => PermissionOptionKind::AllowOnce,
        false => PermissionOptionKind::RejectOnce,
    };
    let option = request.options.iter().find(|option| option.kind == wanted);
    let option = option.map(|option| option.option_id.to_string());
    let event = Event::PermissionAnswering {
        option: option.clone(),
        request: None,
        answer: None,
    };
    recorder.record(event).map_err(internal)?;
    asked.responder.respond(chosen(option.as_deref()))?;
    Ok((!allowed).then_some(title))
}

/// Whether this tool call is a shell that runs one of `commands`, as written there, in `folder`.
///
/// The whole command has to be equal, so nothing can come before or after it, and no other program
/// passes for the one that it names. Whatever else the shell is given could change what happens: a
/// field that isn't known here makes it another request.
fn runs_one_of(call: &Value, commands: &[String], folder: &Path) -> bool {
    let is_folder = |path: &str| {
        let found = std::fs::canonicalize(folder.join(path)).ok();
        found.is_some() && found == std::fs::canonicalize(folder).ok()
    };
    let Some(input) = call["rawInput"].as_object() else {
        return false;
    };
    let command = input.get("command").and_then(Value::as_str);
    call["kind"] == "execute"
        && command.is_some_and(|command| commands.iter().any(|one| one == command))
        && input.iter().all(|(name, value)| match name.as_str() {
            "command" => true,
            // What the model says about it, and how long it may take.
            "description" => value.is_string(),
            "timeout" => value.is_number(),
            // Claude Code's adapter says where its shell is; OpenCode's model can choose it.
            "cwd" | "workdir" => value.as_str().is_some_and(is_folder),
            "run_in_background" | "dangerouslyDisableSandbox" => value == &Value::Bool(false),
            _ => false,
        })
}

/// The answer to a request for permission. Without an option, it is cancelled.
pub fn chosen(option: Option<&str>) -> Value {
    json!({"outcome": match option {
        Some(id) => json!({"outcome": "selected", "optionId": id}),
        None => json!({"outcome": "cancelled"}),
    }})
}

/// One of the engine's settings where one value is chosen from a list.
fn select<'a>(
    options: Option<&'a [SessionConfigOption]>,
    name: &str,
) -> Option<&'a SessionConfigSelect> {
    let option = options?.iter().find(|option| &*option.id.0 == name)?;
    match &option.kind {
        SessionConfigKind::Select(select) => Some(select),
        _ => None,
    }
}

fn current(options: Option<&[SessionConfigOption]>, name: &str) -> Option<String> {
    Some(select(options, name)?.current_value.to_string())
}

/// All that one of its settings can be changed to.
fn choices_of(select: &SessionConfigSelect) -> Vec<&SessionConfigSelectOption> {
    match &select.options {
        SessionConfigSelectOptions::Ungrouped(options) => options.iter().collect(),
        SessionConfigSelectOptions::Grouped(groups) => {
            groups.iter().flat_map(|group| &group.options).collect()
        }
        _ => Vec::new(),
    }
}

/// The one of the choices that is in use now.
fn current_choice<'a>(
    options: Option<&'a [SessionConfigOption]>,
    name: &str,
) -> Option<&'a SessionConfigSelectOption> {
    let select = select(options, name)?;
    let mut choices = choices_of(select).into_iter();
    choices.find(|choice| choice.value == select.current_value)
}

pub(crate) fn mode_of(options: Option<&[SessionConfigOption]>) -> Option<Mode> {
    let select = select(options, "mode")?;
    Some(match current_choice(options, "mode") {
        Some(choice) => mode_from(choice),
        None => Mode {
            mode: named(&select.current_value.0),
            name: None,
            description: None,
            asks: None,
            paid: false,
        },
    })
}

pub(crate) fn modes_of(options: Option<&[SessionConfigOption]>) -> Vec<Mode> {
    let choices = select(options, "mode").map(choices_of).unwrap_or_default();
    let modes = choices.into_iter().take(MOST_MODES).map(mode_from);
    modes.collect()
}

fn mode_from(choice: &SessionConfigSelectOption) -> Mode {
    let meta = |key| choice.meta.as_ref().and_then(|meta| meta.get(key));
    Mode {
        mode: named(&choice.value.0),
        name: models::shown(&choice.name, 100),
        description: choice
            .description
            .as_deref()
            .and_then(|said| models::shown(said, 200)),
        asks: meta("flab/asks").and_then(Value::as_str).map(short),
        paid: meta("flab/paidByUse").and_then(Value::as_bool) == Some(true),
    }
}

/// An engine can take the name of a mode from a file of a repository, and one like Flab's own must not
/// count as that. Nobody can choose it then.
fn named(mode: &str) -> String {
    let before = if mode.starts_with(models::FLABS) {
        "its "
    } else {
        ""
    };
    short(&format!("{before}{mode}"))
}

fn short(text: &str) -> String {
    text.chars().take(100).collect()
}

/// More than a person chooses from.
const MOST_MODES: usize = 50;

/// All settings in an update of the engine.
fn options_in(update: &Value) -> Option<Vec<SessionConfigOption>> {
    if update["sessionUpdate"] != "config_option_update" {
        return None;
    }
    Vec::deserialize(&update["configOptions"]).ok()
}

/// What an update of the engine says about its session.
pub struct Now {
    pub mode: Option<Mode>,
    pub modes: Vec<Mode>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// The mode and the model in an update of the engine's settings.
pub fn settings_in(update: &Value) -> Option<Now> {
    let options = options_in(update)?;
    let options = Some(options.as_slice());
    Some(Now {
        mode: mode_of(options),
        modes: modes_of(options),
        model: current(options, "model"),
        effort: current(options, "effort").filter(|one| models::fits(one)),
    })
}

fn available(options: Option<&[SessionConfigOption]>, name: &str) -> Vec<String> {
    let values = |options: &[SessionConfigSelectOption]| -> Vec<String> {
        let values = options.iter().map(|option| option.value.to_string());
        values.collect()
    };
    match select(options, name).map(|select| &select.options) {
        Some(SessionConfigSelectOptions::Ungrouped(options)) => values(options),
        Some(SessionConfigSelectOptions::Grouped(groups)) => {
            let groups = groups.iter().map(|group| values(&group.options));
            groups.flatten().collect()
        }
        _ => Vec::new(),
    }
}

/// What the latest turn used, and what the session cost so far.
///
/// Engines report a cost of zero when they don't know the price, so zero counts only if no
/// tokens were used either.
pub fn usage(live: &Live) -> Usage {
    let (tokens, update) = live.usage();
    let used_nothing = tokens.as_ref().is_some_and(|tokens| tokens.total == 0);
    let session_cost = update
        .and_then(|update| update.cost)
        .filter(|cost| cost.amount > 0.0 || used_nothing)
        .map(|cost| Cost {
            amount: cost.amount,
            currency: cost.currency,
        });
    Usage {
        tokens,
        session_cost,
    }
}

pub fn internal(error: impl ToString) -> acp::Error {
    acp::Error::new(acp::ErrorCode::INTERNAL_ERROR, error.to_string())
}

/// Writes down what the words of an engine's error leave out, and returns those words.
pub fn report(recorder: &Recorder, error: &acp::Error) -> String {
    if let Some(event) = unsaid(error) {
        // A record that can't be written ends the engine anyway, with the reason.
        let _ = recorder.record(event);
    }
    describe(error)
}

/// The data of an error says more than a person should have to read, unless it is a plain sentence.
fn unsaid(error: &acp::Error) -> Option<Event> {
    match &error.data {
        None | Some(Value::Null | Value::String(_)) => None,
        Some(data) => Some(Event::EngineError {
            message: error.message.clone(),
            data: data.clone(),
        }),
    }
}

/// An engine's error as a person can read it: its sentence, what of the data is a sentence too,
/// and how long to wait.
fn describe(error: &acp::Error) -> String {
    if acp::is_incoming_transport_closed(error) {
        return "the engine closed the connection".into();
    }
    let message = error.message.trim();
    let message = message
        .strip_prefix("Internal error:")
        .map_or(message, str::trim_start);
    let data = error.data.as_ref();
    let more = data
        .and_then(|data| {
            data.as_str()
                .or_else(|| data.get("details")?.as_str())
                .or_else(|| data.get("message")?.as_str())
        })
        .map(str::trim)
        .filter(|more| !more.is_empty() && !message.contains(more));
    let mut words = match more {
        Some(more) if message.is_empty() || message == "Internal error" => more.to_owned(),
        Some(more) if message.ends_with(['.', '!', '?']) => format!("{message} {more}"),
        Some(more) => format!("{message}: {more}"),
        None if message.is_empty() => "the engine answered with an error".to_owned(),
        None => message.to_owned(),
    };
    let wait = data.and_then(|data| data.get("retryAfterMs")?.as_u64());
    if let Some(wait) = wait.filter(|wait| *wait > 0) {
        if !words.ends_with(['.', '!', '?']) {
            words.push('.');
        }
        words.push_str(" Try again in ");
        words.push_str(&about(wait));
        words.push('.');
    }
    words
}

/// Roughly how long this is, as one says it.
fn about(milliseconds: u64) -> String {
    let minutes = milliseconds.div_ceil(60_000);
    let hours = (minutes + 30) / 60;
    match minutes {
        ..=1 => "a minute".into(),
        2..50 => format!("about {minutes} minutes"),
        50..90 => "about an hour".into(),
        90..2160 => format!("about {hours} hours"),
        _ => format!("about {} days", (hours + 12) / 24),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHECK: &str = "'/opt/flab/flab' check tools/x";

    #[test]
    fn a_picture_goes_after_the_words_and_is_not_recorded_when_it_comes_back() {
        let picture = crate::talk::accept_picture("a1", None, &crate::talk::tests_gif(2, 1));
        let picture = [picture.unwrap()];
        let sent = serde_json::to_value(content("Look", &picture)).unwrap();
        assert_eq!(sent[0], json!({"type": "text", "text": "Look"}));
        assert_eq!(sent[1]["type"], "image");
        assert_eq!(sent[1]["mimeType"], "image/gif");
        assert_eq!(sent[1]["data"], BASE64.encode(&picture[0].bytes));
        // No empty words beside a picture, and words alone stay as they were.
        let alone = serde_json::to_value(content("", &picture)).unwrap();
        assert_eq!(alone.as_array().unwrap().len(), 1);
        let words = serde_json::to_value(content("", &[])).unwrap();
        assert_eq!(words, json!([{"type": "text", "text": ""}]));

        let repeated = |update: &str| {
            let mut params = json!({"update": {
                "sessionUpdate": update,
                "content": {"type": "image", "mimeType": "image/gif", "data": "R0lG"},
            }});
            leave_out_pictures(&mut params);
            params["update"]["content"]["data"].take()
        };
        assert_eq!(repeated("user_message_chunk"), "");
        // What an engine says itself stays as it came.
        assert_eq!(repeated("agent_message_chunk"), "R0lG");

        let mut params = json!({"update": {
            "sessionUpdate": "tool_call_update",
            "content": [
                {"type": "content", "content": {"type": "text", "text": "data:image/ is how it begins"}},
                {"type": "content", "content": {"type": "image", "mimeType": "image/gif", "data": "R0lG"}},
            ],
            "rawOutput": {"attachments": [{"type": "file", "url": "data:image/gif;base64,R0lG"}]},
        }});
        leave_out_pictures(&mut params);
        assert!(!params.to_string().contains("R0lG"), "{params}");
    }

    /// A stage of a run gets the engine as it is, see [`Turn::run`], and a conversation has its
    /// list of tasks switched on.
    #[tokio::test]
    async fn only_the_engine_of_a_conversation_gets_the_variables_for_a_list_of_tasks() {
        let names = ["CLAUDE_CODE_ENABLE_TODO_TOOLS", "CLAUDE_CODE_ENABLE_TASKS"];
        let inherited = names.map(|name| std::env::var(name).ok());
        for (lists, ours) in [(false, ["none", "none"]), (true, ["1", "0"])] {
            let dir = tempfile::tempdir().unwrap();
            let got = dir.path().join("got");
            let [tools, single] = names;
            let body = format!(
                "echo \"${{{tools}-none}} ${{{single}-none}}\" > '{}'",
                got.display()
            );
            // As Claude Code's adapter is started.
            let program = harness::scripted(dir.path(), "engine", &body);
            let command = [program, "claude-acp".to_owned()];
            let recorder = Recorder::open(dir.path()).unwrap();
            let engine = Engine {
                recorder: &recorder,
                command: &command,
                folder: dir.path(),
                log: "engine.log".into(),
                forms: false,
                blocks: false,
                keeps: None,
                lists,
            };
            let asked = |_: Asked| Ok(());
            let stop = std::future::pending();
            let work = async |_: Connected<'_>| Ok(());
            let end = engine.hold(&Live::default(), &asked, stop, work).await;
            assert!(!matches!(end.unwrap(), End::NotStarted(_)));
            let mut theirs = inherited.iter().zip(ours);
            let mut expected = || {
                let (inherited, ours) = theirs.next().unwrap();
                inherited.clone().unwrap_or_else(|| ours.to_owned())
            };
            let expected = format!("{} {}\n", expected(), expected());
            assert_eq!(std::fs::read_to_string(got).unwrap(), expected, "{lists}");
        }
    }

    fn call(input: Value) -> Value {
        json!({"toolCallId": "1", "kind": "execute", "rawInput": input})
    }

    /// An update of this session, with the mode that it says.
    fn goes_to(session: &str, mode: &str) -> Value {
        let choices = ["plan", "build"].map(|one| json!({"value": one, "name": one}));
        let option = json!({"id": "mode", "name": "Mode", "type": "select", "category": "mode",
            "currentValue": mode, "options": choices});
        let update = json!({"sessionUpdate": "config_option_update", "configOptions": [option]});
        json!({"sessionId": session, "update": update})
    }

    fn mode_of_settings(settings: &Settings) -> Option<String> {
        current(settings.told().options.as_deref(), "mode")
    }

    #[test]
    fn only_the_open_session_says_what_its_settings_are() {
        let settings = Settings::default();
        let hear = |session: &str, mode: &str| {
            settings.hear("session/update", &goes_to(session, mode));
            mode_of_settings(&settings)
        };
        assert_eq!(hear("main", "build"), None, "nothing is open");
        let options = options_in(&goes_to("main", "plan")["update"]);
        settings.open("main".to_owned(), options);
        assert_eq!(hear("agent", "build").as_deref(), Some("plan"));
        assert_eq!(hear("main", "build").as_deref(), Some("build"));
        // Neither another message nor another update says anything about them.
        settings.hear("other", &goes_to("main", "plan"));
        let mut words = goes_to("main", "plan");
        words["update"]["sessionUpdate"] = "agent_message_chunk".into();
        settings.hear("session/update", &words);
        assert_eq!(mode_of_settings(&settings).as_deref(), Some("build"));
    }

    /// The history that comes while a session is loaded can name a mode of then.
    #[test]
    fn the_history_of_a_loaded_session_does_not_say_what_its_settings_are() {
        let now = options_in(&goes_to("main", "plan")["update"]);
        for (answered, expected) in [(now, Some("plan")), (None, None)] {
            let settings = Settings::default();
            settings.hear("session/update", &goes_to("main", "build"));
            settings.open("main".to_owned(), answered);
            assert_eq!(mode_of_settings(&settings).as_deref(), expected);
        }
    }

    #[test]
    fn only_the_command_that_was_given_runs_and_only_where_the_engine_works() {
        let place = tempfile::tempdir().unwrap();
        let folder = place.path();
        std::fs::create_dir(folder.join("tools")).unwrap();
        let commands = [CHECK.to_owned()];
        let allowed = |call: &Value| runs_one_of(call, &commands, folder);

        let here = folder.to_str().unwrap();
        for input in [
            json!({"command": CHECK}),
            json!({"command": CHECK, "description": "Check it", "timeout": 1000, "cwd": here}),
            json!({"command": CHECK, "workdir": ".", "run_in_background": false}),
        ] {
            assert!(allowed(&call(input.clone())), "{input}");
        }

        let added = [
            "; rm -rf .",
            " && rm -rf .",
            " | sh",
            " > answer",
            " 2>&1",
            " $(rm -rf .)",
            " `rm -rf .`",
            "\nrm -rf .",
            " --output flab/ticket",
            " &",
            " ",
            "/..",
        ];
        for more in added {
            let command = format!("{CHECK}{more}");
            assert!(!allowed(&call(json!({"command": command}))), "{command}");
        }
        for command in [
            "flab check tools/x",
            "/opt/flab/flab check tools/x",
            "'/tmp/flab' check tools/x",
            "'/opt/flab/flab' check tools/y",
            "'/opt/flab/flab' list",
            "PATH=. '/opt/flab/flab' check tools/x",
            "cd /tmp; '/opt/flab/flab' check tools/x",
        ] {
            assert!(!allowed(&call(json!({"command": command}))), "{command}");
        }
        for (name, value) in [
            ("cwd", json!("/")),
            ("cwd", json!("tools")),
            ("cwd", json!("unknown")),
            ("workdir", json!("..")),
            ("dangerouslyDisableSandbox", json!(true)),
            ("run_in_background", json!(true)),
            ("env", json!({"PATH": "."})),
        ] {
            let mut input = json!({"command": CHECK});
            input[name] = value;
            assert!(!allowed(&call(input.clone())), "{input}");
        }
        let mut other_tool = call(json!({"command": CHECK}));
        other_tool["kind"] = "other".into();
        assert!(!allowed(&other_tool));
        assert!(!allowed(
            &json!({"toolCallId": "1", "kind": "execute", "title": CHECK})
        ));
    }

    fn error(message: &str, data: impl Into<Option<Value>>) -> acp::Error {
        let mut error = acp::Error::new(-32603, message);
        error.data = data.into();
        error
    }

    #[test]
    fn a_reached_limit_is_said_in_words_and_the_rest_is_kept() {
        let data = json!({"service": "session", "errorName": "provider.free-limit",
            "status": 429, "retryAfterMs": 3_705_000});
        let error = error(
            "Internal error: Free usage limit reached. Connect a provider or subscribe to \
             OpenCode Go to keep going, or switch models.",
            data.clone(),
        );

        assert_eq!(
            describe(&error),
            "Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep \
             going, or switch models. Try again in about an hour."
        );
        let kept = Event::EngineError {
            message: error.message.clone(),
            data,
        };
        assert_eq!(unsaid(&error), Some(kept));
    }

    #[test]
    fn data_that_is_a_sentence_stays() {
        let sentence = "there is no such folder";
        for (message, words) in [
            ("Internal error", sentence.to_owned()),
            ("Invalid params", format!("Invalid params: {sentence}")),
            ("It can't start.", format!("It can't start. {sentence}")),
        ] {
            let error = error(message, json!(sentence));
            assert_eq!(describe(&error), words);
            assert_eq!(unsaid(&error), None);
        }
        let details = error("Internal error", json!({"details": sentence}));
        assert_eq!(describe(&details), sentence);
    }

    #[test]
    fn data_that_nobody_knows_is_kept_but_not_shown() {
        let data = json!({"code": 7, "stack": ["a", "b"]});
        let error = error("Internal error: the model is gone", data);

        assert_eq!(describe(&error), "the model is gone");
        assert!(unsaid(&error).is_some());
    }

    #[test]
    fn an_error_without_data_is_its_message() {
        for (message, words) in [
            ("Authentication required", "Authentication required"),
            ("Internal error: the model is gone", "the model is gone"),
            ("Internal error", "Internal error"),
        ] {
            let error = error(message, None);
            assert_eq!(describe(&error), words);
            assert_eq!(unsaid(&error), None);
        }
    }

    #[test]
    fn a_wait_is_said_roughly() {
        for (seconds, words) in [
            (1, "a minute"),
            (600, "about 10 minutes"),
            (3705, "about an hour"),
            (5 * 3600, "about 5 hours"),
            (3 * 86400, "about 3 days"),
        ] {
            assert_eq!(about(seconds * 1000), words);
        }
    }
}
