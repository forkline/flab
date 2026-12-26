//! Agents that a connection gives, each a `flab/agent`, with the names that `map.rs` uses for those
//! of Flab's own. See `docs/decisions/0084-forkline-on-the-map.md`.
//!
//! The texts come from strangers. A long one is cut and not refused, so that a long title doesn't
//! hide an agent that asks.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use flab_factory::repository_address;
use flab_runner::talk::Started;
use jiff::Timestamp;
use serde_json::{Map, Value, json};

use crate::model::Ref;
use crate::tickets::{From, clean, cut};

/// How many agents of one connection are kept.
pub const MOST: usize = 200;
const KIND: &str = "flab/agent";
const SHORT: usize = 200;
const TITLE: usize = 500;
/// In one line, as for those of Flab's own.
const LINE: usize = 300;
const WORD: usize = 100;
/// The text of a report.
const REPORT: usize = 2_000;
const MOST_REPORTS: usize = 5;
pub(crate) const STATES: &[&str] = &[
    "queued", "starting", "working", "waiting", "asking", "done", "failed", "stopped", "unknown",
];
/// What an agent can't do yet, with the reason. Flab only shows the agents of a connection.
const ONLY_SHOWN: [(&str, &str); 4] = [
    ("message", "Flab only shows it"),
    ("answer", "Flab only shows it"),
    ("stop", "Flab only shows it"),
    ("wake", "Flab only shows it"),
];
/// What a provider can say of an agent.
const FIELDS: [&str; 23] = [
    "id",
    "parent",
    "title",
    "state",
    "word",
    "role",
    "url",
    "container",
    "started",
    "ended",
    "since",
    "doing",
    "asks",
    "why",
    "waits_for",
    "seconds",
    "place",
    "unread",
    "session",
    "task",
    "reports",
    "asked",
    "repository",
];

/// One that fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub id: String,
    pub parent: Option<String>,
    /// The fields that are known, without `id` and `parent`.
    pub data: Map<String, Value>,
}

impl Agent {
    /// Whether it is one to look at again soon.
    /// Whether it ended, so that nothing about it changes any more.
    pub fn has_ended(&self) -> bool {
        let state = self.data.get("state").and_then(Value::as_str);
        matches!(state, Some("done" | "failed" | "stopped"))
    }

    /// Puts the times of a service whose clock is `ahead` of this one onto this one, so that they
    /// compare with when Flab heard of it.
    pub fn set_back(&mut self, ahead: jiff::SignedDuration) {
        // The service says its time in whole seconds, and its answer was a while on the way.
        if ahead.abs() < jiff::SignedDuration::from_secs(3) {
            return;
        }
        for name in ["started", "ended", "since"] {
            let time = self.data.get(name).and_then(Value::as_str);
            let time = time.and_then(|time| time.parse::<Timestamp>().ok());
            if let Some(here) = time.and_then(|time| time.checked_sub(ahead).ok()) {
                self.data.insert(name.to_owned(), json!(here));
            }
        }
    }

    /// Whether this id means it: its own, or that of the task that it works on.
    pub fn is_named(&self, id: &str) -> bool {
        self.id == id || self.data.get("task").and_then(Value::as_str) == Some(id)
    }

    pub fn is_busy(&self) -> bool {
        let state = self.data.get("state").and_then(Value::as_str);
        matches!(state, Some("starting" | "working" | "asking"))
    }
}

pub(crate) fn read(value: Value, unknown: &mut BTreeSet<String>) -> Result<Agent, String> {
    let Value::Object(fields) = value else {
        return Err("`agent` should be an object.".to_owned());
    };
    let others = fields
        .keys()
        .filter(|name| !FIELDS.contains(&name.as_str()));
    unknown.extend(others.map(|name| clean(name, false)));
    let mut from = From {
        fields,
        of: String::new(),
    };
    let id = from.exact("id", SHORT)?;
    let parent = match from.fields.get("parent") {
        None | Some(Value::Null) => None,
        Some(_) => Some(from.exact("parent", SHORT)?),
    };
    let mut data = Map::new();
    data.insert("state".to_owned(), json!(from.need_word("state", STATES)?));
    for (name, most) in [
        ("title", TITLE),
        ("word", WORD),
        ("role", SHORT),
        ("container", SHORT),
        ("doing", LINE),
        ("asks", LINE),
        ("why", TITLE),
        ("place", SHORT),
        ("unread", LINE),
        ("session", SHORT),
        ("task", SHORT),
    ] {
        if let Some(text) = text(&mut from, name, most)? {
            data.insert(name.to_owned(), json!(text));
        }
    }
    if from.fields.get("url").is_some_and(|url| !url.is_null()) {
        data.insert("url".to_owned(), json!(from.address("url")?));
    }
    for name in ["started", "ended", "since"] {
        if let Some(time) = from.time(name)? {
            data.insert(name.to_owned(), time);
        }
    }
    // Only an address that says its host. One without, or with something odd, isn't known.
    // It is read as it came, because taking hidden characters out of it could make another one.
    if let Some(said) = from.take("repository")
        && let Some(address) = said.as_str().and_then(repository_address)
    {
        data.insert("repository".to_owned(), json!([address]));
    }
    if let Some(asked) = from.take("asked") {
        let asked = asked.as_bool().ok_or("`asked` should be true or false.")?;
        data.insert("asked".to_owned(), json!(asked));
    }
    for name in ["waits_for", "seconds"] {
        if let Some(number) = from.take(name) {
            let number = number.as_u64();
            let number = number.ok_or_else(|| format!("`{name}` should be a whole number."))?;
            data.insert(name.to_owned(), json!(number));
        }
    }
    if let Some(reports) = from.take("reports") {
        let Value::Array(reports) = reports else {
            return Err("`reports` should be a list.".to_owned());
        };
        let reports = reports.into_iter().take(MOST_REPORTS).map(report);
        data.insert(
            "reports".to_owned(),
            reports.collect::<Result<Vec<_>, _>>()?.into(),
        );
    }
    Ok(Agent { id, parent, data })
}

/// One line without what a page could obey, cut if it's long. Nothing in it is nothing.
pub(crate) fn text(from: &mut From, name: &str, most: usize) -> Result<Option<String>, String> {
    let Some(value) = from.take(name) else {
        return Ok(None);
    };
    let text = value.as_str();
    let text = text.ok_or_else(|| format!("`{}{name}` should be a text.", from.of))?;
    let text = clean(text, false);
    Ok((!text.trim().is_empty()).then(|| cut(&text, most)))
}

/// What the other side says about the work, such as a pull request. Never a passed check.
fn report(value: Value) -> Result<Value, String> {
    let Value::Object(fields) = value else {
        return Err("Each of `reports` should be an object.".to_owned());
    };
    let mut from = From {
        fields,
        of: "reports.".to_owned(),
    };
    let mut report = Map::new();
    let what = from.need_word("what", &["pull_request", "result", "error"])?;
    report.insert("what".to_owned(), json!(what));
    if from.fields.get("url").is_some_and(|url| !url.is_null()) {
        report.insert("url".to_owned(), json!(from.address("url")?));
    }
    if let Some(state) = text(&mut from, "state", WORD)? {
        report.insert("state".to_owned(), json!(state));
    }
    if let Some(Value::String(said)) = from.take("text") {
        report.insert("text".to_owned(), json!(cut(&clean(&said, true), REPORT)));
    }
    Ok(Value::Object(report))
}

/// What a connector says about a change that a person made.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Changed {
    /// Or else `refused`.
    pub is_done: bool,
    pub reason: Option<String>,
    pub when: Option<String>,
    pub task: Option<String>,
    pub stopped: Option<Vec<String>>,
    /// What is true now, for the page: `state`, `word`, `question`, `open` and `also`.
    pub now: Option<Map<String, Value>>,
}

/// So many agents can be open under one that is cancelled.
pub(crate) const MOST_OPEN: usize = 500;
pub(crate) const QUESTION: usize = 8_000;
const MOST_OPTIONS: usize = 10;

/// All of it has to fit. A list that was cut would hide something from whoever cancels it next.
pub(crate) fn changed(value: Value) -> Result<Changed, String> {
    let mut from = fields(value, "changed")?;
    let result = from.need_word("result", &["done", "refused"])?;
    let mut now = None;
    if let Some(value) = from.take("now") {
        now = Some(true_now(fields(value, "now")?)?);
    }
    let stopped = from.take("stopped").map(ids).transpose()?;
    Ok(Changed {
        is_done: result == "done",
        reason: text(&mut from, "reason", TITLE)?,
        when: match from.take("when") {
            Some(Value::String(when)) if ["now", "next"].contains(&&*when) => Some(when),
            None => None,
            Some(_) => return Err("`when` should be `now` or `next`.".to_owned()),
        },
        task: from
            .fields
            .get("task")
            .is_some_and(|task| !task.is_null())
            .then(|| from.exact("task", SHORT))
            .transpose()?,
        stopped,
        now,
    })
}

pub(crate) fn true_now(mut from: From) -> Result<Map<String, Value>, String> {
    let mut now = Map::new();
    if from.fields.get("state").is_some_and(|it| !it.is_null()) {
        now.insert("state".to_owned(), json!(from.need_word("state", STATES)?));
    }
    if let Some(word) = text(&mut from, "word", WORD)? {
        now.insert("word".to_owned(), json!(word));
    }
    // `null` is an answer here: nothing is asked any more.
    match from.fields.remove("question") {
        None => {}
        Some(Value::Null) => {
            now.insert("question".to_owned(), Value::Null);
        }
        Some(value) => {
            let mut from = fields(value, "question")?;
            let id = from.exact("id", SHORT)?;
            let asks = from.take("text").unwrap_or_default();
            let asks = asks.as_str().ok_or("`question.text` should be a text.")?;
            let mut options = match from.take("options") {
                None => Vec::new(),
                Some(Value::Array(all)) => {
                    let all = all
                        .iter()
                        .map(|one| one.as_str().map(|one| clean(one, false)));
                    let all = all.collect::<Option<Vec<_>>>();
                    all.ok_or("Each of `options` should be a text.")?
                }
                Some(_) => return Err("`options` should be a list of texts.".to_owned()),
            };
            // A cut one would put other words into the field than it shows there, so it is left
            // out, and the page says so.
            let all = options.len();
            options.retain(|one| one.chars().count() <= TITLE);
            options.truncate(MOST_OPTIONS);
            let asks = clean(asks, true);
            let is_cut = asks.chars().count() > QUESTION;
            let asks = cut(&asks, QUESTION);
            let mut question = json!({"id": id, "text": asks, "options": options});
            if options.len() < all {
                question["left_out"] = json!(all - options.len());
            }
            if is_cut {
                question["cut"] = json!(true);
            }
            // What it is about, such as the answer of a worker.
            if let Some(value) = from.take("about") {
                let mut from = fields(value, "question.about")?;
                let mut about = Map::new();
                for (name, most) in [("title", TITLE), ("text", REPORT)] {
                    if let Some(said) = text(&mut from, name, most)? {
                        about.insert(name.to_owned(), json!(said));
                    }
                }
                question["about"] = Value::Object(about);
            }
            now.insert("question".to_owned(), question);
        }
    }
    for name in ["open", "also"] {
        let Some(value) = from.take(name) else {
            continue;
        };
        let all = match value {
            Value::Array(all) if all.len() <= MOST_OPEN => all,
            _ => return Err(format!("`{name}` should be a list of up to {MOST_OPEN}.")),
        };
        // The same one twice is one.
        let mut seen = HashSet::new();
        let all = all.into_iter().map(|one| {
            let mut from = fields(one, name)?;
            let mut open = Map::new();
            open.insert("id".to_owned(), json!(from.exact("id", SHORT)?));
            for (name, most) in [("title", TITLE), ("role", SHORT), ("word", WORD)] {
                if let Some(text) = text(&mut from, name, most)? {
                    open.insert(name.to_owned(), json!(text));
                }
            }
            if from.fields.get("state").is_some_and(|it| !it.is_null()) {
                open.insert("state".to_owned(), json!(from.need_word("state", STATES)?));
            }
            Ok(Value::Object(open))
        });
        let mut all = all.collect::<Result<Vec<_>, String>>()?;
        all.retain(|one| seen.insert(one["id"].to_string()));
        now.insert(name.to_owned(), all.into());
    }
    Ok(now)
}

fn ids(value: Value) -> Result<Vec<String>, String> {
    let all = match value {
        Value::Array(all) if all.len() <= MOST_OPEN => all,
        _ => return Err(format!("`stopped` should be a list of up to {MOST_OPEN}.")),
    };
    let all = all.into_iter().map(|id| {
        let mut from = fields(json!({ "id": id }), "stopped")?;
        from.exact("id", SHORT)
    });
    all.collect()
}

pub(crate) fn fields(value: Value, name: &str) -> Result<From, String> {
    let Value::Object(fields) = value else {
        return Err(format!("`{name}` should be an object."));
    };
    let of = format!("{name}.");
    Ok(From { fields, of })
}

/// The agents of one connection as the page gets them. A parent that isn't there, or that leads
/// round in a circle, is left out.
pub(crate) fn mapped(
    connection: &str,
    title: &str,
    agents: &[Agent],
    seen: Option<Timestamp>,
) -> Vec<Value> {
    let name = |id: &str| Ref {
        connection: connection.to_owned(),
        kind: KIND.to_owned(),
        id: id.to_owned(),
    };
    let parents: BTreeMap<_, _> = agents
        .iter()
        .map(|one| (one.id.as_str(), one.parent.as_deref()))
        .collect();
    let ends = |id: &str| {
        let mut at = id;
        for _ in 0..agents.len() {
            match parents.get(at) {
                Some(Some(parent)) => at = parent,
                _ => return true,
            }
        }
        false
    };
    let cannot: Map<_, _> = ONLY_SHOWN
        .iter()
        .map(|(ability, why)| ((*ability).to_owned(), json!(why)))
        .collect();
    let mapped = agents.iter().map(|agent| {
        let mut data = agent.data.clone();
        data.insert("ref".to_owned(), json!(name(&agent.id)));
        data.insert("id".to_owned(), json!(agent.id));
        let parent = agent.parent.as_deref();
        let parent = parent.filter(|parent| parents.contains_key(parent) && ends(&agent.id));
        if let Some(parent) = parent {
            data.insert("parent".to_owned(), json!(name(parent)));
        }
        // It is elsewhere, whatever it says.
        data.entry("place").or_insert_with(|| json!(title));
        if let Some(seen) = seen {
            data.insert("seen".to_owned(), json!(seen));
        }
        data.insert("can".to_owned(), json!([]));
        data.insert("cannot".to_owned(), Value::Object(cannot.clone()));
        Value::Object(data)
    });
    mapped.collect()
}

/// What a conversation says about the work that it started elsewhere.
pub(crate) struct Talked<'a> {
    pub id: &'a str,
    /// The ids of its agents, the main one first.
    pub agents: Vec<&'a str>,
    /// The engine's names for the conversation.
    pub sessions: &'a [String],
    pub started: &'a [Started],
}

/// What one connection has for the map of a conversation. `server` is what the harness calls the
/// service's MCP server.
///
/// An agent hangs below an agent here only by an origin that no model wrote: the service says which
/// session started it, or the service's own answer to a direct call of the start tool names it.
/// With it come those that it started. Everything else of the connection is in a group of its own,
/// which is only there if a start call can't be placed.
pub(crate) fn placed(
    talked: &Talked,
    connection: &str,
    title: &str,
    server: &str,
    agents: &[Agent],
    seen: Option<Timestamp>,
) -> Vec<Value> {
    let calls: Vec<_> = talked
        .started
        .iter()
        .filter(|one| one.server == server)
        .collect();
    let Some(&main) = talked.agents.first().filter(|_| !calls.is_empty()) else {
        return Vec::new();
    };
    // The session of an agent below the main one is what it is called here.
    let of_session = |session: &str| {
        if talked.sessions.iter().any(|one| one == session) {
            return Some(main);
        }
        let mut below = talked.agents.iter().skip(1);
        below.find(|id| **id == session).copied()
    };
    let known = |agent: &str| talked.agents.iter().find(|id| **id == agent).copied();
    // Below whom each one hangs, and whether the service's word about the session says so.
    let origins: BTreeMap<&str, (&str, bool)> = agents
        .iter()
        .filter_map(|one| {
            let session = one.data.get("session").and_then(Value::as_str);
            if let Some(by) = session.and_then(of_session) {
                return Some((one.id.as_str(), (by, true)));
            }
            let task = one.data.get("task").and_then(Value::as_str);
            let call = calls.iter().find(|call| {
                let started = call.task.as_deref();
                started.is_some_and(|id| id == one.id || Some(id) == task)
            })?;
            Some((one.id.as_str(), (known(&call.agent).unwrap_or(main), false)))
        })
        .collect();
    let parents: BTreeMap<_, _> = agents
        .iter()
        .map(|one| (one.id.as_str(), one.parent.as_deref()))
        .collect();
    // Whether one above it has an origin, and it comes with that one.
    let comes_with = |id: &str| {
        let mut at = id;
        for _ in 0..agents.len() {
            let Some(Some(parent)) = parents.get(at) else {
                break;
            };
            if origins.contains_key(parent) {
                return true;
            }
            at = parent;
        }
        false
    };
    // A call whose answer names no task is placed if the service says that its agent started
    // something that no call with an answer accounts for.
    let is_unplaced = talked.agents.iter().any(|agent| {
        let unnamed = calls
            .iter()
            .filter(|call| call.task.is_none() && known(&call.agent).unwrap_or(main) == *agent);
        let told = origins
            .iter()
            .filter(|(id, (by, is_told))| *is_told && by == agent && !comes_with(id));
        unnamed.count() > told.count()
    });
    let local = |id: &str| Ref::local(KIND, format!("{}/{id}", talked.id));
    let group = Ref {
        connection: connection.to_owned(),
        kind: KIND.to_owned(),
        id: String::new(),
    };
    let mut rows = Vec::new();
    let mut others = Vec::new();
    for (one, mut row) in agents.iter().zip(mapped(connection, title, agents, seen)) {
        let id = one.id.as_str();
        match origins.get(id) {
            _ if comes_with(id) => rows.push(row),
            Some((by, _)) => {
                row["parent"] = json!(local(by));
                rows.push(row);
            }
            None => {
                if row.get("parent").is_none() {
                    row["parent"] = json!(group);
                }
                others.push(row);
            }
        }
    }
    if is_unplaced && !others.is_empty() {
        rows.push(json!({
            "ref": group, "id": "", "parent": local(main), "kind": "group", "folded": true,
            "title": title, "state": "unknown", "place": title, "can": [], "cannot": {},
        }));
        rows.append(&mut others);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MapAgent;
    use crate::tickets::{Of, Printed};

    fn printed(lines: &[Value]) -> Printed {
        let lines: Vec<_> = lines.iter().map(Value::to_string).collect();
        Printed::of(Of::Agents).all(lines.join("\n").as_bytes())
    }

    fn agent(id: &str, more: Value) -> Value {
        let mut agent = json!({"id": id, "state": "working"});
        for (name, value) in more.as_object().unwrap() {
            agent[name] = value.clone();
        }
        json!({ "agent": agent })
    }

    #[test]
    fn what_comes_out_is_an_agent_of_the_map() {
        let all = printed(&[
            agent("run", json!({"title": "Repair", "word": "working"})),
            agent(
                "worker",
                json!({"parent": "run", "started": "2026-12-24T09:30:00+01:00",
                "reports": [{"what": "pull_request", "url": "https://a.example/1", "state": "open"}]}),
            ),
        ]);
        assert_eq!(all.left_out, 0, "{:?}", all.wrong);
        let mapped = mapped("work", "Forkline", &all.agents, Some(Timestamp::UNIX_EPOCH));
        let read: Vec<MapAgent> = mapped
            .iter()
            .map(|one| serde_json::from_value(one.clone()).unwrap())
            .collect();
        assert_eq!(read[1].parent.as_ref(), Some(&read[0].reference));
        assert_eq!(read[1].place.as_deref(), Some("Forkline"));
        assert_eq!(read[1].seen, Some(Timestamp::UNIX_EPOCH));
        assert!(read[1].can.is_empty());
        assert_eq!(mapped[1]["started"], "2026-12-24T08:30:00Z");
    }

    #[test]
    fn a_stranger_can_hide_nothing_and_tell_a_page_nothing() {
        let all = printed(&[agent(
            "a",
            json!({"title": "x\u{1b}[2J".to_owned() + &"y".repeat(9_000), "asks": "a\nb\u{202e}",
                "reports": [{"what": "result", "text": "a\u{9b}\nb"}]}),
        )]);
        let data = &all.agents[0].data;
        assert_eq!(data["title"].as_str().unwrap().chars().count(), TITLE);
        assert!(data["title"].as_str().unwrap().starts_with("x\u{fffd}[2J"));
        assert_eq!(data["asks"], "a\u{fffd}b\u{fffd}");
        assert_eq!(data["reports"][0]["text"], "a\u{fffd}\nb");
    }

    #[test]
    fn a_line_that_does_not_fit_is_counted() {
        for wrong in [
            json!({"agent": {"id": "a", "state": "busy"}}),
            json!({"agent": {"state": "done"}}),
            agent("a\u{7}", json!({})),
            agent("a", json!({"url": "javascript:alert(1)"})),
            agent("a", json!({"started": "yesterday"})),
            agent("a", json!({"seconds": -1})),
            json!({"ticket": {"id": "a"}}),
        ] {
            let all = printed(std::slice::from_ref(&wrong));
            assert_eq!((all.agents.len(), all.left_out), (0, 1), "{wrong}");
        }
        // And a provider of tickets gives no agents.
        let line = agent("a", json!({})).to_string();
        assert_eq!(Printed::read(line.as_bytes()).left_out, 1);
    }

    /// A conversation with one agent below the main one, and what its calls of the start tool say.
    fn talked<'a>(sessions: &'a [String], started: &'a [Started]) -> Talked<'a> {
        Talked {
            id: "c1",
            agents: vec!["main", "s2"],
            sessions,
            started,
        }
    }

    fn started(agent: &str, task: Option<&str>) -> Started {
        Started {
            agent: agent.to_owned(),
            server: "forkline".to_owned(),
            task: task.map(str::to_owned),
        }
    }

    /// The id of each row and of what it is below.
    fn places(talked: &Talked, agents: &[Value]) -> Vec<(String, String)> {
        let all = printed(agents);
        assert_eq!(all.left_out, 0, "{:?}", all.wrong);
        let rows = placed(talked, "fl", "Forkline", "forkline", &all.agents, None);
        let text = |of: &Value| of.as_str().unwrap().to_owned();
        rows.iter()
            .map(|row| (text(&row["id"]), text(&row["parent"]["id"])))
            .collect()
    }

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter()
            .map(|(id, parent)| ((*id).to_owned(), (*parent).to_owned()))
            .collect()
    }

    #[test]
    fn a_task_hangs_below_the_agent_whose_call_the_server_answered_with_its_id() {
        let started = [started("s2", Some("t1"))];
        let all = [
            agent("t1", json!({})),
            agent("run", json!({"task": "t9"})),
            agent("worker", json!({"parent": "run"})),
        ];
        // What else the connection has stays away: nothing is left to place.
        assert_eq!(
            places(&talked(&[], &started), &all),
            pairs(&[("t1", "c1/s2")])
        );
        // A run is found by the task of its foreman, and its workers come with it.
        let started = [self::started("main", Some("t9"))];
        let found = places(&talked(&[], &started), &all);
        assert_eq!(found, pairs(&[("run", "c1/main"), ("worker", "run")]));
    }

    #[test]
    fn a_call_without_an_id_places_nothing_and_shows_the_group() {
        let all = [
            agent("t1", json!({})),
            agent("run", json!({})),
            agent("worker", json!({"parent": "run"})),
        ];
        let group = [("", "c1/main"), ("t1", ""), ("run", ""), ("worker", "run")];
        for task in [None, Some("invented")] {
            let started = [started("main", task)];
            let found = places(&talked(&[], &started), &all);
            // An id that nothing has places nothing, and no other one is taken for it.
            let wanted = if task.is_none() {
                pairs(&group)
            } else {
                Vec::new()
            };
            assert_eq!(found, wanted, "{task:?}");
        }
        // Without a call of this server, nothing of the connection shows.
        let other = [Started {
            server: "other".to_owned(),
            ..started("main", None)
        }];
        assert_eq!(places(&talked(&[], &other), &all), pairs(&[]));
        assert_eq!(places(&talked(&[], &[]), &all), pairs(&[]));
    }

    #[test]
    fn a_session_that_the_service_names_places_it_without_an_answer() {
        let sessions = ["ses-1".to_owned()];
        let started = [started("main", None), started("s2", None)];
        let all = [
            agent("run", json!({"session": "ses-1"})),
            agent("t2", json!({"session": "s2"})),
            // A session that nothing here has.
            agent("t3", json!({"session": "ses-9"})),
        ];
        let found = places(&talked(&sessions, &started), &all);
        assert_eq!(found, pairs(&[("run", "c1/main"), ("t2", "c1/s2")]));
        // Without the field, as Forkline is today, all of it is in the group.
        let all = [agent("run", json!({})), agent("t2", json!({}))];
        let found = places(&talked(&sessions, &started), &all);
        assert_eq!(found, pairs(&[("", "c1/main"), ("run", ""), ("t2", "")]));
    }

    #[test]
    fn no_more_than_200_and_no_circle() {
        let many: Vec<_> = (0..250).map(|n| agent(&n.to_string(), json!({}))).collect();
        let all = printed(&many);
        assert_eq!((all.agents.len(), all.more()), (200, 50));
        let all = printed(&[
            agent("a", json!({"parent": "b"})),
            agent("b", json!({"parent": "a"})),
            agent("c", json!({"parent": "gone"})),
        ]);
        let mapped = mapped("work", "Forkline", &all.agents, None);
        assert!(
            mapped.iter().all(|one| one.get("parent").is_none()),
            "{mapped:?}"
        );
    }
}
