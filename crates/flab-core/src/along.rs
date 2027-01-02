//! What a person can add to a message in a conversation: cards with the exact text of things. See
//! `docs/decisions/0057-the-field-is-flabs.md#what-goes-along`.
//!
//! Making a card changes nothing. Whoever sends a message sends the cards with it, as they saw them,
//! so what goes to the engine is what was on the screen, however the thing has changed since.

use flab_runner::run::{Request, State};
use flab_runner::talk::Card;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{About, Body, Ref, Status, Visit, Waiting};
use crate::tools::Tools;
use crate::{Core, Error, Result, goal};

/// How much of a thing is on a card, and so goes with the message, in bytes.
const CARD: usize = 20 * 1024;
/// The card with the notes of a product has all that goes in full and the list.
const NOTES_CARD: usize = 100 * 1024;
/// How much of a longer one the engine can read afterwards.
const WHOLE: usize = 200_000;
/// All cards of one message, with what can be read of them.
const MOST_TEXT: usize = 1_000_000;
/// Of what a person writes in one message, in bytes.
const MOST_WORDS: usize = 200_000;
/// The most cards with one message.
const MOST_CARDS: usize = 10;
/// The most comments with one message, apart from those.
const MOST_COMMENTS: usize = 50;
/// In characters.
const LONGEST_TITLE: usize = 200;

/// The things to make cards of.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAlong {
    pub things: Vec<Ref>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Along {
    /// In the order of the things.
    pub cards: Vec<Card>,
    /// Those that there is no card for, and why.
    pub left_out: Vec<LeftOut>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LeftOut {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub reason: String,
}

/// A card for each thing, as it is now.
pub async fn cards(tools: &Tools, core: &Core, wanted: NewAlong) -> Result<Along> {
    if wanted.things.len() > MOST_CARDS {
        return Err(too_many());
    }
    let mut along = Along {
        cards: Vec::new(),
        left_out: Vec::new(),
    };
    for thing in wanted.things {
        // Only a ticket is told apart by its address. A work item is on the one it was made from.
        let mut url = None;
        let made = match thing.kind.as_str() {
            "flab/ticket" => match tools.ticket(&thing.connection, &thing.id).await {
                Ok(ticket) => {
                    url = ticket["url"].as_str().map(str::to_owned);
                    let (title, text) = ticket_card(&thing, &ticket);
                    Ok((title, text, 0))
                }
                Err(error) => Err(error),
            },
            _ if thing.connection != "local" => Err(Error::NotFound(format!(
                "Flab doesn’t know the connection {:?}",
                thing.connection
            ))),
            "flab/note" => {
                let made = match core.notes_cards_of_product(&thing.id).await {
                    Ok(made) => made,
                    // A product without notes has none to leave out.
                    Err(Error::NotFound(_)) if thing.id.starts_with('+') => continue,
                    Err(error @ (Error::NotFound(_) | Error::Conflict(_) | Error::Invalid(_))) => {
                        along.left_out.push(LeftOut {
                            reference: thing,
                            reason: error.to_string(),
                        });
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                // They are chosen to fit already, and aren't cut.
                for made in made {
                    let about = Ref {
                        id: made.id,
                        ..thing.clone()
                    };
                    along.cards.push(Card {
                        about: Some(serde_json::to_value(&about).expect("it is valid JSON")),
                        url: None,
                        title: made.title,
                        text: made.text,
                        whole: None,
                        lost: None,
                        comment: None,
                    });
                }
                continue;
            }
            goal::NOTES => {
                let made = core.notes_card(&thing.id).await;
                made.map(|(title, text)| (title, text, 0))
            }
            "flab/factory" => tools.factory(&thing.id).await.and_then(|shown| {
                let text = shown.text.ok_or_else(|| {
                    Error::Conflict("the file of this factory can’t be shown".to_owned())
                })?;
                let about = format!("`{}` in your Flab repository", shown.file);
                Ok((
                    format!("File: {}", shown.file),
                    format!("{about}:\n\n{text}"),
                    0,
                ))
            }),
            _ => {
                let (core, thing) = (core.clone(), thing.clone());
                let made = tokio::task::spawn_blocking(move || {
                    let card = core.card_of(&thing)?;
                    let on = (thing.kind == "flab/work").then(|| core.ticket_of_work(&thing.id));
                    Ok((card, on.transpose()?.flatten()))
                })
                .await;
                made.map_err(|error| Error::Failed(error.to_string()))?
                    .map(|(card, on)| {
                        url = on;
                        card
                    })
            }
        };
        match made {
            Ok((title, text, lost)) => {
                let card = card(thing, &title, &text, lost);
                along.cards.push(Card { url, ..card });
            }
            Err(error @ (Error::NotFound(_) | Error::Conflict(_) | Error::Invalid(_))) => {
                along.left_out.push(LeftOut {
                    reference: thing,
                    reason: error.to_string(),
                });
            }
            Err(error) => return Err(error),
        }
    }
    Ok(along)
}

fn too_many() -> Error {
    Error::Invalid(format!("at most {MOST_CARDS} things go with one message"))
}

/// Whether a message can be taken: its own words and its cards.
pub(crate) fn check_message(text: &str, along: &[Card]) -> Result<()> {
    if text.len() > MOST_WORDS {
        let message = format!(
            "the text of a message is at most {MOST_WORDS} bytes. This one is {}",
            text.len()
        );
        return Err(Error::Invalid(message));
    }
    check(along)
}

/// Whether these can be the cards of a message. Only a person sends one, so this is against mistakes:
/// what an engine can read with a card has to be what the card says it is a part of.
pub(crate) fn check(along: &[Card]) -> Result<()> {
    let comments = along.iter().filter(|card| card.comment.is_some()).count();
    if along.len() - comments > MOST_CARDS {
        return Err(too_many());
    }
    if comments > MOST_COMMENTS {
        let message = format!("at most {MOST_COMMENTS} comments go with one message");
        return Err(Error::Invalid(message));
    }
    let mut all = 0;
    for card in along {
        let title = &card.title;
        let is_line = !title.trim().is_empty()
            && title.chars().count() <= LONGEST_TITLE
            && !title.contains(breaks_a_line);
        if !is_line {
            let message =
                format!("the title of a card is one line of 1 to {LONGEST_TITLE} characters");
            return Err(Error::Invalid(message));
        }
        let about = card.about.clone().map(serde_json::from_value::<Ref>);
        if matches!(about, Some(Err(_))) {
            return Err(Error::Invalid(
                "`about` of a card isn't a reference".to_owned(),
            ));
        }
        let is_of_notes = matches!(&about, Some(Ok(about)) if about.kind == "flab/note");
        let most = if is_of_notes { NOTES_CARD } else { CARD };
        let fits = match &card.whole {
            None => card.text.len() <= most,
            Some(whole) => whole.len() <= WHOLE && card.text == cut(whole, CARD),
        };
        if !fits {
            let message = "the card isn’t as Flab made it. Make it again".to_owned();
            return Err(Error::Invalid(message));
        }
        let comment = card.comment.as_deref();
        if comment.is_some_and(|one| one.trim().is_empty() || one.len() > CARD) {
            let message = format!("a comment has 1 to {CARD} bytes");
            return Err(Error::Invalid(message));
        }
        all += card.text.len()
            + card.whole.as_ref().map_or(0, String::len)
            + comment.map_or(0, str::len);
    }
    if all > MOST_TEXT {
        let message = "that is too much text for one message. Remove a card".to_owned();
        return Err(Error::Invalid(message));
    }
    Ok(())
}

fn breaks_a_line(c: char) -> bool {
    c.is_control() || c == '\u{2028}' || c == '\u{2029}'
}

/// `lost` is what was left out of `text` already.
fn card(about: Ref, title: &str, text: &str, mut lost: u64) -> Card {
    let title: String = title
        .chars()
        .map(|c| if breaks_a_line(c) { ' ' } else { c })
        .take(LONGEST_TITLE)
        .collect();
    let whole = (text.len() > CARD).then(|| {
        if text.len() <= WHOLE {
            return text.to_owned();
        }
        // It's in the first line, so it is on the card too.
        let note = format!(
            "[This is {} bytes long. Flab has only its beginning and its end.]\n",
            text.len()
        );
        lost += (text.len() - (WHOLE - note.len())) as u64;
        let rest = cut(text, WHOLE - note.len());
        note + &rest
    });
    Card {
        about: Some(serde_json::to_value(about).expect("it is valid JSON")),
        url: None,
        title,
        text: whole
            .as_deref()
            .map_or_else(|| text.to_owned(), |whole| cut(whole, CARD)),
        whole,
        lost: (lost > 0).then_some(lost),
        comment: None,
    }
}

/// The beginning and the end of a text that is longer than `most` bytes, and how much is missing.
fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    // Room for the line in the middle.
    let half = most.saturating_sub(100) / 2;
    let mut end = half;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut start = text.len() - half;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let missing = start - end;
    format!(
        "{}\n[… Flab left out {missing} bytes here …]\n{}",
        &text[..end],
        &text[start..]
    )
}

impl Core {
    /// The title and the text of a card for something that Flab keeps itself.
    fn card_of(&self, thing: &Ref) -> Result<(String, String, u64)> {
        let id = thing.id.as_str();
        let made = match thing.kind.as_str() {
            "flab/evidence" => return self.evidence_card(id),
            "flab/product" => self.product_card(id),
            "flab/work" => self.work_card(id),
            "flab/run" => self.run_card(id),
            "flab/conversation" => self.conversation_card(id),
            "flab/tool" => self.tool_card(id),
            kind if kind.starts_with("flab/") => Err(Error::NotFound(format!(
                "Flab has no card for a {}",
                &kind[5..]
            ))),
            kind => self.record_card(kind, id),
        };
        made.map(|(title, text)| (title, text, 0))
    }

    fn product_card(&self, name: &str) -> Result<(String, String)> {
        let product = self.settings()?.product(name)?;
        let mut text = format!("Name: {}\n", product.name);
        for repository in &product.repositories {
            text += &format!("Repository: {repository}\n");
        }
        for check in &product.checks {
            text += &format!("Check `{}`: `{}`\n", check.name, check.command);
        }
        if let Some(factory) = &product.factory {
            text += &format!("Factory: {}@{}\n", factory.factory, factory.commit);
        }
        Ok((format!("Product: {name}"), text))
    }

    fn work_card(&self, id: &str) -> Result<(String, String)> {
        let work = self.work(id)?;
        let state = serde_json::to_value(work.state).expect("it is valid JSON");
        let mut text = format!("State: {}\n", state.as_str().unwrap_or_default());
        if let Some(product) = &work.product {
            text += &format!("Product: {product}\n");
        }
        if let Some(step) = &work.next_step {
            text += &format!("Next step: {step}\n");
        }
        if let Some(waiting) = &work.waiting_for {
            let waiting = match waiting {
                Waiting::Person { name } | Waiting::Deployment { name } => name.clone(),
                Waiting::Date { date } => date.to_string(),
                Waiting::Text { text } => text.clone(),
            };
            text += &format!("Waits for: {waiting}\n");
        }
        if let Some(source) = &work.source {
            text += &format!("Made from: {} {}\n", source.kind, source.id);
            if let Some(url) = &source.url {
                text += &format!("At: {url}\n");
            }
        }
        text += &format!("\n{}", work.text.trim_end());
        Ok((format!("Work item: {}", work.title), text))
    }

    fn run_card(&self, id: &str) -> Result<(String, String)> {
        let run = self.run(id)?;
        let summary = &run.summary;
        let state = match &summary.state {
            State::Queued => "queued".to_owned(),
            State::Running => "running".to_owned(),
            State::Waiting { .. } => "waiting for an answer".to_owned(),
            State::Finished { result, .. } => {
                let result = serde_json::to_value(result).expect("it is valid JSON");
                result.as_str().unwrap_or("finished").to_owned()
            }
            State::Unknown => "unknown".to_owned(),
        };
        let mut text = format!("State: {state}\n");
        if let State::Finished {
            reason: Some(reason),
            ..
        } = &summary.state
        {
            text += &format!("Why: {reason}\n");
        }
        if let State::Waiting { question } = &summary.state {
            text += &format!("Stage `{}` asks: {}\n", question.stage, question.text);
        }
        if let Some(product) = &summary.product {
            text += &format!("Product: {product}\n");
        }
        if let Some(factory) = &summary.factory {
            text += &format!("Factory: {factory}\n");
        }
        // What the run was given, which the item may not say any more.
        let request = Request::load(&self.folder(id)?);
        let work_item = request.map_or_else(|_| summary.title.clone(), |request| request.work_item);
        text += &format!("\n# Work item\n\n{}\n\n# Stages\n\n", work_item.trim());
        if run.visits.is_empty() {
            text += "None has begun.\n";
        }
        for (number, visit) in run.visits.iter().enumerate() {
            text += &stage_of(number + 1, visit);
        }
        for problem in &summary.problems {
            text += &format!("Problem: {problem}\n");
        }
        Ok((format!("Run: {}, {state}", summary.title), text))
    }

    /// What was said in it, without the steps and without what other agents said to the main one.
    fn conversation_card(&self, id: &str) -> Result<(String, String)> {
        let dir = self.conversation_folder(id)?;
        let about = self.conversation(id)?.summary;
        let (_, texts) = self.entry_index()?.texts(&dir, id, 0)?;
        let mut text = String::new();
        if let Some(product) = &about.product {
            text += &format!("Product: {product}\n");
        }
        text += "Only what was said, without the steps.\n";
        for said in texts.iter().filter(|said| said.agent == "main") {
            let who = if said.kind == "message" {
                "The person"
            } else {
                "The agent"
            };
            text += &format!("\n# {who}\n\n{}\n", said.text.trim());
        }
        Ok((format!("Conversation: {}", about.title), text))
    }

    fn evidence_card(&self, id: &str) -> Result<(String, String, u64)> {
        // Room is left for the line that says where it is from.
        let half = (WHOLE as u64 - 1_000) / 2;
        let first = self.evidence(id, 0, half)?;
        let size = first.size;
        let (about, mut text) = split(first.body);
        let mut lost = 0;
        // A part can end well before its limit, such as after the last line that fits.
        if let Some(end) = first.next {
            if size <= 2 * half {
                text = split(self.evidence(id, 0, size)?.body).1;
            } else {
                // The end of a log counts as much as its beginning.
                let from = (size - half).max(end);
                let last = self.evidence(id, from, half)?;
                let missing = from - end;
                lost = missing;
                if missing > 0 {
                    text += &format!("\n[… Flab left out {missing} bytes here …]\n");
                }
                text += &split(last.body).1;
            }
        }
        let of = id.split_once('/').map_or(id, |(of, _)| of);
        let (kind, name) = if self.index()?.has_conversation(of)? {
            ("conversation", self.conversation(of)?.summary.title)
        } else {
            ("run", self.run(of)?.summary.title)
        };
        // The title says whose it is: every run has a diff.
        let title = format!("{about} of the {kind} “{name}”");
        let text = format!("From the {kind} “{name}”.\n\n{text}");
        Ok((title, text, lost))
    }

    fn record_card(&self, kind: &str, id: &str) -> Result<(String, String)> {
        let record = self.record(kind, id)?;
        let said = ["title", "name", "text"].iter().find_map(|field| {
            let text = record.data.get(*field)?.as_str()?;
            text.lines().find(|line| !line.trim().is_empty())
        });
        let title = format!("{kind}: {}", said.unwrap_or(id));
        let data = serde_json::to_string_pretty(&Value::Object(record.data));
        let data = data.expect("it is valid JSON");
        Ok((title, format!("{kind} {id:?}, as Flab keeps it:\n\n{data}")))
    }
}

fn split(body: Body) -> (String, String) {
    match body {
        Body::Diff { patch } => ("Diff".to_owned(), patch),
        Body::Check { name, log, .. } => (format!("Output of {name}"), log),
        Body::Log { name, text } => (format!("Log: {name}"), text),
    }
}

fn stage_of(number: usize, visit: &Visit) -> String {
    let outcome = visit.outcome.as_deref().unwrap_or("no outcome yet");
    let mut text = format!("{number}. `{}`: {outcome}\n", visit.stage);
    for evidence in &visit.evidence {
        if let About::Check { name, status, .. } = &evidence.about {
            let status = match status {
                Status::Passed => "passed",
                Status::Failed => "failed",
                Status::Unknown => "has no result",
            };
            text += &format!("   Check `{name}` {status}\n");
        }
    }
    text
}

fn ticket_card(thing: &Ref, ticket: &Value) -> (String, String) {
    let field = |name: &str| ticket.get(name).and_then(Value::as_str);
    let title = field("title").unwrap_or_default();
    let mut text = String::new();
    let fields = [
        ("url", "Address"),
        ("state", "State"),
        ("container", "In"),
        ("milestone", "Milestone"),
        ("changed", "Changed"),
    ];
    for (name, says) in fields {
        if let Some(value) = field(name) {
            text += &format!("{says}: {value}\n");
        }
    }
    for (name, says) in [("people", "People"), ("labels", "Labels")] {
        if let Some(values) = ticket.get(name).and_then(Value::as_array) {
            let values: Vec<_> = values.iter().filter_map(Value::as_str).collect();
            if !values.is_empty() {
                text += &format!("{says}: {}\n", values.join(", "));
            }
        }
    }
    text += &format!("\n# {title}\n");
    if let Some(body) = field("text") {
        text += &format!("\n{}", body.trim_end());
        if ticket.get("text_is_cut") == Some(&Value::Bool(true)) {
            text += "\n[The text was longer than this.]";
        }
    }
    (format!("Ticket {}: {title}", thing.id), text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing() -> Ref {
        Ref::work("a")
    }

    #[test]
    fn a_long_text_has_its_beginning_and_end_and_says_how_much_is_missing() {
        let text = format!("first\n{}\nlast", "añ".repeat(20_000));
        let made = card(thing(), "Long", &text, 0);
        assert_eq!(made.whole.as_deref(), Some(text.as_str()));
        assert!(made.text.len() <= CARD, "{}", made.text.len());
        assert!(made.text.starts_with("first\n") && made.text.ends_with("\nlast"));
        let missing = made.text.split("left out ").nth(1).unwrap();
        let missing: usize = missing.split(' ').next().unwrap().parse().unwrap();
        let line = format!("\n[… Flab left out {missing} bytes here …]\n");
        assert_eq!(made.text.len() - line.len() + missing, text.len());
        check(std::slice::from_ref(&made)).unwrap();

        let short = card(thing(), "Short\nTitle", "x\u{200b}y", 0);
        assert_eq!(
            (short.title.as_str(), short.text.as_str()),
            ("Short Title", "x\u{200b}y")
        );
        assert_eq!(short.whole, None);

        let huge = card(thing(), "Huge", &"z".repeat(3 * WHOLE), 0);
        assert!(huge.lost.is_some_and(|lost| lost >= 2 * WHOLE as u64));
        assert!(huge.whole.as_ref().unwrap().len() <= WHOLE);
        assert!(
            huge.text.starts_with("[This is 600000 bytes long."),
            "{}",
            &huge.text[..80]
        );
        check(&[huge]).unwrap();
    }

    #[test]
    fn a_ticket_is_on_its_card_with_who_wrote_what_where() {
        let ticket = serde_json::json!({
            "title": "It rounds", "url": "https://example.com/318", "state": "open",
            "labels": ["bug"], "people": ["kim"], "text": "Each line.", "text_is_cut": true,
        });
        let (title, text) = ticket_card(&Ref::local("flab/ticket", "shop#318".into()), &ticket);
        assert_eq!(title, "Ticket shop#318: It rounds");
        assert_eq!(
            text,
            "Address: https://example.com/318\nState: open\nPeople: kim\nLabels: bug\n\
             \n# It rounds\n\nEach line.\n[The text was longer than this.]"
        );
    }

    #[test]
    fn a_card_that_flab_didnt_make_so_is_refused() {
        let good = card(thing(), "Long", &"x".repeat(2 * CARD), 0);
        let bad = |change: fn(&mut Card)| {
            let mut card = good.clone();
            change(&mut card);
            check(&[card]).unwrap_err().to_string()
        };
        bad(|card| card.text = "something else".into());
        bad(|card| card.text = "y".repeat(2 * CARD));
        bad(|card| card.title = "two\nlines".into());
        bad(|card| card.title = " ".into());
        bad(|card| card.about = Some(Value::from("not a reference")));
        assert!(check(&vec![good.clone(); MOST_CARDS + 1]).is_err());
        bad(|card| card.comment = Some(" ".into()));
        let comment = Card {
            comment: Some("Round it".into()),
            ..card(thing(), "cart.js L25", "+  total()", 0)
        };
        check(&vec![comment.clone(); MOST_COMMENTS]).unwrap();
        assert!(check(&vec![comment; MOST_COMMENTS + 1]).is_err());
        let large = card(thing(), "Large", &"y".repeat(WHOLE), 0);
        assert!(check(&vec![large; 6]).is_err());
    }
}
