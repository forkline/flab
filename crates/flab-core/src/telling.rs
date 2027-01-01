//! When Flab tells the person with a notification that a conversation waits for them, and in which
//! words. See `docs/decisions/0061-a-conversation.md#when-it-tells-you`.
//!
//! [`Telling`] decides, and shows nothing itself. `notify.rs` in `flab` does what it returns.

use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

use flab_factory::is_unseen;
use flab_runner::harness;
use flab_runner::talk::{self, State};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

use crate::attention::Attended;
use crate::looking::Looking;
use crate::{ConversationSummary, Core, Result};

/// What a notification says of a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Asks,
    Answered,
    /// It failed or was interrupted, or a message can't be sent.
    Stuck,
}

/// How one conversation stands.
#[derive(Clone, Debug)]
pub struct Standing {
    id: String,
    /// What waits in it for the person. Nothing while it works, or after "Stop".
    kind: Option<Kind>,
    /// It only grows, whenever something comes for the person. Missing if nobody can say, because its
    /// folder can't be read.
    mark: Option<u64>,
    started: Option<Timestamp>,
    /// The mark up to which the person pressed "Done" or "Later".
    dealt: u64,
    /// How often a person answered, wrote or stopped it. See [`ConversationSummary::replies`].
    replies: usize,
}

impl Standing {
    fn of(one: &ConversationSummary, attended: Option<&Attended>) -> Self {
        let kind = match one.state {
            _ if one.closing.is_some() => None,
            Some(State::Asking) => Some(Kind::Asks),
            _ if one.held.is_some() => Some(Kind::Stuck),
            None | Some(State::Working) => None,
            Some(State::Interrupted) => Some(Kind::Stuck),
            _ if one.failed.is_some() => Some(Kind::Stuck),
            _ => one.answered.map(|_| Kind::Answered),
        };
        let done = attended.and_then(|one| one.done.as_ref());
        let later = attended.and_then(|one| one.later.as_ref());
        let dealt = done.map(|done| done.seen).max(later.map(|one| one.seen));
        Self {
            id: one.reference.id.clone(),
            kind,
            mark: one.state.map(|_| one.mark),
            started: one.started,
            dealt: dealt.unwrap_or(0),
            replies: one.replies,
        }
    }
}

#[derive(Debug)]
struct Known {
    /// Nothing up to this mark is told: it was there before, or the person dealt with it.
    seen: u64,
    mark: u64,
    /// Since when Flab knows this mark.
    since: Instant,
    /// What the person was told, until they deal with it.
    told: Option<Kind>,
    replies: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Tell {
        id: String,
        kind: Kind,
    },
    /// Other words in the one that still stands there, without a sound.
    Change {
        id: String,
        kind: Kind,
    },
    Close(String),
}

/// What was told. Each conversation is told once, until the person looks at it or deals with it in
/// another way. So there are never more notifications than conversations that wait.
#[derive(Debug)]
pub struct Telling {
    begun: Timestamp,
    known: BTreeMap<String, Known>,
}

impl Telling {
    /// What is there at `begun` isn't told. The list shows it.
    pub fn new(begun: Timestamp) -> Self {
        Self {
            begun,
            known: BTreeMap::new(),
        }
    }

    /// What to do now that the conversations stand like this.
    pub fn step(&mut self, all: &[Standing], looking: &Looking, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        let there: HashSet<_> = all.iter().map(|one| one.id.as_str()).collect();
        self.known.retain(|id, known| {
            let stays = there.contains(id.as_str());
            if !stays && known.told.is_some() {
                actions.push(Action::Close(id.clone()));
            }
            stays
        });
        for one in all {
            actions.extend(self.step_one(one, looking, now));
        }
        actions
    }

    fn step_one(&mut self, one: &Standing, looking: &Looking, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        // What stood before stays so until it can be read again.
        let Some(mark) = one.mark else {
            return actions;
        };
        let was_before = one.started.is_none_or(|at| at < self.begun);
        let known = self.known.entry(one.id.clone()).or_insert_with(|| Known {
            seen: if was_before { mark } else { 0 },
            mark,
            since: now,
            told: None,
            replies: one.replies,
        });
        // While the same still waits, such as a question beside a new message, nobody dealt with it.
        let goes_on = one.kind.is_none() || mark > known.mark;
        let replied = one.replies > known.replies && goes_on;
        // This is about what Flab knew until now. What came since is new.
        if replied || one.dealt >= known.mark || looking.has_seen(&one.id, known.since) {
            known.seen = known.mark;
            known.replies = one.replies;
            if known.told.take().is_some() {
                actions.push(Action::Close(one.id.clone()));
            }
        }
        known.seen = known.seen.max(one.dealt);
        if mark > known.mark {
            (known.mark, known.since) = (mark, now);
        }
        let Some(kind) = one.kind else {
            return actions;
        };
        let id = one.id.clone();
        match known.told {
            None if mark > known.seen && !looking.may_see(&id, now) => {
                known.told = Some(kind);
                actions.push(Action::Tell { id, kind });
            }
            Some(told) if told != kind => {
                known.told = Some(kind);
                actions.push(Action::Change { id, kind });
            }
            _ => {}
        }
        actions
    }
}

/// What a notification shows, as plain text on one line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub body: String,
}

impl Words {
    fn of(kind: Kind, engine: &str, below: String) -> Self {
        // The name is from the person's settings. Nothing in a title can be escaped, and some
        // desktops read markup there.
        let engine = harness::title_of(engine);
        let is_plain = |c: &char| !matches!(c, '<' | '>' | '&') && !c.is_control() && !is_unseen(*c);
        let engine: String = engine.chars().filter(is_plain).collect();
        let title = match kind {
            Kind::Asks => format!("{engine} asks you something"),
            Kind::Answered => format!("{engine} has answered"),
            Kind::Stuck => format!("{engine} couldn't go on"),
        };
        Self { title, body: below }
    }

    /// The same for a desktop that reads markup in the body, which then shows it as it is.
    pub fn escaped(mut self) -> Self {
        let body = self.body.replace('&', "&amp;");
        self.body = body.replace('<', "&lt;").replace('>', "&gt;");
        self
    }
}

/// What is below the sentence: a name that the person gave, or else where and when it began. Never
/// anything of its text.
fn below(named: Option<String>, product: Option<&str>, started: &Zoned) -> String {
    named.unwrap_or_else(|| {
        let began = started.strftime("begun on %-d %b at %H:%M");
        match product {
            Some(product) => format!("{product} · {began}"),
            None => began.to_string(),
        }
    })
}

impl Core {
    /// Whether the person wants notifications.
    pub fn wants_to_be_told(&self) -> Result<bool> {
        Ok(self.settings()?.notifications.unwrap_or(true))
    }

    /// Whether Flab can show any here, for "Settings".
    pub fn can_notify(&self, can: bool) {
        self.shared.can_notify.store(can, Relaxed);
    }

    /// How all conversations stand.
    pub fn standings(&self) -> Result<Vec<Standing>> {
        let all = self.index()?.conversations()?;
        let attention = self.attention_of_person()?.conversations;
        let of = |one| Standing::of(one, attention.get(&one.reference.id));
        Ok(all.iter().map(of).collect())
    }

    /// The words for a notification. They have nothing of what was said in a conversation, also not
    /// its title, unless the person gave it that name on the page.
    pub fn words(&self, id: &str, kind: Kind) -> Result<Words> {
        // Only the id of one that is there is used as a path.
        let dir = self.conversation_folder(id)?;
        let look = talk::Watch::default().look(&dir)?;
        let started = look.about.at.to_zoned(TimeZone::system());
        let below = below(look.named, look.about.product.as_deref(), &started);
        Ok(Words::of(kind, &look.about.engine.name, below))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The conversations of a test, and its clock.
    struct Bench {
        telling: Telling,
        looking: Looking,
        now: Instant,
        all: Vec<Standing>,
    }

    impl Bench {
        fn new(all: Vec<Standing>) -> Self {
            let mut bench = Self {
                telling: Telling::new("2027-01-01T12:00:00Z".parse().unwrap()),
                looking: Looking::default(),
                now: Instant::now(),
                all,
            };
            assert_eq!(bench.step(), [], "what was there before isn't told");
            bench
        }

        /// What there is to do a second later.
        fn step(&mut self) -> Vec<Action> {
            self.now += Duration::from_secs(1);
            self.telling.step(&self.all, &self.looking, self.now)
        }

        fn one(&mut self, id: &str) -> &mut Standing {
            self.all.iter_mut().find(|one| one.id == id).unwrap()
        }

        /// Something comes in it.
        fn comes(&mut self, id: &str, kind: Kind) {
            let one = self.one(id);
            one.mark = one.mark.map(|mark| mark + 10);
            one.kind = Some(kind);
        }

        /// The person looks at it in a page, or at nothing.
        fn looks_at(&mut self, conversations: &[&str]) {
            self.looking.hears("page", conversations, self.now);
        }
    }

    fn working(id: &str) -> Standing {
        Standing {
            id: id.to_owned(),
            kind: None,
            mark: Some(0),
            started: Some("2027-01-01T09:00:00Z".parse().unwrap()),
            dealt: 0,
            replies: 1,
        }
    }

    fn tell(id: &str, kind: Kind) -> Action {
        let id = id.to_owned();
        Action::Tell { id, kind }
    }

    fn close(id: &str) -> Action {
        Action::Close(id.to_owned())
    }

    #[test]
    fn a_conversation_is_told_once_until_somebody_deals_with_it() {
        let deals: [fn(&mut Bench); 4] = [
            |bench| {
                bench.looks_at(&["a"]);
                bench.now += Duration::from_secs(1);
                bench.looks_at(&[]);
            },
            // "Done" or "Later".
            |bench| bench.one("a").dealt = bench.one("a").mark.unwrap(),
            // Such as with `flab answer`.
            |bench| {
                bench.one("a").replies += 1;
                bench.one("a").kind = None;
            },
            // The next question is there before Flab looks again.
            |bench| {
                bench.one("a").replies += 1;
                bench.comes("a", Kind::Asks);
            },
        ];
        for (number, deal) in deals.into_iter().enumerate() {
            let mut bench = Bench::new(vec![working("a")]);
            bench.comes("a", Kind::Asks);
            assert_eq!(bench.step(), [tell("a", Kind::Asks)]);
            // It goes on by itself and asks again and again.
            for _ in 0..100 {
                bench.one("a").kind = None;
                assert_eq!(bench.step(), []);
                bench.comes("a", Kind::Asks);
                assert_eq!(bench.step(), []);
            }
            // A message doesn't answer the question that is open.
            bench.one("a").replies += 1;
            assert_eq!(bench.step(), []);

            deal(&mut bench);
            if number < 3 {
                assert_eq!(bench.step(), [close("a")], "{number}");
                assert_eq!(bench.step(), [], "{number}");
                bench.comes("a", Kind::Asks);
                assert_eq!(bench.step(), [tell("a", Kind::Asks)], "{number}");
            } else {
                assert_eq!(bench.step(), [close("a"), tell("a", Kind::Asks)]);
            }
        }
    }

    #[test]
    fn the_one_that_stands_there_changes_its_words() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [tell("a", Kind::Asks)]);
        bench.comes("a", Kind::Answered);
        let change = Action::Change {
            id: "a".to_owned(),
            kind: Kind::Answered,
        };
        assert_eq!(bench.step(), [change]);
        // Deleted.
        bench.all.clear();
        assert_eq!(bench.step(), [close("a")]);
    }

    #[test]
    fn what_was_there_before_is_not_told() {
        let mut old = working("a");
        old.mark = Some(30);
        old.kind = Some(Kind::Asks);
        // This one can't be read at first.
        let mut unread = old.clone();
        unread.id = "b".to_owned();
        (unread.mark, unread.kind, unread.started) = (None, None, None);
        let mut bench = Bench::new(vec![old.clone(), unread]);
        old.id = "b".to_owned();
        bench.all[1] = old.clone();
        assert_eq!(bench.step(), []);

        // One that began since is new, also if it asks already when Flab first sees it.
        old.id = "c".to_owned();
        old.started = Some("2027-01-01T12:00:00Z".parse().unwrap());
        bench.all.push(old);
        assert_eq!(bench.step(), [tell("c", Kind::Asks)]);
        // One that can't be read for a moment stays as it was.
        let before = bench.one("c").clone();
        (bench.one("c").mark, bench.one("c").kind) = (None, None);
        assert_eq!(bench.step(), []);
        *bench.one("c") = before;
        assert_eq!(bench.step(), []);
    }

    #[test]
    fn what_somebody_looks_at_is_not_told_while_their_page_is_there() {
        let mut bench = Bench::new(vec![working("a"), working("b")]);
        bench.looks_at(&["a", "b"]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), []);
        // The page says it once more, so the person saw the question. Then they go.
        bench.now += Duration::from_secs(15);
        bench.looks_at(&["b"]);
        assert_eq!(bench.step(), []);
        // The browser crashes, so this is the last word of the page.
        bench.comes("b", Kind::Asks);
        bench.now += Duration::from_secs(37);
        assert_eq!(bench.step(), []);
        assert_eq!(bench.step(), [tell("b", Kind::Asks)]);
    }

    #[test]
    fn it_says_what_happened_in_flabs_own_words() {
        for (kind, engine, title) in [
            (Kind::Asks, "claude", "Claude Code asks you something"),
            (Kind::Answered, "claude", "Claude Code has answered"),
            (Kind::Stuck, "claude", "Claude Code couldn't go on"),
            (Kind::Asks, "<b>my\u{202e}</b>\n&", "bmy/b asks you something"),
        ] {
            assert_eq!(Words::of(kind, engine, String::new()).title, title);
        }
        let at: Zoned = "2027-01-02T09:05[UTC]".parse().unwrap();
        let named = "<i>Mine</i> & yours";
        let below_it = below(Some(named.to_owned()), Some("shop"), &at);
        assert_eq!(below_it, named);
        let escaped = Words::of(Kind::Asks, "claude", below_it).escaped();
        assert_eq!(escaped.body, "&lt;i&gt;Mine&lt;/i&gt; &amp; yours");
        let began = "begun on 2 Jan at 09:05";
        assert_eq!(below(None, Some("shop"), &at), format!("shop · {began}"));
        assert_eq!(below(None, None, &at), began);
    }
}
