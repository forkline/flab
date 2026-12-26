//! Your own end of the day: a message of yours that starts a new conversation. See
//! `docs/decisions/0021-triggers-in-products.md#one-of-your-own`.
//!
//! `automations/eod.json` in the data folder says what it starts, and `automations/eod.jsonl` only
//! grows, with what was started:
//!
//! ```text
//! {"at":"...","type":"start.begun","by":{"who":"person","through":"page"},"key":"..."}
//! {"at":"...","type":"start.made","key":"...","conversation":"c4p9"}
//! {"at":"...","type":"start.failed","key":"...","why":"..."}
//! {"at":"...","type":"start.skipped","day":"2026-12-24","why":"..."}
//! ```
//!
//! It is for when you finish for the day, and a time is an extra. `close` has what is known about
//! leaving.
//!
//! The message goes to an engine with your rights. So only a person on Flab's page can write the
//! file, and only that page or `flab eod` in your terminal can run it: no tool, no agent, and no
//! program with Flab's token.
//!
//! **A time,** if the person set one, starts it by itself while `flab serve` runs, once on each of its
//! days at most. The start is written down first, under a lock, so that two servers or a restart
//! never start two. Up to 30 minutes late counts, and nothing is ever caught up.
//!
//! **One press, one conversation.** A press names the number of the starts that the page showed. A
//! second press of the same one, from a double click or another tab, finds the first and gives it
//! back. The start is written down before it happens.

use std::fs::{DirBuilder, File};
use std::io::{self, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

use flab_runner::Mode;
use flab_runner::asker::{self, Asker, Who};
use flab_runner::git;
use flab_runner::talk::{self, State};
use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::conversations::{NewPlace, claude_starts_of};
use crate::error::at;
use crate::lines::{self, to_line};
use crate::model::Ref;
use crate::{Core, Error, NewConversation, Result, along, new_id, when};

mod close;

pub use close::{Finish, FinishState};

const FILE: &str = "eod.json";
const LOG: &str = "eod.jsonl";
/// The title of its conversations.
const TITLE: &str = "End of the day";
/// The name of this automation, in the record of its conversations.
const NAME: &str = "eod";
/// So much later than its time still counts, such as after the computer slept.
const LATE: SignedDuration = SignedDuration::from_mins(30);

const BEGUN: &str = "start.begun";
const MADE: &str = "start.made";
const FAILED: &str = "start.failed";
const SKIPPED: &str = "start.skipped";
/// Somebody took away the line about a day that ended without it.
const DISMISSED: &str = "day.dismissed";
/// Somebody took away, from “Needs you”, that the start before it came to nothing.
const PUT_AWAY: &str = "start.dismissed";

/// Where it works, as for a new conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnPlace {
    Copy,
    Folder,
    Empty,
}

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnDay {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl From<Weekday> for OwnDay {
    fn from(day: Weekday) -> Self {
        match day {
            Weekday::Monday => Self::Mon,
            Weekday::Tuesday => Self::Tue,
            Weekday::Wednesday => Self::Wed,
            Weekday::Thursday => Self::Thu,
            Weekday::Friday => Self::Fri,
            Weekday::Saturday => Self::Sat,
            Weekday::Sunday => Self::Sun,
        }
    }
}

/// When it starts by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnTime {
    /// Such as `17:30`.
    pub at: String,
    pub days: Vec<OwnDay>,
    /// Such as `Europe/Madrid`.
    pub timezone: String,
}

impl OwnTime {
    fn check(&self) -> Result<(Time, TimeZone)> {
        let two = |text: &str| (text.len() == 2).then(|| text.parse::<i8>().ok()).flatten();
        let at = self.at.split_once(':');
        let at = at.and_then(|(hour, minute)| Time::new(two(hour)?, two(minute)?, 0, 0).ok());
        let at = at.ok_or_else(|| Error::Invalid("write the time like 17:30".to_owned()))?;
        if self.days.is_empty() {
            return Err(Error::Invalid("choose at least one day".to_owned()));
        }
        Ok((at, when::time_zone(Some(&self.timezone))?))
    }

    /// The moment of its time on a day, if it has one then. A time that the clock skips comes later
    /// by what it skips, and one that it has twice counts the first time.
    fn on(&self, day: Date) -> Option<Timestamp> {
        let (at, zone) = self.check().ok()?;
        if !self.days.contains(&day.weekday().into()) {
            return None;
        }
        let moment = day.to_datetime(at).to_zoned(zone).ok()?;
        Some(moment.timestamp())
    }

    fn day_of(&self, moment: Timestamp) -> Option<Date> {
        let (_, zone) = self.check().ok()?;
        Some(moment.to_zoned(zone).date())
    }

    /// The last day whose time has come.
    fn last_due(&self, now: Timestamp) -> Option<(Date, Timestamp)> {
        let today = self.day_of(now)?;
        (0..8).find_map(|back| {
            let day = today.checked_sub(back.days()).ok()?;
            let moment = self.on(day)?;
            (moment <= now).then_some((day, moment))
        })
    }

    /// The next moment that nothing was started or left out for.
    fn next(&self, now: Timestamp, lines: &[Line]) -> Option<Timestamp> {
        let today = self.day_of(now)?;
        (0..9).find_map(|ahead| {
            let day = today.checked_add(ahead.days()).ok()?;
            let moment = self.on(day)?;
            (moment > now && !self.is_used(day, lines)).then_some(moment)
        })
    }

    /// Today's time, if it was over when the file was saved today and nothing has started.
    fn passed(&self, now: Timestamp, own: &Own, lines: &[Line]) -> Option<Timestamp> {
        let (day, due) = self.last_due(now)?;
        let today = self.day_of(now) == Some(day) && self.day_of(own.set_at) == Some(day);
        (today && due <= own.set_at && !self.is_used(day, lines)).then_some(due)
    }

    /// Whether that day has had its start, by itself or by a press, or was left out. A press that
    /// came to nothing doesn't count.
    fn is_used(&self, day: Date, lines: &[Line]) -> bool {
        let came_to_nothing = |start: &Line| {
            let about = lines.iter().filter(|line| line.key == start.key);
            let kinds: Vec<_> = about.map(|line| line.kind.as_str()).collect();
            // The same press can fail first and work the next time.
            kinds.contains(&FAILED) && !kinds.contains(&MADE)
        };
        lines.iter().any(|line| match line.day {
            // It can have been late, after midnight. Then it isn't the start of the next day too.
            Some(its) => line.kind != DISMISSED && its == day,
            None => {
                line.kind == BEGUN && self.day_of(line.at) == Some(day) && !came_to_nothing(line)
            }
        })
    }
}

/// What the file says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    /// The first message, exactly as it is sent.
    pub message: String,
    pub engine: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    pub place: OwnPlace,
    /// One of the product's repositories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The ignored files that the person saw in the form. No others go into a private copy.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included: Vec<String>,
    /// What the repository started or used by itself, as the person saw it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<flab_claude::Starts>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub set_by: Option<Asker>,
    pub set_at: Timestamp,
    /// Missing until the person sets one. Then nothing starts by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<OwnTime>,
    /// The form said that the last conversation of the engine never asked before it acted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub never_asked: bool,
    /// The form said that it asked before changes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_before_changes: bool,
}

/// What Flab's form saves.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetOwn {
    pub message: String,
    pub engine: String,
    #[serde(default)]
    pub product: Option<String>,
    pub place: OwnPlace,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub included: Vec<String>,
    #[serde(default)]
    pub starts: Vec<flab_claude::Starts>,
    #[serde(default)]
    pub time: Option<OwnTime>,
    /// The form showed that the engine never asked the last time.
    #[serde(default)]
    pub never_asked: bool,
    /// The form showed that it asked before changes.
    #[serde(default)]
    pub asked_before_changes: bool,
}

/// A press of the button.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Press {
    /// [`EndOfDay::press`] as the page showed it.
    pub press: usize,
    /// [`Own::set_at`] of what the page showed, so that a press never starts something else.
    pub set_at: Timestamp,
}

/// What Flab's page shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EndOfDay {
    /// Missing until the person set it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<Own>,
    /// Why the file can't be used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// What the next press names.
    pub press: usize,
    /// The last start, or try of one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<Start>,
    /// The repository starts something else by itself than what the person saw.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub starts_changed: bool,
    /// A name after a `/` that the engine didn't list the last time. Missing if it listed it, and
    /// also if Flab doesn't know what it lists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlisted: Option<String>,
    /// When it starts next by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Timestamp>,
    /// How far today's one is. Missing if none was started today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub today: Option<Finish>,
    /// The last day that ended without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed: Option<Date>,
    /// A start of today that came to nothing, until it runs or somebody takes it away.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<Start>,
    /// Today's time had passed when it was saved, so it doesn't start by itself today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<Timestamp>,
    /// How much the engine asked the last time, as where a conversation is begun by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_mode: Option<Mode>,
}

/// One start, or one that didn't happen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Start {
    pub at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Asker>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conversation: Option<Ref>,
    /// Why there is no conversation. Without both, nobody knows yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Its time came, and nothing was tried.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Line {
    at: Timestamp,
    #[serde(rename = "type")]
    kind: String,
    /// The key of the conversation, which also says which start a later line is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    by: Option<Asker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    why: Option<String>,
    /// The day whose time this start is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    day: Option<Date>,
}

impl Line {
    fn new(kind: &str, key: Option<String>) -> Self {
        Self {
            at: Timestamp::now(),
            kind: kind.to_owned(),
            key,
            by: None,
            conversation: None,
            why: None,
            day: None,
        }
    }
}

/// A line that can't be read is left out. It can't start anything.
fn parse(bytes: &[u8]) -> Vec<Line> {
    let lines = bytes.split(|byte| *byte == b'\n');
    lines
        .filter_map(|line| serde_json::from_slice(line).ok())
        .collect()
}

fn begun(lines: &[Line]) -> impl Iterator<Item = &Line> {
    lines.iter().filter(|line| line.kind == BEGUN)
}

fn only_a_person(by: &Asker) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    Err(Error::NotAllowed(
        "only a person can say what their end of the day starts, on Flab's page, and run it"
            .to_owned(),
    ))
}

fn same_starts(one: &[flab_claude::Starts], other: &[flab_claude::Starts]) -> bool {
    one.iter().all(|it| other.contains(it)) && other.iter().all(|it| one.contains(it))
}

/// The name of the command that a message begins with. A path has more than one `/`.
fn command_of(message: &str) -> Option<&str> {
    let name = message.strip_prefix('/')?;
    let name = name.split(char::is_whitespace).next()?;
    (!name.is_empty() && !name.contains('/')).then_some(name)
}

impl Core {
    fn automations_dir(&self) -> PathBuf {
        self.data().join("automations")
    }

    /// What is set, and what came of it. Only for the person, because it is what they wrote.
    pub async fn end_of_day(&self, by: &Asker) -> Result<EndOfDay> {
        if matches!(by.who, Who::Tool { .. } | Who::Agent(_)) {
            let message = "what your end of the day starts is only for you";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let lines = self.end_of_day_log()?;
        let mut now = EndOfDay {
            own: None,
            problem: None,
            press: begun(&lines).count(),
            last: self.last_start(&lines)?,
            starts_changed: false,
            unlisted: None,
            next: None,
            today: self.todays_finish(&lines, Timestamp::now())?,
            missed: self.missed_day(&lines, Timestamp::now())?,
            refused: None,
            passed: None,
            last_mode: None,
        };
        now.refused = self.refused(&lines, now.last.as_ref(), Timestamp::now());
        match self.own_end_of_day() {
            Ok(None) => {}
            Ok(Some(own)) => {
                now.starts_changed = self.starts_changed(&own).await;
                let known = self.engine_commands(&own.engine, own.product.as_deref(), own.place)?;
                now.unlisted = command_of(&own.message)
                    .filter(|name| known.is_some_and(|known| !known.iter().any(|one| one == name)))
                    .map(str::to_owned);
                let time = own.time.as_ref();
                // Written by hand. Nothing would start, and nothing else would say so.
                let problem = time.and_then(|time| time.check().err());
                now.problem = problem.map(|error| error.to_string());
                now.next = time.and_then(|time| time.next(Timestamp::now(), &lines));
                now.passed = time.and_then(|time| time.passed(Timestamp::now(), &own, &lines));
                now.last_mode = self.last_mode(&own.engine)?;
                now.own = Some(own);
            }
            Err(error) => now.problem = Some(error.to_string()),
        }
        Ok(now)
    }

    /// Saves what the button starts. It starts nothing.
    pub fn set_end_of_day(&self, new: SetOwn, by: &Asker) -> Result<()> {
        self.set_end_of_day_at(new, by, Timestamp::now())
    }

    fn set_end_of_day_at(&self, new: SetOwn, by: &Asker, at_time: Timestamp) -> Result<()> {
        only_a_person(by)?;
        if let Some(time) = &new.time {
            time.check()?;
        }
        if new.message.trim().is_empty() {
            return Err(Error::Invalid("write the message first".to_owned()));
        }
        along::check_message(&new.message, &[])?;
        let settings = self.settings()?;
        if !settings.engines.contains_key(&new.engine) {
            let message = format!("there is no engine `{}`", new.engine);
            return Err(Error::Invalid(message));
        }
        if let Some(product) = &new.product {
            settings.product(product)?;
        } else if new.place != OwnPlace::Empty {
            return Err(Error::Invalid(
                "without a product, it works in an empty folder".to_owned(),
            ));
        }
        let empty = new.place == OwnPlace::Empty;
        let own = Own {
            message: new.message,
            engine: new.engine,
            product: new.product,
            place: new.place,
            repository: new.repository.filter(|_| !empty),
            included: if new.place == OwnPlace::Copy {
                new.included
            } else {
                Vec::new()
            },
            starts: if empty { Vec::new() } else { new.starts },
            set_by: Some(by.clone()),
            set_at: at_time,
            time: new.time,
            never_asked: new.never_asked,
            asked_before_changes: new.asked_before_changes,
        };
        let dir = self.automations_dir();
        let made = DirBuilder::new().recursive(true).mode(0o700).create(&dir);
        made.map_err(at(&dir))?;
        let path = dir.join(FILE);
        let new = tempfile::NamedTempFile::new_in(&dir);
        let mut file = new.map_err(at(&dir))?;
        let json = serde_json::to_vec_pretty(&own).expect("it is valid JSON");
        let written = file.write_all(&json);
        let written = written.and_then(|()| file.as_file().sync_all());
        written.map_err(at(&path))?;
        file.persist(&path)
            .map_err(|error| at(&path)(error.error))?;
        lines::sync_folder(&dir)
    }

    /// Back to Flab's own draft. What was started stays in the log.
    pub fn remove_end_of_day(&self, by: &Asker) -> Result<()> {
        only_a_person(by)?;
        let path = self.automations_dir().join(FILE);
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(&path)(error)),
            _ => lines::sync_folder(&self.automations_dir()),
        }
    }

    /// The button: a new conversation with the message, once for each press.
    pub async fn start_end_of_day(&self, press: Press, by: &Asker) -> Result<Ref> {
        close::may_press(by)?;
        let own = self
            .own_end_of_day()?
            .ok_or_else(|| Error::Conflict("your end of the day isn't set any more".to_owned()))?;
        if own.set_at != press.set_at {
            return Err(Error::Conflict(
                "it was changed since you saw it. Look at it, and press again".to_owned(),
            ));
        }
        let mut key = None;
        self.change_log(|lines| {
            let so_far: Vec<_> = begun(lines).collect();
            if let Some(earlier) = so_far.get(press.press) {
                key = earlier.key.clone();
                return Ok(None);
            }
            if press.press > so_far.len() {
                return Err(Error::Conflict("look at it again, and press".to_owned()));
            }
            let mut line = Line::new(BEGUN, Some(new_id()?));
            line.by = Some(by.clone());
            key.clone_from(&line.key);
            Ok(Some(line))
        })?;
        let key = key.ok_or_else(|| Error::Failed("the start has no key".to_owned()))?;
        self.make_start(&own, &key, by, None).await
    }

    /// Starts it if its time has come, and writes down why not if it can't. `flab serve` calls this
    /// every few seconds, with the time of the computer.
    pub async fn tick_end_of_day(&self, now: Timestamp) -> Result<()> {
        match self.own_end_of_day()? {
            Some(own) => self.start_at_its_time(own, now).await,
            None => Ok(()),
        }
    }

    async fn start_at_its_time(&self, own: Own, now: Timestamp) -> Result<()> {
        let Some(time) = &own.time else {
            return Ok(());
        };
        // Also a file that was changed by hand.
        time.check()?;
        let Some((day, due)) = time.last_due(now) else {
            return Ok(());
        };
        // A time that had passed when it was set isn't one that was missed.
        if due <= own.set_at || time.is_used(day, &self.end_of_day_log()?) {
            return Ok(());
        }
        let by = Asker {
            who: Who::Flab,
            through: None,
        };
        let mut key = None;
        self.change_log(|lines| {
            // Another server can have been here meanwhile, or the person.
            if time.is_used(day, lines) || !self.is_still(&own) {
                return Ok(None);
            }
            let mut line = if now.duration_since(due) > LATE {
                let why = format!("Flab wasn’t running at {}", time.at);
                Line {
                    why: Some(why),
                    ..Line::new(SKIPPED, None)
                }
            } else {
                key = Some(new_id()?);
                Line::new(BEGUN, key.clone())
            };
            // One that was left out is of its own time, and not of when somebody noticed.
            line.at = if line.kind == SKIPPED { due } else { now };
            line.by = Some(by.clone());
            line.day = Some(day);
            Ok(Some(line))
        })?;
        let Some(key) = key else {
            return Ok(());
        };
        let why = match self.reason_not_to(&own).await {
            // Looking at all that takes seconds.
            Ok(None) if !self.is_still(&own) => Some("it was changed at that moment".to_owned()),
            Ok(why) => why,
            Err(error) => Some(error.to_string()),
        };
        if let Some(why) = why {
            let mut line = Line::new(FAILED, Some(key));
            line.why = Some(why);
            return self.change_log(|_| Ok(Some(line)));
        }
        let automation = talk::Automation {
            name: NAME.to_owned(),
            set_by: own.set_by.clone(),
            set_at: own.set_at,
        };
        // Why it failed is in the log, where the person reads it.
        let _ = self.make_start(&own, &key, &by, Some(automation)).await;
        Ok(())
    }

    /// Whether the file still says the same.
    fn is_still(&self, own: &Own) -> bool {
        self.own_end_of_day()
            .is_ok_and(|now| now.as_ref() == Some(own))
    }

    /// What a person would see before sending this by hand, and would have to decide. Then it isn't
    /// sent without them.
    async fn reason_not_to(&self, own: &Own) -> Result<Option<String>> {
        if let Some(last) = self.last_conversation()? {
            let found = self.conversation(&last)?;
            let goes_on = found.more.is_some_and(|more| more.runs_on.is_some());
            if goes_on || matches!(found.summary.state, Some(State::Working | State::Asking)) {
                return Ok(Some(
                    "the one before still works or waits for you".to_owned(),
                ));
            }
        }
        let mut about = self.engines()?.about;
        let kind = about.get(&own.engine).and_then(|about| about.kind);
        if let Some(program) = about.remove(&own.engine).and_then(|about| about.missing) {
            return Ok(Some(format!("{program} isn’t on this computer")));
        }
        let check = self.engine_check(&own.engine).await?;
        if check.is_some_and(|check| check.signed_in == Some(false)) {
            return Ok(Some("Claude Code isn’t signed in".to_owned()));
        }
        let asks = self.last_mode(&own.engine)?.and_then(|mode| mode.asks);
        if !own.never_asked && asks.as_deref() == Some("never") {
            let why = "the engine’s last conversation never asked before it acted";
            return Ok(Some(why.to_owned()));
        }
        if own.asked_before_changes && asks.as_deref() == Some("files") {
            let why = "the engine’s last conversation changed files without asking, and it asked \
                       before changes when you saved. Look at it and save again";
            return Ok(Some(why.to_owned()));
        }
        let Some(product) = &own.product else {
            return Ok(None);
        };
        if own.place == OwnPlace::Empty {
            return Ok(None);
        }
        let now = self.place_of(product, own.repository.as_deref()).await?;
        if own.place == OwnPlace::Folder && !now.in_folder.is_empty() {
            let why = "another conversation works in your folder";
            return Ok(Some(why.to_owned()));
        }
        if kind == Some("claude") && !same_starts(&now.claude_starts, &own.starts) {
            let why = "what the repository starts by itself has changed since you set the time. \
                       Look at it and save again";
            return Ok(Some(why.to_owned()));
        }
        Ok(None)
    }

    fn last_mode(&self, engine: &str) -> Result<Option<Mode>> {
        let about = self.engines()?.about.remove(engine);
        Ok(about.and_then(|about| about.last_mode))
    }

    /// The conversation of the latest start that made one.
    fn last_conversation(&self) -> Result<Option<String>> {
        let lines = self.end_of_day_log()?;
        for line in begun(&lines).collect::<Vec<_>>().into_iter().rev() {
            if let Some(key) = &line.key
                && let Some(id) = self.index()?.conversation_of(key)?
            {
                return Ok(Some(id));
            }
        }
        Ok(None)
    }

    /// Makes the conversation of a start that is written down, and writes down what came of it.
    async fn make_start(
        &self,
        own: &Own,
        key: &str,
        by: &Asker,
        automation: Option<talk::Automation>,
    ) -> Result<Ref> {
        if let Some(id) = self.index()?.conversation_of(key)? {
            return Ok(Ref::conversation(&id));
        }
        let made = async {
            let new = self.conversation_of_own(own, key).await?;
            self.begin_talk(new, by, automation).await
        }
        .await;
        // It can be there although nothing works on it.
        let id = self.index()?.conversation_of(key)?;
        let line = match (&id, &made) {
            (Some(id), _) => {
                let mut line = Line::new(MADE, Some(key.to_owned()));
                line.conversation = Some(id.clone());
                line
            }
            (None, Err(error)) => {
                let mut line = Line::new(FAILED, Some(key.to_owned()));
                line.why = Some(error.to_string());
                line
            }
            (None, Ok(_)) => return Err(Error::Failed("the conversation is gone".to_owned())),
        };
        self.change_log(|_| Ok(Some(line)))?;
        match (id, made) {
            (_, Err(error)) => Err(error),
            (Some(id), Ok(_)) => Ok(Ref::conversation(&id)),
            (None, Ok(made)) => Ok(made.summary.reference),
        }
    }

    /// The same conversation as when it's begun by hand, with nothing that a person would have to
    /// choose or tick: no model, no mode, no files that aren't committed.
    async fn conversation_of_own(&self, own: &Own, key: &str) -> Result<NewConversation> {
        let repository = own.repository.clone();
        let place = match own.place {
            OwnPlace::Empty => NewPlace::Empty {},
            OwnPlace::Folder => NewPlace::Folder { repository },
            OwnPlace::Copy => {
                let settings = self.settings()?;
                let product = own.product.as_deref().unwrap_or_default();
                let product = settings.product(product)?;
                let (_, folder) = settings.one_repository_of(&product, repository.as_deref())?;
                let now = talk::checkout(folder).await?;
                // Those that the person saw and that are still there, and no others.
                let included = now.included.into_iter().map(|one| one.path);
                NewPlace::Copy {
                    repository,
                    commit: None,
                    taken: Vec::new(),
                    included: Some(included.filter(|one| own.included.contains(one)).collect()),
                }
            }
        };
        Ok(NewConversation {
            text: own.message.clone(),
            product: own.product.clone(),
            place: Some(place),
            engine: Some(own.engine.clone()),
            title: Some(TITLE.to_owned()),
            key: Some(key.to_owned()),
            ..NewConversation::default()
        })
    }

    /// Whether the repository starts something else by itself now. Not if Flab can't look: then the
    /// start says why.
    async fn starts_changed(&self, own: &Own) -> bool {
        let kind = self.engines().ok();
        let kind = kind.and_then(|all| all.about.get(&own.engine)?.kind);
        if kind != Some("claude") || own.place == OwnPlace::Empty {
            return false;
        }
        let Some(product) = &own.product else {
            return false;
        };
        // Only what it starts is looked at, because the page asks this again and again.
        let Ok(settings) = self.settings() else {
            return false;
        };
        let folder = settings.product(product).ok().and_then(|product| {
            let found = settings.one_repository_of(&product, own.repository.as_deref());
            found.ok().map(|(_, folder)| folder.to_owned())
        });
        let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
            return false;
        };
        let commit = git::resolve(&folder, "HEAD").await.ok();
        let now = claude_starts_of(&folder, commit.as_deref()).await;
        !same_starts(&now, &own.starts)
    }

    /// What an engine listed as commands, the last time that it worked in such a place. Missing if
    /// Flab doesn't know, which says nothing about what is there.
    pub fn engine_commands(
        &self,
        engine: &str,
        product: Option<&str>,
        place: OwnPlace,
    ) -> Result<Option<Vec<String>>> {
        let product = product.filter(|_| place != OwnPlace::Empty);
        let mut all = self.index()?.conversations()?;
        all.retain(|one| one.engine.as_deref() == Some(engine));
        all.sort_by_key(|one| std::cmp::Reverse(one.started));
        for one in all.into_iter().take(30) {
            let Ok(found) = self.conversation(&one.reference.id) else {
                continue;
            };
            let Some(more) = found.more else {
                continue;
            };
            // The commands of a repository are only there where the engine sees it.
            let here = match more.place {
                talk::Place::Empty => None,
                _ => found.summary.product.as_deref(),
            };
            if here == product && !more.commands.is_empty() {
                return Ok(Some(more.commands));
            }
        }
        Ok(None)
    }

    fn own_end_of_day(&self) -> Result<Option<Own>> {
        let path = self.automations_dir().join(FILE);
        let text = match std::fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            read => read.map_err(at(&path))?,
        };
        serde_json::from_slice(&text)
            .map(Some)
            .map_err(|error| Error::Failed(format!("Flab can't read {}: {error}", path.display())))
    }

    fn end_of_day_log(&self) -> Result<Vec<Line>> {
        let path = self.automations_dir().join(LOG);
        if !path.exists() {
            return Ok(Vec::new());
        }
        Ok(parse(&lines::read(&path)?))
    }

    /// Adds a line, while nobody else can, after looking at what is there.
    fn change_log(&self, decide: impl FnOnce(&[Line]) -> Result<Option<Line>>) -> Result<()> {
        let dir = self.automations_dir();
        let made = DirBuilder::new().recursive(true).mode(0o700).create(&dir);
        made.map_err(at(&dir))?;
        let path = dir.join(LOG);
        if !path.exists() {
            File::options()
                .append(true)
                .create(true)
                .open(&path)
                .map_err(at(&path))?;
            lines::sync_folder(&dir)?;
        }
        lines::change(&path, |bytes| {
            Ok(decide(&parse(bytes))?.map(|line| to_line(&line)))
        })
    }

    /// The last starts, the newest first, and also those that didn't happen.
    pub(crate) fn end_of_day_starts(&self, most: usize) -> Result<Vec<Start>> {
        let lines = self.end_of_day_log()?;
        let is_start = |line: &Line| line.kind == BEGUN || line.kind == SKIPPED;
        let starts = lines.iter().enumerate().rev();
        let starts = starts.filter(|(_, line)| is_start(line)).take(most);
        starts
            .filter_map(|(at, _)| {
                // Its own line, with what was written about it.
                let about = lines.iter().enumerate();
                let about = about.filter(|(other, line)| *other == at || !is_start(line));
                let about: Vec<_> = about.map(|(_, line)| line.clone()).collect();
                self.last_start(&about).transpose()
            })
            .collect()
    }

    fn last_start(&self, lines: &[Line]) -> Result<Option<Start>> {
        let is_start = |line: &&Line| line.kind == BEGUN || line.kind == SKIPPED;
        let Some(last) = lines.iter().rfind(is_start) else {
            return Ok(None);
        };
        let skipped = last.kind == SKIPPED;
        let why = if skipped {
            last.why.clone()
        } else {
            let mut about = lines.iter().filter(|line| line.key == last.key);
            let failed = about.find(|line| line.kind == FAILED);
            failed.and_then(|line| line.why.clone())
        };
        let id = match &last.key {
            // Also if Flab ended before it could write it down.
            Some(key) => self.index()?.conversation_of(key)?,
            None => None,
        };
        // A press of a page that hasn't looked again can start what failed at its time.
        let made_by = match &id {
            Some(id) => self.conversation(id)?.summary.started_by,
            None => None,
        };
        Ok(Some(Start {
            at: last.at,
            by: made_by.or_else(|| last.by.clone()),
            why: why.filter(|_| id.is_none()),
            conversation: id.map(|id| Ref::conversation(&id)),
            skipped,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::OpenOptionsExt;
    use std::thread;

    use serde_json::json;

    use super::*;

    /// A Flab with an engine that is there and never answers: conversations are made, and nobody
    /// works on them. The clock is made up.
    struct Flab {
        dir: tempfile::TempDir,
        core: Core,
        runtime: tokio::runtime::Runtime,
    }

    impl Flab {
        /// The person sets this on 1 January 2026, so that nothing later had passed by then.
        fn new(at: &str, days: &[OwnDay], zone: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let data = dir.path().join("flab");
            let core = Core::open(&data, vec!["true".into()]).unwrap();
            let settings = json!({"engines": {"opencode": ["true"]}});
            fs::write(data.join("settings.json"), settings.to_string()).unwrap();
            let flab = Self {
                dir,
                core,
                runtime: tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap(),
            };
            let time = OwnTime {
                at: at.to_owned(),
                days: days.to_vec(),
                timezone: zone.to_owned(),
            };
            flab.set("opencode", Some(time), "2026-01-01T00:00:00Z");
            flab
        }

        fn set(&self, engine: &str, time: Option<OwnTime>, at: &str) {
            let new = SetOwn {
                message: "/eod".to_owned(),
                engine: engine.to_owned(),
                product: None,
                place: OwnPlace::Empty,
                repository: None,
                included: Vec::new(),
                starts: Vec::new(),
                time,
                never_asked: false,
                asked_before_changes: false,
            };
            let by = Asker::page(None);
            let set = self.core.set_end_of_day_at(new, &by, at.parse().unwrap());
            set.unwrap();
        }

        fn tick(&self, at: &str) {
            let tick = self.core.tick_end_of_day(at.parse().unwrap());
            self.runtime.block_on(tick).unwrap();
        }

        fn engines(&self, engines: &serde_json::Value) {
            let file = self.core.data().join("settings.json");
            fs::write(file, json!({"engines": engines}).to_string()).unwrap();
        }

        /// A program that does this, and then ends well.
        fn program(&self, does: &str) -> PathBuf {
            let path = self.dir.path().join(new_id().unwrap());
            let mut options = File::options();
            let file = options.write(true).create_new(true).mode(0o700).open(&path);
            write!(file.unwrap(), "#!/bin/sh\n{does}\nexit 0\n").unwrap();
            path
        }

        fn press(&self, press: usize) -> Result<Ref> {
            let set_at = self.core.own_end_of_day()?.unwrap().set_at;
            let by = Asker::page(None);
            let start = self.core.start_end_of_day(Press { press, set_at }, &by);
            self.runtime.block_on(start)
        }

        fn last(&self) -> Start {
            let lines = self.core.end_of_day_log().unwrap();
            self.core.last_start(&lines).unwrap().unwrap()
        }

        fn conversations(&self) -> usize {
            let index = self.core.index().unwrap();
            index.conversations().unwrap().len()
        }

        /// What the log says, as `kind day`.
        fn log(&self) -> Vec<String> {
            let lines = self.core.end_of_day_log().unwrap();
            let lines = lines.iter().filter(|line| line.day.is_some());
            lines
                .map(|line| format!("{} {}", &line.kind[6..], line.day.unwrap()))
                .collect()
        }
    }

    const ALL: [OwnDay; 7] = [
        OwnDay::Mon,
        OwnDay::Tue,
        OwnDay::Wed,
        OwnDay::Thu,
        OwnDay::Fri,
        OwnDay::Sat,
        OwnDay::Sun,
    ];

    #[test]
    fn once_on_its_days_up_to_half_an_hour_late_and_never_caught_up() {
        // Monday, 2 November 2026. In Madrid it is UTC+1 then.
        let days = [OwnDay::Mon, OwnDay::Wed, OwnDay::Fri];
        let flab = Flab::new("17:30", &days, "Europe/Madrid");
        let time = flab.core.own_end_of_day().unwrap().unwrap().time;
        flab.set("opencode", time, "2026-11-01T12:00:00Z");
        flab.tick("2026-11-02T16:29:59Z");
        assert_eq!(flab.conversations(), 0);
        // The computer slept, and woke 29 minutes late.
        flab.tick("2026-11-02T16:59:00Z");
        assert_eq!(flab.conversations(), 1);
        // Every later look finds it done.
        for at in ["16:59:15", "17:30:00", "23:00:00"] {
            flab.tick(&format!("2026-11-02T{at}Z"));
        }
        // Tuesday isn't one of its days.
        flab.tick("2026-11-03T16:30:00Z");
        assert_eq!(flab.conversations(), 1);
        // On Wednesday it is 31 minutes late, and says so.
        flab.tick("2026-11-04T17:01:00Z");
        flab.tick("2026-11-04T17:02:00Z");
        assert_eq!(flab.conversations(), 1);
        let started = ["begun 2026-11-02", "skipped 2026-11-04"];
        assert_eq!(flab.log(), started);
        // Away for two weeks: only the last one is said, and nothing starts.
        flab.tick("2026-11-19T08:00:00Z");
        assert_eq!(flab.conversations(), 1);
        assert_eq!(flab.log()[2..], ["skipped 2026-11-18"]);
    }

    #[test]
    fn a_time_that_had_passed_when_it_was_set_is_not_missed() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let time = flab.core.own_end_of_day().unwrap().unwrap().time;
        flab.set("opencode", time, "2026-11-02T17:40:00Z");
        flab.tick("2026-11-02T17:41:00Z");
        flab.tick("2026-11-03T09:00:00Z");
        assert_eq!(flab.conversations(), 0);
        assert!(flab.log().is_empty());
        flab.tick("2026-11-03T17:30:00Z");
        assert_eq!(flab.conversations(), 1);
    }

    #[test]
    fn a_week_in_which_the_clocks_change() {
        // In Madrid, 2:30 doesn't exist on 29 March 2026, and exists twice on 25 October.
        let flab = Flab::new("02:30", &ALL, "Europe/Madrid");
        for (at, many) in [
            ("2026-03-28T01:30:00Z", 1),
            // 3:00 there, which is before the 3:30 that takes the place of 2:30.
            ("2026-03-29T01:00:00Z", 1),
            ("2026-03-29T01:30:00Z", 2),
            ("2026-03-30T00:30:00Z", 3),
            ("2026-10-25T00:30:00Z", 4),
            // The second 2:30.
            ("2026-10-25T01:30:00Z", 4),
            ("2026-10-26T01:30:00Z", 5),
        ] {
            flab.tick(at);
            assert_eq!(flab.conversations(), many, "{at}");
        }
        // And a time that isn't touched keeps the clock of the place.
        let flab = Flab::new("17:30", &ALL, "Europe/Madrid");
        flab.tick("2026-03-28T16:30:00Z");
        flab.tick("2026-03-29T15:30:00Z");
        assert_eq!(flab.conversations(), 2);
    }

    #[test]
    fn late_at_night_is_still_the_day_before() {
        let flab = Flab::new("23:50", &[OwnDay::Mon], "America/New_York");
        // Tuesday 00:10 there.
        flab.tick("2026-11-03T05:10:00Z");
        assert_eq!(flab.log(), ["begun 2026-11-02"]);
    }

    #[test]
    fn a_start_after_midnight_leaves_the_next_day_its_own() {
        let flab = Flab::new("23:50", &ALL, "UTC");
        flab.tick("2026-11-03T00:10:00Z");
        flab.tick("2026-11-03T23:50:00Z");
        assert_eq!(flab.log(), ["begun 2026-11-02", "begun 2026-11-03"]);
        assert_eq!(flab.conversations(), 2);
    }

    #[test]
    fn a_press_that_failed_and_then_worked_is_the_start_of_that_day() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        flab.engines(&json!({"mine": ["true"]}));
        let time = flab.core.own_end_of_day().unwrap().unwrap().time;
        flab.set("mine", time, "2026-01-01T00:00:00Z");
        flab.engines(&json!({}));
        assert!(flab.press(0).is_err());
        assert_eq!(flab.conversations(), 0);
        flab.engines(&json!({"mine": ["true"]}));
        // The same press, of a page that hasn't looked again.
        let _ = flab.press(0);
        assert_eq!(flab.conversations(), 1);
        let today = Timestamp::now().to_string();
        flab.tick(&format!("{}T17:30:00Z", &today[..10]));
        assert_eq!(flab.conversations(), 1);
    }

    #[test]
    fn a_press_after_a_time_that_failed_is_shown_as_the_persons() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        flab.engines(&json!({"opencode": ["flab-no-such-program"]}));
        flab.tick("2026-11-02T17:30:00Z");
        flab.engines(&json!({"opencode": ["true"]}));
        // The page still shows how it was before that time.
        let _ = flab.press(0);
        let last = flab.last();
        assert!(last.conversation.is_some());
        assert_eq!(last.by, Some(Asker::page(None)));
    }

    #[test]
    fn what_was_changed_or_removed_meanwhile_is_not_started() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let read = flab.core.own_end_of_day().unwrap().unwrap();
        let at = "2026-11-02T17:30:00Z".parse().unwrap();
        flab.set("opencode", None, "2026-11-02T17:29:59Z");
        let start = flab.core.start_at_its_time(read.clone(), at);
        flab.runtime.block_on(start).unwrap();
        flab.core.remove_end_of_day(&Asker::page(None)).unwrap();
        let start = flab.core.start_at_its_time(read, at);
        flab.runtime.block_on(start).unwrap();
        assert_eq!(flab.conversations(), 0);
        assert!(flab.log().is_empty());
    }

    #[test]
    fn what_is_removed_while_flab_looks_at_the_engine_is_not_started() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        // The person is as fast as this: Flab asks this program whether somebody is signed in.
        let file = flab.core.automations_dir().join(FILE);
        let claude = flab.program(&format!("[ \"$1\" = auth ] && rm '{}'", file.display()));
        let engine = json!({"opencode": ["none", "claude-acp", "--claude", claude]});
        flab.engines(&engine);
        flab.tick("2026-11-02T17:30:00Z");
        assert!(!file.exists());
        assert_eq!(flab.conversations(), 0);
        assert_eq!(flab.last().why.unwrap(), "it was changed at that moment");
    }

    #[test]
    fn it_does_not_start_while_claude_code_is_signed_out() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let claude = flab.program("[ \"$1\" = auth ] && exit 1");
        let engine = json!({"opencode": ["none", "claude-acp", "--claude", claude]});
        flab.engines(&engine);
        flab.tick("2026-11-02T17:30:00Z");
        assert_eq!(flab.conversations(), 0);
        assert_eq!(flab.last().why.unwrap(), "Claude Code isn’t signed in");
        // The same with somebody signed in.
        let claude = flab.program("");
        let engine = json!({"opencode": ["none", "claude-acp", "--claude", claude]});
        flab.engines(&engine);
        flab.tick("2026-11-03T17:30:00Z");
        assert_eq!(flab.conversations(), 1);
    }

    #[test]
    fn a_time_that_flab_cannot_use_is_said_on_the_page() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let file = flab.core.automations_dir().join(FILE);
        let own = fs::read_to_string(&file).unwrap();
        fs::write(&file, own.replace("17:30", "25:30")).unwrap();
        let by = Asker::page(None);
        let look = flab.core.end_of_day(&by);
        let day = flab.runtime.block_on(look).unwrap();
        assert_eq!(day.problem.unwrap(), "write the time like 17:30");
    }

    #[test]
    fn two_servers_and_a_restart_start_one() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let data = flab.dir.path().join("flab");
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    let other = Core::open(&data, vec!["true".into()]).unwrap();
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();
                    let at = "2026-11-02T17:30:00Z".parse().unwrap();
                    runtime.block_on(other.tick_end_of_day(at)).unwrap();
                });
            }
        });
        flab.tick("2026-11-02T17:31:00Z");
        assert_eq!(flab.conversations(), 1);
        assert_eq!(flab.log(), ["begun 2026-11-02"]);
    }

    #[test]
    fn a_start_that_was_begun_and_never_seen_to_end_is_not_tried_again() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let line = json!({"at": "2026-11-02T17:30:00Z", "type": "start.begun", "key": "k",
                          "by": {"who": "flab"}, "day": "2026-11-02"});
        let dir = flab.core.automations_dir();
        fs::write(dir.join(LOG), format!("{line}\n")).unwrap();
        flab.tick("2026-11-02T17:31:00Z");
        assert_eq!(flab.conversations(), 0);
        assert_eq!(flab.log(), ["begun 2026-11-02"]);
    }

    #[test]
    fn a_press_of_the_day_is_the_start_of_that_day() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let own = flab.core.own_end_of_day().unwrap().unwrap();
        let press = Press {
            press: 0,
            set_at: own.set_at,
        };
        let by = Asker::page(None);
        // Nothing works on it, which the press says. It is there all the same.
        let _ = flab
            .runtime
            .block_on(flab.core.start_end_of_day(press, &by));
        let today = Timestamp::now().to_string();
        let today = &today[..10];
        flab.tick(&format!("{today}T17:30:00Z"));
        assert_eq!(flab.conversations(), 1);
    }

    #[test]
    fn what_cannot_start_says_why_and_is_not_tried_again() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        let data = flab.dir.path().join("flab");
        let settings = json!({"engines": {"opencode": ["flab-no-such-program"]}});
        fs::write(data.join("settings.json"), settings.to_string()).unwrap();
        flab.tick("2026-11-02T17:30:00Z");
        flab.tick("2026-11-02T17:31:00Z");
        assert_eq!(flab.conversations(), 0);
        let last = flab.core.last_start(&flab.core.end_of_day_log().unwrap());
        let why = last.unwrap().unwrap().why.unwrap();
        assert_eq!(why, "flab-no-such-program isn’t on this computer");
    }

    #[test]
    fn it_is_off_until_a_time_is_set_and_a_wrong_one_is_refused() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        flab.set("opencode", None, "2026-01-01T00:00:00Z");
        flab.tick("2026-11-02T17:30:00Z");
        assert_eq!(flab.conversations(), 0);
        for (at, days, zone) in [
            ("7:30", &ALL[..], "UTC"),
            ("24:00", &ALL[..], "UTC"),
            ("17:30", &[][..], "UTC"),
            ("17:30", &ALL[..], "Nowhere/Town"),
        ] {
            let time = OwnTime {
                at: at.to_owned(),
                days: days.to_vec(),
                timezone: zone.to_owned(),
            };
            assert!(time.check().is_err(), "{at} {zone}");
        }
    }

    #[test]
    fn a_message_of_a_time_is_from_flab_and_says_which_automation() {
        let flab = Flab::new("17:30", &ALL, "UTC");
        flab.tick("2026-11-02T17:30:00Z");
        let all = flab.core.index().unwrap().conversations().unwrap();
        let one = &all[0];
        let flab_itself = Asker {
            who: Who::Flab,
            through: None,
        };
        assert_eq!(one.started_by, Some(flab_itself.clone()));
        let automation = one.automation.as_ref().unwrap();
        assert_eq!(automation.name, "eod");
        assert_eq!(automation.set_by, Some(Asker::page(None)));
        let folder = flab.core.conversations_dir().join(&one.reference.id);
        let said = talk::said(&folder).unwrap();
        assert_eq!(said[0].by, Some(flab_itself));
    }
}
