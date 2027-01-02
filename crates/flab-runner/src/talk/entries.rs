//! What a person sees of a conversation, one thing after the other: messages, answers, tool calls,
//! requests, and notes from Flab. See `docs/decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new`.
//!
//! This is the only place that makes entries. They follow from `events.jsonl` alone, in its order:
//! a line of `said.jsonl` appears when an event names it. So their numbers are the same however
//! often and in however many steps the files are read.
//!
//! Every text in an entry that isn't Flab's comes from an engine and can say anything.

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::compare::compare;
use super::looked::Looked;
use super::said::{self, Choice, Conversation, Said, What};
use super::state::MAIN;
use crate::agents::{AgentState, Agents, Speaker};
use crate::harness;
use crate::record::{self, EVENTS, Event, Joined};
use crate::{Error, Result, at};

/// The end of an output with at most so many bytes is in the entry. All of it is evidence.
const OUTPUT: usize = 8 * 1024;
/// As much of the output of a command that prepares a copy can be read.
const WHOLE: u64 = 4_000_000;
/// A title is a command or a path, and is shown in full unless it is longer than this.
const TITLE: usize = 4 * 1024;
/// Nobody reads more in one piece. The record has the rest.
const TEXT: usize = 1024 * 1024;
/// How many tool calls of a turn are remembered, for what is still said about one that ended. All of
/// this is saved again with each change, so it has to stay small.
const CALLS: usize = 200;
/// How many questions of a form, and choices of a question, an entry has.
const QUESTIONS: usize = 20;
const CHOICES: usize = 50;
/// What a choice is called.
const NAME: usize = 200;

/// What new events change, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// Entries have the numbers 1, 2, 3 and so on.
    New { n: u64, entry: Map<String, Value> },
    /// At the end of the field `text`, which only grows.
    Add { n: u64, text: String },
    /// These fields have a new value. The others stay.
    Change { n: u64, fields: Map<String, Value> },
}

/// Makes the entries of one conversation. It can be saved, and goes on where it was.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Entries {
    /// How much of `events.jsonl` is in the entries, in bytes.
    pub read: u64,
    /// How many there are.
    pub count: u64,
    id: String,
    /// The folder in which the engine works, to shorten paths.
    folder: String,
    agents: Agents,
    /// What each agent is saying. The next piece belongs to it, unless something came in between.
    texts: Vec<Text>,
    calls: Vec<Call>,
    /// The open requests of agents, by their id.
    asked: Vec<(String, u64)>,
    below: Vec<Below>,
    model: Option<String>,
    /// A line said that the turn ran into a limit, so its end needn't say that it failed.
    #[serde(default)]
    limited: bool,
    /// The step of what prepares the private copy, while it goes on.
    #[serde(default)]
    preparing: Option<Preparing>,
    /// The messages that are on their way into a turn, each with its number.
    #[serde(default)]
    adding: Vec<(String, u32)>,
    /// Those that were added since the latest turn began.
    #[serde(default)]
    added: Vec<Added>,
    /// The message whose turn goes on, and when it was sent.
    #[serde(default)]
    turn: Option<(u64, Timestamp)>,
    /// The entry of the message of each turn.
    #[serde(default)]
    messages: Vec<u64>,
    /// Each time that went back, by its line, with the entry of the first message that it left
    /// behind.
    #[serde(default)]
    backs: Vec<(String, Option<u64>)>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Preparing {
    n: u64,
    at: Timestamp,
    commands: Vec<String>,
    /// The end of what they printed, each under its command.
    output: String,
}

/// A text that can still grow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Text {
    pub n: u64,
    pub agent: String,
    thought: bool,
    /// The engine's name for the message.
    message: Option<String>,
    length: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct Call {
    n: u64,
    /// Two agents can use the same id.
    agent: String,
    id: String,
    at: Timestamp,
    open: bool,
    /// It is an operation of Flab.
    #[serde(default)]
    own: bool,
}

/// A message in the middle of a turn.
#[derive(Debug, Serialize, Deserialize)]
struct Added {
    n: u64,
    message: String,
    became: Joined,
    /// Its turn has ended.
    over: bool,
}

/// An agent that has an entry where it began.
#[derive(Debug, Serialize, Deserialize)]
struct Below {
    n: u64,
    id: String,
    title: Option<String>,
    state: AgentState,
}

/// The steps from one look at the files.
#[derive(Debug)]
pub struct Steps {
    pub steps: Vec<Step>,
    /// There is more to read.
    pub more: bool,
}

impl Entries {
    /// `dir` is the folder of the conversation, as a full path without links.
    pub fn new(dir: &Path) -> Result<Self> {
        let about = Conversation::load(dir)?;
        let folder = about.place.folder(dir);
        Ok(Self {
            id: about.id,
            folder: folder.to_string_lossy().into_owned(),
            ..Self::default()
        })
    }

    /// The texts that can still grow.
    pub fn growing(&self) -> &[Text] {
        &self.texts
    }

    /// Goes on for about `most` bytes, up to the last line that is complete.
    pub fn read(&mut self, dir: &Path, most: u64) -> Result<Steps> {
        let mut out = Steps {
            steps: Vec::new(),
            more: false,
        };
        let path = dir.join(EVENTS);
        let file = match File::open(&path) {
            Ok(file) => file,
            // No runner has begun yet.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(error) => return Err(at(&path)(error)),
        };
        let mut file = BufReader::with_capacity(64 * 1024, file);
        file.seek(SeekFrom::Start(self.read)).map_err(at(&path))?;
        let end = self.read + most;
        // Read only if an event names one of its lines, and after that event: it is there then.
        let mut said: Option<Vec<Said>> = None;
        let mut find = |id: &str| -> Result<Option<Said>> {
            let known = |all: &[Said]| all.iter().find(|one| one.id == id).cloned();
            if let Some(found) = said.as_deref().and_then(known) {
                return Ok(Some(found));
            }
            Ok(known(said.insert(said::load(dir)?)))
        };
        let mut line = Vec::new();
        loop {
            line.clear();
            let length = file.read_until(b'\n', &mut line).map_err(at(&path))?;
            // The rest of it is still on its way.
            if !line.ends_with(b"\n") {
                return Ok(out);
            }
            if let Some((at, event)) = record::parse(&line).next() {
                self.add(at, event, self.read, &mut find, &mut out.steps)?;
            }
            self.read += length as u64;
            if self.read >= end {
                out.more = true;
                return Ok(out);
            }
        }
    }

    fn add(
        &mut self,
        at: Timestamp,
        event: Event,
        line: u64,
        said: &mut impl FnMut(&str) -> Result<Option<Said>>,
        out: &mut Vec<Step>,
    ) -> Result<()> {
        match event {
            Event::SessionOpened { session } => self.agents.open(&session),
            Event::PrepareStarting { command, .. } => self.preparing(at, command, out),
            Event::PrepareFinished {
                command,
                exit_code,
                end,
                ..
            } => self.prepared(line, &command, exit_code, &end, out),
            Event::PrepareFailed { .. } => self.prepare_ended(at, "failed", out),
            Event::PrepareDone { skipped } => {
                self.prepare_ended(at, "completed", out);
                if skipped {
                    self.note(at, "unprepared", json!({}), out);
                }
            }
            Event::MessageSending { message, turn } => {
                let said = said(&message)?;
                self.silence(MAIN);
                // An engine doesn't come back to a call from an earlier turn.
                self.calls.retain(|call| call.open);
                let entry = self.message(&message, turn, said);
                self.added.clear();
                let n = self.begin(at, MAIN, entry, out);
                self.turn = Some((n, at));
                self.messages.push(n);
            }
            Event::BackStarting(going) => {
                let since = going.turn.and_then(|turn| {
                    let at = (turn as usize).checked_sub(1)?;
                    self.messages.get(at).copied()
                });
                self.backs.push((going.said, since));
            }
            // The entries stay, and the page can show which of them are left behind.
            Event::BackDone { said: id, left, .. } => {
                let line = said(&id)?;
                let undone = line.and_then(|line| match line.what {
                    What::Undo { back } => Some(back),
                    _ => None,
                });
                let (what, back) = match &undone {
                    Some(back) => ("undone", back.as_str()),
                    None => ("went_back", id.as_str()),
                };
                let since = self.backs.iter().find(|(one, _)| one == back);
                let about = json!({
                    "back": id, "undoes": undone,
                    "since": since.and_then(|(_, since)| *since), "files_left": left.len(),
                });
                self.note(at, what, about, out);
            }
            Event::BackFailed { said, reason } => {
                let about = json!({"back": said, "text": reason});
                self.note(at, "back_failed", about, out);
            }
            Event::AsideBrought { left } => {
                self.note(at, "aside", json!({"files_left": left.len()}), out);
            }
            Event::AsideFailed { reason, .. } => {
                self.note(at, "aside_failed", json!({"text": reason}), out);
            }
            Event::MessageAdding { message, turn } => self.adding.push((message, turn)),
            Event::MessageAdded {
                message,
                turn,
                became,
                ..
            } => {
                if !self.now_is(&message, became, out) {
                    let said = said(&message)?;
                    self.add_message(at, (&message, turn), became, said, out);
                }
            }
            Event::EngineNotified {
                method,
                params,
                replay: false,
            } => {
                let speaker = self.agents.hear(at, &method, &params);
                self.show_agents(at, out);
                let agent = match speaker {
                    Speaker::Main => MAIN.to_owned(),
                    Speaker::Agent(id) => {
                        self.meet(at, &id, out);
                        id
                    }
                    Speaker::Nobody => return Ok(()),
                };
                if agent == MAIN
                    && let Some((message, became)) = Joined::said_in(&params["update"])
                    && !self.now_is(message, became, out)
                    && let Some((_, turn)) = self.adding.iter().find(|(one, _)| one == message)
                {
                    // The runner says only after this that the engine has it.
                    let (turn, said) = (*turn, said(message)?);
                    self.add_message(at, (message, turn), became, said, out);
                }
                self.add_update(at, &agent, &params["update"], line, out);
            }
            Event::PermissionWaiting { id, request, .. } => {
                let call = &request["toolCall"];
                let mut entry = fields(json!({
                    "type": "permission", "id": id, "state": "open",
                    "title": cut(&self.within(call["title"].as_str().unwrap_or_default()), TITLE),
                    "kind": call["kind"].as_str(),
                }));
                if let Some(command) = call["rawInput"]["command"].as_str() {
                    entry.insert("command".into(), cut(command, TITLE).into());
                }
                self.add_changes(&mut entry, &call["content"], line);
                self.ask(at, id, &request, entry, out);
            }
            Event::FormWaiting { id, request } => {
                let mut entry = fields(json!({
                    "type": "form", "id": id, "state": "open",
                    "title": cut(request["message"].as_str().unwrap_or_default(), TITLE),
                }));
                let questions = questions(&request["requestedSchema"]["properties"]);
                if !questions.is_empty() {
                    entry.insert("questions".into(), questions.into());
                }
                self.ask(at, id, &request, entry, out);
            }
            Event::PermissionAnswering {
                option,
                request: Some(request),
                answer,
            } => {
                let said = answer.as_deref().map(said).transpose()?.flatten();
                let mut entry = Map::new();
                let state = match (&said, option) {
                    (None, None) => "cancelled",
                    (Some(said), _) if is_no(&said.what) => "refused",
                    (_, None) => "refused",
                    (_, Some(_)) => "allowed",
                };
                entry.insert("state".into(), state.into());
                if let Some(said) = said {
                    entry.insert("by".into(), json!(said.by));
                    if let What::Answer {
                        request: first,
                        answer,
                    } = &said.what
                    {
                        entry.insert("answer".into(), json!(answer));
                        if *first != request {
                            // Nobody was asked again.
                            entry.insert("remembered".into(), json!(said.id));
                        }
                    }
                }
                self.answered(&request, entry, out);
            }
            Event::FormAnswering {
                request,
                action,
                answer,
            } => {
                let said = answer.as_deref().map(said).transpose()?.flatten();
                let state = match action.as_str() {
                    "accept" => "answered",
                    "decline" => "skipped",
                    _ => "cancelled",
                };
                let mut entry = fields(json!({"state": state}));
                if let Some(said) = said {
                    entry.insert("by".into(), json!(said.by));
                    if let What::Form {
                        values: Some(values),
                        ..
                    } = said.what
                    {
                        entry.insert("values".into(), values.into());
                    }
                }
                self.answered(&request, entry, out);
            }
            Event::TurnEnded {
                stop_reason, error, ..
            } => {
                self.silence(MAIN);
                // The engine said that the turn is over, because somebody wanted it to be.
                let state = if stop_reason == "cancelled" {
                    "stopped"
                } else {
                    "unknown"
                };
                self.end_calls(Some(MAIN), state, out);
                self.added.iter_mut().for_each(|one| one.over = true);
                self.end_turn(at, out);
                // The rest is what somebody wanted.
                let limited = std::mem::take(&mut self.limited);
                if !limited && !matches!(stop_reason.as_str(), "end_turn" | "cancelled") {
                    let text = error.unwrap_or(stop_reason);
                    self.note(at, "turn_failed", json!({"text": text}), out);
                }
            }
            Event::AgentsSettled { .. } => {
                let lost: Vec<_> = self.agents.in_background().map(str::to_owned).collect();
                for agent in lost {
                    self.agents.lose(&agent);
                }
                self.show_agents(at, out);
            }
            Event::RunnerStarted { .. } => {
                // The runner that ran them went away.
                self.prepare_ended(at, "unknown", out);
                self.lose(at, said, out)?;
            }
            Event::EngineExited { .. } => self.lose(at, said, out)?,
            Event::TurnInterrupted { reason, turn, .. } => {
                self.lose(at, said, out)?;
                self.end_turn(at, out);
                let about = json!({"text": reason, "turn": turn});
                self.note(at, "interrupted", about, out);
            }
            Event::Stopped { stop } => {
                let by = said(&stop)?.and_then(|said| said.by);
                self.note(at, "stopped", json!({"by": by}), out);
            }
            Event::LimitReached { until } => {
                self.note(at, "limit", json!({"until": until}), out);
                self.limited = true;
            }
            Event::ToolsMissing { waited_seconds } => {
                let about = json!({
                    "text": format!("the engine didn't take them within {waited_seconds} seconds"),
                });
                self.note(at, "no_tools", about, out);
            }
            Event::SessionLost { reason, .. } => {
                self.note(at, "session_lost", json!({"text": reason}), out);
            }
            Event::ModelSet { model, .. } => {
                if self.model.is_some() && self.model != model {
                    self.note(at, "model", json!({"text": model}), out);
                }
                self.model = model;
            }
            Event::BranchCreated(branch) => {
                let about = json!({"text": branch.name, "commit": branch.commit});
                self.note(at, "branch", about, out);
            }
            Event::BranchFailed { reason } => {
                self.note(at, "branch_failed", json!({"text": reason}), out);
            }
            _ => {}
        }
        Ok(())
    }

    /// All that prepares the copy is one step.
    fn preparing(&mut self, at: Timestamp, command: String, out: &mut Vec<Step>) {
        if self.preparing.is_none() {
            let entry = json!({
                "type": "tool", "title": "Prepare the copy", "kind": "execute",
                "state": "in_progress",
            });
            let n = self.begin(at, MAIN, fields(entry), out);
            self.preparing = Some(Preparing {
                n,
                at,
                commands: Vec::new(),
                output: String::new(),
            });
        }
        let step = self.preparing.as_mut().expect("it is there");
        step.commands.push(command);
        let all = cut(&step.commands.join("\n"), TITLE);
        let n = step.n;
        let fields = fields(json!({"command": all}));
        out.push(Step::Change { n, fields });
    }

    fn prepared(
        &mut self,
        line: u64,
        command: &str,
        exit_code: Option<i32>,
        end: &str,
        out: &mut Vec<Step>,
    ) {
        let evidence = self.evidence(line, "output.txt");
        let Some(step) = &mut self.preparing else {
            return;
        };
        step.output.push_str("$ ");
        step.output.push_str(command);
        step.output.push('\n');
        step.output.push_str(end);
        if !step.output.ends_with('\n') {
            step.output.push('\n');
        }
        let start = step.output.len().saturating_sub(OUTPUT);
        let start = (start..=step.output.len()).find(|at| step.output.is_char_boundary(*at));
        step.output.drain(..start.unwrap_or_default());
        let mut entry = fields(json!({"output": step.output}));
        if let Some(code) = exit_code.filter(|code| *code != 0) {
            entry.insert("exit".into(), code.into());
        }
        // The record has only the end of it, and its file all.
        if end.len() >= OUTPUT {
            entry.insert("all_output".into(), evidence);
        }
        let n = step.n;
        out.push(Step::Change { n, fields: entry });
    }

    fn prepare_ended(&mut self, at: Timestamp, state: &str, out: &mut Vec<Step>) {
        if let Some(step) = self.preparing.take() {
            let fields = fields(json!({"state": state, "seconds": seconds(step.at, at)}));
            out.push(Step::Change { n: step.n, fields });
        }
    }

    /// What a person wrote, as an entry.
    fn message(&self, message: &str, turn: u32, said: Option<Said>) -> Map<String, Value> {
        let mut entry = fields(json!({"type": "message", "id": message, "turn": turn}));
        if let Some(said) = said {
            entry.insert("said".into(), json!(said.at));
            entry.insert("by".into(), json!(said.by));
            if let What::Message {
                text,
                along,
                pictures,
                ..
            } = said.what
            {
                entry.insert("text".into(), text.into());
                if !pictures.is_empty() {
                    entry.insert("pictures".into(), json!(pictures));
                }
                let cards = along.iter().enumerate().map(|(number, card)| {
                    let mut one = json!({
                        "title": card.title,
                        "about": card.about,
                        "evidence": self.evidence(message, &format!("along-{number}.txt")),
                    });
                    if let Some(comment) = &card.comment {
                        one["comment"] = comment.as_str().into();
                    }
                    one
                });
                let cards: Vec<_> = cards.collect();
                if !cards.is_empty() {
                    entry.insert("along".into(), cards.into());
                }
            }
        }
        entry
    }

    /// A message that was to be added to a turn has an entry once something is known of it. One that
    /// waits has it when it goes out.
    fn add_message(
        &mut self,
        at: Timestamp,
        (message, turn): (&str, u32),
        became: Joined,
        said: Option<Said>,
        out: &mut Vec<Step>,
    ) {
        self.adding.retain(|(one, _)| one != message);
        if became == Joined::Waits {
            return;
        }
        let mut entry = self.message(message, turn, said);
        entry.insert("added".into(), json!(became));
        let n = self.begin(at, MAIN, entry, out);
        self.added.push(Added {
            n,
            message: message.to_owned(),
            became,
            over: self.turn.is_none(),
        });
        self.now_is(message, became, out);
    }

    /// Says what is now known of a message that has such an entry. What the model says after it got
    /// the message is another entry, and what it says until then isn't torn apart.
    fn now_is(&mut self, message: &str, became: Joined, out: &mut Vec<Step>) -> bool {
        let mut all = self.added.iter_mut();
        let Some(one) = all.find(|one| one.message == message) else {
            return false;
        };
        let became = became.after(Some(one.became));
        if became != one.became {
            one.became = became;
            let fields = fields(json!({"added": became}));
            out.push(Step::Change { n: one.n, fields });
        }
        if matches!(became, Joined::Read | Joined::Next) {
            self.silence(MAIN);
        }
        true
    }

    /// Begins an entry, and returns its number.
    fn begin(
        &mut self,
        at: Timestamp,
        agent: &str,
        more: Map<String, Value>,
        out: &mut Vec<Step>,
    ) -> u64 {
        self.count += 1;
        let n = self.count;
        let mut entry = fields(json!({"n": n, "at": at, "agent": agent}));
        entry.extend(more);
        out.push(Step::New { n, entry });
        n
    }

    /// Says with the message that began the turn how long it took, and so that it is over. One that
    /// was added has no time of its own, also if it got an answer of its own.
    fn end_turn(&mut self, at: Timestamp, out: &mut Vec<Step>) {
        if let Some((n, began)) = self.turn.take() {
            let fields = fields(json!({"seconds": seconds(began, at)}));
            out.push(Step::Change { n, fields });
        }
    }

    /// Something that Flab says. `what` is for programs.
    fn note(&mut self, at: Timestamp, what: &str, about: Value, out: &mut Vec<Step>) {
        self.silence(MAIN);
        let mut entry = fields(json!({"type": "note", "what": what}));
        entry.extend(fields(about));
        self.begin(at, MAIN, entry, out);
    }

    /// What this agent says next is another entry.
    fn silence(&mut self, agent: &str) {
        self.texts.retain(|text| text.agent != agent);
    }

    fn add_update(
        &mut self,
        at: Timestamp,
        agent: &str,
        update: &Value,
        line: u64,
        out: &mut Vec<Step>,
    ) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => self.add_text(at, agent, false, update, out),
            Some("agent_thought_chunk") => self.add_text(at, agent, true, update, out),
            Some(kind @ ("tool_call" | "tool_call_update")) => {
                let is_new = kind == "tool_call";
                self.add_call(at, agent, is_new, update, line, out);
            }
            Some("compaction_update") if harness::is_summary(update) => {
                self.silence(agent);
                let note = fields(json!({"type": "note", "what": "summary"}));
                self.begin(at, agent, note, out);
            }
            _ => {}
        }
    }

    fn add_text(
        &mut self,
        at: Timestamp,
        agent: &str,
        thought: bool,
        update: &Value,
        out: &mut Vec<Step>,
    ) {
        let text = words(&update["content"]);
        if text.is_empty() {
            return;
        }
        let message = update["messageId"].as_str();
        let mut texts = self.texts.iter_mut();
        let open = texts.find(|text| text.agent == agent).filter(|open| {
            // An engine that gives no names writes one message after the other.
            let same = message.is_none() || message == open.message.as_deref();
            open.thought == thought && same
        });
        if let Some(open) = open {
            if open.length >= TEXT {
                return;
            }
            open.length += text.len();
            let n = open.n;
            out.push(Step::Add { n, text });
            if open.length >= TEXT {
                let fields = fields(json!({"cut": true}));
                out.push(Step::Change { n, fields });
            }
            return;
        }
        self.silence(agent);
        let kind = if thought { "thought" } else { "answer" };
        let n = self.begin(at, agent, fields(json!({"type": kind, "text": ""})), out);
        self.texts.push(Text {
            n,
            agent: agent.to_owned(),
            thought,
            message: message.map(str::to_owned),
            length: text.len(),
        });
        out.push(Step::Add { n, text });
    }

    /// Updates carry only what changed, but a new `content` replaces all of the old one.
    fn add_call(
        &mut self,
        at: Timestamp,
        agent: &str,
        is_new: bool,
        update: &Value,
        line: u64,
        out: &mut Vec<Step>,
    ) {
        let Some(id) = update["toolCallId"].as_str() else {
            return;
        };
        let same = |call: &Call| call.agent == agent && call.id == id;
        // The latest one, because an engine can use an id again.
        let known = self.calls.iter().rposition(same).filter(|_| !is_new);
        let mut entry = Map::new();
        if let Some(title) = update["title"].as_str() {
            entry.insert("title".into(), cut(&self.within(title), TITLE).into());
        }
        // What it does exactly, where the title is the engine's words for it.
        if let Some(command) = update["rawInput"]["command"].as_str() {
            entry.insert("command".into(), cut(command, TITLE).into());
        }
        if let Some(path) = update["locations"][0]["path"].as_str() {
            entry.insert("path".into(), cut(self.short(path), TITLE).into());
        }
        if let Some(kind) = update["kind"].as_str() {
            entry.insert("kind".into(), cut(kind, 40).into());
        }
        let names = [&update["name"], &update["title"]];
        let own = names
            .into_iter()
            .find_map(|name| own_operation(name.as_str()?))
            .or_else(|| operation_in(update["rawInput"]["code"].as_str()?));
        if let Some(operation) = own {
            entry.insert("operation".into(), cut(operation, 40).into());
        }
        let is_own = own.is_some() || known.is_some_and(|index| self.calls[index].own);
        if is_own {
            let input = &update["rawInput"];
            let about = ["title", "name", "path"]
                .iter()
                .find_map(|name| input[name].as_str());
            if let Some(about) = about {
                entry.insert("about".into(), cut(about, 200).into());
            }
        }
        let status = update["status"].as_str().map(|status| cut(status, 40));
        if let Some(status) = &status {
            entry.insert("state".into(), status.as_str().into());
        }
        let result = &update["rawOutput"];
        if let Some(code) = result["metadata"]["exit"].as_i64() {
            entry.insert("exit".into(), code.into());
        }
        if let Some(output) = output_of(update).filter(|output| !output.is_empty()) {
            let start = output.len().saturating_sub(OUTPUT);
            let start = (start..=output.len()).find(|at| output.is_char_boundary(*at));
            let end = &output[start.unwrap_or_default()..];
            entry.insert("output".into(), end.into());
            if is_own {
                entry.insert("bytes".into(), output.len().into());
            }
            // Also if a script of the engine called Flab. Only a picture that Flab took can be read.
            if let Some(looked) = Looked::read(&output) {
                entry.insert("picture".into(), looked.shown());
            }
            // `null` takes away what an earlier update said.
            let all = (end.len() < output.len()).then(|| self.evidence(line, "output.txt"));
            entry.insert("all_output".into(), json!(all));
        }
        self.add_changes(&mut entry, &update["content"], line);

        let open = !matches!(status.as_deref(), Some("completed" | "failed"));
        let index = match known {
            Some(index) => index,
            None => {
                self.silence(agent);
                let mut whole = fields(json!({"type": "tool", "title": id, "state": "pending"}));
                whole.extend(std::mem::take(&mut entry));
                whole["title"] = cut(whole["title"].as_str().unwrap_or(id), TITLE).into();
                let n = self.begin(at, agent, whole, out);
                if self.calls.len() >= CALLS {
                    self.calls.retain(|call| call.open);
                }
                self.calls.push(Call {
                    n,
                    agent: agent.to_owned(),
                    id: id.to_owned(),
                    at,
                    open: true,
                    own: own.is_some(),
                });
                self.calls.len() - 1
            }
        };
        let call = &mut self.calls[index];
        if status.is_some() {
            if call.open && !open {
                entry.insert("seconds".into(), seconds(call.at, at));
            }
            call.open = open;
        }
        call.own |= own.is_some();
        if !entry.is_empty() {
            let n = call.n;
            out.push(Step::Change { n, fields: entry });
        }
    }

    /// The files that a tool changes, if the engine says so. The change itself is evidence.
    fn add_changes(&self, entry: &mut Map<String, Value>, content: &Value, line: u64) {
        let Some(content) = content.as_array() else {
            return;
        };
        let changes = content.iter().enumerate().filter_map(|(number, one)| {
            let (path, old, new) = diff_of(one)?;
            let (added, removed) = compare(old, new).count();
            let mut change = json!({
                "path": cut(self.short(path), TITLE), "added": added, "removed": removed,
                "evidence": self.evidence(line, &format!("change-{number}.diff")),
            });
            if old.is_none() {
                change["new"] = true.into();
            }
            Some(change)
        });
        let changes: Vec<_> = changes.collect();
        if !changes.is_empty() {
            entry.insert("changes".into(), changes.into());
        }
    }

    /// From the folder in which the engine works, if it is in there.
    fn short<'a>(&self, path: &'a str) -> &'a str {
        let rest = path.strip_prefix(self.folder.as_str());
        let rest = rest.and_then(|rest| rest.strip_prefix('/'));
        rest.filter(|rest| !rest.is_empty()).unwrap_or(path)
    }

    /// A title with the paths of files in the folder as they are from there.
    fn within<'a>(&self, title: &'a str) -> Cow<'a, str> {
        if self.folder.is_empty() || !title.contains(&self.folder) {
            return title.into();
        }
        title.replace(&format!("{}/", self.folder), "").into()
    }

    /// Its id says where it is in the record: see [`evidence`].
    fn evidence(&self, line: impl std::fmt::Display, name: &str) -> Value {
        json!({
            "connection": "local", "kind": "flab/evidence", "id": format!("{}/{line}/{name}", self.id),
        })
    }

    fn ask(
        &mut self,
        at: Timestamp,
        id: String,
        request: &Value,
        entry: Map<String, Value>,
        out: &mut Vec<Step>,
    ) {
        let speaker = self.agents.asks(at, request);
        self.show_agents(at, out);
        let agent = match speaker {
            Speaker::Agent(id) => {
                self.meet(at, &id, out);
                id
            }
            Speaker::Main | Speaker::Nobody => MAIN.to_owned(),
        };
        self.silence(&agent);
        let n = self.begin(at, &agent, entry, out);
        self.asked.push((id, n));
    }

    fn answered(&mut self, request: &str, fields: Map<String, Value>, out: &mut Vec<Step>) {
        if let Some(index) = self.asked.iter().position(|(id, _)| id == request) {
            let (_, n) = self.asked.remove(index);
            out.push(Step::Change { n, fields });
        }
    }

    /// The engine is gone, or whoever held it. Nobody will see how these end.
    fn lose(
        &mut self,
        at: Timestamp,
        said: &mut impl FnMut(&str) -> Result<Option<Said>>,
        out: &mut Vec<Step>,
    ) -> Result<()> {
        self.texts.clear();
        for (message, turn) in std::mem::take(&mut self.adding) {
            let said = said(&message)?;
            self.add_message(at, (&message, turn), Joined::Unsure, said, out);
        }
        for one in &mut self.added {
            if one.became == Joined::Added && !std::mem::replace(&mut one.over, true) {
                one.became = Joined::Unsure;
                let fields = fields(json!({"added": one.became}));
                out.push(Step::Change { n: one.n, fields });
            }
        }
        self.end_calls(None, "unknown", out);
        for (_, n) in std::mem::take(&mut self.asked) {
            let fields = fields(json!({"state": "lost"}));
            out.push(Step::Change { n, fields });
        }
        self.agents.lose_all();
        self.show_agents(at, out);
        Ok(())
    }

    /// Of one agent, or of all. If the engine still says something about one, that counts.
    fn end_calls(&mut self, agent: Option<&str>, state: &str, out: &mut Vec<Step>) {
        for call in &mut self.calls {
            if call.open && agent.is_none_or(|agent| call.agent == agent) {
                call.open = false;
                let fields = fields(json!({"state": state}));
                out.push(Step::Change { n: call.n, fields });
            }
        }
    }

    /// Each agent below the main one has an entry among those of the one that started it.
    fn show_agents(&mut self, at: Timestamp, out: &mut Vec<Step>) {
        let mut new = Vec::new();
        for agent in self.agents.list() {
            let Some(below) = self.below.iter_mut().find(|below| below.id == agent.id) else {
                new.push(agent.clone());
                continue;
            };
            if below.state == agent.state && below.title == agent.title {
                continue;
            }
            below.state = agent.state;
            below.title.clone_from(&agent.title);
            let took = agent.ended.map(|ended| seconds(agent.started, ended));
            let fields = json!({"title": agent.title, "state": agent.state, "seconds": took});
            out.push(Step::Change {
                n: below.n,
                fields: fields.as_object().cloned().unwrap_or_default(),
            });
        }
        for agent in new {
            let parent = agent.parent.as_deref().unwrap_or(MAIN);
            self.add_below(at, parent, &agent.id, agent.title.clone(), agent.state, out);
        }
    }

    /// An agent that nobody announced speaks. Without an entry, nobody could find its words.
    fn meet(&mut self, at: Timestamp, id: &str, out: &mut Vec<Step>) {
        if !self.below.iter().any(|below| below.id == id) {
            self.add_below(at, MAIN, id, None, AgentState::Unknown, out);
        }
    }

    fn add_below(
        &mut self,
        at: Timestamp,
        parent: &str,
        id: &str,
        title: Option<String>,
        state: AgentState,
        out: &mut Vec<Step>,
    ) {
        self.silence(parent);
        let entry = json!({"type": "agent", "id": id, "title": title, "state": state});
        let n = self.begin(at, parent, fields(entry), out);
        let id = id.to_owned();
        self.below.push(Below {
            n,
            id,
            title,
            state,
        });
    }
}

impl Text {
    /// In bytes.
    pub fn length(&self) -> usize {
        self.length
    }
}

/// Puts new values into an entry. `null` takes a field away.
pub fn change(entry: &mut Map<String, Value>, fields: Map<String, Value>) {
    for (name, value) in fields {
        if value.is_null() {
            entry.remove(&name);
        } else {
            entry.insert(name, value);
        }
    }
}

/// Without what isn't known.
fn fields(value: Value) -> Map<String, Value> {
    let mut fields = match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    fields.retain(|_, value| !value.is_null());
    fields
}

fn is_no(what: &What) -> bool {
    matches!(
        what,
        What::Answer {
            answer: Choice::No,
            ..
        }
    )
}

/// What a form asks, in its order, so that an answer can stand next to its question. The engine has
/// the words, and what it offers is here only if a person saw another name for it.
fn questions(properties: &Value) -> Vec<Value> {
    let Some(properties) = properties.as_object() else {
        return Vec::new();
    };
    let text = |value: &Value| {
        let text = value.as_str().filter(|text| !text.trim().is_empty());
        text.map(|text| cut(text, TITLE))
    };
    // A field for an answer in one's own words stands after the one that it belongs to.
    let own = |name: &str| {
        let is_own = |(other, field): &(&String, &Value)| {
            field["_meta"]["flab/own_words"] == name
                || other.strip_suffix("_custom") == Some(name) && choices(field).is_none()
        };
        properties.iter().find(is_own).map(|(name, _)| name)
    };
    let owned: Vec<_> = properties
        .iter()
        .filter(|(_, field)| choices(field).is_some())
        .filter_map(|(name, _)| own(name))
        .collect();
    let asked = properties.iter().filter(|(name, _)| !owned.contains(name));
    let questions = asked.take(QUESTIONS).map(|(name, field)| {
        let choices = choices(field);
        let own = choices.and_then(|_| own(name));
        let named: Vec<_> = choices
            .into_iter()
            .flatten()
            .take(CHOICES)
            .filter_map(|choice| {
                let value = choice["const"].as_str()?;
                let title = text(&choice["title"])?;
                let same = title
                    .strip_prefix(value)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(": "));
                (!same).then(|| json!({"value": cut(value, NAME), "title": cut(&title, NAME)}))
            })
            .collect();
        let question = text(&field["description"]).or_else(|| text(&field["title"]));
        Value::Object(fields(json!({
            "name": name, "own": own,
            "question": question.unwrap_or_else(|| cut(name, TITLE)),
            "choices": (!named.is_empty()).then_some(named),
        })))
    });
    questions.collect()
}

fn choices(field: &Value) -> Option<&Vec<Value>> {
    let items = &field["items"];
    let forms = [
        &field["oneOf"],
        &field["enum"],
        &items["anyOf"],
        &items["enum"],
    ];
    forms.into_iter().find_map(Value::as_array)
}

fn seconds(start: Timestamp, end: Timestamp) -> Value {
    let seconds = end.duration_since(start).as_secs_f64().max(0.0);
    json!((seconds * 10.0).round() / 10.0)
}

/// The operation of Flab, if this names one as an engine does. The names that engines give them say
/// nothing to a person.
fn own_operation(name: &str) -> Option<&str> {
    let operation = harness::tool_of(name, "flab")?;
    let is_name = |c: char| c.is_ascii_lowercase() || c == '_';
    (!operation.is_empty() && operation.chars().all(is_name)).then_some(operation)
}

/// The same in the script with which OpenCode 2.6 calls an operation. Only if it does nothing else, so
/// that the words of the operation never hide something.
fn operation_in(script: &str) -> Option<&str> {
    let call = script.trim().trim_end_matches(';').strip_suffix(')')?;
    let call = call.strip_prefix("return ").unwrap_or(call);
    let call = call.strip_prefix("await ").unwrap_or(call);
    let (name, arguments) = call.strip_prefix("tools.")?.split_once('(')?;
    let (server, operation) = name.split_once('.')?;
    let only_values = !arguments.contains(['(', ')', '`', ';']);
    (server == "flab" && only_values).then_some(())?;
    let is_name = |c: char| c.is_ascii_lowercase() || c == '_';
    (!operation.is_empty() && operation.chars().all(is_name)).then_some(operation)
}

/// At most so many bytes, with a sign that something is missing.
fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let end = (0..=most).rev().find(|end| text.is_char_boundary(*end));
    format!("{}…", &text[..end.unwrap_or_default()])
}

/// A part of a message as text. Flab doesn't show pictures and sounds yet.
fn words(content: &Value) -> String {
    let text = |name: &str| content[name].as_str().unwrap_or_default().to_owned();
    match content["type"].as_str() {
        Some("text") => text("text"),
        Some("resource_link") => text("uri"),
        Some(kind) => format!("[{}]", cut(kind, 40)),
        None => String::new(),
    }
}

/// What a tool printed or returned, as far as an update says it.
fn output_of(update: &Value) -> Option<String> {
    let texts = update["content"].as_array().map(|content| {
        let texts = content.iter().filter(|one| one["type"] == "content");
        let texts = texts.map(|one| words(&one["content"]));
        texts.collect::<Vec<_>>().join("\n")
    });
    let raw = || update["rawOutput"]["output"].as_str().map(str::to_owned);
    texts.filter(|text| !text.is_empty()).or_else(raw)
}

fn diff_of(content: &Value) -> Option<(&str, Option<&str>, &str)> {
    if content["type"] != "diff" {
        return None;
    }
    let text = |name: &str| content[name].as_str();
    Some((text("path")?, text("oldText"), text("newText")?))
}

/// Something that is too long for an entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Long {
    /// A patch.
    Change(String),
    Text {
        name: String,
        text: String,
    },
}

/// Finds it by the end of its id: the first byte of a line in the record or the id of a message,
/// and a name. Both can come from anywhere. None of it is used as a path.
pub fn evidence(dir: &Path, place: &str, name: &str) -> Result<Long> {
    let missing = || Error::Invalid(format!("there is no {place}/{name} in this conversation"));
    let number = |start: &str, end: &str| -> Option<usize> {
        let number = name.strip_prefix(start)?.strip_suffix(end)?;
        number.parse().ok()
    };
    if (place, name) == ("copy", "removed.diff") {
        let path = dir.join(super::KEPT_DIFF);
        let file = std::fs::symlink_metadata(&path);
        if !file.is_ok_and(|about| about.is_file()) {
            return Err(missing());
        }
        let patch = std::fs::read(&path).map_err(at(&path))?;
        return Ok(Long::Change(String::from_utf8_lossy(&patch).into_owned()));
    }
    if place == "changes" {
        if name.ends_with(".txt") {
            let (name, text) = super::turns::text_now(dir, name)?;
            return Ok(Long::Text { name, text });
        }
        return super::turns::patch_now(dir, name).map(Long::Change);
    }
    if let Some(number) = number("along-", ".txt") {
        let said = said::load(dir)?;
        let said = said.into_iter().find(|said| said.id == place);
        let Some(What::Message { mut along, .. }) = said.map(|said| said.what) else {
            return Err(missing());
        };
        if number >= along.len() {
            return Err(missing());
        }
        let card = along.swap_remove(number);
        return Ok(Long::Text {
            name: card.title,
            text: card.text,
        });
    }
    let line = place.parse().ok().and_then(|start| line_at(dir, start));
    let (_, event) = line
        .and_then(|line| record::parse(&line).next())
        .ok_or_else(missing)?;
    let part = match event {
        Event::PrepareFinished { output, .. } if name == "output.txt" => {
            // A name that Flab made, in the folder of the conversation.
            let path = dir.join(output);
            let file = std::fs::symlink_metadata(&path);
            if !file.is_ok_and(|about| about.is_file()) {
                return Err(missing());
            }
            let mut all = Vec::new();
            let file = File::open(&path).map_err(at(&path))?;
            file.take(WHOLE).read_to_end(&mut all).map_err(at(&path))?;
            let text = String::from_utf8_lossy(&all).into_owned();
            let name = "output".to_owned();
            return Ok(Long::Text { name, text });
        }
        Event::EngineNotified { mut params, .. } => params["update"].take(),
        Event::PermissionWaiting { mut request, .. } => request["toolCall"].take(),
        _ => return Err(missing()),
    };
    if name == "output.txt" {
        let text = output_of(&part).ok_or_else(missing)?;
        let name = "output".to_owned();
        return Ok(Long::Text { name, text });
    }
    let number = number("change-", ".diff").ok_or_else(missing)?;
    let (path, old, new) = diff_of(&part["content"][number]).ok_or_else(missing)?;
    let about = Entries::new(dir)?;
    Ok(Long::Change(compare(old, new).patch(about.short(path))))
}

/// The line that begins at this byte, if one does.
fn line_at(dir: &Path, start: u64) -> Option<Vec<u8>> {
    let mut file = File::open(dir.join(EVENTS)).ok()?;
    if start > 0 {
        file.seek(SeekFrom::Start(start - 1)).ok()?;
        let mut before = [0];
        file.read_exact(&mut before).ok()?;
        if before != *b"\n" {
            return None;
        }
    }
    let mut line = Vec::new();
    BufReader::new(file).read_until(b'\n', &mut line).ok()?;
    line.ends_with(b"\n").then_some(line)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::asker::Asker;

    /// A conversation whose record the test writes.
    struct Written {
        dir: tempfile::TempDir,
    }

    impl Written {
        fn new(events: &[Value]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let about = json!({
                "id": "c1", "at": "2026-12-24T10:00:00Z", "place": {"type": "folder", "path": "/shop"},
                "engine": {"name": "x", "command": ["x"]},
            });
            fs::write(dir.path().join("conversation.json"), about.to_string()).unwrap();
            let said = [
                json!({"type": "message", "id": "m1", "text": "Why?",
                    "along": [{"title": "Run 12", "text": "It failed"}]}),
                json!({"type": "answer", "id": "a1", "request": "r1", "answer": "conversation"}),
                json!({"type": "form", "id": "a2", "request": "r3", "values": {"way": "up"}}),
                json!({"type": "stop", "id": "s1", "turn": 1}),
            ];
            let said = said.map(|mut line| {
                line["at"] = "2026-12-24T10:00:00Z".into();
                line["by"] = json!(Asker::page(None));
                line.to_string() + "\n"
            });
            fs::write(dir.path().join("said.jsonl"), said.concat()).unwrap();
            let written = Self { dir };
            written.record(events);
            written
        }

        fn record(&self, events: &[Value]) {
            let lines = events.iter().enumerate().map(|(number, event)| {
                let mut event = event.clone();
                event["at"] = format!("2026-12-24T10:00:{number:02}Z").into();
                event.to_string() + "\n"
            });
            let all = lines.collect::<String>();
            fs::write(self.dir.path().join(EVENTS), all).unwrap();
        }

        fn read(&self) -> Vec<Value> {
            let mut store = Vec::new();
            let mut entries = Entries::new(self.dir.path()).unwrap();
            take(&mut store, entries.read(self.dir.path(), 1 << 30).unwrap());
            store
        }
    }

    fn take(store: &mut Vec<Value>, steps: Steps) {
        for step in steps.steps {
            match step {
                Step::New { n, entry } => {
                    store.push(Value::Object(entry));
                    assert_eq!(n as usize, store.len());
                }
                Step::Add { n, text } => {
                    let entry = &mut store[n as usize - 1]["text"];
                    *entry = (entry.as_str().unwrap().to_owned() + &text).into();
                }
                Step::Change { n, fields } => {
                    change(store[n as usize - 1].as_object_mut().unwrap(), fields);
                }
            }
        }
    }

    fn update(session: &str, update: Value) -> Value {
        json!({
            "type": "engine.notified", "method": "session/update",
            "params": {"sessionId": session, "update": update},
        })
    }

    fn piece(text: &str) -> Value {
        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
    }

    fn says(text: &str) -> Value {
        update("s", piece(text))
    }

    fn call(more: Value) -> Value {
        let mut call = json!({"sessionUpdate": "tool_call_update", "toolCallId": "t1"});
        let object = call.as_object_mut().unwrap();
        object.extend(more.as_object().unwrap().clone());
        update("s", call)
    }

    fn whole() -> Vec<Value> {
        let diff = json!({"type": "diff", "path": "/shop/src/a.rs", "oldText": "a\nb\n", "newText": "a\nc\nd\n"});
        let mut replayed = says("from before");
        replayed["replay"] = true.into();
        vec![
            json!({"type": "runner.started", "runner_pid": 1}),
            json!({"type": "session.opened", "session": "s"}),
            json!({"type": "model.set", "model": "one"}),
            json!({"type": "message.sending", "message": "m1", "turn": 1}),
            replayed,
            update(
                "s",
                json!({"sessionUpdate": "agent_thought_chunk", "content": {"type": "text", "text": "Hm."}}),
            ),
            says("I ünder"),
            says("stand."),
            call(
                json!({"sessionUpdate": "tool_call", "title": "shell", "kind": "execute", "status": "pending"}),
            ),
            json!({"type": "permission.waiting", "id": "r1", "request": {
                "sessionId": "s", "toolCall": {"toolCallId": "t1", "title": "ls", "kind": "execute", "content": [diff]}}}),
            json!({"type": "permission.answering", "request": "r1", "option": "once", "answer": "a1"}),
            call(json!({"title": "ls", "status": "in_progress"})),
            call(
                json!({"status": "completed", "rawOutput": {"output": "x".repeat(9000), "metadata": {"exit": 2}}}),
            ),
            // The same id again is another call.
            call(
                json!({"sessionUpdate": "tool_call", "title": "edit", "kind": "edit", "content": [diff]}),
            ),
            says("Look."),
            json!({"type": "permission.waiting", "id": "r2", "request": {
                "sessionId": "s", "toolCall": {"toolCallId": "t2", "title": "ls", "kind": "execute"}}}),
            json!({"type": "permission.answering", "request": "r2", "option": "once", "answer": "a1"}),
            json!({"type": "form.waiting", "id": "r3", "request": {
                "sessionId": "s", "message": "Which way?", "requestedSchema": {"type": "object", "properties": {
                    "way": {"type": "string", "title": "Way", "description": "Up or down?"}}}}}),
            json!({"type": "form.answering", "request": "r3", "action": "accept", "answer": "a2"}),
            json!({"type": "permission.waiting", "id": "r4", "request": {
                "sessionId": "s", "toolCall": {"toolCallId": "t3", "title": "rm", "kind": "execute"}}}),
            json!({"type": "permission.answering", "request": "r4", "option": null}),
            json!({"type": "turn.ended", "stop_reason": "cancelled", "turn": 1}),
            json!({"type": "stopped", "stop": "s1"}),
            json!({"type": "model.set", "model": "two"}),
            json!({"type": "from.a.newer.flab", "x": 1}),
        ]
    }

    #[test]
    fn a_script_that_only_calls_flab_is_that_operation() {
        for (script, operation) in [
            (
                "return await tools.flab.look_at_page({path: '/a?b=2'})",
                Some("look_at_page"),
            ),
            ("await tools.flab.read_notes({});\n", Some("read_notes")),
            ("return await tools.other.look_at_page({})", None),
            (
                "return await tools.flab.read_notes(await tools.other.drop({}))",
                None,
            ),
            ("return tools.flab.read_notes({a: `${tools.other}`})", None),
            (
                "await tools.other.drop({}); return await tools.flab.read_notes({})",
                None,
            ),
            ("return 1", None),
        ] {
            assert_eq!(operation_in(script), operation, "{script}");
        }
    }

    #[test]
    fn a_call_to_flab_says_which_operation_it_is_and_what_it_is_about() {
        for name in [
            "mcp__flab__show_tool",
            "mcp__flab_cadf1b27__show_tool",
            "flab_show_tool",
        ] {
            let written = Written::new(&[
                json!({"type": "session.opened", "session": "s"}),
                call(
                    json!({"sessionUpdate": "tool_call", "name": name, "title": name, "status": "pending"}),
                ),
                call(
                    json!({"rawInput": {"name": "cost-by-run", "files": {}}, "status": "in_progress"}),
                ),
                call(json!({"status": "completed", "rawOutput": {"output": "It works."}})),
                call(
                    json!({"sessionUpdate": "tool_call", "name": "flab_team_find", "title": "find"}),
                ),
                call(
                    json!({"sessionUpdate": "tool_call", "name": "mcp__other__show_tool", "title": "x"}),
                ),
            ]);
            let [own, similar, other] = &written.read()[..] else {
                panic!("three entries");
            };
            assert_eq!(
                (&own["operation"], &own["about"], &own["bytes"]),
                (&json!("show_tool"), &json!("cost-by-run"), &json!(9))
            );
            assert_eq!(similar["operation"], "team_find");
            assert_eq!(other["operation"], Value::Null);
        }
    }

    #[test]
    fn a_tool_call_says_the_command_and_the_file_next_to_the_words_of_the_engine() {
        let test = json!({"command": "cargo test\n--all"});
        let written = Written::new(&[
            json!({"type": "session.opened", "session": "s"}),
            call(json!({
                "sessionUpdate": "tool_call", "title": "Run the tests", "kind": "execute", "rawInput": test,
            })),
            call(json!({
                "sessionUpdate": "tool_call", "title": "Read /shop/src/a.rs, not /shopping", "kind": "read",
                "locations": [{"path": "/shop/src/a.rs"}],
            })),
            json!({"type": "permission.waiting", "id": "r1", "request": {"sessionId": "s", "toolCall": {
                "toolCallId": "t2", "title": "Run the tests", "kind": "execute", "rawInput": test}}}),
        ]);
        let [ran, read, asked] = &written.read()[..] else {
            panic!("three entries");
        };
        assert_eq!(ran["title"], "Run the tests");
        assert_eq!(ran["command"], "cargo test\n--all");
        assert_eq!(asked["command"], "cargo test\n--all");
        assert_eq!(read["title"], "Read src/a.rs, not /shopping");
        assert_eq!(
            (&read["path"], &read["command"]),
            (&json!("src/a.rs"), &Value::Null)
        );
    }

    #[test]
    fn everything_that_a_person_sees_is_an_entry() {
        let written = Written::new(&whole());
        let entries = written.read();
        let kinds = entries.iter().map(|one| one["type"].as_str().unwrap());
        let kinds: Vec<_> = kinds.collect();
        let expected = "message thought answer tool permission tool answer permission form permission note note";
        assert_eq!(kinds.join(" "), expected);

        let by = json!({"who": "person", "through": "page"});
        let evidence = |id: &str| json!({"connection": "local", "kind": "flab/evidence", "id": id});
        assert_eq!(
            entries[0],
            json!({
                "n": 1, "at": "2026-12-24T10:00:03Z", "agent": "main", "type": "message", "id": "m1",
                "turn": 1, "said": "2026-12-24T10:00:00Z", "by": by, "text": "Why?",
                // Its turn is over.
                "seconds": 18.0,
                "along": [{"title": "Run 12", "about": null, "evidence": evidence("c1/m1/along-0.txt")}],
            })
        );
        assert_eq!(entries[2]["text"], "I ünderstand.");
        let first = &entries[3];
        assert_eq!((&first["title"], &first["exit"]), (&json!("ls"), &json!(2)));
        assert_eq!(
            (&first["state"], &first["seconds"]),
            (&json!("completed"), &json!(4.0))
        );
        assert_eq!(first["output"].as_str().unwrap().len(), OUTPUT);
        let asked = &entries[4];
        assert_eq!((&asked["state"], &asked["by"]), (&json!("allowed"), &by));
        assert_eq!(asked["answer"], "conversation");
        assert_eq!(asked["remembered"], Value::Null);
        // Its end was never seen.
        let second = &entries[5];
        assert_eq!(
            (&second["title"], &second["state"]),
            (&json!("edit"), &json!("stopped"))
        );
        let changes = &second["changes"][0];
        assert_eq!(changes["path"], "src/a.rs");
        assert_eq!(
            (&changes["added"], &changes["removed"]),
            (&json!(2), &json!(1))
        );
        assert_eq!(entries[7]["remembered"], "a1");
        assert_eq!(
            (&entries[8]["state"], &entries[8]["values"]),
            (&json!("answered"), &json!({"way": "up"}))
        );
        assert_eq!(
            entries[8]["questions"],
            json!([{"name": "way", "question": "Up or down?"}])
        );
        assert_eq!(entries[9]["state"], "cancelled");
        assert_eq!(
            (&entries[10]["what"], &entries[10]["by"]),
            (&json!("stopped"), &by)
        );
        assert_eq!(
            (&entries[11]["what"], &entries[11]["text"]),
            (&json!("model"), &json!("two"))
        );

        let long = |reference: &Value| {
            let id = reference["id"].as_str().unwrap();
            let parts: Vec<_> = id.split('/').collect();
            super::evidence(written.dir.path(), parts[1], parts[2]).unwrap()
        };
        let text = |name: &str, text: &str| Long::Text {
            name: name.into(),
            text: text.into(),
        };
        assert_eq!(
            long(&entries[0]["along"][0]["evidence"]),
            text("Run 12", "It failed")
        );
        assert_eq!(
            long(&first["all_output"]),
            text("output", &"x".repeat(9000))
        );
        let patch = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n\
                     @@ -1,2 +1,3 @@\n a\n-b\n+c\n+d\n";
        assert_eq!(long(&changes["evidence"]), Long::Change(patch.into()));
        assert_eq!(
            long(&asked["changes"][0]["evidence"]),
            Long::Change(patch.into())
        );
        for (place, name) in [
            ("1", "change-0.diff"),
            ("0", "change-0.diff"),
            ("99999999", "output.txt"),
            ("-1", "output.txt"),
            ("m1", "along-1.txt"),
            ("a1", "along-0.txt"),
            ("..", ".."),
            ("0", "../../../etc/passwd"),
        ] {
            let missing = super::evidence(written.dir.path(), place, name);
            assert!(matches!(missing, Err(Error::Invalid(_))), "{place}/{name}");
        }
    }

    #[test]
    fn a_summary_and_a_limit_are_a_line_each() {
        let summary = |status: &str| {
            let more = json!({"sessionUpdate": "compaction_update", "compactionId": "c",
                "status": status});
            update("s", more)
        };
        let ended = |turn: u32| {
            json!({"type": "turn.ended", "stop_reason": "error", "error": "Try again later.",
                "turn": turn})
        };
        let events = [
            json!({"type": "session.opened", "session": "s"}),
            json!({"type": "message.sending", "message": "m1", "turn": 1}),
            says("Before"),
            summary("in_progress"),
            summary("failed"),
            summary("completed"),
            says("After"),
            json!({"type": "limit.reached", "until": "2026-12-24T15:00:00Z"}),
            ended(1),
            // The next turn fails as any other does.
            json!({"type": "message.sending", "message": "m1", "turn": 2}),
            ended(2),
            json!({"type": "message.sending", "message": "m1", "turn": 3}),
            json!({"type": "limit.reached"}),
            ended(3),
        ];
        let entries = Written::new(&events).read();
        let lines: Vec<_> = entries
            .iter()
            .filter(|one| one["type"] != "message")
            .map(|one| {
                let words = ["what", "text", "until"];
                let found = words.iter().find_map(|word| one.get(*word)?.as_str());
                (one["type"].as_str().unwrap(), found, one.get("until"))
            })
            .collect();
        let until = json!("2026-12-24T15:00:00Z");
        assert_eq!(
            lines,
            [
                ("answer", Some("Before"), None),
                ("note", Some("summary"), None),
                ("answer", Some("After"), None),
                ("note", Some("limit"), Some(&until)),
                ("note", Some("turn_failed"), None),
                ("note", Some("limit"), None),
            ]
        );
    }

    /// Claude Code can give an added message an answer of its own, and the turn is over after both.
    #[test]
    fn the_time_of_a_turn_is_with_the_message_that_began_it_also_if_one_was_added() {
        let adding = |id: &str| json!({"type": "message.adding", "message": id, "turn": 1});
        let added = |id: &str| json!({"type": "message.added", "message": id, "turn": 1, "became": "added"});
        let steered = |id: &str, state: &str| {
            let said = json!({"flab/steered": {"message": id, "state": state}});
            update(
                "s",
                json!({"sessionUpdate": "session_info_update", "_meta": said}),
            )
        };
        let mut events = vec![
            json!({"type": "session.opened", "session": "s"}),
            json!({"type": "message.sending", "message": "m1", "turn": 1}),
            says("I look."),
            adding("m2"),
            added("m2"),
            steered("m2", "read"),
            says("The first answer."),
            adding("m3"),
            added("m3"),
            steered("m3", "next"),
            says("The second answer."),
        ];
        let written = Written::new(&events);
        let more = ["m2", "m3"].map(|id| {
            let card = json!({"title": "Run 13", "text": "It failed", "comment": "Look here."});
            json!({"type": "message", "id": id, "at": "2026-12-24T10:00:03Z", "text": "And?",
                "by": Asker::page(None), "add": true, "along": [card]})
            .to_string()
                + "\n"
        });
        let path = written.dir.path().join("said.jsonl");
        let said = fs::read_to_string(&path).unwrap();
        fs::write(path, said + &more.concat()).unwrap();
        let times = || -> Vec<Value> {
            let all = written.read().into_iter();
            let messages = all.filter(|one| one["type"] == "message");
            messages
                .map(|one| json!([one["id"], one["added"], one["seconds"]]))
                .collect()
        };
        let open = [
            json!(["m1", null, null]),
            json!(["m2", "read", null]),
            json!(["m3", "next", null]),
        ];
        assert_eq!(times(), open);
        assert_eq!(written.read()[2]["along"][0]["comment"], "Look here.");

        for end in [
            json!({"type": "turn.ended", "stop_reason": "end_turn", "turn": 1}),
            json!({"type": "turn.interrupted", "turn": 1, "reason": "the engine ended"}),
        ] {
            events.push(end);
            written.record(&events);
            let [_, second, third] = &open;
            let ended = [json!(["m1", null, 10.0]), second.clone(), third.clone()];
            assert_eq!(times(), ended);
            events.pop();
        }
    }

    /// Wherever somebody looks, and also if every look is by another process.
    #[test]
    fn the_entries_are_the_same_in_however_many_steps_they_are_read() {
        let mut events = whole();
        events.push(json!({"type": "message.sending", "message": "m1", "turn": 2}));
        events.push(says("Half"));
        events.push(call(json!({"sessionUpdate": "tool_call", "title": "gone"})));
        let status = |status: &str| {
            json!({
                "type": "engine.notified", "method": "opencode/session/child_update",
                "params": {"childSessionId": "a", "parentSessionId": "s", "title": "Look", "type": "status", "status": status},
            })
        };
        events.push(status("running"));
        events.push(json!({"type": "turn.interrupted", "turn": 2, "reason": "the engine ended"}));
        let written = Written::new(&events);
        let path = written.dir.path().join(EVENTS);
        let all = fs::read(&path).unwrap();
        let expected = written.read();
        let last: Vec<_> = expected[expected.len() - 3..]
            .iter()
            .map(|one| &one["state"])
            .collect();
        assert_eq!(last, [&json!("unknown"), &json!("unknown"), &Value::Null]);
        let messages = expected.iter().filter(|one| one["type"] == "message");
        let took: Vec<_> = messages.map(|one| &one["seconds"]).collect();
        assert_eq!(took, [&json!(18.0), &json!(4.0)]);

        for step in [7, 97, 1001, all.len()] {
            let mut store = Vec::new();
            let mut saved =
                serde_json::to_string(&Entries::new(written.dir.path()).unwrap()).unwrap();
            for end in (0..all.len()).step_by(step).chain([all.len()]) {
                fs::write(&path, &all[..end]).unwrap();
                loop {
                    let mut entries: Entries = serde_json::from_str(&saved).unwrap();
                    let steps = entries.read(written.dir.path(), 500).unwrap();
                    let more = steps.more;
                    take(&mut store, steps);
                    for text in entries.growing() {
                        let whole = store[text.n as usize - 1]["text"].as_str().unwrap();
                        assert_eq!(text.length(), whole.len());
                    }
                    saved = serde_json::to_string(&entries).unwrap();
                    if !more {
                        break;
                    }
                }
            }
            assert_eq!(store, expected, "in steps of {step}");
        }
    }

    #[test]
    fn agents_that_write_at_the_same_time_stay_apart_in_every_form() {
        let child = |more: Value| {
            let mut params =
                json!({"childSessionId": "a", "parentSessionId": "s", "title": "Look"});
            params
                .as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            json!({"type": "engine.notified", "method": "opencode/session/child_update", "params": params})
        };
        let shell = json!({"sessionUpdate": "tool_call", "toolCallId": "t", "title": "ls"});
        let opencode = [
            child(json!({"type": "status", "status": "running"})),
            child(json!({"type": "update", "update": piece("one ")})),
            child(json!({"type": "update", "update": piece("two")})),
            child(json!({"type": "update", "update": shell})),
            child(json!({"type": "status", "status": "completed"})),
        ];
        let announce = |state: Value| {
            update(
                "s",
                json!({"sessionUpdate": "subagent_update", "sessionId": "a", "title": "Look", "state": state}),
            )
        };
        let acp = [
            announce(json!({"state": "running"})),
            update("a", piece("one ")),
            update("a", piece("two")),
            update("a", shell.clone()),
            announce(json!({"state": "idle", "stopReason": "end_turn"})),
        ];
        let marked = |mut one: Value| {
            one["_meta"] =
                json!({"opencode/child-session": {"id": "a", "parentID": "s", "title": "Look"}});
            update("s", one)
        };
        let only_marked = [
            marked(piece("one ")),
            marked(piece("two")),
            marked(shell.clone()),
        ];

        for (form, state) in [
            (&opencode[..], "done"),
            (&acp[..], "done"),
            (&only_marked[..], "unknown"),
        ] {
            let mut events = vec![
                json!({"type": "session.opened", "session": "s"}),
                says("I "),
            ];
            for (number, event) in form.iter().enumerate() {
                events.push(event.clone());
                events.push(says(&format!("{number}")));
                // With the same id as the other one.
                events.push(update(
                    "s",
                    json!({"sessionUpdate": "tool_call_update", "toolCallId": "t", "title": "pwd"}),
                ));
            }
            let entries = Written::new(&events).read();
            let of = |agent: &str, kind: &str| -> Vec<Value> {
                let mut found = entries.clone();
                found.retain(|one| one["agent"] == agent && one["type"] == kind);
                found
            };
            assert_eq!(of("a", "answer").len(), 1);
            assert_eq!(of("a", "answer")[0]["text"], "one two");
            assert_eq!(of("a", "tool")[0]["title"], "ls");
            assert_eq!(of("main", "tool").len(), 1);
            assert_eq!(of("main", "tool")[0]["title"], "pwd");
            let words: Vec<_> = of("main", "answer")
                .iter()
                .map(|one| one["text"].clone())
                .collect();
            let rest: String = (1..form.len()).map(|number| number.to_string()).collect();
            assert_eq!(words, [json!("I "), json!("0"), json!(rest)]);
            let below = of("main", "agent");
            assert_eq!(below.len(), 1);
            assert_eq!(
                (&below[0]["id"], &below[0]["title"]),
                (&json!("a"), &json!("Look"))
            );
            assert_eq!(below[0]["state"], state);
        }
        // One that nobody announced can still be found.
        let events = [
            json!({"type": "session.opened", "session": "s"}),
            update("b", piece("hi")),
        ];
        let entries = Written::new(&events).read();
        assert_eq!(
            (&entries[0]["type"], &entries[0]["id"]),
            (&json!("agent"), &json!("b"))
        );
        assert_eq!(entries[1]["agent"], "b");
    }

    #[test]
    fn a_form_says_what_it_asks_in_the_same_way_for_every_engine() {
        let way = |field: Value| {
            let mut field = field;
            field["title"] = "Way".into();
            field["description"] = "Up or down?".into();
            field
        };
        let said = json!([{"const": "Up", "title": "Up: Where the sun is"}]);
        let claude = json!({
            "q0": way(json!({"type": "string", "oneOf": said})),
            "q0_own": {"type": "string", "title": "Your own words", "_meta": {"flab/own_words": "q0"}},
        });
        let labels = json!([{"const": "Up", "title": "Up", "description": "Where the sun is"}]);
        let opencode = json!({
            "q0": way(json!({"type": "array", "items": {"anyOf": labels}})),
            "q0_custom": {"type": "string", "title": "Add your own answer"},
        });
        for (fields, own) in [(claude, "q0_own"), (opencode, "q0_custom")] {
            assert_eq!(
                questions(&fields),
                [json!({"name": "q0", "own": own, "question": "Up or down?"})]
            );
        }
        // Of something else, such as a server of tools.
        let other = json!({
            "where": {"type": "string", "title": "Where", "oneOf": [{"const": "eu", "title": "Europe"}]},
            "price": {"type": "number", "title": " "},
            "price_custom": {"type": "string"},
        });
        assert_eq!(
            questions(&other),
            [
                json!({"name": "where", "question": "Where", "choices": [{"value": "eu", "title": "Europe"}]}),
                json!({"name": "price", "question": "price"}),
                json!({"name": "price_custom", "question": "price_custom"}),
            ]
        );
        for nothing in [json!(null), json!("x"), json!([1]), json!({})] {
            assert_eq!(questions(&nothing), Vec::<Value>::new());
        }
        let many: Map<_, _> = (0..60)
            .map(|number| {
                let choice = json!({"const": number.to_string(), "title": "ü".repeat(TITLE)});
                (number.to_string(), json!({"oneOf": vec![choice; 60]}))
            })
            .collect();
        let many = questions(&many.into());
        assert_eq!(many.len(), QUESTIONS);
        assert_eq!(many[0]["choices"].as_array().unwrap().len(), CHOICES);
    }

    #[test]
    fn nothing_that_an_engine_sends_makes_an_entry_without_end() {
        let long = "ü".repeat(TEXT / 4);
        let mut events = vec![json!({"type": "session.opened", "session": "s"})];
        events.extend((0..6).map(|_| says(&long)));
        events.push(call(json!({"title": long, "kind": long, "status": long})));
        events.push(update("s", json!({"sessionUpdate": "tool_call"})));
        events.push(update(
            "s",
            json!({"sessionUpdate": "agent_message_chunk", "content": 3}),
        ));
        events.push(json!({"type": "engine.notified", "method": "session/update", "params": null}));
        let entries = Written::new(&events).read();
        assert_eq!(entries.len(), 2);
        assert!(entries[0]["text"].as_str().unwrap().len() <= TEXT + long.len());
        assert_eq!(entries[0]["cut"], true);
        assert!(entries[1].to_string().len() < TITLE + 500);
    }
}
