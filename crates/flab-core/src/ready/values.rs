//! The values of `settings.json` that a person sets on Flab's page. Each is one value of Flab's own
//! file, so it is written in one step, and the answer has the old one for Undo. See
//! `docs/decisions/0102-first-start-without-a-tour.md#settings-in-one-step`.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

use flab_runner::asker::Asker;
use jiff::Zoned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use super::{SETTINGS, changeable, only_a_person, read_or_none, settings_file, write_whole};
use crate::day::{DailyFile, path_of};
use crate::definitions::Settings;
use crate::{Core, Error, Result};

const OPENCODE: &str = "opencode";

/// Longer than this is better said as never.
const MOST_IDLE_MINUTES: f64 = 525_600.0;
const LONGEST_MODEL: usize = 200;

/// One of the settings that the page has.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Name {
    #[serde(rename = "conversation.engine")]
    ConversationEngine,
    #[serde(rename = "conversation.model")]
    ConversationModel,
    #[serde(rename = "tool_maker.engine")]
    ToolMakerEngine,
    #[serde(rename = "tool_maker.model")]
    ToolMakerModel,
    #[serde(rename = "idle_minutes")]
    IdleMinutes,
    #[serde(rename = "daily_file")]
    DailyFile,
}

impl Name {
    const ALL: [Self; 6] = [
        Self::ConversationEngine,
        Self::ConversationModel,
        Self::ToolMakerEngine,
        Self::ToolMakerModel,
        Self::IdleMinutes,
        Self::DailyFile,
    ];

    /// The model that goes with an engine, and the engine that goes with a model. A model is
    /// written for one engine, so the two are kept together.
    fn partner(self) -> Option<Self> {
        match self {
            Self::ConversationEngine => Some(Self::ConversationModel),
            Self::ConversationModel => Some(Self::ConversationEngine),
            Self::ToolMakerEngine => Some(Self::ToolMakerModel),
            Self::ToolMakerModel => Some(Self::ToolMakerEngine),
            Self::IdleMinutes | Self::DailyFile => None,
        }
    }

    fn is_engine(self) -> bool {
        matches!(self, Self::ConversationEngine | Self::ToolMakerEngine)
    }

    /// Where it is in the file.
    fn path(self) -> &'static [&'static str] {
        match self {
            Self::ConversationEngine => &["conversation", "engine"],
            Self::ConversationModel => &["conversation", "model"],
            Self::ToolMakerEngine => &["tool_maker", "engine"],
            Self::ToolMakerModel => &["tool_maker", "model"],
            Self::IdleMinutes => &["idle_minutes"],
            Self::DailyFile => &["daily_file"],
        }
    }

    /// What counts while the file says nothing. `null` is the engine's own model, or no file.
    fn usual(self, engine: &str) -> Value {
        match self {
            Self::ConversationEngine | Self::ToolMakerEngine => json!(engine),
            Self::ConversationModel | Self::ToolMakerModel | Self::DailyFile => Value::Null,
            Self::IdleMinutes => json!(10),
        }
    }

    /// What the file says of it, if it says anything.
    fn found(self, file: &Value) -> Option<&Value> {
        let found = self
            .path()
            .iter()
            .try_fold(file, |value, key| value.get(key));
        // For the minutes, `null` is a value of its own: the engine stays.
        found.filter(|value| !value.is_null() || self == Self::IdleMinutes)
    }

    /// As the file has it. `engine` is the usual one.
    fn value_in(self, file: &Value, engine: &str) -> SettingValue {
        let found = self.found(file);
        // An engine that isn't named, next to a model that is, is OpenCode, which it was written
        // for.
        let model = self.partner().filter(|_| self.is_engine());
        let model = model.is_some_and(|model| model.found(file).is_some());
        let engine = if model && found.is_none_or(|found| found == OPENCODE) {
            OPENCODE
        } else {
            engine
        };
        SettingValue {
            value: found.cloned().unwrap_or_else(|| self.usual(engine)),
            set: found.is_some(),
            usual: self.usual(engine),
        }
    }
}

/// One setting, as it is.
#[derive(Clone, Debug, Serialize)]
pub struct SettingValue {
    /// What is in effect.
    pub value: Value,
    /// The file says it. Otherwise it is the usual one.
    pub set: bool,
    pub usual: Value,
}

/// The settings that the page has, and the file that they are in.
#[derive(Debug, Serialize)]
pub struct ReadySettings {
    pub file: PathBuf,
    pub values: BTreeMap<Name, SettingValue>,
}

/// What a setting should be: a `value`, or the usual one.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSetting {
    pub name: Name,
    /// `null` is a value too: for the minutes it means never.
    #[serde(default, deserialize_with = "given")]
    pub value: Option<Value>,
    /// Take it out of the file, so that the usual one counts.
    #[serde(default)]
    pub usual: bool,
    /// What the file has to say still, or nothing is written. For taking a change back.
    pub was: Option<Was>,
    /// The other one of an engine and its model, to take a change of both back. Without it, Flab
    /// sees to the other one itself.
    pub also: Option<Other>,
}

/// What the other one of an engine and its model should be.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Other {
    #[serde(default, deserialize_with = "given")]
    pub value: Option<Value>,
    #[serde(default)]
    pub usual: bool,
    pub was: Option<Was>,
}

/// A value as it was seen.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Was {
    /// The file said it.
    pub set: bool,
    /// Without meaning if the file didn't say it.
    #[serde(default)]
    pub value: Value,
}

/// Tells `null` from a field that is missing.
fn given<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// What was changed. To undo it, send `old.value`, or `usual` if `old.set` is false.
#[derive(Debug, Serialize)]
pub struct SettingChange {
    pub name: Name,
    pub old: SettingValue,
    pub new: SettingValue,
    /// The model or engine that was changed with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub also: Option<Box<SettingChange>>,
}

fn parsed(text: &str) -> Value {
    // Only what `settings_file` took is parsed here, and a file that is empty says nothing.
    serde_json::from_str(text).unwrap_or_else(|_| json!({}))
}

/// Refuses to write over a value that isn't the one that was seen.
fn unchanged(was: Option<&Was>, now: &SettingValue) -> Result<()> {
    match was {
        Some(was) if was.set != now.set || was.set && was.value != now.value => Err(
            Error::Conflict("it was changed meanwhile, so Flab left it as it is".to_owned()),
        ),
        _ => Ok(()),
    }
}

/// The text with a setting at a `value`, or at the usual one.
fn changed(
    text: &str,
    name: Name,
    value: Option<Value>,
    usual: bool,
    settings: &Settings,
) -> Result<String> {
    match (value, usual) {
        (None, true) => settings_file::remove(text, name.path()),
        (Some(value), false) => with(text, name, &checked(name, value, settings)?),
        _ => Err(Error::Invalid(
            "say a `value`, or `\"usual\": true` for the usual one".to_owned(),
        )),
    }
}

/// The value as it goes into the file, or why it can't.
fn checked(name: Name, value: Value, settings: &Settings) -> Result<Value> {
    let invalid = |words: &str| Error::Invalid(words.to_owned());
    match name {
        Name::ConversationEngine | Name::ToolMakerEngine => {
            let engine = value.as_str().ok_or_else(|| invalid("name an engine"))?;
            if settings.engines.contains_key(engine) {
                return Ok(value);
            }
            let known: Vec<_> = settings.engines.keys().map(String::as_str).collect();
            Err(Error::Invalid(format!(
                "there is no engine `{engine}`. There is: {}",
                known.join(", ")
            )))
        }
        Name::ConversationModel | Name::ToolMakerModel => {
            let model = value.as_str().map(str::trim).filter(|model| {
                !model.is_empty()
                    && model.chars().count() <= LONGEST_MODEL
                    && !model.chars().any(char::is_control)
            });
            let model = model.ok_or_else(|| {
                invalid("write the model as the engine calls it, or choose the usual one")
            })?;
            Ok(json!(model))
        }
        Name::IdleMinutes => {
            let fits = value.is_null()
                || value
                    .as_f64()
                    .is_some_and(|minutes| (0.0..=MOST_IDLE_MINUTES).contains(&minutes));
            if fits {
                return Ok(value);
            }
            Err(invalid(
                "write a number of minutes from 0 to 525600, which is a year, or choose never",
            ))
        }
        Name::DailyFile => {
            let file = DailyFile::deserialize(&value).map_err(|_| {
                invalid("write the path of the file, such as `~/notes/{year}/{month}/{day}.md`")
            })?;
            let pattern = file.pattern();
            if pattern.chars().any(char::is_control) {
                return Err(invalid("a path has one line"));
            }
            let home = env::var_os("HOME").map(PathBuf::from);
            path_of(pattern, Zoned::now().date(), home.as_deref()).map_err(Error::Invalid)?;
            Ok(value)
        }
    }
}

/// The text with the new value. Headings that a person gave their daily file stay.
fn with(text: &str, name: Name, value: &Value) -> Result<String> {
    if name == Name::DailyFile
        && value.is_string()
        && parsed(text).get("daily_file").is_some_and(Value::is_object)
    {
        return settings_file::set(text, &["daily_file", "path"], value);
    }
    settings_file::set(text, name.path(), value)
}

impl Core {
    /// Each setting as it is now.
    pub(super) fn ready_settings(&self) -> Result<ReadySettings> {
        let path = self.settings_path();
        let file = parsed(&read_or_none(&path)?.unwrap_or_default());
        let engine = self.usual_engine(&self.settings()?)?;
        Ok(ReadySettings {
            values: Name::ALL
                .into_iter()
                .map(|name| (name, name.value_in(&file, &engine)))
                .collect(),
            file: path,
        })
    }

    /// Sets one value of `settings.json`, or takes it out. Only for a person on Flab's page.
    pub fn set_one_setting(&self, new: NewSetting, by: &Asker) -> Result<SettingChange> {
        only_a_person(by)?;
        let _one = SETTINGS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // A file that Flab can't read is left alone.
        let settings = self.settings()?;
        let file = changeable(&self.settings_path())?;
        let before = read_or_none(&file)?;
        let text = before.clone().unwrap_or_default();
        let name = new.name;
        let engine = self.usual_engine(&settings)?;
        let before_values = parsed(&text);
        let old = name.value_in(&before_values, &engine);
        let partner = name.partner();
        let other = partner.map(|partner| (partner, partner.value_in(&before_values, &engine)));
        // Checked under the lock that the write is made under.
        unchanged(new.was.as_ref(), &old)?;
        let mut after = changed(&text, name, new.value, new.usual, &settings)?;
        match (new.also, &other) {
            // Taking back a change of both: each as it was.
            (Some(also), Some((partner, other))) => {
                unchanged(also.was.as_ref(), other)?;
                after = changed(&after, *partner, also.value, also.usual, &settings)?;
            }
            (Some(_), None) => {
                return Err(Error::Invalid(
                    "only an engine and its model change together".to_owned(),
                ));
            }
            (None, Some((partner, other))) if name.is_engine() && other.set => {
                // The model was written for the engine that was in effect.
                if name.value_in(&parsed(&after), &engine).value != old.value {
                    after = settings_file::remove(&after, partner.path())?;
                }
            }
            (None, Some((partner, other))) if !name.is_engine() && !other.set => {
                // With a model, the engine that it is written for is written too.
                if name.found(&parsed(&after)).is_some() {
                    after = with(&after, *partner, &other.value)?;
                }
            }
            (None, _) => {}
        }
        if after != text {
            // What somebody wrote meanwhile isn't written over.
            if read_or_none(&file)? != before {
                return Err(Error::Conflict(format!(
                    "{} changed meanwhile. Try again",
                    file.display()
                )));
            }
            write_whole(&file, after.as_bytes())?;
        }
        let after = parsed(&after);
        let also = other.and_then(|(name, old)| {
            let new = name.value_in(&after, &engine);
            let same = (new.set, &new.value) == (old.set, &old.value);
            (!same).then(|| {
                Box::new(SettingChange {
                    name,
                    old,
                    new,
                    also: None,
                })
            })
        });
        let new = name.value_in(&after, &engine);
        Ok(SettingChange {
            name,
            old,
            new,
            also,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_file_says_counts_and_else_the_usual_one() {
        let file = json!({"idle_minutes": null, "conversation": {"engine": null, "model": "m"}});
        let of = |name: Name| {
            let value = name.value_in(&file, "opencode");
            (value.value, value.set)
        };
        assert_eq!(of(Name::IdleMinutes), (Value::Null, true));
        assert_eq!(of(Name::ConversationEngine), (json!("opencode"), false));
        assert_eq!(of(Name::ConversationModel), (json!("m"), true));
        assert_eq!(of(Name::DailyFile), (Value::Null, false));
        assert_eq!(
            Name::IdleMinutes.value_in(&json!({}), "opencode").value,
            json!(10)
        );
    }

    #[test]
    fn a_model_without_an_engine_stays_with_opencode() {
        let file = json!({"conversation": {"model": "m"}});
        let engine = |name: Name| name.value_in(&file, "claude").value;
        assert_eq!(engine(Name::ConversationEngine), json!("opencode"));
        assert_eq!(engine(Name::ToolMakerEngine), json!("claude"));
    }
}
