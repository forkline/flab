//! What Flab knows about a harness: an engine such as OpenCode or Claude Code. See
//! `docs/decisions/0007-acp-for-engines.md`, section "A harness describes itself".
//!
//! Each one has a file here, and a line in `ALL`. An engine that Flab doesn't know gets what
//! `Harness` answers by itself. The runner asks for no name: it asks the harness, or reads its
//! [`Description`].
//!
//! `engine.rs` stays the only module that sends ACP. A harness says what to send, and what an answer
//! means.

mod claude;
pub(crate) mod opencode;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::{
    InitializeResponse, Meta, SessionConfigKind, SessionConfigOption,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::models::shown;

pub use claude::{CLAUDE, installed_claude};

/// The operations that a [`Description`] can speak of. Only those that Flab uses.
pub const CONTINUE_SESSION: &str = "continue_session";
pub const DELETE_SESSION: &str = "delete_session";
/// Say whether a session works now.
pub const SAY_IF_WORKING: &str = "say_if_working";
/// Tell about the agents below the main one.
pub const SHOW_AGENTS: &str = "show_agents";
pub const CHOOSE_MODEL: &str = "choose_model";
pub const CHOOSE_MODE: &str = "choose_mode";

const CANT_CONTINUE: &str = "this engine can't continue a session";
const CANT_DELETE: &str = "this engine doesn't offer to delete a session";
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
        self.tried.state = match &self.version {
            Some(version) if versions.contains(version) => Trial::Tried,
            Some(_) if !versions.is_empty() => Trial::Other,
            _ => Trial::Unknown,
        };
        self.tried.versions = versions;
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

/// The id of the harness that `command` starts, if Flab knows it.
pub fn id_of(command: &[String]) -> Option<&'static str> {
    ALL.iter().find(|one| one.starts(command))?.id()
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

/// The tool that `name` names, if it is one of this server.
pub(crate) fn tool_of<'a>(name: &'a str, server: &str) -> Option<&'a str> {
    let mut ways = ALL.iter().filter_map(|one| one.tool_names());
    ways.find_map(|(before, between)| {
        let rest = name.strip_prefix(before)?.strip_prefix(server)?;
        rest.strip_prefix(between)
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
        ] {
            assert_eq!(description.require(operation), Ok(()), "{operation}");
        }

        let (_, other) = describe(&opencode("3.0.0", false));
        assert_eq!(other.tried.state, Trial::Other);
        let why = other.require(SAY_IF_WORKING).unwrap_err();
        assert!(why.contains("asked"), "{why}");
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
        assert!(!description.operations.contains_key(SHOW_AGENTS));
        assert_eq!(harness.question("s"), None);

        let (_, nameless) = describe(&about(json!({"protocolVersion": 1})));
        assert_eq!(nameless.name, "Unknown engine");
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
