//! What the two files of a conversation add up to.
//!
//! The runner, a runner that takes over, and the core all need the same answer, so this is the only
//! place that works it out. It depends on nothing but the files, and not on which of the two is read
//! first.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::form;
use super::pictures::{
    MOST_BYTES_IN_A_CONVERSATION, MOST_IN_A_CONVERSATION, MOST_IN_A_MESSAGE, Picture, megabytes,
};
use super::said::{
    BeginsIn, Card, Choice, Conversation, Fork, Place, SAID, Said, ShownMode, Tail, What,
};
use super::same::{Covers, Same};
use super::shows::Shows;
use super::started::{Started, Starts};
use super::tasks::Tasks;
use super::title::{name_of, of_message, short};
use super::wide::Wide;
use crate::Preparation;
use crate::agents::{Agent, AgentState, AgentStop, Agents, Span, SpanState, Speaker, StopState};
use crate::asker::{Asker, Who};
use crate::engine;
use crate::git::trees::{Left, LeftOut};
use crate::harness::opencode::is_placeholder_title;
use crate::harness::{self, Description, ListCalls};
use crate::models::{self, LONGEST_DESCRIPTION, fits, shown};
use crate::record::{self, Cost, Event, Going, Joined, Mode, Moment, Opened, Tokens, TreeMoment};
use crate::run::Branch;
use crate::{Error, Result};

/// The main agent's id in Flab. Its session has another name in the engine.
pub const MAIN: &str = "main";

/// As many commands of an engine are kept.
const MOST_COMMANDS: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// An agent can't go on without an answer.
    Asking,
    /// A turn is going on or about to begin, an agent below the main one works, or the main one goes
    /// on by itself.
    Working,
    /// Nothing works any more.
    Ready,
    /// The runner or the engine went away while something worked, and nothing was sent since.
    Interrupted,
}

/// Something of the conversation that goes for good. See `docs/decisions/0088-finding-and-deleting.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Closing {
    RemoveCopy,
    Delete,
}

/// What is known about a conversation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub id: String,
    /// The one that you gave, else the engine's, else the beginning of your first message.
    pub title: String,
    pub state: State,
    /// Why it was interrupted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When something was last said or happened. The engine's words count from the end of a turn.
    pub last: Timestamp,
    /// When the latest turn ended with an answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<Timestamp>,
    /// How many files that turn edited, as far as the engine showed it.
    #[serde(default, skip_serializing_if = "is_none_edited")]
    pub files: usize,
    /// The number of the latest turn, which "Stop" has to name. Zero before the first.
    pub turn: u32,
    /// How often a person wrote, answered or stopped it, on the page or with the command. Nothing that
    /// a tool or an agent said counts.
    pub replies: usize,
    /// A runner works on it. Without one, nobody sends what waits.
    pub runner: bool,
    /// The engine can't say whether agents of the latest turn still work.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
    /// A limit of the engine is why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limited>,
    /// The messages that weren't sent yet, in order.
    pub waiting: Vec<String>,
    /// The addresses of the things on the cards that a person sent with a message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// Why they can't be sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// Since when it is in this state: the oldest open question, the start of the work, or else
    /// the end of it.
    pub since: Timestamp,
    /// The beginning of the person's last message, as they wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wanted: Option<String>,
    /// The oldest open question, or else the end of what the main agent said in the latest turn.
    /// Missing while it works.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub came: Option<String>,
    /// The latest turn ended without an answer, and why. Not if the person stopped it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// How far the record was when something last came for the person: an answer, a question, an
    /// interruption or a message that is held. It only grows, and no clock is part of it. Zero
    /// before the first.
    pub mark: u64,
    /// The questions that nobody answered yet, in order.
    pub open: Vec<Open>,
    /// What is allowed in this conversation until somebody takes it back.
    pub allowed: Vec<Allowed>,
    /// The private copy or the folder that was asked for.
    pub place: Place,
    /// The commit in the private copy that has the files that were taken along.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// The private copy isn't prepared, and no engine begins in it before a person says how to go
    /// on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unprepared: Option<Unprepared>,
    /// The branches that somebody asked for, in order.
    pub branches: Vec<Asks>,
    /// Messages that may have arrived. Nobody knows, and Flab doesn't send them again.
    pub unsure: Vec<String>,
    /// The main agent first, then the others in the order in which they began.
    pub agents: Vec<Agent>,
    /// What the engine says it uses.
    pub model: Option<String>,
    /// What was chosen for it, from the next message on. Without one, the engine picks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_model: Option<String>,
    /// How much effort that takes, as the engine says. Nothing if its model has no levels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The level that was chosen for it, from the next message on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_effort: Option<String>,
    pub mode: Option<Mode>,
    /// The mode that was chosen for it, if it only counts from the next message on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_mode: Option<String>,
    /// What the person read about its mode before the first message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown_mode: Option<ShownMode>,
    /// What the engine of its latest session is, and what it can do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<Description>,
    /// The mode that its latest session was opened with.
    pub opened: Option<Opened>,
    /// What runs although no turn is open. Missing if nothing does.
    pub runs_on: Option<RunsOn>,
    /// What a message can begin with after a `/`, as the engine last listed it.
    pub commands: Vec<String>,
    /// What the engine says that each of these does, by its name. Cut and cleaned. One that the
    /// engine says nothing about isn't in here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub command_descriptions: BTreeMap<String, String>,
    /// The main agent's list of tasks. Empty while there is none.
    #[serde(default, skip_serializing_if = "Tasks::is_empty")]
    pub tasks: Tasks,
    /// The engine's name for the session.
    pub session: Option<String>,
    /// All that the engine gave this conversation.
    pub sessions: Vec<String>,
    /// The work that its agents started at a service, as far as the record has it.
    pub started: Vec<Started>,
    /// Why the engine couldn't load the session, the last time it was asked to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
    pub usage: Usage,
    /// The lines of `said.jsonl` that this version of Flab can't read. Whatever a person said
    /// there isn't shown or sent.
    pub unread: usize,
    /// Somebody asked for this. Nothing works on it any more.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closing: Option<Closing>,
    /// Each time that somebody went back or undid that, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub backs: Vec<Went>,
    /// The conversation that this one went on from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aside_of: Option<AsideOf>,
    /// What going back and going on aside didn't do, for a conversation where one of them
    /// happened.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<&'static str>,
}

/// What became of a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    /// It waits to be sent. With the reason if it can't be.
    Waits(Option<String>),
    /// Its turn goes on.
    Works,
    /// Its turn is over. With ACP's reason, such as `end_turn` or `cancelled`.
    Ended(String),
    Interrupted,
    /// There is no such message, or somebody took it back.
    Gone,
}

/// A limit of the engine that a turn ran into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limited {
    /// When it counts until, if the engine named a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<Timestamp>,
}

/// A branch that somebody asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asks {
    /// The line that asks for it.
    pub id: String,
    /// Missing until it is there.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub branch: Option<Branch>,
    /// Why there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Permission,
    Form,
}

/// A question of an agent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Open {
    pub id: String,
    pub at: Timestamp,
    /// Who asks. The main one is [`MAIN`].
    pub agent: String,
    pub kind: Kind,
    /// As the engine sent it. All words in it are the engine's.
    pub request: Value,
    /// The answers that are possible to a request for permission.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Choice>,
    /// What "Allow in this conversation" would allow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub covers: Option<Covers>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allows: Option<Allows>,
    /// What there is to know about a request for permission beside its text, for showing it. A
    /// runner from before that wrote none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shows: Option<Shows>,
    /// It is a form with a field that Flab doesn't know.
    pub only_skip: bool,
}

/// What "Allow in this conversation" counts for, in the same words wherever somebody is asked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allows {
    /// For a button, such as `cargo test`, `changing files` or `this command`.
    pub short: String,
    /// Whole, such as `Commands that begin with cargo test`.
    pub rule: String,
}

/// Something that an engine may do again without asking.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Allowed {
    /// The answer that allowed it, which is what to name to take it back.
    pub answer: String,
    pub at: Timestamp,
    pub covers: Covers,
    #[serde(default)]
    pub allows: Allows,
    /// The request that it was given for.
    pub request: Value,
    /// How often it was used, the first time included.
    pub uses: usize,
}

/// What a conversation used, as far as the engine said.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub tokens: Option<Tokens>,
    pub cost: Option<Cost>,
    /// Agents below the main one whose tokens aren't in there.
    pub without_agents: usize,
    /// How full the context of the main agent is. Missing if the engine doesn't say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<ContextUse>,
}

/// In tokens, both as the engine said them last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextUse {
    pub used: u64,
    /// How much there is room for.
    pub size: u64,
    /// The engine may have taken this size without knowing it, so nothing should be warned from it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub size_unsure: bool,
    /// The engine said it before the latest turn, and nothing new since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub earlier: bool,
}

impl ContextUse {
    /// From a `usage_update`, where a size of 0 stands for one that isn't known.
    pub(crate) fn said(update: &Value) -> Option<Self> {
        let used = update["used"].as_u64()?;
        let size = update["size"].as_u64().filter(|size| *size > 0)?;
        Some(Self {
            used,
            size,
            size_unsure: false,
            earlier: false,
        })
    }
}

/// What an engine says runs without a prompt that waits for it, with `flab/running`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunsOn {
    /// A turn that the engine began by itself.
    pub by_itself: bool,
    /// Commands in the background.
    pub commands: Vec<String>,
    /// Since when there is at least one. An engine can fail to say that they ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
}

/// A message that went out.
#[derive(Debug, Clone)]
struct Turn {
    message: String,
    at: Timestamp,
    end: TurnEnd,
    /// Something else worked when it began, so words of the engine don't prove that it arrived.
    crowded: bool,
    /// The main agent did something.
    heard: bool,
    /// The engine said that it keeps the message for later, and hasn't said yet that it passed it
    /// on.
    queued: bool,
    /// It was cut short, and its message certainly never arrived.
    unsent: bool,
    /// When the record says that it ended. A turn that was cut short has none.
    ended: Option<Timestamp>,
    /// The files that each tool call of it showed an edit of, by the id of the call.
    edits: BTreeMap<String, Vec<String>>,
    /// What went wrong, if the engine answered with an error.
    failed: Option<String>,
    limit: Option<Limited>,
    /// The person ended it with "Stop".
    stopped: bool,
    /// The session of the engine that its message went into.
    session: Option<String>,
    /// The engine's name for the last of what that session had when it ended.
    point: Option<String>,
    /// Going back left it behind.
    left: bool,
}

/// One time that somebody went back, or undid that.
#[derive(Debug, Clone)]
struct Gone {
    said: String,
    /// Missing if nothing was changed, because it failed before that.
    going: Option<Box<Going>>,
    /// The files that stayed as they were, or why it failed. Missing while it goes on.
    end: Option<std::result::Result<Vec<Left>, String>>,
    /// The turns that it left behind, by their index.
    left_turns: Vec<usize>,
    /// How many turns there were then.
    turns_then: usize,
    /// What the conversation went on with before.
    session: Option<String>,
    fork: Option<Fork>,
    undone: bool,
}

/// What there was before somebody went back, and what that made of the folder.
pub(super) struct Before {
    pub keep: (String, Vec<LeftOut>),
    /// What the files were to become.
    pub went: (String, Vec<LeftOut>),
    /// The paths that stayed as they were all the same.
    pub left_as_it_was: Vec<String>,
    pub session: Option<String>,
    pub fork: Option<Fork>,
}

/// A time that somebody went back, or undid that, as a page shows it. See
/// `docs/decisions/0061-a-conversation.md#going-back-and-going-on-aside`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Went {
    /// The line that asked for it.
    pub id: String,
    /// The message before which it goes on. Missing for an undo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// The one that it undid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub undoes: Option<String>,
    pub state: WentState,
    /// Why nothing came of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// The files that stayed as they were, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Left>,
    /// The files that had changed while no turn ran, and changed back too. Undo brings those
    /// changes back.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// Somebody undid it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    /// It can be undone now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_undo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WentState {
    Going,
    Done,
    Failed,
}

/// The conversation that this one went on from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsideOf {
    pub conversation: String,
    /// The message before which it left off. Missing if it went on from where that one was.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// How many turns of that one it has the history of.
    pub turns: u32,
    /// Its files and the history are there.
    pub ready: bool,
    /// Why they aren't. It is tried again with the next message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// The files that it doesn't have as they were there, and why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Left>,
}

/// What going back and going on aside don't do, in words for a person.
pub const LIMITS: [&str; 4] = [
    "Ignored files, files over 5 MB and files with private names aren't kept by Flab. They stay as \
     they are.",
    "Commits and what is staged in Git stay as they are.",
    "Only files go back. What was run, and what was done elsewhere, stays done.",
    "After \"Remove the copy\" there is nothing to go back to.",
];

/// A message that the runner tried to add to a turn.
#[derive(Debug, Clone)]
struct Added {
    message: String,
    /// The number of the turn.
    turn: u32,
    /// The main agent did something in this turn before.
    heard: bool,
    /// Nothing while it is under way.
    became: Option<Joined>,
    why: Option<String>,
}

impl Added {
    /// Whether the engine has it, or may have it.
    fn is_out(&self) -> bool {
        self.became.is_none_or(Joined::is_out)
    }
}

#[derive(Debug, Clone, PartialEq)]
enum TurnEnd {
    Open,
    /// In ACP's words.
    Ended(String),
    Interrupted,
}

/// A question of an agent, whether or not it is still open.
#[derive(Debug, Clone)]
struct Asked {
    id: String,
    at: Timestamp,
    agent: String,
    kind: Kind,
    request: Value,
    same: Option<Same>,
    /// What the runner said that a yes would count for, if that is more than the same request.
    wide: Option<Wide>,
    shows: Option<Shows>,
    end: AskedEnd,
    /// When it was answered.
    answered: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq)]
enum AskedEnd {
    Open,
    /// With the id of what somebody said, if somebody did.
    Answered(Option<String>),
    /// Whoever asked is gone.
    Lost,
}

/// What an engine gets for its question.
#[derive(Debug, PartialEq)]
pub enum Answer {
    /// The engine's name for the option. Without one, there is none that fits.
    Permission(Option<String>),
    /// The values, or nothing to skip it.
    Form(Option<Map<String, Value>>),
}

/// How many characters of the person's last message a list has.
const WANTED: usize = 300;
/// The same for what came back, and for why something didn't.
const CAME: usize = 1_000;

/// What the main agent does by itself within this time of the last thing is one burst.
const BURST: SignedDuration = SignedDuration::from_secs(60);

/// Why a private copy waits for a person before it is prepared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unprepared {
    /// The command that failed. Missing if none was started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub reason: String,
    /// The end of what that command printed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub output: String,
    /// What would run on another try.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Talk {
    pub about: Conversation,
    said_file: Tail,
    events_file: Tail,

    said: Vec<Said>,
    /// All lines, also those that can't be read.
    lines: usize,
    /// Those of `events.jsonl`.
    recorded: usize,
    /// The line of the latest thing that makes another try worth it.
    tries_again: usize,

    turns: Vec<Turn>,
    /// In the order in which the runner tried it. One that the turn didn't take can be here again.
    added: Vec<Added>,
    agents: Agents,
    asked: Vec<Asked>,
    /// The engine said how full the context is since the latest message went out.
    context_is_new: bool,
    /// The turn is over, and something may still work.
    settling: bool,
    /// Something was sent since a tree was last taken after what it began.
    pub(super) lacks_tree: bool,
    /// The engine couldn't be asked when Flab last waited for agents of the latest turn.
    unasked: bool,
    /// When the main agent waited for others, and each burst of what it did by itself meanwhile.
    /// The wait that goes on is the last one, without an end.
    waits: Vec<Span>,
    last: Timestamp,
    /// The time of the latest event, also of the engine's words.
    heard: Timestamp,
    /// Its line.
    heard_line: usize,
    /// See [`Report::mark`]. Twice the line of what came, and one more than that for what no line
    /// says, so it is between that line and the next one.
    mark: u64,
    /// When the latest work ended.
    over: Option<Timestamp>,
    /// The end of what the main agent said in the latest turn.
    words: String,
    /// It did something else since, so its next words begin anew.
    words_ended: bool,
    interrupted: Option<String>,
    held: Option<(usize, String)>,
    /// The ids of the "Stop"s that were done.
    stopped: HashSet<String>,
    /// What came of each line that asked to stop one agent, by its id.
    agent_stops: HashMap<String, (StopState, Option<String>)>,
    session: Option<String>,
    /// How many turns there were when the latest session was first opened.
    turns_before_session: usize,
    /// All that were opened for this conversation, each once.
    sessions: Vec<String>,
    /// Those that the engine was asked to delete and nothing is known of yet.
    asking_to_delete: Vec<String>,
    /// Those that it answered for, or that it can't be asked about, with why it has them still.
    asked_to_delete: Vec<(String, Option<String>)>,
    /// Nobody knows about one of them.
    deletion_unknown: bool,
    lost: Option<String>,
    harness: Option<Description>,
    model: Option<String>,
    effort: Option<String>,
    mode: Option<Mode>,
    opened: Option<Opened>,
    /// The title that the engine gave the session of the main agent.
    named: Option<String>,
    /// Each time that somebody went back or undid that, in the order in which it began.
    gone: Vec<Gone>,
    /// The copy that the engine makes when it opens the next session.
    fork: Option<Fork>,
    /// The session is a copy that has history, also before a message of its own.
    copied: bool,
    /// A copy that was opened and in which no turn has ended. An engine may not have kept it.
    unproven: Option<String>,
    /// The files of the conversation that went on aside are there.
    brought: bool,
    /// Its engine's session is copied.
    forked: bool,
    brought_left: Vec<Left>,
    /// Why that failed, and how much was said then.
    aside_failed: Option<(usize, String)>,
    /// The latest choice of a mode that the engine took.
    mode_from: Option<String>,
    /// With Flab's own full access: the mode of the engine over which it lies, or nothing if the
    /// engine has none.
    within: Option<String>,
    runs_on: RunsOn,
    commands: Vec<String>,
    command_descriptions: BTreeMap<String, String>,
    /// The latest list of the main agent, and the calls that will set the next one.
    tasks: Tasks,
    list_calls: ListCalls,
    usage: Usage,
    /// How often an engine was started.
    pub engines: u32,
    /// The private copy or the empty folder is there.
    pub has_place: bool,
    base: Option<String>,
    /// The private copy is there, and what the product names to prepare it hasn't gone through.
    pub unprepared: bool,
    /// A runner runs what prepares it.
    preparing: bool,
    /// Why it waits for a person.
    prepare_failed: Option<Unprepared>,
    /// The end of what the latest command that prepares it printed.
    prepare_printed: String,
    /// The choices of a person about it that the runner acted on.
    prepare_answered: HashSet<String>,
    /// What came of the branches, in the order in which somebody asked for them.
    branches: Vec<std::result::Result<Branch, String>>,
    /// The one that is about to be created.
    planned: Option<Branch>,
    starts: Starts,
    unread: usize,
}

impl Asked {
    /// What "Allow in this conversation" counts for. Nothing if it isn't possible.
    fn covers(&self) -> Option<Covers> {
        let same = self.same.as_ref()?;
        Some(match &self.wide {
            None => same.covers,
            Some(Wide::Commands { .. }) => Covers::Commands,
            Some(Wide::Reads) => Covers::Reads,
            Some(Wide::Changes) => Covers::Changes,
            Some(Wide::Server { .. }) => Covers::Server,
        })
    }

    fn allows(&self) -> Option<Allows> {
        let (short, rule) = match (&self.wide, self.covers()?) {
            (Some(Wide::Commands { begin }), _) => {
                (begin.clone(), format!("Commands that begin with {begin}"))
            }
            (Some(Wide::Server { address }), _) => {
                let name = address.split_once("://").map_or("", |(_, name)| name);
                (name.to_owned(), format!("Reading from {address}"))
            }
            (_, covers) => {
                let (short, rule) = match covers {
                    Covers::Reads => ("reading files", "Reading files in this folder"),
                    Covers::Changes => ("changing files", "Changing files in this folder"),
                    Covers::Command => ("this command", "Exactly this command"),
                    Covers::Read => ("this file", "Reading this file"),
                    Covers::Change => ("this file", "Changing this file"),
                    Covers::Exactly | Covers::Commands | Covers::Server => ("this", "Exactly this"),
                };
                (short.to_owned(), rule.to_owned())
            }
        };
        Some(Allows { short, rule })
    }

    /// Whether a yes to this one for the conversation is a yes to the other one too.
    fn is_yes_to(&self, other: &Self) -> bool {
        let is_same = self.same.is_some() && self.same == other.same;
        is_same || (self.wide.is_some() && self.wide == other.wide)
    }

    fn report(&self) -> Open {
        let mut answers = Vec::new();
        let mut only_skip = false;
        match self.kind {
            Kind::Permission => {
                if option(&self.request, ONCE).is_some() {
                    answers.push(Choice::Once);
                }
                if self.same.is_some() {
                    answers.push(Choice::Conversation);
                }
                answers.push(Choice::No);
            }
            Kind::Form => {
                let form = form::fields(&self.request);
                only_skip = !form.is_some_and(|form| form::is_known(&form));
            }
        }
        Open {
            id: self.id.clone(),
            at: self.at,
            agent: self.agent.clone(),
            kind: self.kind,
            request: self.request.clone(),
            answers,
            covers: self.covers(),
            allows: self.allows(),
            shows: self.shows.clone(),
            only_skip,
        }
    }
}

/// The only kind of option that Flab ever chooses to allow something.
const ONCE: &str = "allow_once";

/// The option that says yes to this request, once, if it is an approval of something that the engine is
/// about to do. Nothing for what Flab doesn't know as one: a plan that wants to go on in another mode,
/// several ways to say yes, or none to say no.
pub(super) fn allows_once(request: &Value) -> Option<&str> {
    let options = request["options"].as_array()?;
    let refuses =
        |one: &Value| matches!(one["kind"].as_str(), Some("reject_once" | "reject_always"));
    let goes_on = request["toolCall"]["kind"] == "switch_mode";
    option(request, ONCE).filter(|_| options.iter().any(refuses) && !goes_on)
}

/// The engine's name for its option of this kind. Nothing if there are two, because nobody knows
/// what the difference is.
fn option<'a>(request: &'a Value, kind: &str) -> Option<&'a str> {
    let mut all = request["options"].as_array()?.iter();
    let option = all.find(|option| option["kind"] == kind)?;
    let is_only = !all.any(|option| option["kind"] == kind);
    option["optionId"].as_str().filter(|_| is_only)
}

/// Whether a runner works on this conversation. The system knows, however the runner ended.
///
/// Ask this only after [`say`](super::say): then either that runner sees what was said, or this says
/// that there is none.
pub fn has_runner(dir: &Path) -> Result<bool> {
    match record::is_locked(dir) {
        // It never had one.
        Err(Error::File { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
            Ok(false)
        }
        locked => locked,
    }
}

/// A conversation as it is now.
#[derive(Debug)]
pub struct Look {
    pub about: Conversation,
    /// The key of the first message, which is the one that the conversation was made with.
    pub key: Option<String>,
    /// The messages that weren't sent yet.
    pub waiting: Vec<Said>,
    /// Why some of these wait, which were to be added to the turn that works. By their ids.
    pub why_they_wait: BTreeMap<String, String>,
    /// The messages that are on their way into the turn that works. It may still not take them.
    pub adding: Vec<Said>,
    /// The ids of all that went out, or are on their way.
    pub sent: HashSet<String>,
    pub report: Report,
    /// The first line of the first message, and the title that this message would give.
    pub beginning: Option<String>,
    /// The title that a person gave it on Flab's page, if it still counts. Words that they chose as
    /// a name, so they can be shown where nothing of the conversation may be.
    pub named: Option<String>,
}

/// Looks at one conversation again and again, and reads only what is new.
#[derive(Debug, Default)]
pub struct Watch {
    talk: Option<Talk>,
}

impl Watch {
    /// The same as [`inspect`](super::inspect), with a little more.
    pub fn look(&mut self, dir: &Path) -> Result<Look> {
        let (mut talk, alive) = loop {
            let alive = has_runner(dir)?;
            // Files that only grow can still be replaced by a person.
            let mut talk = match self.talk.take() {
                Some(talk) if talk.said_file.is_same() && talk.events_file.is_same() => talk,
                _ => Talk::load(dir)?,
            };
            // This one never changes, unless a person does it.
            talk.about = Conversation::load(dir)?;
            talk.read()?;
            if has_runner(dir)? == alive {
                self.talk = Some(talk.clone());
                break (talk, alive);
            }
            self.talk = Some(talk);
        };
        if !alive {
            talk.lose("the runner went away");
        }
        let key = talk.said().next().and_then(|said| said.key.clone());
        let waiting = talk.waiting().cloned().collect();
        let why_they_wait = talk.why_they_wait();
        let adding = talk.adding().cloned().collect();
        let sent = talk.sent().map(|(message, _)| message.to_owned());
        let sent = sent.collect();
        let report = talk.report(alive);
        let beginning = talk.beginning();
        let named = talk.named_by_person();
        Ok(Look {
            about: talk.about,
            key,
            waiting,
            why_they_wait,
            adding,
            sent,
            report,
            beginning,
            named,
        })
    }
}

impl Talk {
    /// Claude Code copies its history when it opens a session, so that is still to come.
    fn begins_as_a_copy(&mut self) {
        let from = self.about.from.as_ref();
        let claude = from.filter(|from| from.harness.as_deref() == Some("claude"));
        self.fork = claude.and_then(|from| from.history.clone());
    }

    pub fn load(dir: &Path) -> Result<Self> {
        let about = Conversation::load(dir)?;
        let mut talk = Self {
            last: about.at,
            heard: about.at,
            heard_line: 0,
            mark: 0,
            over: None,
            words: String::new(),
            words_ended: false,
            about,
            said_file: Tail::new(dir.join(SAID)),
            events_file: Tail::new(dir.join(record::EVENTS)),
            said: Vec::new(),
            lines: 0,
            recorded: 0,
            tries_again: 0,
            turns: Vec::new(),
            added: Vec::new(),
            agents: Agents::default(),
            asked: Vec::new(),
            context_is_new: false,
            settling: false,
            lacks_tree: false,
            unasked: false,
            waits: Vec::new(),
            interrupted: None,
            held: None,
            stopped: HashSet::new(),
            agent_stops: HashMap::new(),
            session: None,
            turns_before_session: 0,
            sessions: Vec::new(),
            asking_to_delete: Vec::new(),
            asked_to_delete: Vec::new(),
            deletion_unknown: false,
            lost: None,
            harness: None,
            model: None,
            effort: None,
            mode: None,
            mode_from: None,
            within: None,
            opened: None,
            named: None,
            gone: Vec::new(),
            fork: None,
            copied: false,
            unproven: None,
            brought: false,
            forked: false,
            brought_left: Vec::new(),
            aside_failed: None,
            runs_on: RunsOn::default(),
            commands: Vec::new(),
            command_descriptions: BTreeMap::new(),
            tasks: Tasks::default(),
            list_calls: ListCalls::new(),
            usage: Usage::default(),
            engines: 0,
            has_place: false,
            base: None,
            unprepared: false,
            preparing: false,
            prepare_failed: None,
            prepare_printed: String::new(),
            prepare_answered: HashSet::new(),
            branches: Vec::new(),
            planned: None,
            starts: Starts::default(),
            unread: 0,
        };
        talk.begins_as_a_copy();
        talk.read()?;
        Ok(talk)
    }

    /// All that is known, and whether a runner works on it.
    pub fn look(dir: &Path) -> Result<(Self, bool)> {
        loop {
            // Before and after, because a runner can begin or end while this reads.
            let alive = has_runner(dir)?;
            let mut talk = Self::load(dir)?;
            if has_runner(dir)? == alive {
                if !alive {
                    talk.lose("the runner went away");
                }
                return Ok((talk, alive));
            }
        }
    }

    /// Reads what is new in both files. Returns the lines of `said.jsonl` that this version doesn't
    /// understand.
    pub fn read(&mut self) -> Result<Vec<String>> {
        let mut unknown = Vec::new();
        for line in self.said_file.next()? {
            self.lines += 1;
            match serde_json::from_slice::<Said>(&line) {
                Ok(said) => self.add_said(said),
                Err(_) => {
                    self.unread += 1;
                    unknown.push(String::from_utf8_lossy(&line).into_owned());
                }
            }
        }
        for line in self.events_file.next()? {
            self.recorded += 1;
            if let Some((at, event)) = record::parse(&line).next() {
                self.add_event(at, event);
            }
        }
        Ok(unknown)
    }

    pub(super) fn add_said(&mut self, said: Said) {
        self.last = self.last.max(said.at);
        if said.what.tries_again() {
            self.tries_again = self.lines;
        }
        self.said.push(said);
    }

    /// The size of a context is the model's, so what was said of another one's doesn't count.
    fn now_uses(&mut self, model: Option<String>) {
        if let (Some(before), Some(now)) = (&self.model, &model)
            && before != now
        {
            self.usage.context = None;
        }
        self.model = model;
    }

    /// The commands of the engine, from its latest list. A name is what a person sends, so one
    /// that couldn't be shown and sent as it is is left out, and not changed.
    fn lists(&mut self, commands: &Value) {
        let commands = commands.as_array().into_iter().flatten();
        let named = commands.filter_map(|one| {
            let name = one["name"].as_str().filter(|name| fits(name))?;
            let says = one["description"].as_str().and_then(described);
            Some((name.to_owned(), says))
        });
        let named: Vec<_> = named.take(MOST_COMMANDS).collect();
        self.commands = named.iter().map(|(name, _)| name.clone()).collect();
        let described = named.into_iter();
        self.command_descriptions = described
            .filter_map(|(name, says)| Some((name, says?)))
            .collect();
    }

    fn add_event(&mut self, at: Timestamp, event: Event) {
        // A tree is Flab's own note. Nothing happened in the conversation with it.
        if let Event::TreeKept { moments, .. } | Event::TreeFailed { moments, .. } = event {
            let is_after = |one: &TreeMoment| one.turn > 0 && one.moment == Moment::After;
            self.lacks_tree &= !moments.iter().any(is_after);
            return;
        }
        if !matches!(event, Event::EngineNotified { .. }) {
            self.last = self.last.max(at);
        }
        // A new runner says when it began, and not when the one before it stopped.
        let new_runner = matches!(event, Event::RunnerStarted { .. });
        if !new_runner {
            (self.heard, self.heard_line) = (at, self.recorded);
        }
        match event {
            Event::RunnerStarted { .. } => {
                self.lose_at("the runner went away", Some(at));
                self.held = None;
                self.preparing = false;
            }
            Event::WorktreeCreated { base, .. } => {
                self.has_place = true;
                self.base = base;
                self.unprepared = self.about.prepare.is_some();
            }
            Event::PrepareStarting { .. } => {
                self.preparing = true;
                self.prepare_failed = None;
                self.prepare_printed.clear();
            }
            Event::PrepareFinished { end, .. } => self.prepare_printed = end,
            Event::PrepareFailed { command, reason } => {
                self.preparing = false;
                let output = command.as_ref().map(|_| self.prepare_printed.clone());
                self.prepare_failed = Some(Unprepared {
                    command,
                    reason,
                    output: output.unwrap_or_default(),
                    commands: Vec::new(),
                });
            }
            Event::PrepareAnswered { said } => {
                self.prepare_answered.insert(said);
                self.prepare_failed = None;
            }
            Event::PrepareDone { .. } => {
                self.preparing = false;
                self.unprepared = false;
                self.prepare_failed = None;
            }
            Event::BranchCreating(branch) => self.planned = Some(branch),
            Event::BranchCreated(branch) => {
                self.planned = None;
                self.branches.push(Ok(branch));
            }
            Event::BranchFailed { reason } => {
                self.planned = None;
                self.branches.push(Err(reason));
            }
            Event::EngineStarting { .. } => self.engines += 1,
            Event::EngineStarted { .. } => self.agents.prompt(),
            Event::EngineExited { .. } => {
                // Ending the engine is how "Stop" ends these, so that interrupts nothing.
                if self.open_stops().next().is_some() {
                    if self.runs_on.by_itself {
                        self.usage.context = None;
                    }
                    self.runs_on = RunsOn::default();
                }
                self.lose_at("the engine ended", Some(at));
            }
            Event::SessionOpened { session } => {
                self.agents.open(&session);
                if self.fork.is_some()
                    && let Some(unproven) = self.unproven.replace(session.clone())
                {
                    self.sessions.retain(|one| *one != unproven);
                }
                if !self.sessions.contains(&session) {
                    self.sessions.push(session.clone());
                }
                if self.session.as_ref() != Some(&session) {
                    self.usage.context = None;
                    self.turns_before_session = self.turns.len();
                    self.tasks = Tasks::default();
                    self.list_calls.clear();
                }
                self.session = Some(session);
                self.harness = None;
                self.lost = None;
            }
            Event::SessionDescribed { harness } => self.harness = harness,
            Event::SessionForked { session, .. } => {
                self.sessions.push(session.clone());
                self.session = Some(session);
                (self.fork, self.copied, self.forked) = (None, true, true);
            }
            Event::BackStarting(going) => {
                if let Some(session) = &going.session
                    && !self.sessions.contains(session)
                {
                    self.sessions.push(session.clone());
                }
                let gone = Gone {
                    said: going.said.clone(),
                    going: Some(going),
                    end: None,
                    left_turns: Vec::new(),
                    turns_then: self.turns.len(),
                    session: self.session.clone(),
                    fork: self.fork.clone(),
                    undone: false,
                };
                self.gone.push(gone);
            }
            Event::BackDone { said, left, .. } => self.went_back(&said, left),
            Event::BackFailed { said, reason } => {
                if let Some(gone) = self.gone.iter_mut().find(|gone| gone.said == said) {
                    gone.end = Some(Err(reason));
                } else {
                    self.gone.push(Gone {
                        said,
                        going: None,
                        end: Some(Err(reason)),
                        left_turns: Vec::new(),
                        turns_then: self.turns.len(),
                        session: None,
                        fork: None,
                        undone: false,
                    });
                }
            }
            Event::AsideBrought { left } => {
                self.brought = true;
                self.brought_left = left;
                self.aside_failed = None;
            }
            Event::AsideFailed { reason, lines } => self.aside_failed = Some((lines, reason)),
            Event::SessionLost { reason, .. } => {
                self.usage.context = None;
                self.tasks = Tasks::default();
                self.lost = Some(reason);
            }
            Event::SessionDeleting { session } => self.asking_to_delete.push(session),
            Event::SessionUnknown { session } => {
                self.deletion_unknown = true;
                self.asked_to_delete.push((session, None));
            }
            Event::SessionDeleted { session } => self.asked_to_delete.push((session, None)),
            Event::SessionKept { session, reason } => {
                self.asked_to_delete.push((session, Some(reason)));
            }
            Event::ModelSet { model, effort } => {
                self.now_uses(model);
                self.effort = effort;
            }
            Event::ModeSet {
                mode,
                modes,
                chosen,
                within,
            } => {
                self.within = within;
                self.opened = mode.clone().map(|mode| Opened { at, mode, modes });
                self.mode_from = chosen.or(self.mode_from.take());
                self.mode = mode;
            }
            Event::MessageSending { message, .. } => {
                self.lacks_tree = true;
                let crowded = self.settling;
                self.unasked = false;
                self.settling = false;
                self.context_is_new = false;
                self.interrupted = None;
                self.close_wait(at);
                self.words.clear();
                self.words_ended = false;
                self.turns.push(Turn {
                    message,
                    at,
                    end: TurnEnd::Open,
                    crowded,
                    heard: false,
                    queued: false,
                    unsent: false,
                    ended: None,
                    edits: BTreeMap::new(),
                    failed: None,
                    limit: None,
                    stopped: false,
                    session: self.session.clone(),
                    point: None,
                    left: false,
                });
            }
            Event::MessageAdding { message, turn } => {
                let heard = self.turns.last().is_some_and(|turn| turn.heard);
                self.added.push(Added {
                    message,
                    turn,
                    heard,
                    became: None,
                    why: None,
                });
            }
            Event::MessageAdded {
                message,
                turn,
                became,
                why,
            } => self.now_is(&message, turn, became, why),
            Event::EngineNotified {
                method,
                params,
                replay: false,
            } => {
                if let Some(point) = params["update"]["_meta"]["flab/point"].as_str()
                    && let Some(turn) = self.turns.last_mut()
                {
                    turn.point = Some(point.to_owned());
                }
                let speaker = self.agents.hear(at, &method, &params);
                match &speaker {
                    Speaker::Main => self.starts.hear(MAIN, &params["update"]),
                    Speaker::Agent(agent) => self.starts.hear(agent, &params["update"]),
                    Speaker::Nobody => {}
                }
                if speaker == Speaker::Main
                    && let Some(now) = engine::settings_in(&params["update"])
                {
                    if let Some(mode) = now.mode {
                        // It lies over that one, and ends as soon as the engine is in another.
                        if !(self.is_allowed_all() && self.within.as_ref() == Some(&mode.mode)) {
                            self.within = None;
                            self.mode = Some(mode);
                        }
                        if let Some(opened) = &mut self.opened {
                            let gives = opened.modes.iter().any(models::is_flabs);
                            opened.modes = match gives {
                                true => models::with_full_access(now.modes),
                                false => now.modes,
                            };
                        }
                    }
                    if now.model.is_some() {
                        self.now_uses(now.model);
                        self.effort = now.effort;
                    }
                }
                if speaker == Speaker::Main
                    && let Some((message, became)) = Joined::said_in(&params["update"])
                    && let Some(turn) = self.added_to(message)
                {
                    self.now_is(message, turn, became, None);
                }
                let meta = &params["update"]["_meta"];
                if let Ok(mut runs_on) =
                    serde_json::from_value::<RunsOn>(meta["flab/running"].clone())
                {
                    let since = self.runs_on.since.unwrap_or(at);
                    runs_on.since = (!runs_on.commands.is_empty()).then_some(since);
                    let ran = self.runs_on();
                    self.runs_on = runs_on;
                    if ran && !self.runs_on() {
                        self.over = Some(at);
                    }
                }
                if speaker == Speaker::Main
                    && params["update"]["sessionUpdate"] == "session_info_update"
                    && let Some(title) = params["update"].get("title")
                {
                    self.hear_title(title);
                }
                if speaker == Speaker::Main
                    && params["update"]["sessionUpdate"] == "available_commands_update"
                {
                    self.lists(&params["update"]["availableCommands"]);
                }
                let harness = harness::of_record(self.harness.as_ref(), &self.about.engine.command);
                if speaker == Speaker::Main
                    && let Some(context) = harness.context_in(&params["update"])
                {
                    self.usage.context = context;
                    self.context_is_new = true;
                }
                if speaker == Speaker::Main
                    && let Some(tasks) = harness.tasks_in(&params["update"], &mut self.list_calls)
                {
                    self.tasks = tasks;
                }
                if speaker == Speaker::Main
                    && let Some(queued) = meta["flab/queued"].as_bool()
                    && let Some(turn) = self.turns.last_mut()
                    && turn.end == TurnEnd::Open
                {
                    turn.queued = queued;
                }
                // Of a turn that the engine began by itself, which no answer to a prompt counts.
                if let Ok(tokens) = serde_json::from_value::<Tokens>(meta["flab/tokens"].clone()) {
                    self.usage.tokens.get_or_insert_default().add(&tokens);
                }
                if let Some(turn) = self.turns.last_mut() {
                    note_edits(&mut turn.edits, &params["update"]);
                }
                let kind = params["update"]["sessionUpdate"].as_str();
                let acts = matches!(
                    kind,
                    Some(
                        "agent_message_chunk"
                            | "agent_thought_chunk"
                            | "tool_call"
                            | "tool_call_update"
                    )
                );
                if speaker == Speaker::Main
                    && acts
                    && let Some(turn) = self.turns.last_mut()
                    // What it does while the message waits isn't an answer to it.
                    && !(turn.end == TurnEnd::Open && turn.queued)
                {
                    turn.heard = true;
                    note_words(&mut self.words, &mut self.words_ended, &params["update"]);
                    // Outside of a turn, it goes on by itself, and doesn't wait any more.
                    if turn.end != TurnEnd::Open {
                        let stopped = turn.stopped;
                        if self.settling {
                            self.woke(at);
                        }
                        // There is something to read only in words, and the last ones before a
                        // "Stop" are what the person ended.
                        let says = kind == Some("agent_message_chunk")
                            && params["update"]["content"]["text"]
                                .as_str()
                                .is_some_and(|text| !text.trim().is_empty());
                        if says && !stopped && !self.is_stopping(Some(at)) {
                            self.comes();
                        }
                    }
                }
            }
            Event::TurnEnded {
                stop_reason, error, ..
            } => {
                self.over = Some(at);
                self.words_ended = true;
                // An engine can answer a cancel with an error too.
                let stopped = (stop_reason == "cancelled" || stop_reason == "error")
                    && self.is_stopping(Some(at));
                if !stopped {
                    self.comes();
                } else if !self.context_is_new {
                    self.usage.context = None;
                }
                if let Some(turn) = self.turns.last_mut() {
                    let failed = stop_reason == "error" && !stopped;
                    turn.failed = failed.then(|| error.unwrap_or_default());
                    turn.stopped = stopped;
                    turn.end = TurnEnd::Ended(stop_reason);
                    turn.ended = Some(at);
                }
                // The runner always waits then, and says so with the next event.
                self.settling = self.agents.helped();
                self.prove();
            }
            Event::AgentsWaiting { unasked } => {
                self.unasked = unasked;
                self.settling = true;
                self.wait(at);
            }
            Event::AgentsSettled { .. } => {
                self.over = Some(at);
                self.settling = false;
                self.close_wait(at);
                let lost: Vec<_> = self.agents.in_background().map(str::to_owned).collect();
                for agent in lost {
                    self.agents.lose(&agent);
                }
            }
            Event::TurnInterrupted {
                reason,
                turn,
                unsent,
            } => {
                self.lose_at(&reason, Some(at));
                if self.turns.last().is_some_and(|turn| turn.heard) {
                    self.prove();
                }
                if turn == self.turn()
                    && let Some(turn) = self.turns.last_mut()
                {
                    turn.unsent = unsent;
                }
                self.interrupted = Some(reason);
            }
            Event::Stopped { stop } => {
                self.over = Some(at);
                self.stopped.insert(stop);
                self.interrupted = None;
                self.settling = false;
                self.close_wait(at);
            }
            Event::AgentStopEnded {
                stop, came, why, ..
            } => {
                self.agent_stops.insert(stop, (came, why));
            }
            Event::PermissionWaiting {
                id,
                request,
                leads_away,
                wide,
                shows,
            } => {
                // What was allowed before says nothing about where this one leads.
                let same = Same::of(&request).filter(|_| !leads_away);
                // Without it, "Allow in this conversation" isn't possible for this one.
                let same = same.filter(|_| option(&request, ONCE).is_some());
                self.add_asked(id, at, Kind::Permission, request, same);
                if let Some(asked) = self.asked.last_mut() {
                    asked.wide = wide.filter(|_| asked.same.is_some());
                    asked.shows = shows;
                }
                self.asks_the_person();
            }
            Event::FormWaiting { id, request } => {
                self.add_asked(id, at, Kind::Form, request, None);
                self.asks_the_person();
            }
            Event::PermissionAnswering {
                request: Some(request),
                answer,
                ..
            }
            | Event::FormAnswering {
                request, answer, ..
            } => {
                let mut asked = self.asked.iter_mut();
                if let Some(asked) = asked.find(|asked| asked.id == request) {
                    asked.end = AskedEnd::Answered(answer);
                    asked.answered = Some(at);
                }
            }
            Event::MessagesHeld { reason, lines } => {
                self.comes();
                self.over = Some(at);
                self.held = Some((lines, reason));
            }
            Event::LimitReached { until } => {
                if let Some(turn) = self.turns.last_mut() {
                    turn.limit = Some(Limited { until });
                }
            }
            Event::Usage(usage) => {
                if let Some(tokens) = &usage.tokens {
                    let all = self.usage.tokens.get_or_insert_default();
                    all.add(tokens);
                }
                self.usage.cost = usage.session_cost.or(self.usage.cost.take());
            }
            _ => {}
        }
        if new_runner {
            (self.heard, self.heard_line) = (at, self.recorded);
        }
    }

    /// A copy in which a turn came so far is one that the engine keeps.
    fn prove(&mut self) {
        if self.fork.is_some() && self.session.is_some() {
            (self.fork, self.unproven, self.copied) = (None, None, true);
        }
    }

    /// The files are back, and the conversation goes on with another session.
    fn went_back(&mut self, said: &str, left: Vec<Left>) {
        let Some(at) = self.gone.iter().position(|gone| gone.said == said) else {
            return;
        };
        let Some(going) = self.gone[at].going.clone() else {
            return;
        };
        self.gone[at].end = Some(Ok(left));
        if let Some(first) = going.turn {
            let turns = self.turns.iter_mut().enumerate();
            let left = turns.filter(|(number, turn)| *number + 1 >= first as usize && !turn.left);
            self.gone[at].left_turns = left
                .map(|(number, turn)| {
                    turn.left = true;
                    number
                })
                .collect();
            self.gone[at].turns_then = self.turns.len();
        } else {
            let undone = self.said().find_map(|one| match &one.what {
                What::Undo { back } if one.id == said => Some(back.clone()),
                _ => None,
            });
            let all = self.gone.iter_mut();
            if let Some(gone) = all
                .into_iter()
                .find(|gone| Some(&gone.said) == undone.as_ref())
            {
                gone.undone = true;
                for number in &gone.left_turns {
                    if let Some(turn) = self.turns.get_mut(*number) {
                        turn.left = false;
                    }
                }
            }
        }
        self.session = going.session;
        self.fork = going.fork;
        self.copied = self.session.is_some();
        self.unproven = None;
        self.turns_before_session = 0;
        self.usage.context = None;
        self.context_is_new = false;
        self.tasks = Tasks::default();
        self.list_calls.clear();
        (self.lost, self.held, self.interrupted) = (None, None, None);
        self.lacks_tree = false;
        self.words.clear();
    }

    /// The first line that asks to go back or to undo that, and that nothing came of yet.
    pub fn next_back(&self) -> Option<&Said> {
        if self.closing().is_some() {
            return None;
        }
        self.said().find(|said| {
            let asks = matches!(said.what, What::Back { .. } | What::Undo { .. });
            let mut gone = self.gone.iter();
            asks && !gone.any(|gone| gone.said == said.id && gone.end.is_some())
        })
    }

    /// What was already decided for such a line, if the runner stopped in the middle.
    pub(super) fn going(&self, said: &str) -> Option<&Going> {
        let mut gone = self.gone.iter();
        gone.find(|gone| gone.said == said && gone.end.is_none())
            .and_then(|gone| gone.going.as_deref())
    }

    /// What was decided when somebody went back as `back` says, and what the conversation went on
    /// with before.
    pub(super) fn before_going(&self, back: &str) -> Option<Before> {
        let gone = self.gone.iter().find(|gone| gone.said == back)?;
        let going = gone.going.as_deref()?;
        let left = match &gone.end {
            Some(Ok(left)) => left.iter().map(|one| one.path.clone()).collect(),
            _ => Vec::new(),
        };
        Some(Before {
            keep: (going.keep.clone(), going.keep_left_out.clone()),
            went: (going.to.clone(), going.to_left_out.clone()),
            left_as_it_was: left,
            session: gone.session.clone(),
            fork: gone.fork.clone(),
        })
    }

    /// The number of the turn that began with this message, if nothing left it behind.
    pub(super) fn turn_of(&self, message: &str) -> Option<u32> {
        let mut turns = self.turns.iter();
        let at = turns.position(|turn| turn.message == message && !turn.left)?;
        u32::try_from(at + 1).ok()
    }

    /// The turn that a person means who names a message to go on from.
    pub(super) fn target(&self, message: &str) -> Result<u32> {
        let refuse = |why: &str| Err(Error::Refused(why.to_owned()));
        if let Some(turn) = self.turn_of(message) {
            return Ok(turn);
        }
        let mut added = self.added.iter();
        if added.any(|one| one.message == message && one.is_out()) {
            refuse("this message went into the turn of an earlier one. Take that one instead")
        } else if self.turns.iter().any(|turn| turn.message == message) {
            refuse("going back left this message behind already. Undo that first")
        } else {
            Err(Error::Invalid(format!("no message {message} was sent")))
        }
    }

    /// The message that began a turn.
    pub(super) fn message_of(&self, turn: u32) -> Option<&str> {
        let turn = self.turns.get((turn as usize).wrapping_sub(1));
        turn.map(|turn| turn.message.as_str())
    }

    /// How many turns before this one nothing left behind.
    pub(super) fn kept_before(&self, turn: Option<u32>) -> u32 {
        let all = turn.map_or(self.turns.len(), |turn| (turn as usize).saturating_sub(1));
        let kept = self.turns.iter().take(all).filter(|turn| !turn.left);
        u32::try_from(kept.count()).expect("nobody writes so many")
    }

    /// `claude` or `opencode`, if it is one of them.
    pub(super) fn harness_id(&self) -> Option<&str> {
        let described = self.harness.as_ref().and_then(|one| one.id.as_deref());
        let from = self.about.from.as_ref();
        described.or_else(|| from.and_then(|from| from.harness.as_deref()))
    }

    /// What a copy of the engine's history has that ends before the message of turn `before`, or
    /// that has all of it. Nothing if there is nothing to copy. Else why it can't be told.
    pub fn cut(
        &self,
        before: Option<u32>,
        now: Timestamp,
    ) -> std::result::Result<Option<Fork>, String> {
        let claude = match self.harness_id() {
            Some("claude") => true,
            Some("opencode") => false,
            _ => return Err("Flab can't copy the history of this engine".to_owned()),
        };
        let from = self.about.from.as_ref();
        let inherited = from.and_then(|from| from.history.clone());
        let turns = before.map_or(self.turns.len(), |before| {
            (before as usize).saturating_sub(1)
        });
        let mut earlier = self.turns.iter().take(turns).rev();
        let earlier = earlier.find(|turn| !turn.left);
        let unnoted = || "Flab didn't note where the engine's history was then".to_owned();
        let Some(before) = before else {
            if let Some(fork) = &self.fork {
                return Ok(Some(fork.clone()));
            }
            let Some(session) = self.session() else {
                return match earlier {
                    Some(_) => {
                        Err("the engine has lost the history of this conversation".to_owned())
                    }
                    None => Ok(None),
                };
            };
            return Ok(Some(Fork {
                session: session.to_owned(),
                at: earlier
                    .and_then(|turn| turn.point.clone())
                    .filter(|_| claude),
                before: (!claude).then_some(now),
            }));
        };
        let Some(turn) = self.turns.get((before as usize).wrapping_sub(1)) else {
            return Err(unnoted());
        };
        if !claude {
            let session = turn.session.clone().ok_or_else(unnoted)?;
            return Ok(Some(Fork {
                session,
                at: None,
                before: Some(turn.at),
            }));
        }
        let at = match earlier {
            Some(earlier) => earlier.point.clone().ok_or_else(unnoted)?,
            // Before its first message it has what it began with.
            None => match inherited {
                Some(fork) => fork.at.ok_or_else(unnoted)?,
                None => return Ok(None),
            },
        };
        let session = turn.session.clone().ok_or_else(unnoted)?;
        Ok(Some(Fork {
            session,
            at: Some(at),
            before: None,
        }))
    }

    /// The copy that the engine is to make when it opens the next session.
    pub(super) fn fork(&self) -> Option<&Fork> {
        self.fork.as_ref()
    }

    /// Whether this conversation went on aside and still lacks its files or its history.
    pub fn lacks_aside(&self) -> bool {
        let Some(from) = &self.about.from else {
            return false;
        };
        let copies = from.history.is_some() && from.harness.as_deref() == Some("opencode");
        !self.brought || (copies && !self.forked)
    }

    /// Whether the runner has to see to that now. After a failure, only once something new is
    /// said.
    pub(super) fn aside_is_due(&self) -> bool {
        let failed = self.aside_failed.as_ref();
        let waits = failed.is_some_and(|(lines, _)| self.tries_again <= *lines);
        self.lacks_aside() && !waits && self.closing().is_none()
    }

    pub(super) fn aside_failed(&self) -> Option<&str> {
        let (lines, reason) = self.aside_failed.as_ref()?;
        (self.tries_again <= *lines).then_some(reason)
    }

    /// Whether the files are there. The engine's history may still have to be copied.
    pub(super) fn is_brought(&self) -> bool {
        self.brought
    }

    /// Whether the one that asks can be undone now.
    fn can_undo(&self, gone: &Gone) -> bool {
        let done = |one: &Gone| {
            let undoes = one.going.as_ref().is_some_and(|going| going.turn.is_none());
            // Also one that failed on the way, which may have changed files already.
            one.going.is_some() && one.end.is_some() && !one.undone && !undoes
        };
        let latest = self.gone.iter().rev().find(|one| done(one));
        done(gone)
            && latest.is_some_and(|latest| latest.said == gone.said)
            && self.turns.len() == gone.turns_then
            && self.next_back().is_none()
    }

    fn backs(&self) -> Vec<Went> {
        let asked = self.said().filter_map(|said| match &said.what {
            What::Back { before } => Some((said.id.clone(), Some(before.clone()), None)),
            What::Undo { back } => Some((said.id.clone(), None, Some(back.clone()))),
            _ => None,
        });
        asked
            .map(|(id, before, undoes)| {
                let gone = self.gone.iter().find(|gone| gone.said == id);
                let end = gone.and_then(|gone| gone.end.as_ref());
                let state = match end {
                    None => WentState::Going,
                    Some(Ok(_)) => WentState::Done,
                    Some(Err(_)) => WentState::Failed,
                };
                let going = gone.and_then(|gone| gone.going.as_ref());
                Went {
                    id,
                    before,
                    undoes,
                    state,
                    failed: end.and_then(|end| end.as_ref().err()).cloned(),
                    left: end
                        .and_then(|end| end.as_ref().ok())
                        .cloned()
                        .unwrap_or_default(),
                    also: going
                        .filter(|_| state == WentState::Done)
                        .map(|going| going.also.clone())
                        .unwrap_or_default(),
                    undone: gone.is_some_and(|gone| gone.undone),
                    can_undo: gone.is_some_and(|gone| self.can_undo(gone)),
                }
            })
            .collect()
    }

    fn aside_of(&self) -> Option<AsideOf> {
        let from = self.about.from.as_ref()?;
        let mut left = from.left.clone();
        left.extend(self.brought_left.iter().cloned());
        Some(AsideOf {
            conversation: from.conversation.clone(),
            before: from.before.clone(),
            turns: from.turns,
            ready: !self.lacks_aside(),
            failed: self.aside_failed().map(str::to_owned),
            left,
        })
    }

    /// A title in ACP's `session_info_update`, where `null` clears it.
    fn hear_title(&mut self, title: &Value) {
        match title {
            Value::Null => self.named = None,
            // A later one that says nothing doesn't take one away that says something.
            Value::String(title) if is_placeholder_title(title) => {}
            Value::String(title) => self.named = short(title),
            _ => {}
        }
    }

    /// The line that was just read brought something for the person.
    fn comes(&mut self) {
        self.mark = self.mark.max(2 * self.recorded as u64);
    }

    /// Whether a "Stop" for the latest turn is under way. What a person ends themselves is no
    /// failure, and nothing that came for them.
    ///
    /// `said.jsonl` is read as a whole before the record. So for a line of the record, only what
    /// was said until its time counts, and a later press changes nothing. A runner writes what a
    /// press made it do at that time or later.
    fn is_stopping(&self, until: Option<Timestamp>) -> bool {
        let turn = self.turn();
        self.said().any(|one| {
            matches!(one.what, What::Stop { turn: of } if of == turn)
                && !self.stopped.contains(&one.id)
                && until.is_none_or(|until| one.at <= until)
        })
    }

    fn add_asked(
        &mut self,
        id: String,
        at: Timestamp,
        kind: Kind,
        request: Value,
        same: Option<Same>,
    ) {
        let agent = match self.agents.asks(at, &request) {
            Speaker::Agent(agent) => agent,
            Speaker::Main | Speaker::Nobody => MAIN.to_owned(),
        };
        self.asked.push(Asked {
            id,
            at,
            agent,
            kind,
            request,
            same,
            wide: None,
            shows: None,
            end: AskedEnd::Open,
            answered: None,
        });
    }

    /// The latest question comes for the person, unless nobody is asked: what was allowed for
    /// the conversation before answers it, or a "Stop" is under way and cancels it.
    fn asks_the_person(&mut self) {
        let new = self.asked.last();
        let is_allowed = new.is_some_and(|new| {
            let mut allowed = self.allowed(Some(new.at));
            allowed.any(|(_, before)| before.id != new.id && before.is_yes_to(new))
        });
        let cancels = new.is_some_and(|new| self.is_stopping(Some(new.at)));
        if !is_allowed && !cancels {
            self.comes();
        }
    }

    /// The wait is over, at a time that the record has.
    fn close_wait(&mut self, at: Timestamp) {
        if let Some(wait) = self.waits.last_mut()
            && wait.to.is_none()
        {
            wait.to = Some(at);
        }
    }

    fn wait(&mut self, at: Timestamp) {
        self.waits.push(Span {
            state: SpanState::Waiting,
            from: at,
            to: None,
        });
    }

    /// It did something by itself while the runner waits. What comes soon after is the same burst,
    /// which ends with the last thing that was heard. After it, the wait goes on.
    fn woke(&mut self, at: Timestamp) {
        let burst = match self.waits[..] {
            [.., burst, _] if burst.state == SpanState::Working => burst.to,
            _ => None,
        };
        let same = burst.is_some_and(|last| at.duration_since(last) <= BURST);
        if same {
            self.waits.pop();
            if let Some(burst) = self.waits.last_mut() {
                burst.to = Some(at);
            }
        } else {
            self.close_wait(at);
            self.waits.push(Span {
                state: SpanState::Working,
                from: at,
                to: Some(at),
            });
        }
        self.wait(at);
    }

    /// The name for the next question.
    pub fn next_request(&self) -> String {
        format!("r{}", self.asked.len() + 1)
    }

    /// The answers that allow something for the whole conversation, and what they were given for.
    /// With `until`, as it was then.
    fn allowed(&self, until: Option<Timestamp>) -> impl Iterator<Item = (&Said, &Asked)> {
        let then = move || {
            let was_said = move |one: &&Said| until.is_none_or(|until| one.at <= until);
            self.said().filter(was_said)
        };
        then().filter_map(move |said| {
            let What::Answer { request, answer } = &said.what else {
                return None;
            };
            let forgotten = || {
                let mut all = then();
                all.any(|one| matches!(&one.what, What::Forget { answer } if *answer == said.id))
            };
            if *answer != Choice::Conversation || forgotten() {
                return None;
            }
            let asked = self.asked.iter().find(|asked| asked.id == *request)?;
            asked.same.is_some().then_some((said, asked))
        })
    }

    /// What somebody said to this question, or to the same one before. With the id of the line.
    pub fn answer(&self, request: &str) -> Option<(&str, Answer)> {
        let asked = self.asked.iter().find(|asked| asked.id == request)?;
        // The first one counts.
        let own = self.said().find_map(|said| match &said.what {
            What::Answer { request, answer } if *request == asked.id => {
                let wanted = match answer {
                    Choice::Once | Choice::Conversation => ONCE,
                    Choice::No => "reject_once",
                };
                let option = option(&asked.request, wanted).map(str::to_owned);
                Some((said.id.as_str(), Answer::Permission(option)))
            }
            What::Form { request, values } if *request == asked.id => {
                Some((said.id.as_str(), Answer::Form(values.clone())))
            }
            _ => None,
        });
        own.or_else(|| {
            let mut allowed = self.allowed(None);
            let (said, _) = allowed.find(|(_, before)| before.is_yes_to(asked))?;
            let option = option(&asked.request, ONCE)?.to_owned();
            Some((said.id.as_str(), Answer::Permission(Some(option))))
        })
    }

    /// The questions that wait for a person.
    fn open(&self) -> impl Iterator<Item = &Asked> {
        let open = self.asked.iter().filter(|one| one.end == AskedEnd::Open);
        open.filter(|one| self.answer(&one.id).is_none())
    }

    /// The turn that this message was last tried to be added to, if the engine has it or may.
    fn added_to(&self, message: &str) -> Option<u32> {
        let mut all = self.added.iter().rev();
        let one = all.find(|one| one.message == message)?;
        one.is_out().then_some(one.turn)
    }

    fn now_is(&mut self, message: &str, turn: u32, became: Joined, why: Option<String>) {
        let mut all = self.added.iter_mut().rev();
        match all.find(|one| one.message == message && one.turn == turn) {
            Some(one) => {
                one.became = Some(became.after(one.became));
                one.why = why;
            }
            // The runner saw by itself that it can't go out.
            None => self.added.push(Added {
                message: message.to_owned(),
                turn,
                heard: true,
                became: Some(became),
                why,
            }),
        }
    }

    /// The messages that went out, each with the number of its turn: those that began one, and those
    /// that were added to one.
    fn sent(&self) -> impl Iterator<Item = (&str, usize)> {
        let began = self.turns.iter().enumerate();
        let began = began.map(|(before, turn)| (turn.message.as_str(), before + 1));
        let added = self.added.iter().filter(|one| one.is_out());
        began.chain(added.map(|one| (one.message.as_str(), one.turn as usize)))
    }

    /// The messages that are on their way into a turn. Nobody knows yet whether it takes them.
    pub fn adding(&self) -> impl Iterator<Item = &Said> {
        let on_its_way = |said: &&Said| {
            let mut all = self.added.iter();
            all.any(|one| one.became.is_none() && one.message == said.id)
        };
        self.said().filter(on_its_way)
    }

    pub fn is_taken_back(&self, message: &str) -> bool {
        self.said()
            .any(|said| matches!(&said.what, What::TakeBack { message: one } if one == message))
    }

    /// The ids of those that an engine which takes none back had at a "Stop", with their turns.
    pub fn left_in_the_engine(&self) -> Vec<(String, u32)> {
        let takes_back = self.harness.as_ref();
        if takes_back.is_none_or(|one| one.cannot(harness::TAKE_BACK_ADDED).is_none()) {
            return Vec::new();
        }
        let all = self.added.iter().filter(|one| {
            let turn = self.turns.get((one.turn as usize).wrapping_sub(1));
            let was_stopped =
                turn.is_some_and(|turn| turn.stopped && matches!(turn.end, TurnEnd::Ended(_)));
            one.became == Some(Joined::Added) && was_stopped
        });
        all.map(|one| (one.message.clone(), one.turn)).collect()
    }

    /// The message to add to the turn that works now. Those that are to be added keep their order,
    /// and overtake the ones that are to wait.
    pub fn next_to_add(&self) -> Option<&Said> {
        let can = self.closing().is_none()
            && self.held().is_none()
            && self.adding().next().is_none()
            && self.open_stops().next().is_none()
            // The engine hasn't begun with the message that the turn is for.
            && self.turns.last().is_some_and(|turn| turn.end == TurnEnd::Open && !turn.queued);
        let mut waiting = self.waiting();
        let next = waiting.find(|said| matches!(said.what, What::Message { add: true, .. }))?;
        (can && self.why_not_added(next).is_none()).then_some(next)
    }

    /// Why this message, which is to be added, can't be added to the turn that works.
    fn why_not_added(&self, said: &Said) -> Option<String> {
        let harness = self.harness.as_ref()?;
        if let Err(why) = harness.require(harness::ADD_TO_TURN) {
            return Some(why.to_owned());
        }
        if matches!(&said.what, What::Message { text, .. } if text.trim_start().starts_with('/')) {
            return Some("a command begins a turn of its own".to_owned());
        }
        let model = self.wanted_model();
        let effort = self.wanted_effort();
        if self.wanted_mode().is_some()
            || (model.is_some() && model != self.model.as_deref())
            || (effort.is_some() && effort != self.effort.as_deref())
        {
            return Some(
                "the mode, model or effort that you chose counts from the next turn on".to_owned(),
            );
        }
        let (now, last) = (self.turn(), self.turns.last()?);
        // An engine can refuse in the first moment of a turn, so it is tried again once it works.
        let refused = self
            .added
            .iter()
            .find(|one| one.turn == now && one.message == said.id && (one.heard || !last.heard))?;
        Some(refused.why.clone().unwrap_or_default())
    }

    /// Why messages wait that were to be added to the turn that works, by their ids.
    fn why_they_wait(&self) -> BTreeMap<String, String> {
        if !self.has_open_turn() {
            return BTreeMap::new();
        }
        let waiting = self.waiting();
        let to_add = waiting.filter(|said| matches!(said.what, What::Message { add: true, .. }));
        let mut before: Option<String> = None;
        let whys = to_add.filter_map(|said| {
            let why = match (self.why_not_added(said), &before) {
                (Some(why), _) => why,
                (None, Some(_)) => "it comes after another one that waits".to_owned(),
                (None, None) => return None,
            };
            before = Some(why.clone());
            Some((said.id.clone(), why))
        });
        whys.collect()
    }

    /// Whoever held the engine is gone, or the engine is.
    pub fn lose(&mut self, reason: &str) {
        self.lose_at(reason, None);
    }

    /// The same as a line of the record says it, with its time.
    fn lose_at(&mut self, reason: &str, until: Option<Timestamp>) {
        let stopping = self.is_stopping(until);
        let (now, is_open) = (self.turn(), self.has_open_turn());
        for one in &mut self.added {
            let has_it = one.became == Some(Joined::Added) && is_open && one.turn == now;
            if one.became.is_none() || has_it {
                one.became = Some(Joined::Unsure);
            }
        }
        if self.is_busy() {
            self.interrupted = Some(reason.to_owned());
            self.over = Some(self.heard);
            // Right after the last line, so that the line which says it later doesn't come again.
            if !stopping {
                self.mark = self.mark.max(2 * self.heard_line as u64 + 1);
            }
        }
        if let Some(turn) = self.turns.last_mut()
            && turn.end == TurnEnd::Open
        {
            turn.end = TurnEnd::Interrupted;
            turn.stopped = stopping;
            // An interrupted conversation says that it is one, so its number can be shown as an old
            // one. After a "Stop" nothing tells that the engine didn't get to say a new one.
            if stopping {
                self.usage.context = None;
            }
        }
        for asked in &mut self.asked {
            if asked.end == AskedEnd::Open {
                asked.end = AskedEnd::Lost;
            }
        }
        self.settling = false;
        self.runs_on = RunsOn::default();
        self.agents.lose_all();
        // Nobody saw when these ended.
        self.waits.retain(|wait| wait.to.is_some());
    }

    pub fn said(&self) -> impl DoubleEndedIterator<Item = &Said> {
        self.said.iter()
    }

    /// How many lines of `said.jsonl` this has seen.
    pub fn lines(&self) -> usize {
        self.lines
    }

    /// How many lines of `events.jsonl` this has seen.
    pub fn recorded(&self) -> usize {
        self.recorded
    }

    /// The number of the latest turn.
    pub fn turn(&self) -> u32 {
        u32::try_from(self.turns.len()).expect("nobody writes so many")
    }

    /// Whether the engine says that something works that no prompt waits for.
    pub fn runs_on(&self) -> bool {
        self.runs_on.by_itself || !self.runs_on.commands.is_empty()
    }

    /// Whether the engine's last word about the message of the turn that has no end is that it
    /// still keeps it. That is certain only for whoever read all that the engine said.
    pub fn is_kept(&self) -> bool {
        let last = self.turns.last();
        last.is_some_and(|turn| !matches!(turn.end, TurnEnd::Ended(_)) && turn.queued)
    }

    /// Whether the engine says that it goes on by itself. A message waits until that is over.
    pub fn goes_on(&self) -> bool {
        self.runs_on.by_itself
    }

    pub fn has_open_turn(&self) -> bool {
        let last = self.turns.last();
        last.is_some_and(|turn| turn.end == TurnEnd::Open)
    }

    /// Something that an engine does.
    pub fn is_busy(&self) -> bool {
        let mut asked = self.asked.iter();
        self.has_open_turn()
            || self.settling
            || self.runs_on()
            || self.agents.work()
            || asked.any(|one| one.end == AskedEnd::Open)
    }

    /// The commit of the private copy with the files that were taken along.
    pub(super) fn base(&self) -> Option<&str> {
        self.base.as_deref()
    }

    /// Those of [`Talk::sent`] that the engine got, as far as Flab knows.
    fn arrived(&self) -> impl Iterator<Item = (&str, usize)> {
        let unsent = |message: &str| {
            let mut turns = self.turns.iter();
            turns.any(|turn| turn.unsent && turn.message == message)
        };
        self.sent().filter(move |(message, _)| !unsent(message))
    }

    /// Whether the turn that ends now may have failed because of a picture: one went into the
    /// session that the engine works in, which it sends again with every message, and nobody
    /// stopped the turn.
    pub fn a_picture_may_be_why(&self) -> bool {
        let messages: HashSet<&str> = self
            .arrived()
            .filter(|(_, turn)| *turn > self.turns_before_session)
            .map(|(message, _)| message)
            .collect();
        let pictured = self.said().any(|one| {
            matches!(&one.what, What::Message { pictures, .. } if !pictures.is_empty())
                && messages.contains(one.id.as_str())
        });
        pictured && !self.is_stopping(None)
    }

    /// The session to go on with. One that never got a message holds nothing worth continuing.
    pub fn session(&self) -> Option<&str> {
        // One that is still to be copied is opened anew.
        let session = self.session.as_deref().filter(|_| self.fork.is_none());
        session.filter(|_| self.copied || !self.turns.is_empty())
    }

    /// The mode that the engine last said it uses.
    pub fn mode(&self) -> Option<&Mode> {
        self.mode.as_ref()
    }

    /// It has Flab's own full access, as far as the record goes. What the person chose since counts
    /// before it.
    pub fn is_allowed_all(&self) -> bool {
        self.mode.as_ref().is_some_and(models::is_flabs)
    }

    /// The mode of the engine over which that lies, if the engine has modes.
    pub fn within(&self) -> Option<&str> {
        self.within.as_deref()
    }

    /// The level of effort that the record says the engine uses.
    pub fn effort(&self) -> Option<&str> {
        self.effort.as_deref()
    }

    /// Those that the record says the engine offers.
    pub fn modes(&self) -> &[Mode] {
        self.opened.as_ref().map_or(&[], |opened| &opened.modes)
    }

    /// The mode that a person chose last, with the id of the line that says so.
    fn chosen_mode(&self) -> Option<(&str, &str)> {
        let mut lines = self.said().rev();
        let chosen = lines.find_map(|said| match &said.what {
            What::Mode { mode } => Some((said.id.as_str(), mode.as_str())),
            _ => None,
        });
        chosen.or(self.about.engine.mode.as_deref().map(|mode| ("", mode)))
    }

    /// The same, if the engine wasn't told yet. It is told once, because an engine can go on to
    /// another mode by itself, such as after a plan.
    pub fn wanted_mode(&self) -> Option<(&str, &str)> {
        self.chosen_mode()
            .filter(|(from, _)| self.mode_from.as_deref() != Some(from))
    }

    /// No message went out yet and nobody chose a mode, so the engine is to be in the one in which it
    /// begins by itself.
    pub fn takes_own_mode(&self) -> bool {
        self.turn() == 0 && self.chosen_mode().is_none()
    }

    /// Whether the person may choose the mode that asks nothing in it.
    pub fn may_ask_nothing(&self) -> bool {
        self.about.may_ask_nothing()
    }

    /// Where its first mode comes from, while it has none, if the person began it in Flab's field.
    pub fn begins_in(&self) -> Option<&BeginsIn> {
        let begins = self.about.engine.begins.as_ref();
        begins.filter(|_| self.takes_own_mode())
    }

    /// Whether the field promised at least as little asking as this mode does, so that nobody gets
    /// a freer one than they read about.
    pub fn read_about(&self, mode: &Mode) -> bool {
        let (now, shown) = (mode.asks.as_deref(), self.about.engine.shown_mode.as_ref());
        match shown {
            // The field then says that it is full access, if the engine has it.
            None | Some(ShownMode::Unknown {}) => true,
            Some(ShownMode::None {}) => now == Some("changes"),
            Some(ShownMode::Mode {
                mode: read, asks, ..
            }) => match (asks.as_deref(), now) {
                _ if *read == mode.mode && *asks == mode.asks => true,
                (Some("never"), _) => true,
                (Some("changes"), _) => false,
                (_, now) => now == Some("changes"),
            },
        }
    }

    /// Why the first message waits, if the session is in this mode and the person read something else
    /// before they sent it. Only a mode that they choose then lets it go, also if it is this one.
    /// `offered` are all modes of the session.
    pub fn unexpected(&self, now: Option<&Mode>, offered: &[Mode]) -> Option<String> {
        let shown = self.about.engine.shown_mode.as_ref()?;
        if !self.takes_own_mode() {
            return None;
        }
        // One that asks more than the person read takes nothing from them.
        if self.begins_in().is_some() && now.is_some_and(|now| self.read_about(now)) {
            return None;
        }
        // An engine without modes is as a field that has none for it said, and not as one that named
        // a mode.
        let is_as_said = !matches!(shown, ShownMode::Mode { .. });
        let now = now.filter(|now| now.mode != models::AS_IT_IS || !is_as_said);
        // Longer than a name, because the field can say one with words of its own around it.
        let words = |text: &str| models::in_quotes(text, 200);
        let Some(now) = now else {
            let ShownMode::Mode { words: read, .. } = shown else {
                return None;
            };
            let read = words(read);
            return Some(format!(
                "the engine has no modes now, and the field said “{read}”"
            ));
        };
        let asks = now.asks.as_deref();
        let field = match shown {
            ShownMode::Mode { mode, asks, .. } if (mode, asks) == (&now.mode, &now.asks) => {
                return None;
            }
            // Of an engine that says it about none of its modes, there is nothing more to learn.
            ShownMode::Unknown {}
                if asks == Some("changes") || offered.iter().all(|one| one.asks.is_none()) =>
            {
                return None;
            }
            ShownMode::Mode { words: read, .. } => format!("said “{}”", words(read)),
            ShownMode::None {} => "said that it has none".to_owned(),
            ShownMode::Unknown {} => "couldn't say it".to_owned(),
        };
        let does = match asks {
            Some("changes") => "asks before changes",
            Some("files") => "changes files without asking",
            Some("never") => "asks nothing",
            Some("plan") => "plans and asks before changes",
            Some("refuses") => "refuses what you didn't allow",
            _ => "doesn't say how much it asks",
        };
        let name = words(now.name.as_deref().unwrap_or(&now.mode));
        let does = match name.to_lowercase() == does {
            true => String::new(),
            false => format!(", which {does}"),
        };
        // The page knows these words, and offers to send it in this mode.
        Some(format!(
            "the engine began in the mode “{name}”{does}, and the field {field}"
        ))
    }

    /// The model that a person wants. The outer value is missing if nobody said anything about it.
    pub fn wanted_model(&self) -> Option<&str> {
        let mut lines = self.said().rev();
        let chosen = lines.find_map(|said| match &said.what {
            What::Model { model } => Some(model),
            _ => None,
        });
        chosen.unwrap_or(&self.about.engine.model).as_deref()
    }

    /// The effort that a person wants of that model. Another model takes an earlier one back.
    pub fn wanted_effort(&self) -> Option<&str> {
        let mut lines = self.said().rev();
        let chosen = lines.find_map(|said| match &said.what {
            What::Effort { effort } => Some(Some(effort)),
            What::Model { .. } => Some(None),
            _ => None,
        });
        chosen
            .unwrap_or(self.about.engine.effort.as_ref())
            .map(String::as_str)
    }

    /// See [`card`](super::card).
    pub(super) fn sent_card(&self, message: &str, number: usize) -> Option<&Card> {
        self.sent().find(|(sent, _)| *sent == message)?;
        self.said().find_map(|said| match &said.what {
            What::Message { along, .. } if said.id == message => along.get(number),
            _ => None,
        })
    }

    fn on(&self) -> Vec<String> {
        let sent: HashSet<&str> = self.sent().map(|(message, _)| message).collect();
        let cards = self.said().filter_map(|said| match &said.what {
            What::Message { along, .. } if sent.contains(said.id.as_str()) => Some(along),
            _ => None,
        });
        let urls: BTreeSet<&String> = cards
            .flatten()
            .filter_map(|card| card.url.as_ref())
            .collect();
        urls.into_iter().cloned().collect()
    }

    /// The messages that weren't sent, in order. If a message went out, taking it back came too late.
    fn waiting(&self) -> impl Iterator<Item = &Said> {
        let taken_back = self.added.iter();
        let taken_back = taken_back.filter(|one| one.became == Some(Joined::TakenBack));
        let gone: HashSet<&str> = self
            .said()
            .filter_map(|said| match &said.what {
                What::TakeBack { message } => Some(message.as_str()),
                _ => None,
            })
            .chain(self.sent().map(|(message, _)| message))
            .chain(taken_back.map(|one| one.message.as_str()))
            .collect();
        self.said().filter(move |said| {
            matches!(said.what, What::Message { .. }) && !gone.contains(said.id.as_str())
        })
    }

    pub fn became(&self, message: &str) -> Became {
        let mut added = self.added.iter().rev();
        let added = added.find(|one| one.message == message && one.is_out());
        let turn = match added {
            Some(one) if one.became.is_none() => return Became::Works,
            Some(one) if one.became == Some(Joined::Unsure) => return Became::Interrupted,
            Some(one) => self.turns.get((one.turn as usize).wrapping_sub(1)),
            None => self.turns.iter().rfind(|turn| turn.message == message),
        };
        match turn.map(|turn| &turn.end) {
            Some(TurnEnd::Open) => Became::Works,
            Some(TurnEnd::Ended(reason)) => Became::Ended(reason.clone()),
            Some(TurnEnd::Interrupted) => Became::Interrupted,
            None if self.waiting().any(|said| said.id == message) => {
                Became::Waits(self.held().map(str::to_owned))
            }
            None => Became::Gone,
        }
    }

    /// The message to send now, if nothing works.
    pub fn next_message(&self) -> Option<&Said> {
        let open = self.closing().is_none() && self.held().is_none();
        // What is written meanwhile goes out afterwards.
        let open = open && self.next_back().is_none() && !self.lacks_aside();
        self.waiting().next().filter(|_| open)
    }

    /// What runs to prepare the private copy: what a person chose last, or else what it began with.
    pub fn preparation(&self) -> Option<&Preparation> {
        let mut chosen = self.said().filter_map(|said| match &said.what {
            What::Prepare { run } => run.as_ref(),
            _ => None,
        });
        chosen.next_back().or(self.about.prepare.as_ref())
    }

    /// A choice of a person that the runner didn't act on yet: its id, and whether it is to go on
    /// without the commands.
    pub fn prepare_choice(&self) -> Option<(&str, bool)> {
        self.said().find_map(|said| match &said.what {
            What::Prepare { run } if !self.prepare_answered.contains(&said.id) => {
                Some((said.id.as_str(), run.is_none()))
            }
            _ => None,
        })
    }

    /// Why the copy waits for a person before it is prepared.
    pub fn prepare_failed(&self) -> Option<&Unprepared> {
        let failed = self.prepare_failed.as_ref();
        let waits = self.unprepared && self.closing().is_none();
        failed.filter(|_| waits && self.prepare_choice().is_none())
    }

    /// What somebody asked to remove.
    pub fn closing(&self) -> Option<Closing> {
        let asked = self.said().filter_map(|said| match said.what {
            What::RemoveCopy {} => Some(Closing::RemoveCopy),
            What::Delete {} => Some(Closing::Delete),
            _ => None,
        });
        // A deletion after the copy counts.
        asked.max_by_key(|one| *one == Closing::Delete)
    }

    /// The sessions that this conversation made and that the engine wasn't asked to delete yet.
    pub fn sessions_left(&self) -> impl Iterator<Item = &str> {
        let asked = |session: &str| self.asked_to_delete.iter().any(|(one, _)| one == session);
        let all = self.sessions.iter().map(String::as_str);
        all.filter(move |session| !asked(session))
    }

    /// Whether the engine still has something to do for a deletion.
    pub fn has_to_forget(&self) -> bool {
        self.closing() == Some(Closing::Delete) && self.sessions_left().next().is_some()
    }

    /// Whether the engine was asked to delete this one, whatever came of it.
    pub fn was_asked_to_delete(&self, session: &str) -> bool {
        self.asking_to_delete.iter().any(|one| one == session)
    }

    /// Nobody can tell whether the engine kept a session: it was asked, and no answer was written
    /// down.
    pub fn deletion_unknown(&self) -> bool {
        self.deletion_unknown
            || self
                .sessions_left()
                .any(|one| self.was_asked_to_delete(one))
    }

    /// Why the engine still has a session, if it was asked to delete one and didn't.
    pub fn kept(&self) -> Option<&str> {
        let mut all = self.asked_to_delete.iter();
        all.find_map(|(_, reason)| reason.as_deref())
    }

    /// Why nothing goes out. It counts until something new is said that could change it.
    fn held(&self) -> Option<&str> {
        let (lines, reason) = self.held.as_ref()?;
        (self.tries_again <= *lines).then_some(reason)
    }

    fn asked_branches(&self) -> impl Iterator<Item = (&str, Option<&str>, Option<&str>)> {
        self.said().filter_map(|said| match &said.what {
            What::Branch { name, tree } => {
                Some((said.id.as_str(), name.as_deref(), tree.as_deref()))
            }
            _ => None,
        })
    }

    /// The branch to create now if nothing works: its title, the tree that was asked for, and what
    /// an earlier runner planned.
    pub fn next_branch(&self) -> Option<(String, Option<&str>, Option<&Branch>)> {
        if self.closing().is_some() {
            return None;
        }
        let (_, name, tree) = self.asked_branches().nth(self.branches.len())?;
        Some((
            name.map_or_else(|| self.proposal(), str::to_owned),
            tree,
            self.planned.as_ref(),
        ))
    }

    /// The "Stop"s for this turn that aren't done yet. One for an earlier turn came too late.
    pub fn open_stops(&self) -> impl Iterator<Item = &str> {
        let now = self.turn();
        self.said().filter_map(move |said| match said.what {
            What::Stop { turn } if turn == now && !self.stopped.contains(&said.id) => {
                Some(said.id.as_str())
            }
            _ => None,
        })
    }

    /// The lines that ask to stop one agent, and with which nothing is done with yet: the line
    /// and the agent.
    pub fn asked_agent_stops(&self) -> impl Iterator<Item = (&str, &str)> {
        self.said().filter_map(|said| match &said.what {
            What::StopAgent { agent } if !self.agent_stops.contains_key(&said.id) => {
                Some((said.id.as_str(), agent.as_str()))
            }
            _ => None,
        })
    }

    /// Below the main agent, as the engine said last.
    pub fn agent_state(&self, agent: &str) -> Option<AgentState> {
        self.agents.get(agent).map(|agent| agent.state)
    }

    /// See [`Agents::working_below`].
    pub fn working_below(&self, agent: &str) -> Vec<String> {
        self.agents.working_below(agent)
    }

    /// Whose question this is.
    pub fn asked_by(&self, request: &str) -> Option<&str> {
        let asked = self.asked.iter().find(|asked| asked.id == request)?;
        Some(&asked.agent)
    }

    /// What came of the latest line that asked to stop this agent, if it still says something.
    fn stop_of(&self, agent: &Agent, alive: bool) -> Option<AgentStop> {
        let line = self
            .said()
            .rev()
            .find(|said| matches!(&said.what, What::StopAgent { agent: of } if *of == agent.id))?;
        let came = self.agent_stops.get(&line.id);
        let (state, why) = match came {
            // What the engine said since counts for more than that it didn't say it in time.
            _ if agent.state.ended() => {
                let was = came.map(|(state, _)| *state);
                let now = match (was, stop_came_to(agent.state)) {
                    (Some(StopState::Stopped), _) => Some(StopState::Stopped),
                    (_, now) => now,
                };
                (now?, None)
            }
            Some((state, why)) => (*state, why.clone()),
            None => match stop_came_to(agent.state) {
                Some(state) => (state, None),
                None if alive => (StopState::Stopping, None),
                None => (StopState::Lost, None),
            },
        };
        // It got more work since, so this is of the work before.
        let is_old = agent.state.works() && matches!(state, StopState::Stopped | StopState::Ended);
        (!is_old).then_some(AgentStop { state, why })
    }

    /// Whether a person can stop this agent now, and why not.
    fn can_stop(&self, agent: &str, alive: bool) -> std::result::Result<(), String> {
        let harness = self.harness.as_ref();
        harness
            .ok_or("Flab doesn't know yet what this engine can do")
            .and_then(|harness| harness.require(harness::STOP_AGENT))?;
        let Some(found) = self.agents.get(agent) else {
            return Err(format!("there is no agent {agent}"));
        };
        if !alive || !found.state.works() {
            Err("it doesn't work any more".to_owned())
        } else if !self.agents.is_told(agent) {
            Err("the engine doesn't say how it is doing, so Flab can't stop it".to_owned())
        } else if self.asked_agent_stops().any(|(_, of)| of == agent) {
            Err("it is being stopped already".to_owned())
        } else {
            Ok(())
        }
    }

    pub fn state(&self, alive: bool) -> State {
        if alive && self.open().next().is_some() {
            State::Asking
        } else if alive
            && (self.is_busy()
                || self.preparing
                || self.next_back().is_some()
                || self.aside_is_due()
                || self.adding().next().is_some()
                || self.next_message().is_some())
        {
            State::Working
        } else if self.interrupted.is_some() {
            State::Interrupted
        } else {
            State::Ready
        }
    }

    /// Whether somebody can do this now. Only true as long as nobody else can write.
    pub fn check(&self, what: &What, alive: bool) -> Result<()> {
        let refuse = |why: &str| Err(Error::Refused(why.to_owned()));
        let invalid = |why: &str| Err(Error::Invalid(why.to_owned()));
        match (self.closing(), what) {
            (Some(Closing::Delete), _) => return refuse("this conversation is being deleted"),
            (
                Some(Closing::RemoveCopy),
                What::Title { .. } | What::Delete {} | What::TakeBack { .. },
            )
            | (None, _) => {}
            (Some(Closing::RemoveCopy), _) => {
                return refuse("its copy was removed, so this conversation can't go on");
            }
        }
        match what {
            What::Back { before } => self.check_back(before, alive),
            What::Undo { back } => {
                self.check_rewinds(alive)?;
                let gone = self.gone.iter().find(|gone| gone.said == *back);
                if gone.is_some_and(|gone| self.can_undo(gone)) {
                    Ok(())
                } else {
                    refuse(
                        "only the latest going back can be undone, and only before another \
                         message is sent",
                    )
                }
            }
            What::Stop { .. } if self.next_back().is_some() || self.aside_is_due() => {
                refuse("Flab is copying files, which can't be stopped")
            }
            What::Prepare { .. } => {
                if self.prepare_failed().is_none() {
                    refuse("nothing waits to be prepared")
                } else {
                    Ok(())
                }
            }
            What::Message {
                text,
                along,
                pictures,
                ..
            } if text.trim().is_empty() && along.is_empty() && pictures.is_empty() => {
                invalid("the message is empty")
            }
            What::Message { pictures, .. } => self.check_pictures(pictures),
            What::Mode { mode } if mode.trim().is_empty() => invalid("the mode is empty"),
            What::Title { .. } | What::Model { .. } | What::Effort { .. } | What::Mode { .. } => {
                Ok(())
            }
            What::TakeBack { message } => {
                let waits = self.waiting().any(|said| said.id == *message);
                // With a "Stop", also one that is on its way, in case the turn doesn't take it.
                let on_its_way = || self.adding().any(|said| said.id == *message);
                if waits || (self.open_stops().next().is_some() && on_its_way()) {
                    Ok(())
                } else if self.said().any(|said| said.id == *message) {
                    refuse("this message doesn't wait any more")
                } else {
                    invalid(&format!("there is no message {message}"))
                }
            }
            What::Answer { request, answer } => {
                let asked = self.check_open(request, Kind::Permission)?;
                if *answer == Choice::No {
                    Ok(())
                } else if option(&asked.request, ONCE).is_none() {
                    refuse("the engine offers no way to allow this once")
                } else if *answer == Choice::Conversation && asked.same.is_none() {
                    refuse("the engine doesn't say enough about this to know it again")
                } else {
                    Ok(())
                }
            }
            What::Form { request, values } => {
                let asked = self.check_open(request, Kind::Form)?;
                match (values, form::fields(&asked.request)) {
                    (Some(values), Some(form)) => {
                        form::check(&form, values).map_err(Error::Invalid)
                    }
                    (Some(_), None) => invalid("this isn't a form that Flab knows"),
                    (None, _) => Ok(()),
                }
            }
            What::Forget { answer } => {
                if self.allowed(None).any(|(said, _)| said.id == *answer) {
                    Ok(())
                } else {
                    refuse(&format!("{answer} allows nothing now"))
                }
            }
            What::Branch { name, .. } => {
                let works = matches!(self.state(alive), State::Working | State::Asking);
                if !matches!(self.about.place, Place::Copy { .. }) {
                    refuse("only a private copy can become a branch")
                } else if !self.has_place {
                    refuse("there is no private copy yet")
                } else if works || self.next_message().is_some() || self.next_back().is_some() {
                    refuse("something works or waits, and could change the copy")
                } else if name.as_ref().is_some_and(|name| name.trim().is_empty()) {
                    invalid("the name is empty")
                } else {
                    Ok(())
                }
            }
            What::RemoveCopy {} | What::Delete {} => {
                let works = matches!(self.state(alive), State::Working | State::Asking);
                if works || (alive && self.next_branch().is_some()) {
                    refuse("something works or waits, so stop it first")
                } else if *what == (What::RemoveCopy {}) && self.next_back().is_some() {
                    refuse("going back didn't finish yet")
                } else if *what == (What::Delete {}) {
                    Ok(())
                } else if !matches!(self.about.place, Place::Copy { .. }) || !self.has_place {
                    refuse("there is no private copy")
                } else if self.waiting().next().is_some() {
                    refuse("a message waits to be sent, so take it back first")
                } else {
                    Ok(())
                }
            }
            What::StopAgent { agent } => self
                .can_stop(agent, alive)
                .map_or_else(|why| refuse(&why), Ok),
            What::Stop { turn } => {
                if !matches!(self.state(alive), State::Working | State::Asking) {
                    refuse("nothing works, so there is nothing to stop")
                } else if *turn != self.turn() {
                    refuse("this turn has already ended")
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Whether the files and the engine's history of this conversation can be changed now.
    fn check_rewinds(&self, alive: bool) -> Result<()> {
        let refuse = |why: &str| Err(Error::Refused(why.to_owned()));
        let works = matches!(self.state(alive), State::Working | State::Asking);
        if matches!(self.about.place, Place::Folder { .. }) {
            refuse(
                "this conversation works in your own folder, and Flab changes no file there. Go \
                 on aside instead, in a private copy",
            )
        } else if matches!(self.about.place, Place::Copy { .. })
            && (!self.has_place || self.unprepared)
        {
            refuse("the private copy isn't ready yet")
        } else if self.lacks_aside() {
            refuse("the files and the history aren't all there yet")
        } else if self.next_back().is_some() {
            refuse("Flab is going back already")
        } else if works || self.next_branch().is_some() {
            refuse("something works, so stop it or wait first")
        } else if self.waiting().next().is_some() {
            refuse("a message waits to be sent, so take it back first")
        } else if let Some(harness) = &self.harness
            && let Err(why) = harness.require(harness::GO_BACK)
        {
            refuse(why)
        } else {
            Ok(())
        }
    }

    fn check_back(&self, before: &str, alive: bool) -> Result<()> {
        let refuse = |why: &str| Err(Error::Refused(why.to_owned()));
        self.check_rewinds(alive)?;
        let turn = self.target(before)?;
        // The time doesn't matter for a point that is before a message.
        match self.cut(Some(turn), Timestamp::UNIX_EPOCH) {
            Ok(_) => Ok(()),
            Err(why) => refuse(&why),
        }
    }

    /// Whether these pictures can go with another message.
    fn check_pictures(&self, pictures: &[Picture]) -> Result<()> {
        if pictures.is_empty() {
            return Ok(());
        }
        if pictures.len() > MOST_IN_A_MESSAGE {
            return Err(Error::Invalid(format!(
                "one message takes {MOST_IN_A_MESSAGE} pictures at most"
            )));
        }
        let mut new = HashSet::new();
        if !pictures.iter().all(|one| new.insert(one.id.as_str())) {
            let message = "the message names a picture twice";
            return Err(Error::Invalid(message.to_owned()));
        }
        // What the engine said last. Before its first session, nothing is known.
        let harness = self.harness.as_ref();
        if let Some(why) = harness.and_then(|harness| harness.cannot(harness::TAKE_PICTURES)) {
            return Err(Error::Refused(why.to_owned()));
        }
        // Those of the messages that the engine got or is still to get. One that was taken back, or
        // that didn't arrive, costs no later turn anything.
        let arrived = self.arrived();
        let counted: HashSet<&str> = arrived
            .map(|(message, _)| message)
            .chain(self.waiting().map(|said| said.id.as_str()))
            .collect();
        let said = self.said().filter_map(|said| match &said.what {
            What::Message { pictures, .. } if counted.contains(said.id.as_str()) => Some(pictures),
            _ => None,
        });
        // Each counts once, however often it was sent.
        let all: BTreeMap<&str, u64> = said
            .flatten()
            .chain(pictures)
            .map(|one| (one.id.as_str(), one.bytes))
            .collect();
        if all.len() > MOST_IN_A_CONVERSATION {
            return Err(Error::Refused(format!(
                "a conversation takes {MOST_IN_A_CONVERSATION} pictures at most: begin a new \
                 conversation for this one"
            )));
        }
        let bytes = all
            .values()
            .fold(0_u64, |sum, &one| sum.saturating_add(one));
        if bytes > MOST_BYTES_IN_A_CONVERSATION {
            return Err(Error::Refused(format!(
                "the pictures of a conversation can have {} together, and these would be {}: begin a \
                 new conversation, which starts without them",
                megabytes(MOST_BYTES_IN_A_CONVERSATION),
                megabytes(bytes)
            )));
        }
        Ok(())
    }

    /// Finds a question that still can be answered.
    fn check_open(&self, request: &str, kind: Kind) -> Result<&Asked> {
        let mut all = self.asked.iter();
        let asked = all.find(|asked| asked.id == request && asked.kind == kind);
        let asked =
            asked.ok_or_else(|| Error::Invalid(format!("there is no such question {request}")))?;
        match asked.end {
            AskedEnd::Open if self.answer(request).is_none() => Ok(asked),
            AskedEnd::Lost => Err(Error::Refused(
                "whoever asked this is gone, and it can't be answered any more".into(),
            )),
            _ => Err(Error::Refused("this is already answered".into())),
        }
    }

    /// The one that a person gave last, unless they emptied it since. Else the engine's, else what
    /// `form` makes of the first message.
    fn titled(&self, form: fn(&str) -> Option<String>) -> String {
        let mut lines = self.said().rev();
        let own = lines.find_map(|said| match &said.what {
            What::Title { title } => Some(title),
            _ => None,
        });
        let own = own.and_then(|title| short(title));
        own.or_else(|| self.named.clone())
            .or_else(|| self.first_message(form))
            .unwrap_or_default()
    }

    /// The title from "Rename…" on Flab's page, as long as nobody else gave another one. The one
    /// that a conversation began with has a key, and can be made of Flab's words, a program's or a
    /// message's.
    fn named_by_person(&self) -> Option<String> {
        let mut lines = self.said().rev();
        let (title, said) = lines.find_map(|said| match &said.what {
            What::Title { title } => Some((title, said)),
            _ => None,
        })?;
        let by_person = said.key.is_none() && said.by == Some(Asker::page(None));
        short(title).filter(|_| by_person)
    }

    fn first_message(&self, form: fn(&str) -> Option<String>) -> Option<String> {
        self.said().find_map(|said| match &said.what {
            What::Message { text, .. } => form(text),
            _ => None,
        })
    }

    fn title(&self) -> String {
        self.titled(of_message)
    }

    /// What to name after the conversation, such as a branch: its title, but a shorter name from the
    /// first line of the first message where the title would be made of that message.
    pub(super) fn proposal(&self) -> String {
        self.titled(name_of)
    }

    /// Words by which a list finds it also under another title. See [`Look::beginning`].
    fn beginning(&self) -> Option<String> {
        self.said().find_map(|said| match &said.what {
            What::Message { text, .. } => {
                let title = of_message(text)?;
                Some(format!("{}\n{title}", crate::run::title(text)))
            }
            _ => None,
        })
    }

    /// How long a person was asked. Nothing for what something said earlier decided, and for what
    /// nobody saw the end of.
    fn asked_span(&self, asked: &Asked) -> Option<Span> {
        let to = match &asked.end {
            AskedEnd::Open if self.answer(&asked.id).is_none() => None,
            AskedEnd::Answered(Some(answer))
                if self
                    .said()
                    .any(|said| said.id == *answer && said.at < asked.at) =>
            {
                return None;
            }
            AskedEnd::Answered(_) => Some(asked.answered?),
            AskedEnd::Open | AskedEnd::Lost => return None,
        };
        Some(Span {
            state: SpanState::Asking,
            from: asked.at,
            to,
        })
    }

    /// The main agent, as if it were one of the others. It has no state of its own in any engine.
    fn main_agent(&self, alive: bool) -> Option<Agent> {
        let first = self.turns.first()?;
        let last = self.turns.last()?;
        // If others work, it waits for them.
        let works = self.has_open_turn() || (self.settling && !self.agents.work());
        // It goes on by itself when they are done.
        let waits = alive && !works && self.interrupted.is_none() && self.agents.work();
        let state = match &last.end {
            _ if works => AgentState::Working,
            _ if waits => AgentState::Waiting,
            _ if self.interrupted.is_some() => AgentState::Unknown,
            TurnEnd::Ended(reason) => match reason.as_str() {
                "cancelled" => AgentState::Stopped,
                "error" => AgentState::Failed,
                _ => AgentState::Done,
            },
            // "Stop" ended the engine.
            TurnEnd::Interrupted | TurnEnd::Open => AgentState::Stopped,
        };
        let mut main = Agent::main(MAIN, state, first.at);
        main.waits_for = waits.then(|| self.agents.working());
        // A turn that was cut short has no end that anybody saw.
        let turns = self.turns.iter().filter_map(|turn| {
            let open = turn.end == TurnEnd::Open;
            (open || turn.ended.is_some()).then_some(Span {
                state: SpanState::Working,
                from: turn.at,
                to: turn.ended,
            })
        });
        // Once nothing else works, it doesn't wait, also before the runner has said so.
        let after = self
            .waits
            .len()
            .checked_sub(2)
            .map(|at| self.waits[at].state);
        let goes_on = !waits && after == Some(SpanState::Working);
        let waited = self
            .waits
            .iter()
            .filter(|wait| !goes_on || wait.to.is_some());
        main.spans = turns.chain(waited.copied()).collect();
        Some(main)
    }

    /// When the latest turn ended with an answer, and how many files it edited, as far as the
    /// engine showed it. One that was cancelled or cut short has neither.
    fn last_answer(&self) -> (Option<Timestamp>, usize) {
        let Some(turn) = self.turns.last() else {
            return (None, 0);
        };
        match &turn.end {
            TurnEnd::Ended(reason) if reason != "cancelled" && reason != "error" => {
                let files: BTreeSet<_> = turn.edits.values().flatten().collect();
                (turn.ended, files.len())
            }
            _ => (None, 0),
        }
    }

    /// When the work that goes on began, or the message that is about to be sent was written.
    fn began(&self) -> Option<Timestamp> {
        let turn = self.turns.last().map(|turn| turn.at);
        if self.has_open_turn() || self.settling || self.agents.work() {
            turn
        } else if self.runs_on() {
            self.runs_on.since.or(turn)
        } else {
            self.next_message().map(|said| said.at)
        }
    }

    fn since(&self, state: State) -> Timestamp {
        let since = match state {
            State::Asking => self.open().next().map(|asked| asked.at),
            State::Working => self.began(),
            State::Ready | State::Interrupted => self.over,
        };
        since.unwrap_or(self.about.at)
    }

    /// The person's last message that wasn't taken back.
    fn wanted(&self) -> Option<String> {
        let waiting = self.waiting().map(|said| said.id.as_str());
        let sent = self.sent().map(|(message, _)| message);
        let stands: HashSet<&str> = sent.chain(waiting).collect();
        let text = self.said().rev().find_map(|said| match &said.what {
            What::Message { text, .. } if stands.contains(said.id.as_str()) => Some(text),
            _ => None,
        });
        let text = text.filter(|text| !text.is_empty());
        text.map(|text| first_of(text, WANTED))
    }

    /// See [`Report::came`].
    fn came(&self, state: State) -> Option<String> {
        let came = match state {
            State::Asking => self.open().next().and_then(|asked| {
                let call = &asked.request["toolCall"];
                let words = match asked.kind {
                    Kind::Form => asked.request["message"].as_str(),
                    Kind::Permission => call["rawInput"]["command"]
                        .as_str()
                        .or_else(|| call["title"].as_str()),
                };
                words.map(|words| first_of(words, CAME))
            }),
            State::Working => None,
            State::Ready | State::Interrupted => Some(last_of(&self.words, CAME)),
        };
        came.filter(|words| !words.is_empty())
    }

    /// See [`Report::failed`].
    fn failed(&self) -> Option<String> {
        let turn = self.turns.last()?;
        let why = match turn.end {
            TurnEnd::Ended(_) => turn.failed.as_deref(),
            TurnEnd::Interrupted => self.interrupted.as_deref().filter(|_| !turn.stopped),
            TurnEnd::Open => None,
        };
        why.map(|why| first_of(why, CAME))
    }

    /// See [`Report::replies`].
    fn replies(&self) -> usize {
        let by_person = |said: &&Said| {
            let by = said.by.as_ref().map(|by| &by.who);
            matches!(by, Some(Who::Person | Who::Account))
                && matches!(
                    said.what,
                    What::Message { .. }
                        | What::Answer { .. }
                        | What::Form { .. }
                        | What::Stop { .. }
                )
        };
        self.said().filter(by_person).count()
    }

    pub fn report(&self, alive: bool) -> Report {
        let below = self.agents.list().cloned().map(|mut agent| {
            agent.parent.get_or_insert_with(|| MAIN.to_owned());
            agent
        });
        let mut agents: Vec<_> = self.main_agent(alive).into_iter().chain(below).collect();
        let open: Vec<_> = self.open().map(Asked::report).collect();
        for agent in &mut agents {
            if agent.id != MAIN {
                agent.stoppable = self.can_stop(&agent.id, alive).is_ok();
                agent.stop = self.stop_of(agent, alive);
            }
            if open.iter().any(|one| one.agent == agent.id) {
                agent.state = AgentState::Asking;
            }
            let asked = self.asked.iter().filter(|one| one.agent == agent.id);
            agent
                .spans
                .extend(asked.filter_map(|one| self.asked_span(one)));
            agent.spans.sort_by_key(|span| span.from);
        }
        let allowed = self.allowed(None).filter_map(|(said, asked)| {
            let by = AskedEnd::Answered(Some(said.id.clone()));
            Some(Allowed {
                answer: said.id.clone(),
                at: said.at,
                covers: asked.covers()?,
                allows: asked.allows()?,
                request: asked.request.clone(),
                uses: self.asked.iter().filter(|one| one.end == by).count(),
            })
        });
        let unsure = self
            .turns
            .iter()
            .filter(|turn| turn.end == TurnEnd::Interrupted && !turn.unsent)
            .filter(|turn| turn.crowded || !turn.heard)
            .map(|turn| turn.message.clone());
        let lost = self
            .added
            .iter()
            .filter(|one| one.became == Some(Joined::Unsure));
        let unsure = unsure.chain(lost.map(|one| one.message.clone()));
        let branches = self
            .asked_branches()
            .enumerate()
            .map(|(number, (id, _, _))| {
                let end = self.branches.get(number);
                Asks {
                    id: id.to_owned(),
                    branch: end.and_then(|end| end.as_ref().ok()).cloned(),
                    failed: end.and_then(|end| end.as_ref().err()).cloned(),
                }
            });
        let mut usage = self.usage.clone();
        usage.without_agents = self.agents.list().count();
        if let Some(context) = &mut usage.context {
            context.earlier = !self.context_is_new && !self.turns.is_empty();
        }
        let (answered, files) = self.last_answer();
        let state = self.state(alive);
        let (backs, aside_of) = (self.backs(), self.aside_of());
        let limits = !backs.is_empty() || aside_of.is_some();
        // Without a message that waits, nothing is held.
        let held = self.held().or_else(|| self.aside_failed());
        let held = held.filter(|_| self.waiting().next().is_some());
        Report {
            limits: if limits { LIMITS.to_vec() } else { Vec::new() },
            backs,
            aside_of,
            since: self.since(state),
            wanted: self.wanted(),
            came: self.came(state),
            failed: self.failed(),
            limit: self
                .turns
                .last()
                .filter(|turn| turn.failed.is_some())
                .and_then(|turn| turn.limit),
            mark: self.mark,
            answered,
            files,
            id: self.about.id.clone(),
            title: self.title(),
            state,
            reason: self.interrupted.clone(),
            last: self.last,
            turn: self.turn(),
            replies: self.replies(),
            runner: alive,
            unasked: self.unasked,
            waiting: self.waiting().map(|said| said.id.clone()).collect(),
            on: self.on(),
            held: held.map(|why| first_of(why, CAME)),
            open,
            allowed: allowed.collect(),
            place: self.about.place.clone(),
            base: self.base.clone(),
            unprepared: self.prepare_failed().map(|failed| {
                let commands = self.preparation().map(|one| one.commands.clone());
                Unprepared {
                    commands: commands.unwrap_or_default(),
                    ..failed.clone()
                }
            }),
            branches: branches.collect(),
            unsure: unsure.collect(),
            agents,
            model: self.model.clone(),
            chosen_model: self.wanted_model().map(str::to_owned),
            effort: self.effort.clone(),
            chosen_effort: self.wanted_effort().map(str::to_owned),
            mode: self.mode.clone(),
            chosen_mode: self.wanted_mode().map(|(_, mode)| mode.to_owned()),
            shown_mode: self.about.engine.shown_mode.clone(),
            harness: self.harness.clone(),
            opened: self.opened.clone(),
            commands: self.commands.clone(),
            command_descriptions: self.command_descriptions.clone(),
            tasks: self.tasks.clone(),
            runs_on: (self.runs_on() && !self.has_open_turn()).then(|| self.runs_on.clone()),
            session: self.session.clone(),
            sessions: self.sessions.clone(),
            started: self.starts.list(),
            lost: self.lost.clone(),
            usage,
            unread: self.unread,
            closing: self.closing(),
        }
    }
}

/// What an agent that isn't at work any more says about a stop that was asked for.
pub(crate) fn stop_came_to(state: AgentState) -> Option<StopState> {
    match state {
        AgentState::Stopped => Some(StopState::Stopped),
        AgentState::Done | AgentState::Failed => Some(StopState::Ended),
        AgentState::Unknown => Some(StopState::Lost),
        _ => None,
    }
}

/// What a command does, in the engine's words: their beginning, with "…" where the rest was.
fn described(says: &str) -> Option<String> {
    // More than is kept, to see whether something is left out.
    let says = shown(says, 2 * LONGEST_DESCRIPTION)?;
    if says.chars().count() <= LONGEST_DESCRIPTION {
        return Some(says);
    }
    let beginning: String = says.chars().take(LONGEST_DESCRIPTION - 1).collect();
    Some(format!("{}…", beginning.trim_end()))
}

/// An edit is what a tool call shows as a difference. A call that failed, or that was refused,
/// changed nothing.
fn note_edits(edits: &mut BTreeMap<String, Vec<String>>, update: &Value) {
    let kind = update["sessionUpdate"].as_str();
    if !matches!(kind, Some("tool_call" | "tool_call_update")) {
        return;
    }
    let Some(id) = update["toolCallId"].as_str() else {
        return;
    };
    if update["status"] == "failed" {
        edits.remove(id);
        return;
    }
    let content = update["content"].as_array().into_iter().flatten();
    let paths: Vec<String> = content
        .filter(|one| one["type"] == "diff")
        .filter_map(|one| one["path"].as_str().map(str::to_owned))
        .collect();
    if !paths.is_empty() {
        edits.insert(id.to_owned(), paths);
    }
}

/// Keeps the end of what the main agent says, which is all that a list shows of it.
fn note_words(words: &mut String, ended: &mut bool, update: &Value) {
    match update["sessionUpdate"].as_str() {
        Some("tool_call") => *ended = true,
        Some("agent_message_chunk") => {
            let Some(text) = update["content"]["text"].as_str() else {
                return;
            };
            if std::mem::take(ended) {
                words.clear();
            }
            words.push_str(text);
            // Cut rarely, so that a long answer isn't copied with each piece of it.
            if words.len() > 8 * CAME {
                *words = last_of(words, CAME);
            }
        }
        _ => {}
    }
}

/// At most so many characters from the beginning.
fn first_of(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// The same from the end.
fn last_of(text: &str, most: usize) -> String {
    let start = text.char_indices().rev().take(most).last();
    text[start.map_or(text.len(), |(at, _)| at)..].to_owned()
}

fn is_none_edited(files: &usize) -> bool {
    *files == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(minutes: i64) -> Timestamp {
        Timestamp::from_second(1_800_000_000 + minutes * 60).unwrap()
    }

    fn told(talk: &mut Talk, minutes: i64, method: &str, params: Value) {
        let heard = Event::EngineNotified {
            method: method.into(),
            params,
            replay: false,
        };
        talk.add_event(at(minutes), heard);
    }

    fn says(talk: &mut Talk, minutes: i64) {
        let update = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "by itself" },
        });
        let params = json!({ "sessionId": "s1", "update": update });
        told(talk, minutes, "session/update", params);
    }

    fn drawn(talk: &Talk) -> Vec<(SpanState, i64, Option<i64>)> {
        let minutes = |time: Timestamp| time.duration_since(at(0)).as_mins();
        let main = talk.main_agent(true).unwrap();
        let spans = main.spans.iter();
        spans
            .map(|span| (span.state, minutes(span.from), span.to.map(minutes)))
            .collect()
    }

    #[test]
    fn each_burst_of_the_main_agent_ends_where_it_was_last_heard() {
        let dir = tempfile::tempdir().unwrap();
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "opencode", "command": ["opencode"] },
        });
        std::fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
        let mut talk = Talk::load(dir.path()).unwrap();
        let child = |status: &str| {
            json!({
                "rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
                "type": "status", "status": status,
            })
        };
        talk.add_event(
            at(0),
            Event::SessionOpened {
                session: "s1".into(),
            },
        );
        talk.add_event(at(0), Event::EngineStarted { pid: 1 });
        talk.add_event(
            at(0),
            Event::MessageSending {
                message: "m1".into(),
                turn: 1,
            },
        );
        told(
            &mut talk,
            1,
            "opencode/session/child_update",
            child("running"),
        );
        talk.add_event(
            at(2),
            Event::TurnEnded {
                stop_reason: "end_turn".into(),
                error: None,
                turn: Some(1),
            },
        );
        talk.add_event(at(2), Event::AgentsWaiting { unasked: false });
        says(&mut talk, 10);
        says(&mut talk, 11);
        says(&mut talk, 71);
        use SpanState::{Waiting, Working};
        let mut expected = vec![
            (Working, 0, Some(2)),
            (Waiting, 2, Some(10)),
            (Working, 10, Some(11)),
            (Waiting, 11, Some(71)),
            (Working, 71, Some(71)),
            (Waiting, 71, None),
        ];
        assert_eq!(drawn(&talk), expected);
        // The others are done. It doesn't wait, and nothing says that it still works.
        told(
            &mut talk,
            72,
            "opencode/session/child_update",
            child("completed"),
        );
        expected.pop();
        assert_eq!(drawn(&talk), expected);
    }

    #[test]
    fn an_answer_has_the_files_that_its_turn_edited() {
        let dir = tempfile::tempdir().unwrap();
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "opencode", "command": ["opencode"] },
        });
        std::fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
        let mut talk = Talk::load(dir.path()).unwrap();
        let edit = |talk: &mut Talk, id: &str, status: &str, path: &str| {
            let update = json!({
                "sessionUpdate": "tool_call_update",
                "toolCallId": id,
                "status": status,
                "content": [{ "type": "diff", "path": path, "newText": "x" }],
            });
            let params = json!({ "sessionId": "s1", "update": update });
            told(talk, 1, "session/update", params);
        };
        let send = |talk: &mut Talk, turn: u32| {
            talk.add_event(
                at(1),
                Event::MessageSending {
                    message: format!("m{turn}"),
                    turn,
                },
            );
        };
        let end = |talk: &mut Talk, turn: u32, stop_reason: &str| {
            talk.add_event(
                at(2),
                Event::TurnEnded {
                    stop_reason: stop_reason.into(),
                    error: None,
                    turn: Some(turn),
                },
            );
        };
        send(&mut talk, 1);
        assert_eq!(talk.report(false).answered, None);
        edit(&mut talk, "a", "completed", "/one");
        edit(&mut talk, "b", "completed", "/one");
        edit(&mut talk, "c", "pending", "/two");
        // Refused, so it changed nothing.
        edit(&mut talk, "c", "failed", "/two");
        end(&mut talk, 1, "end_turn");
        let report = talk.report(false);
        assert_eq!((report.answered, report.files), (Some(at(2)), 1));
        send(&mut talk, 2);
        end(&mut talk, 2, "cancelled");
        let report = talk.report(false);
        assert_eq!((report.answered, report.files), (None, 0));
    }

    #[test]
    fn a_limit_that_ended_the_latest_turn_is_in_the_report_until_the_next_one() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let send = |talk: &mut Talk, turn| {
            let message = "m1".into();
            talk.add_event(at(1), Event::MessageSending { message, turn });
        };
        let fails = |talk: &mut Talk, turn| {
            let stop_reason = "error".into();
            let error = Some("no".into());
            let turn = Some(turn);
            talk.add_event(
                at(2),
                Event::TurnEnded {
                    stop_reason,
                    error,
                    turn,
                },
            );
        };
        let until = Some(at(60));
        send(&mut talk, 1);
        talk.add_event(at(2), Event::LimitReached { until });
        fails(&mut talk, 1);
        assert_eq!(talk.report(false).limit, Some(Limited { until }));
        send(&mut talk, 2);
        assert_eq!(talk.report(false).limit, None);
        fails(&mut talk, 2);
        assert_eq!(talk.report(false).limit, None);
    }

    /// A conversation with a session, without any line yet.
    fn begun(dir: &Path) -> Talk {
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "opencode", "command": ["opencode"] },
        });
        std::fs::write(dir.join("conversation.json"), about.to_string()).unwrap();
        let mut talk = Talk::load(dir).unwrap();
        opens(&mut talk, "s1");
        talk
    }

    fn opens(talk: &mut Talk, session: &str) {
        let session = session.to_owned();
        talk.add_event(at(0), Event::SessionOpened { session });
    }

    fn updates(talk: &mut Talk, session: &str, update: Value) {
        let params = json!({ "sessionId": session, "update": update });
        told(talk, 1, "session/update", params);
    }

    fn fills(talk: &mut Talk, used: u64, size: u64) {
        let update = json!({ "sessionUpdate": "usage_update", "used": used, "size": size });
        updates(talk, "s1", update);
    }

    fn context(talk: &Talk) -> Option<(u64, u64)> {
        let context = talk.report(false).usage.context;
        context.map(|one| (one.used, one.size))
    }

    #[test]
    fn the_context_is_what_the_engine_said_last_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        assert_eq!(context(&talk), None);
        fills(&mut talk, 10, 100);
        fills(&mut talk, 20, 100);
        assert_eq!(context(&talk), Some((20, 100)));
        // Of a session that isn't the main one, such as an agent below it.
        let agent = json!({ "sessionUpdate": "usage_update", "used": 1, "size": 9 });
        updates(&mut talk, "another", agent);
        assert_eq!(context(&talk), Some((20, 100)));
        // A size of 0 is one that isn't known.
        fills(&mut talk, 30, 0);
        assert_eq!(context(&talk), None);

        // OpenCode says nothing new after a summary, and what it said before is too much then.
        let summary = |talk: &mut Talk, status: &str| {
            let update = json!({
                "sessionUpdate": "session_info_update",
                "_meta": { "opencode/compaction": { "status": status, "reason": "manual" } },
            });
            updates(talk, "s1", update);
        };
        fills(&mut talk, 90, 100);
        summary(&mut talk, "started");
        summary(&mut talk, "failed");
        assert_eq!(context(&talk), Some((90, 100)));
        summary(&mut talk, "completed");
        assert_eq!(context(&talk), None);

        // The same in ACP's way, which it uses with a client that announces it.
        fills(&mut talk, 90, 100);
        let update = json!({"sessionUpdate": "compaction_update", "compactionId": "c",
            "status": "completed"});
        updates(&mut talk, "s1", update);
        assert_eq!(context(&talk), None);

        // It goes with the session, and another process of the same session has it still.
        fills(&mut talk, 20, 100);
        opens(&mut talk, "s1");
        assert_eq!(context(&talk), Some((20, 100)));
        opens(&mut talk, "s2");
        assert_eq!(context(&talk), None);

        // The size was that of the model.
        let uses = |talk: &mut Talk, model: &str| {
            let model = Some(model.to_owned());
            talk.add_event(
                at(2),
                Event::ModelSet {
                    model,
                    effort: None,
                },
            );
        };
        opens(&mut talk, "s1");
        uses(&mut talk, "small");
        fills(&mut talk, 20, 100);
        uses(&mut talk, "small");
        assert_eq!(context(&talk), Some((20, 100)));
        uses(&mut talk, "large");
        assert_eq!(context(&talk), None);
    }

    #[test]
    fn a_number_of_the_context_from_before_the_latest_turn_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let earlier = |talk: &Talk| talk.report(false).usage.context.map(|one| one.earlier);
        let turn = |talk: &mut Talk, turn: u32| {
            let message = format!("m{turn}");
            talk.add_event(at(1), Event::MessageSending { message, turn });
        };
        let ends = |talk: &mut Talk, turn: u32| {
            let ended = Event::TurnEnded {
                stop_reason: "end_turn".into(),
                error: None,
                turn: Some(turn),
            };
            talk.add_event(at(2), ended);
        };
        // Before the first turn there is nothing that it could be older than.
        fills(&mut talk, 10, 100);
        assert_eq!(earlier(&talk), Some(false));
        turn(&mut talk, 1);
        fills(&mut talk, 20, 100);
        ends(&mut talk, 1);
        assert_eq!(earlier(&talk), Some(false));
        // A turn that ends well, and the engine says nothing of the context.
        turn(&mut talk, 2);
        ends(&mut talk, 2);
        assert_eq!(earlier(&talk), Some(true));
        // It can still say it after the turn.
        fills(&mut talk, 30, 100);
        assert_eq!(earlier(&talk), Some(false));
    }

    #[test]
    fn the_list_of_tasks_is_the_latest_of_the_main_agent_in_its_session() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let list = |talk: &Talk| {
            let tasks = talk.report(false).tasks;
            let entries = tasks.entries.into_iter();
            entries
                .map(|task| (task.text, task.status))
                .collect::<Vec<_>>()
        };
        let one = |text: &str| vec![(text.to_owned(), "pending".to_owned())];
        let plan = |talk: &mut Talk, session: &str, texts: &[&str]| {
            let entry = |text: &&str| json!({ "content": text, "status": "pending" });
            let entries: Vec<_> = texts.iter().map(entry).collect();
            let update = json!({ "sessionUpdate": "plan", "entries": entries });
            updates(talk, session, update);
        };
        assert_eq!(list(&talk), []);
        plan(&mut talk, "s1", &["a"]);
        plan(&mut talk, "s1", &["b"]);
        assert_eq!(list(&talk), one("b"));
        // Of an agent below it.
        plan(&mut talk, "another", &["c"]);
        assert_eq!(list(&talk), one("b"));

        // As OpenCode sets it, which this conversation has.
        let call = |talk: &mut Talk, kind: &str, more: Value| {
            let mut update = json!({ "sessionUpdate": kind, "toolCallId": "t" });
            for (name, value) in more.as_object().into_iter().flatten() {
                update[name] = value.clone();
            }
            updates(talk, "s1", update);
        };
        call(&mut talk, "tool_call", json!({ "name": "todowrite" }));
        let input = json!({ "todos": [{ "content": "d", "status": "pending" }] });
        let runs = json!({ "status": "in_progress", "rawInput": input });
        call(&mut talk, "tool_call_update", runs);
        assert_eq!(list(&talk), one("b"));
        call(
            &mut talk,
            "tool_call_update",
            json!({ "status": "completed" }),
        );
        assert_eq!(list(&talk), one("d"));

        // The same session in a new process has it still, and another one has none.
        opens(&mut talk, "s1");
        assert_eq!(list(&talk), one("d"));
        opens(&mut talk, "s2");
        assert_eq!(list(&talk), []);
        plan(&mut talk, "s2", &["e"]);
        plan(&mut talk, "s2", &[]);
        assert_eq!(list(&talk), []);
        plan(&mut talk, "s2", &["f"]);
        let lost = Event::SessionLost {
            session: "s2".into(),
            reason: "gone".into(),
        };
        talk.add_event(at(2), lost);
        assert_eq!(list(&talk), []);
    }

    #[test]
    fn a_command_comes_with_what_the_engine_says_it_does() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let listed = json!([
            { "name": "greet", "description": "Says\n\u{1b}[2J hel\u{202e}lo", "new": 1 },
            { "name": "quiet", "description": " " },
            { "name": "bare" },
            { "name": "long", "description": "d".repeat(9_000) },
            { "description": "of no command" },
        ]);
        let update = json!({
            "sessionUpdate": "available_commands_update", "availableCommands": listed,
        });
        updates(&mut talk, "s1", update);
        let report = talk.report(false);
        assert_eq!(report.commands, ["greet", "quiet", "bare", "long"]);
        let described: Vec<_> = report.command_descriptions.keys().collect();
        assert_eq!(described, ["greet", "long"]);
        // Each character that is no text became a space, and the one that turns text is gone.
        assert_eq!(report.command_descriptions["greet"], "Says  [2J hello");
        let long = &report.command_descriptions["long"];
        assert_eq!(long, &format!("{}…", "d".repeat(LONGEST_DESCRIPTION - 1)));
    }

    #[test]
    fn a_name_of_a_command_that_could_not_be_sent_as_it_is_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let odd = [
            "n".repeat(201),
            "two\nlines".into(),
            "two\u{2028}lines".into(),
            "a\u{1b}[2J".into(),
            "turned\u{202e}".into(),
            "hid\u{200b}den".into(),
            " space".into(),
            String::new(),
        ];
        let fine = ["ü".repeat(200), "apps/web:ship".into()];
        let many = (0..MOST_COMMANDS).map(|n| format!("c{n}"));
        let names = odd.into_iter().chain(fine.clone()).chain(many);
        let listed: Vec<_> = names.map(|name| json!({ "name": name })).collect();
        let update = json!({
            "sessionUpdate": "available_commands_update", "availableCommands": listed,
        });
        updates(&mut talk, "s1", update);
        let commands = talk.report(false).commands;
        assert_eq!(commands[..2], fine);
        assert_eq!(commands.len(), MOST_COMMANDS);
    }

    #[test]
    fn a_size_that_opencode_may_have_taken_is_said_to_be_unsure() {
        let dir = tempfile::tempdir().unwrap();
        let mut talk = begun(dir.path());
        let unsure = |talk: &Talk| talk.report(false).usage.context.unwrap().size_unsure;
        fills(&mut talk, 2_500, 200_000);
        assert_eq!(context(&talk), Some((2_500, 200_000)));
        assert!(unsure(&talk));
        let written = serde_json::to_value(talk.report(false).usage).unwrap();
        assert_eq!(written["context"]["size_unsure"], true);
        fills(&mut talk, 2_500, 100_000);
        assert!(!unsure(&talk));
        let written = serde_json::to_value(talk.report(false).usage).unwrap();
        assert_eq!(written["context"].get("size_unsure"), None);
    }

    /// A record from before the adapter asked has the window of a model for the size.
    #[test]
    fn a_size_that_claude_code_didnt_say_of_the_session_is_not_taken() {
        let dir = tempfile::tempdir().unwrap();
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "claude", "command": ["flab:claude"] },
        });
        std::fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
        let mut talk = Talk::load(dir.path()).unwrap();
        opens(&mut talk, "s1");
        let old = json!({
            "sessionUpdate": "usage_update", "used": 132_000, "size": 1_000_000,
            "cost": { "amount": 0.5, "currency": "USD" },
        });
        updates(&mut talk, "s1", old.clone());
        assert_eq!(context(&talk), None);

        let marked = |used: u64, size: u64, what: &str| {
            json!({
                "sessionUpdate": "usage_update", "used": used, "size": size,
                "_meta": { "flab/context": what },
            })
        };
        updates(&mut talk, "s1", marked(132_000, 400_000, "session"));
        assert_eq!(context(&talk), Some((132_000, 400_000)));
        // The end of the next turn, before Claude Code has said it.
        updates(&mut talk, "s1", marked(0, 0, "follows"));
        assert_eq!(context(&talk), Some((132_000, 400_000)));
        updates(&mut talk, "s1", marked(0, 0, "session"));
        assert_eq!(context(&talk), None);
        updates(&mut talk, "s1", marked(132_000, 200_000, "session"));
        assert_eq!(context(&talk), Some((132_000, 200_000)));
        updates(&mut talk, "s1", old);
        assert_eq!(context(&talk), None);
    }

    #[test]
    fn what_was_kept_before_the_context_was_read_can_still_be_read() {
        let usage: Usage =
            serde_json::from_value(json!({ "tokens": null, "cost": null, "without_agents": 0 }))
                .unwrap();
        assert_eq!(usage.context, None);
        let written = serde_json::to_value(usage).unwrap();
        assert_eq!(written.get("context"), None);
    }

    #[test]
    fn a_line_that_cannot_be_read_is_counted_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "opencode", "command": ["opencode"] },
        });
        std::fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
        std::fs::write(dir.path().join(SAID), "{\"id\": \"m1\"\n{}\n").unwrap();
        let mut talk = Talk::load(dir.path()).unwrap();
        assert_eq!(talk.report(false).unread, 2);
        // Reading again doesn't count them again.
        talk.read().unwrap();
        assert_eq!(talk.report(false).unread, 2);
    }

    /// A conversation whose record has these lines, read from the files alone.
    fn read(said: &[Value], events: &[Value]) -> Talk {
        let dir = tempfile::tempdir().unwrap();
        let about = json!({
            "id": "c", "at": at(0), "place": { "type": "empty" },
            "engine": { "name": "opencode", "command": ["opencode"] },
        });
        let lines =
            |all: &[Value]| -> String { all.iter().map(|one| format!("{one}\n")).collect() };
        std::fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
        std::fs::write(dir.path().join("said.jsonl"), lines(said)).unwrap();
        std::fs::write(dir.path().join("events.jsonl"), lines(events)).unwrap();
        Talk::load(dir.path()).unwrap()
    }

    fn message(id: &str, minute: i64, text: &str) -> Value {
        json!({ "id": id, "at": at(minute), "type": "message", "text": text })
    }

    fn line(minute: i64, mut event: Value) -> Value {
        event["at"] = json!(at(minute));
        event
    }

    fn sending(minute: i64, turn: u32) -> Value {
        let message = format!("m{turn}");
        line(
            minute,
            json!({ "type": "message.sending", "message": message, "turn": turn }),
        )
    }

    fn chunk(minute: i64, text: &str) -> Value {
        let update = json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": text },
        });
        let params = json!({ "sessionId": "s1", "update": update });
        line(
            minute,
            json!({ "type": "engine.notified", "method": "session/update", "params": params }),
        )
    }

    fn ended(minute: i64) -> Value {
        line(
            minute,
            json!({ "type": "turn.ended", "stop_reason": "end_turn", "turn": 1 }),
        )
    }

    fn started(minute: i64) -> Value {
        line(minute, json!({ "type": "runner.started", "runner_pid": 1 }))
    }

    #[test]
    fn what_stopped_with_its_runner_is_as_old_as_the_last_that_the_runner_wrote() {
        let said = [message("m1", 0, "Go")];
        let events = [started(0), sending(1, 1), chunk(3, "Half")];
        // Nobody has noticed it yet: the runner is just not there.
        let mut talk = read(&said, &events);
        talk.lose("the runner went away");
        let report = talk.report(false);
        assert_eq!(report.state, State::Interrupted);
        assert_eq!(report.since, at(3));
        assert_eq!(report.came.as_deref(), Some("Half"));
        assert_eq!(report.failed.as_deref(), Some("the runner went away"));

        // A day later, the next runner says so. That is not when it stopped.
        let next = [
            started(1_440),
            line(
                1_440,
                json!({ "type": "turn.interrupted", "turn": 1, "reason": "the runner went away" }),
            ),
        ];
        let report = read(&said, &[&events[..], &next].concat()).report(true);
        assert_eq!((report.state, report.since), (State::Interrupted, at(3)),);
        assert_eq!(report.failed.as_deref(), Some("the runner went away"));
    }

    #[test]
    fn a_new_runner_leaves_since_when_an_answer_waits() {
        let said = [message("m1", 0, "Go")];
        let events = [
            started(0),
            sending(1, 1),
            chunk(2, "Yes."),
            ended(2),
            started(60),
        ];
        let report = read(&said, &events).report(false);
        assert_eq!((report.state, report.since), (State::Ready, at(2)));
        assert_eq!(report.came.as_deref(), Some("Yes."));
        assert_eq!(report.failed, None);
    }

    #[test]
    fn what_a_list_says_is_cut_between_characters() {
        let text = "é\u{1F600}".repeat(5_000);
        let said = [message("m1", 0, &text)];
        let pieces: Vec<_> = (0..40).map(|_| chunk(1, &text[..600])).collect();
        let events = [&[sending(1, 1)], &pieces[..], &[ended(2)]].concat();
        let report = read(&said, &events).report(false);
        let wanted: String = text.chars().take(300).collect();
        assert_eq!(report.wanted, Some(wanted));
        let all = text[..600].repeat(40);
        let came: String = all.chars().skip(all.chars().count() - 1_000).collect();
        assert_eq!(report.came, Some(came));
    }

    #[test]
    fn a_message_that_was_taken_back_is_not_what_is_wanted_and_holds_nothing() {
        let held = line(
            1,
            json!({ "type": "messages.held", "reason": "no engine", "lines": 1 }),
        );
        let report = read(&[message("m1", 0, "Go")], std::slice::from_ref(&held)).report(false);
        assert_eq!(report.held.as_deref(), Some("no engine"));
        assert_eq!(
            (report.wanted.as_deref(), report.since),
            (Some("Go"), at(1))
        );

        let back = json!({ "id": "m2", "at": at(2), "type": "take_back", "message": "m1" });
        let report = read(&[message("m1", 0, "Go"), back], &[held]).report(false);
        assert_eq!((report.held, report.wanted), (None, None));
    }

    #[test]
    fn lines_that_cant_be_read_change_nothing_of_it() {
        let said = [
            message("m1", 0, "Go"),
            json!({ "type": "from_a_newer_flab" }),
        ];
        let newer = json!({ "at": at(9), "type": "from_a_newer_flab" });
        let events = [
            sending(1, 1),
            newer.clone(),
            chunk(2, "Yes."),
            ended(2),
            newer,
        ];
        let report = read(&said, &events).report(false);
        assert_eq!((report.state, report.since), (State::Ready, at(2)));
        assert_eq!(report.wanted.as_deref(), Some("Go"));
        assert_eq!(report.came.as_deref(), Some("Yes."));
    }

    fn named(session: &str, title: &Value) -> Value {
        let update = json!({ "sessionUpdate": "session_info_update", "title": title });
        update_of(session, &update)
    }

    fn update_of(session: &str, update: &Value) -> Value {
        let params = json!({ "sessionId": session, "update": update });
        line(
            2,
            json!({ "type": "engine.notified", "method": "session/update", "params": params }),
        )
    }

    fn opened(session: &str) -> Value {
        line(1, json!({ "type": "session.opened", "session": session }))
    }

    fn given(title: &str) -> Value {
        json!({ "id": "t1", "at": at(3), "type": "title", "title": title })
    }

    fn title_of(said: &[Value], events: &[Value]) -> String {
        read(said, events).report(false).title
    }

    #[test]
    fn the_title_is_the_engines_and_that_of_the_first_message_until_it_has_one() {
        let said = [message("m1", 0, "Please round\nthe totals")];
        let mut events = vec![opened("s1"), sending(1, 1)];
        let title = |events: &[Value]| title_of(&said, events);
        assert_eq!(title(&events), "Please round the totals");
        // What is named after it takes the first line only.
        assert_eq!(read(&said, &events).proposal(), "Please round");

        // What it calls a session that has no title yet says nothing.
        for placeholder in [
            "New session - 2026-12-31T10:15:00.000Z",
            "Child session - 2026-12-31T10:15:00.000Z",
            "New session - 2026-12-31T10:15:00.000Z (fork #12)",
        ] {
            events.push(named("s1", &json!(placeholder)));
            assert_eq!(title(&events), "Please round the totals");
        }
        events.push(named("s1", &json!("Round the totals")));
        assert_eq!(title(&events), "Round the totals");
        assert_eq!(read(&said, &events).proposal(), "Round the totals");
        // An update about something else, and one with a title that is none, leave it.
        events.push(update_of(
            "s1",
            &json!({ "sessionUpdate": "session_info_update" }),
        ));
        events.push(named("s1", &json!(7)));
        events.push(named(
            "s1",
            &json!("New session - 2026-12-31T11:00:00.000Z"),
        ));
        assert_eq!(title(&events), "Round the totals");
        // It is text from outside.
        events.push(named("s1", &json!("Fix\n\u{202e}the\u{1b} rounding")));
        assert_eq!(title(&events), "Fix the rounding");
        for own in [
            "New session - ideas",
            "New session - ideas (fork #1)",
            "New session - 2026-12-31T10:15:00.000Z (copy)",
        ] {
            events.push(named("s1", &json!(own)));
            assert_eq!(title(&events), own);
        }
        for nothing in [json!(null), json!(""), json!(" \u{200b}\n")] {
            events.push(named("s1", &json!("Round the totals")));
            events.push(named("s1", &nothing));
            assert_eq!(title(&events), "Please round the totals", "{nothing}");
        }
    }

    #[test]
    fn only_the_session_of_the_main_agent_gives_the_title() {
        let said = [message("m1", 0, "Go")];
        let child = json!({
            "sessionUpdate": "session_info_update", "title": "Of a subagent",
            "_meta": { "opencode/child-session": { "id": "b", "parentID": "s1" } },
        });
        let mut events = vec![
            opened("s1"),
            sending(1, 1),
            named("a", &json!("Of another session")),
            update_of("s1", &child),
        ];
        assert_eq!(title_of(&said, &events), "Go");

        events.push(named("s1", &json!("Of the first session")));
        // In a new session of the same conversation, the old title stays until there is another.
        events.push(opened("s2"));
        events.push(named("s1", &json!("Late")));
        assert_eq!(title_of(&said, &events), "Of the first session");
        events.push(named("s2", &json!("Of the second")));
        assert_eq!(title_of(&said, &events), "Of the second");
    }

    #[test]
    fn only_a_title_that_a_person_gave_on_the_page_is_their_name_for_it() {
        let first = message("m1", 0, "Round the totals of receipts");
        let title = |by: &str, title: &str| {
            let by: Value = serde_json::from_str(by).unwrap();
            json!({ "id": "t1", "at": at(3), "type": "title", "title": title, "by": by })
        };
        let of = |titles: &[Value]| {
            let said = [std::slice::from_ref(&first), titles].concat();
            read(&said, &[named("s1", &json!("Rounding"))]).named_by_person()
        };
        let person = r#"{"who":"person","through":"page"}"#;
        assert_eq!(of(&[]), None);
        assert_eq!(
            of(&[title(person, " My\nreceipts\u{1b} ")]).as_deref(),
            Some("My receipts")
        );
        for by in [
            r#"{"who":"tool","claimed_name":"flab/conversation","through":"page"}"#,
            r#"{"who":"agent","conversation":"c1","through":"mcp"}"#,
            r#"{"who":"account","through":"api"}"#,
            r#"{"who":"account","through":"command"}"#,
            r#"{"who":"person","through":"api"}"#,
            r#"{"who":"flab"}"#,
            r#"{"who":"somebody new","through":"page"}"#,
            "null",
        ] {
            assert_eq!(of(&[title(by, "Receipts")]), None, "{by}");
            // What somebody else said last is what the list shows, so the earlier one is gone.
            let both = [title(person, "Mine"), title(by, "Receipts")];
            assert_eq!(of(&both), None, "{by}");
        }
        // Emptied again.
        let both = [title(person, "Mine"), title(person, " ")];
        assert_eq!(of(&both), None);
        // What it began with has the key of the first message.
        let mut began = title(person, "Receipts");
        began["key"] = json!("k1");
        assert_eq!(of(&[began]), None);
    }

    #[test]
    fn only_what_a_person_says_to_go_on_counts_as_a_reply() {
        let replies = |by: &Value| {
            let mut said = [
                message("m1", 0, "Go"),
                json!({ "id": "a1", "at": at(1), "type": "answer", "request": "r1", "answer": "once" }),
                json!({ "id": "f1", "at": at(2), "type": "form", "request": "r2" }),
                json!({ "id": "s1", "at": at(3), "type": "stop", "turn": 1 }),
                json!({ "id": "t1", "at": at(4), "type": "title", "title": "Receipts" }),
            ];
            for one in &mut said {
                one["by"] = by.clone();
            }
            read(&said, &[]).report(false).replies
        };
        assert_eq!(replies(&json!({"who": "person", "through": "page"})), 4);
        assert_eq!(replies(&json!({"who": "account", "through": "command"})), 4);
        for by in [
            json!({"who": "tool", "claimed_name": "flab/conversation", "through": "page"}),
            json!({"who": "agent", "conversation": "c1", "through": "mcp"}),
            json!({"who": "flab"}),
            Value::Null,
        ] {
            assert_eq!(replies(&by), 0, "{by}");
        }
    }

    #[test]
    fn a_title_of_yours_wins_until_you_empty_it() {
        let first = message("m1", 0, "Go");
        let events = [
            opened("s1"),
            sending(1, 1),
            named("s1", &json!("The engine's")),
        ];
        let yours = [first.clone(), given(" Mine\nonly ")];
        assert_eq!(title_of(&yours, &events), "Mine only");
        // Also over a later one of the engine.
        let later = [&events[..], &[named("s1", &json!("A later one"))]].concat();
        assert_eq!(title_of(&yours, &later), "Mine only");
        let emptied = [first.clone(), given("Mine"), given("")];
        assert_eq!(title_of(&emptied, &later), "A later one");
        assert_eq!(title_of(&emptied, &[]), "Go");
        // A message that has only cards says nothing.
        let cards = [message("m1", 0, ""), message("m2", 1, "About these")];
        assert_eq!(title_of(&cards, &[]), "About these");
    }

    /// The mark as it is after each of these lines.
    fn marks(said: &[Value], events: &[Value]) -> Vec<u64> {
        let after = |lines| read(said, &events[..lines]).report(true).mark;
        (1..=events.len()).map(after).collect()
    }

    fn asks(minute: i64, id: &str, command: &str) -> Value {
        let request = json!({
            "toolCall": { "name": "bash", "kind": "execute", "rawInput": { "command": command } },
            "options": [{ "kind": "allow_once", "optionId": "yes" }],
        });
        line(
            minute,
            json!({ "type": "permission.waiting", "id": id, "request": request }),
        )
    }

    fn cut_off(minute: i64) -> Value {
        let reason = "the runner went away";
        line(
            minute,
            json!({ "type": "turn.interrupted", "turn": 1, "reason": reason }),
        )
    }

    #[test]
    fn the_mark_grows_with_each_thing_that_comes_for_the_person() {
        let said = [message("m1", 0, "Go"), message("m2", 0, "More")];
        let events = [
            started(0),
            sending(1, 1),
            asks(2, "r1", "ls"),
            // A second question while the first is open.
            asks(2, "r2", "rm notes"),
            ended(3),
            // The engine goes on by itself in the same turn.
            chunk(4, "And more."),
            // The clock went back, which changes nothing.
            chunk(-100, "More."),
            line(
                -50,
                json!({ "type": "messages.held", "reason": "no engine", "lines": 2 }),
            ),
        ];
        assert_eq!(marks(&said, &events), [0, 0, 6, 8, 10, 12, 14, 16]);
    }

    #[test]
    fn what_was_allowed_before_asks_nobody() {
        let yes = json!({
            "id": "a1", "at": at(2), "type": "answer", "request": "r1", "answer": "conversation",
        });
        let said = [message("m1", 0, "Go"), yes];
        let events = [
            sending(1, 1),
            asks(2, "r1", "ls"),
            asks(3, "r2", "ls"),
            asks(4, "r3", "rm notes"),
        ];
        assert_eq!(marks(&said, &events), [0, 4, 4, 8]);
    }

    #[test]
    fn an_interruption_comes_once_however_late_a_line_says_it() {
        let said = [message("m1", 0, "Go"), message("m2", 10, "Again")];
        let events = [started(0), sending(1, 1), chunk(3, "Half")];
        let mut talk = read(&said, &events);
        assert_eq!(talk.report(true).mark, 0);
        // Only the state says it: the runner is just not there.
        talk.lose("the runner went away");
        let gone = talk.report(false).mark;
        assert!(gone > 0);

        // The next runner writes it down.
        let next = [started(9), cut_off(9)];
        let all = [&events[..], &next].concat();
        assert_eq!(marks(&said, &all)[3..], [gone, gone]);
        // And what comes then is larger.
        let all = [&all[..], &[sending(10, 2), ended(11)]].concat();
        assert!(read(&said, &all).report(true).mark > gone);
    }

    #[test]
    fn what_the_person_stopped_is_neither_a_failure_nor_news() {
        let stop = json!({ "id": "s1", "at": at(2), "type": "stop", "turn": 1 });
        let said = [message("m1", 0, "Go"), stop];
        let with_an_error = line(
            3,
            json!({
                "type": "turn.ended", "stop_reason": "error", "error": "cancelled it", "turn": 1,
            }),
        );
        let cancelled = line(
            3,
            json!({ "type": "turn.ended", "stop_reason": "cancelled", "turn": 1 }),
        );
        for end in [with_an_error.clone(), cancelled, cut_off(3)] {
            let report = read(&said, &[sending(1, 1), end]).report(true);
            assert_eq!((report.failed, report.mark), (None, 0));
        }
        // Without a "Stop", it is both.
        let report = read(&said[..1], &[sending(1, 1), with_an_error]).report(true);
        assert_eq!(
            (report.failed.as_deref(), report.mark),
            (Some("cancelled it"), 4)
        );
    }

    #[test]
    fn work_without_words_after_a_turn_is_nothing_that_comes() {
        let said = [message("m1", 0, "Go")];
        let by_itself = |update: Value| {
            let params = json!({ "sessionId": "s1", "update": update });
            line(
                3,
                json!({ "type": "engine.notified", "method": "session/update", "params": params }),
            )
        };
        let text = |text: &str| json!({ "type": "text", "text": text });
        let events = [
            sending(1, 1),
            ended(2),
            by_itself(json!({ "sessionUpdate": "agent_thought_chunk", "content": text("Hm.") })),
            by_itself(json!({ "sessionUpdate": "tool_call", "toolCallId": "1" })),
            by_itself(json!({ "sessionUpdate": "tool_call_update", "toolCallId": "1" })),
            by_itself(json!({ "sessionUpdate": "agent_message_chunk", "content": text("") })),
            chunk(4, "Done too."),
        ];
        assert_eq!(marks(&said, &events), [0, 4, 4, 4, 4, 4, 14]);
    }

    fn stop(minute: i64) -> Value {
        json!({ "id": "s1", "at": at(minute), "type": "stop", "turn": 1 })
    }

    fn failed(minute: i64) -> Value {
        line(
            minute,
            json!({ "type": "turn.ended", "stop_reason": "error", "error": "no", "turn": 1 }),
        )
    }

    #[test]
    fn the_context_of_a_turn_that_was_cut_off_is_only_there_if_it_can_be_told() {
        let of = |minute, used: u64| {
            let update = json!({ "sessionUpdate": "usage_update", "used": used, "size": 100 });
            let params = json!({ "sessionId": "s1", "update": update });
            line(
                minute,
                json!({ "type": "engine.notified", "method": "session/update", "params": params }),
            )
        };
        let opened = line(0, json!({ "type": "session.opened", "session": "s1" }));
        let exited = line(4, json!({ "type": "engine.exited" }));
        let stopped = line(5, json!({ "type": "stopped", "stop": "s1" }));
        let cancelled = line(
            4,
            json!({ "type": "turn.ended", "stop_reason": "cancelled", "turn": 2 }),
        );
        let begun = [opened, sending(1, 1), of(1, 80), ended(2), sending(3, 2)];
        let after = |said: &[Value], more: &[Value]| {
            let talk = read(said, &[&begun[..], more].concat());
            (talk.report(false).state, context(&talk))
        };
        let messages = [message("m1", 0, "Go"), message("m2", 2, "More")];

        // It says that it was interrupted, so the page can say of when the number is.
        let end = after(&messages, std::slice::from_ref(&exited));
        assert_eq!(end, (State::Interrupted, Some((80, 100))));

        // Nothing says so after a "Stop", whether the engine answered it or had to be ended.
        let mut said = messages.to_vec();
        said.push(json!({ "id": "s1", "at": at(3), "type": "stop", "turn": 2 }));
        for end in [&exited, &cancelled] {
            let end = after(&said, &[end.clone(), stopped.clone()]);
            assert_eq!(end, (State::Ready, None));
        }
        // What it said of this turn holds.
        let end = after(&said, &[of(4, 90), cancelled, stopped]);
        assert_eq!(end, (State::Ready, Some((90, 100))));
        // An engine that ends without any work takes nothing with it.
        let idle = read(&messages, &[&begun[..4], &[exited]].concat());
        assert_eq!(context(&idle), Some((80, 100)));
        assert_eq!(idle.report(false).state, State::Ready);
    }

    #[test]
    fn a_later_stop_leaves_what_an_error_brought() {
        let child = json!({
            "rootSessionId": "s1", "childSessionId": "a", "parentSessionId": "s1",
            "type": "status", "status": "running",
        });
        let events = [
            line(0, json!({ "type": "session.opened", "session": "s1" })),
            sending(1, 1),
            line(
                1,
                json!({
                    "type": "engine.notified",
                    "method": "opencode/session/child_update",
                    "params": child,
                }),
            ),
            failed(2),
            line(2, json!({ "type": "agents.waiting" })),
        ];
        let before = read(&[message("m1", 0, "Go")], &events).report(true);
        assert_eq!((before.state, before.mark), (State::Working, 8));

        // The person stops the agent that still works.
        let said = [message("m1", 0, "Go"), stop(5)];
        let report = read(&said, &events).report(true);
        assert_eq!((report.mark, report.failed.as_deref()), (8, Some("no")));
        let ends = [
            line(6, json!({ "type": "engine.exited" })),
            line(6, json!({ "type": "stopped", "stop": "s1" })),
        ];
        let report = read(&said, &[&events[..], &ends].concat()).report(false);
        assert_eq!((report.mark, report.failed.as_deref()), (8, Some("no")));
    }

    #[test]
    fn the_last_words_of_what_was_stopped_are_nothing_that_comes() {
        let said = [message("m1", 0, "Go"), stop(2)];
        let stopped = line(3, json!({ "type": "stopped", "stop": "s1" }));
        let events = [sending(1, 1), failed(3), stopped, chunk(4, "Half a")];
        assert_eq!(marks(&said, &events), [0, 0, 0, 0]);
    }

    #[test]
    fn what_was_allowed_or_taken_back_later_changes_no_mark() {
        let yes = |minute| {
            json!({
                "id": "a1", "at": at(minute), "type": "answer", "request": "r1",
                "answer": "conversation",
            })
        };
        let events = [sending(1, 1), asks(2, "r1", "ls"), asks(3, "r2", "ls")];
        // Both were open when the person allowed the first one for the conversation.
        let said = [message("m1", 0, "Go"), yes(4)];
        assert_eq!(marks(&said, &events), [0, 4, 6]);
        // Said at the same time as the question, it was said before it.
        let said = [message("m1", 0, "Go"), yes(3)];
        assert_eq!(marks(&said, &events), [0, 4, 4]);
        // Taking it back later doesn't make the second one one that was asked.
        let back = json!({ "id": "f1", "at": at(9), "type": "forget", "answer": "a1" });
        let said = [message("m1", 0, "Go"), yes(2), back];
        assert_eq!(marks(&said, &events), [0, 4, 4]);
    }

    #[test]
    fn a_question_during_a_stop_asks_nobody() {
        let said = [message("m1", 0, "Go"), stop(2), message("m2", 5, "Again")];
        let cancelled = line(
            3,
            json!({ "type": "turn.ended", "stop_reason": "cancelled", "turn": 1 }),
        );
        let events = [
            sending(1, 1),
            asks(3, "r1", "ls"),
            cancelled,
            line(3, json!({ "type": "stopped", "stop": "s1" })),
            sending(5, 2),
            // The next turn's question is asked, whatever was stopped before.
            asks(6, "r2", "rm notes"),
        ];
        assert_eq!(marks(&said, &events), [0, 0, 0, 0, 0, 12]);
    }
}
