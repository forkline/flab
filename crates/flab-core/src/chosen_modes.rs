//! The mode that the person chose last for each engine. It is `chosen-modes.json` in the data folder,
//! so that the next conversation still has it once the one in which they chose it is deleted or long
//! ago. See `docs/decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own`.
//!
//! ```text
//! {"opencode":{"mode":"build","at":"2027-01-02T10:00:00Z"}}
//! ```
//!
//! The conversations say it too, and the later one of both counts. So a choice that couldn't be written
//! down, or one of an earlier version, gets into the file when somebody looks for it.
//!
//! Losing it could give more than the person wanted. So if the file can't be read, it is put aside under
//! another name, and each engine gets an entry without a mode. Nobody knows then what was chosen, and
//! that isn't the same as nothing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flab_runner::asker::Who;
use flab_runner::is_one_step;
use flab_runner::talk::{self, BeginsIn, What};
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::conversations::only_the_person;
use crate::{Core, Result, attention, index};

const FILE: &str = "chosen-modes.json";
/// In as many conversations is looked for a choice that isn't in the file, once there is one.
const LOOKS_BACK: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Choice {
    /// Missing if the file was lost, and no conversation says it.
    mode: Option<String>,
    at: Timestamp,
}

type Choices = BTreeMap<String, Choice>;

/// What the person chose last for an engine.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LastChoice {
    Mode(String),
    Never,
    /// They may have chosen one, and nobody knows which.
    Lost,
}

enum Kept {
    Choices(Choices),
    /// None yet, as after an update.
    Missing,
    Unreadable,
}

impl Core {
    /// The mode that the person chose last in a conversation with this engine that they began, for
    /// the next one. Only what they chose themselves counts, and never a change of the engine or a
    /// mode that is one step of a task, such as planning.
    pub(crate) fn chosen_last(&self, engine: &str) -> Result<LastChoice> {
        // Such as too many open files says nothing about what is in it.
        let kept = read(&self.chosen_modes()).unwrap_or(Kept::Unreadable);
        let (before, found) = match kept {
            Kept::Choices(all) => {
                let before = all.get(engine).cloned();
                let is_lost = before.as_ref().is_some_and(|one| one.mode.is_none());
                let most = if is_lost { usize::MAX } else { LOOKS_BACK };
                let found = self.choices_of_conversations(Some(engine), most)?;
                let is_new = found
                    .get(engine)
                    .is_some_and(|new| counts(new, before.as_ref()));
                if !is_new {
                    return Ok(said(before.as_ref()));
                }
                (before, found)
            }
            // Only once: all of them, and for each engine.
            Kept::Missing | Kept::Unreadable => {
                let lost = Choice {
                    mode: None,
                    at: Timestamp::UNIX_EPOCH,
                };
                let before = matches!(kept, Kept::Unreadable).then_some(lost);
                (before, self.choices_of_conversations(None, usize::MAX)?)
            }
        };
        // If it can't be written, the conversations still say it, and the next one who looks tries.
        match self.keep_choices(&found) {
            Ok(all) => Ok(said(all.get(engine).or(before.as_ref()))),
            Err(_) => Ok(said(found.get(engine).or(before.as_ref()))),
        }
    }

    /// After a person chose a mode in this conversation. What they chose is in the conversation already,
    /// so nothing fails if this does.
    pub(crate) fn remember_choice(&self, id: &str) {
        let remember = || {
            let dir = self.conversation_folder(id)?;
            let about = talk::Conversation::load(&dir)?;
            if let Some(mut choice) = choice_in(&dir, &about) {
                self.chosen_last(&about.engine.name)?;
                // After a clock that was ahead, the one of now is still the last one.
                if let Ok(Kept::Choices(all)) = read(&self.chosen_modes())
                    && let Some(before) = all.get(&about.engine.name)
                    && before.at > Timestamp::now()
                {
                    let next = SignedDuration::from_nanos(1);
                    choice.at = before.at.checked_add(next).unwrap_or(before.at);
                }
                self.keep_choices(&BTreeMap::from([(about.engine.name, choice)]))?;
            }
            Ok(())
        };
        let remembered: Result<()> = remember();
        if let Err(error) = remembered {
            eprintln!("flab: the mode that you chose can't be written down: {error}");
        }
    }

    fn chosen_modes(&self) -> PathBuf {
        self.data().join(FILE)
    }

    /// Writes those of them that are later than what is there, and returns all.
    fn keep_choices(&self, new: &Choices) -> Result<Choices> {
        let path = self.chosen_modes();
        let engines = self.settings()?.engines;
        // Only one process at a time does this.
        let mut index = self.unsynced_index();
        let _turn = index::write(&mut index.db)?;
        let (before, mut all) = match read(&path)? {
            Kept::Choices(all) => (Some(all.clone()), all),
            Kept::Missing => (None, Choices::new()),
            Kept::Unreadable => {
                attention::put_aside(&path)?;
                let lost = Choice {
                    mode: None,
                    at: Timestamp::now(),
                };
                let all = engines.into_keys().map(|name| (name, lost.clone()));
                (None, all.collect())
            }
        };
        for (engine, choice) in new {
            if counts(choice, all.get(engine)) {
                all.insert(engine.clone(), choice.clone());
            }
        }
        if before.as_ref() != Some(&all) {
            attention::write(&path, &all)?;
        }
        Ok(all)
    }

    /// The last choice for each engine, or for one, as the latest conversations with it say. The one
    /// that is the latest can be in a conversation that began long before the others.
    fn choices_of_conversations(&self, engine: Option<&str>, most: usize) -> Result<Choices> {
        let all = self.index()?.conversations()?;
        let mut looked: BTreeMap<String, usize> = BTreeMap::new();
        let mut last = Choices::new();
        for one in all {
            let Some(name) = one.engine else { continue };
            let by_person = one.started_by.is_some_and(|by| by.who == Who::Person);
            if !by_person || one.automation.is_some() || engine.is_some_and(|only| only != name) {
                continue;
            }
            let looked = looked.entry(name.clone()).or_default();
            *looked += 1;
            if *looked > most {
                continue;
            }
            let Ok(dir) = self.conversation_folder(&one.reference.id) else {
                continue;
            };
            let Ok(about) = talk::Conversation::load(&dir) else {
                continue;
            };
            if let Some(choice) = choice_in(&dir, &about)
                && counts(&choice, last.get(&name))
            {
                last.insert(name, choice);
            }
        }
        Ok(last)
    }
}

/// Whether the new one is later, or the other one says nothing. Of two at the same time, the one that
/// is there stays.
fn counts(new: &Choice, before: Option<&Choice>) -> bool {
    before.is_none_or(|before| before.mode.is_none() || before.at < new.at)
}

fn said(choice: Option<&Choice>) -> LastChoice {
    match choice {
        None => LastChoice::Never,
        Some(Choice { mode: None, .. }) => LastChoice::Lost,
        Some(Choice {
            mode: Some(mode), ..
        }) => LastChoice::Mode(mode.clone()),
    }
}

/// The last choice that the conversation knows. One that began with what was chosen before hands that
/// on.
fn choice_in(dir: &Path, about: &talk::Conversation) -> Option<Choice> {
    let by_person = about.by.as_ref().is_some_and(|by| by.who == Who::Person);
    if !by_person || about.automation.is_some() {
        return None;
    }
    // What it began with, which is the one before it unless the person chose another. One that went on
    // aside got its first mode from the other one.
    let chosen = about.engine.mode.clone().filter(|_| about.from.is_none());
    let before = match &about.engine.begins {
        Some(BeginsIn::Last { mode }) => Some(mode.clone()),
        Some(BeginsIn::Usual {} | BeginsIn::Own {}) | None => None,
    };
    let first = chosen.filter(|mode| !is_one_step(mode)).or(before);
    let lines = talk::said(dir).unwrap_or_default().into_iter();
    let later = lines.filter_map(|said| match said.what {
        What::Mode { mode } if !is_one_step(&mode) => {
            let by = said.by.as_ref()?;
            only_the_person(by).is_ok().then_some((said.at, mode))
        }
        _ => None,
    });
    let all = first.map(|mode| (about.at, mode)).into_iter().chain(later);
    // The last one of several at the same time.
    let (at, mode) = all.max_by_key(|(at, _)| *at)?;
    Some(Choice {
        mode: Some(mode),
        at,
    })
}

fn read(path: &Path) -> Result<Kept> {
    Ok(match attention::read::<Choices>(path)? {
        None => Kept::Unreadable,
        Some(all) if all.is_empty() && !fs::exists(path).unwrap_or(true) => Kept::Missing,
        Some(all) => Kept::Choices(all),
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::DirBuilderExt as _;

    use flab_runner::asker::Asker;

    use serde_json::json;

    use super::*;

    fn core(dir: &Path) -> Core {
        let data = dir.join("data");
        if !data.exists() {
            fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
            let engines = json!({"engines": {"one": ["true"], "two": ["true"]}});
            fs::write(data.join("settings.json"), engines.to_string()).unwrap();
        }
        Core::open(&data, vec!["true".into()]).unwrap()
    }

    /// As the core writes it, and begun at this second.
    fn began(core: &Core, number: usize, mode: Option<&str>) -> String {
        let id = format!("c{number}");
        let second = i64::try_from(number).unwrap();
        let about = talk::Conversation {
            from: None,
            prepare: None,
            id: id.clone(),
            at: Timestamp::from_second(second).unwrap(),
            by: Some(Asker::page(None)),
            product: None,
            place: talk::Place::Empty,
            engine: talk::Engine {
                name: "one".to_owned(),
                command: vec!["true".to_owned()],
                model: None,
                effort: None,
                mode: mode.map(str::to_owned),
                shown_mode: None,
                begins: Some(BeginsIn::Usual {}),
            },
            automation: None,
            makes: None,
            asked: None,
        };
        talk::create(&core.conversations_dir().join(&id), &about).unwrap();
        id
    }

    fn choose(core: &Core, id: &str, mode: &str) {
        let mode = mode.to_owned();
        let dir = core.conversations_dir().join(id);
        talk::say(&dir, &Asker::page(None), None, vec![What::Mode { mode }]).unwrap();
        core.remember_choice(id);
    }

    fn delete(core: &Core, id: &str) {
        fs::remove_dir_all(core.conversations_dir().join(id)).unwrap();
    }

    fn mode(mode: &str) -> LastChoice {
        LastChoice::Mode(mode.to_owned())
    }

    #[test]
    fn a_choice_outlives_its_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path());
        assert_eq!(core.chosen_last("one").unwrap(), LastChoice::Never);
        let (free, asks) = (began(&core, 1, Some("free")), began(&core, 2, Some("free")));
        core.remember_choice(&free);
        choose(&core, &asks, "ask");
        delete(&core, &asks);
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
        assert_eq!(core.chosen_last("two").unwrap(), LastChoice::Never);
        // A plan is one step of a task.
        choose(&core, &free, "plan");
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
    }

    #[test]
    fn a_choice_counts_however_many_conversations_came_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path());
        // One of an earlier version, which wrote no file.
        began(&core, 1, Some("ask"));
        for number in 2..LOOKS_BACK + 10 {
            began(&core, number, None);
        }
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
        // And in one that is as long ago, once there is a file.
        choose(&core, "c2", "free");
        assert_eq!(core.chosen_last("one").unwrap(), mode("free"));
        choose(&core, "c1", "ask");
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
    }

    #[test]
    fn what_the_conversations_say_later_goes_into_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path());
        let first = began(&core, 1, Some("free"));
        assert_eq!(core.chosen_last("one").unwrap(), mode("free"));
        // Flab ended before it wrote this one down.
        let second = began(&core, 2, Some("ask"));
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
        delete(&core, &first);
        delete(&core, &second);
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
    }

    #[test]
    fn a_file_that_cannot_be_read_never_stands_for_full_access() {
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path());
        let only = began(&core, 1, Some("ask"));
        for broken in ["{", "[]", r#"{"one":{"mode":"free"}}"#] {
            fs::write(core.chosen_modes(), broken).unwrap();
            assert_eq!(core.chosen_last("one").unwrap(), mode("ask"), "{broken}");
            // It stays unknown for the other one, and isn't lost silently.
            assert_eq!(core.chosen_last("two").unwrap(), LastChoice::Lost);
            assert_eq!(core.chosen_last("two").unwrap(), LastChoice::Lost);
        }
        delete(&core, &only);
        fs::write(core.chosen_modes(), "").unwrap();
        assert_eq!(core.chosen_last("one").unwrap(), LastChoice::Lost);
        let next = began(&core, 2, None);
        assert_eq!(core.chosen_last("one").unwrap(), LastChoice::Lost);
        choose(&core, &next, "free");
        assert_eq!(core.chosen_last("one").unwrap(), mode("free"));
        let names = fs::read_dir(core.data()).unwrap();
        let names = names.map(|one| one.unwrap().file_name().into_string().unwrap());
        let aside = names.filter(|name| name.starts_with("chosen-modes.unreadable-"));
        assert_eq!(aside.count(), 4);
    }

    #[test]
    fn after_a_clock_that_was_ahead_the_last_choice_still_counts() {
        let dir = tempfile::tempdir().unwrap();
        let core = core(dir.path());
        let ahead = json!({"one": {"mode": "free", "at": "2999-01-01T00:00:00Z"}});
        fs::write(core.chosen_modes(), ahead.to_string()).unwrap();
        let id = began(&core, 1, None);
        assert_eq!(core.chosen_last("one").unwrap(), mode("free"));
        choose(&core, &id, "ask");
        assert_eq!(core.chosen_last("one").unwrap(), mode("ask"));
    }

    #[test]
    fn two_that_write_at_once_lose_nothing() {
        let dir = tempfile::tempdir().unwrap();
        // As two processes: each has its own core.
        let cores = [core(dir.path()), core(dir.path())];
        let at = |second| Timestamp::from_second(second).unwrap();
        std::thread::scope(|scope| {
            for (core, engine) in cores.iter().zip(["one", "two"]) {
                scope.spawn(move || {
                    for second in 1..=30 {
                        let choice = Choice {
                            mode: Some(format!("m{second}")),
                            at: at(second),
                        };
                        let new = Choices::from([(engine.to_owned(), choice)]);
                        core.keep_choices(&new).unwrap();
                    }
                });
            }
        });
        for engine in ["one", "two"] {
            assert_eq!(cores[0].chosen_last(engine).unwrap(), mode("m30"));
        }
        // An earlier one that comes late changes nothing.
        let late = Choice {
            mode: Some("late".to_owned()),
            at: at(2),
        };
        let late = Choices::from([("one".to_owned(), late)]);
        cores[1].keep_choices(&late).unwrap();
        assert_eq!(cores[0].chosen_last("one").unwrap(), mode("m30"));
    }
}
