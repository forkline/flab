//! When Flab tells the person with a notification that a conversation asks or came back, and in
//! which words. See `docs/decisions/0061-a-conversation.md#when-it-tells-you`.
//!
//! [`Telling`] decides, and shows nothing itself: it gets how the conversations stand and the time,
//! and returns what there is to do. Whoever does it is `notify.rs` in `flab`.

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use flab_factory::is_unseen;
use flab_runner::harness;
use flab_runner::talk::{self, State};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};

use crate::attention::Attended;
use crate::looking::Looking;
use crate::{ConversationSummary, Core, Result};

/// So many notifications about one conversation each stand at once. The others share one.
const MOST_ALONE: usize = 3;
/// How often the same conversation is told until the person looks at it.
const MOST_TIMES: u32 = 3;
/// The shortest time between two of them.
const BETWEEN: Duration = Duration::from_secs(60);
/// How often Flab tells anything until the person looks at a conversation. After that it is silent.
const MOST_IN_ALL: usize = 12;
/// Some agents go on by themselves right after a turn.
const GOES_ON: Duration = Duration::from_secs(5);
/// A title can have 200 characters, and a product or an engine any number.
const LONGEST_NAME: usize = 80;

/// Why a conversation is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Asks,
    Answered,
    Failed,
    Interrupted,
    /// A message of the person can't be sent.
    Held,
    /// The person put it off until now.
    Back,
}

impl Kind {
    fn waits(self) -> Duration {
        match self {
            Self::Asks | Self::Held | Self::Back => Duration::ZERO,
            Self::Answered | Self::Failed | Self::Interrupted => GOES_ON,
        }
    }
}

/// How a conversation is, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    /// Nobody can say, because its folder can't be read.
    Unread,
    Works,
    /// Nothing works. Without a kind, there is nothing that it came back with, such as after "Stop".
    Rests(Option<Kind>),
}

/// How one conversation stands.
#[derive(Clone, Debug)]
pub struct Standing {
    id: String,
    how: How,
    /// It only grows, whenever something comes for the person.
    mark: u64,
    started: Option<Timestamp>,
    /// The mark up to which the person is done with it.
    done: Option<u64>,
    /// The mark up to which they put it off, and until when.
    later: Option<(u64, Option<Timestamp>)>,
}

impl Standing {
    fn of(one: &ConversationSummary, attended: Option<&Attended>) -> Self {
        let kind = match one.state {
            _ if one.held.is_some() => Some(Kind::Held),
            Some(State::Asking) => Some(Kind::Asks),
            Some(State::Interrupted) => Some(Kind::Interrupted),
            _ if one.failed.is_some() => Some(Kind::Failed),
            _ if one.answered.is_some() => Some(Kind::Answered),
            _ => None,
        };
        let how = match one.state {
            None => How::Unread,
            Some(_) if one.closing.is_some() => How::Rests(None),
            Some(State::Working) if one.held.is_none() => How::Works,
            Some(_) => How::Rests(kind),
        };
        let done = attended.and_then(|one| one.done.as_ref());
        let later = attended.and_then(|one| one.later.as_ref());
        Self {
            id: one.reference.id.clone(),
            how,
            mark: one.mark,
            started: one.started,
            done: done.map(|done| done.seen),
            later: later.map(|later| (later.seen, later.until)),
        }
    }

    pub fn works(&self) -> bool {
        self.how == How::Works
    }

    /// The person was done with what is there now, or put it off.
    fn is_dealt_with(&self) -> bool {
        let seen = self.done.max(self.later.map(|(seen, _)| seen));
        seen.is_some_and(|seen| seen >= self.mark)
    }
}

/// What came. The same is never told twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    /// The conversation's `mark`.
    Came(u64),
    /// It was put off until then.
    Back(Timestamp),
}

/// What waits for the person in one conversation.
#[derive(Clone, Copy, Debug)]
struct Matter {
    event: Event,
    kind: Kind,
    /// Since when Flab knows it.
    since: Instant,
}

/// Where a conversation is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Nowhere,
    /// In a notification of its own.
    Alone,
    /// In the one that several share.
    Shared,
}

#[derive(Debug, Default)]
struct Known {
    /// Nothing up to this mark is told: it was there before, or the person saw it.
    seen: u64,
    /// The same for what came back at a time.
    seen_back: Option<Timestamp>,
    matter: Option<Matter>,
    told: Option<Event>,
    /// How often, and when last, since the person looked at it.
    times: u32,
    last: Option<Instant>,
    place: Place,
    /// What its own notification says.
    says: Option<Kind>,
}

impl Known {
    fn event(&self, one: &Standing, now: Timestamp, begun: Timestamp) -> Option<(Event, Kind)> {
        let How::Rests(kind) = one.how else {
            return None;
        };
        if one.done.is_some_and(|seen| seen >= one.mark) {
            return None;
        }
        if let Some((seen, until)) = one.later
            && seen >= one.mark
        {
            let until = until?;
            let is_back = begun < until && until <= now && self.seen_back != Some(until);
            return is_back.then_some((Event::Back(until), Kind::Back));
        }
        let kind = kind?;
        (one.mark > self.seen).then_some((Event::Came(one.mark), kind))
    }

    /// The person saw what waited here.
    fn resolve(&mut self) {
        match self.matter.take().map(|matter| matter.event) {
            Some(Event::Came(mark)) => self.seen = self.seen.max(mark),
            Some(Event::Back(until)) => self.seen_back = Some(until),
            None => {}
        }
    }

    fn forget_times(&mut self) {
        (self.times, self.last) = (0, None);
    }

    fn may_tell(&self, now: Instant) -> bool {
        self.times < MOST_TIMES && self.last.is_none_or(|last| now >= last + BETWEEN)
    }
}

/// Which notification.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    /// The one of this conversation.
    One(String),
    /// The one that several share.
    Others,
}

/// What a notification says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Says {
    One {
        id: String,
        kind: Kind,
    },
    Others {
        count: usize,
        /// Others have one of their own.
        more: bool,
        /// Nothing else is told until the person looks at a conversation.
        last: bool,
    },
}

impl Says {
    pub fn spot(&self) -> Spot {
        match self {
            Self::One { id, .. } => Spot::One(id.clone()),
            Self::Others { .. } => Spot::Others,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// In the place of the one that is in this spot.
    Show {
        says: Says,
        /// Without a sound and without coming up once more, as far as the desktop can do that.
        quiet: bool,
    },
    Close(Spot),
}

/// The two clocks: one that only counts, and the one of the day.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub clock: Instant,
    pub time: Timestamp,
}

impl Now {
    pub fn read() -> Self {
        Self {
            clock: Instant::now(),
            time: Timestamp::now(),
        }
    }
}

/// What was told, and what still has to be.
#[derive(Debug)]
pub struct Telling {
    begun: Timestamp,
    /// Nothing was looked at yet.
    is_first: bool,
    known: BTreeMap<String, Known>,
    /// What the one that several share says, while it is there.
    others: Option<Says>,
    /// How many came up since the person looked at any conversation, and when the last one did.
    loud: usize,
    last_loud: Option<Instant>,
}

impl Telling {
    /// What is there now isn't told. The list shows it.
    pub fn new(now: Now) -> Self {
        Self {
            begun: now.time,
            is_first: true,
            known: BTreeMap::new(),
            others: None,
            loud: 0,
            last_loud: None,
        }
    }

    /// Whether something waits to be told, so that it's worth looking again soon.
    pub fn is_about_to_tell(&self) -> bool {
        self.known.values().any(|known| {
            let event = known.matter.map(|matter| matter.event);
            event.is_some() && event != known.told && known.times < MOST_TIMES
        })
    }

    /// What to do now that the conversations stand like this.
    pub fn step(&mut self, all: &[Standing], looking: &Looking, now: Now) -> Vec<Action> {
        let mut actions = Vec::new();
        let there: HashSet<&str> = all.iter().map(|one| one.id.as_str()).collect();
        self.known.retain(|id, known| {
            let stays = there.contains(id.as_str());
            if !stays && known.place == Place::Alone {
                actions.push(Action::Close(Spot::One(id.clone())));
            }
            stays
        });
        for one in all {
            self.look_at(one, looking, now);
        }
        self.is_first = false;
        for (id, known) in &mut self.known {
            if known.matter.is_none() && known.place != Place::Nowhere {
                if known.place == Place::Alone {
                    actions.push(Action::Close(Spot::One(id.clone())));
                }
                (known.place, known.says) = (Place::Nowhere, None);
            }
        }
        if let Some(last) = self.last_loud
            && looking.has_seen_any(last)
        {
            (self.loud, self.last_loud) = (0, None);
        }
        self.tell(looking, now, &mut actions);
        actions
    }

    /// Brings what is known of one up to date.
    fn look_at(&mut self, one: &Standing, looking: &Looking, now: Now) {
        // What stood before stays so until it can be read again.
        if one.how == How::Unread {
            return;
        }
        let was_before = self.is_first || one.started.is_none_or(|at| at < self.begun);
        let known = self.known.entry(one.id.clone()).or_insert_with(|| Known {
            seen: if was_before { one.mark } else { 0 },
            ..Known::default()
        });
        let before = known.matter;
        let event = known.event(one, now.time, self.begun);
        known.matter = event.map(|(event, kind)| Matter {
            event,
            kind,
            since: match before {
                Some(before) if before.event == event => before.since,
                _ => now.clock,
            },
        });
        if let Some(matter) = known.matter
            && looking.has_seen(&one.id, matter.since)
        {
            known.resolve();
            known.forget_times();
        }
        let looked = known
            .last
            .is_some_and(|last| looking.has_seen(&one.id, last));
        if looked || (known.matter.is_none() && one.is_dealt_with()) {
            known.forget_times();
        }
    }

    fn alone(&self) -> usize {
        let all = self.known.values();
        all.filter(|known| known.place == Place::Alone).count()
    }

    fn tell(&mut self, looking: &Looking, now: Now, actions: &mut Vec<Action>) {
        let is_due = |id: &str, matter: &Matter| {
            now.clock >= matter.since + matter.kind.waits() && !looking.may_see(id, now.clock)
        };
        let mut due: Vec<_> = self
            .known
            .iter()
            .filter_map(|(id, known)| {
                let matter = known.matter.filter(|matter| is_due(id, matter))?;
                let is_new = known.told != Some(matter.event) && known.may_tell(now.clock);
                is_new.then(|| (matter.since, id.clone()))
            })
            .collect();
        due.sort();
        // Several that go into the shared one at the same time come up once.
        let mut shared_loud = false;
        for (_, id) in due {
            let mut alone = self.alone();
            let Some(known) = self.known.get_mut(&id) else {
                continue;
            };
            let Some(matter) = known.matter else {
                continue;
            };
            known.told = Some(matter.event);
            known.times += 1;
            known.last = Some(now.clock);
            if self.loud >= MOST_IN_ALL {
                // Silent: only the number of the shared one still goes up.
                if known.place == Place::Nowhere {
                    known.place = Place::Shared;
                }
                continue;
            }
            // The last one is the shared one, so that it is there to go on with the number.
            let is_last = self.loud + usize::from(shared_loud) + 1 >= MOST_IN_ALL;
            if known.place == Place::Alone {
                alone -= 1;
            }
            if known.place != Place::Shared && alone < MOST_ALONE && !is_last {
                known.place = Place::Alone;
                known.says = Some(matter.kind);
                self.loud += 1;
                self.last_loud = Some(now.clock);
                actions.push(Action::Show {
                    says: Says::One {
                        id,
                        kind: matter.kind,
                    },
                    quiet: false,
                });
                continue;
            }
            if known.place == Place::Alone {
                actions.push(Action::Close(Spot::One(id)));
            }
            (known.place, known.says) = (Place::Shared, None);
            shared_loud = true;
        }
        if shared_loud {
            self.loud += 1;
            self.last_loud = Some(now.clock);
        }
        // One that stands says how things are now, also where it may not come up again.
        for (id, known) in &mut self.known {
            if let Some(matter) = known.matter.filter(|matter| is_due(id, matter))
                && known.place == Place::Alone
                && known.says != Some(matter.kind)
            {
                known.says = Some(matter.kind);
                actions.push(Action::Show {
                    says: Says::One {
                        id: id.clone(),
                        kind: matter.kind,
                    },
                    quiet: true,
                });
            }
        }
        self.tell_others(shared_loud, actions);
    }

    /// Brings the shared one up to date.
    fn tell_others(&mut self, loud: bool, actions: &mut Vec<Action>) {
        let all = self.known.values();
        let count = all.filter(|known| known.place == Place::Shared).count();
        if count == 0 {
            if self.others.take().is_some() {
                actions.push(Action::Close(Spot::Others));
            }
            return;
        }
        let says = Says::Others {
            count,
            more: self.alone() > 0,
            last: self.loud >= MOST_IN_ALL,
        };
        // One that isn't there any more doesn't come back without a word of its own. It said that
        // Flab is silent, if it is.
        let is_old = self.others.as_ref().is_some_and(|others| *others != says);
        if loud || is_old {
            self.others = Some(says.clone());
            actions.push(Action::Show { says, quiet: !loud });
        }
    }

    /// The one in this spot is gone: the person closed or pressed it, its time was over, or it
    /// couldn't be shown. What it said isn't told again.
    pub fn is_gone(&mut self, spot: &Spot) {
        match spot {
            Spot::One(id) => {
                if let Some(known) = self.known.get_mut(id)
                    && known.place == Place::Alone
                {
                    (known.place, known.says) = (Place::Nowhere, None);
                }
            }
            // Those in it still wait, so a next one counts them too.
            Spot::Others => self.others = None,
        }
    }

    /// The same for all of them, such as when nobody shows notifications any more.
    pub fn all_are_gone(&mut self) {
        for known in self.known.values_mut() {
            if known.place == Place::Alone {
                (known.place, known.says) = (Place::Nowhere, None);
            }
        }
        self.others = None;
    }
}

/// What a notification shows, as plain text on one line each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub body: String,
}

impl Words {
    fn of_one(kind: Kind, engine: Option<&str>, below: String) -> Self {
        let engine = engine.map(|name| name_of(&harness::title_of(name)));
        let engine = engine.filter(|engine| !engine.is_empty());
        let it = engine.as_deref().unwrap_or("A conversation");
        let title = match kind {
            Kind::Asks => format!("{it} asks you something"),
            Kind::Answered => format!("{it} has answered"),
            Kind::Failed => format!("{it} stopped without an answer"),
            Kind::Interrupted => "A conversation was interrupted".to_owned(),
            Kind::Held => match &engine {
                Some(engine) => format!("Your message to {engine} couldn't be sent"),
                None => "Your message couldn't be sent".to_owned(),
            },
            Kind::Back => "A conversation that you put off is back".to_owned(),
        };
        Self { title, body: below }
    }

    fn of_others(count: usize, more: bool, last: bool) -> Self {
        let more = if more { " more" } else { "" };
        let title = match count {
            1 if more.is_empty() => "A conversation waits for you".to_owned(),
            1 => "1 more conversation waits for you".to_owned(),
            _ => format!("{count}{more} conversations wait for you"),
        };
        let body = if last {
            "Flab is silent until you look at a conversation"
        } else {
            ""
        };
        Self {
            title,
            body: body.to_owned(),
        }
    }

    /// The same for a desktop that reads markup in the body, which then shows it as it is.
    pub fn escaped(&self) -> Self {
        let body = self.body.replace('&', "&amp;");
        Self {
            title: self.title.clone(),
            body: body.replace('<', "&lt;").replace('>', "&gt;"),
        }
    }
}

/// A name that somebody gave, on one line and without what can't be seen.
fn one_line(text: &str) -> String {
    let words = text.split(|c: char| c.is_whitespace() || c.is_control());
    let words = words.map(|word| word.chars().filter(|&c| !is_unseen(c)).collect::<String>());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let line = words.join(" ");
    match line.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

/// The name of an engine from the settings. It is in the title, which has no way to escape what
/// some desktops read as markup there.
fn name_of(engine: &str) -> String {
    one_line(&engine.replace(['<', '>', '&'], ""))
}

/// What is below the sentence: a name that the person gave, or else where and when it began. Never
/// anything of its text.
fn below(
    named: Option<&str>,
    product: Option<&str>,
    started: Option<Timestamp>,
    now: &Zoned,
) -> String {
    let named = named.map(one_line).filter(|name| !name.is_empty());
    if let Some(named) = named {
        return named;
    }
    let began = started.map(|at| {
        let at = at.to_zoned(now.time_zone().clone());
        let form = if at.date() == now.date() {
            "begun at %H:%M"
        } else if at.year() == now.year() {
            "begun on %-d %b at %H:%M"
        } else {
            "begun on %-d %b %Y at %H:%M"
        };
        at.strftime(form).to_string()
    });
    let product = product.map(one_line).filter(|name| !name.is_empty());
    let parts: Vec<_> = [product, began].into_iter().flatten().collect();
    parts.join(" · ")
}

impl Core {
    /// Whether the person wants notifications.
    pub fn wants_to_be_told(&self) -> Result<bool> {
        Ok(self.settings()?.notifications.unwrap_or(true))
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
    pub fn words(&self, says: &Says) -> Result<Words> {
        let (id, kind) = match says {
            Says::Others { count, more, last } => {
                return Ok(Words::of_others(*count, *more, *last));
            }
            Says::One { id, kind } => (id, *kind),
        };
        // Only the id of one that is there is used as a path.
        let dir = self.conversation_folder(id)?;
        let look = talk::Watch::default().look(&dir)?;
        let now = Timestamp::now().to_zoned(TimeZone::system());
        let below = below(
            look.named.as_deref(),
            look.about.product.as_deref(),
            Some(look.about.at),
            &now,
        );
        Ok(Words::of_one(kind, Some(&look.about.engine.name), below))
    }

    /// Says why Flab can show no notifications here, for "Settings". Nothing if it can.
    pub fn cannot_notify(&self, why: Option<String>) {
        *self.cannot_notify_why() = why;
    }

    pub(crate) fn why_no_notifications(&self) -> Option<String> {
        self.cannot_notify_why().clone()
    }

    fn cannot_notify_why(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        let why = self.shared.no_notifications.lock();
        why.expect("nobody panics while it is held")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The conversations of a test, and its clocks.
    struct Bench {
        telling: Telling,
        looking: Looking,
        begun: Now,
        now: Now,
        all: Vec<Standing>,
    }

    impl Bench {
        fn new(all: Vec<Standing>) -> Self {
            let now = Now {
                clock: Instant::now(),
                time: "2027-01-01T12:00:00Z".parse().unwrap(),
            };
            let mut bench = Self {
                telling: Telling::new(now),
                looking: Looking::default(),
                begun: now,
                now,
                all,
            };
            assert_eq!(bench.step(), [], "what was there before isn't told");
            bench
        }

        /// What there is to do right now.
        fn step(&mut self) -> Vec<Action> {
            self.telling.step(&self.all, &self.looking, self.now)
        }

        /// What there is to do from now until then, looking each second.
        fn wait(&mut self, seconds: u64) -> Vec<Action> {
            let mut actions = Vec::new();
            for _ in 0..seconds {
                let second = Duration::from_secs(1);
                self.now.clock += second;
                self.now.time += second;
                actions.extend(self.step());
            }
            actions
        }

        fn one(&mut self, id: &str) -> &mut Standing {
            self.all.iter_mut().find(|one| one.id == id).unwrap()
        }

        /// Something comes in it.
        fn comes(&mut self, id: &str, kind: Kind) {
            let one = self.one(id);
            one.mark += 10;
            one.how = How::Rests(Some(kind));
        }

        fn works(&mut self, id: &str) {
            self.one(id).how = How::Works;
        }

        /// The person looks at it in a page, or at nothing.
        fn looks_at(&mut self, conversations: &[&str]) {
            self.looking.hears("page", conversations, self.now.clock);
        }

        /// The person had a short look at it.
        fn glances_at(&mut self, id: &str) -> Vec<Action> {
            self.looks_at(&[id]);
            let mut actions = self.wait(1);
            self.looks_at(&[]);
            actions.extend(self.step());
            actions
        }

        fn time_in(&self, seconds: u64) -> Timestamp {
            self.now.time + Duration::from_secs(seconds)
        }
    }

    fn working(id: &str) -> Standing {
        Standing {
            id: id.to_owned(),
            how: How::Works,
            mark: 0,
            started: Some("2027-01-01T09:00:00Z".parse().unwrap()),
            done: None,
            later: None,
        }
    }

    fn many(count: usize) -> Vec<Standing> {
        (0..count).map(|number| working(&name(number))).collect()
    }

    fn name(number: usize) -> String {
        format!("c{number:02}")
    }

    fn one(id: &str, kind: Kind) -> Action {
        let id = id.to_owned();
        Action::Show {
            says: Says::One { id, kind },
            quiet: false,
        }
    }

    fn others(count: usize, more: bool, last: bool, quiet: bool) -> Action {
        Action::Show {
            says: Says::Others { count, more, last },
            quiet,
        }
    }

    fn close(id: &str) -> Action {
        Action::Close(Spot::One(id.to_owned()))
    }

    fn loud(actions: &[Action]) -> usize {
        let is_loud = |action: &&Action| matches!(action, Action::Show { quiet: false, .. });
        actions.iter().filter(is_loud).count()
    }

    #[test]
    fn what_comes_is_told_once_and_goes_away_when_it_goes_on() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
        assert_eq!(bench.wait(600), []);
        // Somebody answered it, such as with the command.
        bench.works("a");
        assert_eq!(bench.step(), [close("a")]);
        assert_eq!(bench.wait(600), []);
    }

    #[test]
    fn what_was_there_before_is_not_told() {
        let mut old = working("a");
        old.mark = 30;
        old.how = How::Rests(Some(Kind::Asks));
        let mut bench = Bench::new(vec![old.clone()]);
        assert_eq!(bench.wait(60), []);

        // It couldn't be read at first, and began long ago.
        let mut unread = old.clone();
        unread.how = How::Unread;
        unread.mark = 0;
        unread.started = None;
        let mut bench = Bench::new(vec![unread]);
        bench.all = vec![old];
        assert_eq!(bench.wait(60), []);

        // One that began since is new, also if it asks already when Flab first sees it.
        let mut new = working("b");
        new.started = Some(bench.begun.time);
        bench.all.push(new);
        bench.comes("b", Kind::Asks);
        assert_eq!(bench.step(), [one("b", Kind::Asks)]);
    }

    #[test]
    fn one_that_cannot_be_read_for_a_moment_stays_as_it_was() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
        let before = bench.all.clone();
        bench.one("a").how = How::Unread;
        bench.one("a").mark = 0;
        assert_eq!(bench.wait(10), []);
        bench.all = before;
        assert_eq!(bench.wait(10), []);
        // Deleted.
        bench.all.clear();
        assert_eq!(bench.step(), [close("a")]);
    }

    #[test]
    fn an_answer_waits_until_it_is_clear_that_the_agent_does_not_go_on() {
        for kind in [Kind::Answered, Kind::Failed, Kind::Interrupted] {
            let mut bench = Bench::new(vec![working("a")]);
            bench.comes("a", kind);
            assert_eq!(bench.step(), []);
            assert!(bench.telling.is_about_to_tell());
            assert_eq!(bench.wait(4), []);
            bench.works("a");
            assert_eq!(bench.wait(10), []);
            bench.comes("a", kind);
            assert_eq!(bench.step(), []);
            assert_eq!(bench.wait(4), []);
            assert_eq!(bench.wait(1), [one("a", kind)]);
            assert!(!bench.telling.is_about_to_tell());
        }
        for kind in [Kind::Asks, Kind::Held] {
            let mut bench = Bench::new(vec![working("a")]);
            bench.comes("a", kind);
            assert_eq!(bench.step(), [one("a", kind)]);
        }
    }

    #[test]
    fn what_comes_without_anything_for_the_person_is_not_told() {
        let mut bench = Bench::new(vec![working("a")]);
        // Such as after "Stop", which raises no mark.
        bench.one("a").how = How::Rests(Some(Kind::Answered));
        assert_eq!(bench.wait(10), []);
        // Or it is being deleted.
        bench.one("a").mark = 5;
        bench.one("a").how = How::Rests(None);
        assert_eq!(bench.wait(10), []);
    }

    #[test]
    fn what_the_person_looks_at_is_not_told() {
        let mut bench = Bench::new(vec![working("a"), working("b")]);
        bench.looks_at(&["a"]);
        bench.wait(1);
        bench.comes("a", Kind::Asks);
        bench.comes("b", Kind::Asks);
        assert_eq!(bench.step(), [one("b", Kind::Asks)]);
        // The page says it once more, so the person saw the question.
        assert_eq!(bench.wait(14), []);
        bench.looks_at(&["a"]);
        assert_eq!(bench.wait(1), []);
        // Away from it, it isn't told later either.
        bench.looks_at(&["b"]);
        assert_eq!(bench.wait(1), []);
        bench.looks_at(&["b"]);
        assert_eq!(bench.step(), [close("b")]);
        assert_eq!(bench.wait(600), []);
    }

    #[test]
    fn a_page_that_is_gone_keeps_nothing_back_for_long() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.looks_at(&["a"]);
        bench.wait(5);
        bench.comes("a", Kind::Asks);
        // The browser crashed before the page said anything else.
        assert_eq!(bench.wait(34), []);
        assert_eq!(bench.wait(1), [one("a", Kind::Asks)]);
    }

    #[test]
    fn done_and_later_take_it_away() {
        let mut bench = Bench::new(vec![working("a"), working("b")]);
        bench.comes("a", Kind::Asks);
        bench.comes("b", Kind::Asks);
        assert_eq!(bench.step().len(), 2);
        bench.one("a").done = Some(10);
        bench.one("b").later = Some((10, None));
        assert_eq!(bench.step(), [close("a"), close("b")]);
        assert_eq!(bench.wait(3_600), []);
        // Something new is told again, for both.
        bench.comes("a", Kind::Asks);
        bench.comes("b", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks), one("b", Kind::Asks)]);
    }

    #[test]
    fn what_was_put_off_is_told_at_its_time() {
        let mut bench = Bench::new(vec![working("a"), working("b")]);
        for id in ["a", "b"] {
            bench.comes(id, Kind::Answered);
            let until = bench.time_in(100);
            bench.one(id).later = Some((10, Some(until)));
        }
        assert_eq!(bench.wait(99), []);
        bench.one("b").done = Some(10);
        assert_eq!(bench.wait(1), [one("a", Kind::Back)]);
        assert_eq!(bench.wait(100), []);
        // Once more, until another time.
        let until = bench.time_in(50);
        bench.one("a").later = Some((10, Some(until)));
        assert_eq!(bench.step(), [close("a")]);
        assert_eq!(bench.wait(49), []);
        assert_eq!(bench.wait(1), [one("a", Kind::Back)]);
        assert_eq!(bench.glances_at("a"), [close("a")]);
        assert_eq!(bench.wait(600), []);
    }

    #[test]
    fn what_came_back_before_flab_started_is_not_told() {
        let mut old = working("a");
        old.mark = 10;
        old.how = How::Rests(Some(Kind::Answered));
        old.later = Some((10, Some("2027-01-01T11:00:00Z".parse().unwrap())));
        let mut bench = Bench::new(vec![old]);
        assert_eq!(bench.wait(60), []);
        // But what comes back after that is, also if it was put off before.
        let until = bench.time_in(30);
        bench.one("a").later = Some((10, Some(until)));
        assert_eq!(bench.wait(30), [one("a", Kind::Back)]);
    }

    #[test]
    fn one_that_asks_again_and_again_is_told_three_times_and_not_in_the_same_minute() {
        let mut bench = Bench::new(vec![working("a")]);
        let mut told = Vec::new();
        for second in 0..3_600 {
            if second % 2 == 0 {
                bench.comes("a", Kind::Asks);
            } else {
                bench.works("a");
            }
            if loud(&bench.wait(1)) > 0 {
                told.push(second);
            }
        }
        assert_eq!(told, [0, 60, 120]);
        // The person looks at it, so the next one is told.
        bench.works("a");
        bench.glances_at("a");
        bench.wait(5);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
    }

    #[test]
    fn one_that_stands_says_how_it_is_now() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
        // Too soon for another one. So the same one changes, without a sound.
        bench.comes("a", Kind::Held);
        let says = Says::One {
            id: "a".to_owned(),
            kind: Kind::Held,
        };
        assert_eq!(bench.step(), [Action::Show { says, quiet: true }]);
        assert_eq!(bench.wait(59), []);
        assert_eq!(bench.wait(1), [one("a", Kind::Held)]);
    }

    #[test]
    fn more_than_three_share_one() {
        let mut bench = Bench::new(many(7));
        for number in 0..5 {
            bench.comes(&name(number), Kind::Asks);
        }
        // All at once: three, and one for the others.
        let mut expected: Vec<_> = (0..3)
            .map(|one_of| one(&name(one_of), Kind::Asks))
            .collect();
        expected.push(others(2, true, false, false));
        assert_eq!(bench.step(), expected);

        bench.comes("c05", Kind::Asks);
        assert_eq!(bench.wait(1), [others(3, true, false, false)]);
        // One of them goes on, so there is one less, which is no news.
        bench.works("c03");
        assert_eq!(bench.wait(1), [others(2, true, false, true)]);
        bench.works("c00");
        bench.works("c01");
        bench.works("c02");
        let closed = [
            close("c00"),
            close("c01"),
            close("c02"),
            others(2, false, false, true),
        ];
        assert_eq!(bench.wait(1), closed);
        // There is room again for one that is new.
        bench.comes("c06", Kind::Asks);
        let expected = [one("c06", Kind::Asks), others(2, true, false, true)];
        assert_eq!(bench.wait(1), expected);
        bench.works("c04");
        bench.works("c05");
        assert_eq!(bench.wait(1), [Action::Close(Spot::Others)]);
    }

    #[test]
    fn after_twelve_it_is_silent_and_the_number_still_goes_up() {
        let mut bench = Bench::new(many(40));
        let mut told = Vec::new();
        for number in 0..30 {
            bench.comes(&name(number), Kind::Asks);
            told.push(bench.wait(1));
        }
        let flat: Vec<_> = told.iter().flatten().cloned().collect();
        assert_eq!(loud(&flat), 12);
        assert_eq!(told[10], [others(8, true, false, false)]);
        // The twelfth says it, and from then on only the number changes.
        assert_eq!(told[11], [others(9, true, true, false)]);
        assert_eq!(told[12], [others(10, true, true, true)]);
        assert_eq!(told[29], [others(27, true, true, true)]);
        // It doesn't matter how long the person is away.
        bench.works("c00");
        bench.wait(3_600);
        bench.comes("c00", Kind::Asks);
        let more = bench.wait(1);
        assert_eq!(more, [others(28, true, true, true)]);

        // One look is enough.
        let after = bench.glances_at("c01");
        assert_eq!(after, [close("c01"), others(28, true, false, true)]);
        bench.comes("c30", Kind::Asks);
        assert_eq!(bench.wait(1), [one("c30", Kind::Asks),]);
    }

    #[test]
    fn the_twelfth_is_the_shared_one_also_if_there_is_room() {
        let mut bench = Bench::new(many(13));
        for number in 0..11 {
            let id = name(number);
            bench.comes(&id, Kind::Asks);
            assert_eq!(bench.wait(1), [one(&id, Kind::Asks)]);
            bench.works(&id);
            assert_eq!(bench.wait(1), [close(&id)]);
        }
        bench.comes("c11", Kind::Asks);
        assert_eq!(bench.wait(1), [others(1, false, true, false)]);
        bench.comes("c12", Kind::Asks);
        assert_eq!(bench.wait(1), [others(2, false, true, true)]);
    }

    #[test]
    fn a_shared_one_that_the_person_closed_does_not_come_back_by_itself() {
        let mut bench = Bench::new(many(20));
        for number in 0..12 {
            bench.comes(&name(number), Kind::Asks);
            bench.wait(1);
        }
        bench.telling.is_gone(&Spot::Others);
        bench.comes("c12", Kind::Asks);
        assert_eq!(bench.wait(600), []);
        // After a look, the next one counts all that still wait.
        assert_eq!(bench.glances_at("c03"), []);
        bench.comes("c13", Kind::Asks);
        assert_eq!(bench.wait(1), [others(10, true, false, false)]);
    }

    #[test]
    fn one_that_is_gone_is_not_told_again() {
        let mut bench = Bench::new(vec![working("a")]);
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
        bench.telling.is_gone(&Spot::One("a".to_owned()));
        assert_eq!(bench.wait(600), []);
        bench.works("a");
        assert_eq!(bench.wait(1), [], "there is nothing to close");
        bench.comes("a", Kind::Asks);
        assert_eq!(bench.step(), [one("a", Kind::Asks)]);
    }

    fn words(kind: Kind, engine: Option<&str>) -> String {
        Words::of_one(kind, engine, String::new()).title
    }

    #[test]
    fn it_says_what_happened_in_flabs_own_words() {
        for (kind, title) in [
            (Kind::Asks, "Claude Code asks you something"),
            (Kind::Answered, "Claude Code has answered"),
            (Kind::Failed, "Claude Code stopped without an answer"),
            (Kind::Interrupted, "A conversation was interrupted"),
            (Kind::Held, "Your message to Claude Code couldn't be sent"),
            (Kind::Back, "A conversation that you put off is back"),
        ] {
            assert_eq!(words(kind, Some("claude")), title);
        }
        assert_eq!(words(Kind::Asks, None), "A conversation asks you something");
        assert_eq!(words(Kind::Held, None), "Your message couldn't be sent");
        // The name of an engine is from the person's settings.
        let strange = "<b>my\n\u{202e}engine</b> & co";
        assert_eq!(
            words(Kind::Asks, Some(strange)),
            "bmy engine/b co asks you something"
        );
        assert_eq!(
            words(Kind::Asks, Some("<>")),
            "A conversation asks you something"
        );
    }

    #[test]
    fn the_shared_one_says_how_many() {
        for (count, more, title) in [
            (1, false, "A conversation waits for you"),
            (1, true, "1 more conversation waits for you"),
            (4, false, "4 conversations wait for you"),
            (4, true, "4 more conversations wait for you"),
        ] {
            let words = Words::of_others(count, more, false);
            assert_eq!((words.title.as_str(), words.body.as_str()), (title, ""));
        }
        let last = Words::of_others(4, true, true);
        assert_eq!(last.body, "Flab is silent until you look at a conversation");
    }

    #[test]
    fn below_is_the_name_that_the_person_gave_or_where_and_when_it_began() {
        let now: Zoned = "2027-01-03T15:00[Europe/Berlin]".parse().unwrap();
        let at = |time: &str| Some(time.parse::<Timestamp>().unwrap());
        let today = at("2027-01-03T13:05:00Z");
        let of = |named, product, started| below(named, product, started, &now);
        assert_eq!(of(Some("The shop"), Some("shop"), today), "The shop");
        assert_eq!(of(None, Some("shop"), today), "shop · begun at 14:05");
        assert_eq!(of(Some(" \n"), None, today), "begun at 14:05");
        assert_eq!(
            of(None, Some("shop"), at("2027-01-01T23:30:00Z")),
            "shop · begun on 2 Jan at 00:30"
        );
        assert_eq!(
            of(None, None, at("2026-12-31T08:00:00Z")),
            "begun on 31 Dec 2026 at 09:00"
        );
    }

    #[test]
    fn a_name_is_shown_as_it_is_and_never_read_as_markup() {
        let now: Zoned = "2027-01-03T15:00[UTC]".parse().unwrap();
        let strange = "<a href=\"https://example.com\">R&amp;D</a>\n\u{200b}\u{202e}\0next";
        let shown = "<a href=\"https://example.com\">R&amp;D</a> next";
        let escaped = "&lt;a href=\"https://example.com\"&gt;R&amp;amp;D&lt;/a&gt; next";
        // A name from "Rename…", and the name of a product.
        for (named, product) in [(Some(strange), None), (None, Some(strange))] {
            let below = below(named, product, None, &now);
            let words = Words::of_one(Kind::Asks, Some("claude"), below);
            assert_eq!(words.body, shown);
            assert_eq!(words.escaped().body, escaped);
            assert_eq!(words.escaped().title, "Claude Code asks you something");
        }
        let long = "ä".repeat(300);
        let below = below(Some(&long), None, None, &now);
        assert_eq!(below, format!("{}…", "ä".repeat(LONGEST_NAME)));
    }
}
