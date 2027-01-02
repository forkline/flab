//! OpenCode, which speaks ACP by itself. What it has beyond ACP is written here. See
//! `docs/research/opencode.md`.

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use agent_client_protocol as acp;
use agent_client_protocol::v1::schema::InitializeResponse;
use flab_claude::ask_about_itself;
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use tokio::process::Command;

use super::{
    ADD_TO_TURN, BuiltIn, Check, Checking, Description, Harness, Holder, LONGEST_VERSION, Limit,
    ListCalls, ListSwitch, SAY_IF_WORKING, SHOW_AGENTS, STOP_AGENT, SigningIn, TAKE_BACK_ADDED,
    TELL_LIMITS, TELL_SUMMARIES, Theirs, is_summary, plan_in,
};
use crate::models::{self, ForPerson, shown};
use crate::record::Mode;
use crate::talk::{ContextUse, Tasks};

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
/// Its mark in `_meta` for a summary that takes the place of the conversation's history. It sends
/// that to a client that doesn't announce ACP's `session.compaction`, as records from before have
/// it.
const COMPACTION: &str = "opencode/compaction";
/// It adds something to the turn that is going on.
const STEERING: &str = "_session/steering";
/// The versions that Flab was tried with. See experiment 96.
const TRIED: [&str; 1] = ["2.6.6"];
/// How long a session waits for its engine to list Flab's operations. OpenCode 2.6.6 took 6.4 s to
/// connect them on a very busy machine, and a person who waits for a first answer waits too.
const TOOLS_LIMIT: Duration = Duration::from_secs(15);
/// After a wait, the engine still has to read what it was told.
const TOOLS_READ: Duration = Duration::from_millis(500);
/// How long each answer about itself may take. For two of them it starts a server of its own.
const ASK_LIMIT: Duration = Duration::from_secs(10);
/// As much of each of those answers is read.
const MOST_SAID: usize = 1 << 20;
/// Its tool that sets its list of tasks, which it calls experimental. As many calls of it are
/// remembered until they end.
const LIST_TOOL: &str = "todowrite";
const LIST_CALLS: usize = 8;
/// Its flags, with commas between them. `todo` switches that tool on, and `-todo` off. See
/// `docs/research/opencode.md`.
const FLAGS: &str = "OPENCODE_FLAGS";
/// What it says of its modes.
const BUILD: &str = "The default agent. Executes tools based on configured permissions.";
const PLAN: &str =
    "Read-only agent for exploring the codebase and planning work before implementation.";
/// Settings of its own that a person's environment can name.
const SETTINGS_FROM: [&str; 4] = [
    "OPENCODE_CONFIG",
    "OPENCODE_CONFIG_CONTENT",
    "OPENCODE_CONFIG_DIR",
    "OPENCODE_CLI_CONFIG_CONTENT",
];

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

    /// The two of its own that a person can choose. It says itself if their settings have others.
    fn before_it_is_heard(&self) -> ForPerson {
        let own = [("build", "Build", BUILD), ("plan", "Plan", PLAN)];
        let own = own.map(|(mode, name, does)| Mode {
            mode: mode.to_owned(),
            name: Some(name.to_owned()),
            description: Some(does.to_owned()),
            asks: None,
            paid: false,
        });
        ForPerson {
            mode: Some(models::full_access()),
            modes: models::with_full_access(own.to_vec()),
        }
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
        // Without what its subagents do, nobody would know that one has stopped.
        let why = "this OpenCode doesn't announce that it tells when a subagent stops";
        description.set(STOP_AGENT, tells.then_some(()).ok_or(why));
        // It isn't part of ACP, and what [`Self::question`] sends could mean something else to
        // another engine.
        let steering = about.meta.as_ref().and_then(|meta| meta.get("steering"));
        let steers = steering.is_some_and(|steering| steering["supported"] == true);
        let why = "this OpenCode can't be asked whether it still works";
        description.set(SAY_IF_WORKING, steers.then_some(()).ok_or(why));
        description.set(TELL_SUMMARIES, Ok(()));
        description.set(TELL_LIMITS, Ok(()));
        let why = "this OpenCode doesn't announce that it takes a message into a running turn";
        description.set(ADD_TO_TURN, steers.then_some(()).ok_or(why));
        let why = "OpenCode keeps an added message after “Stop”, and the model gets it with the next \
                   message";
        description.set(TAKE_BACK_ADDED, Err(why));
    }

    fn steering(&self) -> Option<&'static str> {
        Some(STEERING)
    }

    /// Closing the session of a subagent stops it. Those below it have to be closed first,
    /// because one that ends wakes it again. See experiment 96.
    fn stopping_agent(&self, _session: &str, agent: &str) -> Option<(&'static str, Value)> {
        Some(("session/close", json!({"sessionId": agent})))
    }

    /// Two things differ from ACP's way. A model can have exactly the size that OpenCode takes
    /// where it knows none, so that one is only said to be unsure. And no `usage_update` follows a
    /// summary before the next turn, so what was said before is too much by then.
    fn context_in(&self, update: &Value) -> Option<Option<ContextUse>> {
        if is_summary(update) || update["_meta"][COMPACTION]["status"] == "completed" {
            return Some(None);
        }
        (update["sessionUpdate"] == "usage_update").then(|| {
            let mut said = ContextUse::said(update)?;
            said.size_unsure = said.size == TAKEN_SIZE;
            Some(said)
        })
    }

    /// `errorName` says which one, and `retryAfterMs` is the provider's `retry-after`, if it sent
    /// one. Nothing comes before a limit is reached.
    fn limit_in(&self, error: &acp::Error) -> Option<Limit> {
        let data = error.data.as_ref()?;
        let name = data.get("errorName")?.as_str()?;
        let is_limit =
            name == "provider.quota" || (name.starts_with("provider.") && name.ends_with("-limit"));
        let wait = data.get("retryAfterMs").and_then(Value::as_i64);
        let wait = wait.filter(|wait| *wait > 0);
        let until = wait.and_then(|wait| {
            Timestamp::now()
                .checked_add(SignedDuration::from_millis(wait))
                .ok()
        });
        is_limit.then(|| Limit::until(until))
    }

    /// A flag in a variable, added to the person's own flags. Its settings could switch it on too,
    /// but what Flab passed there would take the place of all experimental settings of theirs. The
    /// flag wins over `experimental.todo: false` in their files, which Flab doesn't read.
    fn list_of_tasks(&self, theirs: Theirs) -> Option<ListSwitch> {
        let switch = |variables: Vec<(&'static str, String)>, gives| {
            Some(ListSwitch {
                of: self.id(),
                variables,
                gives,
            })
        };
        let flags = theirs(FLAGS).unwrap_or_default();
        let Some(flags) = flags.to_str() else {
            return switch(Vec::new(), Err("Flab can’t read your OPENCODE_FLAGS"));
        };
        let named = || flags.split(',').map(str::trim);
        if named().any(|one| one == "-todo") {
            let why = "your OPENCODE_FLAGS keeps its list of tasks off";
            return switch(Vec::new(), Err(why));
        }
        if named().any(|one| one == "todo") {
            return switch(Vec::new(), Ok(()));
        }
        let all = match flags.trim() {
            "" => "todo".to_owned(),
            theirs => format!("{theirs},todo"),
        };
        switch(vec![(FLAGS, all)], Ok(()))
    }

    /// It never sends `plan`. The list is the input of a call of its tool, and counts once that ran
    /// to its end: one that failed or that was refused changed nothing. Only the start of a call
    /// names the tool.
    fn tasks_in(&self, update: &Value, calls: &mut ListCalls) -> Option<Tasks> {
        let id = update["toolCallId"].as_str();
        let set = || Tasks::said(&update["rawInput"]["todos"]);
        match (update["sessionUpdate"].as_str(), id) {
            (Some("tool_call"), Some(id)) if update["name"] == LIST_TOOL => {
                if calls.len() >= LIST_CALLS {
                    calls.remove(0);
                }
                calls.push((id.to_owned(), set()));
                None
            }
            (Some("tool_call_update"), Some(id)) => {
                let at = calls.iter().position(|(one, _)| one == id)?;
                if let Some(said) = set() {
                    calls[at].1 = Some(said);
                }
                match update["status"].as_str() {
                    Some("completed") => calls.remove(at).1,
                    Some("failed") => {
                        calls.remove(at);
                        None
                    }
                    _ => None,
                }
            }
            _ => plan_in(update),
        }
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
        Some((STEERING, params))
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

    fn number(&self, tool: &str, field: &str, value: u64) -> Option<String> {
        match (tool, field) {
            ("shell", "timeout") => super::waits(value),
            ("read", _) => super::reads(field, value),
            _ => None,
        }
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

    /// The version alone. Who is signed in takes a server of its own, so it waits for a press.
    fn check(&self, command: &[String], folder: &Path) -> Option<Checking> {
        let program = command.first()?.clone();
        let folder = folder.to_owned();
        let name = self.known().name;
        Some(Box::pin(async move {
            let version = version(&program, &folder, ASK_LIMIT).await;
            Check::new(name, "opencode", version, &TRIED, None)
        }))
    }

    fn sign_in_on_press(&self, command: &[String], folder: &Path) -> Option<SigningIn> {
        let program = command.first()?.clone();
        // Who is signed in at another server isn't what the program on this computer says.
        if command.iter().any(|word| word.starts_with("--server")) {
            return None;
        }
        let folder = folder.to_owned();
        Some(Box::pin(async move {
            signed_in(&program, &folder, ASK_LIMIT).await
        }))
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

/// What the program prints, if it then ends well.
async fn printed(command: Command, folder: &Path, limit: Duration) -> Option<String> {
    let said = ask_about_itself(command, folder, limit, MOST_SAID).await?;
    said.status
        .success()
        .then(|| String::from_utf8_lossy(&said.out).into_owned())
}

/// It says `opencode v2.6.6`, and starts nothing for it. It is asked with the person's own
/// variables and settings, where a manager of versions before it looks up which one to run.
async fn version(program: &str, folder: &Path, limit: Duration) -> Option<String> {
    let mut command = Command::new(program);
    command.arg("--version");
    let said = printed(command, folder, limit).await?;
    let words = said.lines().next()?.split_whitespace();
    let mut words = words.map(|word| word.strip_prefix('v').unwrap_or(word));
    let version = words.find(|word| word.starts_with(|first: char| first.is_ascii_digit()));
    version.map(str::to_owned)
}

/// As long as one request of a copy may take, with the start of its server.
const COPY_LIMIT: Duration = Duration::from_secs(60);
/// As much as one answer to such a request can be.
const COPY_SAID: usize = 64 << 20;
/// As many messages are read at once while the place to cut is looked for, and as many times.
const PAGE: usize = 50;
const PAGES: usize = 400;

/// Copies a session, without the messages of the person from `before` on and what came after them,
/// and moves the copy into `folder`. ACP takes no message to cut at, and over it a copy stays in
/// the folder of the session: see `docs/decisions/0007-acp-for-engines.md#alternatives`. So each
/// request goes to a server of OpenCode that runs only for it and ends with it, on the same data.
///
/// `command` is the one of the engine, and `work` an empty folder, which takes the place of the
/// person's settings.
pub(crate) async fn fork(
    command: &[String],
    work: &Path,
    session: &str,
    before: Option<Timestamp>,
    folder: Option<&Path>,
) -> Result<String, String> {
    let acp = command.iter().position(|word| word == "acp");
    let other_server = command.iter().any(|word| word.starts_with("--server"));
    let (Some(acp), false) = (acp.filter(|at| *at > 0), other_server) else {
        return Err(
            "Flab can copy a session of OpenCode only where the engine's command is `opencode \
             acp`, without another server"
                .to_owned(),
        );
    };
    let server = Server {
        command: &command[..acp],
        work,
    };
    let cut = match before {
        Some(before) => server.cut(session, before).await?,
        None => None,
    };
    let body = match cut {
        Some(message) => json!({"before": message}),
        None => json!({}),
    };
    let path = format!("/api/session/{session}/fork");
    let forked = server.ask("POST", &path, Some(&body)).await?;
    let id = forked["data"]["id"].as_str();
    let id = id.filter(|id| plain(id));
    let id = id
        .ok_or("OpenCode didn't say what it called the copy")?
        .to_owned();
    if let Some(folder) = folder {
        let folder = folder
            .to_str()
            .ok_or("the folder's name can't be written down")?;
        let path = format!("/api/session/{id}/move");
        server
            .ask("POST", &path, Some(&json!({"directory": folder})))
            .await?;
    }
    Ok(id)
}

/// A word that can stand in a path of a request.
fn plain(id: &str) -> bool {
    let word = |byte: u8| byte.is_ascii_alphanumeric() || b"_-".contains(&byte);
    !id.is_empty() && id.len() <= 200 && id.bytes().all(word)
}

struct Server<'a> {
    command: &'a [String],
    work: &'a Path,
}

impl Server<'_> {
    async fn ask(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        let program = self
            .command
            .first()
            .ok_or("the engine's command is empty")?;
        let mut command = Command::new(program);
        command.args(&self.command[1..]);
        command.args(["api", "--standalone", method, path]);
        if let Some(body) = body {
            command.args(["--data", &body.to_string()]);
        }
        bare(&mut command, self.work);
        let said = ask_about_itself(command, self.work, COPY_LIMIT, COPY_SAID).await;
        let said = said.ok_or("OpenCode didn't answer, or not in time")?;
        let first = said
            .out
            .split(|byte| *byte == b'\n')
            .next()
            .unwrap_or_default();
        let value: Option<Value> = serde_json::from_slice(first).ok();
        if !said.status.success() {
            let why = value.as_ref().and_then(|value| value["message"].as_str());
            let why = why.unwrap_or("it ended with an error");
            return Err(format!("OpenCode didn't copy the session: {why}"));
        }
        // An answer without a body.
        if said.out.iter().all(u8::is_ascii_whitespace) {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&said.out)
            .or_else(|_| value.ok_or(()))
            .map_err(|()| "OpenCode's answer can't be read".to_owned())
    }

    /// The first message of the person from `before` on, if there is one.
    async fn cut(&self, session: &str, before: Timestamp) -> Result<Option<String>, String> {
        if !plain(session) {
            return Err("this session of OpenCode has a name that Flab doesn't take".to_owned());
        }
        // Both clocks are this computer's, and one is rounded.
        let from = before.as_millisecond().saturating_sub(2);
        let mut path = format!("/api/session/{session}/message?order=desc&limit={PAGE}");
        let mut found = None;
        for _ in 0..PAGES {
            let page = self.ask("GET", &path, None).await?;
            let all = page["data"].as_array();
            let all = all.ok_or("OpenCode's list of messages can't be read")?;
            for message in all.iter().filter(|message| message["type"] == "user") {
                let created = message["time"]["created"].as_i64();
                if created.is_none_or(|created| created < from) {
                    return Ok(found);
                }
                let id = message["id"].as_str().filter(|id| plain(id));
                found = id.map(str::to_owned);
            }
            let next = page["cursor"]["next"].as_str().filter(|next| plain(next));
            let (Some(next), false) = (next, all.is_empty()) else {
                return Ok(found);
            };
            path = format!("/api/session/{session}/message?limit={PAGE}&cursor={next}");
        }
        Err("the session is too long to look for the place".to_owned())
    }
}

/// Without its settings, because a server would load the plugins and start the MCP servers that
/// they name. What it was signed in with isn't part of them.
fn bare(command: &mut Command, folder: &Path) {
    command
        .env("XDG_CONFIG_HOME", folder)
        .env("OPENCODE_DISABLE_PROJECT_CONFIG", "1")
        .env("OPENCODE_DISABLE_MODELS_FETCH", "1")
        .env("OPENCODE_DISABLE_AUTOUPDATE", "1");
    for name in SETTINGS_FROM {
        command.env_remove(name);
    }
}

/// A question for which it starts a server. Its settings are left out, because that server would
/// load the plugins and start the MCP servers that they name. What it was signed in with isn't part
/// of them. See `docs/experiments/0131-what-opencode-says-about-itself.md`.
async fn without_settings(
    program: &str,
    folder: &Path,
    limit: Duration,
    args: &[&str],
) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    bare(&mut command, folder);
    printed(command, folder, limit).await
}

/// One of the services that it can be signed in to. The names that it prints of accounts and keys
/// aren't read.
#[derive(Deserialize)]
struct Integration {
    id: String,
    connections: Vec<Connection>,
    experimental: Option<Condition>,
}

#[derive(Deserialize)]
struct Connection {
    /// `env` for a key in a variable, `credential` for one that it keeps itself.
    #[serde(rename = "type")]
    kind: String,
    /// Only there if something is wrong, such as that one has to sign in again.
    status: Option<IgnoredAny>,
}

#[derive(Deserialize)]
struct Condition {
    status: Option<IgnoredAny>,
}

impl Integration {
    fn is_signed_in(&self) -> bool {
        let needs = self.experimental.as_ref();
        needs.is_none_or(|needs| needs.status.is_none())
            && self.connections.iter().any(|one| {
                matches!(one.kind.as_str(), "env" | "credential") && one.status.is_none()
            })
    }
}

/// Yes if it has a key or an account for a provider of models that it lists. Never no: it can have
/// models that need none, and providers whose key is in its settings, which it doesn't list here.
///
/// `--standalone` gives it a server of its own that ends with it. Without that, it would start one
/// that stays.
async fn signed_in(program: &str, folder: &Path, limit: Duration) -> Option<bool> {
    let listed = ["auth", "list", "--standalone", "--format", "json"];
    let said = without_settings(program, folder, limit, &listed).await?;
    let all: Vec<Integration> = serde_json::from_str(&said).ok()?;
    let with = all.into_iter().filter(Integration::is_signed_in);
    let with: HashSet<String> = with.map(|one| one.id).collect();
    if with.is_empty() {
        return None;
    }
    let models = ["models", "--standalone"];
    let models = without_settings(program, folder, limit, &models).await?;
    let mut providers = models.lines().filter_map(|line| line.split_once('/'));
    providers
        .any(|(provider, _)| with.contains(provider))
        .then_some(true)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::harness::{Trial, scripted};

    /// What `auth list` prints for one connection, with the name of an account.
    fn listed(connection: &str) -> String {
        format!(r#"[{{"id":"openai","name":"OpenAI","connections":[{connection}]}}]"#)
    }

    const KEY: &str = r#"{"type":"env","name":"OPENAI_API_KEY"}"#;
    const ACCOUNT: &str =
        r#"{"type":"credential","id":"c1","label":"ana@example.com","method":"oauth"}"#;

    /// A script that answers each of the three questions.
    fn says(version: &str, auth: &str, models: &str) -> String {
        format!("case \"$1\" in\n--version) {version};;\nauth) {auth};;\nmodels) {models};;\nesac")
    }

    fn print(text: &str) -> String {
        format!("printf '%s\\n' '{text}'")
    }

    async fn checked(body: &str) -> Check {
        let folder = tempfile::tempdir().unwrap();
        let command = [scripted(folder.path(), "opencode", body), "acp".to_owned()];
        OpenCode.check(&command, folder.path()).unwrap().await
    }

    /// What a press finds out.
    async fn pressed(body: &str) -> Option<bool> {
        let folder = tempfile::tempdir().unwrap();
        let command = [scripted(folder.path(), "opencode", body), "acp".to_owned()];
        OpenCode
            .sign_in_on_press(&command, folder.path())
            .unwrap()
            .await
    }

    /// What is added to the flags, and whether the session has the list, with these variables.
    fn switched(theirs: &[(&str, &str)]) -> (Option<String>, bool) {
        let read = |name: &str| {
            let one = theirs.iter().find(|(one, _)| *one == name);
            one.map(|(_, value)| std::ffi::OsString::from(value))
        };
        let mut switch = OpenCode.list_of_tasks(&read).unwrap();
        assert!(switch.variables.iter().all(|(name, _)| *name == FLAGS));
        let added = switch.variables.pop().map(|(_, value)| value);
        (added, switch.gives.is_ok())
    }

    #[test]
    fn its_list_of_tasks_is_a_flag_beside_the_persons_own() {
        for (theirs, added, gives) in [
            (None, Some("todo"), true),
            (Some(" "), Some("todo"), true),
            (
                Some("artifacts,-media_blob"),
                Some("artifacts,-media_blob,todo"),
                true,
            ),
            (Some("all"), Some("all,todo"), true),
            (Some("a, todo"), None, true),
            (Some("all,-todo"), None, false),
        ] {
            let flags: Vec<_> = theirs.map(|flags| (FLAGS, flags)).into_iter().collect();
            let expected = (added.map(str::to_owned), gives);
            assert_eq!(switched(&flags), expected, "{theirs:?}");
        }
    }

    #[test]
    fn its_list_counts_once_the_call_that_sets_it_ran_to_its_end() {
        let mut calls = ListCalls::new();
        let mut heard = |update: Value| OpenCode.tasks_in(&update, &mut calls);
        let begins = |id: &str, name: &str| {
            json!({"sessionUpdate": "tool_call", "toolCallId": id, "name": name,
                "title": name, "status": "pending", "rawInput": {}})
        };
        let then = |id: &str, status: &str, more: Value| {
            let mut update = json!({"sessionUpdate": "tool_call_update", "toolCallId": id,
                "status": status});
            for (name, value) in more.as_object().into_iter().flatten() {
                update[name] = value.clone();
            }
            update
        };
        let input = |todos: Value| json!({"rawInput": {"todos": todos}});
        let one = json!([{"content": "Read", "status": "completed"}]);

        assert_eq!(heard(begins("c1", "todowrite")), None);
        assert_eq!(heard(then("c1", "in_progress", input(one.clone()))), None);
        let done = then("c1", "completed", json!({"rawOutput": {}}));
        assert_eq!(heard(done.clone()), Tasks::said(&one));
        // It ended, so nothing more is said of it.
        assert_eq!(heard(done), None);

        // One that was refused, or failed, changed nothing.
        assert_eq!(heard(begins("c2", "todowrite")), None);
        assert_eq!(heard(then("c2", "in_progress", input(one.clone()))), None);
        assert_eq!(heard(then("c2", "failed", input(one.clone()))), None);

        // An empty list is one.
        assert_eq!(heard(begins("c1", "todowrite")), None);
        assert_eq!(heard(then("c1", "in_progress", input(json!([])))), None);
        assert_eq!(
            heard(then("c1", "completed", json!({}))),
            Some(Tasks::default())
        );

        // Another tool with such an input is none of it.
        assert_eq!(heard(begins("c3", "shop_todowrite")), None);
        assert_eq!(heard(then("c3", "completed", input(one.clone()))), None);
    }

    #[tokio::test]
    async fn a_key_for_a_provider_of_its_models_is_a_sign_in() {
        let version = print("opencode v2.6.6");
        let models = print("opencode/free\nopenai/one");
        for connection in [KEY, ACCOUNT] {
            let auth = print(&listed(connection));
            let body = says(&version, &auth, &models);
            assert_eq!(pressed(&body).await, Some(true), "{connection}");
            let check = checked(&body).await;
            assert_eq!(check.signed_in, None, "it takes a press");
            assert_eq!(check.version.as_deref(), Some("2.6.6"));
            assert_eq!(check.tried.state, Trial::Tried);
            assert_eq!(check.tried.versions, TRIED);
            let answer = serde_json::to_string(&check).unwrap();
            assert!(
                !answer.contains("ana@") && !answer.contains("OPENAI"),
                "{answer}"
            );
        }
    }

    #[tokio::test]
    async fn what_it_cant_surely_say_is_unknown_and_never_no() {
        let version = print("opencode v3.0.0");
        let models = print("opencode/free\nopenai/one");
        let stale = r#"{"type":"env","name":"K","status":{"status":"needs_auth","message":"m"}}"#;
        let key = print(&listed(KEY));
        for (case, auth, models) in [
            // Nobody is signed in, and its free models need nobody.
            ("none", print("[]"), models.clone()),
            (
                "an older one",
                "echo 'Unrecognized flag' >&2; exit 1".to_owned(),
                models.clone(),
            ),
            (
                "another form",
                print("OpenAI  ana@example.com"),
                models.clone(),
            ),
            ("needs a new sign-in", print(&listed(stale)), models.clone()),
            ("no models of it", key.clone(), print("opencode/free")),
            ("no list of models", key.clone(), "exit 1".to_owned()),
            ("far too much", "exec yes '['".to_owned(), models.clone()),
            (
                "far too many models",
                key.clone(),
                "exec yes openai/one".to_owned(),
            ),
        ] {
            let body = says(&version, &auth, &models);
            assert_eq!(pressed(&body).await, None, "{case}");
        }
        let check = checked(&says(&version, "exit 1", "exit 1")).await;
        assert_eq!(check.version.as_deref(), Some("3.0.0"));
        assert_eq!(check.tried.state, Trial::Other);
    }

    #[tokio::test]
    async fn a_program_that_fails_or_prints_far_too_much_has_no_version() {
        for body in ["echo 'opencode v2.6.6'; exit 3", "exec yes opencode v2.6.6"] {
            let check = checked(body).await;
            assert_eq!((check.version, pressed(body).await), (None, None), "{body}");
            assert_eq!(check.tried.state, Trial::Unknown);
        }
    }

    #[tokio::test]
    async fn strange_characters_in_a_version_are_cleaned() {
        let version = "printf 'opencode v9\\033[31m\\342\\200\\256.0\\n'";
        let check = checked(&says(version, "exit 1", "exit 1")).await;
        assert_eq!(check.version.as_deref(), Some("9 [31m.0"));
        assert_eq!(check.tried.state, Trial::Other);
    }

    #[tokio::test]
    async fn only_a_question_that_starts_a_server_leaves_the_settings_out() {
        let folder = tempfile::tempdir().unwrap();
        let work = folder.path().join("work");
        fs::create_dir(&work).unwrap();
        let noted = "{ echo \"$*\"; pwd; echo \"$XDG_CONFIG_HOME $OPENCODE_DISABLE_PROJECT_CONFIG\"; \
                     if read -r line || [ -t 0 ] || [ -t 1 ]; then echo input; fi; } \
                     > \"$(dirname \"$0\")/$1\"";
        let auth = print(&listed(KEY));
        let body = format!("{noted}\n{}", says("true", &auth, &print("openai/one")));
        let command = [scripted(folder.path(), "opencode", &body), "acp".to_owned()];
        let noted = |file: &str| {
            let noted = fs::read_to_string(folder.path().join(file)).unwrap();
            noted.lines().map(str::to_owned).collect::<Vec<_>>()
        };

        // Without a press, nothing that would start a server is asked.
        OpenCode.check(&command, &work).unwrap().await;
        assert!(!folder.path().join("auth").exists());
        assert!(!folder.path().join("models").exists());
        let signed_in = OpenCode.sign_in_on_press(&command, &work).unwrap().await;
        assert_eq!(signed_in, Some(true));

        let work = work.canonicalize().unwrap();
        let work = work.display().to_string();
        let var = |name| std::env::var(name).unwrap_or_default();
        let own = format!(
            "{} {}",
            var("XDG_CONFIG_HOME"),
            var("OPENCODE_DISABLE_PROJECT_CONFIG")
        );
        assert_eq!(noted("--version"), ["--version", &work, &own]);
        let none = format!("{work} 1");
        let listing = "auth list --standalone --format json";
        assert_eq!(noted("auth"), [listing, &work, &none]);
        assert_eq!(noted("models"), ["models --standalone", &work, &none]);

        // With another server, what this computer's program says doesn't count.
        let mut command = command.to_vec();
        command.push("--server=http://example.com".to_owned());
        assert!(OpenCode.sign_in_on_press(&command, folder.path()).is_none());
    }

    #[tokio::test]
    #[cfg(target_os = "linux")]
    async fn one_that_hangs_is_ended() {
        let folder = tempfile::tempdir().unwrap();
        let body = "echo $$ > \"$(dirname \"$0\")/$1\"; exec sleep 60";
        let program = scripted(folder.path(), "opencode", body);
        let limit = Duration::from_secs(1);
        let start = std::time::Instant::now();
        let answer = tokio::join!(
            version(&program, folder.path(), limit),
            signed_in(&program, folder.path(), limit)
        );
        assert_eq!(answer, (None, None));
        assert!(start.elapsed() < Duration::from_secs(20));
        for file in ["--version", "auth"] {
            let pid = fs::read_to_string(folder.path().join(file)).unwrap();
            assert!(!Path::new("/proc").join(pid.trim()).exists(), "{file}");
        }
    }
}
