//! Which conversations wait for the person, for what, and in which order. See
//! `docs/decisions/0019-today.md#the-queue-one-after-the-other`.
//!
//! The page has the same rules in `ui/tool/src/queue.ts`, and both run
//! `tests/queue-cases.json`.

use flab_runner::talk::State;
use jiff::{SignedDuration, Timestamp};
use serde::Serialize;

use crate::ConversationSummary;
use crate::attention::Attended;

/// After a week, what stopped or came back is only old. What waits for an answer never is.
const RECENTLY: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Why one is in the queue. The first of them comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Pinned,
    Asks,
    /// It failed or was interrupted, or a message can't be sent.
    Stopped,
    /// It has answered.
    Back,
}

impl Reason {
    pub fn words(self) -> &'static str {
        match self {
            Self::Pinned => "Pinned by you",
            Self::Asks => "It asks and can’t go on",
            Self::Stopped => "It stopped half way",
            Self::Back => "It came back",
        }
    }

    /// What waits in it for the person, whatever they did with it. Nothing while it works, or after
    /// "Stop".
    pub(crate) fn of(one: &ConversationSummary) -> Option<Self> {
        match one.state {
            _ if one.closing.is_some() => None,
            Some(State::Asking) => Some(Self::Asks),
            _ if one.held.is_some() => Some(Self::Stopped),
            None | Some(State::Working) => None,
            Some(State::Interrupted) => Some(Self::Stopped),
            _ if one.failed.is_some() => Some(Self::Stopped),
            _ => one.answered.map(|_| Self::Back),
        }
    }
}

/// One conversation, and what the person did with it.
#[derive(Clone, Copy, Debug)]
pub struct Standing<'a> {
    pub conversation: &'a ConversationSummary,
    pub attended: Option<&'a Attended>,
    /// When the person last had it on the screen.
    pub opened: Option<Timestamp>,
}

/// Those that wait for the person, the next one first.
pub fn queue<'a>(
    all: impl IntoIterator<Item = Standing<'a>>,
    now: Timestamp,
) -> Vec<(&'a ConversationSummary, Reason)> {
    let mut found: Vec<_> = all
        .into_iter()
        .filter_map(|one| Some((one.conversation, place(one, now)?)))
        .collect();
    found.sort_by_key(|(_, place)| *place);
    found
        .into_iter()
        .map(|(one, (reason, _))| (one, reason))
        .collect()
}

/// Its reason, and since when, which is the order within a reason.
fn place(one: Standing, now: Timestamp) -> Option<(Reason, Timestamp)> {
    let Standing {
        conversation,
        attended,
        opened,
    } = one;
    let attended = attended.cloned().unwrap_or_default();
    let mark = conversation.mark;
    let works = conversation.state == Some(State::Working) && conversation.held.is_none();
    if conversation.closing.is_some() || conversation.state.is_none() || works {
        return None;
    }
    if attended.done.is_some_and(|done| done.seen >= mark) {
        return None;
    }
    let mut since = conversation
        .since
        .or(conversation.changed)
        .or(conversation.started)
        .unwrap_or_default();
    if let Some(later) = attended.later.filter(|later| later.seen >= mark) {
        // It waits again since the moment that the person chose.
        since = later.until.filter(|until| *until <= now)?;
    }
    if let Some(pinned) = attended.pinned {
        return Some((Reason::Pinned, pinned));
    }
    let reason = Reason::of(conversation)?;
    let asks = conversation.state == Some(State::Asking) || conversation.held.is_some();
    let is_old = now.duration_since(since) >= RECENTLY;
    // Looking at it doesn't make an interrupted one go on.
    let counts_when_seen = conversation.state == Some(State::Interrupted);
    let is_seen = !counts_when_seen && opened.is_some_and(|opened| opened >= since);
    (asks || !is_old && !is_seen).then_some((reason, since))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::Deserialize;
    use serde_json::{Map, Value, json};

    use super::*;

    #[derive(Deserialize)]
    struct Case {
        name: String,
        now: Timestamp,
        conversations: Vec<One>,
        /// Each with its reason, the next one first.
        answer: Vec<(String, String)>,
    }

    #[derive(Deserialize)]
    struct One {
        id: String,
        #[serde(default)]
        did: Attended,
        opened: Option<Timestamp>,
        #[serde(flatten)]
        facts: Map<String, Value>,
    }

    fn cases() -> Vec<Case> {
        serde_json::from_str(include_str!("../tests/queue-cases.json")).unwrap()
    }

    fn summary(one: &One) -> ConversationSummary {
        let mut all = json!({
            "ref": {"connection": "local", "kind": "flab/conversation", "id": one.id},
            "title": one.id, "turns": 1, "runner": false,
            "usage": {"without_agents": 0}, "problems": [],
        });
        all.as_object_mut().unwrap().extend(one.facts.clone());
        serde_json::from_value(all).unwrap()
    }

    /// The page runs the same ones, in `ui/tests/queue.spec.ts`.
    #[test]
    fn all_cases() {
        let all = cases();
        assert!(all.len() > 15);
        for case in all {
            let summaries: Vec<_> = case.conversations.iter().map(summary).collect();
            let standings = summaries
                .iter()
                .zip(&case.conversations)
                .map(|(one, from)| Standing {
                    conversation: one,
                    attended: Some(&from.did),
                    opened: from.opened,
                });
            let found: Vec<_> = queue(standings, case.now)
                .into_iter()
                .map(|(one, reason)| (one.reference.id.clone(), reason.words().to_owned()))
                .collect();
            assert_eq!(found, case.answer, "{}", case.name);
        }
    }

    #[test]
    fn every_reason_has_a_case() {
        let mut found = BTreeMap::new();
        for (_, words) in cases().into_iter().flat_map(|case| case.answer) {
            *found.entry(words).or_insert(0) += 1;
        }
        for reason in [Reason::Pinned, Reason::Asks, Reason::Stopped, Reason::Back] {
            assert!(found.contains_key(reason.words()), "{reason:?}");
        }
    }
}
