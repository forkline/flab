//! What a person changes through a connection: answering an agent, writing to it, waking it up and
//! cancelling it. See "Talking" in `docs/decisions/0084-forkline-on-the-map.md`, and
//! `http/connections.rs` for what the page sends and gets.
//!
//! Flab sends each press once. Before it sends anything, the journal has a line with all of it, and
//! afterwards one with how that ended. Nothing here sends something a second time by itself.

use std::time::Duration;

use flab_factory::Change;
use flab_runner::asker::Asker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::connections::{AGENT, How, no_tool, only_a_person};
use super::connectors::{Talk, Talked};
use super::there::seconds;
use super::{Question, Tools, lock};
use crate::elsewhere::{self, Changed, MOST_OPEN, QUESTION as MOST_QUESTION};
use crate::journal::{ActionResult, Confirmed, Press, Sending, Sent};
use crate::model::Ref;
use crate::tickets::{Trouble, clean, cut};
use crate::{Error, Result, new_id};

const MOST_TEXT: usize = 4_000;
const LONGEST_ID: usize = 200;
const REASON: usize = 1_000;

/// One press of a button on Flab's page.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewChange {
    /// The page makes one for each press.
    pub key: String,
    pub change: Change,
    /// The agent.
    pub id: String,
    /// The words of the person, for `answer` and `reply`.
    pub text: Option<String>,
    /// The question that they saw, for `answer`.
    pub question: Option<String>,
    /// What that question said when they saw it, for the journal. It isn't sent.
    pub question_text: Option<String>,
    /// The open agents that they saw, for `cancel`.
    pub open: Option<Vec<String>>,
    /// The person wants it sent again, after it wasn't clear how the last time ended.
    #[serde(default)]
    pub again: bool,
}

/// What came of a press.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Answer {
    /// Nothing happened, and nothing was written down. A person has to allow the connection as it is
    /// now.
    Asks { question: Box<Question> },
    #[serde(untagged)]
    Ended(Box<Ended>),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Ended {
    pub result: ActionResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<Vec<String>>,
    /// What is true now, if it was refused because the person saw something else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<Map<String, Value>>,
    /// How many seconds the service wants to be left alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait: Option<u64>,
}

/// What was changed of one agent, for the page.
#[derive(Debug, Serialize)]
pub struct Presses {
    /// One for each press, the oldest first.
    pub changes: Vec<Value>,
}

/// Something is on its way to this agent, until this is dropped.
struct OnItsWay(Tools, (String, String));

impl Drop for OnItsWay {
    fn drop(&mut self) {
        lock(&self.0.shared.on_its_way).remove(&self.1);
    }
}

impl NewChange {
    /// Refuses what makes no sense, before Flab looks at any file.
    fn check(&self) -> Result<()> {
        let wrong = |message: String| Err(Error::Invalid(message));
        let Self { key, change, .. } = self;
        let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        if !(16..=64).contains(&key.len()) || !key.chars().all(is_plain) {
            return wrong("`key` should be 16 to 64 letters, digits and dashes".to_owned());
        }
        for (name, is_there) in [
            ("text", self.text.is_some()),
            ("question", self.question.is_some()),
            ("open", self.open.is_some()),
        ] {
            let is_needed = change.needs().contains(&name);
            if is_needed != is_there {
                let what = if is_needed { "needs" } else { "has no" };
                return wrong(format!("`{}` {what} `{name}`", change.name()));
            }
        }
        let too_long = |it: &String| it.chars().count() > MOST_QUESTION;
        if self.question_text.as_ref().is_some_and(too_long)
            || self.question_text.is_some() && self.question.is_none()
        {
            return wrong("`question_text` is too long, or there is no `question`".to_owned());
        }
        if let Some(text) = &self.text {
            let count = text.chars().count();
            let hides = |c: char| c.is_control() && !matches!(c, '\n' | '\t');
            if text.trim().is_empty() || count > MOST_TEXT || text.contains(hides) {
                return wrong(format!(
                    "the text should have 1 to {MOST_TEXT} characters that people can see"
                ));
            }
        }
        let open = self.open.iter().flatten();
        let mut ids = open.chain(&self.question).chain([&self.id]);
        let is_id = |id: &String| {
            !id.trim().is_empty() && id.chars().count() <= LONGEST_ID && clean(id, false) == *id
        };
        if !ids.all(is_id) || self.open.as_ref().is_some_and(|it| it.len() > MOST_OPEN) {
            return wrong("an id is empty or too long, or there are too many".to_owned());
        }
        Ok(())
    }

    fn press(&self, connection: &str, server: &str) -> Press {
        Press {
            key: self.key.clone(),
            change: self.change,
            on: Ref {
                connection: connection.to_owned(),
                kind: AGENT.to_owned(),
                id: self.id.clone(),
            },
            server: server.trim_end_matches('/').to_owned(),
            text: self.text.clone(),
            question: self.question.clone(),
            question_text: self.question_text.clone(),
            open: self.open.clone(),
        }
    }
}

impl Tools {
    /// Does what a person pressed a button for. Nobody can stop it half way by going away.
    pub async fn change_through(&self, name: &str, new: NewChange, by: Asker) -> Result<Answer> {
        only_a_person(&by, "change something through a connection")?;
        new.check()?;
        let way = (name.to_owned(), new.id.clone());
        if !lock(&self.shared.on_its_way).insert(way.clone()) {
            return Err(Error::Conflict(
                "something else is on its way there. Wait until it has ended".to_owned(),
            ));
        }
        let way = OnItsWay(self.clone(), way);
        let (tools, name) = (self.clone(), name.to_owned());
        let done = tokio::spawn(async move {
            let answer = tools.change_now(&name, new, by).await;
            drop(way);
            answer
        });
        done.await
            .unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
    }

    async fn change_now(&self, name: &str, new: NewChange, by: Asker) -> Result<Answer> {
        let found = self.blocking(name, |tools, name| {
            let asked = tools.one_connection(name)?;
            let may = tools.may(name, &asked);
            Ok((asked, may))
        });
        let (asked, may) = found.await?;
        let write = asked.writes.get(&new.change).cloned();
        let (Some(write), How::Talk(talk)) = (write, &asked.how) else {
            let message = format!("the connection {name:?} can't {}", new.change.name());
            return Err(Error::NotFound(message));
        };
        let press = new.press(name, &asked.server);
        let key = press.key.clone();
        let core = self.core().clone();
        let earlier = self
            .blocking(name, move |_, name| core.sendings(name, Some(&key), None))
            .await?;
        if earlier.iter().any(|one| one.press != press) {
            let message = "this key was used for something else";
            return Err(Error::Conflict(message.to_owned()));
        }
        if let Some(ended) = summed(&earlier)
            && !(new.again && can_repeat(&ended))
        {
            return Ok(Answer::Ended(Box::new(ended)));
        }
        if !may {
            let question = self.connection_asks(name, &by).await?;
            let question = question.ok_or_else(|| {
                Error::Conflict("this connection has just changed. Try again".to_owned())
            })?;
            return Ok(Answer::Asks {
                question: Box::new(question),
            });
        }
        let as_now = talk.as_now(&asked.key);
        if let Some((left, _)) = self.shared.connections.quiet_for(name, &as_now) {
            let wait = seconds(left);
            let why = format!("“{}” asked to be left alone.", talk.title);
            let ended = Ended {
                wait: Some(wait),
                ..Ended::of(ActionResult::Failed, why)
            };
            return Ok(Answer::Ended(Box::new(ended)));
        }
        let path = write.path(&press.on.id).ok_or_else(|| {
            Error::Invalid(format!("{:?} can't be an id in an address", press.on.id))
        })?;
        let body = write.body(|value| match value {
            "text" => json!(press.text),
            "question" => json!(press.question),
            "open" => json!(press.open),
            "key" => json!(press.key),
            _ => Value::Null,
        });
        let change = flab_extension::Change {
            told: told(&press),
            method: write.method.clone(),
            server: press.server.clone(),
            path,
            body,
        };
        let talk = Talk {
            change: Some(change),
            kept: None,
            ..(**talk).clone()
        };
        let ended = self.send(name, press, talk, &as_now, by).await?;
        // The first time still counts, so that nobody takes one that may have arrived for undone.
        let is_unclear = |one: &Sending| {
            let ended = one.ended.as_ref();
            ended.is_none_or(|ended| ended.result == ActionResult::Unknown)
        };
        if ended.result != ActionResult::Done && earlier.iter().any(is_unclear) {
            return Ok(Answer::Ended(Box::new(still_unclear(ended))));
        }
        Ok(Answer::Ended(Box::new(ended)))
    }

    /// Writes it down, sends it once, and writes down how that ended.
    async fn send(
        &self,
        name: &str,
        press: Press,
        talk: Talk,
        as_now: &str,
        by: Asker,
    ) -> Result<Ended> {
        let id = new_id()?;
        let title = talk.title.clone();
        let sending = Sending {
            id: id.clone(),
            at: Timestamp::now(),
            by: Some(by),
            title: title.clone(),
            press,
            ended: None,
            confirmed: None,
        };
        let core = self.core().clone();
        let journal = core.clone();
        self.blocking(name, move |_, _| journal.log_sending(sending))
            .await?;
        let mut heard = Heard::default();
        let talked = self.talk(talk, |line| heard.line(line)).await;
        self.shared
            .connections
            .leave_alone(name, as_now, talked.wait);
        self.look_soon(name);
        let ended = ended(&title, talked, heard);
        let sent = Sent {
            at: Timestamp::now(),
            result: ended.result,
            reason: ended.reason.clone(),
            when: ended.when.clone(),
            task: ended.task.clone(),
            stopped: ended.stopped.clone(),
        };
        // Without this line, the journal says that nobody knows how it ended.
        self.blocking(name, move |_, _| core.log_sent(&id, sent))
            .await?;
        Ok(ended)
    }

    /// Writes down that a press of unclear end is certain to have arrived, so that it stays so
    /// after Flab has forgotten what it saw of the service.
    pub(super) async fn confirm_change(
        &self,
        name: &str,
        key: String,
        confirmed: Confirmed,
    ) -> Result<()> {
        let core = self.core().clone();
        self.blocking(name, move |_, name| {
            core.log_confirmed_once(name, &key, confirmed)
        })
        .await
    }

    /// What was changed of one agent of a connection, and how each ended.
    pub async fn changes_through(&self, name: &str, id: &str, by: &Asker) -> Result<Presses> {
        no_tool(by)?;
        let (core, of) = (self.core().clone(), id.to_owned());
        let way = (name.to_owned(), id.to_owned());
        let is_on_its_way = || lock(&self.shared.on_its_way).contains(&way);
        let before = is_on_its_way();
        let sendings = self
            .blocking(name, move |_, name| core.sendings(name, None, Some(&of)))
            .await?;
        // One that began or ended while the journal was read is still on its way here.
        let is_on_its_way = before || is_on_its_way();
        let mut presses: Vec<Vec<Sending>> = Vec::new();
        for one in sendings {
            let same = presses
                .iter_mut()
                .find(|all| all[0].press.key == one.press.key);
            match same {
                Some(all) => all.push(one),
                None => presses.push(vec![one]),
            }
        }
        let presses = presses.iter().map(|all| {
            let Press {
                key,
                change,
                text,
                question,
                question_text,
                open,
                ..
            } = &all[0].press;
            let is_last_open = all.last().is_some_and(|one| one.ended.is_none());
            let mut press =
                json!({"key": key, "change": change, "at": all[0].at, "times": all.len()});
            let texts = [
                ("text", text),
                ("question", question),
                ("question_text", question_text),
            ];
            for (name, value) in texts {
                if let Some(value) = value {
                    press[name] = json!(value);
                }
            }
            if let Some(open) = open {
                press["open"] = json!(open);
            }
            if is_on_its_way && is_last_open {
                press["on_its_way"] = json!(true);
            } else if let Some(ended) = summed(all) {
                press["can_repeat"] = json!(can_repeat(&ended));
                if let Value::Object(fields) = json!(ended) {
                    press.as_object_mut().expect("it is one").extend(fields);
                }
            }
            press
        });
        Ok(Presses {
            changes: presses.collect(),
        })
    }
}

/// What the connector is told. It gets no key, because it sends nothing itself.
fn told(press: &Press) -> Value {
    let mut told = json!({"what": press.change, "id": press.on.id});
    if let Some(text) = &press.text {
        told["text"] = json!(text);
    }
    if let Some(question) = &press.question {
        told["question"] = json!(question);
    }
    if let Some(open) = &press.open {
        told["open"] = json!(open);
    }
    told
}

fn can_repeat(ended: &Ended) -> bool {
    matches!(ended.result, ActionResult::Unknown | ActionResult::Failed)
}

fn still_unclear(ended: Ended) -> Ended {
    let reason = ended.reason.unwrap_or_default();
    let reason = format!("Nobody knows whether it arrived before. The last time: {reason}");
    Ended {
        result: ActionResult::Unknown,
        reason: Some(cut(&reason, REASON)),
        ..ended
    }
}

/// How a press ended, from every time that it was sent. Nothing if it never was.
fn summed(sendings: &[Sending]) -> Option<Ended> {
    let each: Vec<_> = sendings.iter().map(ended_of).collect();
    let done = each.iter().find(|one| one.result == ActionResult::Done);
    if let Some(done) = done {
        return Some(done.clone());
    }
    let (last, before) = each.split_last()?;
    let was_unclear = before.iter().any(|one| one.result == ActionResult::Unknown);
    Some(if was_unclear {
        still_unclear(last.clone())
    } else {
        last.clone()
    })
}

fn ended_of(sending: &Sending) -> Ended {
    if let Some(confirmed) = &sending.confirmed {
        return Ended {
            result: ActionResult::Done,
            reason: None,
            when: None,
            task: Some(confirmed.task.clone()),
            stopped: None,
            now: None,
            wait: None,
        };
    }
    let Some(sent) = &sending.ended else {
        return Ended::of(
            ActionResult::Unknown,
            "There is no answer to it yet, as far as this Flab knows. It may have arrived.",
        );
    };
    Ended {
        result: sent.result,
        reason: sent.reason.clone(),
        when: sent.when.clone(),
        task: sent.task.clone(),
        stopped: sent.stopped.clone(),
        now: None,
        wait: None,
    }
}

impl Ended {
    fn of(result: ActionResult, reason: impl Into<String>) -> Self {
        Self {
            result,
            reason: Some(cut(&reason.into(), REASON)),
            when: None,
            task: None,
            stopped: None,
            now: None,
            wait: None,
        }
    }
}

/// What the connector says in a run that changes something. Only one line counts.
#[derive(Default)]
struct Heard {
    changed: Option<std::result::Result<Changed, String>>,
    trouble: Option<Trouble>,
}

impl Heard {
    fn line(&mut self, line: &[u8]) {
        let Ok(Value::Object(mut fields)) = serde_json::from_slice(line) else {
            return;
        };
        if let Some(changed) = fields.remove("changed") {
            self.changed = Some(match self.changed {
                None => elsewhere::changed(changed),
                Some(_) => Err("There is more than one `changed`.".to_owned()),
            });
        } else if let Some(Value::String(problem)) = fields.remove("problem") {
            let todo = fields.remove("todo");
            let todo = todo.as_ref().and_then(Value::as_str).unwrap_or_default();
            self.trouble = Some(Trouble {
                problem: clean(&problem, false),
                todo: clean(todo, false),
            });
        }
    }
}

/// How it ended. What Flab itself saw of the request comes first, and what the connector says only
/// fills it in: it can't say that something is done, or not, against that.
fn ended(title: &str, talked: Talked, heard: Heard) -> Ended {
    use flab_extension::Sent as Arrived;

    let trouble = heard.trouble.or(talked.end.err());
    let trouble = trouble.map(|Trouble { problem, todo }| format!("{problem} {todo}"));
    let trouble = trouble.map(|it| it.trim().to_owned());
    // Without it, some code reads as if the service had answered.
    let changed = heard.changed.filter(|_| trouble.is_none());
    let said = |usual: String| trouble.clone().unwrap_or(usual);
    match talked.sent {
        Arrived::No => Ended::of(
            ActionResult::Failed,
            said(format!("The connector of “{title}” sent nothing.")),
        ),
        Arrived::Unclear => {
            let what = said(format!("“{title}” didn’t answer."));
            let reason = format!("{what} It was sent, so it may have arrived.");
            Ended::of(ActionResult::Unknown, reason)
        }
        Arrived::Answered(status @ 200..=299) => match changed {
            Some(Ok(changed)) => Ended {
                result: if changed.is_done {
                    ActionResult::Done
                } else {
                    ActionResult::Refused
                },
                reason: changed.reason,
                when: changed.when,
                task: changed.task,
                stopped: changed.stopped,
                now: changed.now.filter(|_| !changed.is_done),
                wait: None,
            },
            Some(Err(wrong)) => Ended::of(
                ActionResult::Unknown,
                format!("“{title}” said yes ({status}), and Flab can’t read the rest. {wrong}"),
            ),
            None => Ended::of(
                ActionResult::Unknown,
                said(format!("“{title}” said yes ({status}), and nothing more.")),
            ),
        },
        Arrived::Answered(status @ 400..=499) if status != 408 => {
            let usual = format!("“{title}” refused it ({status}).");
            let (reason, now) = match changed {
                Some(Ok(changed)) if !changed.is_done => (changed.reason, changed.now),
                _ => (trouble, None),
            };
            Ended {
                now,
                wait: talked.wait.as_ref().map(Duration::as_secs),
                ..Ended::of(ActionResult::Refused, reason.unwrap_or(usual))
            }
        }
        Arrived::Answered(status) => {
            let what = said(format!("“{title}” answered with {status}."));
            let reason = format!("{what} It may have happened.");
            Ended::of(ActionResult::Unknown, reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_an_end_in_the_journal_nothing_more_is_said_than_that() {
        // Another Flab on the same folder can be sending it right now.
        let line = r#"{"id":"m4d1","at":"2026-12-24T09:00:00Z","title":"Forkline",
            "key":"key-0123456789-1","change":"wake","server":"https://api.example",
            "on":{"connection":"fl","kind":"flab/agent","id":"a"}}"#;
        let reason = ended_of(&serde_json::from_str(line).unwrap()).reason;
        let reason = reason.expect("it says why");
        assert!(!reason.contains("stopped"), "{reason}");
    }
}
