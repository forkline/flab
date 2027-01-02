//! What the two sides say to each other. This has no processes and no pipes: what has to be sent
//! is collected, and the caller sends it.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::agents::{self, Agents};
use crate::ask::{self, Open};
use crate::lines::{Line, Top};
use crate::mcp::{Servers, Writing};
use crate::options::{BYPASS, Options};
use crate::tally::{self, Tally, Tokens};
use crate::tools;

/// The versions of Claude Code that this was tried with.
pub const TRIED: [&str; 1] = ["2.1.358"];

/// How many tool calls that didn't end are remembered.
const CALLS: usize = 1000;
/// How many kinds of things that were skipped are named.
const KINDS: usize = 50;
/// How many commands that a message can begin with are passed on, and how much of each text.
const COMMANDS: usize = 500;
const COMMAND: usize = 200;
const COMMAND_SAYS: usize = 500;
/// Under this in the `_meta` of a `usage_update`, the adapter says what its numbers are. One
/// without it is from a time when the size was the window of a model, which can be larger than what
/// the session has.
pub const CONTEXT_MARK: &str = "flab/context";
/// They are what Claude Code says of the session, and a size of 0 says that it isn't known.
pub const CONTEXT_OF_SESSION: &str = "session";
/// They are none: what Claude Code says comes after this, and until then what it said last holds.
pub const CONTEXT_FOLLOWS: &str = "follows";
/// Under this in the data of the error of a prompt, the adapter says that a limit was reached, with
/// `resetsAt` in seconds if `claude` named it.
pub const LIMIT: &str = "flab/limit";

/// Adds a message to the turn that runs. It isn't part of ACP. It takes what `session/prompt` takes,
/// with Flab's id of the message in `flab/message`, and answers at once with `outcome`: `injected`,
/// or `promptRequired` if there is no turn that could take it, and then nothing was passed on.
pub const STEER: &str = "_flab/steer";
/// Stops one subagent, and not the turn. It isn't part of ACP. It takes the session and `agentId`,
/// and is answered when `claude` answers. That isn't yet the end of the agent: a
/// `subagent_update` says that, as for every end.
pub const STOP_AGENT: &str = "_flab/stop_agent";
/// Under this in `_meta`, the adapter says what became of such a message: its id as `message`, and
/// `state`, which is `read` if the model got it in the turn that ran, `next` if Claude Code began a
/// turn of its own with it, and `taken_back` if it never read it. All come before the answer to the
/// prompt.
pub const STEERED: &str = "flab/steered";

/// How long `claude` may take to say that it has such a message once nothing of it works. Only a
/// version that never says it takes that long.
const SAYS_IT: Duration = Duration::from_secs(5);

/// The code of the answer to a prompt when `claude` can't be used any more. The runner sends
/// nothing more to an adapter that says so.
const ENDED: i32 = -32050;
/// A title that takes longer than this to come is left unsaid.
const TITLE_WITHIN: Duration = Duration::from_secs(20);
/// As many characters of the first message say what a title is asked for.
const ABOUT: usize = 2000;

/// `/clear` moves `claude` on to another session, and the next start would resume the one before,
/// with all that was cleared. So Flab doesn't pass it on, under any of its names.
const NO_CLEAR: &str = "Flab didn’t pass this on. After /clear, Claude Code would later bring back \
                        what you cleared. Begin a new conversation instead.";

fn clears(text: &str) -> bool {
    let first = text.split_whitespace().next();
    text.starts_with('/') && matches!(first, Some("/clear" | "/reset" | "/new"))
}

/// What a session needs a `claude` for.
pub struct Start {
    pub folder: PathBuf,
    pub session: String,
    pub resume: bool,
    /// The new session begins as a copy of this one.
    pub copy: Option<CopyOf>,
    /// A person can choose that it asks nothing. It doesn't begin so.
    pub may_ask_nothing: bool,
}

/// A session to copy, and the last message of it that the copy has. Without one, it has all.
#[derive(Debug, PartialEq)]
pub struct CopyOf {
    pub session: String,
    pub at: Option<String>,
}

/// Under this in `_meta`, a new session names the [`CopyOf`] to begin as.
pub const FORK: &str = "flab/fork";
/// Under this in `_meta` of an update, the adapter names the last message of the session, up to
/// which a copy can be taken later.
pub const POINT: &str = "flab/point";
/// Under this in `_meta`, a session that is opened says that it is a conversation of the person, who
/// can choose that `claude` asks nothing in it.
pub const MAY_ASK_NOTHING: &str = "flab/mayAskNothing";
/// Under this in `_meta`, the adapter says which mode the person's own settings name.
pub const OWN_MODE: &str = "flab/ownMode";

/// What became of a line.
#[derive(Default)]
pub struct Outcome {
    pub start: Option<Start>,
    /// `claude` can't be used, for this reason.
    pub broken: Option<String>,
}

struct Session {
    id: String,
    tally: Tally,
    /// The request that opens it, until `claude` said all that is needed.
    opening: Option<Value>,
    options: Options,
    servers: Servers,
    /// The folder that the runner gave it.
    place: PathBuf,
    /// The folder in which the main agent works, as far as it is sure.
    folder: Option<String>,
}

/// The end of a turn that waits until `claude` says that nothing works.
struct Held {
    /// Or what went wrong.
    reason: Result<&'static str, Failure>,
    tokens: Tokens,
}

struct Failure {
    why: String,
    /// A limit is why, with the time in seconds until which it counts, if `claude` named it.
    limit: Option<Option<u64>>,
}

/// A message that was added to the turn, as long as `claude` may still say something about it.
struct Added {
    /// The one that `claude` knows it by.
    uuid: String,
    /// Flab's id of it.
    message: String,
    /// `claude` said that it has it.
    known: bool,
    /// The model got it.
    started: bool,
    /// An answer ended since, so what it starts is a turn of its own.
    answered: bool,
}

/// What the runner wants said to `claude`.
struct Prompt {
    text: String,
    /// The person typed it. Otherwise others may have written some of it.
    typed: bool,
    /// The pictures of the message, as `claude` takes them.
    pictures: Vec<Value>,
}

/// The pictures of a prompt, as blocks of Claude's own API. Nothing if one of its parts claims to
/// be a picture and Claude takes no such one.
fn pictures(parts: &[Value]) -> Option<Vec<Value>> {
    let pictures = parts.iter().filter(|part| part["type"] == "image");
    let block = |part: &Value| {
        let kind = part["mimeType"].as_str()?;
        let taken = ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(&kind);
        let data = part["data"]
            .as_str()
            .filter(|data| taken && !data.is_empty())?;
        let source = json!({"type": "base64", "media_type": kind, "data": data});
        Some(json!({"type": "image", "source": source}))
    };
    pictures.map(block).collect()
}

/// Something that the runner wants set, until `claude` answered.
struct Setting {
    request: Value,
    name: String,
    value: String,
    /// An answer about the context was on its way, and is thrown away.
    asked_context: bool,
}

/// The title of a new session, which `claude` is asked for along with its first message. It asks a
/// model, without tools, also while a turn runs. See
/// `docs/experiments/0170-a-title-while-the-first-turn-runs.md`.
#[derive(Default)]
enum Naming {
    /// None is asked for: the session was resumed, there is no person who reads it, or it was asked.
    #[default]
    Nothing,
    /// No message with words went to `claude` yet.
    Waits,
    /// When it was asked. With the words still there, it can be asked once more.
    Asked(Instant, Option<String>),
    /// None came with the message, as at a limit of the account. Once more after an answer.
    Again(String),
}

#[derive(Default)]
pub struct Adapter {
    pub to_client: Vec<Value>,
    pub to_claude: Vec<Value>,
    session: Option<Session>,
    /// The request of the turn that runs.
    prompt: Option<Value>,
    cancelled: bool,
    /// The message whose words arrive in pieces, and whether any did.
    message: Option<(String, bool)>,
    /// Tool calls that didn't end, with the tool of each, and the list of tasks that it sets.
    calls: VecDeque<(String, String, Option<Value>)>,
    /// The client can show forms.
    forms: bool,
    /// The client can show subagents.
    shows_agents: bool,
    agents: Agents,
    /// Whose words and tool calls are handled, if not the main agent's.
    speaker: Option<String>,
    /// `claude` says when it works and when not.
    says_state: bool,
    /// It said last that nothing of it works.
    idle: bool,
    /// How the turn ended, while agents in the background still work.
    held: Option<Held>,
    added: Vec<Added>,
    /// `claude` answered the "Stop" of this turn.
    interrupted: bool,
    /// When to wait no longer for what `claude` says of a message that was added.
    gives_up: Option<Instant>,
    /// What a message can begin with after a `/`, as `claude` listed it.
    names: Vec<Value>,
    /// The same names, all of them and in small letters.
    commands_known: HashSet<String>,
    /// The commands that run in the background.
    commands: Vec<String>,
    /// A message that waits until Claude Code has ended what it does by itself.
    queued: Option<Prompt>,
    /// What was last told to run on.
    told_running: Value,
    /// What the runner was asked and didn't answer yet.
    open: Vec<Open>,
    /// How often it was asked.
    asked: u64,
    setting: Option<Setting>,
    /// The mode that the person's yes to the end of plan mode sets, until `claude` is in it or the
    /// turn ends.
    after_plan: Option<String>,
    /// `claude` is told to go back to the mode of the session.
    goes_back: bool,
    /// What the client waits for an answer to, by the id of the `stop_task` that `claude` got.
    stopping: BTreeMap<String, Value>,
    stops: u64,
    naming: Naming,
    /// When the limit that `claude` said is reached counts until, if it said a time. `None` while
    /// it said of none that it is reached.
    limit: Option<Option<u64>>,
    /// The model of the latest answer. Plan mode can use another than the one that was set.
    answering: String,
    /// The latest message of the main agent, until a turn's end says it.
    point: Option<String>,
    /// What the session cost so far, as of the latest turn.
    cost: f64,
    /// The question about the context whose answer still counts.
    context_asked: Option<String>,
    /// How often it was asked.
    contexts: u64,
    skipped: BTreeMap<String, u64>,
    pub version: Option<String>,
    writing: Writing,
}

/// Not longer than `longest` characters, with "…" where the rest was.
fn beginning(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.to_owned();
    }
    text.chars().take(longest - 1).chain(['…']).collect()
}

/// A `/name` that stands alone anywhere in a message gives Claude Code the person's leave to run a
/// skill that only they may start. With a sign attached it doesn't, so it gets backticks.
fn without_leave(text: &str, names: &HashSet<String>) -> String {
    // What JavaScript takes for a space too.
    let ends = |c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}';
    let words = text.split_inclusive(ends).map(|one| {
        let word = one.trim_end_matches(ends);
        let name = word.strip_prefix('/').map(str::to_lowercase);
        if name.is_some_and(|name| names.contains(&name)) {
            format!("`{word}`{}", &one[word.len()..])
        } else {
            one.to_owned()
        }
    });
    words.collect()
}

/// The id of the request that asks `claude` about itself.
const HELLO: &str = "flab-initialize";
/// The id of the request that asks it what it uses.
const SETTINGS: &str = "flab-settings";
/// The id of the request that sets something.
const SET: &str = "flab-set";
/// The id of the request that takes back a mode which nobody chose.
const GO_BACK: &str = "flab-go-back";
/// Of `stop_task`, with a number after it.
const STOP_TASK: &str = "flab-stop";
/// What the ids of the requests that ask how full the context is begin with.
const CONTEXT: &str = "flab-context";
/// The ids of the requests about MCP servers.
const SERVERS: &str = "flab-servers";
const STATUS: &str = "flab-status";
const TITLE: &str = "flab-title";

impl Adapter {
    pub fn new(writing: Writing) -> Self {
        Self {
            writing,
            ..Self::default()
        }
    }

    /// A line from the runner.
    pub fn client_line(&mut self, line: &Line) -> Outcome {
        let message = match line {
            Line::Whole(line) => serde_json::from_slice::<Value>(line).ok(),
            _ => None,
        };
        let Some(message) = message else {
            self.skip("a line from the client that can't be read");
            return Outcome::default();
        };
        let id = message["id"].clone();
        let params = &message["params"];
        let mut outcome = Outcome::default();
        match message["method"].as_str() {
            Some("initialize") => {
                self.forms = params["clientCapabilities"]["elicitation"]["form"].is_object();
                self.shows_agents = params["clientCapabilities"]["subagents"].is_object();
                self.reply(
                    &id,
                    json!({
                        "protocolVersion": 1,
                        "agentCapabilities":
                            {"loadSession": true, "promptCapabilities": {"image": true}},
                        "agentInfo":
                            {"name": "flab claude-acp", "version": env!("CARGO_PKG_VERSION")},
                    }),
                );
            }
            Some(method @ ("session/new" | "session/load")) => {
                match self.open(method == "session/load", params) {
                    Ok(start) => {
                        let session = self.session.as_mut().expect("it was just opened");
                        session.opening = Some(id);
                        self.control(HELLO, json!({"subtype": "initialize", "hooks": null}));
                        outcome.start = Some(start);
                    }
                    Err(why) => self.refuse(&id, -32602, &why),
                }
            }
            Some("session/prompt") => self.prompt(id, params),
            Some(STEER) => self.steer(&id, params),
            Some(STOP_AGENT) => self.stop_agent(id, params),
            Some("session/set_config_option") => self.set(id, params),
            Some("session/cancel") => self.cancel(),
            Some(_) if !id.is_null() => self.refuse(&id, -32601, "this adapter doesn't do that"),
            Some(_) => {}
            None => self.answered(&id, &message),
        }
        outcome
    }

    fn open(&mut self, resume: bool, params: &Value) -> Result<Start, String> {
        if self.session.is_some() {
            return Err("there is one session for each process".into());
        }
        let folder = params["cwd"].as_str().map(PathBuf::from);
        let folder = folder.filter(|folder| folder.is_absolute());
        let folder = folder.ok_or("the folder is missing")?;
        // Each becomes an argument of `claude`, and a session's id also the name of a file.
        let uuid = |value: &Value| {
            let id = value.as_str().filter(|id| is_uuid(id));
            id.map(str::to_owned)
                .ok_or("Claude Code has no session or message with such an id")
        };
        let session = if resume {
            uuid(&params["sessionId"])?
        } else {
            new_uuid()?
        };
        let wanted = &params["_meta"][FORK];
        let copy = if resume || wanted.is_null() {
            None
        } else {
            let at = &wanted["at"];
            Some(CopyOf {
                session: uuid(&wanted["from"])?,
                at: (!at.is_null()).then(|| uuid(at)).transpose()?,
            })
        };
        let resumed = resume || copy.is_some();
        let may_ask_nothing = params["_meta"][MAY_ASK_NOTHING] == true;
        // Flab's own folder of the run or conversation.
        let kept = std::env::var_os("FLAB_RUN_DIR").map(PathBuf::from);
        let file = |session: &str| kept.as_ref().map(|dir| dir.join(tally::file_of(session)));
        let tally = match &copy {
            Some(copy) => Tally::of_copy(file(&session), file(&copy.session)),
            None => Tally::new(file(&session), resume),
        };
        // Only a client that shows forms has a person before it. A run has none.
        if !resumed && self.forms {
            self.naming = Naming::Waits;
        }
        self.session = Some(Session {
            id: session.clone(),
            tally,
            opening: None,
            place: folder.clone(),
            folder: None,
            options: Options::of(
                resumed || params["_meta"]["flab/hadMode"] == true,
                may_ask_nothing,
            ),
            // The same for each process of a session, or its history would name other tools and
            // none of it would still be cached.
            servers: Servers::given(&params["mcpServers"], &session[..8], self.writing),
        });
        Ok(Start {
            folder,
            session,
            resume,
            copy,
            may_ask_nothing,
        })
    }

    /// `claude` ended before it said a word, so it starts once more, and this time it may not ask
    /// nothing. `false` if it is too late for that.
    pub fn starts_as_ever(&mut self) -> bool {
        if !self.is_opening() || self.version.is_some() {
            return false;
        }
        let session = self.session.as_mut().expect("it is opening");
        session.options.asks_as_ever();
        self.to_claude.clear();
        self.control(HELLO, json!({"subtype": "initialize", "hooks": null}));
        true
    }

    /// What the runner wants said, or why it can't be.
    fn read_prompt(&self, params: &Value) -> Result<Option<Prompt>, &'static str> {
        let parts = params["prompt"].as_array();
        let text = parts.map(|parts| {
            let texts = parts.iter().filter_map(|part| part["text"].as_str());
            texts.collect::<Vec<_>>().join("\n")
        });
        let pictures = pictures(parts.map_or(&[], Vec::as_slice));
        let pictures = pictures.ok_or("Claude Code takes no such picture")?;
        let is_ours = self
            .session
            .as_ref()
            .is_some_and(|session| params["sessionId"] == *session.id);
        Ok(text.filter(|_| is_ours).map(|text| Prompt {
            text,
            typed: params["_meta"]["flab/typed"] == true,
            pictures,
        }))
    }

    fn prompt(&mut self, id: Value, params: &Value) {
        let prompt = match self.read_prompt(params) {
            Ok(prompt) => prompt,
            Err(why) => return self.refuse(&id, -32602, why),
        };
        match prompt {
            Some(prompt) if self.prompt.is_none() => {
                self.prompt = Some(id);
                self.cancelled = false;
                self.interrupted = false;
                self.held = None;
                if prompt.typed && clears(&prompt.text) {
                    self.words("agent_message_chunk", None, NO_CLEAR);
                    self.end_turn(Ok(json!({"stopReason": "end_turn"})));
                // A message into a turn that Claude Code began would share its result.
                } else if self.says_state && !self.idle {
                    self.queued = Some(prompt);
                    self.tell_queued(true);
                    self.tell_running();
                } else {
                    self.send(prompt);
                }
            }
            _ => self.refuse(&id, -32602, "there is no such session, or it is busy"),
        }
    }

    /// See [`STOP_AGENT`]. `claude` says yes also to a task that it doesn't have, so only one that
    /// is known to work is passed on.
    fn stop_agent(&mut self, id: Value, params: &Value) {
        let session = self.session.as_ref();
        if session.is_none_or(|session| params["sessionId"] != session.id.as_str()) {
            return self.refuse(&id, -32602, "there is no such session");
        }
        let agent = params["agentId"].as_str().unwrap_or_default();
        if !self.agents.works(agent) {
            return self.refuse(&id, -32602, "no agent with this id is at work");
        }
        self.stops += 1;
        let ours = format!("{STOP_TASK}-{}", self.stops);
        self.stopping.insert(ours.clone(), id);
        self.control(&ours, json!({"subtype": "stop_task", "task_id": agent}));
    }

    /// See [`STEER`]. Claude Code passes it on between two steps of the model. One that comes while
    /// the model writes its answer begins a turn of its own after that, with a `result` of its own,
    /// and the prompt stays open for both. See
    /// `docs/experiments/0097-what-claude-code-can-do-beyond-a-turn.md`.
    fn steer(&mut self, id: &Value, params: &Value) {
        let prompt = match self.read_prompt(params) {
            Ok(Some(prompt)) => prompt,
            Ok(None) => return self.refuse(id, -32602, "there is no such session"),
            Err(why) => return self.refuse(id, -32602, why),
        };
        // Without its states, nobody would know when the turn with this message is over. And what
        // begins with a `/` can be a command, which Claude Code doesn't run inside a turn.
        let runs = self.prompt.is_some() && self.queued.is_none() && !self.cancelled;
        let is_command = prompt.typed && prompt.text.starts_with('/');
        let uuid = new_uuid().ok();
        let uuid = uuid.filter(|_| runs && self.says_state && !is_command);
        let Some(uuid) = uuid else {
            return self.reply(id, json!({"outcome": "promptRequired"}));
        };
        let mut message = self.words_of(prompt);
        message["uuid"] = uuid.as_str().into();
        self.to_claude.push(message);
        self.added.push(Added {
            uuid,
            message: tools::cut(
                params["_meta"]["flab/message"].as_str().unwrap_or_default(),
                200,
            ),
            known: false,
            started: false,
            answered: self.held.is_some(),
        });
        // Nothing of it worked already, so it may not have seen this one before it said so.
        if self.idle {
            self.gives_up = Some(Instant::now() + SAYS_IT);
        }
        self.reply(id, json!({"outcome": "injected"}));
    }

    /// What `claude` says of a message that came with a `uuid`.
    fn lifecycle(&mut self, message: &Value) {
        let known = self
            .added
            .iter()
            .position(|one| message["command_uuid"] == *one.uuid);
        let Some(at) = known else { return };
        self.added[at].known = true;
        match message["state"].as_str() {
            Some("started") if !self.added[at].started => {
                self.added[at].started = true;
                let state = if self.added[at].answered {
                    "next"
                } else {
                    "read"
                };
                let message = self.added[at].message.clone();
                self.tell_added(&message, state);
            }
            Some("cancelled") => {
                let one = self.added.remove(at);
                if !one.started {
                    self.tell_added(&one.message, "taken_back");
                }
            }
            _ => {}
        }
    }

    /// After "Stop", with the messages that `claude` keeps all the same.
    fn took_back(&mut self, still: &Value) {
        let still = still.as_array().map_or(&[][..], Vec::as_slice);
        let stays = |one: &Added| one.started || still.iter().any(|id| *id == *one.uuid);
        let (stay, back) = self.added.drain(..).partition(stays);
        self.added = stay;
        for one in back {
            self.tell_added(&one.message, "taken_back");
        }
    }

    fn tell_added(&mut self, message: &str, state: &str) {
        let speaker = self.speaker.take();
        let said = json!({"message": message, "state": state});
        self.update(json!({"sessionUpdate": "session_info_update", "_meta": {STEERED: said}}));
        self.speaker = speaker;
    }

    /// Whether a message that was added is still to come to the model.
    fn adds(&self) -> bool {
        self.added.iter().any(|one| !one.started)
    }

    fn send(&mut self, prompt: Prompt) {
        self.idle = false;
        let about = self.what_a_title_is_of(&prompt);
        let message = self.words_of(prompt);
        self.to_claude.push(message);
        // Right behind it, so that a long first turn has its title while it works.
        if let Some(about) = about {
            self.ask_title(about.clone(), Some(about));
        }
    }

    /// Only in what the person typed, a `/name` at the start is a command, and an `@path` puts a
    /// file into the message. Claude Code leaves both alone with `client_composed`.
    fn words_of(&self, prompt: Prompt) -> Value {
        let Prompt {
            text,
            typed,
            pictures,
        } = prompt;
        let text = if typed {
            text
        } else {
            without_leave(&text, &self.commands_known)
        };
        // The words come first, so that a command of the person's stays at the start. Claude takes
        // no empty text beside a picture.
        let words = !text.is_empty() || pictures.is_empty();
        let words = words.then(|| json!({"type": "text", "text": text}));
        let content: Vec<_> = words.into_iter().chain(pictures).collect();
        let mut message = json!({
            "type": "user", "session_id": "", "parent_tool_use_id": null,
            "message": {"role": "user", "content": content},
        });
        if !typed {
            message["client_composed"] = true.into();
        }
        message
    }

    fn set(&mut self, id: Value, params: &Value) {
        let (name, value) = (params["configId"].as_str(), params["value"].as_str());
        let request = name.zip(value);
        let request = request.and_then(|(name, value)| Options::request(name, value));
        let (Some(request), Some(name), Some(value), true, None) =
            (request, name, value, self.session.is_some(), &self.setting)
        else {
            return self.refuse(&id, -32602, "this can't be set now");
        };
        // What was asked about the context is of the model before.
        let asked_context = name == "model" && self.context_asked.take().is_some();
        self.setting = Some(Setting {
            asked_context,
            request: id,
            name: name.to_owned(),
            value: value.to_owned(),
        });
        self.control(SET, request);
    }

    fn control(&mut self, id: &str, request: Value) {
        self.to_claude
            .push(json!({"type": "control_request", "request_id": id, "request": request}));
    }

    /// Interrupts the turn that runs, if one does.
    pub fn cancel(&mut self) {
        if self.queued.take().is_some() {
            // Claude Code goes on by itself, which the runner has to hear before the answer, so
            // that it ends the engine.
            let prompt = self.prompt.take();
            self.tell_running();
            if let Some(id) = prompt {
                let why = "Your message wasn't sent: Claude Code still went on by itself when you \
                           stopped it";
                self.refuse(&id, -32603, why);
            }
            return;
        }
        if self.prompt.is_some() && !self.cancelled {
            self.cancelled = true;
            // Otherwise a message that was added would still begin a turn.
            let interrupt = json!({"subtype": "interrupt", "cancel_queued": true});
            self.control("flab-interrupt", interrupt);
        }
    }

    /// An answer to something that the adapter asked the runner.
    fn answered(&mut self, id: &Value, message: &Value) {
        let known = self.open.iter().position(|open| *id == *open.ours);
        let Some(known) = known else {
            return self.skip("an answer to a question that nobody asked");
        };
        let open = self.open.remove(known);
        let response = open.answer(&message["result"]);
        if let Some(mode) = open
            .after_plan()
            .filter(|_| response["behavior"] == "allow")
        {
            self.after_plan = Some(mode.to_owned());
        }
        self.respond(&open.theirs.into(), &response);
        self.answered_agent(open.agent);
    }

    /// An agent that has no question open any more works on.
    fn answered_agent(&mut self, agent: Option<String>) {
        let Some(agent) = agent else { return };
        let asks = self
            .open
            .iter()
            .any(|open| open.agent.as_ref() == Some(&agent));
        if !asks && self.agents.works(&agent) {
            let update = self.agents.set(&agent, agents::State::Running);
            self.tell(update);
        }
    }

    fn tell(&mut self, update: Option<agents::Update>) {
        if let Some(update) = update
            && self.shows_agents
        {
            self.update_of(&update.session, update.update);
        }
    }

    /// A line from `claude`.
    pub fn claude_line(&mut self, line: Line) -> Outcome {
        let mut outcome = Outcome::default();
        let line = match line {
            Line::Whole(line) => line,
            Line::TooLong(top) => {
                self.unreadable("a line that is too long", &top, &mut outcome);
                return outcome;
            }
            Line::Cut => {
                self.skip("a line that was cut short");
                return outcome;
            }
        };
        let Ok(message) = serde_json::from_slice::<Value>(&line) else {
            self.unreadable("a line that isn't JSON", &Top::of(&line), &mut outcome);
            return outcome;
        };
        let kind = message["type"].as_str().unwrap_or_default();
        if !message["parent_tool_use_id"].is_null() && matches!(kind, "assistant" | "user") {
            self.below(kind, &message);
            return outcome;
        }
        match kind {
            // What a subagent says comes whole too.
            "stream_event" if message["parent_tool_use_id"].is_null() => {
                self.stream(&message["event"]);
            }
            "assistant" => {
                self.is_at(&message);
                self.assistant(&message["message"]);
            }
            "user" => {
                self.is_at(&message);
                self.tool_results(&message);
            }
            "result" => self.result(&message, &mut outcome),
            "control_request" => self.asked(&message),
            "control_response" => self.response(&message["response"], &mut outcome),
            "control_cancel_request" => self.cancelled_by_claude(&message),
            "system" => self.system(&message),
            "rate_limit_event" => self.limit_said(&message["rate_limit_info"]),
            "command_lifecycle" => self.lifecycle(&message),
            "stream_event" | "keep_alive" => {}
            other => self.skip(&format!("a message of the kind {other:?}")),
        }
        outcome
    }

    /// Keeps the name of the latest message of the main agent.
    fn is_at(&mut self, message: &Value) {
        if let Some(id) = message["uuid"].as_str().filter(|id| is_uuid(id)) {
            self.point = Some(id.to_owned());
        }
    }

    /// What a subagent says and does, under its own session.
    fn below(&mut self, kind: &str, message: &Value) {
        if !self.shows_agents {
            return;
        }
        let Some(speaker) = self.agents.speaker(message).map(str::to_owned) else {
            return self.skip("words of an agent that nobody announced");
        };
        self.speaker = Some(speaker);
        match kind {
            "assistant" => self.assistant(&message["message"]),
            _ => self.tool_results(message),
        }
        self.speaker = None;
    }

    /// A request that can't be read is still refused, so that `claude` doesn't wait for ever, and
    /// a result that can't be read still ends the turn.
    fn unreadable(&mut self, what: &str, top: &Top, outcome: &mut Outcome) {
        self.skip(what);
        match (top.kind.as_deref(), &top.request_id) {
            (Some("control_request"), Some(id)) => {
                self.deny(&id.as_str().into(), "Flab can't read this request.");
            }
            (Some("result"), _) => {
                let why = "Claude Code ended the turn with a line that Flab can't read";
                self.end_turn(Err(why.into()));
                outcome.broken = Some(why.into());
            }
            _ => {}
        }
    }

    fn stream(&mut self, event: &Value) {
        match event["type"].as_str() {
            Some("message_start") => {
                let message = &event["message"];
                let id = message["id"].as_str().unwrap_or_default();
                self.message = Some((tools::cut(id, 200), false));
                if let Some(model) = message["model"].as_str() {
                    self.answered_by(tools::cut(model, 200));
                }
            }
            Some("content_block_delta") => {
                let delta = &event["delta"];
                let (kind, text) = match delta["type"].as_str() {
                    Some("text_delta") => ("agent_message_chunk", &delta["text"]),
                    Some("thinking_delta") => ("agent_thought_chunk", &delta["thinking"]),
                    _ => return,
                };
                let text = text.as_str().filter(|text| !text.is_empty());
                if let Some(text) = text.map(str::to_owned) {
                    let id = self.message.as_mut().map(|(id, any)| {
                        *any |= kind == "agent_message_chunk";
                        id.clone()
                    });
                    self.words(kind, id.as_deref(), &text);
                }
            }
            _ => {}
        }
    }

    fn words(&mut self, kind: &str, message: Option<&str>, text: &str) {
        let mut update = json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}});
        if let Some(message) = message {
            update["messageId"] = message.into();
        }
        self.update(update);
    }

    fn system(&mut self, message: &Value) {
        let main = self.session.as_ref().map(|session| session.id.as_str());
        let Some(main) = main else { return };
        match message["subtype"].as_str() {
            Some("task_started") => {
                let update = self.agents.started(message, main);
                return self.tell(update);
            }
            Some("task_notification") => {
                let update = self.agents.ended(&message["task_id"], &message["status"]);
                return self.tell(update);
            }
            Some("task_updated") => {
                let status = &message["patch"]["status"];
                let update = self.agents.ended(&message["task_id"], status);
                return self.tell(update);
            }
            Some("session_state_changed") => return self.state_now(&message["state"]),
            Some("background_tasks_changed") => return self.background(&message["tasks"]),
            // Also in the middle of a turn, and what was said of the context is of before.
            Some("compact_boundary") if message["parent_tool_use_id"].is_null() => {
                self.context_asked = None;
                self.speaker = None;
                // ACP's way to say that what is remembered was shortened.
                let id = tools::cut(message["uuid"].as_str().unwrap_or("summary"), 100);
                self.update(json!({
                    "sessionUpdate": "compaction_update", "compactionId": id, "status": "completed",
                }));
                return self.usage(0, 0, CONTEXT_OF_SESSION);
            }
            _ => {}
        }
        if let Some(session) = &mut self.session
            && message["subtype"] == "init"
        {
            let cwd = message["cwd"].as_str().filter(|cwd| !cwd.is_empty());
            session.folder = cwd.map(str::to_owned);
        }
        // Anything but `none` is an API key, in whatever way Claude Code got it.
        if let Some(source) = message["apiKeySource"].as_str()
            && let Some(session) = &mut self.session
            && session.options.paid != (source != "none")
        {
            session.options.paid = source != "none";
            if session.opening.is_none() {
                self.options_changed(None);
            }
        }
        self.mode_now(&message["permissionMode"]);
    }

    /// What `claude` says of the limits of a subscription. Only the latest counts: one that is
    /// reached ends the turn, and that turn says it.
    fn limit_said(&mut self, info: &Value) {
        self.limit = (info["status"] == "rejected").then(|| info["resetsAt"].as_u64());
    }

    fn state_now(&mut self, state: &Value) {
        self.says_state = true;
        self.idle = state == "idle";
        if !self.idle {
            return self.tell_running();
        }
        if let Some(prompt) = self.queued.take() {
            self.tell_queued(false);
            self.send(prompt);
            return self.tell_running();
        }
        for update in self.agents.lose() {
            self.tell(Some(update));
        }
        self.added.retain(|one| !one.started);
        if !self.adds() {
            self.release();
        } else if self.added.iter().all(|one| !one.known) {
            // It says this before it has read the message, and goes on then.
            self.gives_up = Some(Instant::now() + SAYS_IT);
        }
        self.tell_running();
    }

    /// Nothing works any more.
    fn release(&mut self) {
        self.gives_up = None;
        if let Some(held) = self.held.take() {
            self.finish(held);
        }
    }

    /// From `background_tasks_changed`, which has all of them each time. Agents are on the map.
    fn background(&mut self, tasks: &Value) {
        let tasks = tasks.as_array().into_iter().flatten();
        let commands = tasks.filter_map(|task| {
            let kind = task["task_type"].as_str().unwrap_or_default();
            let id = task["task_id"].as_str()?;
            if kind.ends_with("_agent") || self.agents.works(id) {
                return None;
            }
            let what = task["description"].as_str().unwrap_or("a command");
            Some(tools::cut(what, 200))
        });
        self.commands = commands.take(20).collect();
        self.tell_running();
    }

    /// Says whether the message of the open prompt still waits here. If the adapter is gone before
    /// its answer is read, the runner knows from this that `claude` never got the message.
    fn tell_queued(&mut self, queued: bool) {
        self.speaker = None;
        self.update(
            json!({"sessionUpdate": "session_info_update", "_meta": {"flab/queued": queued}}),
        );
    }

    /// Says what runs that no prompt waits for.
    fn tell_running(&mut self) {
        let commands = &self.commands;
        let by_itself = self.says_state && !self.idle && self.prompt.is_none();
        let running = json!({"by_itself": by_itself, "commands": commands});
        let nothing = !by_itself && commands.is_empty();
        if running == self.told_running || (self.told_running.is_null() && nothing) {
            return;
        }
        self.told_running = running.clone();
        self.speaker = None;
        self.update(
            json!({"sessionUpdate": "session_info_update", "_meta": {"flab/running": running}}),
        );
    }

    /// Answers the prompt with how the turn ended.
    fn finish(&mut self, held: Held) {
        let Held { reason, tokens } = held;
        let reason = match reason {
            Ok(reason) => reason,
            Err(failure) => return self.end_failed(failure),
        };
        let usage = json!({
            "inputTokens": tokens.input, "outputTokens": tokens.output, "totalTokens": tokens.total,
        });
        let mut result = json!({"stopReason": reason, "usage": usage});
        if self.idle {
            // Nothing works any more, so the runner needn't wait to see whether something does.
            result["_meta"] = json!({"flab/settled": true});
        }
        self.end_turn(Ok(result));
    }

    /// The mode can change without Flab, such as when plan mode is left. But only the person lets
    /// `claude` ask nothing: a hook of the project can set that mode too, while a question is open.
    fn mode_now(&mut self, mode: &Value) {
        let Some(session) = &mut self.session else {
            return;
        };
        let opening = session.opening.is_some();
        match mode.as_str() {
            Some(mode) if !opening && mode != session.options.mode => {
                let allowed = self.after_plan.take().is_some_and(|after| after == mode);
                let set = self.setting.as_ref();
                let set = set.is_some_and(|one| one.name == "mode" && one.value == mode);
                if mode == BYPASS && !allowed && !set {
                    let back = match session.options.mode.as_str() {
                        // The plan is over for `claude`, so it can't go back there.
                        "plan" => "default",
                        mode => mode,
                    };
                    if !std::mem::replace(&mut self.goes_back, true) {
                        eprintln!(
                            "flab claude-acp: something set the mode {BYPASS}, and not the person: back to {back}"
                        );
                        let request = Options::request("mode", back).expect("there is such a one");
                        self.control(GO_BACK, request);
                    }
                    return;
                }
                session.options.now_in(tools::cut(mode, 100));
                self.options_changed(None);
            }
            _ => {}
        }
    }

    fn answered_by(&mut self, model: String) {
        if model != self.answering {
            // What was said and asked about the context is of the model before. The first answer of
            // a process says nothing about which one that was.
            self.context_asked = None;
            let is_another = !self.answering.is_empty();
            self.answering.clone_from(&model);
            self.options_changed(Some(model));
            if is_another {
                self.usage(0, 0, CONTEXT_OF_SESSION);
            }
        }
    }

    /// For the record.
    fn options_changed(&mut self, model: Option<String>) {
        let Some(session) = &self.session else { return };
        let options = session.options.list();
        warn_of(&session.options);
        let mut update = json!({"sessionUpdate": "config_option_update", "configOptions": options});
        if let Some(model) = model {
            update["_meta"] = json!({"flab/answeredBy": model});
        }
        self.update(update);
    }

    fn assistant(&mut self, message: &Value) {
        let id = message["id"].as_str().unwrap_or_default();
        let streamed =
            self.speaker.is_none() && matches!(&self.message, Some((other, true)) if other == id);
        for block in message["content"].as_array().into_iter().flatten() {
            match block["type"].as_str() {
                // What Claude Code says itself, such as an error, doesn't come in pieces.
                Some("text") if !streamed => {
                    if let Some(text) = block["text"].as_str() {
                        self.words("agent_message_chunk", Some(id), text);
                    }
                }
                Some("tool_use") => self.tool_use(block),
                _ => {}
            }
        }
    }

    fn tool_use(&mut self, block: &Value) {
        let (Some(id), Some(tool)) = (block["id"].as_str(), block["name"].as_str()) else {
            return self.skip("a tool call without an id or a name");
        };
        if self.calls.len() >= CALLS {
            self.calls.pop_front();
        }
        // Where these go to isn't in any message that was recorded, so only the next turn says.
        if let ("EnterWorktree" | "ExitWorktree", None, Some(session)) =
            (tool, &self.speaker, &mut self.session)
        {
            session.folder = None;
        }
        let input = if tools::too_deep(&block["input"]) {
            "Flab left out an input that is nested too deeply".into()
        } else {
            tools::shortened(&block["input"])
        };
        let list = (tool == "TodoWrite").then(|| tools::plan(&input)).flatten();
        self.calls.push_back((id.to_owned(), tool.to_owned(), list));
        let mut update = tools::call(id, tool, &input);
        update.insert("sessionUpdate".into(), "tool_call".into());
        update.insert("status".into(), "in_progress".into());
        self.update(Value::Object(update));
    }

    fn tool_results(&mut self, message: &Value) {
        let content = message["message"]["content"].as_array();
        for block in content.into_iter().flatten() {
            if block["type"] != "tool_result" {
                continue;
            }
            let id = block["tool_use_id"].as_str().unwrap_or_default();
            let Some(known) = self.calls.iter().position(|(call, ..)| call == id) else {
                self.skip("a result of a tool call that isn't open");
                continue;
            };
            let (tool, list) = match self.calls.remove(known) {
                Some((_, tool, list)) => (Some(tool), list),
                None => (None, None),
            };
            let failed = block["is_error"] == true;
            let status = if failed { "failed" } else { "completed" };
            let output = tools::output(&block["content"]);
            let mut update = Map::new();
            update.insert("sessionUpdate".into(), "tool_call_update".into());
            update.insert("toolCallId".into(), id.into());
            update.insert("status".into(), status.into());
            update.insert("rawOutput".into(), json!({"output": output}));
            let change = tool.filter(|_| !failed);
            let change = change.and_then(|tool| tools::made(&tool, &message["tool_use_result"]));
            if let Some(change) = change {
                update.insert("content".into(), json!([change]));
            }
            self.update(Value::Object(update));
            // One that failed or was refused changed nothing.
            if let Some(entries) = list.filter(|_| !failed) {
                self.update(json!({"sessionUpdate": "plan", "entries": entries}));
            }
        }
    }

    fn asked(&mut self, message: &Value) {
        let Some(id) = message["request_id"].as_str() else {
            return self.skip("a request without an id");
        };
        let request = &message["request"];
        if request["subtype"] != "can_use_tool" {
            self.skip("a request that the adapter doesn't know");
            self.to_claude.push(json!({
                "type": "control_response",
                "response": {"subtype": "error", "request_id": id, "error": "not supported"},
            }));
            return;
        }
        // An answer under this id would be taken for the first one too.
        if self.open.iter().any(|open| open.theirs == id) {
            return self.skip("a request with an id that is open already");
        }
        // Flab's own operations run without a question, or not at all.
        let tool = request["tool_name"].as_str().unwrap_or_default();
        let session = self.session.as_ref();
        let settled = session.and_then(|session| session.servers.may_run(tool));
        match settled {
            Some(Ok(())) if request["input"].is_object() => {
                return self.respond(&id.into(), &ask::allow(&request["input"]));
            }
            Some(Err(why)) => return self.deny(&id.into(), &format!("Flab refused this: {why}.")),
            _ => {}
        }
        let Some((main, place, folder, mode)) = self.session.as_ref().map(|session| {
            let place = session.place.clone();
            let mode = session.options.after_plan();
            (session.id.clone(), place, session.folder.clone(), mode)
        }) else {
            return self.deny(&id.into(), "There is no session yet.");
        };
        let agent = request["agent_id"]
            .as_str()
            .filter(|agent| self.shows_agents && self.agents.works(agent))
            .map(str::to_owned);
        let from = ask::From {
            session: agent.as_deref().unwrap_or(&main),
            place: &place,
            folder: folder.as_deref(),
            mode: &mode,
        };
        self.asked += 1;
        let ours = format!("flab-{}", self.asked);
        match ask::ask(ours.clone(), id, request, &from, self.forms, &mut self.open) {
            Ok(asked) => {
                if let Some(agent) = agent {
                    let update = self.agents.set(&agent, agents::State::Asking);
                    self.tell(update);
                    let open = self.open.last_mut().expect("it was just added");
                    open.agent = Some(agent);
                }
                self.to_client.push(json!({
                    "jsonrpc": "2.0", "id": ours, "method": asked.method, "params": asked.params,
                }));
            }
            Err(response) => self.respond(&id.into(), &response),
        }
    }

    fn respond(&mut self, request: &Value, response: &Value) {
        self.to_claude.push(json!({
            "type": "control_response",
            "response": {"subtype": "success", "request_id": request, "response": response},
        }));
    }

    fn deny(&mut self, request: &Value, why: &str) {
        self.respond(request, &ask::deny(why));
    }

    /// The runner is told that nobody waits for this answer any more.
    fn cancelled_by_claude(&mut self, message: &Value) {
        let id = message["request_id"].as_str();
        let known = self
            .open
            .iter()
            .position(|open| id == Some(open.theirs.as_str()));
        if let Some(known) = known {
            let open = self.open.remove(known);
            self.to_client.push(json!({
                "jsonrpc": "2.0", "method": "$/cancel_request",
                "params": {"requestId": open.ours},
            }));
            self.answered_agent(open.agent);
        }
    }

    fn response(&mut self, response: &Value, outcome: &mut Outcome) {
        match response["request_id"].as_str() {
            // While only agents in the background work, no result of the turn follows.
            Some("flab-interrupt") => {
                // Not of a turn that began since.
                if self.cancelled && response["subtype"] == "success" {
                    self.interrupted = true;
                    self.took_back(&response["response"]["still_queued"]);
                }
                if let Some(mut held) = self.held.take() {
                    held.reason = Ok("cancelled");
                    self.finish(held);
                }
            }
            Some(SET) if self.setting.is_some() => self.was_set(response),
            Some(GO_BACK) if self.goes_back => self.went_back(response),
            Some(id) if id.starts_with(STOP_TASK) => {
                let Some(request) = self.stopping.remove(id) else {
                    return self.skip("an answer to a question that nobody asked");
                };
                if response["subtype"] == "success" {
                    self.reply(&request, json!({}));
                } else {
                    let why = response["error"].as_str().unwrap_or("no reason");
                    self.refuse(&request, -32603, &tools::cut(why, 500));
                }
            }
            Some(id) if id.starts_with(CONTEXT) => self.said_context(id, response),
            Some(TITLE) => self.said_title(response),
            Some(HELLO) if self.is_opening() => self.said_hello(response, outcome),
            Some(SETTINGS) if self.is_opening() => self.said_settings(response),
            Some(SERVERS) if self.is_opening() => self.servers_added(response),
            Some(STATUS) if self.is_opening() => self.servers_status(response),
            _ => self.skip("an answer to a question that nobody asked"),
        }
    }

    fn said_hello(&mut self, response: &Value, outcome: &mut Outcome) {
        if response["subtype"] != "success" {
            let why = response["error"].as_str().unwrap_or("no reason");
            let why = format!("Claude Code refused to start: {}", tools::cut(why, 2000));
            outcome.broken = Some(why);
            return;
        }
        let response = &response["response"];
        let version = response["claude_code_version"].as_str();
        let version = version.map_or_else(|| "unknown".into(), |one| tools::cut(one, 40));
        let tried = TRIED.join(", ");
        eprintln!("flab claude-acp: Claude Code {version:?}, tried with {tried}");
        self.version = Some(version);
        let session = self.session.as_mut().expect("it is opening");
        let names = response["commands"].as_array().into_iter().flatten();
        let known = names.clone().filter_map(|one| one["name"].as_str());
        self.commands_known = known.map(str::to_lowercase).collect();
        let names = names.filter_map(|one| {
            // A name that was cut couldn't be sent, so one that is too long is left out.
            let name = one["name"].as_str().unwrap_or_default();
            let fits = !name.is_empty() && name.chars().count() <= COMMAND;
            let says = one["description"].as_str().unwrap_or_default();
            fits.then(|| json!({"name": name, "description": beginning(says, COMMAND_SAYS)}))
        });
        self.names = names.take(COMMANDS).collect();
        let models = response["models"].as_array();
        session.options.models = models.cloned().unwrap_or_default();
        let mode = response["current_permission_mode"].as_str();
        let mode = tools::cut(mode.unwrap_or("default"), 100);
        session.options.begins_in(mode);
        // Only its settings say which model and effort it uses before the first answer.
        self.control(SETTINGS, json!({"subtype": "get_settings"}));
    }

    /// Only what is used is read from them. They are never passed on or written down.
    fn said_settings(&mut self, response: &Value) {
        let session = self.session.as_mut().expect("it is opening");
        session.options.read(&response["response"]);
        let applied = &response["response"]["applied"];
        let text = |name: &str| applied[name].as_str().map(|one| tools::cut(one, 200));
        session.options.uses(text("model"));
        session.options.effort = text("effort");
        match session.servers.take() {
            Some(request) => self.control(SERVERS, request),
            None => self.opened(),
        }
    }

    fn servers_added(&mut self, response: &Value) {
        let session = self.session.as_mut().expect("it is opening");
        if session.servers.added(response) {
            self.control(STATUS, json!({"subtype": "mcp_status"}));
        } else {
            self.opened();
        }
    }

    /// The session opens only when `claude` has Flab's operations, so that the first turn has them.
    fn servers_status(&mut self, response: &Value) {
        let session = self.session.as_mut().expect("it is opening");
        if session.servers.status(response) {
            self.opened();
        }
    }

    /// When [`Self::woke`] has something to do.
    pub fn wake_at(&self) -> Option<Instant> {
        let servers = self.session.as_ref()?.servers.wake_at();
        servers.into_iter().chain(self.gives_up).min()
    }

    pub fn woke(&mut self) {
        if self.gives_up.is_some_and(|at| at <= Instant::now()) {
            self.gives_up = None;
            // It works after all, and says so once it is done.
            if self.idle {
                self.added.clear();
                self.release();
            }
            return;
        }
        let Some(session) = &mut self.session else {
            return;
        };
        if session.servers.wake() {
            self.control(STATUS, json!({"subtype": "mcp_status"}));
        } else {
            self.opened();
        }
    }

    fn opened(&mut self) {
        let session = self.session.as_mut().expect("it is opening");
        let Some(request) = session.opening.take() else {
            return;
        };
        warn_of(&session.options);
        // For Flab's description of this engine.
        let version = self.version.as_deref().filter(|one| *one != "unknown");
        let harness = json!({"name": "Claude Code", "version": version, "tried": TRIED});
        let mut result = json!({
            "sessionId": session.id, "configOptions": session.options.list(),
            "_meta": {"flab/harness": harness},
        });
        if let Some(mode) = &session.options.own_mode {
            result["_meta"][OWN_MODE] = mode.as_str().into();
        }
        self.reply(&request, result);
        let names = self.names.clone();
        self.speaker = None;
        self.update(
            json!({"sessionUpdate": "available_commands_update", "availableCommands": names}),
        );
    }

    /// The mode is as it was. If `claude` stays in the other one, that is what counts and is shown.
    fn went_back(&mut self, response: &Value) {
        self.goes_back = false;
        let now = match response["subtype"].as_str() {
            Some("success") => response["response"]["mode"].as_str(),
            _ => Some(BYPASS),
        };
        if let Some(now) = now {
            self.is_in(now);
        }
    }

    /// Says it if the session wasn't in this mode.
    fn is_in(&mut self, mode: &str) {
        if let Some(session) = &mut self.session
            && session.options.mode != mode
        {
            session.options.now_in(tools::cut(mode, 100));
            self.options_changed(None);
        }
    }

    fn was_set(&mut self, response: &Value) {
        let (Some(setting), Some(session)) = (self.setting.take(), &mut self.session) else {
            return;
        };
        if response["subtype"] != "success" {
            let why = response["error"].as_str().unwrap_or("no reason");
            let why = tools::cut(why, 500);
            self.refuse(&setting.request, -32602, &why);
            // The model stays, and the answer about its context was thrown away.
            if setting.asked_context && self.context_asked.is_none() {
                self.ask_context();
            }
            return;
        }
        let response = &response["response"];
        session.options.set(&setting.name, setting.value, response);
        warn_of(&session.options);
        let result = json!({"configOptions": session.options.list()});
        self.reply(&setting.request, result);
    }

    fn result(&mut self, result: &Value, outcome: &mut Outcome) {
        let failed = result["is_error"] == true || result["subtype"] != "success";
        let why = || {
            let errors = result["errors"].as_array().into_iter().flatten();
            let errors: Vec<_> = errors.filter_map(Value::as_str).collect();
            let text = result["result"].as_str().filter(|text| !text.is_empty());
            let why = text.map_or_else(|| errors.join("; "), str::to_owned);
            let kind = result["subtype"].as_str().unwrap_or("an error");
            let why = if why.is_empty() { kind.into() } else { why };
            tools::cut(&why, 2000)
        };
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.opening.is_some())
        {
            outcome.broken = Some(format!("Claude Code didn't start: {}", why()));
            return;
        }
        self.after_plan = None;
        if self.goes_back {
            // Nobody knows whether it did, so the freer one is shown until it answers.
            self.is_in(BYPASS);
        }
        if self.session.is_some()
            && let Some(point) = self.point.take()
        {
            self.update(json!({"sessionUpdate": "session_info_update", "_meta": {POINT: point}}));
        }
        let Some(session) = &mut self.session else {
            return;
        };
        let (tokens, cost) = session.tally.add(result);
        self.cost = cost;
        // Not from the result: the window that it names can be larger than the session's.
        self.usage(0, 0, CONTEXT_FOLLOWS);
        self.ask_context();
        // A turn that Claude Code began itself, after an agent in the background ended.
        let own = result["origin"]["kind"] == "task-notification"
            || result["origin"] == "task-notification";
        let waits_for_it = self.prompt.is_some() && self.queued.is_none();
        if !waits_for_it || (own && self.held.is_none()) {
            // No answer to a prompt counts these.
            if !waits_for_it {
                let tokens =
                    json!({"input": tokens.input, "output": tokens.output, "total": tokens.total});
                self.update(json!({"sessionUpdate": "session_info_update", "_meta": {"flab/tokens": tokens}}));
            }
            return;
        }
        for one in &mut self.added {
            one.answered = true;
        }
        let aborted = result["terminal_reason"].as_str();
        let aborted = aborted.is_some_and(|reason| reason.starts_with("aborted"));
        // It goes on with that one next, unless a "Stop" has settled that.
        let adds = self.adds() && !self.interrupted;
        let reason = if self.cancelled || aborted {
            Ok("cancelled")
        } else if result["subtype"] == "error_max_turns" {
            Ok("max_turn_requests")
        } else if failed {
            // A limit that was said is why, also of the turn of a message that was added.
            let earlier = match &self.held {
                Some(Held {
                    reason: Err(failure),
                    ..
                }) => failure.limit,
                _ => None,
            };
            let failure = Failure {
                why: why(),
                limit: self.limit.take().or(earlier),
            };
            if !adds {
                self.held = None;
                return self.end_failed(failure);
            }
            Err(failure)
        } else {
            Ok(match result["stop_reason"].as_str() {
                Some("max_tokens") => "max_tokens",
                Some("refusal") => "refusal",
                _ => "end_turn",
            })
        };
        if !failed {
            self.limit = None;
        }
        if matches!(reason, Ok(reason) if reason != "cancelled")
            && let Naming::Again(about) = &self.naming
        {
            self.ask_title(about.clone(), None);
        }
        let ends_now = matches!(reason, Ok("cancelled")) && !adds;
        let mut held = Held { reason, tokens };
        if let Some(earlier) = self.held.take() {
            held.tokens.input = held.tokens.input.saturating_add(earlier.tokens.input);
            held.tokens.output = held.tokens.output.saturating_add(earlier.tokens.output);
            held.tokens.total = held.tokens.total.saturating_add(earlier.tokens.total);
        }
        // Agents in the background may work on, and then this isn't the end yet.
        if self.says_state && !self.idle && !ends_now {
            self.held = Some(held);
        } else {
            self.finish(held);
        }
    }

    /// The words of the first message, if a title waits for them. A command says nothing of what a
    /// session is about.
    fn what_a_title_is_of(&self, prompt: &Prompt) -> Option<String> {
        let words = prompt.text.trim();
        let command = prompt.typed && words.starts_with('/');
        let waits = matches!(self.naming, Naming::Waits);
        (waits && !words.is_empty() && !command).then(|| beginning(words, ABOUT))
    }

    /// Nothing waits for it, and `claude` keeps it in its own record of the session too.
    fn ask_title(&mut self, about: String, once_more: Option<String>) {
        let request = json!({
            "subtype": "generate_session_title", "description": about, "persist": true,
        });
        self.control(TITLE, request);
        self.naming = Naming::Asked(Instant::now(), once_more);
    }

    /// The answer to `generate_session_title`. It has no title if the model failed or a limit of the
    /// account is reached, and then nothing is said. A title that the person gave wins in the runner.
    fn said_title(&mut self, response: &Value) {
        let (at, once_more) = match std::mem::take(&mut self.naming) {
            Naming::Asked(at, once_more) => (at, once_more),
            other => {
                self.naming = other;
                return;
            }
        };
        let title = response["response"]["title"].as_str().map(str::trim);
        let title = title.filter(|title| !title.is_empty() && response["subtype"] == "success");
        match title {
            Some(title) if at.elapsed() <= TITLE_WITHIN => {
                self.speaker = None;
                self.update(json!({"sessionUpdate": "session_info_update", "title": title}));
            }
            Some(_) => {}
            None => self.naming = once_more.map_or(Naming::Nothing, Naming::Again),
        }
    }

    /// Once for each result, so it repeats no more than turns do. Nothing waits for the answer.
    fn ask_context(&mut self) {
        self.contexts += 1;
        let id = format!("{CONTEXT}-{}", self.contexts);
        self.control(
            &id,
            json!({"subtype": "get_context_usage", "detail": "summary"}),
        );
        self.context_asked = Some(id);
    }

    /// The cost so far, and how full the context is, with what [`CONTEXT_MARK`] says of it.
    fn usage(&mut self, used: u64, size: u64, what: &str) {
        let cost = json!({"amount": self.cost, "currency": "USD"});
        self.update(json!({
            "sessionUpdate": "usage_update", "used": used, "size": size, "cost": cost,
            "_meta": {CONTEXT_MARK: what},
        }));
    }

    /// The answer to `get_context_usage`. A `claude` that can't say it leaves it unknown.
    fn said_context(&mut self, id: &str, response: &Value) {
        // Of an earlier turn or model, or of before a summary.
        if self.context_asked.as_deref() != Some(id) {
            return;
        }
        self.context_asked = None;
        let said = &response["response"];
        let numbers = (said["totalTokens"].as_u64(), said["maxTokens"].as_u64());
        let (used, size) = match numbers {
            (Some(used), Some(size)) if response["subtype"] == "success" => (used, size),
            _ => (0, 0),
        };
        self.speaker = None;
        self.usage(used, size, CONTEXT_OF_SESSION);
    }

    fn end_turn(&mut self, end: Result<Value, String>) {
        let Some(id) = self.prompt.take() else { return };
        self.cancelled = false;
        match end {
            Ok(result) => self.reply(&id, result),
            Err(why) => self.refuse(&id, -32603, &why),
        }
    }

    /// Answers the prompt with what went wrong. That a limit is why is in the data of the error,
    /// where the runner reads it.
    fn end_failed(&mut self, failure: Failure) {
        let Failure { why, limit } = failure;
        let Some(resets) = limit else {
            return self.end_turn(Err(why));
        };
        let Some(id) = self.prompt.take() else { return };
        self.cancelled = false;
        let limit = match resets {
            Some(resets) => json!({"resetsAt": resets}),
            None => json!({}),
        };
        let error = json!({"code": -32603, "message": why, "data": {LIMIT: limit}});
        self.to_client
            .push(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    }

    /// `claude` can't be used any more: whoever waits hears why.
    pub fn fail(&mut self, why: &str) {
        let opening = self
            .session
            .as_mut()
            .and_then(|session| session.opening.take());
        if let Some(id) = opening {
            self.refuse(&id, -32603, why);
        }
        let why = match self.queued.take() {
            Some(_) => format!("Your message wasn't sent: {why}"),
            None => why.to_owned(),
        };
        // Not `end_turn`: the runner has to know that the adapter ends now, also while it hasn't
        // seen the connection close.
        if let Some(id) = self.prompt.take() {
            self.refuse(&id, ENDED, &why);
        }
    }

    /// Whether the session still waits for `claude` to answer for the first time.
    pub fn is_opening(&self) -> bool {
        let session = self.session.as_ref();
        session.is_some_and(|session| session.opening.is_some())
    }

    /// Of the agent that speaks.
    fn update(&mut self, update: Value) {
        let Some(session) = &self.session else { return };
        let speaker = self.speaker.as_deref().unwrap_or(&session.id).to_owned();
        self.update_of(&speaker, update);
    }

    fn update_of(&mut self, session: &str, update: Value) {
        let params = json!({"sessionId": session, "update": update});
        let message = json!({"jsonrpc": "2.0", "method": "session/update", "params": params});
        self.to_client.push(message);
    }

    fn reply(&mut self, id: &Value, result: Value) {
        self.to_client
            .push(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn refuse(&mut self, id: &Value, code: i32, why: &str) {
        let error = json!({"code": code, "message": why});
        self.to_client
            .push(json!({"jsonrpc": "2.0", "id": id, "error": error}));
    }

    /// Counts what is left out, and says each kind of it once.
    fn skip(&mut self, what: &str) {
        let what = tools::cut(what, 100);
        if self.skipped.len() >= KINDS && !self.skipped.contains_key(&what) {
            return;
        }
        let count = self.skipped.entry(what.clone()).or_default();
        *count += 1;
        if *count == 1 {
            eprintln!("flab claude-acp: skipped {what}");
        }
    }

    /// For the engine's log at the end.
    pub fn summary(&self) {
        for (what, count) in &self.skipped {
            eprintln!("flab claude-acp: skipped {count} times {what}");
        }
    }
}

/// For the engine's log.
fn warn_of(options: &Options) {
    if options.mode == BYPASS {
        eprintln!("flab claude-acp: the mode is {BYPASS}, so almost nothing is asked");
    }
}

fn is_uuid(text: &str) -> bool {
    text.len() == 36
        && text.char_indices().all(|(at, one)| match at {
            8 | 13 | 18 | 23 => one == '-',
            _ => one.is_ascii_hexdigit(),
        })
}

/// A random one, of version 4.
fn new_uuid() -> Result<String, String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| format!("no random numbers: {error}"))?;
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok([
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..],
    ]
    .join("-"))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    #[test]
    fn a_name_of_a_command_in_the_words_of_others_gives_no_leave() {
        let names = ["deploy", "apps/web:ship"].map(str::to_owned).into();
        for (text, wanted) in [
            ("please /deploy now", "please `/deploy` now"),
            ("/Deploy\n\t/apps/web:ship", "`/Deploy`\n\t`/apps/web:ship`"),
            ("a\u{feff}/deploy\u{a0}b", "a\u{feff}`/deploy`\u{a0}b"),
            // Neither names a command, or not in a way that counts.
            (
                "in /tmp and /deploy/x, `/deploy` ",
                "in /tmp and /deploy/x, `/deploy` ",
            ),
            ("", ""),
        ] {
            assert_eq!(without_leave(text, &names), wanted);
        }
    }

    #[test]
    fn a_picture_reaches_claude_as_a_block_of_its_own() {
        let parts = |mime: &str| {
            json!([
                {"type": "text", "text": "/deploy this"},
                {"type": "image", "mimeType": mime, "data": "R0lG"},
            ])
        };
        let send = |adapter: &mut Adapter, id: u32, parts: &Value| {
            let session = adapter.session.as_ref().expect("open").id.clone();
            client(
                adapter,
                &json!({"id": id, "method": "session/prompt",
                    "params": {"sessionId": session, "prompt": parts}}),
            );
        };
        let mut adapter = open();
        adapter.to_claude.clear();
        send(&mut adapter, 2, &parts("image/gif"));
        let source = json!({"type": "base64", "media_type": "image/gif", "data": "R0lG"});
        let picture = json!({"type": "image", "source": source});
        // The words first, so that a command stays at their start.
        assert_eq!(
            adapter.to_claude[0]["message"]["content"],
            json!([{"type": "text", "text": "/deploy this"}, picture])
        );

        let mut adapter = open();
        adapter.to_claude.clear();
        send(&mut adapter, 2, &json!([parts("image/gif")[1]]));
        assert_eq!(adapter.to_claude[0]["message"]["content"], json!([picture]));

        let mut adapter = open();
        adapter.to_claude.clear();
        adapter.to_client.clear();
        send(&mut adapter, 2, &parts("image/svg+xml"));
        assert!(adapter.to_claude.is_empty());
        assert_eq!(adapter.to_client[0]["error"]["code"], -32602);
    }

    #[test]
    fn a_list_of_tasks_is_sent_as_a_plan_once_the_call_that_set_it_succeeded() {
        let mut adapter = open();
        let a = &mut adapter;
        prompt(a, 2);
        a.to_client.clear();
        let mut set = |id: &str, input: Value, failed: bool| {
            claude(
                a,
                &json!({"type": "assistant", "message": {"id": id, "content":
                    [{"type": "tool_use", "id": id, "name": "TodoWrite", "input": input}]}}),
            );
            claude(
                a,
                &json!({"type": "user", "message": {"content":
                    [{"type": "tool_result", "tool_use_id": id, "content": "ok",
                        "is_error": failed}]}}),
            );
            let told = a.to_client.drain(..);
            let updates = told.map(|message| message["params"]["update"].clone());
            let plans = updates.filter(|update| update["sessionUpdate"] == "plan");
            plans
                .map(|plan| plan["entries"].clone())
                .collect::<Vec<_>>()
        };
        let todos = json!({"todos":
            [{"content": "Read", "status": "in_progress", "activeForm": "Reading"}]});
        let entries = json!([{"content": "Read", "priority": "medium", "status": "in_progress"}]);
        assert_eq!(set("t1", todos.clone(), false), [entries]);
        assert_eq!(set("t2", todos, true), [] as [Value; 0]);
        assert_eq!(set("t3", json!({"todos": []}), false), [json!([])]);
        assert_eq!(set("t4", json!({"todos": "none"}), false), [] as [Value; 0]);
    }

    /// The usage that the client was told, as `used`, `size`, cost and what the numbers are.
    fn usages(adapter: &mut Adapter) -> Vec<(u64, u64, f64, String)> {
        let told = adapter.to_client.drain(..);
        let updates = told.map(|message| message["params"]["update"].clone());
        let usages = updates.filter(|update| update["sessionUpdate"] == "usage_update");
        let number = |value: &Value| value.as_u64().expect("a number");
        usages
            .map(|one| {
                let cost = one["cost"]["amount"].as_f64().expect("a cost");
                let what = one["_meta"][CONTEXT_MARK].as_str().expect("a mark");
                let (used, size) = (number(&one["used"]), number(&one["size"]));
                (used, size, cost, what.to_owned())
            })
            .collect()
    }

    fn answers(adapter: &mut Adapter, id: &str, subtype: &str, response: Value) {
        claude(
            adapter,
            &json!({"type": "control_response",
                "response": {"subtype": subtype, "request_id": id, "response": response}}),
        );
    }

    /// The window of a model can be larger than what the session has of it: with Claude Code
    /// 2.1.358, 1,000,000 and 400,000. See `docs/experiments/0097`.
    #[test]
    fn the_size_of_the_context_is_what_claude_says_of_the_session() {
        let mut adapter = open();
        let a = &mut adapter;
        prompt(a, 2);
        a.to_claude.clear();
        a.to_client.clear();
        claude(
            a,
            &json!({"type": "result", "subtype": "success", "is_error": false,
                "total_cost_usd": 0.5,
                "modelUsage": {"m": {"contextWindow": 1_000_000}}}),
        );
        // The turn is answered at once, and no size is claimed yet.
        assert!(a.to_client.iter().any(|one| one["id"] == 2));
        assert_eq!(usages(a), [(0, 0, 0.5, CONTEXT_FOLLOWS.to_owned())]);
        let asked = std::mem::take(&mut a.to_claude);
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(
            asked[0]["request"],
            json!({"subtype": "get_context_usage", "detail": "summary"})
        );
        let id = asked[0]["request_id"].as_str().expect("an id").to_owned();
        let said = json!({"totalTokens": 32_500, "maxTokens": 400_000});
        answers(a, &id, "success", said);
        let session = CONTEXT_OF_SESSION.to_owned();
        assert_eq!(usages(a), [(32_500, 400_000, 0.5, session)]);
        assert!(a.to_claude.is_empty());
    }

    #[test]
    fn a_context_that_claude_doesnt_say_stays_unknown() {
        for (subtype, said) in [
            ("error", json!({"totalTokens": 1, "maxTokens": 2})),
            ("success", json!({"totalTokens": 1})),
            ("success", json!({"maxTokens": 2})),
        ] {
            let mut adapter = open();
            result(&mut adapter);
            adapter.to_claude.clear();
            adapter.to_client.clear();
            let id = adapter.context_asked.clone().expect("it asked");
            answers(&mut adapter, &id, subtype, said);
            let unknown = (0, 0, 0.0, CONTEXT_OF_SESSION.to_owned());
            assert_eq!(usages(&mut adapter), [unknown]);
            assert!(adapter.to_claude.is_empty());
        }
    }

    fn begins(adapter: &mut Adapter, model: &str) {
        let message = json!({"id": "m", "model": model});
        let event = json!({"type": "message_start", "message": message});
        claude(
            adapter,
            &json!({"type": "stream_event", "parent_tool_use_id": null, "event": event}),
        );
    }

    /// Ends a turn, and returns the id of the question about the context.
    fn ends(adapter: &mut Adapter) -> String {
        result(adapter);
        adapter.to_client.clear();
        adapter.to_claude.clear();
        adapter.context_asked.clone().expect("it asked")
    }

    #[test]
    fn an_answer_about_the_context_of_another_turn_or_model_is_thrown_away() {
        let said = || json!({"totalTokens": 1, "maxTokens": 2});
        let mut adapter = open();
        let a = &mut adapter;
        let first = ends(a);
        let second = ends(a);
        answers(a, &first, "success", said());
        assert!(usages(a).is_empty());
        answers(a, &second, "success", said());
        assert_eq!(usages(a).len(), 1);

        // Another model was chosen, or Claude Code answers with another one.
        begins(a, "one");
        let asked = ends(a);
        client(
            a,
            &json!({"id": 9, "method": "session/set_config_option",
                "params": {"configId": "model", "value": "two"}}),
        );
        answers(a, &asked, "success", said());
        assert!(usages(a).is_empty());
        let asked = ends(a);
        begins(a, "three");
        a.to_client.clear();
        answers(a, &asked, "success", said());
        assert!(usages(a).is_empty());
    }

    #[test]
    fn another_model_that_answers_takes_back_what_was_said_of_the_context() {
        let mut adapter = open();
        let a = &mut adapter;
        // The first one of a process, and the same one again, change nothing.
        begins(a, "one");
        assert!(usages(a).is_empty());
        let asked = ends(a);
        let said = json!({"totalTokens": 1, "maxTokens": 2});
        answers(a, &asked, "success", said.clone());
        assert_eq!(usages(a).len(), 1);
        begins(a, "one");
        assert!(usages(a).is_empty());

        begins(a, "two");
        let unknown = (0, 0, 0.0, CONTEXT_OF_SESSION.to_owned());
        assert_eq!(usages(a), [unknown]);
        let asked = ends(a);
        answers(a, &asked, "success", said);
        let known = (1, 2, 0.0, CONTEXT_OF_SESSION.to_owned());
        assert_eq!(usages(a), [known]);
    }

    #[test]
    fn a_model_that_claude_refuses_loses_nothing_of_the_context() {
        let choose = |a: &mut Adapter| {
            client(
                a,
                &json!({"id": 9, "method": "session/set_config_option",
                    "params": {"configId": "model", "value": "two"}}),
            );
        };
        let refuse = |a: &mut Adapter| {
            claude(
                a,
                &json!({"type": "control_response", "response":
                    {"subtype": "error", "request_id": SET, "error": "no such model"}}),
            );
        };
        let said = || json!({"totalTokens": 1, "maxTokens": 2});
        let mut adapter = open();
        let a = &mut adapter;
        let first = ends(a);
        choose(a);
        answers(a, &first, "success", said());
        a.to_claude.clear();
        refuse(a);
        assert!(a.to_client.iter().any(|one| one["id"] == 9));
        let again = a.context_asked.clone().expect("it asked again");
        assert_eq!(a.to_claude.len(), 1);
        answers(a, &again, "success", said());
        assert_eq!(usages(a).len(), 1);

        // Nothing was asked, so nothing is asked now.
        a.to_claude.clear();
        choose(a);
        a.to_claude.clear();
        refuse(a);
        assert!(a.to_claude.is_empty());
    }

    #[test]
    fn a_summary_in_a_turn_takes_back_what_was_said_of_the_context() {
        let mut adapter = open();
        let a = &mut adapter;
        let asked = ends(a);
        let metadata = json!({"compact_metadata": {"trigger": "auto", "pre_tokens": 1}});
        system(a, "compact_boundary", metadata);
        // In ACP's words, and before the context is taken back.
        let told: Vec<_> = a
            .to_client
            .iter()
            .map(|one| &one["params"]["update"])
            .collect();
        let summary = told
            .iter()
            .find(|one| one["sessionUpdate"] == "compaction_update");
        assert_eq!(summary.expect("a summary")["status"], "completed");
        assert_eq!(usages(a), [(0, 0, 0.0, CONTEXT_OF_SESSION.to_owned())]);
        let said = json!({"totalTokens": 1, "maxTokens": 2});
        answers(a, &asked, "success", said);
        assert!(usages(a).is_empty());
    }

    #[test]
    fn a_limit_that_claude_names_is_in_the_error_of_the_turn() {
        let limit = |a: &mut Adapter, status: &str, more: Value| {
            let mut info = json!({"status": status});
            let all = info.as_object_mut().expect("an object");
            all.extend(more.as_object().expect("an object").clone());
            claude(
                a,
                &json!({"type": "rate_limit_event", "rate_limit_info": info}),
            );
        };
        let fails = |a: &mut Adapter, id: u32| {
            claude(
                a,
                &json!({"type": "result", "subtype": "success", "is_error": true,
                    "result": "You've hit your limit"}),
            );
            let reply = a.to_client.iter().find(|one| one["id"] == id);
            reply.expect("an answer")["error"]["data"].clone()
        };
        let mut adapter = open();
        let a = &mut adapter;
        prompt(a, 7);
        limit(a, "rejected", json!({"resetsAt": 1_798_650_960_u64}));
        assert_eq!(fails(a, 7), json!({LIMIT: {"resetsAt": 1_798_650_960_u64}}));

        // Said once, and not again for a turn that fails for another reason.
        prompt(a, 8);
        assert_eq!(fails(a, 8), Value::Null);

        // Without a time, and only while it is reached.
        prompt(a, 9);
        limit(a, "rejected", json!({}));
        assert_eq!(fails(a, 9), json!({LIMIT: {}}));
        prompt(a, 10);
        limit(a, "rejected", json!({}));
        limit(a, "allowed_warning", json!({}));
        assert_eq!(fails(a, 10), Value::Null);
    }

    /// A new session of a client that shows forms, as a conversation of Flab is.
    fn conversation() -> Adapter {
        let mut adapter = Adapter::default();
        let forms = json!({"elicitation": {"form": {}}});
        client(
            &mut adapter,
            &json!({"id": 0, "method": "initialize", "params": {"clientCapabilities": forms}}),
        );
        client(
            &mut adapter,
            &json!({"id": 1, "method": "session/new", "params": {"cwd": "/"}}),
        );
        for id in [HELLO, SETTINGS] {
            answers(&mut adapter, id, "success", json!({}));
        }
        adapter.to_client.clear();
        adapter.to_claude.clear();
        adapter
    }

    fn asked_for_a_title(adapter: &Adapter) -> Vec<Value> {
        let requests = adapter.to_claude.iter().map(|one| one["request"].clone());
        requests
            .filter(|one| one["subtype"] == "generate_session_title")
            .collect()
    }

    fn titles(adapter: &Adapter) -> Vec<Value> {
        let updates = adapter.to_client.iter().map(|one| &one["params"]["update"]);
        let titles = updates.filter(|one| one["sessionUpdate"] == "session_info_update");
        titles.filter_map(|one| one.get("title").cloned()).collect()
    }

    fn says(adapter: &mut Adapter, id: u32, text: &str, typed: bool) {
        let session = adapter.session.as_ref().expect("open").id.clone();
        client(
            adapter,
            &json!({"id": id, "method": "session/prompt", "params": {"sessionId": session,
                "prompt": [{"type": "text", "text": text}], "_meta": {"flab/typed": typed}}}),
        );
    }

    #[test]
    fn a_title_is_asked_for_once_with_the_first_message() {
        let mut adapter = conversation();
        let a = &mut adapter;
        // A command says nothing of what the session is about.
        says(a, 2, "/init", true);
        assert!(asked_for_a_title(a).is_empty());
        result(a);
        assert!(asked_for_a_title(a).is_empty());
        says(a, 3, "  The total is off by a cent. ", true);
        // Right behind the message, before the turn has said anything.
        let sent: Vec<_> = a.to_claude.iter().rev().take(2).collect();
        assert_eq!(sent[1]["type"], "user");
        assert_eq!(sent[0]["request"]["subtype"], "generate_session_title");
        let asked = asked_for_a_title(a);
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0]["description"], "The total is off by a cent.");
        assert_eq!(asked[0]["persist"], true);
        // It can come while the turn works, which goes on as before.
        a.to_client.clear();
        answers(a, TITLE, "success", json!({"title": " Receipt rounding "}));
        assert_eq!(titles(a), [json!("Receipt rounding")]);
        let session = a.session.as_ref().expect("open").id.clone();
        assert_eq!(a.to_client[0]["params"]["sessionId"], session.as_str());
        assert!(a.to_client.iter().all(|one| one["id"] != 3));
        result(a);
        assert!(a.to_client.iter().any(|one| one["id"] == 3));
        says(a, 4, "More", true);
        result(a);
        assert_eq!(asked_for_a_title(a).len(), 1);
    }

    #[test]
    fn a_title_that_didnt_come_with_the_message_is_asked_for_once_more_after_an_answer() {
        let mut adapter = conversation();
        let a = &mut adapter;
        says(a, 2, "Round the total", true);
        answers(a, TITLE, "success", json!({"title": null}));
        // A turn that fails is no better time.
        claude(
            a,
            &json!({"type": "result", "subtype": "success", "is_error": true, "result": "No"}),
        );
        assert_eq!(asked_for_a_title(a).len(), 1);
        says(a, 3, "Again", true);
        assert_eq!(asked_for_a_title(a).len(), 1);
        result(a);
        let asked = asked_for_a_title(a);
        assert_eq!(asked.len(), 2);
        assert_eq!(asked[1]["description"], "Round the total");
        answers(a, TITLE, "success", json!({"title": null}));
        says(a, 4, "Once more", true);
        result(a);
        assert_eq!(asked_for_a_title(a).len(), 2);
    }

    #[test]
    fn a_title_that_fails_or_comes_late_is_not_said() {
        let asked = || {
            let mut adapter = conversation();
            says(&mut adapter, 2, "Round the total", true);
            assert_eq!(asked_for_a_title(&adapter).len(), 1);
            adapter.to_client.clear();
            adapter
        };
        // A failed model or a reached limit gives no title.
        for (subtype, response) in [
            ("success", json!({"title": null})),
            ("success", json!({"title": " "})),
            ("error", json!({"title": "Rounding"})),
        ] {
            let mut adapter = asked();
            answers(&mut adapter, TITLE, subtype, response);
            assert!(adapter.to_client.is_empty(), "{:?}", adapter.to_client);
        }
        let mut adapter = asked();
        let long_ago = Instant::now().checked_sub(TITLE_WITHIN + Duration::from_secs(1));
        adapter.naming = Naming::Asked(long_ago.expect("the machine is up that long"), None);
        answers(&mut adapter, TITLE, "success", json!({"title": "Rounding"}));
        assert!(adapter.to_client.is_empty(), "{:?}", adapter.to_client);
    }

    #[test]
    fn a_run_and_a_resumed_session_ask_for_no_title() {
        let mut run = open();
        says(&mut run, 2, "Round the total", true);
        result(&mut run);
        assert!(asked_for_a_title(&run).is_empty());

        let mut resumed = Adapter::default();
        let forms = json!({"elicitation": {"form": {}}});
        client(
            &mut resumed,
            &json!({"id": 0, "method": "initialize", "params": {"clientCapabilities": forms}}),
        );
        let session = "00000000-0000-4000-8000-000000000001";
        client(
            &mut resumed,
            &json!({"id": 1, "method": "session/load",
                "params": {"cwd": "/", "sessionId": session}}),
        );
        for id in [HELLO, SETTINGS] {
            answers(&mut resumed, id, "success", json!({}));
        }
        says(&mut resumed, 2, "Round the total", true);
        result(&mut resumed);
        assert!(asked_for_a_title(&resumed).is_empty());
    }

    /// The longest description of Claude Code 2.1.358 had 1,436 characters. See
    /// `docs/experiments/0133-how-full-an-engine-says-its-context-is.md`.
    #[test]
    fn a_command_that_says_much_keeps_its_beginning_and_its_name() {
        let mut adapter = Adapter::default();
        let a = &mut adapter;
        client(
            a,
            &json!({"id": 1, "method": "session/new", "params": {"cwd": "/"}}),
        );
        let commands = json!([
            {"name": "long", "description": "a".repeat(1_436)},
            {"name": "letters", "description": "ä€".repeat(700)},
            {"name": "ü".repeat(COMMAND), "description": "short"},
            {"name": "n".repeat(COMMAND + 1), "description": "its name is too long"},
        ]);
        answers(a, HELLO, "success", json!({"commands": commands}));
        answers(a, SETTINGS, "success", json!({}));
        let lists = a.to_client.iter();
        let mut lists = lists.map(|one| &one["params"]["update"]["availableCommands"]);
        let listed = lists.find_map(Value::as_array).expect("a list");
        let names: Vec<_> = listed.iter().map(|one| one["name"].clone()).collect();
        assert_eq!(
            names,
            [json!("long"), json!("letters"), json!("ü".repeat(COMMAND))]
        );
        let says = |at: usize| listed[at]["description"].as_str().expect("a text");
        assert_eq!(says(0), format!("{}…", "a".repeat(499)));
        assert_eq!(says(1), format!("{}ä…", "ä€".repeat(249)));
        assert_eq!(says(2), "short");
    }

    const STATES: [&str; 10] = [
        "nothing",
        "own turn",
        "own turn, waits for a yes",
        "own turn, interrupt sent",
        "own turn, held by agents",
        "command",
        "by itself",
        "both",
        "waits, by itself",
        "waits, both",
    ];
    const EVENTS: [&str; 6] = [
        "prompt",
        "add",
        "stop",
        "turn ends",
        "command ends",
        "engine dies",
    ];

    fn client(adapter: &mut Adapter, message: &Value) {
        adapter.client_line(&Line::Whole(message.to_string().into_bytes()));
    }

    fn claude(adapter: &mut Adapter, message: &Value) {
        adapter.claude_line(Line::Whole(message.to_string().into_bytes()));
    }

    fn system(adapter: &mut Adapter, subtype: &str, more: Value) {
        let mut message = json!({"type": "system", "subtype": subtype});
        let all = message.as_object_mut().expect("an object");
        all.extend(more.as_object().expect("an object").clone());
        claude(adapter, &message);
    }

    fn state(adapter: &mut Adapter, state: &str) {
        system(adapter, "session_state_changed", json!({"state": state}));
    }

    fn commands(adapter: &mut Adapter, names: &[&str]) {
        let tasks: Vec<_> = names
            .iter()
            .map(|one| json!({"task_id": one, "task_type": "local_bash", "description": one}))
            .collect();
        system(adapter, "background_tasks_changed", json!({"tasks": tasks}));
    }

    fn result(adapter: &mut Adapter) {
        claude(
            adapter,
            &json!({"type": "result", "subtype": "success", "is_error": false}),
        );
    }

    fn prompt(adapter: &mut Adapter, id: u32) {
        let session = adapter.session.as_ref().expect("open").id.clone();
        client(
            adapter,
            &json!({"id": id, "method": "session/prompt",
                "params": {"sessionId": session, "prompt": [{"type": "text", "text": "Hi"}]}}),
        );
    }

    fn add(adapter: &mut Adapter, id: u32, message: &str) {
        adds(adapter, id, message, "And this", true);
    }

    fn adds(adapter: &mut Adapter, id: u32, message: &str, text: &str, typed: bool) {
        let session = adapter.session.as_ref().expect("open").id.clone();
        client(
            adapter,
            &json!({"id": id, "method": STEER, "params": {
                "sessionId": session, "prompt": [{"type": "text", "text": text}],
                "_meta": {"flab/message": message, "flab/typed": typed}}}),
        );
    }

    /// What `claude` says of the message that was added as this one, counted from 0.
    fn says_of(adapter: &mut Adapter, number: usize, state: &str) {
        let uuid = adapter.added[number].uuid.clone();
        claude(
            adapter,
            &json!({"type": "command_lifecycle", "command_uuid": uuid, "state": state}),
        );
    }

    fn stop(adapter: &mut Adapter) {
        client(adapter, &json!({"method": "session/cancel", "params": {}}));
    }

    /// Claude Code's answer to "Stop", with the messages that it keeps.
    fn stopped(adapter: &mut Adapter, still: &[&str]) {
        claude(
            adapter,
            &json!({"type": "control_response", "response": {
                "subtype": "success", "request_id": "flab-interrupt",
                "response": {"still_queued": still}}}),
        );
    }

    #[test]
    fn a_message_that_the_model_gets_with_a_result_is_read_in_the_turn() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        add(a, 3, "m2");
        let sent = a.to_claude[0].clone();
        assert!(is_uuid(sent["uuid"].as_str().unwrap()), "{sent}");
        assert_eq!(sent["message"]["content"][0]["text"], "And this");
        assert_eq!(after(a), "send; injected");
        says_of(a, 0, "queued");
        says_of(a, 0, "started");
        assert_eq!(after(a), "m2 read");
        says_of(a, 0, "completed");
        result(a);
        assert_eq!(after(a), "get_context_usage");
        state(a, "idle");
        assert_eq!(after(a), "2 end_turn");
        assert!(a.added.is_empty() && a.wake_at().is_none());
    }

    #[test]
    fn a_message_while_the_model_writes_is_its_next_turn_and_the_prompt_ends_after_both() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        add(a, 3, "m2");
        add(a, 4, "m3");
        for number in [0, 1] {
            says_of(a, number, "queued");
        }
        result(a);
        says_of(a, 0, "started");
        says_of(a, 1, "started");
        let sent = "send; send; injected; injected";
        assert_eq!(
            after(a).replace("get_context_usage; ", ""),
            format!("{}; m2 next; m3 next", sent)
        );
        result(a);
        state(a, "idle");
        assert_eq!(after(a), "get_context_usage; 2 end_turn");
    }

    #[test]
    fn a_message_that_crosses_the_end_of_all_work_still_belongs_to_the_prompt() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        result(a);
        // It is on its way while Claude Code says that nothing works.
        add(a, 3, "m2");
        state(a, "idle");
        assert_eq!(after(a), "get_context_usage; send; injected");
        assert!(a.wake_at().is_some());
        state(a, "running");
        says_of(a, 0, "queued");
        says_of(a, 0, "started");
        result(a);
        state(a, "idle");
        assert_eq!(after(a), "get_context_usage; m2 next; 2 end_turn");
        assert!(a.wake_at().is_none());
    }

    #[test]
    fn a_claude_that_says_nothing_of_the_message_still_ends_the_turn() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        add(a, 3, "m2");
        result(a);
        state(a, "idle");
        assert_eq!(after(a), "send; get_context_usage; injected");
        let wake = a.gives_up.expect("it waits");
        assert!(wake <= Instant::now() + SAYS_IT);
        a.gives_up = Some(Instant::now());
        a.woke();
        assert_eq!(after(a), "2 end_turn");
    }

    #[test]
    fn stop_takes_back_what_the_model_did_not_get() {
        // Claude Code says it with its answer, with the message itself, or with both, and the
        // result of the turn comes before or after.
        for order in [
            "answer, result",
            "result, answer",
            "message, answer, result",
        ] {
            let mut adapter = reach("own turn", false);
            let a = &mut adapter;
            add(a, 3, "m2");
            add(a, 4, "m3");
            says_of(a, 0, "queued");
            says_of(a, 0, "started");
            says_of(a, 1, "queued");
            after(a);
            stop(a);
            assert_eq!(a.to_claude[0]["request"]["cancel_queued"], true);
            for one in order.split(", ") {
                match one {
                    "answer" => stopped(a, &[]),
                    "message" => says_of(a, 1, "cancelled"),
                    _ => result(a),
                }
            }
            state(a, "idle");
            let came = after(a);
            let back = came.find("m3 taken_back").expect(&came);
            assert!(back < came.find("2 cancelled").expect(&came), "{came}");
            assert_eq!(came.matches("taken_back").count(), 1, "{came}");
        }
    }

    #[test]
    fn after_a_stop_nothing_is_added() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        stop(a);
        add(a, 3, "m2");
        assert_eq!(after(a), "interrupt; promptRequired");
    }

    #[test]
    fn a_failed_answer_ends_the_prompt_only_after_the_message_that_was_added() {
        let failed = json!({"type": "result", "subtype": "error_during_execution",
            "is_error": true, "errors": ["the service is down"]});
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        add(a, 3, "m2");
        says_of(a, 0, "queued");
        after(a);
        claude(a, &failed);
        assert_eq!(after(a), "get_context_usage");
        says_of(a, 0, "started");
        claude(a, &failed);
        assert_eq!(after(a), "get_context_usage; m2 next; 2 refused");
    }

    #[test]
    fn a_limit_ends_the_prompt_after_an_added_message_which_is_not_said_to_be_read() {
        let info = json!({"status": "rejected", "resetsAt": 1_798_650_960_u64});
        let limit = json!({"type": "rate_limit_event", "rate_limit_info": info});
        let failed = json!({"type": "result", "subtype": "success", "is_error": true,
            "result": "You've hit your limit"});
        let named = json!({LIMIT: {"resetsAt": 1_798_650_960_u64}});
        let data = |a: &Adapter| {
            let answer = a.to_client.iter().find(|one| one["id"] == 2);
            answer.map(|one| one["error"]["data"].clone())
        };
        // The limit is met while the model didn't get the added message yet.
        let met = || {
            let mut adapter = reach("own turn", false);
            let a = &mut adapter;
            add(a, 3, "m2");
            says_of(a, 0, "queued");
            after(a);
            claude(a, &limit);
            claude(a, &failed);
            assert_eq!(after(a), "get_context_usage");
            adapter
        };

        // Claude Code never reads it, and gives it back.
        let mut adapter = met();
        let a = &mut adapter;
        says_of(a, 0, "cancelled");
        assert_eq!(after(a), "m2 taken_back");
        state(a, "idle");
        assert_eq!(data(a), Some(named.clone()));
        assert_eq!(after(a), "2 refused");

        // Or it begins a turn of its own with it, which fails too and doesn't name the limit again.
        let mut adapter = met();
        let a = &mut adapter;
        says_of(a, 0, "started");
        claude(a, &failed);
        assert_eq!(data(a), Some(named));
        assert_eq!(after(a), "get_context_usage; m2 next; 2 refused");
    }

    #[test]
    fn a_command_is_not_added_and_words_of_others_give_no_leave() {
        let mut adapter = reach("own turn", false);
        let a = &mut adapter;
        a.commands_known = HashSet::from(["deploy".to_owned()]);
        adds(a, 3, "m2", "/deploy now", true);
        assert_eq!(after(a), "promptRequired");
        adds(a, 4, "m3", "see /deploy", false);
        let sent = a.to_claude[0].clone();
        assert_eq!(sent["message"]["content"][0]["text"], "see `/deploy`");
        assert_eq!(sent["client_composed"], true);
    }

    /// A turn in plan mode, which had this mode before, and whose end the person allowed.
    fn allowed_to_leave_plan(before: &str) -> Adapter {
        let mut adapter = open();
        let options = &mut adapter.session.as_mut().expect("open").options;
        options.begins_in(before.to_owned());
        options.now_in("plan".to_owned());
        prompt(&mut adapter, 2);
        claude(
            &mut adapter,
            &json!({"type": "control_request", "request_id": "r", "request":
                {"subtype": "can_use_tool", "tool_name": "ExitPlanMode", "tool_use_id": "u",
                    "input": {"plan": "Go."}}}),
        );
        let asked = adapter.to_client.last().expect("it asks")["id"].clone();
        let outcome = json!({"outcome": "selected", "optionId": "allow"});
        client(
            &mut adapter,
            &json!({"id": asked, "result": {"outcome": outcome}}),
        );
        adapter.to_claude.clear();
        adapter
    }

    fn says_mode(adapter: &mut Adapter, mode: &str) {
        system(adapter, "status", json!({"permissionMode": mode}));
    }

    fn mode(adapter: &Adapter) -> &str {
        &adapter.session.as_ref().expect("open").options.mode
    }

    /// What `claude` was told to go back to.
    fn back_to(adapter: &Adapter) -> Option<&str> {
        let mut all = adapter.to_claude.iter();
        let back = all.find(|one| one["request_id"] == GO_BACK)?;
        back["request"]["mode"].as_str()
    }

    #[test]
    fn a_yes_to_the_end_of_plan_mode_allows_only_the_mode_that_it_carried() {
        let mut adapter = allowed_to_leave_plan(BYPASS);
        says_mode(&mut adapter, BYPASS);
        assert_eq!((mode(&adapter), back_to(&adapter)), (BYPASS, None));

        // Something else sets full access, and not this yes.
        let mut adapter = allowed_to_leave_plan("acceptEdits");
        says_mode(&mut adapter, BYPASS);
        assert_eq!(mode(&adapter), "plan");
        assert_eq!(back_to(&adapter), Some("default"));

        // A yes that changed no mode says nothing about the next turn.
        let mut adapter = allowed_to_leave_plan(BYPASS);
        result(&mut adapter);
        says_mode(&mut adapter, BYPASS);
        assert_eq!(mode(&adapter), "plan");
        assert_eq!(back_to(&adapter), Some("default"));
    }

    #[test]
    fn without_an_answer_whether_it_went_back_the_freer_mode_is_shown() {
        let mut adapter = open();
        prompt(&mut adapter, 2);
        says_mode(&mut adapter, BYPASS);
        assert_eq!(mode(&adapter), "default");
        adapter.to_client.clear();
        result(&mut adapter);
        assert_eq!(mode(&adapter), BYPASS);
        let told = adapter.to_client.iter();
        let told = told.filter(|one| one["params"]["update"]["configOptions"].is_array());
        assert_eq!(told.count(), 1, "the field hears of it");

        // It answers after all.
        claude(
            &mut adapter,
            &json!({"type": "control_response", "response":
                {"subtype": "success", "request_id": GO_BACK, "response": {"mode": "default"}}}),
        );
        assert_eq!(mode(&adapter), "default");
    }

    fn open() -> Adapter {
        let mut adapter = Adapter::default();
        client(
            &mut adapter,
            &json!({"id": 1, "method": "session/new", "params": {"cwd": "/"}}),
        );
        for id in [HELLO, SETTINGS] {
            claude(
                &mut adapter,
                &json!({"type": "control_response",
                    "response": {"subtype": "success", "request_id": id, "response": {}}}),
            );
        }
        adapter
    }

    fn reach(name: &str, asks: bool) -> Adapter {
        let mut adapter = open();
        let a = &mut adapter;
        if name != "nothing" {
            prompt(a, 2);
            state(a, "running");
        }
        if matches!(name, "command" | "both" | "waits, both") {
            commands(a, &["serve"]);
        }
        match name {
            // As Claude Code says it while a request of its own is open.
            "own turn, waits for a yes" => state(a, "requires_action"),
            "own turn, interrupt sent" => {
                client(a, &json!({"method": "session/cancel", "params": {}}));
            }
            // The main agent has ended, and an agent in the background hasn't.
            "own turn, held by agents" => result(a),
            _ => {}
        }
        if !(name == "nothing" || name.starts_with("own turn")) {
            result(a);
            state(a, "idle");
        }
        if matches!(name, "by itself" | "both") || name.starts_with("waits") {
            state(a, "running");
        }
        if name.starts_with("waits") {
            prompt(a, 3);
        }
        if asks {
            claude(
                a,
                &json!({"type": "control_request", "request_id": "q", "request":
                    {"subtype": "can_use_tool", "tool_name": "Bash", "tool_use_id": "u",
                        "input": {"command": "ls"}}}),
            );
        }
        adapter.to_client.clear();
        adapter.to_claude.clear();
        adapter
    }

    /// What came of it: what `claude` got, what the runner was told to run, and the answer to a
    /// prompt. Words and tool calls are left out.
    fn after(adapter: &mut Adapter) -> String {
        let mut all = Vec::new();
        for message in adapter.to_claude.drain(..) {
            let subtype = message["request"]["subtype"].as_str();
            all.push(match message["type"].as_str() {
                Some("user") => "send".to_owned(),
                _ => subtype.unwrap_or("answer to claude").to_owned(),
            });
        }
        for message in adapter.to_client.drain(..) {
            let running = &message["params"]["update"]["_meta"]["flab/running"];
            let queued = &message["params"]["update"]["_meta"]["flab/queued"];
            if let Some(queued) = queued.as_bool() {
                all.push(
                    if queued {
                        "waits here"
                    } else {
                        "waits no more"
                    }
                    .to_owned(),
                );
            } else if !running.is_null() {
                let count = running["commands"].as_array().map_or(0, Vec::len);
                let by = if running["by_itself"] == true {
                    "by itself, "
                } else {
                    ""
                };
                all.push(format!("runs: {by}{count}"));
            } else if let Some(why) = message["error"]["message"].as_str() {
                let unsent = why.starts_with("Your message wasn't sent");
                let which = message["id"].as_u64().unwrap_or_default();
                let how = if unsent { "not sent" } else { "refused" };
                all.push(format!("{which} {how}"));
            } else if let Some(reason) = message["result"]["stopReason"].as_str() {
                all.push(format!("{} {reason}", message["id"]));
            } else if let Some(outcome) = message["result"]["outcome"].as_str() {
                all.push(outcome.to_owned());
            } else if let Some(state) = message["params"]["update"]["_meta"][STEERED].as_object() {
                let text = |name: &str| state[name].as_str().unwrap_or_default().to_owned();
                all.push(format!("{} {}", text("message"), text("state")));
            }
        }
        all.join("; ")
    }

    /// Every state against every event, with and without a question open. Without a prompt, the
    /// runner doesn't send "Stop" to the adapter at all: it ends the engine.
    #[test]
    fn each_state_against_each_event() {
        let mut table = String::new();
        for name in STATES {
            for asks in [false, true] {
                // No request without something that works, and one state is about a request.
                if asks && matches!(name, "nothing" | "command" | "own turn, waits for a yes") {
                    continue;
                }
                for event in EVENTS {
                    let mut adapter = reach(name, asks);
                    let a = &mut adapter;
                    match event {
                        "prompt" => prompt(a, 4),
                        "add" => add(a, 4, "m2"),
                        "stop" => client(a, &json!({"method": "session/cancel", "params": {}})),
                        "turn ends" => {
                            result(a);
                            state(a, "idle");
                        }
                        "command ends" => commands(a, &[]),
                        _ => a.fail("it ended"),
                    }
                    let asks = if asks { ", asks" } else { "" };
                    let got = after(a);
                    let _ = writeln!(table, "{name}{asks} | {event} | {got}");
                }
            }
        }
        assert_eq!(table, TABLE, "\n{table}");
    }

    const TABLE: &str = "\
nothing | prompt | send
nothing | add | promptRequired
nothing | stop | 
nothing | turn ends | get_context_usage
nothing | command ends | 
nothing | engine dies | 
own turn | prompt | 4 refused
own turn | add | send; injected
own turn | stop | interrupt
own turn | turn ends | get_context_usage; 2 end_turn
own turn | command ends | 
own turn | engine dies | 2 refused
own turn, asks | prompt | 4 refused
own turn, asks | add | send; injected
own turn, asks | stop | interrupt
own turn, asks | turn ends | get_context_usage; 2 end_turn
own turn, asks | command ends | 
own turn, asks | engine dies | 2 refused
own turn, waits for a yes | prompt | 4 refused
own turn, waits for a yes | add | send; injected
own turn, waits for a yes | stop | interrupt
own turn, waits for a yes | turn ends | get_context_usage; 2 end_turn
own turn, waits for a yes | command ends | 
own turn, waits for a yes | engine dies | 2 refused
own turn, interrupt sent | prompt | 4 refused
own turn, interrupt sent | add | promptRequired
own turn, interrupt sent | stop | 
own turn, interrupt sent | turn ends | get_context_usage; 2 cancelled
own turn, interrupt sent | command ends | 
own turn, interrupt sent | engine dies | 2 refused
own turn, interrupt sent, asks | prompt | 4 refused
own turn, interrupt sent, asks | add | promptRequired
own turn, interrupt sent, asks | stop | 
own turn, interrupt sent, asks | turn ends | get_context_usage; 2 cancelled
own turn, interrupt sent, asks | command ends | 
own turn, interrupt sent, asks | engine dies | 2 refused
own turn, held by agents | prompt | 4 refused
own turn, held by agents | add | send; injected
own turn, held by agents | stop | interrupt
own turn, held by agents | turn ends | get_context_usage; 2 end_turn
own turn, held by agents | command ends | 
own turn, held by agents | engine dies | 2 refused
own turn, held by agents, asks | prompt | 4 refused
own turn, held by agents, asks | add | send; injected
own turn, held by agents, asks | stop | interrupt
own turn, held by agents, asks | turn ends | get_context_usage; 2 end_turn
own turn, held by agents, asks | command ends | 
own turn, held by agents, asks | engine dies | 2 refused
command | prompt | send
command | add | promptRequired
command | stop | 
command | turn ends | get_context_usage
command | command ends | runs: 0
command | engine dies | 
by itself | prompt | waits here; runs: 0
by itself | add | promptRequired
by itself | stop | 
by itself | turn ends | get_context_usage; runs: 0
by itself | command ends | 
by itself | engine dies | 
by itself, asks | prompt | waits here; runs: 0
by itself, asks | add | promptRequired
by itself, asks | stop | 
by itself, asks | turn ends | get_context_usage; runs: 0
by itself, asks | command ends | 
by itself, asks | engine dies | 
both | prompt | waits here; runs: 1
both | add | promptRequired
both | stop | 
both | turn ends | get_context_usage; runs: 1
both | command ends | runs: by itself, 0
both | engine dies | 
both, asks | prompt | waits here; runs: 1
both, asks | add | promptRequired
both, asks | stop | 
both, asks | turn ends | get_context_usage; runs: 1
both, asks | command ends | runs: by itself, 0
both, asks | engine dies | 
waits, by itself | prompt | 4 refused
waits, by itself | add | promptRequired
waits, by itself | stop | runs: by itself, 0; 3 not sent
waits, by itself | turn ends | get_context_usage; send; waits no more
waits, by itself | command ends | 
waits, by itself | engine dies | 3 not sent
waits, by itself, asks | prompt | 4 refused
waits, by itself, asks | add | promptRequired
waits, by itself, asks | stop | runs: by itself, 0; 3 not sent
waits, by itself, asks | turn ends | get_context_usage; send; waits no more
waits, by itself, asks | command ends | 
waits, by itself, asks | engine dies | 3 not sent
waits, both | prompt | 4 refused
waits, both | add | promptRequired
waits, both | stop | runs: by itself, 1; 3 not sent
waits, both | turn ends | get_context_usage; send; waits no more
waits, both | command ends | runs: 0
waits, both | engine dies | 3 not sent
waits, both, asks | prompt | 4 refused
waits, both, asks | add | promptRequired
waits, both, asks | stop | runs: by itself, 1; 3 not sent
waits, both, asks | turn ends | get_context_usage; send; waits no more
waits, both, asks | command ends | runs: 0
waits, both, asks | engine dies | 3 not sent
";
}
