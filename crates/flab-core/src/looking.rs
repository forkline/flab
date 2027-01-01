//! Which conversations the person looks at right now, as Flab's own page says it. See
//! `docs/decisions/0061-a-conversation.md#when-it-tells-you`.
//!
//! Only in memory, and only of this process: a page tells the Flab that it is from. It says so at
//! each change and every 15 seconds, so a page that is gone is forgotten.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use flab_runner::asker::{Asker, Through, Who};
use serde::Deserialize;

use crate::work_file::is_id;
use crate::{Core, Error, Result};

/// How long the word of a page counts. Longer than it takes the page to say it again, twice.
const FRESH: Duration = Duration::from_secs(40);
/// How long it is known that somebody looked. Whoever asks does so every few seconds.
const KEPT: Duration = Duration::from_secs(10 * 60);
/// More pages than anybody has in front of them.
const MOST_PAGES: usize = 64;
/// More conversations than fit on a screen.
const MOST_AT_ONCE: usize = 16;

/// What a page says: these conversations are on its screen, and it has the keyboard.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewLooking {
    /// What the page calls itself, made up when it was opened.
    pub page: String,
    /// None if the person looks at no conversation, or not at this page.
    pub conversations: BTreeSet<String>,
}

#[derive(Clone, Debug)]
struct Page {
    at: Instant,
    on: BTreeSet<String>,
}

impl Page {
    fn is_fresh(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < FRESH
    }
}

/// Who looks at what, from all pages.
#[derive(Clone, Debug, Default)]
pub struct Looking {
    pages: HashMap<String, Page>,
    /// Until when it is certain that each one was looked at.
    until: HashMap<String, Instant>,
    /// The same for any of them.
    any: Option<Instant>,
}

impl Looking {
    fn heard(&mut self, new: NewLooking, now: Instant) {
        let before = self.pages.remove(&new.page);
        let before = before.filter(|page| page.is_fresh(now));
        // A page that still says something was there all the time, so also what it looked at before
        // was seen until now.
        let before = before.map(|page| page.on).unwrap_or_default();
        for id in before.iter().chain(&new.conversations) {
            self.until.insert(id.clone(), now);
            self.any = Some(now);
        }
        self.until
            .retain(|_, at| now.saturating_duration_since(*at) < KEPT);
        if new.conversations.is_empty() {
            return;
        }
        if self.pages.len() >= MOST_PAGES {
            let oldest = self.pages.iter().min_by_key(|(_, page)| page.at);
            if let Some(oldest) = oldest.map(|(name, _)| name.clone()) {
                self.pages.remove(&oldest);
            }
        }
        let page = Page {
            at: now,
            on: new.conversations,
        };
        self.pages.insert(new.page, page);
    }

    /// Whether somebody certainly looked at this one after `since`.
    pub(crate) fn has_seen(&self, id: &str, since: Instant) -> bool {
        self.until.get(id).is_some_and(|at| *at > since)
    }

    /// Whether a page said so lately. It may be gone since, which its next word shows, or that there
    /// is none.
    pub(crate) fn may_see(&self, id: &str, now: Instant) -> bool {
        let mut pages = self.pages.values();
        pages.any(|page| page.is_fresh(now) && page.on.contains(id))
    }

    /// Whether somebody looked at any conversation after `since`.
    pub(crate) fn has_seen_any(&self, since: Instant) -> bool {
        self.any.is_some_and(|at| at > since)
    }
}

impl Core {
    /// A page says what the person looks at. Only Flab's own page can: whoever else said it could
    /// keep a notification back.
    pub fn looks_at(&self, new: NewLooking, by: &Asker) -> Result<()> {
        if by.who != Who::Person || by.through != Some(Through::Page) {
            return Err(Error::NotAllowed(
                "only Flab's page knows which conversation you look at".to_owned(),
            ));
        }
        if !is_id(&new.page) {
            let message = "`page` has 1 to 64 letters, digits, `-` and `_`";
            return Err(Error::Invalid(message.to_owned()));
        }
        if new.conversations.len() > MOST_AT_ONCE || !new.conversations.iter().all(|id| is_id(id)) {
            return Err(Error::Invalid(format!(
                "`conversations` has the ids of at most {MOST_AT_ONCE} conversations"
            )));
        }
        self.looking_now(|looking| looking.heard(new, Instant::now()));
        Ok(())
    }

    /// Who looks at what.
    pub fn looking(&self) -> Looking {
        self.looking_now(|looking| looking.clone())
    }

    fn looking_now<T>(&self, work: impl FnOnce(&mut Looking) -> T) -> T {
        let looking = self.shared.looking.lock();
        work(&mut looking.expect("nobody panics while it is held"))
    }
}

/// For the tests of what depends on it.
#[cfg(test)]
impl Looking {
    pub(crate) fn hears(&mut self, page: &str, conversations: &[&str], now: Instant) {
        let new = NewLooking {
            page: page.to_owned(),
            conversations: conversations.iter().map(|&id| id.to_owned()).collect(),
        };
        self.heard(new, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn what_a_page_looked_at_counts_until_its_next_word() {
        let start = Instant::now();
        let mut looking = Looking::default();
        looking.hears("one", &["a"], start);
        assert!(looking.may_see("a", after(start, 39)));
        assert!(!looking.may_see("b", after(start, 1)));
        // It may have crashed since, so nothing is certain yet.
        assert!(!looking.has_seen("a", start));

        // Another conversation in the same page: the first one was seen until now, and no longer is.
        looking.hears("one", &["b"], after(start, 10));
        assert!(looking.has_seen("a", after(start, 9)));
        assert!(!looking.has_seen("a", after(start, 10)));
        assert!(!looking.may_see("a", after(start, 10)));
        assert!(looking.may_see("b", after(start, 10)));

        // The person went to another program.
        looking.hears("one", &[], after(start, 20));
        assert!(!looking.may_see("b", after(start, 20)));
        assert!(looking.has_seen("b", after(start, 19)));
        assert!(looking.has_seen_any(after(start, 19)));
        // From then on its word is about nothing.
        looking.hears("one", &[], after(start, 30));
        assert!(!looking.has_seen_any(after(start, 20)));
    }

    #[test]
    fn a_page_that_says_nothing_any_more_does_not_count() {
        let start = Instant::now();
        let mut looking = Looking::default();
        looking.hears("one", &["a"], start);
        assert!(!looking.may_see("a", after(start, 40)));
        // It comes back after the computer slept. Nobody knows about the time between.
        looking.hears("one", &["b"], after(start, 100));
        assert!(!looking.has_seen("a", start));
    }

    #[test]
    fn one_page_that_looks_is_enough() {
        let start = Instant::now();
        let mut looking = Looking::default();
        looking.hears("one", &["a"], start);
        looking.hears("two", &["a", "b"], start);
        looking.hears("one", &[], after(start, 1));
        assert!(looking.may_see("a", after(start, 1)));
        assert!(looking.may_see("b", after(start, 1)));
    }

    #[test]
    fn what_is_kept_has_an_end() {
        let start = Instant::now();
        let mut looking = Looking::default();
        for number in 0..1_000 {
            let now = after(start, number);
            looking.hears(&format!("p{number}"), &[&format!("c{number}")], now);
        }
        assert_eq!(looking.pages.len(), MOST_PAGES);
        assert!(looking.pages.contains_key("p999") && !looking.pages.contains_key("p900"));
        assert_eq!(looking.until.len(), 600);
    }

    #[test]
    fn nobody_but_flabs_own_page_says_what_the_person_looks_at() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("data"), Vec::new()).unwrap();
        let says = |page: &str, ids: &[&str], by: &Asker| {
            let conversations = ids.iter().map(|&id| id.to_owned()).collect();
            let page = page.to_owned();
            core.looks_at(
                NewLooking {
                    page,
                    conversations,
                },
                by,
            )
        };
        let person_with = |through| Asker {
            who: Who::Person,
            through,
        };
        for by in [
            Asker::page(Some("flab/conversation".to_owned())),
            Asker::page(Some(String::new())),
            Asker::api(),
            Asker::command(),
            Asker::conversation("c1"),
            Asker {
                who: Who::Flab,
                through: None,
            },
            person_with(None),
            person_with(Some(Through::Command)),
            person_with(Some(Through::Api)),
            person_with(Some(Through::Mcp)),
        ] {
            let said = says("one", &["a"], &by);
            assert!(matches!(said, Err(Error::NotAllowed(_))), "{by:?}");
        }
        let person = Asker::page(None);
        let many: Vec<String> = (0..17).map(|number| format!("c{number}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        for (page, ids) in [
            ("", &["a"][..]),
            ("../one", &["a"]),
            ("one", &[""]),
            ("one", &["a/b"]),
            ("one", &many),
        ] {
            let said = says(page, ids, &person);
            assert!(matches!(said, Err(Error::Invalid(_))), "{page} {ids:?}");
        }
        assert!(!core.looking().may_see("a", Instant::now()));
        says("one", &many[..16], &person).unwrap();
        says("two", &["a"], &person).unwrap();
        assert!(core.looking().may_see("a", Instant::now()));
    }
}
