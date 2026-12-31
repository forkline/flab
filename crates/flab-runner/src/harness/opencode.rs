//! OpenCode, which speaks ACP by itself. What it has beyond ACP is written here. See
//! `docs/research/opencode.md`.

use std::path::Path;
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::InitializeResponse;
use jiff::Timestamp;
use serde_json::{Value, json};

use super::{BuiltIn, Description, Harness, Holder, LONGEST_VERSION, SAY_IF_WORKING, SHOW_AGENTS};
use crate::models::shown;
use crate::talk::ContextUse;

/// Its own notification about a subagent.
pub(crate) const CHILD_UPDATE: &str = "opencode/session/child_update";
/// Its mark in `_meta`, for the words of a subagent that come with the main session.
pub(crate) const CHILD_MARK: &str = "opencode/child-session";
/// How it names its own tool that runs a model's script.
pub(crate) const SCRIPT: &str = "execute";
/// What a client says to hear from OpenCode what its subagents do.
const CHILD_UPDATES: &str = "opencode/child-session-updates";
/// The size that it takes for a model whose size nobody told it, and says like any other. See
/// `docs/experiments/0133-how-full-an-engine-says-its-context-is.md`.
const TAKEN_SIZE: u64 = 200_000;
/// Its mark in `_meta` for a summary that takes the place of the conversation's history.
const COMPACTION: &str = "opencode/compaction";
/// The versions that Flab was tried with. See experiment 96.
const TRIED: [&str; 1] = ["2.6.6"];
/// How long a session waits for its engine to list Flab's operations. OpenCode 2.6.6 took 6.4 s to
/// connect them on a very busy machine, and a person who waits for a first answer waits too.
const TOOLS_LIMIT: Duration = Duration::from_secs(15);
/// After a wait, the engine still has to read what it was told.
const TOOLS_READ: Duration = Duration::from_millis(500);

/// What it puts where a session has no title, such as `New session - ` and when it began. It says
/// nothing, also not with the number that a fork puts behind it. See `docs/research/opencode.md`.
pub(crate) fn is_placeholder_title(title: &str) -> bool {
    let forked = title.strip_suffix(')');
    let forked = forked.and_then(|title| title.rsplit_once(" (fork #"));
    let title = match forked {
        Some((of, number)) if number.parse::<u64>().is_ok() && !number.starts_with('+') => of,
        _ => title,
    };
    let date = title.strip_prefix("New session - ");
    let date = date.or_else(|| title.strip_prefix("Child session - "));
    date.is_some_and(|date| date.parse::<Timestamp>().is_ok())
}

/// The subagent that the result of a tool call says goes on. After a session was loaded, that is
/// all OpenCode says about one that gets more work.
pub(crate) fn running_child(update: &Value) -> Option<&str> {
    let about = &update["rawOutput"]["metadata"];
    let id = about["sessionID"].as_str()?;
    (about["status"].as_str() == Some("running")).then_some(id)
}

pub(super) struct OpenCode;

impl Harness for OpenCode {
    fn id(&self) -> Option<&'static str> {
        Some("opencode")
    }

    fn answers(&self, about: &InitializeResponse) -> bool {
        let info = about.agent_info.as_ref();
        info.is_some_and(|info| info.name == "OpenCode")
    }

    fn starts(&self, command: &[String]) -> bool {
        let program = command.first().map(Path::new).and_then(Path::file_name);
        program.is_some_and(|program| program == "opencode")
    }

    /// What it can depends on its version, so nothing of that is known before it answers.
    fn known(&self) -> Description {
        let mut known = Description {
            id: self.id().map(str::to_owned),
            name: "OpenCode".to_owned(),
            mode_holder: Holder::Engine,
            ..Description::default()
        };
        known.tried_with(TRIED.map(str::to_owned).to_vec());
        known
    }

    fn initialized(&self, about: &InitializeResponse, description: &mut Description) {
        let info = about.agent_info.as_ref();
        description.version = info.and_then(|info| shown(&info.version, LONGEST_VERSION));
        description.tried_with(TRIED.map(str::to_owned).to_vec());
        let meta = about.agent_capabilities.meta.as_ref();
        let tells = meta.and_then(|meta| meta.get(CHILD_UPDATES));
        let tells = tells.is_some_and(|tells| tells == true);
        let why = "this OpenCode doesn't announce that it tells what its subagents do";
        description.set(SHOW_AGENTS, tells.then_some(()).ok_or(why));
        // It isn't part of ACP, and what [`Self::question`] sends could mean something else to
        // another engine.
        let steering = about.meta.as_ref().and_then(|meta| meta.get("steering"));
        let steers = steering.is_some_and(|steering| steering["supported"] == true);
        let why = "this OpenCode can't be asked whether it still works";
        description.set(SAY_IF_WORKING, steers.then_some(()).ok_or(why));
    }

    /// Two things differ from ACP's way. A model can have exactly the size that OpenCode takes
    /// where it knows none, so that one is only said to be unsure. And no `usage_update` follows a
    /// summary before the next turn, so what was said before is too much by then. A client that
    /// announces ACP's `session.compaction`, as Flab doesn't, would be told of it in another way.
    fn context_in(&self, update: &Value) -> Option<Option<ContextUse>> {
        if update["_meta"][COMPACTION]["status"] == "completed" {
            return Some(None);
        }
        (update["sessionUpdate"] == "usage_update").then(|| {
            let mut said = ContextUse::said(update)?;
            said.size_unsure = said.size == TAKEN_SIZE;
            Some(said)
        })
    }

    fn client_option(&self) -> Option<&'static str> {
        Some(CHILD_UPDATES)
    }

    /// It can answer before it has Flab's server, and then goes without it. See
    /// `docs/experiments/0056-does-the-first-turn-have-labs-server.md`.
    fn waits_for_tools(&self) -> Option<(Duration, Duration)> {
        Some((TOOLS_LIMIT, TOOLS_READ))
    }

    /// It offers to add something to a turn that is going on, and refuses if there is none. This
    /// sends an image without content. That can't be added, so nothing changes in either case.
    fn question(&self, session: &str) -> Option<(&'static str, Value)> {
        let nothing = json!({"type": "image", "mimeType": "image/png", "data": ""});
        let params = json!({"sessionId": session, "prompt": [nothing]});
        Some(("_session/steering", params))
    }

    fn answer(&self, answer: acp::Result<Value>) -> Option<bool> {
        match answer {
            Ok(answer) => (answer["reason"] == "noRunningTurn").then_some(false),
            Err(error) => {
                let field = error.data.as_ref().map(|data| &data["field"]);
                field.is_some_and(|field| field == "prompt").then_some(true)
            }
        }
    }

    /// It doesn't have ACP's form of subagents, and answers only for sessions that this client
    /// opened.
    fn open_to_ask(&self, session: &str, folder: &Path) -> Option<(&'static str, Value)> {
        let params = json!({"sessionId": session, "cwd": folder, "mcpServers": []});
        Some(("session/resume", params))
    }

    fn tool_names(&self) -> Option<(&'static str, &'static str)> {
        Some(("", "_"))
    }

    fn script_tool(&self) -> Option<(&'static str, &'static str)> {
        Some((SCRIPT, "."))
    }

    fn may_do(&self) -> &'static str {
        "Runs with your user account. Its shell can read and write what you can, also outside the \
         folder of the work. What it asks you first is set in OpenCode’s configuration."
    }

    fn asks_link(&self) -> Option<&'static str> {
        Some("https://opencode.ai/docs/permissions")
    }

    fn install(&self) -> Option<&'static str> {
        Some("Install it from https://opencode.ai, then look again.")
    }

    fn instructions(&self) -> &'static [&'static str] {
        &["opencode.json", "opencode.jsonc", ".opencode"]
    }

    fn built_in(&self) -> Option<BuiltIn> {
        Some(BuiltIn {
            name: "opencode",
            command: &["opencode", "acp"],
            rank: 0,
            only_installed: None,
        })
    }
}
