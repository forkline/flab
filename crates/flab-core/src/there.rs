//! One conversation that goes on elsewhere, as a connector says it when Flab asks `about` it: a
//! `talk` with what a person has to see before they press anything, and its `entry` lines. See
//! "Talking" in `docs/decisions/0084-forkline-on-the-map.md`.
//!
//! All of it is from strangers. A long text is cut and not refused, and what doesn't fit is counted.

use std::collections::BTreeMap;

use jiff::Timestamp;
use serde_json::{Map, Value, json};

use crate::elsewhere::{STATES, fields, text, true_now};
use crate::tickets::{From, Trouble, clean, cut};

/// The newest ones that are kept of one conversation.
pub(crate) const MOST: usize = 500;
/// An answer, and what a person wrote.
const LONG: usize = 20_000;
const SHORT: usize = 200;
const TITLE: usize = 500;
const LINE: usize = 1_000;
const WHAT: &[&str] = &["foreman", "worker", "task"];
const CAN: [&str; 4] = ["answer", "reply", "wake", "cancel"];
const KINDS: &[&str] = &["message", "answer", "question", "worker", "report", "note"];

/// One entry that fits.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    /// Stands for it from one look to the next.
    pub key: String,
    pub at: Timestamp,
    /// As the page gets it, without `n`, `at` and `agent`.
    pub data: Map<String, Value>,
}

/// What was read so far.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    pub talk: Option<Map<String, Value>>,
    entries: BTreeMap<String, Entry>,
    /// Those that didn't fit, and why the first one didn't.
    pub left_out: usize,
    pub wrong: Option<String>,
    pub notes: Vec<String>,
    pub trouble: Option<Trouble>,
}

impl Heard {
    pub fn line(&mut self, line: &[u8]) {
        let Ok(Value::Object(mut line)) = serde_json::from_slice(line) else {
            return;
        };
        if let Some(value) = line.remove("entry") {
            match entry(value) {
                Ok(entry) => {
                    self.entries.insert(entry.key.clone(), entry);
                }
                Err(wrong) => self.leave_out(wrong),
            }
        } else if let Some(value) = line.remove("talk") {
            match talk(value) {
                Ok(talk) => self.talk = Some(talk),
                Err(wrong) => self.leave_out(wrong),
            }
        } else if let Some(Value::String(note)) = line.remove("note") {
            if self.notes.len() < 5 {
                self.notes.push(cut(&clean(&note, false), LINE));
            }
        } else if let Some(Value::String(problem)) = line.remove("problem") {
            let todo = line.remove("todo");
            let todo = todo.as_ref().and_then(Value::as_str).unwrap_or_default();
            self.trouble = Some(Trouble {
                problem: cut(&clean(&problem, false), LINE),
                todo: cut(&clean(todo, false), LINE),
            });
        }
    }

    fn leave_out(&mut self, wrong: String) {
        self.left_out += 1;
        self.wrong.get_or_insert(wrong);
    }

    /// The newest ones, in the order of their times.
    pub fn entries(&mut self) -> Vec<Entry> {
        let mut all: Vec<_> = std::mem::take(&mut self.entries).into_values().collect();
        all.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
        let over = all.len().saturating_sub(MOST);
        self.left_out += over;
        all.split_off(over)
    }
}

/// A text of several lines, and whether it was longer.
fn long(from: &mut From, name: &str) -> Result<Option<(String, bool)>, String> {
    let Some(value) = from.take(name) else {
        return Ok(None);
    };
    let text = value.as_str();
    let text = text.ok_or_else(|| format!("`{}{name}` should be a text.", from.of))?;
    let text = clean(text, true);
    let is_cut = text.chars().count() > LONG;
    Ok((!text.trim().is_empty()).then(|| (cut(&text, LONG), is_cut)))
}

fn entry(value: Value) -> Result<Entry, String> {
    let mut from = fields(value, "entry")?;
    let key = from.exact("key", SHORT)?;
    let at = from.time("at")?.ok_or("`entry.at` is missing.")?;
    let at = serde_json::from_value(at).map_err(|error| error.to_string())?;
    let kind = from.need_word("type", KINDS)?;
    let said = long(&mut from, "text")?;
    let was_cut = from.take("cut") == Some(Value::Bool(true));
    let is_cut = was_cut || said.as_ref().is_some_and(|(_, cut)| *cut);
    let said = said.map(|(text, _)| text);
    let title = text(&mut from, "title", TITLE)?;
    let need = |it: Option<String>| it.ok_or_else(|| "`entry.text` is missing.".to_owned());
    let data = match kind.as_str() {
        "message" => {
            let mut data = json!({"type": "message", "id": key, "turn": 0, "text": need(said)?});
            if let Some(task) = text(&mut from, "task", SHORT)? {
                data["task"] = json!(task);
            }
            data
        }
        "answer" => {
            let mut data = json!({"type": "answer", "text": need(said)?});
            if is_cut {
                data["cut"] = json!(true);
            }
            data
        }
        "question" => {
            let state = match text(&mut from, "state", SHORT)?.as_deref() {
                Some("open") => "open",
                Some("answered") => "answered",
                _ => "cancelled",
            };
            json!({"type": "form", "id": key, "title": need(said)?, "state": state})
        }
        "worker" => {
            let id = from.exact("id", SHORT)?;
            let state = from.need_word("agent", STATES)?;
            let mut data = json!({"type": "agent", "id": id, "state": state});
            if let Some(title) = title {
                data["title"] = json!(title);
            }
            data
        }
        "report" => {
            let what = from.need_word("what", &["pull_request", "result", "error"])?;
            let mut data = json!({"type": "report", "what": what});
            if let Some(title) = title {
                data["title"] = json!(title);
            }
            if let Some(said) = said {
                data["text"] = json!(said);
            }
            if from.fields.get("url").is_some_and(|url| !url.is_null()) {
                data["url"] = json!(from.address("url")?);
            }
            if let Some(state) = text(&mut from, "state", SHORT)? {
                data["state"] = json!(state);
            }
            data
        }
        _ => json!({"type": "note", "what": "task", "text": need(said)?}),
    };
    let Value::Object(data) = data else {
        unreachable!("each of them is an object");
    };
    Ok(Entry { key, at, data })
}

fn talk(value: Value) -> Result<Map<String, Value>, String> {
    let mut from = fields(value, "talk")?;
    let mut talk = Map::new();
    talk.insert("what".to_owned(), json!(from.need_word("what", WHAT)?));
    if from.fields.get("state").is_none_or(Value::is_null) {
        return Err("`talk.state` is missing.".to_owned());
    }
    for (name, most) in [
        ("title", TITLE),
        ("container", SHORT),
        ("why", LINE),
        ("hold", LINE),
        ("token", LINE),
        ("parent", SHORT),
    ] {
        if let Some(text) = text(&mut from, name, most)? {
            talk.insert(name.to_owned(), json!(text));
        }
    }
    if from.fields.get("url").is_some_and(|url| !url.is_null()) {
        talk.insert("url".to_owned(), json!(from.address("url")?));
    }
    if let Some(since) = from.time("since")? {
        talk.insert("since".to_owned(), since);
    }
    if let Some(seconds) = from.take("seconds").and_then(|it| it.as_u64()) {
        talk.insert("seconds".to_owned(), json!(seconds));
    }
    let mut can = Vec::new();
    if let Some(Value::Array(all)) = from.take("can") {
        let all = all.iter().filter_map(Value::as_str);
        can = all
            .filter(|one| CAN.contains(one))
            .map(str::to_owned)
            .collect();
    }
    let mut cannot = Map::new();
    if let Some(Value::Object(all)) = from.take("cannot") {
        for (name, why) in all {
            if let (true, Some(why)) = (CAN.contains(&name.as_str()), why.as_str()) {
                cannot.insert(name, json!(cut(&clean(why, false), LINE)));
            }
        }
    }
    // A list that was cut would hide something from whoever cancels it, so then nobody can.
    let has_all = true_now(From {
        fields: from.fields.clone(),
        of: "talk.".to_owned(),
    });
    match has_all {
        Ok(now) => talk.extend(now),
        Err(_) if from.fields.contains_key("open") || from.fields.contains_key("also") => {
            from.fields.remove("open");
            from.fields.remove("also");
            talk.extend(true_now(from)?);
            can.retain(|one| one != "cancel");
            let why = "There is too much open to show all of it, so cancel it there.";
            cannot.insert("cancel".to_owned(), json!(why));
        }
        Err(wrong) => return Err(wrong),
    }
    // Nobody answers what they haven't read to its end.
    let is_cut = talk.get("question").is_some_and(|it| it["cut"] == true);
    if is_cut && can.iter().any(|one| one == "answer") {
        can.retain(|one| one != "answer");
        let why = "Flab can’t show all of this question, so answer it where it is asked.";
        cannot.insert("answer".to_owned(), json!(why));
    }
    talk.insert("can".to_owned(), json!(can));
    talk.insert("cannot".to_owned(), Value::Object(cannot));
    Ok(talk)
}

/// A press with words, of which no listed message is known to be.
pub struct Sent<'a> {
    /// By Flab's clock.
    pub at: Timestamp,
    pub text: &'a str,
    /// The service said that it arrived, but lists no message of the work that it named, such as
    /// when the words joined another turn. It takes a share of the messages that can be it, and
    /// none has to be there.
    pub is_done: bool,
}

/// A message of a person that the service lists, and that no press of the journal accounts for.
pub struct Message<'a> {
    pub text: &'a str,
    /// By the clock of the service.
    pub at: Timestamp,
    /// When the first look began that had it, by Flab's clock.
    pub first_listed: Timestamp,
}

/// Which message each press became, if that is certain. `first_look` is when the first look began
/// that is still held: without one before the press, nobody can say that a message is new.
///
/// Presses with the same words are taken together. Those that are known to have arrived take their
/// messages first. With fewer messages left than other presses, one of those arrived and nobody
/// knows which, so none counts.
///
/// A message counts only if the service's time of it isn't before the press. Someone else can have
/// written the same words just before it, and if Flab can't tell, it stays unknown.
pub fn arrived(
    presses: &[Sent],
    messages: &[Message],
    first_look: Option<Timestamp>,
) -> Vec<Option<usize>> {
    let may = |press: &Sent, message: &Message| {
        message.text.trim() == press.text.trim()
            // One that is known to have arrived takes its message whatever Flab saw before.
            && (press.is_done || first_look.is_some_and(|first| first <= press.at))
            && message.first_listed > press.at
            && message.at >= press.at
    };
    let mut found = vec![None; presses.len()];
    let mut order: Vec<_> = (0..presses.len()).collect();
    order.sort_by_key(|&one| presses[one].at);
    let mut done = vec![false; presses.len()];
    for &one in &order {
        if done[one] {
            continue;
        }
        let same = |other: &usize| presses[*other].text.trim() == presses[one].text.trim();
        let mut group: Vec<_> = order.iter().copied().filter(same).collect();
        group.sort_by_key(|&one| !presses[one].is_done);
        let mut taken = vec![false; messages.len()];
        let mut pairs = Vec::new();
        for &press in &group {
            done[press] = true;
            let free = (0..messages.len())
                .filter(|&it| !taken[it] && may(&presses[press], &messages[it]))
                .min_by_key(|&it| messages[it].at);
            if let Some(message) = free {
                taken[message] = true;
                pairs.push((press, message));
            }
        }
        let is_known = |press: &usize| presses[*press].is_done;
        pairs.retain(|(press, _)| !is_known(press));
        if pairs.len() == group.iter().filter(|press| !is_known(press)).count() {
            for (press, message) in pairs {
                found[press] = Some(message);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(seconds: i64) -> Timestamp {
        Timestamp::from_second(1_000_000 + seconds).unwrap()
    }

    fn sent(seconds: i64) -> Sent<'static> {
        Sent {
            at: when(seconds),
            text: "Yes",
            is_done: false,
        }
    }

    fn message(listed_at: i64, written_at: i64) -> Message<'static> {
        Message {
            text: "Yes",
            at: when(written_at),
            first_listed: when(listed_at),
        }
    }

    #[test]
    fn a_new_message_with_the_same_words_means_that_the_press_arrived() {
        let found = arrived(&[sent(10)], &[message(20, 11)], Some(when(0)));
        assert_eq!(found, [Some(0)]);
    }

    #[test]
    fn someone_elses_same_words_from_just_before_the_press_are_not_it() {
        let found = arrived(&[sent(100)], &[message(120, 99)], Some(when(0)));
        assert_eq!(found, [None]);
    }

    #[test]
    fn a_press_that_arrived_and_has_no_message_yet_takes_the_next_one() {
        let done = Sent {
            is_done: true,
            ..sent(10)
        };
        let presses = [done, sent(20)];
        let found = arrived(&presses, &[message(30, 25)], Some(when(0)));
        assert_eq!(found, [None, None]);
        let found = arrived(&presses, &[message(30, 15), message(30, 25)], Some(when(0)));
        assert_eq!(found, [None, Some(1)]);
        // One from before anything that can be its message takes nothing away.
        let found = arrived(&presses, &[message(30, 25)], Some(when(15)));
        assert_eq!(found, [None, None]);
    }

    #[test]
    fn other_words_are_not_it() {
        let other = Message {
            text: "No",
            ..message(20, 11)
        };
        assert_eq!(arrived(&[sent(10)], &[other], Some(when(0))), [None]);
    }

    #[test]
    fn a_message_that_the_look_before_the_press_had_is_not_it() {
        let found = arrived(&[sent(10)], &[message(5, 11)], Some(when(0)));
        assert_eq!(found, [None]);
    }

    #[test]
    fn without_a_look_before_the_press_nobody_knows() {
        assert_eq!(
            arrived(&[sent(10)], &[message(20, 11)], Some(when(15))),
            [None]
        );
        assert_eq!(arrived(&[sent(10)], &[message(20, 11)], None), [None]);
    }

    #[test]
    fn a_message_from_long_before_the_press_is_not_it() {
        let found = arrived(&[sent(1000)], &[message(1010, 100)], Some(when(0)));
        assert_eq!(found, [None]);
    }

    #[test]
    fn one_message_settles_none_of_two_presses_with_the_same_words() {
        let presses = [sent(10), sent(12)];
        let found = arrived(&presses, &[message(20, 11)], Some(when(0)));
        assert_eq!(found, [None, None]);
        let found = arrived(&presses, &[message(20, 11), message(20, 13)], Some(when(0)));
        assert_eq!(found, [Some(0), Some(1)]);
    }

    fn heard(lines: &[Value]) -> Heard {
        let mut heard = Heard::default();
        for line in lines {
            heard.line(line.to_string().as_bytes());
        }
        heard
    }

    fn at(key: &str, hour: u32, kind: &str, text: &str) -> Value {
        let at = format!("2026-12-24T{hour:02}:00:00Z");
        json!({"entry": {"key": key, "at": at, "type": kind, "text": text}})
    }

    #[test]
    fn entries_come_in_the_order_of_their_times_and_strangers_can_tell_a_page_nothing() {
        let long = "x".repeat(LONG + 10);
        let mut all = heard(&[
            at("b", 10, "answer", &long),
            at("a", 9, "message", "one\u{1b}[2J\nand \u{202e}two"),
        ]);
        let entries = all.entries();
        assert_eq!(entries[0].data["text"], "one\u{fffd}[2J\nand \u{fffd}two");
        assert_eq!(entries[1].data["cut"], true);
        assert_eq!(
            entries[1].data["text"].as_str().unwrap().chars().count(),
            LONG
        );
    }

    #[test]
    fn no_more_than_500_of_the_newest_and_what_does_not_fit_is_counted() {
        let lines: Vec<_> = (0..MOST + 7)
            .map(|n| at(&format!("{n:04}"), 9, "answer", "x"))
            .chain([
                json!({"entry": {"key": "w", "at": "yesterday", "type": "answer"}}),
                at("q", 9, "shell", "x"),
                json!({"talk": {"what": "foreman"}}),
            ])
            .collect();
        let mut all = heard(&lines);
        let entries = all.entries();
        assert_eq!((entries.len(), all.left_out), (MOST, 7 + 3));
        assert_eq!(entries[0].key, "0007");
        assert!(all.talk.is_none());
    }

    #[test]
    fn a_list_of_open_workers_that_is_not_whole_takes_away_cancel() {
        let open: Vec<_> = (0..501).map(|n| json!({"id": n.to_string()})).collect();
        let all = heard(&[
            json!({"talk": {"what": "foreman", "state": "working", "open": open,
            "can": ["reply", "cancel", "delete"]}}),
        ]);
        let talk = all.talk.unwrap();
        assert_eq!(talk["can"], json!(["reply"]));
        assert!(talk.get("open").is_none());
        assert!(
            talk["cannot"]["cancel"]
                .as_str()
                .unwrap()
                .contains("too much")
        );
    }
}
