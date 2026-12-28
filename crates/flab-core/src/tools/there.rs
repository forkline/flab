//! One conversation that goes on elsewhere, for the page: a connection is asked `about` it only
//! while somebody reads it, and what a person wrote and the service doesn't list comes from the
//! journal. See "Talking" in `docs/decisions/0084-forkline-on-the-map.md`.
//!
//! Nothing of it is on the disk. It is forgotten 2 minutes after the last read.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flab_runner::asker::Asker;
use jiff::{SignedDuration, Timestamp};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::connections::{AGENT, How, no_tool};
use super::connectors::{Talk, Talked};
use super::{Tools, lock};
use crate::journal::Confirmed;
use crate::there::{Entry, Heard, Message, Sent, arrived};
use crate::tickets::Trouble;
use crate::{Error, Result, new_id};

const BUSY: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(30);
/// While it is busy and says the same as before so many times, it is asked less often.
const SAME: u32 = 6;
const SLOW: Duration = Duration::from_secs(15);
/// The clock of a service that is no further ahead counts as the same.
const CLOCKS: SignedDuration = SignedDuration::from_secs(2);
const KEPT: Duration = Duration::from_secs(2 * 60);
/// So many are held at once.
const MOST_HELD: usize = 20;
const PAGE: usize = 50;
const MOST_PAGE: usize = 500;
const LONGEST_ID: usize = 200;

#[derive(Default)]
pub(super) struct Shared {
    held: Mutex<BTreeMap<(String, String), Slot>>,
    /// Goes up when something was changed through a connection, so that what is held is old.
    changed: Mutex<HashMap<String, u64>>,
}

struct Slot {
    looked: Instant,
    hold: Arc<tokio::sync::Mutex<Hold>>,
}

/// One entry as the page gets it, with when it last changed.
struct Shown {
    key: String,
    n: u64,
    at: Timestamp,
    data: Map<String, Value>,
    changed: u64,
}

#[derive(Default)]
struct Hold {
    /// The connection as it was when this was asked.
    content: String,
    /// Another one for each time this begins anew.
    epoch: String,
    version: u64,
    talk: Option<Map<String, Value>>,
    listed: Vec<Entry>,
    shown: Vec<Shown>,
    problem: Option<Trouble>,
    notes: Vec<String>,
    seen: Option<Timestamp>,
    due: Option<Instant>,
    not_before: Option<Instant>,
    /// `Shared::changed` when it was asked.
    after: u64,
    kept: Option<String>,
    /// How far the clock of the service was ahead of this one at the last look.
    ahead: SignedDuration,
    /// How many times in a row it said nothing new.
    same: u32,
    /// When the first look began that went well, and the first one that had each message.
    first_look: Option<Timestamp>,
    first_listed: HashMap<String, Timestamp>,
}

/// Which entries of it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThereEntries {
    /// The one of the conversation.
    pub id: String,
    /// The id of one that works for it. Its entries come instead.
    pub agent: Option<String>,
    pub before: Option<u64>,
    pub limit: Option<usize>,
    /// What is new since this `end` of an earlier answer.
    pub since: Option<String>,
}

/// What a connection is, as far as this needs it.
struct Through {
    talk: Talk,
    content: String,
    server: String,
    writes: Vec<&'static str>,
    /// Looking has a token of its own, so what it may do says nothing about the other one.
    has_read_token: bool,
    /// Another connection uses the same connector, so this one has to be told apart.
    has_twin: bool,
}

impl Tools {
    /// Whether somebody has looked at this conversation lately.
    pub(super) fn has_opened(&self, way: &(String, String)) -> bool {
        lock(&self.shared.there.held).contains_key(way)
    }

    /// Something was changed through this connection, so the next read asks again.
    pub(super) fn there_soon(&self, name: &str) {
        *lock(&self.shared.there.changed)
            .entry(name.to_owned())
            .or_default() += 1;
    }

    async fn through(&self, name: &str) -> Result<Through> {
        let found = self.blocking(name, |tools, name| {
            let asked = tools.one_connection(name)?;
            let may = tools.may(name, &asked);
            Ok((asked, may, tools.has_twin(name)?))
        });
        let (asked, may, has_twin) = found.await?;
        let How::Talk(talk) = &asked.how else {
            return Err(Error::NotFound(format!(
                "the connection {name:?} has no conversations"
            )));
        };
        if talk.gives != AGENT {
            return Err(Error::NotFound(format!(
                "the connection {name:?} has no conversations"
            )));
        }
        if !may {
            return Err(Error::Conflict(format!(
                "“{}” has to be allowed as it is now. Open Connections in Settings",
                talk.title
            )));
        }
        Ok(Through {
            talk: (**talk).clone(),
            content: asked.key.clone(),
            server: asked.server.clone(),
            writes: asked.writes.keys().map(|change| change.name()).collect(),
            has_read_token: talk.secrets.iter().any(|(_, _, how)| how.looking),
            has_twin,
        })
    }

    /// What Flab holds of one of them, asked again if it is old.
    async fn look_there(
        &self,
        name: &str,
        id: &str,
        by: &Asker,
    ) -> Result<(Through, tokio::sync::OwnedMutexGuard<Hold>)> {
        no_tool(by)?;
        if id.trim().is_empty() || id.chars().count() > LONGEST_ID {
            return Err(Error::Invalid("an id is empty or too long".to_owned()));
        }
        let through = self.through(name).await?;
        let slot = {
            let now = self.shared.connections.now();
            let mut held = lock(&self.shared.there.held);
            held.retain(|_, slot| now.duration_since(slot.looked) < KEPT);
            let way = (name.to_owned(), id.to_owned());
            while held.len() >= MOST_HELD && !held.contains_key(&way) {
                let oldest = held.iter().min_by_key(|(_, slot)| slot.looked);
                let oldest = oldest.map(|(way, _)| way.clone()).expect("there are some");
                held.remove(&oldest);
            }
            let slot = held.entry(way).or_insert_with(|| Slot {
                looked: now,
                hold: Arc::default(),
            });
            slot.looked = now;
            slot.hold.clone()
        };
        // One at a time: whoever comes meanwhile gets what this one heard.
        let mut hold = slot.lock_owned().await;
        if hold.content != through.content {
            *hold = Hold {
                content: through.content.clone(),
                epoch: new_id()?,
                ..Hold::default()
            };
        }
        let now = self.shared.connections.now();
        let after = *lock(&self.shared.there.changed).get(name).unwrap_or(&0);
        let is_old = hold.due.is_none_or(|due| due <= now) || hold.after != after;
        let as_now = through.talk.as_now(&through.content);
        let quiet = self.shared.connections.quiet_for(name, &as_now);
        let may = hold.not_before.is_none_or(|not| not <= now) && quiet.is_none();
        if is_old && may && !self.shared.connections.may_look(name) {
            if hold.talk.is_none() {
                hold.problem = Some(Trouble {
                    problem: format!(
                        "Flab has asked “{}” often enough for now.",
                        through.talk.title
                    ),
                    todo: "Look again in a minute.".to_owned(),
                });
            }
        } else if is_old && may {
            // After a press, or for the first time, it is new again.
            if hold.after != after {
                hold.same = 0;
            }
            hold.after = after;
            self.ask_there(name, &through, id, &mut hold).await;
        }
        self.merge(name, id, by, &mut hold).await?;
        Ok((through, hold))
    }

    async fn ask_there(&self, name: &str, through: &Through, id: &str, hold: &mut Hold) {
        let talk = Talk {
            about: Some(id.to_owned()),
            find: Vec::new(),
            change: None,
            kept: hold.kept.clone(),
            ..through.talk.clone()
        };
        let mut heard = Heard::default();
        let began = Timestamp::now();
        let Talked {
            end,
            wait,
            keep,
            clock,
            ..
        } = self.talk(talk, |line| heard.line(line)).await;
        let as_now = through.talk.as_now(&through.content);
        self.shared.connections.leave_alone(name, &as_now, wait);
        let now = self.shared.connections.now();
        let trouble = heard.trouble.take().or(end.err());
        if trouble.is_none() {
            let before = (std::mem::take(&mut hold.listed), hold.talk.take());
            // Only ahead counts, and only by more than its `Date`, which has whole seconds, can tell.
            hold.ahead = clock.filter(|it| *it > CLOCKS).unwrap_or_default();
            hold.listed = heard.entries();
            hold.first_look.get_or_insert(began);
            for one in &hold.listed {
                if let Some(task) = one.data.get("task").and_then(Value::as_str) {
                    hold.first_listed.entry(task.to_owned()).or_insert(began);
                }
            }
            if heard.left_out > 0 {
                let why = heard.wrong.map(|it| format!(" {it}")).unwrap_or_default();
                heard
                    .notes
                    .push(format!("{} of it aren’t shown.{why}", heard.left_out));
            }
            hold.notes = heard.notes;
            hold.talk = heard.talk;
            hold.same = if before.0 == hold.listed && before.1 == hold.talk {
                hold.same.saturating_add(1)
            } else {
                0
            };
            hold.kept = keep;
            hold.seen = Some(Timestamp::now());
        }
        hold.problem = trouble;
        let state = hold.talk.as_ref().and_then(|talk| talk.get("state"));
        let is_busy = matches!(
            state.and_then(Value::as_str),
            Some("starting" | "working" | "asking")
        );
        let pause = match (is_busy, hold.same < SAME) {
            (true, true) => BUSY,
            (true, false) => SLOW,
            (false, _) => IDLE,
        };
        hold.not_before = wait.map(|wait| now + wait);
        hold.due = Some((now + pause).max(hold.not_before.unwrap_or(now)));
    }

    /// Puts what the service lists together with what the journal has of the person's words.
    async fn merge(&self, name: &str, id: &str, by: &Asker, hold: &mut Hold) -> Result<()> {
        let presses = self.changes_through(name, id, by).await?.changes;
        let mut all: Vec<_> = hold
            .listed
            .iter()
            .map(|one| (one.key.clone(), one.at, one.data.clone()))
            .collect();
        let settled = settled(&presses, hold);
        for (key, (task, listed_at)) in &settled {
            let confirmed = Confirmed {
                at: Timestamp::now(),
                task: task.clone(),
                listed_at: *listed_at,
            };
            self.confirm_change(name, key.clone(), confirmed).await?;
        }
        for press in &presses {
            let (Some(key), Some(text), Some(at)) = (
                press["key"].as_str(),
                press["text"].as_str(),
                press["at"].as_str().and_then(|at| at.parse().ok()),
            ) else {
                continue;
            };
            let is_on_its_way = press["on_its_way"] == true;
            let result = press["result"].as_str().unwrap_or_default();
            if !is_on_its_way && !matches!(result, "done" | "unknown") {
                continue;
            }
            // The service's id of the work that it started, or of the one it is certain to be.
            let task = press["task"].as_str();
            let task = task.or_else(|| settled.get(key).map(|(task, _)| task.as_str()));
            let key = format!("press:{key}");
            let listed = task.and_then(|task| {
                all.iter_mut().find(|(_, _, data)| {
                    data["type"] == "message" && data.get("task").is_some_and(|it| it == task)
                })
            });
            // It is in a turn now, so it stays where it was and loses its mark.
            if let Some(listed) = listed {
                listed.0 = key;
                continue;
            }
            let mark = if is_on_its_way {
                "sending"
            } else if result == "done" {
                "next_turn"
            } else {
                "unknown"
            };
            let data = json!({"type": "message", "id": key, "turn": 0, "text": text, "mark": mark});
            let Value::Object(data) = data else {
                unreachable!("it is one");
            };
            all.push((key, at, data));
        }
        all.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
        let version = hold.version + 1;
        let mut is_new = false;
        let mut before: HashMap<_, _> = std::mem::take(&mut hold.shown)
            .into_iter()
            .map(|one| (one.key.clone(), one))
            .collect();
        let mut next = before.values().map(|one| one.n).max().unwrap_or(0) + 1;
        for (key, at, data) in all {
            let one = match before.remove(&key) {
                Some(mut one) => {
                    if one.data != data || one.at != at {
                        (one.data, one.at, one.changed) = (data, at, version);
                        is_new = true;
                    }
                    one
                }
                None => {
                    is_new = true;
                    next += 1;
                    Shown {
                        key,
                        n: next - 1,
                        at,
                        data,
                        changed: version,
                    }
                }
            };
            hold.shown.push(one);
        }
        hold.shown.sort_by_key(|one| one.n);
        if is_new || !before.is_empty() {
            hold.version = version;
        }
        Ok(())
    }

    /// What a person has to see of it before they press anything, in the shape of a conversation.
    pub async fn read_there(&self, name: &str, id: &str, by: &Asker) -> Result<Value> {
        let (through, hold) = self.look_there(name, id, by).await?;
        let presses = self.changes_through(name, id, by).await?.changes;
        // What the list of agents knows, which some things alone don't say.
        let (listed, parent) = self.listed_agent(name, id);
        let mut there = hold.talk.clone().unwrap_or_default();
        let as_now = through.talk.as_now(&through.content);
        if let Some((_, until)) = self.shared.connections.quiet_for(name, &as_now) {
            there.insert("wait_until".to_owned(), json!(until));
        }
        for field in ["title", "container"] {
            if let (None, Some(value)) = (there.get(field), listed.get(field)) {
                there.insert(field.to_owned(), value.clone());
            }
        }
        if let Some(parent) = parent {
            there.entry("parent").or_insert_with(|| json!(parent));
        }
        let title = there
            .get("title")
            .cloned()
            .unwrap_or_else(|| json!(format!("Work on {}", through.talk.title)));
        let state = there
            .get("state")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let state = match state {
            "asking" => "asking",
            "queued" | "starting" | "working" => "working",
            _ => "ready",
        };
        // Only what the connection can change at all.
        if let Some(Value::Array(can)) = there.get_mut("can") {
            can.retain(|one| through.writes.iter().any(|write| one == write));
        }
        if !through.has_read_token && there.contains_key("token") {
            there.insert("can".to_owned(), json!([]));
        } else {
            there.remove("token");
        }
        let server = through.server.trim_end_matches('/');
        let server = server.split_once("://").map_or(server, |(_, host)| host);
        there.insert("connection".to_owned(), json!(name));
        there.insert("service".to_owned(), json!(through.talk.title));
        there.insert("server".to_owned(), json!(server));
        if through.has_twin {
            there.insert("name".to_owned(), json!(name));
        }
        there.insert("seen".to_owned(), json!(hold.seen));
        there.insert("problem".to_owned(), json!(hold.problem));
        there.insert("notes".to_owned(), json!(hold.notes));
        there.insert("presses".to_owned(), json!(presses));
        Ok(json!({
            "ref": {"connection": name, "kind": "flab/conversation", "id": id},
            "title": title,
            "state": state,
            "turns": hold.shown.len(),
            "runner": false,
            "usage": {"tokens": null, "cost": null, "without_agents": 0},
            "problems": [],
            "turn": 0,
            "waiting": [],
            "open": [],
            "allowed": [],
            "agents": [],
            "branches": [],
            "unsure": [],
            "there": there,
        }))
    }

    fn listed_agent(&self, name: &str, id: &str) -> (Map<String, Value>, Option<String>) {
        let state = lock(&self.shared.connections.state);
        let agents = state.held.get(name).map(|held| &held.printed.agents);
        let found = agents
            .into_iter()
            .flatten()
            .find(|one| one.id == id || one.data.get("task").and_then(Value::as_str) == Some(id));
        found.map_or_else(Default::default, |one| {
            (one.data.clone(), one.parent.clone())
        })
    }

    /// A page of its entries, or what is new since an earlier one.
    pub async fn entries_there(
        &self,
        name: &str,
        wanted: ThereEntries,
        by: &Asker,
    ) -> Result<Value> {
        let id = wanted.agent.as_deref().unwrap_or(&wanted.id);
        let (through, hold) = self.look_there(name, id, by).await?;
        let end = format!("{}.{}", hold.epoch, hold.version);
        let shown = |one: &Shown| {
            let mut entry = one.data.clone();
            entry.insert("n".to_owned(), json!(one.n));
            entry.insert("at".to_owned(), json!(one.at));
            entry.insert("agent".to_owned(), json!("main"));
            // Who says it, so that it never passes for something that Flab has seen.
            if entry["type"] == "report" {
                entry.insert("by".to_owned(), json!(through.talk.title));
            }
            entry
        };
        if let Some(since) = &wanted.since {
            let seen = since
                .split_once('.')
                .filter(|(epoch, _)| *epoch == hold.epoch)
                .and_then(|(_, version)| version.parse::<u64>().ok())
                .unwrap_or(0);
            let parts: Vec<_> = hold
                .shown
                .iter()
                .filter(|one| one.changed > seen)
                .map(shown)
                .collect();
            return Ok(json!({"parts": parts, "more": false, "end": end, "working": true}));
        }
        let before = wanted.before.unwrap_or(u64::MAX);
        let limit = wanted.limit.unwrap_or(PAGE).min(MOST_PAGE);
        let older: Vec<_> = hold.shown.iter().filter(|one| one.n < before).collect();
        let from = older.len().saturating_sub(limit);
        let entries: Vec<_> = older[from..].iter().map(|one| shown(one)).collect();
        Ok(json!({"entries": entries, "more": from > 0, "end": end}))
    }
}

/// Whole seconds, and never zero while there is something left.
pub(super) fn seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}

/// The presses of unclear end that are certain to be a message that the service lists now, with
/// the task and the time of that message. See `arrived`.
fn settled(presses: &[Value], hold: &Hold) -> HashMap<String, (String, Timestamp)> {
    let accounted: Vec<_> = presses
        .iter()
        .filter_map(|it| it["task"].as_str())
        .collect();
    let (mut tasks, mut messages, mut listed_at) = (Vec::new(), Vec::new(), Vec::new());
    for one in &hold.listed {
        let task = one.data.get("task").and_then(Value::as_str);
        let text = one.data.get("text").and_then(Value::as_str);
        let (Some(task), Some(text)) = (task, text) else {
            continue;
        };
        let Some(&first_listed) = hold.first_listed.get(task) else {
            continue;
        };
        if !accounted.contains(&task) {
            tasks.push(task);
            listed_at.push(one.at);
            messages.push(Message {
                text,
                // By this clock, as far as anybody can tell.
                at: one.at - hold.ahead,
                first_listed,
            });
        }
    }
    let (mut keys, mut sent) = (Vec::new(), Vec::new());
    let is_listed = |task: &str| {
        let has = |one: &Entry| one.data.get("task").is_some_and(|it| it == task);
        hold.listed.iter().any(has)
    };
    for press in presses {
        let is_open = press["on_its_way"] == true || press["result"] == "unknown";
        // It arrived, but which message is it? It may still come.
        let is_done =
            !is_open && press["result"] == "done" && !press["task"].as_str().is_some_and(is_listed);
        let at = press["at"].as_str().and_then(|at| at.parse().ok());
        if let (true, Some(key), Some(text), Some(at)) = (
            is_open || is_done,
            press["key"].as_str(),
            press["text"].as_str(),
            at,
        ) {
            // One that is still on its way only takes its share, and keeps its mark.
            keys.push((key, is_open && press["on_its_way"] != true));
            sent.push(Sent { at, text, is_done });
        }
    }
    let found = arrived(&sent, &messages, hold.first_look);
    keys.into_iter()
        .zip(found)
        .filter_map(|((key, may), message)| {
            let at = message.filter(|_| may)?;
            Some((key.to_owned(), (tasks[at].to_owned(), listed_at[at])))
        })
        .collect()
}
