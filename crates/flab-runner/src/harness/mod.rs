//! What Flab knows about a harness: an engine such as OpenCode or Claude Code. See
//! `docs/decisions/0007-acp-for-engines.md`, section "A harness describes itself".
//!
//! Each one has a file here, and a line in `ALL`. An engine that Flab doesn't know gets what
//! `Harness` answers by itself. The runner, the core and the terminal ask for no name: they ask the
//! harness, or read its [`Description`].
//!
//! Whatever protects somebody is asked of the harness that the command starts, with [`by_command`].
//! A [`Description`] holds what an engine says about itself, so it is only for showing and wording.
//!
//! `engine.rs` stays the only module that sends ACP. A harness says what to send, and what an answer
//! means.

mod claude;
pub(crate) mod opencode;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::{
    InitializeResponse, Meta, SessionConfigKind, SessionConfigOption,
};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::models::{self, ForPerson, shown};
use crate::talk::{ContextUse, Tasks};

/// One thing that an engine starts or uses of a repository without asking.
pub use flab_claude::{Kind as StartKind, Starts};

/// The operations that a [`Description`] can speak of. Only those that Flab uses.
pub const CONTINUE_SESSION: &str = "continue_session";
pub const DELETE_SESSION: &str = "delete_session";
/// Say whether a session works now.
pub const SAY_IF_WORKING: &str = "say_if_working";
/// Tell about the agents below the main one.
pub const SHOW_AGENTS: &str = "show_agents";
pub const CHOOSE_MODEL: &str = "choose_model";
pub const CHOOSE_MODE: &str = "choose_mode";
/// Take pictures with a message.
pub const TAKE_PICTURES: &str = "take_pictures";
/// Keep a list of tasks that Flab shows. Only a session of a conversation says it.
pub const LIST_TASKS: &str = "list_tasks";
/// Say when it shortened what it remembers, with ACP's `compaction_update`.
pub const TELL_SUMMARIES: &str = "tell_summaries";
/// Say that a limit is reached, and until when if it knows.
pub const TELL_LIMITS: &str = "tell_limits";

/// A limit of the engine that a prompt ran into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limit {
    /// When it counts until, if the engine names a time.
    pub until: Option<Timestamp>,
}

impl Limit {
    /// A time in whole seconds.
    fn until(until: Option<Timestamp>) -> Self {
        let whole = |at: Timestamp| Timestamp::from_second(at.as_second()).unwrap_or(at);
        Self {
            until: until.map(whole),
        }
    }
}
/// Take a message into the turn that is going on.
pub const ADD_TO_TURN: &str = "add_to_turn";
/// Take one of those back with "Stop", as long as the model didn't get it.
pub const TAKE_BACK_ADDED: &str = "take_back_added";
/// Stop one of the agents below the main one, and not the others.
pub const STOP_AGENT: &str = "stop_agent";
/// Go on from an earlier message in the same conversation.
pub const GO_BACK: &str = "go_back";
/// Go on in a second conversation with a copy of the history.
pub const GO_ASIDE: &str = "go_aside";

const CANT_CONTINUE: &str = "this engine can't continue a session";
const CANT_DELETE: &str = "this engine doesn't offer to delete a session";
const CANT_SEE: &str = "this engine doesn't say that it takes pictures";
const CANT_ADD: &str = "this engine doesn't say that it takes a message into a running turn";
const CANT_STOP: &str = "this engine doesn't say that it stops one agent by itself";
const CANT_COPY: &str = "Flab can copy the history only for Claude Code and OpenCode";
const NOT_KNOWN: &str = "Flab doesn't know whether this engine can do that";
const CANNOT: &str = "this engine can't do that";

/// The code under which an adapter of Flab's answers a prompt when its engine is gone.
pub(crate) const ENGINE_ENDED: i32 = -32050;

const LONGEST_NAME: usize = 100;
const LONGEST_VERSION: usize = 40;

/// What an engine is and what it can do, as far as Flab knows.
///
/// `id`, `name` and `tried` are what the engine says about itself, or before it was started what its
/// command looks like. They are for showing and wording only. Whatever protects somebody goes by the
/// command.
///
/// It is kept in the record, so fields, operations and values that a newer Flab wrote there are kept
/// too. A field or an operation whose value has another type than expected here counts as unknown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Description {
    /// `claude` or `opencode`. Missing for an engine that Flab doesn't know.
    #[serde(
        deserialize_with = "or_unknown",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<String>,
    /// To show to a person.
    #[serde(deserialize_with = "or_unknown")]
    pub name: String,
    /// Of the engine itself, not of an adapter of Flab's before it.
    #[serde(
        deserialize_with = "or_unknown",
        skip_serializing_if = "Option::is_none"
    )]
    pub version: Option<String>,
    #[serde(deserialize_with = "or_unknown")]
    pub tried: Tried,
    #[serde(deserialize_with = "or_unknown")]
    pub mode_holder: Holder,
    /// By the name of the operation. One that isn't here isn't known, which is neither yes nor no.
    #[serde(deserialize_with = "readable_operations")]
    pub operations: BTreeMap<String, Operation>,
    #[serde(flatten)]
    pub more: BTreeMap<String, Value>,
}

/// How well the version of the engine was tried with Flab.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tried {
    #[serde(deserialize_with = "or_unknown")]
    pub state: Trial,
    /// Those that Flab was tried with.
    #[serde(deserialize_with = "or_unknown")]
    pub versions: Vec<String>,
    #[serde(flatten)]
    pub more: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trial {
    /// Flab was tried with this version.
    Tried,
    /// It was tried with other ones.
    Other,
    #[default]
    Unknown,
    #[serde(untagged)]
    Newer(String),
}

/// Who holds the permission mode. Flab never holds or imitates one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Holder {
    Engine,
    #[default]
    Unknown,
    #[serde(untagged)]
    Newer(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Operation {
    #[serde(deserialize_with = "or_unknown")]
    pub state: Can,
    /// Why it can't, in a plain sentence.
    #[serde(
        deserialize_with = "or_unknown",
        skip_serializing_if = "Option::is_none"
    )]
    pub reason: Option<String>,
    #[serde(flatten)]
    pub more: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Can {
    Can,
    Cannot,
    #[default]
    Unknown,
    #[serde(untagged)]
    Newer(String),
}

impl Description {
    /// Whether the engine can do this. Otherwise why Flab doesn't ask it to, also if that isn't
    /// known.
    pub fn require(&self, operation: &str) -> Result<(), &str> {
        match self.operations.get(operation) {
            Some(Operation {
                state: Can::Can, ..
            }) => Ok(()),
            Some(Operation {
                state: Can::Cannot,
                reason,
                ..
            }) => Err(reason.as_deref().unwrap_or(CANNOT)),
            _ => Err(NOT_KNOWN),
        }
    }

    /// Why the engine can't do this, only if it said that it can't.
    pub fn cannot(&self, operation: &str) -> Option<&str> {
        let one = self.operations.get(operation)?;
        (one.state == Can::Cannot).then(|| one.reason.as_deref().unwrap_or(CANNOT))
    }

    fn set(&mut self, operation: &str, can: Result<(), &str>) {
        let entry = Operation {
            state: if can.is_ok() { Can::Can } else { Can::Cannot },
            reason: can.err().map(str::to_owned),
            more: BTreeMap::new(),
        };
        self.operations.insert(operation.to_owned(), entry);
    }

    /// Judges the version that is there by those that were tried.
    fn tried_with(&mut self, versions: Vec<String>) {
        self.tried.judge(self.version.as_deref(), versions);
    }
}

impl Tried {
    fn judge(&mut self, version: Option<&str>, versions: Vec<String>) {
        self.state = match version {
            Some(version) if versions.iter().any(|one| one == version) => Trial::Tried,
            Some(_) if !versions.is_empty() => Trial::Other,
            _ => Trial::Unknown,
        };
        self.versions = versions;
    }
}

/// A value of another type than expected counts as not said.
fn or_unknown<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(
    deserializer: D,
) -> Result<T, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(T::deserialize(value).unwrap_or_default())
}

/// Each operation by itself, so that one of another shape doesn't take the others along.
fn readable_operations<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Operation>, D::Error> {
    let all: BTreeMap<String, Value> = or_unknown(deserializer)?;
    let readable = all.into_iter();
    let readable =
        readable.filter_map(|(name, one)| Some((name, Operation::deserialize(one).ok()?)));
    Ok(readable.collect())
}

/// A description in a record. Nothing if what is there isn't one at all. The line stays readable
/// either way.
pub(crate) fn if_readable<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Description>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(Description::deserialize(value).ok())
}

/// An engine that Flab offers by itself, without being told in the settings.
#[derive(Clone, Copy, Debug)]
pub struct BuiltIn {
    /// Its name in the settings.
    pub name: &'static str,
    pub command: &'static [&'static str],
    /// Where the settings name no engine, the one with the smaller number is begun with.
    pub rank: u8,
    /// Missing for one that is in the settings also while it isn't installed.
    pub only_installed: Option<Installed>,
}

impl BuiltIn {
    /// [`Self::command`], as the settings have one.
    pub fn words(&self) -> Vec<String> {
        self.command.iter().map(|&word| word.to_owned()).collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Installed {
    /// The program to install.
    pub program: &'static str,
    pub is_there: fn() -> bool,
}

/// The files in which a repository says what an engine starts or uses by itself, and how they are
/// read.
#[derive(Clone, Copy, Debug)]
pub struct RepositoryFiles {
    /// From the folder of the repository. From a commit, only these files are read, by exactly these
    /// names: a file whose name a harness can't know before, such as one in a folder of plugins,
    /// is not found there.
    pub names: &'static [&'static str],
    /// From the files as they are in a folder now.
    pub in_folder: fn(&Path) -> Vec<Starts>,
    /// From the name and the text of one of them, or without a text if it is there and can't be
    /// read.
    pub in_file: fn(&str, Option<&str>) -> Vec<Starts>,
}

/// What Flab looks at in a repository for one harness.
#[derive(Debug)]
pub struct InRepository {
    /// Its [`id_of`].
    pub kind: &'static str,
    /// To show to a person.
    pub name: String,
    pub files: RepositoryFiles,
}

/// What an installed engine answers about itself.
#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub version: Option<String>,
    /// How well this version was tried, as a [`Description`] says it. For showing only.
    pub tried: Tried,
    /// Missing if it can't be said surely, or if it takes a press that nobody made.
    pub signed_in: Option<bool>,
    /// When `signed_in` was said, if it is what a press found out and not said now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_in_at: Option<Timestamp>,
    /// The engine, to show to a person.
    pub name: String,
    /// The program in which a person signs in.
    pub sign_in_with: &'static str,
}

impl Check {
    /// The version is a stranger's text, so it is cut and cleaned, and judged by those in `tried`.
    fn new(
        name: String,
        sign_in_with: &'static str,
        version: Option<String>,
        tried: &[&str],
        signed_in: Option<bool>,
    ) -> Self {
        let version = version.and_then(|version| shown(&version, LONGEST_VERSION));
        let mut judged = Tried::default();
        let tried = tried.iter().map(|&one| one.to_owned()).collect();
        judged.judge(version.as_deref(), tried);
        Self {
            version,
            tried: judged,
            signed_in,
            signed_in_at: None,
            name,
            sign_in_with,
        }
    }
}

pub type Checking = Pin<Box<dyn Future<Output = Check> + Send>>;

/// Whether somebody is signed in, if that can be said surely.
pub type SigningIn = Pin<Box<dyn Future<Output = Option<bool>> + Send>>;

/// What a conversation adds to the environment of an engine so that its model has a list of tasks.
/// Only what the person left open: nothing of theirs is replaced.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ListSwitch {
    /// The harness that the command starts, whose engine these are for.
    pub of: Option<&'static str>,
    pub variables: Vec<(&'static str, String)>,
    /// Whether the session has the list then, or why not.
    pub gives: Result<(), &'static str>,
}

/// Reads a variable that the engine inherits.
pub(crate) type Theirs<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// The calls of tools that set a list of tasks and haven't ended, with what each sets.
pub(crate) type ListCalls = Vec<(String, Option<Tasks>)>;

/// Whether this update says, in ACP's own way, that the engine shortened what it remembers.
pub(crate) fn is_summary(update: &Value) -> bool {
    update["sessionUpdate"] == "compaction_update" && update["status"] == "completed"
}

/// The list that ACP's own `plan` says, which is always the whole one.
fn plan_in(update: &Value) -> Option<Tasks> {
    (update["sessionUpdate"] == "plan")
        .then(|| Tasks::said(&update["entries"]))
        .flatten()
}

/// See [`Harness::list_of_tasks`]. For the engine of a conversation only.
pub(crate) fn list_of_tasks(command: &[String]) -> Option<ListSwitch> {
    let harness = by_command(command).harness;
    harness.list_of_tasks(&|name| std::env::var_os(name))
}

/// Says in the description of a session whether it has its list. Nothing if the engine that answered
/// isn't the one that the variables were for, such as one behind a wrapper of your own.
pub(crate) fn listed(
    harness: &dyn Harness,
    description: &mut Description,
    switch: Option<&ListSwitch>,
) {
    if let Some(switch) = switch.filter(|switch| switch.of == harness.id()) {
        description.set(LIST_TASKS, switch.gives);
    }
}

/// What one harness does in its own way. The answers given here are those for an engine that Flab
/// doesn't know.
pub(crate) trait Harness: Sync {
    /// The stable id of its [`Description`].
    fn id(&self) -> Option<&'static str> {
        None
    }

    /// Whether this one answered `initialize`.
    fn answers(&self, _about: &InitializeResponse) -> bool {
        false
    }

    /// Whether this command starts it.
    fn starts(&self, _command: &[String]) -> bool {
        false
    }

    /// What Flab knows of it before it was started.
    fn known(&self) -> Description {
        Description::default()
    }

    /// Fills in what its answer to `initialize` says.
    fn initialized(&self, about: &InitializeResponse, description: &mut Description) {
        let info = about.agent_info.as_ref();
        let name = info.map(|info| info.title.as_deref().unwrap_or(&info.name));
        let name = name.and_then(|name| shown(name, LONGEST_NAME));
        description.name = name.unwrap_or_else(|| "Unknown engine".to_owned());
        description.version = info.and_then(|info| shown(&info.version, LONGEST_VERSION));
    }

    /// The method that adds a message to the running turn. ACP has none. It takes what a prompt takes,
    /// and says `outcome`, which is `injected`, or `promptRequired` if there is no turn to add it to.
    fn steering(&self) -> Option<&'static str> {
        None
    }

    /// The request that stops one agent of this session, and not the others: ACP has none. The
    /// engine's later updates say when it has stopped, and the answer doesn't.
    fn stopping_agent(&self, _session: &str, _agent: &str) -> Option<(&'static str, Value)> {
        None
    }

    /// Fills in what it says in its answer to opening a session.
    fn opened(&self, _meta: Option<&Meta>, _description: &mut Description) {}

    /// For a command that only names the engine: the command that starts it now, and the program of
    /// the engine that it runs.
    fn look_up(
        &self,
        _command: &[String],
        _folder: &Path,
    ) -> Option<Result<(Vec<String>, PathBuf), String>> {
        None
    }

    /// What a client says that it understands, to hear all that the engine tells.
    fn client_option(&self) -> Option<&'static str> {
        None
    }

    /// What a conversation that the person begins has, as far as Flab knows it before this engine was
    /// ever started.
    fn before_it_is_heard(&self) -> ForPerson {
        ForPerson {
            mode: Some(models::full_access()),
            modes: models::with_full_access(Vec::new()),
        }
    }

    /// It has a mode that asks nothing, also where a session doesn't offer it. So Flab never gives it
    /// another one in its place, such as where its settings switch that off.
    fn has_full_access(&self) -> bool {
        false
    }

    /// Why a session doesn't offer this mode, if it is one that the engine has only sometimes.
    fn why_not_in(&self, _mode: &str) -> Option<&'static str> {
        None
    }

    /// How long a new session waits for the engine to list Flab's operations, and after that for it
    /// to read what it was told.
    fn waits_for_tools(&self) -> Option<(Duration, Duration)> {
        None
    }

    /// What asks it whether a session works now: a method and its parameters.
    fn question(&self, _session: &str) -> Option<(&'static str, Value)> {
        None
    }

    /// What an answer to that means. Nothing if it isn't clear.
    fn answer(&self, _answer: acp::Result<Value>) -> Option<bool> {
        None
    }

    /// What has to be sent before a subagent's session can be asked about.
    fn open_to_ask(&self, _session: &str, _folder: &Path) -> Option<(&'static str, Value)> {
        None
    }

    /// What an update of a main agent says of how full its context is: `None` if nothing, and
    /// `Some(None)` that it isn't known any more. ACP's own way is `usage_update`, where a size of 0
    /// stands for one that isn't known.
    fn context_in(&self, update: &Value) -> Option<Option<ContextUse>> {
        if is_summary(update) {
            return Some(None);
        }
        (update["sessionUpdate"] == "usage_update").then(|| ContextUse::said(update))
    }

    /// The limit that a prompt ran into, if the engine's error says in its fields that it did. Its
    /// words are never read for this.
    fn limit_in(&self, _error: &acp::Error) -> Option<Limit> {
        None
    }

    /// What switches its list of tasks on for a conversation, for an engine that has it off by
    /// itself.
    fn list_of_tasks(&self, _theirs: Theirs) -> Option<ListSwitch> {
        None
    }

    /// What an update of a main agent says of its list of tasks, which then takes the place of the
    /// one before. ACP's own way is `plan`. `calls` is for an engine whose list is the input of a
    /// tool call.
    fn tasks_in(&self, update: &Value, _calls: &mut ListCalls) -> Option<Tasks> {
        plan_in(update)
    }

    /// How it names a tool of an MCP server: what comes before the server's name, and what between
    /// that and the tool's.
    fn tool_names(&self) -> Option<(&'static str, &'static str)> {
        None
    }

    /// Its own tool that runs a model's script, and what stands between a server and its tool in
    /// the calls that a script made.
    fn script_tool(&self) -> Option<(&'static str, &'static str)> {
        None
    }

    /// What a number in the input of one of its own tools means, as a sentence for whoever has to
    /// allow the call. Nothing for one whose unit Flab doesn't know, so that it is shown as it came.
    fn number(&self, _tool: &str, _field: &str, _value: u64) -> Option<String> {
        None
    }

    /// The program that has to be there for this command to start.
    fn program(&self, command: &[String]) -> Option<String> {
        command.first().cloned()
    }

    /// The program that this command needs and that isn't on this computer.
    fn missing(&self, command: &[String]) -> Option<String> {
        self.program(command).filter(|program| !is_there(program))
    }

    /// What a person reads about what the engine may do.
    fn may_do(&self) -> &'static str {
        "A command of your own, from settings.json. It runs with your user account, and Flab can’t \
         tell what it may do."
    }

    /// Where its documentation says how to change what it asks first.
    fn asks_link(&self) -> Option<&'static str> {
        None
    }

    /// How to get its program.
    fn install(&self) -> Option<&'static str> {
        None
    }

    /// Files and folders that it reads as instructions, or runs, without being asked, wherever
    /// they are.
    fn instructions(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether this file in the folder of a conversation is one that it wrote there for one of
    /// these sessions, by its name and what it holds.
    fn wrote(&self, _name: &str, _content: &[u8], _sessions: &[String]) -> bool {
        false
    }

    /// Where a repository says what it starts or uses by itself, if Flab can read that.
    fn repository_files(&self) -> Option<RepositoryFiles> {
        None
    }

    /// Asks the installed engine about itself, such as for its version, which sends nothing to a
    /// model. The page asks this by itself, so it starts no server of the engine, and nothing that
    /// the engine's settings name. Nothing for one that can't be asked.
    fn check(&self, _command: &[String], _folder: &Path) -> Option<Checking> {
        None
    }

    /// Asks whether somebody is signed in, for an engine that can only be asked that by starting a
    /// server of it. It is asked only after a press, and [`Self::check`] doesn't say it.
    fn sign_in_on_press(&self, _command: &[String], _folder: &Path) -> Option<SigningIn> {
        None
    }

    /// The engine that Flab offers by itself for it.
    fn built_in(&self) -> Option<BuiltIn> {
        None
    }
}

/// A program of this name that does what `body` says. A process of its own writes it: one that
/// this process holds open for writing can't be started.
#[cfg(test)]
pub(crate) fn scripted(folder: &Path, name: &str, body: &str) -> String {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    let program = folder.join(name);
    let mut write = Command::new("sh")
        .args(["-c", "cat > \"$0\" && chmod +x \"$0\""])
        .arg(&program)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let script = format!("#!/bin/sh\n{body}\n");
    let mut input = write.stdin.take().unwrap();
    input.write_all(script.as_bytes()).unwrap();
    drop(input);
    assert!(write.wait().unwrap().success());
    program.into_os_string().into_string().unwrap()
}

/// Whether a program of this name can be started. A relative path is left to the engine, because it
/// is read from the folder of the conversation.
fn is_there(program: &str) -> bool {
    let path = Path::new(program);
    if cfg!(windows) || (path.is_relative() && path.components().count() > 1) {
        return true;
    }
    if path.is_absolute() {
        return path.is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|all| std::env::split_paths(&all).any(|folder| folder.join(path).is_file()))
}

/// The time limit of a shell, in words. At its end the command goes on, and only the agent stops
/// waiting. See `docs/experiments/0132-an-approval-that-was-hard-to-read.md`.
fn waits(milliseconds: u64) -> Option<String> {
    let (number, unit) = match milliseconds {
        // An engine can take it for no limit, or for its own.
        0 => return None,
        all if all % 60_000 == 0 => (all / 60_000, "minute"),
        all if all % 1_000 == 0 => (all / 1_000, "second"),
        all => (all, "millisecond"),
    };
    let more = if number == 1 { "" } else { "s" };
    Some(format!(
        "The agent waits at most {number} {unit}{more} for it. It can go on after that."
    ))
}

/// Which lines of a file a tool reads, in words.
fn reads(field: &str, value: u64) -> Option<String> {
    match (field, value) {
        (_, 0) => None,
        ("offset", line) => Some(format!("It reads from line {line} on.")),
        ("limit", 1) => Some("It reads one line.".to_owned()),
        ("limit", lines) => Some(format!("It reads at most {lines} lines.")),
        _ => None,
    }
}

struct Unknown;

impl Harness for Unknown {}

const ALL: [&dyn Harness; 2] = [&claude::Claude, &opencode::OpenCode];

/// The harness that answered `initialize`, and what that says about it.
pub(crate) fn describe(about: &InitializeResponse) -> (&'static dyn Harness, Description) {
    let found = ALL.into_iter().find(|one| one.answers(about));
    let harness = found.unwrap_or(&Unknown);
    let mut description = harness.known();
    let capabilities = &about.agent_capabilities;
    let can = |can: bool, why| if can { Ok(()) } else { Err(why) };
    let load = can(capabilities.load_session, CANT_CONTINUE);
    description.set(CONTINUE_SESSION, load);
    let delete = capabilities.session_capabilities.delete.is_some();
    description.set(DELETE_SESSION, can(delete, CANT_DELETE));
    let pictures = capabilities.prompt_capabilities.image;
    description.set(TAKE_PICTURES, can(pictures, CANT_SEE));
    if harness.steering().is_none() {
        description.set(ADD_TO_TURN, Err(CANT_ADD));
    }
    if harness.stopping_agent("", "").is_none() {
        description.set(STOP_AGENT, Err(CANT_STOP));
    }
    for operation in [GO_BACK, GO_ASIDE] {
        let can = if description.id.is_some() {
            Ok(())
        } else {
            Err(CANT_COPY)
        };
        description.set(operation, can);
    }
    harness.initialized(about, &mut description);
    (harness, description)
}

/// Adds what opening a session says. An engine can leave its settings out, which says nothing.
pub(crate) fn opened(
    harness: &dyn Harness,
    description: &mut Description,
    meta: Option<&Meta>,
    options: Option<&[SessionConfigOption]>,
) {
    if let Some(options) = options {
        let has = |name: &str| {
            options
                .iter()
                .any(|one| &*one.id.0 == name && matches!(one.kind, SessionConfigKind::Select(_)))
        };
        let model = has("model").then_some(());
        let model = model.ok_or("this engine doesn't offer a choice of models");
        description.set(CHOOSE_MODEL, model);
        let mode = has("mode").then_some(());
        let mode = mode.ok_or("this engine doesn't offer any modes");
        description.set(CHOOSE_MODE, mode);
    }
    harness.opened(meta, description);
}

/// The harness whose words a record has: the one that its description names, and for a record from
/// before descriptions, the one that the command starts. Only for showing what an engine said.
pub(crate) fn of_record(said: Option<&Description>, command: &[String]) -> &'static dyn Harness {
    let id = said.and_then(|said| said.id.as_deref());
    let found = ALL.into_iter().find(|one| id.is_some() && one.id() == id);
    found.unwrap_or(by_command(command).harness)
}

/// A command of an engine, with the harness that answers for what it starts.
#[derive(Clone, Copy)]
pub struct ByCommand<'a> {
    harness: &'static dyn Harness,
    command: &'a [String],
}

pub fn by_command(command: &[String]) -> ByCommand<'_> {
    among(&ALL, command)
}

fn among<'a>(all: &[&'static dyn Harness], command: &'a [String]) -> ByCommand<'a> {
    let found = all.iter().copied().find(|one| one.starts(command));
    ByCommand {
        harness: found.unwrap_or(&Unknown),
        command,
    }
}

impl ByCommand<'_> {
    /// See [`Harness::program`].
    pub fn program(&self) -> Option<String> {
        self.harness.program(self.command)
    }

    /// See [`Harness::missing`].
    pub fn missing(&self) -> Option<String> {
        self.harness.missing(self.command)
    }

    /// See [`Harness::before_it_is_heard`].
    pub fn before_it_is_heard(&self) -> ForPerson {
        self.harness.before_it_is_heard()
    }

    /// See [`Harness::number`].
    pub(crate) fn number(&self, tool: &str, field: &str, value: u64) -> Option<String> {
        self.harness.number(tool, field, value)
    }

    /// See [`Harness::may_do`].
    pub fn may_do(&self) -> &'static str {
        self.harness.may_do()
    }

    /// See [`Harness::asks_link`].
    pub fn asks_link(&self) -> Option<&'static str> {
        self.harness.asks_link()
    }

    /// See [`Harness::install`].
    pub fn install(&self) -> Option<&'static str> {
        self.harness.install()
    }

    /// See [`Harness::repository_files`].
    pub fn repository(&self) -> Option<InRepository> {
        in_repository(self.harness)
    }

    /// See [`Harness::check`].
    pub fn check(&self, folder: &Path) -> Option<Checking> {
        self.harness.check(self.command, folder)
    }

    /// See [`Harness::sign_in_on_press`].
    pub fn sign_in_on_press(&self, folder: &Path) -> Option<SigningIn> {
        self.harness.sign_in_on_press(self.command, folder)
    }
}

fn in_repository(harness: &dyn Harness) -> Option<InRepository> {
    Some(InRepository {
        kind: harness.id()?,
        name: harness.known().name,
        files: harness.repository_files()?,
    })
}

/// What to look at in a repository, for every harness that Flab can look for.
pub fn repositories() -> Vec<InRepository> {
    repositories_of(&ALL)
}

fn repositories_of(all: &[&dyn Harness]) -> Vec<InRepository> {
    all.iter().filter_map(|one| in_repository(*one)).collect()
}

/// The files and folders that any engine reads as instructions, or runs, without being asked. Those
/// that belong to no engine aren't among them.
pub fn instructions() -> Vec<&'static str> {
    instructions_of(&ALL)
}

fn instructions_of(all: &[&dyn Harness]) -> Vec<&'static str> {
    let each = all.iter().flat_map(|one| one.instructions());
    each.copied().collect()
}

/// Whether any engine wrote this file into the folder of a conversation for one of these sessions.
/// All of them are asked, because the conversation may have had another engine before.
pub fn wrote(name: &str, content: &[u8], sessions: &[String]) -> bool {
    ALL.iter().any(|one| one.wrote(name, content, sessions))
}

/// The engines that Flab offers by itself, the one to begin with first.
pub fn built_in() -> Vec<BuiltIn> {
    built_in_of(&ALL)
}

fn built_in_of(all: &[&dyn Harness]) -> Vec<BuiltIn> {
    let mut found: Vec<_> = all.iter().filter_map(|one| one.built_in()).collect();
    found.sort_by_key(|one| one.rank);
    found
}

/// The engines that are in the settings also while they aren't installed, as the settings have them.
pub fn in_every_settings() -> impl Iterator<Item = (String, Vec<String>)> {
    let always = built_in().into_iter();
    let always = always.filter(|one| one.only_installed.is_none());
    always.map(|one| (one.name.to_owned(), one.words()))
}

/// The engine that was there first. A model that names no engine was written for it, and of two
/// that Flab offers, it is begun with.
pub fn first_engine() -> &'static str {
    built_in()[0].name
}

/// What to call the engine of this name. One that Flab doesn't offer keeps its name.
pub fn title_of(name: &str) -> String {
    title_among(&ALL, name)
}

fn title_among(all: &[&dyn Harness], name: &str) -> String {
    let found = all
        .iter()
        .find(|one| one.built_in().is_some_and(|it| it.name == name));
    found.map_or_else(|| name.to_owned(), |one| one.known().name)
}

/// The id of the harness that `command` starts, if Flab knows it.
pub fn id_of(command: &[String]) -> Option<&'static str> {
    by_command(command).harness.id()
}

/// What Flab knows from the command alone, without starting anything. Nothing for an engine that it
/// doesn't know.
pub fn of_command(command: &[String]) -> Option<Description> {
    let harness = ALL.iter().find(|one| one.starts(command))?;
    Some(harness.known())
}

/// See [`Harness::look_up`].
pub(crate) fn look_up(
    command: &[String],
    folder: &Path,
) -> Option<Result<(Vec<String>, PathBuf), String>> {
    ALL.iter().find_map(|one| one.look_up(command, folder))
}

/// What a client says to any engine, because it doesn't know yet which one it is.
pub(crate) fn client_options() -> Map<String, Value> {
    let options = ALL.iter().filter_map(|one| one.client_option());
    options.map(|name| (name.to_owned(), true.into())).collect()
}

/// The server, if `name` names its tool `tool`.
pub(crate) fn server_of<'a>(name: &'a str, tool: &str) -> Option<&'a str> {
    let ways: Vec<_> = ALL.iter().filter_map(|one| one.tool_names()).collect();
    server_by(&ways, name, tool)
}

/// The same by these ways of naming. Those whose beginning fits the name the longest are tried, one
/// after the other. A shorter one would read a part of that beginning as the server's name.
fn server_by<'a>(ways: &[(&str, &str)], name: &'a str, tool: &str) -> Option<&'a str> {
    let fitting = ways.iter().filter(|(before, _)| name.starts_with(before));
    let longest = fitting.clone().map(|(before, _)| before.len()).max()?;
    let mut best = fitting.filter(|(before, _)| before.len() == longest);
    best.find_map(|(before, between)| server_in(&name[before.len()..], between, tool))
}

fn server_in<'a>(name: &'a str, between: &str, tool: &str) -> Option<&'a str> {
    let server = name.strip_suffix(tool)?.strip_suffix(between)?;
    (!server.is_empty()).then_some(server)
}

/// The tool that `name` names, if it is one of this server. With Claude Code, the server's name ends
/// with the beginning of the session's id, such as `flab_cadf1b27`: see `flab-claude`.
pub(crate) fn tool_of<'a>(name: &'a str, server: &str) -> Option<&'a str> {
    let mut ways = ALL.iter().filter_map(|one| one.tool_names());
    ways.find_map(|(before, between)| {
        let rest = name.strip_prefix(before)?.strip_prefix(server)?;
        let of_session = || {
            let (id, tool) = rest.strip_prefix('_')?.split_once(between)?;
            (id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit())).then_some(tool)
        };
        rest.strip_prefix(between).or_else(of_session)
    })
}

/// Whether this is an engine's own tool that runs a script.
pub(crate) fn is_script(name: &str) -> bool {
    let mut scripts = ALL.iter().filter_map(|one| one.script_tool());
    scripts.any(|(tool, _)| tool == name)
}

/// The server, if a call that a script made names its tool `tool`.
pub(crate) fn server_in_script<'a>(name: &'a str, tool: &str) -> Option<&'a str> {
    let mut scripts = ALL.iter().filter_map(|one| one.script_tool());
    scripts.find_map(|(_, between)| server_in(name, between, tool))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::claude::CLAUDE;
    use super::*;

    fn about(answer: Value) -> InitializeResponse {
        serde_json::from_value(answer).unwrap()
    }

    fn opencode(version: &str, steering: bool) -> InitializeResponse {
        about(json!({
            "protocolVersion": 1,
            "agentCapabilities": {
                "loadSession": true, "sessionCapabilities": {"delete": {}},
                "_meta": {"opencode/child-session-updates": true},
            },
            "agentInfo": {"name": "OpenCode", "version": version},
            "_meta": {"steering": {"supported": steering}},
        }))
    }

    fn claude() -> InitializeResponse {
        about(json!({
            "protocolVersion": 1,
            "agentCapabilities": {"loadSession": true},
            "agentInfo": {"name": "flab claude-acp", "version": "0.1.0"},
        }))
    }

    fn meta(value: Value) -> Meta {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn opencode_says_its_version_and_what_it_can() {
        let (_, description) = describe(&opencode("2.6.6", true));
        assert_eq!(description.id.as_deref(), Some("opencode"));
        assert_eq!(description.name, "OpenCode");
        assert_eq!(description.version.as_deref(), Some("2.6.6"));
        assert_eq!(description.tried.state, Trial::Tried);
        assert_eq!(description.tried.versions, ["2.6.6"]);
        assert_eq!(description.mode_holder, Holder::Engine);
        for operation in [
            CONTINUE_SESSION,
            DELETE_SESSION,
            SAY_IF_WORKING,
            SHOW_AGENTS,
            ADD_TO_TURN,
            STOP_AGENT,
        ] {
            assert_eq!(description.require(operation), Ok(()), "{operation}");
        }
        let why = description.cannot(TAKE_BACK_ADDED).unwrap();
        assert!(why.contains("next message"), "{why}");

        let (_, other) = describe(&opencode("3.0.0", false));
        assert_eq!(other.tried.state, Trial::Other);
        let why = other.require(SAY_IF_WORKING).unwrap_err();
        assert!(why.contains("asked"), "{why}");
        let why = other.cannot(ADD_TO_TURN).unwrap();
        assert!(why.contains("running turn"), "{why}");
        let (_, unsaid) = describe(&opencode(" ", true));
        assert_eq!((unsaid.version, unsaid.tried.state), (None, Trial::Unknown));
    }

    #[test]
    fn only_an_opencode_that_announces_its_subagents_promises_to_show_them() {
        for said in [json!({}), json!({"opencode/child-session-updates": false})] {
            let (_, description) = describe(&about(json!({
                "protocolVersion": 1,
                "agentCapabilities": {"_meta": said},
                "agentInfo": {"name": "OpenCode", "version": "2.6.6"},
            })));
            let why = description.require(SHOW_AGENTS).unwrap_err();
            assert!(why.contains("subagents"), "{why}");
        }
    }

    #[test]
    fn of_claude_code_the_version_is_that_of_claude_and_not_of_the_adapter() {
        let (harness, mut description) = describe(&claude());
        assert_eq!(description.id.as_deref(), Some("claude"));
        assert_eq!(description.version, None);
        assert_eq!(description.tried.state, Trial::Unknown);
        assert_eq!(description.require(CONTINUE_SESSION), Ok(()));
        assert_eq!(description.require(DELETE_SESSION), Err(CANT_DELETE));
        assert!(description.require(SAY_IF_WORKING).is_err());

        for (version, state) in [("2.1.358", Trial::Tried), ("9.0.0", Trial::Other)] {
            let said = json!({"name": "Claude Code", "version": version, "tried": ["2.1.358"]});
            let said = meta(json!({"flab/harness": said}));
            opened(harness, &mut description, Some(&said), None);
            assert_eq!(description.version.as_deref(), Some(version));
            assert_eq!(description.tried.state, state);
        }
        // Without settings, nothing is known about a choice.
        assert!(!description.operations.contains_key(CHOOSE_MODE));
        opened(harness, &mut description, None, Some(&[]));
        assert_eq!(description.operations[CHOOSE_MODE].state, Can::Cannot);
    }

    #[test]
    fn of_an_unknown_engine_only_what_acp_says_is_known() {
        let (harness, mut description) = describe(&about(json!({
            "protocolVersion": 1,
            "agentInfo": {"name": "another", "title": "Another", "version": "1"},
            "_meta": {"steering": {"supported": true}},
        })));
        // Only the adapter of Claude Code is heard about itself.
        let said = meta(json!({"flab/harness": {"tried": ["1"]}}));
        opened(harness, &mut description, Some(&said), None);
        assert_eq!(description.id, None);
        assert_eq!(description.name, "Another");
        assert_eq!(description.tried, Tried::default());
        assert_eq!(description.mode_holder, Holder::Unknown);
        assert_eq!(description.require(CONTINUE_SESSION), Err(CANT_CONTINUE));
        assert_eq!(description.require(DELETE_SESSION), Err(CANT_DELETE));
        assert_eq!(description.require(SAY_IF_WORKING), Err(NOT_KNOWN));
        assert_eq!(description.cannot(ADD_TO_TURN), Some(CANT_ADD));
        assert_eq!(harness.steering(), None);
        assert_eq!(description.cannot(STOP_AGENT), Some(CANT_STOP));
        assert_eq!(harness.stopping_agent("s", "a"), None);
        assert!(!description.operations.contains_key(SHOW_AGENTS));
        assert_eq!(harness.question("s"), None);

        let (_, nameless) = describe(&about(json!({"protocolVersion": 1})));
        assert_eq!(nameless.name, "Unknown engine");
    }

    #[test]
    fn only_fields_of_an_error_say_that_a_limit_is_reached() {
        let error = |data: Value| {
            let mut error = acp::Error::new(-32603, "You've hit your limit, resets 3pm");
            error.data = Some(data);
            error
        };
        let opencode = &opencode::OpenCode;
        let claude = &claude::Claude;
        let limit = |harness: &dyn Harness, data: Value| harness.limit_in(&error(data));

        let quota = json!({"errorName": "provider.quota", "status": 429,
            "retryAfterMs": 7_200_000});
        let before = Timestamp::now();
        let until = limit(opencode, quota)
            .expect("a limit")
            .until
            .expect("a time");
        let wait = until.as_second() - before.as_second();
        assert!((7_199..=7_201).contains(&wait), "{wait}");
        assert_eq!(until.subsec_nanosecond(), 0);
        for (name, is_limit) in [
            ("provider.free-limit", true),
            ("provider.rate-limit", true),
            ("provider.quota", true),
            ("provider.timeout", false),
            ("other-limit", false),
        ] {
            let found = limit(opencode, json!({"errorName": name}));
            assert_eq!(found, is_limit.then_some(Limit { until: None }), "{name}");
        }
        assert_eq!(limit(opencode, json!({"retryAfterMs": 5})), None);

        let named = json!({"flab/limit": {"resetsAt": 1_798_650_960_u64}});
        let until = Timestamp::from_second(1_798_650_960).unwrap();
        assert_eq!(limit(claude, named), Some(Limit { until: Some(until) }));
        let unnamed = json!({"flab/limit": {}});
        assert_eq!(limit(claude, unnamed), Some(Limit { until: None }));
        assert_eq!(limit(claude, json!({"errorName": "provider.quota"})), None);
        // Of an engine that Flab doesn't know, nothing is read.
        assert_eq!(
            limit(&Unknown, json!({"errorName": "provider.quota"})),
            None
        );
    }

    #[test]
    fn what_a_newer_flab_wrote_is_kept() {
        let written = json!({
            "id": "later", "name": "Later", "tried": {"state": "partly", "versions": [], "by": "x"},
            "mode_holder": "both", "sign_in": {"state": "in"},
            "operations": {
                "steer": {"state": "can", "how": "queued"},
                "fork": {"state": "sometimes"},
            },
        });
        let read: Description = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), written);
        assert_eq!(read.require("steer"), Ok(()));
        assert_eq!(read.require("fork"), Err(NOT_KNOWN));
        assert_eq!(read.require("revert"), Err(NOT_KNOWN));
    }

    #[test]
    fn what_has_another_type_is_unknown_and_the_rest_stays() {
        let read: Description = serde_json::from_value(json!({
            "id": 7, "name": "Later", "version": ["2"], "mode_holder": {"who": "engine"},
            "tried": {"state": 1, "versions": ["1"]},
            "operations": {"fly": true, "steer": {"state": "can"}, "fork": {"state": false}},
            "new": 1,
        }))
        .unwrap();
        assert_eq!((read.id.as_deref(), read.version.as_deref()), (None, None));
        assert_eq!(read.name, "Later");
        assert_eq!(read.mode_holder, Holder::Unknown);
        assert_eq!(read.tried.state, Trial::Unknown);
        assert_eq!(read.tried.versions, ["1"]);
        assert_eq!(read.more["new"], 1);
        assert_eq!(read.require("steer"), Ok(()));
        assert_eq!(read.require("fly"), Err(NOT_KNOWN));
        assert_eq!(read.require("fork"), Err(NOT_KNOWN));
        assert!(!read.operations.contains_key("fly"));

        let written = json!({"name": [], "tried": "well", "operations": 5});
        let read: Description = serde_json::from_value(written).unwrap();
        assert_eq!(read, Description::default());
    }

    #[test]
    fn a_no_without_a_reason_is_still_a_no() {
        for operation in [
            json!({"state": "cannot"}),
            json!({"state": "cannot", "reason": 5}),
        ] {
            let written = json!({"operations": {"fly": operation}});
            let read: Description = serde_json::from_value(written).unwrap();
            assert_eq!(read.require("fly"), Err(CANNOT));
        }
    }

    #[test]
    fn a_strangers_text_is_cut_and_cleaned() {
        let long = "x".repeat(1_000);
        let (_, description) = describe(&about(json!({
            "protocolVersion": 1,
            "agentInfo": {"name": format!("An\n\u{1b}\u{202e}{long}"), "version": long},
        })));
        assert_eq!(description.name.chars().count(), LONGEST_NAME);
        assert!(
            description.name.starts_with("An  x"),
            "{}",
            description.name
        );
        assert_eq!(description.version.unwrap().len(), LONGEST_VERSION);

        let (harness, mut description) = describe(&claude());
        let said = json!({"name": "\u{1b}", "version": long, "tried": vec![long.clone(); 100]});
        let said = meta(json!({"flab/harness": said}));
        opened(harness, &mut description, Some(&said), None);
        assert_eq!(description.name, "Claude Code");
        assert_eq!(description.version.unwrap().len(), LONGEST_VERSION);
        assert!(description.tried.versions.len() <= 20);
        assert!(
            description
                .tried
                .versions
                .iter()
                .all(|one| one.len() == LONGEST_VERSION)
        );
    }

    #[test]
    fn a_command_alone_says_who_it_is_and_no_version() {
        let command = |words: &[&str]| {
            words
                .iter()
                .map(|one| (*one).to_owned())
                .collect::<Vec<_>>()
        };
        for (words, id) in [
            (&[CLAUDE][..], Some("claude")),
            (
                &["/x/flab", "claude-acp", "--claude", "claude"],
                Some("claude"),
            ),
            (&["/x/opencode", "acp"], Some("opencode")),
            (&["sh", "-c", "opencode acp"], None),
            (&[], None),
        ] {
            let command = command(words);
            assert_eq!(id_of(&command), id, "{words:?}");
            let description = of_command(&command);
            assert_eq!(description.as_ref().and_then(|one| one.id.as_deref()), id);
            assert_eq!(description.and_then(|one| one.version), None);
        }
    }

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|one| (*one).to_owned()).collect()
    }

    #[test]
    fn of_an_unknown_command_flab_says_the_careful_thing() {
        let command = words(&["flab-no-such-program", "--claude", "claude"]);
        let engine = by_command(&command);
        assert_eq!(engine.program().as_deref(), Some("flab-no-such-program"));
        assert_eq!(engine.missing().as_deref(), Some("flab-no-such-program"));
        assert!(engine.may_do().starts_with("A command of your own"));
        assert!(engine.may_do().ends_with("can’t tell what it may do."));
        assert_eq!(engine.asks_link(), None);
        assert_eq!(engine.install(), None);
        assert!(engine.repository().is_none());
        assert!(engine.check(Path::new("/")).is_none());
        assert!(engine.sign_in_on_press(Path::new("/")).is_none());

        let empty = by_command(&[]);
        assert_eq!((empty.program(), empty.missing()), (None, None));
    }

    #[test]
    #[cfg(unix)]
    fn a_program_is_found_by_its_name_or_its_full_path() {
        assert!(is_there("sh"));
        assert!(is_there("/bin/sh"));
        assert!(!is_there("flab-has-no-program-with-this-name"));
        assert!(!is_there("/flab/has/no/such/program"));
        // Read from the folder of the conversation, which isn't known here.
        assert!(is_there("./bin/engine"));
    }

    #[test]
    fn of_the_adapter_the_program_is_the_claude_that_it_runs() {
        let command = words(&["flab", "claude-acp", "--claude", "/no/such/claude"]);
        assert_eq!(
            by_command(&command).missing().as_deref(),
            Some("/no/such/claude")
        );
        let command = words(&["flab", "claude-acp"]);
        assert_eq!(by_command(&command).program().as_deref(), Some("claude"));
    }

    #[test]
    fn what_a_person_reads_about_each_engine() {
        let claude = words(&[CLAUDE]);
        let claude = by_command(&claude);
        assert_eq!(
            claude.may_do(),
            "Runs with your user account. It can read and write what you can, also outside the \
             folder of the work. What it asks you first is set by Claude Code, and by Flab’s \
             question in a conversation."
        );
        assert_eq!(
            claude.install(),
            Some(
                "Install it from https://claude.com/product/claude-code and sign in, then look again."
            )
        );
        assert_eq!(claude.asks_link(), None);
        let opencode = words(&["opencode", "acp"]);
        let opencode = by_command(&opencode);
        assert_eq!(
            opencode.may_do(),
            "Runs with your user account. Its shell can read and write what you can, also outside \
             the folder of the work. What it asks you first is set in OpenCode’s configuration."
        );
        assert_eq!(
            opencode.install(),
            Some("Install it from https://opencode.ai, then look again.")
        );
        assert_eq!(
            opencode.asks_link(),
            Some("https://opencode.ai/docs/permissions")
        );
    }

    #[test]
    fn what_flab_offers_by_itself() {
        let names: Vec<_> = built_in().iter().map(|one| one.name).collect();
        assert_eq!(names, ["opencode", "claude"]);
        assert_eq!(first_engine(), "opencode");
        assert_eq!(title_of("opencode"), "OpenCode");
        assert_eq!(title_of("claude"), "Claude Code");
        assert_eq!(title_of("mine"), "mine");
        // Each of them is started by a command that its own harness knows.
        for one in built_in() {
            let id = id_of(&words(one.command));
            assert_eq!(id, Some(one.name), "{}", one.name);
        }
    }

    /// A further harness, as its file would have it.
    struct Third;

    impl Harness for Third {
        fn id(&self) -> Option<&'static str> {
            Some("third")
        }

        fn starts(&self, command: &[String]) -> bool {
            command.first().is_some_and(|one| one.ends_with("third"))
        }

        fn known(&self) -> Description {
            Description {
                name: "Third".to_owned(),
                ..Description::default()
            }
        }

        fn may_do(&self) -> &'static str {
            "Third may."
        }

        fn install(&self) -> Option<&'static str> {
            Some("Get Third.")
        }

        fn instructions(&self) -> &'static [&'static str] {
            &["THIRD.md"]
        }

        fn repository_files(&self) -> Option<RepositoryFiles> {
            Some(RepositoryFiles {
                names: &["third.json"],
                in_folder: |_| Vec::new(),
                in_file: |file, _| {
                    vec![Starts {
                        file: file.to_owned(),
                        kind: StartKind::Unknown,
                        name: String::new(),
                        runs: None,
                    }]
                },
            })
        }

        fn check(&self, _command: &[String], _folder: &Path) -> Option<Checking> {
            Some(Box::pin(async {
                Check::new("Third".to_owned(), "third", None, &[], Some(false))
            }))
        }

        fn built_in(&self) -> Option<BuiltIn> {
            Some(BuiltIn {
                name: "third",
                command: &["third", "acp"],
                rank: 2,
                only_installed: None,
            })
        }
    }

    #[tokio::test]
    async fn a_further_harness_answers_for_itself_and_leaves_the_others_as_they_are() {
        let with: [&'static dyn Harness; 3] = [ALL[0], ALL[1], &Third];
        let command = words(&["/no/such/third"]);
        let engine = among(&with, &command);
        assert_eq!(engine.missing().as_deref(), Some("/no/such/third"));
        assert_eq!(engine.may_do(), "Third may.");
        assert_eq!(engine.install(), Some("Get Third."));
        let looked = engine.repository().unwrap();
        assert_eq!((looked.kind, looked.name.as_str()), ("third", "Third"));
        assert_eq!((looked.files.in_file)("third.json", None).len(), 1);
        let check = engine.check(Path::new("/")).unwrap().await;
        assert_eq!(check.signed_in, Some(false));

        let kinds: Vec<_> = repositories_of(&with).iter().map(|one| one.kind).collect();
        assert_eq!(kinds, ["claude", "third"]);
        let mut all = instructions();
        all.push("THIRD.md");
        assert_eq!(instructions_of(&with), all);
        let names: Vec<_> = built_in_of(&with).iter().map(|one| one.name).collect();
        assert_eq!(names, ["opencode", "claude", "third"]);
        assert_eq!(title_among(&with, "third"), "Third");

        for one in built_in() {
            let command = words(one.command);
            let (before, now) = (by_command(&command), among(&with, &command));
            assert_eq!(now.may_do(), before.may_do(), "{}", one.name);
            assert_eq!(now.install(), before.install(), "{}", one.name);
        }
    }

    #[test]
    fn each_way_of_naming_a_tool_is_read_as_its_own() {
        assert_eq!(
            server_of("mcp__forkline__start_task", "start_task"),
            Some("forkline")
        );
        assert_eq!(
            server_of("forkline_start_task", "start_task"),
            Some("forkline")
        );
        assert_eq!(server_of("mcp____start_task", "start_task"), None);
        assert_eq!(tool_of("mcp__flab__show_tool", "flab"), Some("show_tool"));
        assert_eq!(tool_of("flab_show_tool", "flab"), Some("show_tool"));
        assert_eq!(tool_of("mcp__other__show_tool", "flab"), None);
    }

    #[test]
    fn a_further_way_of_naming_leaves_the_others_names_alone() {
        let ways = [("mcp__", "__"), ("", "_"), ("", ".")];
        let server = |name| server_by(&ways, name, "start_task");
        assert_eq!(server("forkline_start_task"), Some("forkline"));
        assert_eq!(server("forkline.start_task"), Some("forkline"));
        assert_eq!(server("mcp__forkline__start_task"), Some("forkline"));
        // It begins as one way does, so the others don't take that beginning for a server.
        assert_eq!(server("mcp____start_task"), None);
    }
}
