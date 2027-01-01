//! What connections give: setting one up, allowing its command, asking all of them at once, and
//! keeping their answers while somebody looks. See
//! `docs/decisions/0070-providers-and-connections.md`.
//!
//! Nothing of an answer is ever on the disk. What a person allowed is in the data folder, in
//! `approvals/connections/<name>.json`.
//!
//! A connection has a shared file in the Flab repository, one of the person in the data folder, or
//! both, laid over each other. See `docs/decisions/0101-shared-and-yours.md` and `yours.rs`.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flab_factory::Write;
use flab_factory::{
    By, Change, Command, Connector, FoundConnection, FoundConnector, MOST_ROWS, Merged, Problem,
    Query, SecretForm, TOOL_FILE, check_connection_name, code_files, connections, connectors_with,
    files_of, is_compiled,
};
use flab_runner::asker::{Asker, Who};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, watch};
use tokio::task::AbortHandle;

use super::commands::{Approval, Current, Question, Ran, current_that_says};
use super::connectors::{Talk, Talked, What};
use super::{Tools, hex, lock};
use crate::elsewhere;
use crate::model::Ref;
use crate::query::{
    AboutTickets, Answer, Moment, Row, answer, by_ticket, comparable, ticket_facts,
};
use crate::tickets::{Of, Printed, Trouble, Wrong, clean};
use crate::{Error, Extension, Result, may_change};

mod ids;
mod ready;
mod repositories;
mod yours;

use ids::Ids;
pub use ids::IdsAsk;
pub(crate) use ids::forget_ids_of;
pub use ready::{ReadyConnection, ReadyConnector, ReadyProgram};
pub use repositories::Repository;
pub use yours::{Mine, NewConnection, Saved, SetUp, Share, Wanted, WouldAllow};

/// What there is in the files.
pub(super) struct Everything {
    flab: Option<PathBuf>,
    connectors: BTreeMap<String, FoundConnector>,
    pub(super) all: BTreeMap<String, FoundConnection>,
}

const KIND: &str = "flab/connection";
pub(super) const TICKET: &str = "flab/ticket";
pub(super) const AGENT: &str = "flab/agent";
pub(super) const AUTOMATION: &str = "flab/automation";
/// Routines and schedules change seldom, and each look at them costs a request for each one.
const OF_AUTOMATIONS: Duration = Duration::from_secs(5 * 60);
/// How often agents are asked for while somebody looks: more often while one works or asks.
const BUSY: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(30);
/// The folder in the Flab repository, and the one with what was allowed.
const FOLDER: &str = "connections";
/// So many connections are asked. The first ones by name.
const MOST: usize = 20;
/// So many commands run at once.
const AT_ONCE: usize = 4;
/// How long an answer stays after somebody looked the last time.
const KEPT: Duration = Duration::from_secs(2 * 60);
/// How far back the connector `forkline` reads what has ended. See `LATELY` in it.
const FORKLINE_DAYS: u8 = 2;
/// The longest that an answer can be asked to be good enough for.
const LONGEST_WITHIN: Duration = Duration::from_secs(60 * 60);
const MINUTE: Duration = Duration::from_secs(60);
/// How long to leave a connection alone after it failed.
const AFTER_FAILURE: Duration = Duration::from_secs(5 * 60);
/// How long a page waits for news while a command runs.
const NEWS: Duration = Duration::from_secs(10);
/// How often the first tickets of a slow provider are shown before the last.
const PART: Duration = Duration::from_millis(300);
/// What people see instead of a folder.
const INSIDE: &str = "inside Flab";

pub(super) struct Shared {
    pub(super) state: Mutex<State>,
    /// Hears when something about a connection could be different.
    news: watch::Sender<()>,
    room: Semaphore,
    /// How far a test has put the clock forward.
    ahead: Mutex<Duration>,
    /// Until when the server of a connection wants to be left alone, whatever asked it last.
    quiet: Mutex<BTreeMap<String, Quiet>>,
    /// When each connection was looked at in the last minute, whatever asked for it.
    looks: Mutex<BTreeMap<String, VecDeque<Instant>>>,
    /// One at a time writes which repositories connections have shown.
    remembering: Mutex<()>,
}

/// So many looks at one connection in a minute, for its lists and its conversations together. Far
/// more than Flab's page needs, and a bound for whatever else asks.
const LOOKS_A_MINUTE: usize = 60;

/// A server wants to be left alone.
struct Quiet {
    /// The connection that it was said to. See `Talk::as_now`.
    of: String,
    until: Instant,
    /// The same, for a person.
    at: Timestamp,
}

impl Shared {
    /// The clock of what is due and of what is forgotten.
    pub(super) fn now(&self) -> Instant {
        Instant::now() + *lock(&self.ahead)
    }

    /// A server said that it was asked too often. It holds for looks and presses alike.
    pub(super) fn leave_alone(&self, name: &str, of: &str, wait: Option<Duration>) {
        let Some(wait) = wait else {
            return;
        };
        let until = self.now() + wait;
        let at = Timestamp::now() + jiff::SignedDuration::try_from(wait).unwrap_or_default();
        let mut quiet = lock(&self.quiet);
        let is_longer = quiet
            .get(name)
            .is_none_or(|held| held.of != of || held.until < until);
        if is_longer {
            let of = of.to_owned();
            quiet.insert(name.to_owned(), Quiet { of, until, at });
        }
    }

    /// Takes one look out of the connection's budget, if there is one left.
    pub(super) fn may_look(&self, name: &str) -> bool {
        let now = self.now();
        let mut looks = lock(&self.looks);
        let looks = looks.entry(name.to_owned()).or_default();
        while looks
            .front()
            .is_some_and(|it| now.duration_since(*it) >= Duration::from_secs(60))
        {
            looks.pop_front();
        }
        let may = looks.len() < LOOKS_A_MINUTE;
        if may {
            looks.push_back(now);
        }
        may
    }

    /// How long this connection still has to be left alone, and until when.
    pub(super) fn quiet_for(&self, name: &str, of: &str) -> Option<(Duration, Timestamp)> {
        let quiet = lock(&self.quiet);
        let held = quiet.get(name).filter(|held| held.of == of)?;
        let left = held.until.saturating_duration_since(self.now());
        (!left.is_zero()).then_some((left, held.at))
    }
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            state: Mutex::default(),
            news: watch::Sender::new(()),
            room: Semaphore::new(AT_ONCE),
            ahead: Mutex::default(),
            quiet: Mutex::default(),
            looks: Mutex::default(),
            remembering: Mutex::default(),
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) held: BTreeMap<String, Held>,
    /// The same for what starts by itself there, which is asked on its own and less often.
    pub(super) automations: BTreeMap<String, Held>,
    /// Until when what is held is kept.
    until: Option<Instant>,
    is_cleaning: bool,
    /// What a record names and no list of its connection had, by the connection's command and the
    /// id. It is read once. Nothing is one that the service doesn't have.
    answers: BTreeMap<(String, String), Option<elsewhere::Agent>>,
    /// Those that the next look of a connection reads, by its name, each with the conversations
    /// that name it.
    wanted: BTreeMap<String, BTreeMap<String, BTreeSet<String>>>,
}

/// So many are read one by one in one look, and so many answers are remembered.
const FOUND_AT_ONCE: usize = 3;
const MOST_ANSWERS: usize = 500;

impl State {
    /// What is held of this kind, by connection.
    fn of_kind(&mut self, kind: &str) -> &mut BTreeMap<String, Held> {
        if kind == AUTOMATION {
            &mut self.automations
        } else {
            &mut self.held
        }
    }

    /// Takes what a look was asked for by id out of what it found, and remembers the answer.
    fn answered(&mut self, name: &str, content: &str, find: &[String], printed: &mut Printed) {
        if self.answers.len() + find.len() > MOST_ANSWERS {
            self.answers.clear();
        }
        for id in find {
            let at = printed
                .agents
                .iter()
                .position(|one| one.id == *id && one.data.get("asked") == Some(&Value::Bool(true)));
            let found = at.map(|at| printed.agents.remove(at));
            if found.is_none() && printed.agents.iter().any(|one| one.is_named(id)) {
                continue;
            }
            let found = found.map(|mut one| {
                one.data.remove("asked");
                one
            });
            self.answers.insert((content.to_owned(), id.clone()), found);
        }
        if let Some(wanted) = self.wanted.get_mut(name) {
            wanted.retain(|id, _| !find.contains(id));
        }
    }
}

/// What this process has of a connection.
pub(super) struct Held {
    /// The command that gave it. After another one is allowed, this is of no use.
    content: String,
    /// It is asked through the connector `forkline`.
    is_forkline: bool,
    /// The last whole answer, or as much as there is of the first one.
    pub(super) printed: Arc<Printed>,
    /// When the last whole answer came.
    at: Option<Timestamp>,
    /// Why there is nothing newer.
    trouble: Option<Trouble>,
    asking: Option<Asking>,
    due: Instant,
    /// A server said that it was asked too often, so not before this, whoever wants it.
    not_before: Instant,
    /// Something was changed while it was asked, so its answer can be from before.
    is_old: bool,
    /// What the connector asked to have back when it's asked again. Never on the disk.
    kept: Option<String>,
    /// When it was last asked.
    asked: Option<Instant>,
}

/// A command that runs. Dropping this ends it, through the handle that starting it gave.
struct Asking(AbortHandle);

impl Drop for Asking {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// A connection as it is in the files now.
struct Known {
    name: String,
    title: String,
    /// What its connector gives. Nothing if that can't be told, which counts as tickets.
    kind: Option<&'static str>,
    /// Its connector also says what starts by itself there.
    automates: bool,
    changes: Vec<Change>,
    /// What the harness calls the service's MCP server: the setting `mcp_server`, or else the
    /// name of the connector.
    mcp_server: String,
    /// It gives pull requests, and only open ones.
    only_open: bool,
    /// The programs that its connector starts, with how to get each.
    runs: Vec<(String, String)>,
    state: Can,
}

enum Can {
    /// Not even asked for permission.
    Broken(Vec<Problem>),
    /// The person has to say something first.
    Needs(Vec<String>),
    /// The shared file that theirs was laid over isn't there.
    Gone,
    /// A person has to allow it first.
    Asks,
    Run(Box<Asked>),
}

/// How a connection is asked, and what a person has to allow of it.
pub(super) struct Asked {
    current: Current,
    /// Another text if it can get at more, or at something else. See [`reach`].
    reach: String,
    pub how: How,
    /// What a person can change through it, with the server that this goes to.
    pub writes: BTreeMap<Change, Write>,
    pub server: String,
    /// The name of its connector.
    uses: String,
    /// What it gives. What a person allowed is kept under this name.
    kind: &'static str,
    /// How long an answer is good for at least.
    pause: Duration,
    /// Nothing for a connector that can't do more than read the servers it names.
    needs_yes: bool,
    /// Another text for everything that would give other answers.
    pub(super) key: String,
    /// Where its connector talks to.
    servers: Vec<String>,
    /// It gets a token.
    has_token: bool,
    /// It is a program, or starts some.
    program: bool,
    /// Which conversations' ids of tasks it may get.
    ids: Ids,
}

pub(super) enum How {
    /// A command that prints.
    Command(Vec<String>),
    /// What asks Flab.
    Talk(Box<Talk>),
}

/// What there is of every connection.
#[derive(Clone, Debug, Serialize)]
pub struct Look {
    /// Another text whenever anything of this is different.
    pub stamp: String,
    pub connections: Vec<About>,
    /// The shared ones that the person turned off for themselves.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<Named>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Now {
    /// It has mistakes, or there are too many.
    Broken,
    /// A person has to allow its command.
    Asks,
    /// Nobody knows anything yet.
    Asking,
    Ready,
    /// The last time it didn't work. There can be tickets from before.
    Failed,
}

/// One connection, for the person.
#[derive(Clone, Debug, Serialize)]
pub struct About {
    pub name: String,
    pub title: String,
    pub state: Now,
    /// What a person can do with what it gives: `answer`, `reply`, `wake` and `cancel`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    /// Its command runs now.
    pub asking: bool,
    /// How many tickets Flab has of it.
    pub count: usize,
    /// How many there are besides.
    pub more: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Timestamp>,
    /// Its server asked to be left alone until then, so what Flab has is as of `at`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_until: Option<Timestamp>,
    pub left_out: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wrong: Vec<Wrong>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// It gives pull requests, and only open ones, so merged and closed ones are never seen.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_open: bool,
    /// How many days back what has ended is read, if the connector reads only so far.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_days: Option<u8>,
    /// Something of the person's own is missing, or could help: the page offers to set it up.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub set_up: bool,
    /// A program of its connector is missing or not signed in, in the connector's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// The conversation that was looked at names tasks that only go to it after a yes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ids: Option<IdsAsk>,
}

impl About {
    /// What a tool learns about it.
    fn for_tools(&self) -> Value {
        let mut about = json!({
            "name": self.name,
            "title": self.title,
            "state": self.state,
            "count": self.count,
            "more": self.more,
        });
        // Since when it says nothing newer, and what it never gives.
        if let Some(at) = self.at {
            about["at"] = json!(at);
        }
        if let Some(until) = self.wait_until {
            about["wait_until"] = json!(until);
        }
        if self.only_open {
            about["only_open"] = json!(true);
        }
        // No word of an error: only what the connector says about its program.
        if let Some(why) = &self.why {
            about["why"] = json!(why);
        }
        about
    }
}

/// The agents that connections give, and how each connection is.
#[derive(Clone, Debug, Serialize)]
pub struct Agents {
    /// Another text whenever anything of this is different.
    pub stamp: String,
    pub agents: Vec<Value>,
    pub connections: Vec<About>,
}

/// A connection that gives agents, by its names.
#[derive(Clone, Debug, Serialize)]
pub struct Named {
    pub name: String,
    pub title: String,
}

/// Which of the connections that give agents somebody looks at.
enum Which<'a> {
    All,
    One(&'a str),
    /// Those whose MCP server has one of these names.
    Servers(&'a BTreeSet<&'a str>),
}

impl Tools {
    /// What there is of every connection now. This is also what makes Flab ask them, so it happens
    /// only while somebody looks. `again` asks also those that were asked a while ago.
    ///
    /// With `seen`, the stamp of an earlier answer, it waits a little for something else while a
    /// command runs.
    pub async fn look_at_connections(
        &self,
        seen: Option<&str>,
        again: bool,
        by: &Asker,
    ) -> Result<Look> {
        no_tool(by)?;
        let mut news = self.shared.connections.news.subscribe();
        let end = tokio::time::Instant::now() + NEWS;
        let mut look = self.look_now(again).await?;
        while seen == Some(look.stamp.as_str()) && look.connections.iter().any(|one| one.asking) {
            if tokio::time::timeout_at(end, news.changed()).await.is_err() {
                break;
            }
            look = self.look_now(false).await?;
        }
        Ok(look)
    }

    /// For tests: lets this much time pass for what is due and what is forgotten.
    #[doc(hidden)]
    pub fn later(&self, by: Duration) {
        *lock(&self.shared.connections.ahead) += by;
    }

    /// The same for agents: this is what makes Flab ask the connections that give them.
    ///
    /// With `within`, an answer that isn't older than that is good enough, and an older one is
    /// waited for.
    pub async fn look_at_agents(
        &self,
        seen: Option<&str>,
        again: bool,
        within: Option<Duration>,
        by: &Asker,
    ) -> Result<Agents> {
        no_tool(by)?;
        let within = within.map(|within| within.min(LONGEST_WITHIN));
        let mut news = self.shared.connections.news.subscribe();
        let end = tokio::time::Instant::now() + NEWS;
        let mut look = self.agents_now(again, within).await?;
        loop {
            let is_asked = look.connections.iter().any(|one| one.asking);
            // Whoever says how old it may be waits for what is asked now, which is asked because
            // it was older.
            if !is_asked || !(within.is_some() || seen == Some(look.stamp.as_str())) {
                break;
            }
            if tokio::time::timeout_at(end, news.changed()).await.is_err() {
                break;
            }
            look = self.agents_now(false, within).await?;
        }
        Ok(look)
    }

    async fn agents_now(&self, again: bool, within: Option<Duration>) -> Result<Agents> {
        let (connections, _) = self.asked_now(AGENT, &Which::All, again, within).await?;
        let agents = self.rows_of(&connections, |name, title, printed, at| {
            elsewhere::mapped(name, title, &printed.agents, at)
        });
        let stamp = stamp_of(&(&agents, &connections))?;
        Ok(Agents {
            stamp,
            agents,
            connections,
        })
    }

    /// Those that give agents. This asks nobody.
    pub async fn agent_connections(&self, by: &Asker) -> Result<Vec<Named>> {
        no_tool(by)?;
        let (known, _) = self
            .blocking("", |tools, _| tools.known_connections())
            .await?;
        let agents = known.into_iter().filter(|one| one.kind == Some(AGENT));
        let named = agents.map(|one| Named {
            name: one.name,
            title: one.title,
        });
        Ok(named.collect())
    }

    /// Whether a look at this connection has listed this id, or somebody has opened it. It asks
    /// nothing.
    pub async fn is_listed(&self, name: &str, id: &str, by: &Asker) -> Result<bool> {
        no_tool(by)?;
        let way = (name.to_owned(), id.to_owned());
        if self.has_opened(&way) {
            return Ok(true);
        }
        let state = lock(&self.shared.connections.state);
        let Some(held) = state.held.get(name) else {
            return Ok(false);
        };
        let listed = held.printed.agents.iter().any(|one| one.is_named(id));
        let asked = (held.content.clone(), id.to_owned());
        Ok(listed || matches!(state.answers.get(&asked), Some(Some(_))))
    }

    /// The agents of one connection.
    pub async fn look_at_agents_of(&self, connection: &str, by: &Asker) -> Result<Agents> {
        no_tool(by)?;
        let of = Which::One(connection);
        let connections = self.asked_until_heard(&of).await?;
        if connections.is_empty() {
            let message = format!("there is no connection {connection:?} that gives agents");
            return Err(Error::NotFound(message));
        }
        let agents = self.rows_of(&connections, |name, title, printed, at| {
            elsewhere::mapped(name, title, &printed.agents, at)
        });
        Ok(Agents {
            stamp: stamp_of(&(&agents, &connections))?,
            agents,
            connections,
        })
    }

    /// What connections have for the map of a conversation. Nothing is asked, and nothing is
    /// there, unless its record has a start call of one of their MCP servers.
    pub async fn look_elsewhere(&self, conversation: &str, by: &Asker) -> Result<Agents> {
        no_tool(by)?;
        let id = conversation.to_owned();
        let found = self
            .blocking("", move |tools, _| tools.core().conversation(&id))
            .await?;
        let more = found.more.filter(|more| !more.started_elsewhere.is_empty());
        let Some(more) = more else {
            return Ok(Agents {
                stamp: String::new(),
                agents: Vec::new(),
                connections: Vec::new(),
            });
        };
        let servers: BTreeSet<_> = more
            .started_elsewhere
            .iter()
            .map(|one| one.server.as_str())
            .collect();
        let mut connections = self.asked_until_heard(&Which::Servers(&servers)).await?;
        let talked = elsewhere::Talked {
            id: conversation,
            agents: more.agents.iter().map(|one| one.id.as_str()).collect(),
            sessions: &more.sessions,
            started: &more.started_elsewhere,
        };
        let (known, _) = self
            .blocking("", |tools, _| tools.known_connections())
            .await?;
        let mut agents = Vec::new();
        {
            let mut state = lock(&self.shared.connections.state);
            let state = &mut *state;
            for about in &mut connections {
                let one = known.iter().find(|one| one.name == about.name);
                let server = one.map_or("", |one| one.mcp_server.as_str());
                let asked = one.and_then(|one| match &one.state {
                    Can::Run(asked) => Some(asked),
                    _ => None,
                });
                let mut unsent = BTreeSet::new();
                let Some(held) = state.held.get(&about.name) else {
                    continue;
                };
                let mut listed = held.printed.agents.clone();
                let named = talked.started.iter().filter(|one| one.server == server);
                for id in named.filter_map(|one| one.task.as_ref()) {
                    if held.at.is_none() || listed.iter().any(|one| one.is_named(id)) {
                        continue;
                    }
                    match state.answers.get(&(held.content.clone(), id.clone())) {
                        Some(found) => listed.extend(found.clone()),
                        None => {
                            let wanted = state.wanted.entry(about.name.clone()).or_default();
                            wanted
                                .entry(id.clone())
                                .or_default()
                                .insert(conversation.to_owned());
                            // A command that only prints is never given one.
                            let is_told = asked.filter(|one| matches!(one.how, How::Talk(_)));
                            if is_told.is_some_and(|one| !one.ids.may(conversation)) {
                                unsent.insert(id.clone());
                            }
                        }
                    }
                }
                about.ids = asked.filter(|_| !unsent.is_empty()).map(|one| IdsAsk {
                    content: one.key.clone(),
                    count: unsent.len(),
                    servers: one.servers.clone(),
                    program: one.program,
                });
                let rows =
                    elsewhere::placed(&talked, &about.name, &about.title, server, &listed, held.at);
                agents.extend(rows);
            }
        }
        Ok(Agents {
            stamp: stamp_of(&(&agents, &connections))?,
            agents,
            connections,
        })
    }

    /// What Flab holds of each of these, asked where it's time. The first time, it waits a little
    /// for the answer, so that nobody is shown an empty map that fills a moment later.
    async fn asked_until_heard(&self, of: &Which<'_>) -> Result<Vec<About>> {
        self.heard(AGENT, of, false).await
    }

    /// The same for every connection that gives this kind.
    pub(super) async fn asked_until_heard_of(&self, kind: &str, again: bool) -> Result<Vec<About>> {
        self.heard(kind, &Which::All, again).await
    }

    async fn heard(&self, kind: &str, of: &Which<'_>, mut again: bool) -> Result<Vec<About>> {
        let mut news = self.shared.connections.news.subscribe();
        let end = tokio::time::Instant::now() + NEWS;
        loop {
            let (connections, _) = self.asked_now(kind, of, again, None).await?;
            // Once is enough, or it would be asked until the wait ends.
            again = false;
            let is_first = |one: &About| one.asking && one.at.is_none();
            if !connections.iter().any(is_first)
                || tokio::time::timeout_at(end, news.changed()).await.is_err()
            {
                return Ok(connections);
            }
        }
    }

    fn rows_of(
        &self,
        connections: &[About],
        rows: impl Fn(&str, &str, &Printed, Option<Timestamp>) -> Vec<Value>,
    ) -> Vec<Value> {
        let state = lock(&self.shared.connections.state);
        let all = connections.iter().filter_map(|about| {
            let held = state.held.get(&about.name)?;
            Some(rows(&about.name, &about.title, &held.printed, held.at))
        });
        all.flatten().collect()
    }

    async fn look_now(&self, again: bool) -> Result<Look> {
        let (connections, off) = self.asked_now(TICKET, &Which::All, again, None).await?;
        // What Forkline named changes what a ticket says, so it is news of the tickets too.
        let reported: BTreeSet<String> = self.reported_by_forkline().into_iter().collect();
        Ok(Look {
            stamp: stamp_of(&(&connections, &off, &reported))?,
            connections,
            off,
        })
    }

    /// Asks the connections of one kind where it's time, and says how each of them is.
    async fn asked_now(
        &self,
        wanted: &str,
        wanted_of: &Which<'_>,
        again: bool,
        within: Option<Duration>,
    ) -> Result<(Vec<About>, Vec<Named>)> {
        let (known, off) = self
            .blocking("", |tools, _| tools.known_connections())
            .await?;
        let mut state = lock(&self.shared.connections.state);
        let now = self.shared.connections.now();
        // Also if the cleaner hasn't come round yet.
        state.forget(now);
        // What a slow looker asked for is still there when it comes again.
        let kept = within.map_or(KEPT, |within| KEPT.max(within + MINUTE));
        state.until = Some(
            state
                .until
                .map_or(now + kept, |until| until.max(now + kept)),
        );
        if !state.is_cleaning {
            state.is_cleaning = true;
            tokio::spawn(self.clone().forget_later());
        }
        // Also what a command still runs for, if it isn't allowed any more.
        let is_current = |name: &String, held: &mut Held| {
            known.iter().any(|one| {
                let current = matches!(&one.state, Can::Run(asked) if asked.key == held.content);
                one.name == *name && current
            })
        };
        state.held.retain(is_current);
        state.automations.retain(is_current);
        let mut connections = Vec::new();
        for Known {
            name,
            title,
            kind,
            automates,
            changes,
            mcp_server,
            only_open,
            runs,
            state: can,
        } in known
        {
            let is_wanted = match wanted_of {
                Which::All => true,
                Which::One(one) => name == *one,
                Which::Servers(all) => all.contains(mcp_server.as_str()),
            };
            let is_of_kind = if wanted == AUTOMATION {
                automates
            } else {
                kind.unwrap_or(TICKET) == wanted
            };
            if !is_of_kind || !is_wanted {
                continue;
            }
            let mut about = About {
                name: name.clone(),
                title: title.clone(),
                state: Now::Asks,
                changes,
                asking: false,
                count: 0,
                more: 0,
                at: None,
                wait_until: None,
                left_out: 0,
                wrong: Vec::new(),
                notes: Vec::new(),
                only_open,
                back_days: None,
                set_up: false,
                why: None,
                trouble: None,
                ids: None,
            };
            match can {
                Can::Asks => {}
                Can::Needs(what) => {
                    about.state = Now::Broken;
                    about.set_up = true;
                    about.trouble = Some(Trouble {
                        problem: clean(&format!("It needs your own: {}.", what.join(", ")), false),
                        todo: String::new(),
                    });
                }
                Can::Gone => {
                    about.state = Now::Broken;
                    about.trouble = Some(Trouble {
                        problem: "The shared file of this connection is gone.".to_owned(),
                        todo: "Keep it as yours, or remove it.".to_owned(),
                    });
                }
                Can::Broken(problems) => {
                    let first = problems.into_iter().next();
                    about.state = Now::Broken;
                    about.trouble = first.map(|first| Trouble {
                        problem: clean(&first.message, false),
                        todo: clean(&first.fix, false),
                    });
                }
                Can::Run(mut asked) => {
                    let of_automations = wanted == AUTOMATION;
                    if of_automations {
                        // The same yes, and the same code, asked for another kind.
                        asked.kind = AUTOMATION;
                        asked.pause = asked.pause.max(OF_AUTOMATIONS);
                        if let How::Talk(talk) = &mut asked.how {
                            talk.gives = AUTOMATION;
                        }
                    }
                    let wanted = state.wanted.get(&name).into_iter().flatten();
                    let may = wanted.filter(|(_, by)| by.iter().any(|one| asked.ids.may(one)));
                    let find: Vec<String> = may
                        .take(if of_automations { 0 } else { FOUND_AT_ONCE })
                        .map(|(id, _)| id.clone())
                        .collect();
                    let held = state.of_kind(asked.kind).entry(name.clone());
                    let held = held.or_insert_with(|| Held {
                        content: asked.key.clone(),
                        is_forkline: asked.uses == "forkline" && !of_automations,
                        printed: Arc::new(Printed::of(of(asked.kind))),
                        at: None,
                        trouble: None,
                        asking: None,
                        due: now,
                        not_before: now,
                        is_old: false,
                        kept: None,
                        asked: None,
                    });
                    let is_fresh = within
                        .is_some_and(|within| held.asked.is_some_and(|asked| asked + within > now));
                    let is_due = held.due <= now && !is_fresh || again && held.not_before <= now;
                    let quiet = match &asked.how {
                        How::Talk(talk) => {
                            let now = talk.as_now(&asked.key);
                            self.shared.connections.quiet_for(&name, &now)
                        }
                        How::Command(_) => None,
                    };
                    about.wait_until = quiet.map(|(_, until)| until);
                    let may = quiet.is_none();
                    let is_talk = matches!(asked.how, How::Talk(_));
                    let may = may
                        && held.asking.is_none()
                        && is_due
                        && (!is_talk || self.shared.connections.may_look(&name));
                    if may {
                        let mut asked = *asked;
                        if let How::Talk(talk) = &mut asked.how {
                            talk.kept.clone_from(&held.kept);
                            talk.find = find;
                        }
                        let asks = self.clone().ask_connection(name, title, asked);
                        held.asking = Some(Asking(tokio::spawn(asks).abort_handle()));
                        held.asked = Some(now);
                    }
                    held.tell(&mut about);
                }
            }
            about.why = ready::why_of(&runs, about.trouble.as_ref());
            connections.push(about);
        }
        Ok((connections, off))
    }

    /// Asks one connection, and keeps what it gives.
    async fn ask_connection(self, name: String, title: String, asked: Asked) {
        let Asked {
            current,
            how,
            kind,
            pause,
            key,
            ..
        } = asked;
        // Whoever keeps this for another command has nothing to do with it.
        let change = |change: &dyn Fn(&mut Held)| {
            let mut state = lock(&self.shared.connections.state);
            let held = state.of_kind(kind).get_mut(&name);
            if let Some(held) = held.filter(|held| held.content == key) {
                change(held);
            }
            drop(state);
            self.shared.connections.news.send_replace(());
        };
        let find = match &how {
            How::Talk(talk) => talk.find.clone(),
            How::Command(_) => Vec::new(),
        };
        let _room = self.shared.connections.room.acquire().await;
        let (mut part, mut shown) = (Printed::of(of(kind)), None::<Instant>);
        let (mut wait, mut keep) = (None, None);
        // Until all of it is there, an older answer is the better one.
        let mut show = |part: &Printed| {
            if shown.is_none_or(|shown| shown.elapsed() > PART) {
                shown = Some(Instant::now());
                let part = Arc::new(part.clone());
                change(&|held| {
                    if held.at.is_none() {
                        held.printed = part.clone();
                    }
                });
            }
        };
        let mut ahead = None;
        let (printed, trouble) = match how {
            How::Talk(talk) => {
                let as_now = talk.as_now(&key);
                let heard = |line: &[u8]| {
                    part.line(line);
                    show(&part);
                };
                let Talked {
                    end,
                    wait: waits,
                    keep: kept,
                    clock,
                    ..
                } = self.talk(*talk, heard).await;
                wait = waits;
                ahead = clock;
                self.shared.connections.leave_alone(&name, &as_now, wait);
                let trouble = part.trouble.clone().or(end.err());
                keep = kept;
                (part, trouble)
            }
            How::Command(words) => {
                let ran = match self.ready(&title, current, words).await {
                    Ok(ready) => {
                        let mut read = 0;
                        let heard = |output: &[u8]| {
                            let Some(end) = output[read..].iter().rposition(|byte| *byte == b'\n')
                            else {
                                return;
                            };
                            for line in output[read..read + end].split(|byte| *byte == b'\n') {
                                part.line(line);
                            }
                            read += end + 1;
                            show(&part);
                        };
                        ready.run_and_hear(heard).await
                    }
                    Err(error) => Ran::Failed {
                        reason: format!("Flab couldn’t start “{title}”: {error}."),
                        code: None,
                        output: String::new(),
                        errors: String::new(),
                    },
                };
                let (output, reason) = match ran {
                    Ran::Done { output, .. } => (output, None),
                    Ran::Failed { output, reason, .. } | Ran::Stopped { output, reason, .. } => {
                        (output, Some(reason))
                    }
                    // It was allowed.
                    Ran::Asks { .. } => return,
                };
                let empty = Printed::of(of(kind));
                let printed =
                    tokio::task::spawn_blocking(move || empty.all(output.as_bytes())).await;
                let printed = printed.unwrap_or_default();
                let trouble = printed.trouble.clone().or_else(|| {
                    reason.map(|reason| Trouble {
                        problem: clean(&reason, false),
                        todo: String::new(),
                    })
                });
                (printed, trouble)
            }
        };
        let mut printed = printed;
        if let Some(ahead) = ahead {
            for agent in &mut printed.agents {
                agent.set_back(ahead);
            }
        }
        if trouble.is_none() && !find.is_empty() {
            let mut state = lock(&self.shared.connections.state);
            state.answered(&name, &key, &find, &mut printed);
        }
        let printed = Arc::new(printed);
        // Before anybody hears of the answer, so that the list has its repositories then.
        let (tools, of, shown) = (self.clone(), name.clone(), printed.clone());
        // Without the file, only the list at the top is short of some.
        let _ = tokio::task::spawn_blocking(move || tools.remember_repositories(&of, &shown)).await;
        let now = self.shared.connections.now();
        change(&|held| {
            // After a failure, what was kept before is still right.
            if trouble.is_none() {
                held.kept.clone_from(&keep);
            }
            held.finish(&printed, trouble.as_ref(), pause, wait, now);
        });
    }

    /// Answers a query about tickets with what the connections gave. It has the connections too, as
    /// far as a tool may know them.
    pub async fn query_tickets(&self, query: Query, moment: Moment) -> Result<Value> {
        let look = self.look_now(false).await?;
        let wanted = query.only.get("connection").cloned();
        let is_wanted = |name: &String| wanted.as_ref().is_none_or(|only| only.contains(name));
        let printed: Vec<_> = {
            let state = lock(&self.shared.connections.state);
            let held = state.held.iter().filter(|(name, _)| is_wanted(name));
            held.map(|(name, held)| (name.clone(), held.printed.clone()))
                .collect()
        };
        let reported = self.reported_by_forkline();
        let answer = self
            .blocking("", move |tools, _| {
                let mut about = tools.shared.core.about_tickets()?;
                about.reported = reported;
                answer(&query, rows(&printed, &about), &moment)
            })
            .await?;
        let Answer {
            rows,
            more,
            missing,
        } = answer;
        let connections = look.connections.iter().map(About::for_tools);
        Ok(json!({
            "rows": rows,
            "more": more,
            "missing": missing,
            "connections": connections.collect::<Vec<_>>(),
        }))
    }

    /// One ticket with its text, from what Flab has now.
    pub async fn ticket(&self, connection: &str, id: &str) -> Result<Value> {
        self.look_now(false).await?;
        let reported = self.reported_by_forkline();
        let mut about = self
            .blocking("", |tools, _| tools.shared.core.about_tickets())
            .await?;
        about.reported = reported;
        let state = lock(&self.shared.connections.state);
        let held = state.held.get(connection);
        let ticket = held.and_then(|held| held.printed.tickets.iter().find(|one| one.id == id));
        let ticket = ticket.ok_or_else(|| {
            let message = format!("there is no ticket {id:?} in what “{connection}” gives now");
            Error::NotFound(message)
        })?;
        let mut data = ticket.data.clone();
        ticket_facts(&mut data, &by_ticket(&about));
        data.insert("ref".to_owned(), json!(reference(connection, id)));
        data.insert("connection".to_owned(), json!(connection));
        if let Some(text) = &ticket.text {
            data.insert("text".to_owned(), json!(text));
            data.insert("text_is_cut".to_owned(), json!(ticket.is_cut));
        }
        Ok(Value::Object(data))
    }

    /// The addresses of the pull requests that Forkline named, as far as Flab has its agents now.
    /// This asks nobody.
    fn reported_by_forkline(&self) -> HashSet<String> {
        let state = lock(&self.shared.connections.state);
        let forkline = state.held.values().filter(|held| held.is_forkline);
        let agents = forkline.flat_map(|held| &held.printed.agents);
        let reports = agents.filter_map(|agent| agent.data.get("reports")?.as_array());
        let pulls = reports
            .flatten()
            .filter(|one| one["what"] == "pull_request");
        let urls = pulls.filter_map(|one| one["url"].as_str());
        urls.map(comparable).collect()
    }

    /// Lets go of what nobody looks at any more.
    async fn forget_later(self) {
        loop {
            let until = lock(&self.shared.connections.state).until;
            let now = self.shared.connections.now();
            let left = until.unwrap_or(now).saturating_duration_since(now);
            tokio::time::sleep(left).await;
            let now = self.shared.connections.now();
            let mut state = lock(&self.shared.connections.state);
            let gone = state.forget(now);
            if gone {
                state.is_cleaning = false;
            }
            drop(state);
            if gone {
                return;
            }
        }
    }

    pub(super) fn flab_repository(&self) -> Result<Option<PathBuf>> {
        Ok(self.shared.core.settings()?.flab_folder())
    }

    /// Both files of each connection as they are now, with the connectors.
    pub(super) fn found(&self) -> Result<Everything> {
        let flab = self.flab_repository()?;
        let mut connectors = connectors_with(flab.as_deref(), &self.added_connectors());
        let data = self.shared.core.data();
        // Read with the connectors that are off as well, to know which connections use them.
        let mut all = connections(flab.as_deref(), Some(data), &connectors);
        // Flab's own of the same name doesn't take its place: that would be another one.
        let off = self.off();
        for (name, one) in &mut connectors {
            let (message, fix) = if one.folder.is_none() {
                continue;
            } else if self.is_safe() {
                (
                    "Flab runs with --safe, so it doesn't use this connector.",
                    "Start Flab again without --safe.",
                )
            } else if one.added.is_none() && off.has(Extension::Connector, name) {
                (
                    "It's turned off on this computer.",
                    "Turn it on at Flab's recovery screen.",
                )
            } else {
                continue;
            };
            let problem = Problem {
                file: Path::new("connectors").join(name),
                line: None,
                message: message.to_owned(),
                fix: fix.to_owned(),
            };
            for found in all.values_mut() {
                let uses_it = |merged: &Merged| !merged.off && merged.connection.uses == *name;
                if found.merged.as_ref().is_ok_and(uses_it) {
                    found.merged = Err(vec![problem.clone()]);
                }
            }
            one.connector = Err(vec![problem]);
        }
        Ok(Everything {
            flab,
            connectors,
            all,
        })
    }

    /// Reads the files as they are now. Those that the person turned off are only named.
    fn known_connections(&self) -> Result<(Vec<Known>, Vec<Named>)> {
        let Everything {
            flab,
            connectors,
            all,
        } = self.found()?;
        let is_off = |found: &FoundConnection| found.merged.as_ref().is_ok_and(|one| one.off);
        let (off, all): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, found)| is_off(found));
        let off = off.into_iter().filter_map(|(name, found)| {
            let title = found.merged.ok()?.connection.title;
            Some(Named { name, title })
        });
        let off = off.collect();
        let count = all.len();
        let known = all.into_iter().enumerate().map(|(place, (name, found))| {
            let merged = found.merged.as_ref().ok();
            let read = merged.map(|merged| &merged.connection);
            let shared = found.shared.as_ref().and_then(|one| one.title.as_ref());
            let title = read.map(|one| &one.title).or(shared);
            let title = title.unwrap_or(&name).clone();
            let provider = read.and_then(|one| connectors.get(&one.uses));
            let provider = provider.and_then(|found| found.connector.as_ref().ok());
            let kind = provider.and_then(kind_of);
            let changes = provider.map(|one| one.writes.keys().copied().collect());
            let automates = provider.is_some_and(|one| one.provides.contains_key(AUTOMATION));
            let mcp_server = read.map(|one| {
                let named = one.settings.get("mcp_server").filter(|it| !it.is_empty());
                named.unwrap_or(&one.uses).clone()
            });
            let only_open = read.is_some_and(|one| gives_only_open_pulls(&one.uses, &one.settings));
            let runs = provider.map_or_else(Vec::new, |one| one.runs.clone());
            let state = match found.merged {
                Err(problems) => Can::Broken(problems),
                Ok(_) if place >= MOST => Can::Broken(vec![Problem {
                    file: self.file_of(flab.as_deref(), &name),
                    line: None,
                    message: format!("Flab asks {MOST} connections, and there are {count}."),
                    fix: "Remove one that you don't need.".to_owned(),
                }]),
                Ok(merged) if merged.gone => Can::Gone,
                Ok(merged) if !merged.connection.lacks.is_empty() => {
                    Can::Needs(titles_of(provider, &merged.connection.lacks))
                }
                Ok(merged) if !merged.made_plain.is_empty() => {
                    Can::Broken(vec![made_plain(self.your_file(&name), &merged)])
                }
                Ok(merged) => match self.current_connection(&name, &merged, &connectors) {
                    Err(problem) => Can::Broken(vec![*problem]),
                    Ok(asked) if !self.may(&name, &asked) => Can::Asks,
                    Ok(mut asked) => {
                        asked.ids = self.ids_of(&name, &asked);
                        Can::Run(Box::new(asked))
                    }
                },
            };
            Known {
                name,
                title,
                kind,
                automates,
                changes: changes.unwrap_or_default(),
                mcp_server: mcp_server.unwrap_or_default(),
                only_open,
                runs,
                state,
            }
        });
        Ok((known.collect(), off))
    }

    /// Whether it can be asked: a person said yes, or it needs none.
    pub(super) fn may(&self, name: &str, asked: &Asked) -> bool {
        !asked.needs_yes || self.is_allowed(name, asked)
    }

    fn is_allowed(&self, name: &str, asked: &Asked) -> bool {
        let approval = self.approvals(&approvals_of(name)).remove(asked.kind);
        approval.is_some_and(|approval| asked.is_covered_by(&approval))
    }

    /// How a connection is asked, with its settings, its files and what a person has to allow.
    fn current_connection(
        &self,
        name: &str,
        merged: &Merged,
        connectors: &BTreeMap<String, FoundConnector>,
    ) -> std::result::Result<Asked, Box<Problem>> {
        let connection = &merged.connection;
        let wrong = |message: String, fix: &str| {
            Box::new(Problem {
                file: Path::new(FOLDER).join(format!("{name}.yaml")),
                line: None,
                message,
                fix: fix.to_owned(),
            })
        };
        let uses = &connection.uses;
        let found = connectors.get(uses);
        let connector = found.and_then(|found| found.connector.as_ref().ok());
        let kind = connector.and_then(kind_of);
        let provided = connector.and_then(|connector| connector.provides.get(kind?));
        let (Some(found), Some(connector), Some(kind), Some(provided)) =
            (found, connector, kind, provided)
        else {
            return Err(wrong(
                format!("The connector `{uses}` gives nothing that Flab knows."),
                "Use another one.",
            ));
        };
        // For one of somebody else, where it is from. Its folder is another one with each version, and
        // what counts of its files is in here anyway.
        let folder = match &found.added {
            Some(from) => PathBuf::from(from),
            None => found.folder.clone().unwrap_or_else(|| INSIDE.into()),
        };
        let place = folder.clone();
        let tells_apart = format!("{name} {uses} {kind}");
        let pause = MINUTE * u32::try_from(provided.minutes).unwrap_or(1);
        let failed = |error: Error| wrong(error.to_string(), "Try again.");
        let settings: BTreeMap<_, _> = connection
            .settings
            .iter()
            .filter(|(name, _)| {
                let mut all = connector.settings.iter();
                all.any(|(known, one)| known == *name && one.secret.is_none())
            })
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let secrets: Vec<_> = connector
            .settings
            .iter()
            .filter_map(|(name, one)| {
                let file = connection
                    .settings
                    .get(name)
                    .filter(|file| !file.is_empty())?;
                Some((name.clone(), file.clone(), one.secret.clone()?))
            })
            .collect();
        // As Flab reads them. One that is read as another server than it shows ends here, before
        // anybody is asked for a yes.
        let read = |named: &[String]| {
            let read = servers(named, &settings, &connection.usual);
            read.map_err(|it| wrong(it.problem, &it.todo))
        };
        let named = read(&connector.talks_to)?;
        let mut goes_to = Vec::new();
        for (_, _, how) in &secrets {
            goes_to.push(read(std::slice::from_ref(&how.server))?.join(", "));
        }
        let says = |program: bool| says(kind, connector, &named, &secrets, &goes_to, program);
        let program = !connector.runs.is_empty()
            || matches!(&provided.by, By::Command { contract: true, .. });
        let has_token = !secrets.is_empty();
        let (current, how, needs_yes) = match &provided.by {
            By::Command { command, contract } => {
                let needed = command.values();
                let values = settings
                    .iter()
                    .filter(|(name, _)| needed.contains(&name.as_str()))
                    .map(|(name, value)| (name.clone(), value.clone()));
                let words = command.fill(&values.collect());
                let words = words.map_err(|why| {
                    wrong(
                        format!("The command can't run: {why}."),
                        "Change the setting.",
                    )
                })?;
                let files = files_of(uses, found.folder.as_deref(), command);
                let files = files.map_err(|why| wrong(why, "Repair the connector."))?;
                let (says, also) = if *contract {
                    let mut says = says(true);
                    // A setting that isn't in the command counts too.
                    let (chosen, usual) = said_settings(connector, &settings);
                    says.extend(chosen);
                    (says, usual.into_iter().collect())
                } else {
                    (Vec::new(), Vec::new())
                };
                // The settings are in the words, so that somebody who allows it sees them.
                let shown = Command {
                    words: words.clone(),
                    ..command.clone()
                };
                let current =
                    current_that_says(folder, &tells_apart, shown, files.clone(), says, also);
                let how = if *contract {
                    How::Talk(Box::new(Talk {
                        title: connection.title.clone(),
                        gives: kind,
                        kept: None,
                        run: What::Program(words, command.environment.clone()),
                        files,
                        settings: settings.clone(),
                        usual: connection.usual.clone(),
                        talks_to: connector.talks_to.clone(),
                        secrets: secrets.clone(),
                        changes: connector.changes,
                        change: None,
                        about: None,
                        find: Vec::new(),
                        runs: Vec::new(),
                        seconds: command.seconds,
                        megabytes: command.megabytes,
                    }))
                } else {
                    How::Command(words)
                };
                (current.map_err(failed)?, how, true)
            }
            By::Code {
                main,
                seconds,
                megabytes,
            } => {
                let files = code_files(uses, found.folder.as_deref());
                let files = files.map_err(|why| wrong(why, "Repair the connector."))?;
                let passes_on = passes_on(connector, &settings, &secrets, named.len());
                // With these it can do more than read one server, and the code decides what.
                let changes = connector.changes || !connector.writes.is_empty();
                let whole = !connector.runs.is_empty() || changes || passes_on;
                // Something of the person's goes where somebody else can say, in the shared file
                // or in a connector that isn't Flab's own. See 0101.
                // A yes for the whole connector covers all of that already.
                let others_say = merged.shared || found.folder.is_some();
                let guarded = !whole && merged.own && others_say;
                let needs_yes = whole || guarded || !secrets.is_empty();
                let mut says = says(!connector.runs.is_empty());
                if passes_on {
                    says.push("It can pass on what it reads to all of these.".into());
                }
                if guarded {
                    says.push(
                        "Values of your own go to this connector. What others can change in your \
                         repository decides where they go."
                            .into(),
                    );
                }
                let mut also = Vec::new();
                if whole || guarded {
                    let (chosen, usual) = said_settings(connector, &settings);
                    says.extend(chosen);
                    also.extend(usual);
                    if is_compiled(main) {
                        says.extend(said_compiled(main, &files));
                    }
                }
                let programs = connector.runs.iter().map(|(name, _)| name.clone());
                let shown = Command {
                    words: programs.collect(),
                    files: Vec::new(),
                    environment: Vec::new(),
                    follows: false,
                    seconds: *seconds,
                    megabytes: *megabytes,
                };
                // For a token alone, only where it goes counts. The code never sees it.
                let shown_files = if whole || guarded && found.folder.is_some() {
                    files.clone()
                } else {
                    BTreeMap::new()
                };
                let current =
                    current_that_says(folder, &tells_apart, shown, shown_files, says, also);
                let current = current.map(|mut current| {
                    current.code = true;
                    current
                });
                let how = How::Talk(Box::new(Talk {
                    title: connection.title.clone(),
                    gives: kind,
                    kept: None,
                    run: What::Code(main.clone()),
                    files,
                    settings: settings.clone(),
                    usual: connection.usual.clone(),
                    talks_to: connector.talks_to.clone(),
                    secrets: secrets.clone(),
                    changes: connector.changes,
                    change: None,
                    about: None,
                    find: Vec::new(),
                    runs: connector.runs.clone(),
                    seconds: *seconds,
                    megabytes: *megabytes,
                }));
                (current.map_err(failed)?, how, needs_yes)
            }
        };
        // After its files were read, so that this is about what will run.
        let of_others = found.folder.as_deref().filter(|_| found.added.is_some());
        if of_others.is_some_and(|folder| !self.is_as_agreed(folder)) {
            return Err(wrong(
                format!(
                    "The files of `{uses}` changed since you said yes, so Flab doesn't use it."
                ),
                "Remove its extension and add it again.",
            ));
        }
        let key = key(&current.content, &how, connector);
        let reach = reach(
            &place,
            &tells_apart,
            connector,
            &named,
            (&secrets, &goes_to),
            &how,
        );
        Ok(Asked {
            current,
            reach,
            how,
            writes: connector.writes.clone(),
            server: named.last().cloned().unwrap_or_default(),
            uses: uses.clone(),
            kind,
            pause,
            needs_yes,
            key,
            servers: named,
            has_token,
            program,
            ids: Ids::default(),
        })
    }

    pub(super) fn has_twin(&self, name: &str) -> Result<bool> {
        let all = self.found()?.all;
        let uses = |found: &FoundConnection| {
            let merged = found.merged.as_ref().ok().filter(|merged| !merged.off);
            merged.map(|merged| merged.connection.uses.clone())
        };
        let mine = all.get(name).and_then(uses);
        Ok(all
            .values()
            .filter(|one| mine.is_some() && uses(one) == mine)
            .count()
            > 1)
    }

    pub(super) fn one_connection(&self, name: &str) -> Result<Asked> {
        self.one_connection_of(&self.found()?, name)
    }

    fn one_connection_of(&self, files: &Everything, name: &str) -> Result<Asked> {
        let missing = || Error::NotFound(format!("there is no connection {name:?}"));
        let found = files.all.get(name).ok_or_else(missing)?;
        let merged = found.merged.as_ref().map_err(|problems| said(problems))?;
        if merged.off {
            return Err(Error::Invalid(format!(
                "you turned the connection `{name}` off"
            )));
        }
        if merged.gone || !merged.connection.lacks.is_empty() {
            return Err(Error::Invalid(format!(
                "the connection `{name}` isn't set up yet"
            )));
        }
        if !merged.made_plain.is_empty() {
            return Err(said(&[made_plain(self.your_file(name), merged)]));
        }
        let current = self.current_connection(name, merged, &files.connectors);
        current.map_err(|problem| said(&[*problem]))
    }

    /// What a person has to see before a connection can run. Nothing if they said yes to what it can
    /// get at now.
    pub async fn connection_asks(&self, name: &str, by: &Asker) -> Result<Option<Question>> {
        no_tool(by)?;
        let found = self
            .blocking(name, |tools, name| {
                let files = tools.found()?;
                let asked = tools.one_connection_of(&files, name)?;
                let approval = tools.approvals(&approvals_of(name)).remove(asked.kind);
                let from = came_from(&files, name, approval.is_some());
                Ok((asked, approval, from))
            })
            .await?;
        let (asked, approval, from) = found;
        let is_allowed = approval
            .as_ref()
            .is_some_and(|one| asked.is_covered_by(one));
        let current = asked.current;
        if !asked.needs_yes || is_allowed {
            return Ok(None);
        }
        let mut question = self.question(name, &current, approval).await?;
        // The settings are in the command already. Braces in one of them are only text.
        question.values = Vec::new();
        // Not part of what is allowed, so that nobody is asked again for these words.
        question.says.extend(from);
        Ok(Some(question))
    }

    /// Allows the command of a connection as it is now. `content` is from the [`Question`] that the
    /// person saw.
    pub async fn allow_connection(&self, name: &str, content: &str, by: &Asker) -> Result<()> {
        only_a_person(by, "allow a connection")?;
        let (content, by) = (content.to_owned(), by.clone());
        self.blocking(name, move |tools, name| {
            let asked = tools.one_connection(name)?;
            if asked.current.content != content {
                return Err(Error::Conflict(format!(
                    "the connection `{name}` has changed since you saw it, so it isn't allowed"
                )));
            }
            let kind = asked.kind;
            tools.change_allowed(name, Some((kind, asked.yes(by))))
        })
        .await?;
        self.shared.connections.news.send_replace(());
        Ok(())
    }

    /// Takes back what a person allowed, and ends the command if it runs.
    pub async fn withdraw_connection(&self, name: &str, by: &Asker) -> Result<()> {
        may_change(by)?;
        no_tool(by)?;
        check_name(name)?;
        self.blocking(name, |tools, name| tools.change_allowed(name, None))
            .await?;
        self.forget_ids(name);
        Ok(())
    }

    fn change_allowed(&self, name: &str, approval: Option<(&str, Approval)>) -> Result<()> {
        let reference = Ref::local(KIND, name.to_owned());
        let event = ("connection.changed", &reference);
        self.change_approvals(&approvals_of(name), event, |approvals| match approval {
            Some((kind, approval)) => {
                approvals.insert(kind.to_owned(), approval);
            }
            None => approvals.clear(),
        })
    }

    /// After something was changed, whoever looks next asks it again, unless the server wants to be
    /// left alone. What a look finds that is on its way now can be from before.
    pub(super) fn look_soon(&self, name: &str) {
        self.there_soon(name);
        let now = self.shared.connections.now();
        let mut state = lock(&self.shared.connections.state);
        let State {
            held, automations, ..
        } = &mut *state;
        let both = [held.get_mut(name), automations.get_mut(name)];
        for held in both.into_iter().flatten() {
            held.is_old = held.asking.is_some();
            held.due = now.max(held.not_before);
        }
        drop(state);
        self.shared.connections.news.send_replace(());
    }

    fn let_go(&self, name: &str) {
        let mut state = lock(&self.shared.connections.state);
        state.held.remove(name);
        state.automations.remove(name);
        drop(state);
        self.shared.connections.news.send_replace(());
    }
}

impl State {
    /// Returns whether everything is gone.
    fn forget(&mut self, now: Instant) -> bool {
        if self.until.is_some_and(|until| until > now) {
            return false;
        }
        self.until = None;
        self.held.clear();
        self.automations.clear();
        self.wanted.clear();
        // What still goes on can be different the next time somebody looks.
        self.answers
            .retain(|_, found| found.as_ref().is_none_or(elsewhere::Agent::has_ended));
        true
    }
}

impl Held {
    /// `wait` is how long a server wants to be left alone.
    fn finish(
        &mut self,
        printed: &Arc<Printed>,
        trouble: Option<&Trouble>,
        pause: Duration,
        wait: Option<Duration>,
        now: Instant,
    ) {
        self.asking = None;
        self.trouble = trouble.cloned();
        if trouble.is_some() {
            if self.at.is_none() {
                self.printed = printed.clone();
            }
            self.due = now + AFTER_FAILURE;
        } else {
            self.printed = printed.clone();
            self.at = Some(Timestamp::now());
            let hundreds = printed.tickets.len().div_ceil(100).max(1);
            self.due = now + pause.max(MINUTE * u32::try_from(hundreds).unwrap_or(1));
        }
        // Agents change while you watch, so they have times of their own, also after a failure.
        if self.printed.of == Of::Agents {
            let busy = self.printed.agents.iter().any(elsewhere::Agent::is_busy);
            self.due = now + if busy { BUSY } else { IDLE };
        }
        if std::mem::take(&mut self.is_old) {
            self.due = now;
        }
        self.not_before = now + wait.unwrap_or_default();
        self.due = self.due.max(self.not_before);
    }

    fn tell(&self, about: &mut About) {
        about.state = match (&self.trouble, self.at) {
            (Some(_), _) => Now::Failed,
            (None, None) => Now::Asking,
            (None, Some(_)) => Now::Ready,
        };
        about.asking = self.asking.is_some();
        about.count = self.printed.len();
        about.more = self.printed.more();
        about.at = self.at;
        about.left_out = self.printed.left_out;
        about.wrong.clone_from(&self.printed.wrong);
        about.notes.clone_from(&self.printed.notes);
        about.back_days = self.is_forkline.then_some(FORKLINE_DAYS);
        about.trouble.clone_from(&self.trouble);
    }
}

/// The tickets of these connections. One with the same address as an earlier one isn't shown again.
fn rows(printed: &[(String, Arc<Printed>)], about: &AboutTickets) -> Vec<Row> {
    let mut seen = HashSet::new();
    let mut rows = Vec::with_capacity(MOST_ROWS);
    let known = by_ticket(about);
    for (name, printed) in printed {
        for ticket in &printed.tickets {
            if !seen.insert(ticket.url.as_str()) {
                continue;
            }
            let mut data = ticket.data.clone();
            data.insert("connection".to_owned(), json!(name));
            ticket_facts(&mut data, &known);
            rows.push(Row {
                reference: Some(reference(name, &ticket.id)),
                data: Value::Object(data),
                unknown: 0,
            });
        }
    }
    rows
}

fn reference(connection: &str, id: &str) -> Ref {
    Ref {
        connection: connection.to_owned(),
        kind: TICKET.to_owned(),
        id: id.to_owned(),
    }
}

fn describe(name: &str, found: &FoundConnector) -> Value {
    let programs = found.connector.as_ref().map(ready::programs_of);
    let of = |connector: &Connector| {
        let settings = connector.settings.iter().map(|(name, one)| {
            let mut setting = json!(one);
            setting["name"] = json!(name);
            setting["yours"] = json!(one.is_yours(name));
            setting
        });
        (
            connector.title.clone(),
            settings.collect::<Vec<_>>(),
            connector.provides.keys().cloned().collect::<Vec<_>>(),
        )
    };
    let (title, settings, kinds) = found
        .connector
        .as_ref()
        .map_or_else(|_| (name.to_owned(), Vec::new(), Vec::new()), of);
    json!({
        "name": name,
        "title": title,
        "folder": found.folder,
        "kinds": kinds,
        "settings": settings,
        "offers": found.connector.as_ref().map(|one| one.offers.clone()).unwrap_or_default(),
        "programs": programs.unwrap_or_default(),
        "problems": found.connector.as_ref().err().cloned().unwrap_or_default(),
    })
}

/// The titles of these settings, as the connector says them.
fn titles_of(connector: Option<&Connector>, names: &[String]) -> Vec<String> {
    let settings = connector
        .map(|one| one.settings.as_slice())
        .unwrap_or_default();
    let title = |name: &String| {
        let found = settings.iter().find(|(known, _)| known == name);
        found.map_or_else(|| name.clone(), |(_, one)| one.title.clone())
    };
    names.iter().map(title).collect()
}

fn made_plain(file: PathBuf, merged: &Merged) -> Problem {
    let names = merged.made_plain.join("`, `");
    Problem {
        file,
        line: None,
        message: format!(
            "The connector in your repository takes `{names}` as plain text, and for Flab's own it \
             is a file with a token. So Flab doesn't hand yours to it."
        ),
        fix: "Remove it from your own file, or make it a `secret` in the connector.".to_owned(),
    }
}

/// Which of the values in a question are from the shared file. Nothing for one that is only the
/// person's, or that is asked for the first time with nothing of their own.
fn came_from(files: &Everything, name: &str, is_changed: bool) -> Vec<String> {
    let Some(found) = files.all.get(name) else {
        return Vec::new();
    };
    let Some(shared) = &found.shared else {
        return Vec::new();
    };
    let yours = found
        .yours
        .as_ref()
        .filter(|yours| yours.uses == shared.uses);
    let own = yours.map(|yours| &yours.settings);
    if !is_changed && own.is_none_or(BTreeMap::is_empty) {
        return Vec::new();
    }
    let connector = files.connectors.get(&shared.uses);
    let connector = connector.and_then(|found| found.connector.as_ref().ok());
    let is_own = |name: &String| own.is_some_and(|own| own.contains_key(name));
    let theirs: Vec<_> = own.into_iter().flat_map(BTreeMap::keys).cloned().collect();
    let others = shared.settings.iter();
    let others: Vec<_> = others
        .filter(|(name, value)| !value.is_empty() && !is_own(name))
        .map(|(name, _)| name.clone())
        .collect();
    let line = |what: &str, names: &[String]| {
        (!names.is_empty()).then(|| format!("{what}: {}.", titles_of(connector, names).join(", ")))
    };
    let lines = [
        line("From the shared file", &others),
        line("Only here, from your own file", &theirs),
    ];
    lines.into_iter().flatten().collect()
}

/// The servers of the connector as Flab reads them, with the settings put into them. A person is
/// shown these and never the text of a setting: [`flab_extension::Reach`] decides what is asked, so it also says
/// what is shown. A text that is read as another server than it shows is refused there.
fn servers(
    named: &[String],
    settings: &BTreeMap<String, String>,
    usual: &BTreeSet<String>,
) -> std::result::Result<Vec<String>, flab_extension::Trouble> {
    let (by_author, by_person) = settings
        .clone()
        .into_iter()
        .partition(|(name, _)| usual.contains(name));
    let settings = flab_extension::Settings {
        by_person,
        by_author,
    };
    Ok(flab_extension::Reach::new(named, &settings)?.shown())
}

/// Whether what the code reads from one server can reach another one, in a way that a person has to
/// know: it has a token, or one of the servers is a whole setting, which can be one at home.
fn passes_on(
    connector: &Connector,
    settings: &BTreeMap<String, String>,
    secrets: &[(String, String, SecretForm)],
    servers: usize,
) -> bool {
    let is_whole = |server: &String| {
        let name = server.strip_prefix('{').and_then(|it| it.strip_suffix('}'));
        let name = name.filter(|name| !name.contains(['{', '}']));
        name.is_some_and(|name| settings.get(name).is_some_and(|value| !value.is_empty()))
    };
    servers > 1 && (!secrets.is_empty() || connector.talks_to.iter().any(is_whole))
}

/// What a person has to know before a yes. A `program` is not locked in: it can read a token's file,
/// and talk to anything.
fn says(
    kind: &str,
    connector: &Connector,
    servers: &[String],
    secrets: &[(String, String, SecretForm)],
    goes_to: &[String],
    program: bool,
) -> Vec<String> {
    let mut says = Vec::new();
    if !connector.runs.is_empty() {
        let names: Vec<_> = connector
            .runs
            .iter()
            .map(|(name, _)| format!("`{name}`"))
            .collect();
        says.push(format!(
            "It runs {} on your computer with your sign-ins, so it can do anything that you can.",
            names.join(" and ")
        ));
    }
    if connector.changes && kind == TICKET {
        says.push("It changes things on the servers that it names, and doesn’t only read.".into());
    }
    for ((_, file, how), server) in secrets.iter().zip(goes_to) {
        let form = how.form.replace("{}", "…");
        let unseen = if program {
            ""
        } else {
            " The connector doesn’t see the token."
        };
        let when = if how.looking {
            " While it only looks, this one is used instead of the other."
        } else {
            ""
        };
        says.push(format!(
            "Flab adds the token from the file {file} to its requests to {server}, as “{}: {form}”.{unseen}{when}",
            how.header
        ));
    }
    if kind != TICKET && !secrets.is_empty() {
        let only = "whatever the token could do: it sends nothing but GET and HEAD.";
        says.push(if connector.writes.is_empty() {
            format!("Flab only reads with it, {only}")
        } else {
            format!("While Flab looks, it only reads, {only}")
        });
        // Said here, so that nobody is asked about them a second time.
        if kind == AGENT {
            says.push("It gets the ids of tasks that your conversations started there.".into());
        }
        if connector.provides.contains_key(AUTOMATION) {
            says.push(
                "With it, Flab also reads what starts by itself there, such as your routines, and \
                 what their starts left."
                    .into(),
            );
        }
    }
    if let (false, Some(server)) = (connector.writes.is_empty(), servers.first()) {
        says.push(
            "It changes something only when you press a button of Flab’s own page, once for each \
             press. Flab makes these requests itself, and the connector can’t change them:"
                .into(),
        );
        let each = connector.writes.iter().map(|(change, write)| {
            let what = match change {
                Change::Answer => "Answer a question",
                Change::Reply => "Write to an agent",
                Change::Wake => "Have one that stopped go on",
                Change::Cancel => "Cancel one, with the agents of it that you saw",
            };
            format!("{what}: {}", write.text(server))
        });
        says.extend(each);
        says.push(
            "The connector decides what you see there: the names, the questions and what is open. \
             So what you press is only as true as it is."
                .into(),
        );
    }
    if !servers.is_empty() {
        let through = if program {
            "Through Flab, it asks"
        } else {
            "It talks to"
        };
        says.push(format!("{through}: {}.", servers.join(", ")));
    }
    says
}

/// The kind that a connector gives. A connector gives one.
fn kind_of(connector: &Connector) -> Option<&'static str> {
    [TICKET, AGENT, AUTOMATION]
        .into_iter()
        .find(|kind| connector.provides.contains_key(*kind))
}

fn of(kind: &str) -> Of {
    match kind {
        AGENT => Of::Agents,
        AUTOMATION => Of::Automations,
        _ => Of::Tickets,
    }
}

pub(super) fn stamp_of(it: &impl Serialize) -> Result<String> {
    let text = serde_json::to_vec(it).map_err(|error| Error::Failed(error.to_string()))?;
    Ok(hex(&Sha256::digest(text)[..16]))
}

/// The settings by the names of the form: those that somebody chose, and those that are as usual.
fn said_settings(
    connector: &Connector,
    settings: &BTreeMap<String, String>,
) -> (Option<String>, Option<String>) {
    let of = |name: &String| connector.settings.iter().find(|(one, _)| one == name);
    let is_usual = |(name, value): &(&String, &String)| {
        of(name).is_some_and(|(_, one)| one.choices.first() == Some(value))
    };
    let filled = settings.iter().filter(|(_, value)| !value.is_empty());
    let (usual, chosen): (Vec<_>, Vec<_>) = filled.partition(is_usual);
    let line = |what: &str, those: Vec<(&String, &String)>| {
        let each = those.into_iter().map(|(name, value)| {
            let title = of(name).map_or(name, |(_, one)| &one.title);
            format!("{title}: “{value}”")
        });
        let each: Vec<_> = each.collect();
        (!each.is_empty()).then(|| format!("{what}: {}.", each.join("; ")))
    };
    (line("With these settings", chosen), line("As usual", usual))
}

/// For a component, whose file is shown only as its size and a hash. The other files are shown as
/// they are, and nothing shows that it was made from them.
fn said_compiled(main: &str, files: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    let mut says = vec![format!(
        "This is compiled code, so you can’t read here what it does: {main}. Below are its size and \
         a hash."
    )];
    let is_source = |name: &&String| ![main, TOOL_FILE, "recorded.json"].contains(&name.as_str());
    if files.keys().any(|name| is_source(&name)) {
        says.push(format!(
            "The files next to it are the source as its author gives it. Nothing shows that {main} \
             was made from them."
        ));
    }
    says
}

/// Changes with everything that could give other answers.
fn key(content: &str, how: &How, connector: &Connector) -> String {
    let mut hash = Sha256::new();
    let mut add = |part: &[u8]| {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(content.as_bytes());
    if let How::Talk(talk) = how {
        add(json!([connector, talk.settings]).to_string().as_bytes());
        for (name, file, _) in &talk.secrets {
            add(name.as_bytes());
            add(file.as_bytes());
        }
        for (name, bytes) in &talk.files {
            add(name.as_bytes());
            add(bytes);
        }
    }
    hex(&hash.finalize())
}

/// What a connection can get at: the servers that it talks to, the tokens that go along and where
/// to, the programs that it starts, and what it changes. A yes is for this. Another filter, or
/// another version of its code, is no reason to ask again: the locked process holds the code to what
/// is named here, and a program had the person's whole account before. See 0070.
fn reach(
    folder: &Path,
    tells_apart: &str,
    connector: &Connector,
    servers: &[String],
    (secrets, goes_to): (&[(String, String, SecretForm)], &[String]),
    how: &How,
) -> String {
    let secrets: Vec<_> = secrets
        .iter()
        .zip(goes_to)
        .map(|((name, file, how), server)| json!([name, file, how, server]))
        .collect();
    let programs: Vec<_> = connector.runs.iter().map(|(name, _)| name).collect();
    // A server can be in the words of a command without being named anywhere else.
    let command = match how {
        How::Command(words) => json!([words]),
        How::Talk(talk) => match &talk.run {
            What::Program(words, environment) => json!([words, environment, talk.settings]),
            What::Code(_) => json!(null),
        },
    };
    let all = json!([
        folder.display().to_string(),
        tells_apart,
        servers,
        secrets,
        programs,
        connector.changes,
        connector.writes,
        command,
    ]);
    hex(&Sha256::digest(all.to_string()))
}

impl Asked {
    fn is_covered_by(&self, approval: &Approval) -> bool {
        approval.content == self.current.content || approval.reach.as_ref() == Some(&self.reach)
    }

    fn yes(self, by: Asker) -> Approval {
        let mut approval = Approval::new(self.current, by);
        approval.reach = Some(self.reach);
        approval
    }
}

fn approvals_of(name: &str) -> String {
    format!("{FOLDER}/{name}")
}

fn said(problems: &[Problem]) -> Error {
    let said = problems
        .iter()
        .map(|one| format!("{} {}", one.message, one.fix));
    Error::Invalid(said.collect::<Vec<_>>().join(" "))
}

fn check_name(name: &str) -> Result<()> {
    match check_connection_name(name, Path::new("")) {
        None => Ok(()),
        Some(problem) => Err(said(&[problem])),
    }
}

/// A command can say something about this computer, and what is wrong with it too.
pub(super) fn no_tool(by: &Asker) -> Result<()> {
    match by.who {
        Who::Person | Who::Account | Who::Flab => Ok(()),
        Who::Tool { .. } | Who::Agent(_) => Err(Error::NotAllowed(
            "a tool or an agent only sees the tickets, and not how Flab gets them".to_owned(),
        )),
    }
}

pub(super) fn only_a_person(by: &Asker, what: &str) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    let message = format!("only a person can {what}, on Flab's page");
    Err(Error::NotAllowed(message))
}

#[cfg(test)]
mod tests;

/// Whether the settings of a connection give pull requests, and only open ones.
fn gives_only_open_pulls<'a>(
    uses: &str,
    settings: impl IntoIterator<Item = (&'a String, &'a String)>,
) -> bool {
    let settings: std::collections::HashMap<&str, &str> = settings
        .into_iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let give = settings.get("give").copied().unwrap_or("issues");
    if give != "pull requests" && give != "both" {
        return false;
    }
    match uses {
        "github" => settings.get("filter").is_some_and(|filter| {
            let words = filter.split_whitespace();
            words
                .clone()
                .any(|word| word == "is:open" || word == "state:open")
        }),
        "forgejo" => settings.get("state").copied().unwrap_or("open") == "open",
        _ => false,
    }
}

#[cfg(test)]
mod pulls {
    use std::collections::BTreeMap;

    use super::gives_only_open_pulls;

    #[test]
    fn only_a_filter_that_surely_leaves_out_what_is_over_is_said_to() {
        let says = |uses: &str, settings: &[(&str, &str)]| {
            let settings: BTreeMap<String, String> = settings
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            gives_only_open_pulls(uses, &settings)
        };
        let github = |filter| says("github", &[("give", "both"), ("filter", filter)]);
        assert!(github("is:open author:@me"));
        assert!(!github("author:@me"));
        // Issues only, so no pull request is missing.
        assert!(!says("github", &[("filter", "is:open")]));
        assert!(says("forgejo", &[("give", "pull requests")]));
        assert!(!says("forgejo", &[("give", "both"), ("state", "all")]));
    }
}
