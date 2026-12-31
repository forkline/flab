//! Running it when you finish: how far today's is, whether you are about to leave without it, and
//! whether the last day ended without it.

use flab_runner::asker::{Asker, Through, Who};
use flab_runner::run::{AgentState, State as RunState};
use flab_runner::talk::{self, Kind, State};
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;

use super::{DISMISSED, FAILED, Line, MADE, PUT_AWAY, Press, SKIPPED, Start, begun, only_a_person};
use crate::model::Ref;
use crate::{Conversation, ConversationFilter, Core, EntryFilter, Error, Filter, Result, index};

/// What counts as something done in Flab: a run, a conversation or a work item began or changed.
const DONE_IN_FLAB: &str = "('conversation.created', 'conversation.changed', 'run.created', \
                           'run.changed', 'work.created', 'work.changed', 'notes.changed')";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishState {
    /// A turn goes on, or something of it still works.
    Working,
    /// It waits for an answer.
    Asking,
    /// The turn ended with an answer, and Flab can't tell whether agents of it still work.
    Answered,
    /// The engine finished. This says nothing about how good its work is.
    Done,
    Failed,
}

/// How far the conversation of a start is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finish {
    pub conversation: Ref,
    pub state: FinishState,
    /// When it was started.
    pub at: Timestamp,
    /// What it asks, in the engine's words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub asks: Vec<String>,
    /// Why it failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Other runs and conversations that work on this computer, which pause when it sleeps.
    pub others: usize,
}

fn day_of(moment: Timestamp) -> Date {
    moment.to_zoned(TimeZone::system()).date()
}

/// Whether it was run on that day or later. A press that failed ran nothing.
fn ran_since(day: Date, lines: &[Line]) -> bool {
    begun(lines).any(|start| {
        let has = |kind| {
            lines
                .iter()
                .any(|line| line.kind == kind && line.key == start.key)
        };
        // The same press can fail first and work the next time.
        day_of(start.at) >= day && (!has(FAILED) || has(MADE))
    })
}

/// On Flab's page, or a command in your terminal, which could as well begin any conversation.
pub(super) fn may_press(by: &Asker) -> Result<()> {
    if by.who == Who::Account && by.through == Some(Through::Command) {
        return Ok(());
    }
    only_a_person(by)
}

impl Core {
    /// The last start of today that came to nothing, unless it ran meanwhile or somebody took the
    /// line away after it.
    pub(super) fn refused(
        &self,
        lines: &[Line],
        last: Option<&Start>,
        now: Timestamp,
    ) -> Option<Start> {
        let last = last.filter(|last| last.conversation.is_none())?;
        // Without a reason, a start takes a moment.
        let lost = now.duration_since(last.at).as_secs() > 120;
        let today = day_of(now);
        let of_it = lines
            .iter()
            .rposition(|line| line.kind == super::BEGUN || line.kind == SKIPPED)?;
        let put_away = lines[of_it..].iter().any(|line| line.kind == PUT_AWAY);
        let shown = (last.why.is_some() || lost)
            && day_of(last.at) == today
            && !put_away
            && !ran_since(today, lines);
        shown.then(|| last.clone())
    }

    /// Takes a start that came to nothing out of “Needs you”.
    pub fn dismiss_refused_start(&self, by: &Asker) -> Result<()> {
        only_a_person(by)?;
        let mut line = Line::new(PUT_AWAY, None);
        line.by = Some(by.clone());
        self.change_log(|_| Ok(Some(line)))
    }

    /// How far a conversation is. "Done" only when its turn has ended with an answer, nothing is
    /// asked, and nothing of it works any more.
    pub fn end_of_day_finish(&self, conversation: &Ref, at: Timestamp) -> Result<Finish> {
        let id = &conversation.id;
        let found = self.conversation(id)?;
        let (state, why, asks) = self.finish_of(&found)?;
        Ok(Finish {
            conversation: conversation.clone(),
            state,
            at,
            asks,
            why,
            others: self.others_that_work(id)?,
        })
    }

    fn finish_of(
        &self,
        found: &Conversation,
    ) -> Result<(FinishState, Option<String>, Vec<String>)> {
        let failed = |why: String| Ok((FinishState::Failed, Some(why), Vec::new()));
        let Some(more) = &found.more else {
            return failed("Flab can't read its conversation".to_owned());
        };
        if !more.open.is_empty() {
            let asks = more.open.iter().map(|open| {
                let title = match open.kind {
                    Kind::Permission => &open.request["toolCall"]["title"],
                    Kind::Form => &open.request["message"],
                };
                title.as_str().unwrap_or("something").to_owned()
            });
            return Ok((FinishState::Asking, None, asks.collect()));
        }
        let state = found.summary.state;
        let answered = found.summary.answered.is_some() && more.waiting.is_empty();
        let below = more.agents.iter().filter(|agent| agent.id != talk::MAIN);
        if state == Some(State::Working) || more.runs_on.is_some() {
            // Without an engine to ask, Flab only guesses that agents still work.
            let guesses = more.unasked && answered && more.runs_on.is_none();
            let now = if guesses {
                FinishState::Answered
            } else {
                FinishState::Working
            };
            return Ok((now, None, Vec::new()));
        }
        if state == Some(State::Interrupted) {
            let why = more.reason.clone();
            return failed(why.unwrap_or_else(|| "it was interrupted".to_owned()));
        }
        if let Some(why) = &found.summary.held {
            return failed(why.clone());
        }
        if found.summary.answered.is_none() || !more.waiting.is_empty() {
            let why = self.why_no_answer(&found.summary.reference.id)?;
            return failed(why.unwrap_or_else(|| "it ended without an answer".to_owned()));
        }
        // Flab gave up waiting for one, and can't say more than that.
        let mut below = below;
        if more.unasked && below.any(|agent| agent.state == AgentState::Unknown) {
            return Ok((FinishState::Answered, None, Vec::new()));
        }
        Ok((FinishState::Done, None, Vec::new()))
    }

    /// What the conversation says about its last turn.
    fn why_no_answer(&self, id: &str) -> Result<Option<String>> {
        let filter = EntryFilter {
            limit: Some(5),
            ..EntryFilter::default()
        };
        let page = self.entries(id, &filter)?;
        Ok(page
            .entries
            .iter()
            .rev()
            .find_map(|entry| match entry.get("what")?.as_str()? {
                "stopped" => Some("it was stopped".to_owned()),
                "turn_failed" => entry.get("text")?.as_str().map(str::to_owned),
                _ => None,
            }))
    }

    fn others_that_work(&self, this: &str) -> Result<usize> {
        let runs = self.list_runs(&Filter::default())?;
        let runs = runs.iter().filter(|run| run.state == RunState::Running);
        let mut count = runs.count();
        let all = self.list_conversations(&ConversationFilter::default())?;
        for one in all.conversations {
            let id = &one.reference.id;
            if id == this {
                continue;
            }
            let works = one.state == Some(State::Working)
                // Commands in the background work although no turn is open.
                || talk::has_runner(&self.conversations_dir().join(id))?
                    && self.conversation(id)?.more.is_some_and(|more| more.runs_on.is_some());
            count += usize::from(works);
        }
        Ok(count)
    }

    /// The conversation of today's run, or of an older one that still works or asks.
    pub(super) fn todays_finish(&self, lines: &[Line], now: Timestamp) -> Result<Option<Finish>> {
        let Some(last) = begun(lines).last() else {
            return Ok(None);
        };
        let Some(key) = &last.key else {
            return Ok(None);
        };
        let Some(id) = self.index()?.conversation_of(key)? else {
            return Ok(None);
        };
        let finish = self.end_of_day_finish(&Ref::conversation(&id), last.at)?;
        let goes_on = matches!(finish.state, FinishState::Working | FinishState::Asking);
        Ok((goes_on || day_of(last.at) == day_of(now)).then_some(finish))
    }

    /// Today's one, and whether it was there already: once a day, unless you press "Start another".
    pub async fn run_end_of_day(&self, by: &Asker) -> Result<(Finish, bool)> {
        may_press(by)?;
        let day = self.end_of_day(by).await?;
        if let Some(today) = day.today {
            return Ok((today, true));
        }
        // A time that can't be read doesn't keep a press from running it.
        if let (None, Some(problem)) = (&day.own, day.problem) {
            return Err(Error::Failed(problem));
        }
        let Some(own) = day.own else {
            return Err(Error::Conflict(
                "eod isn't set up. Set it on Flab's page: run `flab`, then \"eod\" in Commands"
                    .to_owned(),
            ));
        };
        let press = Press {
            press: day.press,
            set_at: own.set_at,
        };
        let conversation = self.start_end_of_day(press, by).await?;
        Ok((
            self.end_of_day_finish(&conversation, Timestamp::now())?,
            false,
        ))
    }

    /// Whether to ask before Flab stops: it is set up, something was done in Flab today, and it
    /// hasn't run today.
    pub fn end_of_day_is_due(&self, now: Timestamp) -> Result<bool> {
        if self.own_end_of_day()?.is_none() {
            return Ok(false);
        }
        let today = day_of(now);
        if ran_since(today, &self.end_of_day_log()?) {
            return Ok(false);
        }
        Ok(self.last_day_with_work(today.tomorrow().unwrap_or(today))? == Some(today))
    }

    /// The last day before today on which something was done, if it ended without running it, and
    /// nobody dismissed that.
    pub(super) fn missed_day(&self, lines: &[Line], now: Timestamp) -> Result<Option<Date>> {
        let Some(own) = self.own_end_of_day()? else {
            return Ok(None);
        };
        let Some(day) = self.last_day_with_work(day_of(now))? else {
            return Ok(None);
        };
        let dismissed = lines
            .iter()
            .any(|line| line.kind == DISMISSED && line.day >= Some(day));
        let was_set = day_of(own.set_at) <= day;
        Ok((was_set && !dismissed && !ran_since(day, lines)).then_some(day))
    }

    /// Takes away the line about that day, for good.
    pub fn dismiss_missed_day(&self, day: Date, by: &Asker) -> Result<()> {
        only_a_person(by)?;
        let mut line = Line::new(DISMISSED, None);
        line.day = Some(day);
        line.by = Some(by.clone());
        self.change_log(|_| Ok(Some(line)))
    }

    /// The latest day before `before` on which something was done.
    fn last_day_with_work(&self, before: Date) -> Result<Option<Date>> {
        let index = self.index()?;
        let query = format!("SELECT at FROM change WHERE type IN {DONE_IN_FLAB} ORDER BY seq DESC");
        let mut query = index.db.prepare(&query)?;
        let all = query.query_map([], index::json::<Timestamp>)?;
        for at in all {
            let day = day_of(at?);
            if day < before {
                return Ok(Some(day));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use jiff::ToSpan;
    use serde_json::json;

    use super::*;

    #[test]
    fn the_last_day_without_it_is_said_until_dismissed() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["true".into()]).unwrap();
        fs::write(data.join("settings.json"), json!({}).to_string()).unwrap();
        let now: Timestamp = "2026-12-24T12:00:00Z".parse().unwrap();
        let days_ago = |days: i64| now - (24 * days).hours();
        let did = |at: Timestamp| {
            core.index()
                .unwrap()
                .db
                .execute(
                    "INSERT INTO change (type, ref, at) VALUES ('work.created', '{}', ?)",
                    [index::to_json(&at)],
                )
                .unwrap();
        };
        let ask = |now| {
            core.missed_day(&core.end_of_day_log().unwrap(), now)
                .unwrap()
        };
        did(days_ago(3));
        assert_eq!(ask(now), None, "it isn't set up");
        fs::create_dir_all(data.join("automations")).unwrap();
        let own = json!({"message": "/eod", "engine": "opencode", "place": "empty",
                         "set_at": "2026-12-01T00:00:00Z"});
        fs::write(data.join("automations/eod.json"), own.to_string()).unwrap();
        assert_eq!(ask(now), Some(day_of(days_ago(3))));
        assert!(!core.end_of_day_is_due(now).unwrap(), "nothing done today");
        did(now);
        assert!(core.end_of_day_is_due(now).unwrap());

        let by = Asker::page(None);
        core.dismiss_missed_day(day_of(days_ago(3)), &by).unwrap();
        assert_eq!(ask(now), None);
        // The next day is about today, and a later one that ran says nothing.
        let tomorrow = days_ago(-1);
        assert_eq!(ask(tomorrow), Some(day_of(now)));
        core.change_log(|_| {
            let mut line = Line::new(super::super::BEGUN, Some("k".to_owned()));
            line.at = now;
            Ok(Some(line))
        })
        .unwrap();
        assert_eq!(ask(tomorrow), None);
        assert!(!core.end_of_day_is_due(now).unwrap(), "it ran today");
    }
}
