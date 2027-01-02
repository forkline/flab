//! What a provider prints, line by line, and what of it fits: tickets, or agents as in
//! `elsewhere.rs`. See "The format" and "The limits" in
//! `docs/decisions/0070-providers-and-connections.md`.
//!
//! The texts come from strangers. What leaves here has no character that a terminal or a page could
//! obey, and every address is one of the web.

use std::collections::{BTreeMap, BTreeSet};

use flab_factory::is_unseen;
use jiff::{SignedDuration, Timestamp};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::automations::{self, Automation};
use crate::elsewhere::{self, Agent};

/// How many tickets of one connection are kept.
pub const MOST: usize = 500;
/// Of the ones that don't fit, how many are explained.
const MOST_EXPLAINED: usize = 5;
const MOST_NOTES: usize = 5;
const SHORT: usize = 200;
/// The name of a branch can be long.
const BRANCH: usize = 1_000;
const TITLE: usize = 500;
const URL: usize = 2_000;
const TEXT: usize = 10_000;
const MORE: usize = 2_000;
const SAID: usize = 300;
const MOST_PEOPLE: usize = 20;
const MOST_LABELS: usize = 100;
const MOST_CHANGES: usize = 20;

const STATES: &[&str] = &["open", "closed"];
const REASONS: &[&str] = &["done", "not_planned"];
const CHANGE_STATES: &[&str] = &["open", "merged", "closed"];
const REVIEWS: &[&str] = &["waiting", "approved", "changes_wanted"];
const CHECKS: &[&str] = &["none", "running", "passed", "failed"];
const TYPES: &[&str] = &["issue", "change"];
const FROM: &[&str] = &["you", "team", "outside", "bot"];
/// A bot doesn't count as the last one.
const LAST_FROM: &[&str] = &["you", "team", "outside"];
const ANSWERED: &[&str] = &["yes", "no"];
/// Of a ticket.
// A new one also goes into `flab-connector`, and then the `.wasm` of a new connector in Rust has to be
// built again. `cargo test -p flab --test new` says how.
pub const FIELDS: [&str; 28] = [
    "id",
    "title",
    "url",
    "state",
    "reason",
    "container",
    "people",
    "labels",
    "milestone",
    "changed",
    "text",
    "changes",
    "more",
    "type",
    "author",
    "opened",
    "from",
    "last_from",
    "last_by",
    "last_at",
    "answered",
    "unanswered_since",
    "closes",
    "branch",
    "branch_repository",
    "commit",
    "fork",
    "session",
];
/// Of one of its `changes`.
pub const CHANGE_FIELDS: [&str; 8] = [
    "id", "url", "state", "draft", "review", "checks", "mine", "asks_me",
];

/// One that fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub id: String,
    pub url: String,
    /// The fields that are known, without the text.
    pub data: Map<String, Value>,
    pub text: Option<String>,
    /// The text was longer.
    pub is_cut: bool,
}

/// Why a line was left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wrong {
    /// Counted from 1.
    pub line: usize,
    /// The id, if that can be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub message: String,
}

/// Why there are no tickets, in the words of the provider.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Trouble {
    pub problem: String,
    pub todo: String,
}

/// The kind of thing that a provider gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Of {
    #[default]
    Tickets,
    Agents,
    Automations,
}

/// What was read so far.
#[derive(Clone, Debug, Default)]
pub struct Printed {
    pub of: Of,
    lines: usize,
    pub tickets: Vec<Ticket>,
    pub agents: Vec<Agent>,
    pub automations: Vec<Automation>,
    /// Where each one is, by id.
    places: BTreeMap<String, usize>,
    /// Those that fit but were too many.
    pub over: usize,
    /// How many there are, as the provider says.
    pub count: Option<usize>,
    pub notes: Vec<String>,
    pub trouble: Option<Trouble>,
    pub left_out: usize,
    /// The first of them.
    pub wrong: Vec<Wrong>,
    /// Fields that nobody reads, probably because of a typo. Only the check says them.
    pub unknown: BTreeSet<String>,
}

type Fits<T> = Result<T, String>;

impl Printed {
    /// Nothing yet of a provider of this kind.
    pub fn of(of: Of) -> Self {
        Self {
            of,
            ..Self::default()
        }
    }

    /// How many things are kept.
    pub fn len(&self) -> usize {
        self.tickets.len() + self.agents.len() + self.automations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads the output of a whole command of tickets.
    pub fn read(output: &[u8]) -> Self {
        Self::of(Of::Tickets).all(output)
    }

    /// Reads the output of a whole command.
    pub fn all(self, output: &[u8]) -> Self {
        let mut printed = self;
        for line in output.split(|byte| *byte == b'\n') {
            printed.line(line);
        }
        printed
    }

    /// How many there are besides those that are kept.
    pub fn more(&self) -> usize {
        let known = self.len() + self.left_out;
        let said = self.count.unwrap_or(0).saturating_sub(known);
        said.max(self.over)
    }

    pub fn line(&mut self, line: &[u8]) {
        self.lines += 1;
        if line.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let read = serde_json::from_slice::<Value>(line);
        let (id, message) = match read {
            Ok(Value::Object(mut fields)) if fields.len() <= 2 => {
                if self.of == Of::Automations
                    && fields.contains_key("automation")
                    && fields.len() == 1
                {
                    let value = fields.remove("automation").unwrap_or_default();
                    let id = value["id"].as_str();
                    let id = id.map(|id| cut(&clean(id, false), SHORT));
                    match self.automation(value) {
                        Ok(()) => return,
                        Err(message) => (id, message),
                    }
                } else if self.of == Of::Agents && fields.contains_key("agent") && fields.len() == 1
                {
                    let agent = fields.remove("agent").unwrap_or_default();
                    let id = agent["id"].as_str();
                    let id = id.map(|id| cut(&clean(id, false), SHORT));
                    match self.agent(agent) {
                        Ok(()) => return,
                        Err(message) => (id, message),
                    }
                } else if self.of == Of::Tickets
                    && let Some(ticket) = fields.remove("ticket")
                {
                    let id = ticket["id"].as_str();
                    let id = id.map(|id| cut(&clean(id, false), SHORT));
                    match self.ticket(ticket) {
                        Ok(()) => return,
                        Err(message) => (id, message),
                    }
                } else {
                    match self.about(fields) {
                        Ok(()) => return,
                        Err(message) => (None, message),
                    }
                }
            }
            Ok(_) => (
                None,
                "This isn't one of the lines that Flab knows.".to_owned(),
            ),
            Err(error) if error.is_eof() => (
                None,
                "This line isn't whole JSON. Print each object on one line, such as with `jq -c`."
                    .to_owned(),
            ),
            Err(_) => (None, "This line isn't JSON.".to_owned()),
        };
        self.left_out += 1;
        if self.wrong.len() < MOST_EXPLAINED {
            self.wrong.push(Wrong {
                line: self.lines,
                id,
                message,
            });
        }
    }

    fn agent(&mut self, value: Value) -> Fits<()> {
        let agent = elsewhere::read(value, &mut self.unknown)?;
        // The same one again counts once, as it was last.
        if let Some(&place) = self.places.get(&agent.id) {
            self.agents[place] = agent;
        } else if self.agents.len() < elsewhere::MOST {
            self.places.insert(agent.id.clone(), self.agents.len());
            self.agents.push(agent);
        } else {
            self.over += 1;
        }
        Ok(())
    }

    fn automation(&mut self, value: Value) -> Fits<()> {
        let read = automations::read(value, &mut self.unknown)?;
        // The same one again counts once, as it was last.
        if let Some(&place) = self.places.get(&read.id) {
            self.automations[place] = read;
        } else if self.automations.len() < automations::MOST {
            self.places.insert(read.id.clone(), self.automations.len());
            self.automations.push(read);
        } else {
            self.over += 1;
        }
        Ok(())
    }

    fn about(&mut self, mut fields: Map<String, Value>) -> Fits<()> {
        let names: Vec<_> = fields.keys().map(String::as_str).collect();
        match names[..] {
            ["count"] => {
                let count = fields["count"].as_u64().and_then(|it| it.try_into().ok());
                self.count = Some(count.ok_or("`count` should be a whole number.")?);
            }
            ["note"] => {
                let note = said(&mut fields, "note")?;
                if self.notes.len() < MOST_NOTES && !self.notes.contains(&note) {
                    self.notes.push(note);
                }
            }
            ["problem"] | ["problem", "todo"] | ["todo", "problem"] => {
                let problem = said(&mut fields, "problem")?;
                let todo = if fields.contains_key("todo") {
                    said(&mut fields, "todo")?
                } else {
                    String::new()
                };
                self.trouble = Some(Trouble { problem, todo });
            }
            _ => return Err("This isn't one of the lines that Flab knows.".to_owned()),
        }
        Ok(())
    }

    fn ticket(&mut self, value: Value) -> Fits<()> {
        let Value::Object(fields) = value else {
            return Err("`ticket` should be an object.".to_owned());
        };
        let unknown = fields
            .keys()
            .filter(|name| !FIELDS.contains(&name.as_str()));
        self.unknown.extend(unknown.map(|name| clean(name, false)));
        let mut from = From {
            fields,
            of: String::new(),
        };
        let mut data = Map::new();
        let id = from.exact("id", SHORT)?;
        let url = from.address("url")?;
        data.insert("id".to_owned(), json!(id));
        data.insert("title".to_owned(), json!(from.need_line("title", TITLE)?));
        data.insert("url".to_owned(), json!(url));
        data.insert("state".to_owned(), json!(from.need_word("state", STATES)?));
        let mut add = |name: &str, value: Option<Value>| {
            if let Some(value) = value {
                data.insert(name.to_owned(), value);
            }
        };
        add("reason", from.word("reason", REASONS)?.map(Value::from));
        add("container", from.line("container", SHORT)?.map(Value::from));
        add("people", from.lines("people", MOST_PEOPLE)?);
        add("labels", from.lines("labels", MOST_LABELS)?);
        // Here nothing is an answer: there is none.
        let has_none = from.fields.get("milestone") == Some(&Value::Null);
        let milestone = from.line("milestone", SHORT)?.map(Value::from);
        add("milestone", milestone.or(has_none.then_some(Value::Null)));
        add("changed", from.time("changed")?);
        add("type", from.word("type", TYPES)?.map(Value::from));
        add("author", from.line("author", SHORT)?.map(Value::from));
        add("opened", from.past("opened")?);
        add("from", from.word("from", FROM)?.map(Value::from));
        let last_from = from.word("last_from", LAST_FROM)?;
        add("last_from", last_from.map(Value::from));
        add("last_by", from.line("last_by", SHORT)?.map(Value::from));
        add("last_at", from.past("last_at")?);
        let answered = from.word("answered", ANSWERED)?;
        add("answered", answered.map(Value::from));
        add("unanswered_since", from.past("unanswered_since")?);
        let changes = match from.take("changes") {
            None => None,
            Some(Value::Array(changes)) if changes.len() <= MOST_CHANGES => {
                let changes = changes.into_iter().map(|change| self.change(change));
                Some(changes.collect::<Fits<Vec<_>>>()?.into())
            }
            Some(_) => {
                return Err(format!(
                    "`changes` should be a list of up to {MOST_CHANGES}."
                ));
            }
        };
        add("changes", changes);
        add("closes", from.lines("closes", MOST_CHANGES)?);
        add("branch", from.line("branch", BRANCH)?.map(Value::from));
        let head = from.line("branch_repository", SHORT)?;
        add("branch_repository", head.map(Value::from));
        add("commit", from.commit()?);
        add("fork", from.yes_or_no("fork")?);
        add("session", from.session()?);
        add("more", from.more()?);
        let text = match from.take("text") {
            None => None,
            Some(Value::String(text)) => Some(clean(&text, true)),
            Some(_) => return Err("`text` should be a text.".to_owned()),
        };
        let is_cut = text
            .as_ref()
            .is_some_and(|text| text.chars().count() > TEXT);
        let ticket = Ticket {
            id,
            url,
            data,
            text: text.map(|text| cut(&text, TEXT)),
            is_cut,
        };
        // One that moved to another page meanwhile comes twice.
        if let Some(&place) = self.places.get(&ticket.id) {
            self.tickets[place] = ticket;
        } else if self.tickets.len() < MOST {
            self.places.insert(ticket.id.clone(), self.tickets.len());
            self.tickets.push(ticket);
        } else {
            self.over += 1;
        }
        Ok(())
    }

    fn change(&mut self, value: Value) -> Fits<Value> {
        let Value::Object(fields) = value else {
            return Err("Each of `changes` should be an object.".to_owned());
        };
        let unknown = fields
            .keys()
            .filter(|name| !CHANGE_FIELDS.contains(&name.as_str()));
        let unknown = unknown.map(|name| format!("changes.{}", clean(name, false)));
        self.unknown.extend(unknown);
        let mut from = From {
            fields,
            of: "changes.".to_owned(),
        };
        let mut data = Map::new();
        data.insert("id".to_owned(), json!(from.exact("id", SHORT)?));
        data.insert("url".to_owned(), json!(from.address("url")?));
        let state = from.need_word("state", CHANGE_STATES)?;
        data.insert("state".to_owned(), json!(state));
        for (name, words) in [("review", REVIEWS), ("checks", CHECKS)] {
            if let Some(word) = from.word(name, words)? {
                data.insert(name.to_owned(), json!(word));
            }
        }
        for name in ["draft", "mine", "asks_me"] {
            match from.take(name) {
                None => {}
                Some(Value::Bool(is)) => {
                    data.insert(name.to_owned(), json!(is));
                }
                Some(_) => return Err(format!("`changes.{name}` should be true or false.")),
            }
        }
        Ok(Value::Object(data))
    }
}

/// The fields of one object.
pub(crate) struct From {
    pub(crate) fields: Map<String, Value>,
    /// In front of a name in a message.
    pub(crate) of: String,
}

impl From {
    /// `null` is the same as nothing: it isn't known.
    pub(crate) fn take(&mut self, name: &str) -> Option<Value> {
        self.fields.remove(name).filter(|value| !value.is_null())
    }

    fn missing(&self, name: &str) -> String {
        format!("`{}{name}` is missing.", self.of)
    }

    fn line(&mut self, name: &str, most: usize) -> Fits<Option<String>> {
        let of = format!("{}{name}", self.of);
        self.take(name)
            .map(|value| line(&value, &of, most))
            .transpose()
    }

    fn need_line(&mut self, name: &str, most: usize) -> Fits<String> {
        let missing = self.missing(name);
        self.line(name, most)?.ok_or(missing)
    }

    /// One that is only useful as it is, so nothing in it is replaced.
    pub(crate) fn exact(&mut self, name: &str, most: usize) -> Fits<String> {
        let written = self.fields.get(name).cloned();
        let read = self.need_line(name, most)?;
        if written != Some(Value::String(read.clone())) {
            let of = &self.of;
            return Err(format!("`{of}{name}` has a character that nobody can see."));
        }
        Ok(read)
    }

    fn commit(&mut self) -> Fits<Option<Value>> {
        let Some(commit) = self.line("commit", 64)? else {
            return Ok(None);
        };
        if commit.len() < 7 || !commit.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("`commit` should be the hash of a commit.".to_owned());
        }
        Ok(Some(commit.into()))
    }

    fn yes_or_no(&mut self, name: &str) -> Fits<Option<Value>> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::Bool(is)) => Ok(Some(is.into())),
            Some(_) => Err(format!("`{}{name}` should be true or false.", self.of)),
        }
    }

    /// A page shows it as a session of Claude, so it can't be anywhere else.
    fn session(&mut self) -> Fits<Option<Value>> {
        let Some(address) = self.line("session", URL)? else {
            return Ok(None);
        };
        if !is_session(&address) {
            return Err("`session` should be the address of a session on claude.ai.".to_owned());
        }
        Ok(Some(address.into()))
    }

    pub(crate) fn address(&mut self, name: &str) -> Fits<String> {
        let address = self.exact(name, URL)?;
        if is_address(&address) {
            return Ok(address);
        }
        let of = &self.of;
        Err(format!(
            "`{of}{name}` should be an address that begins with `https://` or `http://`."
        ))
    }

    fn word(&mut self, name: &str, words: &[&str]) -> Fits<Option<String>> {
        let Some(value) = self.take(name) else {
            return Ok(None);
        };
        let word = value.as_str().filter(|word| words.contains(word));
        word.map(|word| Some(word.to_owned())).ok_or_else(|| {
            let words: Vec<_> = words.iter().map(|word| format!("`{word}`")).collect();
            let was = match &value {
                Value::String(was) => format!("`{}`", cut(&clean(was, false), 40)),
                _ => "something else".to_owned(),
            };
            let of = &self.of;
            format!(
                "`{of}{name}` is {was}, and should be one of {}.",
                words.join(", ")
            )
        })
    }

    pub(crate) fn need_word(&mut self, name: &str, words: &[&str]) -> Fits<String> {
        let missing = self.missing(name);
        self.word(name, words)?.ok_or(missing)
    }

    fn lines(&mut self, name: &str, most: usize) -> Fits<Option<Value>> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::Array(items)) if items.len() <= most => {
                let items = items.iter().map(|item| line(item, name, SHORT));
                Ok(Some(items.collect::<Fits<Vec<_>>>()?.into()))
            }
            Some(_) => Err(format!("`{name}` should be a list of up to {most} texts.")),
        }
    }

    pub(crate) fn time(&mut self, name: &str) -> Fits<Option<Value>> {
        let Some(value) = self.take(name) else {
            return Ok(None);
        };
        // With the zone, or else nobody knows when that was.
        let time = value
            .as_str()
            .and_then(|text| text.parse::<Timestamp>().ok());
        let time = time.ok_or_else(|| {
            format!("`{name}` should be a time with its zone, such as `2026-12-24T09:30:00Z`.")
        })?;
        Ok(Some(json!(time)))
    }

    /// A time of something that happened. One that is more than a day ahead, which is more than
    /// clocks differ by, isn't believed.
    fn past(&mut self, name: &str) -> Fits<Option<Value>> {
        let latest = Timestamp::now().checked_add(SignedDuration::from_hours(24));
        let latest = latest.unwrap_or(Timestamp::MAX);
        let is_past = |time: &Value| {
            let time = time.as_str().and_then(|it| it.parse::<Timestamp>().ok());
            time.is_some_and(|time| time <= latest)
        };
        Ok(self.time(name)?.filter(is_past))
    }

    fn more(&mut self) -> Fits<Option<Value>> {
        let Some(value) = self.take("more") else {
            return Ok(None);
        };
        let is_named = value
            .as_object()
            .is_some_and(|more| more.values().all(Value::is_object));
        if !is_named {
            return Err(
                "`more` should have the name of the provider, and in it what only that one has."
                    .to_owned(),
            );
        }
        if value.to_string().chars().count() > MORE {
            return Err(format!("`more` has more than {MORE} characters."));
        }
        Ok(Some(all_clean(value)))
    }
}

fn line(value: &Value, name: &str, most: usize) -> Fits<String> {
    let text = value
        .as_str()
        .ok_or_else(|| format!("`{name}` should be a text."))?;
    let text = clean(text, false);
    if text.trim().is_empty() {
        return Err(format!("`{name}` is empty."));
    }
    if text.chars().count() > most {
        return Err(format!("`{name}` has more than {most} characters."));
    }
    Ok(text)
}

fn said(fields: &mut Map<String, Value>, name: &str) -> Fits<String> {
    let value = fields.remove(name).unwrap_or_default();
    let text = value
        .as_str()
        .ok_or_else(|| format!("`{name}` should be a text."))?;
    Ok(cut(&clean(text, false), SAID))
}

fn is_address(address: &str) -> bool {
    let rest = ["https://", "http://"]
        .iter()
        .find_map(|start| address.strip_prefix(start));
    let host = rest.and_then(|rest| rest.split(['/', '?', '#']).next());
    host.is_some_and(|host| !host.is_empty())
        && !address.contains(|c: char| c.is_whitespace() || c == '\\')
}

/// The address of a session of Claude, on claude.ai and nothing after its id.
fn is_session(address: &str) -> bool {
    let id = address.strip_prefix("https://claude.ai/code/session_");
    id.is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
}

fn all_clean(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(clean(&text, false)),
        Value::Array(items) => items.into_iter().map(all_clean).collect(),
        Value::Object(fields) => {
            let fields = fields.into_iter();
            let fields = fields.map(|(name, value)| (clean(&name, false), all_clean(value)));
            Value::Object(fields.collect())
        }
        other => other,
    }
}

/// Replaces what a terminal or a page could obey, and what nobody sees but an agent would read:
/// control characters, those that turn the direction of a text, and those that draw nothing.
/// `has_lines` keeps line breaks and tabs.
pub fn clean(text: &str, has_lines: bool) -> String {
    // It only says that the one before it is drawn as a picture, as in "❤️".
    let text = text.replace('\u{fe0f}', "");
    let text = if has_lines {
        text.replace("\r\n", "\n")
    } else {
        text
    };
    let is_line = |c: char| has_lines && matches!(c, '\n' | '\t');
    text.replace(|c| !is_line(c) && is_unseen(c), "\u{fffd}")
}

pub(crate) fn cut(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket(change: Value) -> Value {
        let mut ticket = json!({
            "id": "acme/shop#1",
            "title": "Repair it",
            "url": "https://example.com/1",
            "state": "open",
        });
        for (name, value) in change.as_object().unwrap() {
            ticket[name] = value.clone();
        }
        json!({"ticket": ticket})
    }

    fn read(lines: &[Value]) -> Printed {
        let lines: Vec<_> = lines.iter().map(Value::to_string).collect();
        Printed::read(lines.join("\n").as_bytes())
    }

    fn mistake(change: Value) -> String {
        let printed = read(&[ticket(change.clone())]);
        assert!(printed.tickets.is_empty(), "{change} fits");
        assert_eq!(printed.left_out, 1);
        printed.wrong[0].message.clone()
    }

    #[test]
    fn a_session_is_an_address_of_claude_and_no_other() {
        let session = "https://claude.ai/code/session_MADEUP1";
        let printed = read(&[ticket(
            json!({"session": session, "commit": "0a1b2c3d", "fork": true}),
        )]);
        let data = &printed.tickets[0].data;
        assert_eq!(data["session"], json!(session));
        assert_eq!(
            (&data["commit"], &data["fork"]),
            (&json!("0a1b2c3d"), &json!(true))
        );
        for other in [
            "https://claude.ai.example.com/code/session_MADEUP1",
            "https://claude.ai@example.com/code/session_MADEUP1",
            "https://claude-ai.example/code/session_MADEUP1",
            "http://claude.ai/code/session_MADEUP1",
            "https://claude.ai/code/session_",
            "https://claude.ai/code/session_MADEUP1/../../settings",
            "https://claude.ai/code/session_MADEUP1?next=https://example.com",
            "https://claude.ai:8443/code/session_MADEUP1",
            "https://example.com@claude.ai/code/session_MADEUP1",
            "https://claude.ai./code/session_MADEUP1",
            "https://CLAUDE.AI/code/session_MADEUP1",
            "HTTPS://claude.ai/code/session_MADEUP1",
            "https://cl\u{430}ude.ai/code/session_MADEUP1",
            "https://claude\u{ff0e}ai/code/session_MADEUP1",
            "https://claude.ai/code/session_MADEUP1#x",
            "https://claude.ai/code/session_MADEUP1/",
            "https://claude.ai/code/session_MADEUP1@example.com",
            "https://claude.ai/code/session_MADEUP\u{e9}",
            "https://claude.ai/code/session_MADEUP1 x",
            "javascript:https://claude.ai/code/session_MADEUP1",
            " https://claude.ai/code/session_MADEUP1",
        ] {
            assert!(mistake(json!({ "session": other })).contains("session"));
        }
        assert!(mistake(json!({"commit": "main"})).contains("commit"));
        assert!(mistake(json!({"fork": "yes"})).contains("fork"));
    }

    #[test]
    fn what_is_missing_stays_missing() {
        let printed = read(&[ticket(json!({}))]);
        let names: Vec<_> = printed.tickets[0].data.keys().collect();
        assert_eq!(names, ["id", "title", "url", "state"]);
        // Except where nothing is an answer.
        let printed = read(&[ticket(
            json!({"milestone": null, "people": [], "labels": null}),
        )]);
        let data = &printed.tickets[0].data;
        assert_eq!(data.get("milestone"), Some(&Value::Null));
        assert_eq!(data.get("people"), Some(&json!([])));
        assert_eq!(data.get("labels"), None);
    }

    #[test]
    fn the_field_that_is_wrong_is_named() {
        for (change, said) in [
            (
                json!({"state": "Open"}),
                "`state` is `Open`, and should be one of `open`, `closed`.",
            ),
            (json!({"title": 1}), "`title` should be a text."),
            (json!({"title": " "}), "`title` is empty."),
            (
                json!({"title": "x".repeat(501)}),
                "`title` has more than 500 characters.",
            ),
            (json!({"id": null}), "`id` is missing."),
            (
                json!({"id": "a\u{202e}b"}),
                "`id` has a character that nobody can see.",
            ),
            (
                json!({"changed": "2026-12-24T09:30:00"}),
                "`changed` should be a time with its zone, such as `2026-12-24T09:30:00Z`.",
            ),
            (
                json!({"changed": "yesterday"}),
                "`changed` should be a time with its zone, such as `2026-12-24T09:30:00Z`.",
            ),
            (
                json!({"people": "ana"}),
                "`people` should be a list of up to 20 texts.",
            ),
            (
                json!({"labels": vec!["x"; 101]}),
                "`labels` should be a list of up to 100 texts.",
            ),
            (
                json!({"more": {"status": "Doing"}}),
                "`more` should have the name of the provider, and in it what only that one has.",
            ),
            (
                json!({"more": {"a": {"b": "x".repeat(2000)}}}),
                "`more` has more than 2000 characters.",
            ),
            (
                json!({"changes": [{"id": "a", "url": "https://a.b/1"}]}),
                "`changes.state` is missing.",
            ),
            (
                json!({"changes": [{"id": "a", "url": "https://a.b/1", "state": "open", "mine": "no"}]}),
                "`changes.mine` should be true or false.",
            ),
        ] {
            assert_eq!(mistake(change), said);
        }
        for url in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "//example.com",
            "https://",
            "https:///x",
            "https://a b",
            "HTTP://\\x",
        ] {
            let said = mistake(json!({"url": url}));
            assert!(
                said.starts_with("`url` should be an address"),
                "{url}: {said}"
            );
        }
    }

    #[test]
    fn a_text_can_tell_nobody_what_to_do() {
        let title = "\u{1b}[2J<b>red\u{202e} \u{7}";
        let printed = read(&[
            ticket(
                json!({"title": title, "text": "a\r\nb\u{1b}[0m\tc", "more": {"x": {"y": ["\u{9b}1m"]}}}),
            ),
            json!({"note": "\u{1b}]0;x"}),
            json!({"problem": "\u{1b}c", "todo": "a\nb"}),
        ]);
        let ticket = &printed.tickets[0];
        // It stays a text, so whoever shows it shows the signs.
        assert_eq!(ticket.data["title"], "\u{fffd}[2J<b>red\u{fffd} \u{fffd}");
        assert_eq!(ticket.text.as_deref(), Some("a\nb\u{fffd}[0m\tc"));
        assert_eq!(ticket.data["more"]["x"]["y"][0], "\u{fffd}1m");
        assert_eq!(printed.notes, ["\u{fffd}]0;x"]);
        assert_eq!(printed.trouble.unwrap().todo, "a\u{fffd}b");
    }

    #[test]
    fn what_nobody_sees_reaches_no_agent() {
        // Letters that draw nothing, which an agent would read.
        let hidden = "ok\u{e0068}\u{e0069}\u{200b}\u{2060}\u{3164}\u{fe01}";
        let marks = "\u{fffd}".repeat(6);
        assert_eq!(clean(hidden, true), format!("ok{marks}"));
        assert_eq!(clean("\u{2764}\u{fe0f} a\tb\n", true), "\u{2764} a\tb\n");
    }

    #[test]
    fn one_wrong_line_is_only_one() {
        let good = ticket(json!({})).to_string();
        let output =
            format!("{{\n{good}\nnot json\n[1]\n{{\"tickets\": []}}\n\n{{\"count\": -1}}\n\u{0}\n");
        let printed = Printed::read(output.as_bytes());
        assert_eq!(printed.tickets.len(), 1);
        assert_eq!(printed.left_out, 6);
        assert_eq!(printed.wrong.len(), MOST_EXPLAINED);
        assert_eq!(printed.wrong[0].line, 1);
        assert!(printed.wrong[0].message.contains("jq -c"));
        // Not even text.
        assert_eq!(Printed::read(b"\xff\xfe\n{\"count\": 3}").count, Some(3));
        // As deep as it likes.
        assert_eq!(Printed::read("[".repeat(100_000).as_bytes()).left_out, 1);
    }

    #[test]
    fn there_are_never_more_than_500() {
        let mut lines: Vec<_> = (0..700)
            .map(|id| ticket(json!({"id": format!("#{id}")})))
            .collect();
        // One that comes twice counts once, as it was last.
        lines.push(ticket(json!({"id": "#0", "title": "Again"})));
        let printed = read(&lines);
        assert_eq!((printed.tickets.len(), printed.more()), (500, 200));
        assert_eq!(printed.tickets[0].data["title"], "Again");
        lines.push(json!({"count": 1200}));
        assert_eq!(read(&lines).more(), 700);
    }

    #[test]
    fn a_long_text_is_cut_and_says_so() {
        let printed = read(&[ticket(json!({"text": "ñ".repeat(10_001)}))]);
        let ticket = &printed.tickets[0];
        assert!(ticket.is_cut);
        assert_eq!(ticket.text.as_ref().unwrap().chars().count(), 10_000);
    }

    #[test]
    fn a_time_is_the_same_in_every_zone() {
        let printed = read(&[ticket(json!({"changed": "2026-12-24T01:30:00+01:00"}))]);
        assert_eq!(printed.tickets[0].data["changed"], "2026-12-24T00:30:00Z");
    }

    #[test]
    fn the_facts_are_read_like_the_other_fields() {
        let facts = json!({
            "type": "change", "author": "kim", "opened": "2026-12-01T10:00:00+01:00",
            "from": "bot", "last_from": "outside", "last_by": "<b>\u{202e}", "answered": "no",
            "last_at": "2026-12-02T09:00:00Z", "unanswered_since": "2026-12-02T09:00:00Z",
        });
        let printed = read(&[ticket(facts)]);
        let data = &printed.tickets[0].data;
        assert_eq!(data["type"], "change");
        assert_eq!(data["opened"], "2026-12-01T09:00:00Z");
        assert_eq!(data["from"], "bot");
        assert_eq!(data["answered"], "no");
        assert_eq!(data["last_by"], "<b>\u{fffd}");
        assert!(printed.unknown.is_empty());
        // What isn't said stays unknown.
        assert_eq!(read(&[ticket(json!({}))]).tickets[0].data.len(), 4);

        for (change, said) in [
            (
                json!({"type": "pr"}),
                "`type` is `pr`, and should be one of `issue`, `change`.",
            ),
            (
                json!({"from": "Team"}),
                "`from` is `Team`, and should be one of",
            ),
            (
                json!({"last_from": "bot"}),
                "`last_from` is `bot`, and should be one of",
            ),
            (
                json!({"answered": false}),
                "`answered` is something else, and should be",
            ),
            (json!({"author": ["kim"]}), "`author` should be a text."),
            (
                json!({"author": "x".repeat(201)}),
                "`author` has more than 200 characters.",
            ),
            (json!({"last_by": " "}), "`last_by` is empty."),
            (
                json!({"opened": "today"}),
                "`opened` should be a time with its zone",
            ),
            (
                json!({"last_at": 1}),
                "`last_at` should be a time with its zone",
            ),
        ] {
            let wrong = mistake(change);
            assert!(wrong.starts_with(said), "{wrong}");
        }
    }

    #[test]
    fn a_time_of_what_happened_that_is_still_to_come_isnt_believed() {
        let soon = Timestamp::now() + SignedDuration::from_hours(1);
        let printed = read(&[ticket(json!({
            "opened": "9999-01-01T00:00:00Z", "last_at": "9999-01-01T00:00:00Z",
            "unanswered_since": soon,
        }))]);
        let data = &printed.tickets[0].data;
        assert_eq!((data.get("opened"), data.get("last_at")), (None, None));
        // Clocks differ a little.
        assert_eq!(data["unanswered_since"], json!(soon));
    }

    #[test]
    fn a_field_that_nobody_knows_does_no_harm() {
        let printed = read(&[ticket(json!({"lables": ["bug"]}))]);
        assert_eq!(printed.tickets.len(), 1);
        assert_eq!(printed.unknown, BTreeSet::from(["lables".to_owned()]));
    }
}
