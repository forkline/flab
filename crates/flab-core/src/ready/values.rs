//! The values of `settings.json` that a person sets on Flab's page. Each is one value of Flab's own
//! file, so it is written in one step, and the answer has the old one for Undo. See
//! `docs/decisions/0102-first-start-without-a-tour.md#settings-in-one-step`.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

use flab_runner::asker::Asker;
use flab_runner::harness::first_engine;
use jiff::Zoned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};

use super::{SETTINGS, changeable, only_a_person, read_or_none, settings_file, write_whole};
use crate::day::{DailyFile, path_of};
use crate::definitions::{Settings, ToolMaker, checked_model};
use crate::{Core, Error, Result, editor};

/// Longer than this is better said as never.
const MOST_IDLE_MINUTES: f64 = 525_600.0;
/// What the name of the usual model of an engine begins with.
const MODELS: &str = "models.";
/// What the name of the keys of an action begins with.
const KEYS: &str = "keys.";
/// Longer than any keys that can be pressed.
const LONGEST_KEYS: usize = 64;

/// One of the settings that the page has. It is written as in the file, such as
/// `conversation.engine`, `models.opencode` for the usual model of the engine `opencode`, and
/// `keys.commands` for the keys of an action of Flab's page.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String", into = "String")]
pub enum Name {
    ConversationEngine,
    ConversationModel,
    ToolMakerEngine,
    ToolMakerModel,
    IdleMinutes,
    DailyFile,
    Editor,
    TaskLists,
    Notifications,
    /// The usual model of the engine of this name.
    Model(String),
    /// The keys of the action of this name. Which actions there are, and which keys count, only
    /// the page knows, which ignores the others and says so.
    Keys(String),
}

/// All but the models of the engines, with how they are written.
const FIXED: [(Name, &str); 9] = [
    (Name::ConversationEngine, "conversation.engine"),
    (Name::ConversationModel, "conversation.model"),
    (Name::ToolMakerEngine, "tool_maker.engine"),
    (Name::ToolMakerModel, "tool_maker.model"),
    (Name::IdleMinutes, "idle_minutes"),
    (Name::DailyFile, "daily_file"),
    (Name::Editor, "editor"),
    (Name::TaskLists, "task_lists"),
    (Name::Notifications, "notifications"),
];

impl TryFrom<String> for Name {
    type Error = String;

    fn try_from(written: String) -> std::result::Result<Self, String> {
        if let Some(engine) = written.strip_prefix(MODELS) {
            return Ok(Self::Model(engine.to_owned()));
        }
        if let Some(action) = written.strip_prefix(KEYS) {
            return Ok(Self::Keys(action.to_owned()));
        }
        let found = FIXED.into_iter().find(|(_, name)| *name == written);
        found
            .map(|(name, _)| name)
            .ok_or_else(|| format!("there is no setting `{written}`"))
    }
}

impl From<Name> for String {
    fn from(name: Name) -> Self {
        if let Name::Model(engine) = &name {
            return format!("{MODELS}{engine}");
        }
        if let Name::Keys(action) = &name {
            return format!("{KEYS}{action}");
        }
        let found = FIXED.iter().find(|(one, _)| *one == name);
        found.expect("all others are in the list").1.to_owned()
    }
}

/// What the file says in `conversation` or `tool_maker`.
fn usage(file: &Value, key: &str) -> ToolMaker {
    let found = file.get(key);
    found
        .and_then(|found| ToolMaker::deserialize(found).ok())
        .unwrap_or_default()
}

impl Name {
    /// The model that goes with an engine, and the engine that goes with a model. A model is
    /// written for one engine, so the two are kept together.
    fn partner(&self) -> Option<Self> {
        match self {
            Self::ConversationEngine => Some(Self::ConversationModel),
            Self::ConversationModel => Some(Self::ConversationEngine),
            Self::ToolMakerEngine => Some(Self::ToolMakerModel),
            Self::ToolMakerModel => Some(Self::ToolMakerEngine),
            Self::IdleMinutes
            | Self::DailyFile
            | Self::Editor
            | Self::TaskLists
            | Self::Notifications
            | Self::Model(_)
            | Self::Keys(_) => None,
        }
    }

    fn is_engine(&self) -> bool {
        matches!(self, Self::ConversationEngine | Self::ToolMakerEngine)
    }

    /// Without a word about it, a new conversation has the engine of the one before.
    fn is_of_conversations(&self) -> bool {
        matches!(self, Self::ConversationEngine | Self::ConversationModel)
    }

    /// Where it is in the file.
    fn path(&self) -> Vec<&str> {
        match self {
            Self::ConversationEngine => vec!["conversation", "engine"],
            Self::ConversationModel => vec!["conversation", "model"],
            Self::ToolMakerEngine => vec!["tool_maker", "engine"],
            Self::ToolMakerModel => vec!["tool_maker", "model"],
            Self::IdleMinutes => vec!["idle_minutes"],
            Self::DailyFile => vec!["daily_file"],
            Self::Editor => vec!["editor"],
            Self::TaskLists => vec!["task_lists"],
            Self::Notifications => vec!["notifications"],
            Self::Model(engine) => vec!["models", engine],
            Self::Keys(action) => vec!["keys", action],
        }
    }

    /// What counts while the file says nothing. `null` is the engine's own model, no file, or the
    /// first editor that is there.
    /// `engine` is the usual one.
    fn usual(&self, file: &Value, engine: &str) -> Value {
        // The usual model of the engine that `conversation` or `tool_maker` comes to.
        let of_engine = |name: Self| {
            let engine = name.value_in(file, engine).value;
            let model = engine.as_str().map(|engine| Self::Model(engine.to_owned()));
            let model = model.and_then(|model| model.found(file).cloned());
            model.unwrap_or(Value::Null)
        };
        match self {
            Self::ConversationEngine | Self::ToolMakerEngine => json!(engine),
            Self::ConversationModel => of_engine(Self::ConversationEngine),
            Self::ToolMakerModel => of_engine(Self::ToolMakerEngine),
            // The first editor that is there is found at each press.
            // The page knows the usual keys of its actions.
            Self::DailyFile | Self::Editor | Self::Keys(_) => Value::Null,
            Self::IdleMinutes => json!(10),
            Self::TaskLists => json!(true),
            Self::Notifications => json!(true),
            // What an older file says for the conversations with this engine.
            Self::Model(of) => json!(usage(file, "conversation").model_of(of)),
        }
    }

    /// What the file says of it, if it says anything.
    fn found<'a>(&self, file: &'a Value) -> Option<&'a Value> {
        let found = self
            .path()
            .iter()
            .try_fold(file, |value, key| value.get(key));
        // For the minutes, `null` is a value of its own: the engine stays.
        found.filter(|value| !value.is_null() || *self == Self::IdleMinutes)
    }

    /// As the file has it. `engine` is the usual one.
    fn value_in(&self, file: &Value, engine: &str) -> SettingValue {
        let found = self.found(file);
        // An engine that isn't named, next to a model that is, is the first one, which it was
        // written for.
        let model = self.partner().filter(|_| self.is_engine());
        let model = model.is_some_and(|model| model.found(file).is_some());
        let first = first_engine();
        let engine = if model && found.is_none_or(|found| found == first) {
            first
        } else {
            engine
        };
        let usual = self.usual(file, engine);
        SettingValue {
            value: found.cloned().unwrap_or_else(|| usual.clone()),
            set: found.is_some(),
            usual,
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
    /// `keys` as the file has it, which can be anything. The page reads it and says what in it
    /// doesn't count.
    pub keys: Value,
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
    name: &Name,
    value: Option<Value>,
    usual: bool,
    settings: &Settings,
) -> Result<String> {
    match (value, usual) {
        (None, true) => settings_file::remove(text, &name.path()),
        (Some(value), false) => with(text, name, &checked(name, value, settings)?),
        _ => Err(Error::Invalid(
            "say a `value`, or `\"usual\": true` for the usual one".to_owned(),
        )),
    }
}

/// The value as it goes into the file, or why it can't.
fn checked(name: &Name, value: Value, settings: &Settings) -> Result<Value> {
    let invalid = |words: &str| Error::Invalid(words.to_owned());
    let known = |engine: &str| {
        if settings.engines.contains_key(engine) {
            return Ok(());
        }
        let known: Vec<_> = settings.engines.keys().map(String::as_str).collect();
        Err(Error::Invalid(format!(
            "there is no engine `{engine}`. There is: {}",
            known.join(", ")
        )))
    };
    let model = |value: &Value| {
        // Anything that isn't text gets the same words as an empty one.
        checked_model(value.as_str().unwrap_or_default()).map(Value::from)
    };
    match name {
        Name::ConversationEngine | Name::ToolMakerEngine => {
            known(value.as_str().ok_or_else(|| invalid("name an engine"))?)?;
            Ok(value)
        }
        Name::ConversationModel | Name::ToolMakerModel => model(&value),
        Name::Model(engine) => {
            known(engine)?;
            model(&value)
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
        Name::TaskLists => {
            if value.is_boolean() {
                return Ok(value);
            }
            Err(invalid("choose `true` or `false`"))
        }
        Name::Editor => {
            let editor = value.as_str().ok_or_else(|| invalid("name an editor"))?;
            if editor::ids().any(|id| id == editor) {
                return Ok(value);
            }
            Err(Error::Invalid(editor::unknown(editor)))
        }
        Name::Notifications if value.is_boolean() => Ok(value),
        Name::Notifications => Err(invalid("say `true` or `false`")),
        Name::Keys(action) => {
            let is_name = |byte: u8| byte.is_ascii_lowercase() || byte == b'_';
            let keys = value.as_str().filter(|keys| {
                (1..=LONGEST_KEYS).contains(&keys.len()) && !keys.chars().any(char::is_control)
            });
            if keys.is_some() && !action.is_empty() && action.bytes().all(is_name) {
                return Ok(value);
            }
            Err(invalid("write keys such as `Ctrl+Shift+K`"))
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
fn with(text: &str, name: &Name, value: &Value) -> Result<String> {
    if *name == Name::DailyFile
        && value.is_string()
        && parsed(text).get("daily_file").is_some_and(Value::is_object)
    {
        return settings_file::set(text, &["daily_file", "path"], value);
    }
    settings_file::set(text, &name.path(), value)
}

impl Core {
    /// Each setting as it is now.
    pub(super) fn ready_settings(&self) -> Result<ReadySettings> {
        let path = self.settings_path();
        let file = parsed(&read_or_none(&path)?.unwrap_or_default());
        let settings = self.settings()?;
        let usual = self.usual_engine(&settings)?;
        let last = self.begins_with(&settings)?.engine;
        let fixed = FIXED.into_iter().map(|(name, _)| name);
        let models = settings.engines.keys().cloned().map(Name::Model);
        Ok(ReadySettings {
            keys: file.get("keys").cloned().unwrap_or_default(),
            values: fixed
                .chain(models)
                .map(|name| {
                    let engine = if name.is_of_conversations() {
                        &last
                    } else {
                        &usual
                    };
                    let value = name.value_in(&file, engine);
                    (name, value)
                })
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
        let engine = if name.is_of_conversations() {
            self.begins_with(&settings)?.engine
        } else {
            self.usual_engine(&settings)?
        };
        let before_values = parsed(&text);
        let old = name.value_in(&before_values, &engine);
        let partner = name.partner();
        let other = partner.map(|partner| {
            let value = partner.value_in(&before_values, &engine);
            (partner, value)
        });
        // Checked under the lock that the write is made under.
        unchanged(new.was.as_ref(), &old)?;
        let mut after = changed(&text, &name, new.value, new.usual, &settings)?;
        match (new.also, &other) {
            // Taking back a change of both: each as it was.
            (Some(also), Some((partner, other))) => {
                unchanged(also.was.as_ref(), other)?;
                after = changed(&after, partner, also.value, also.usual, &settings)?;
            }
            (Some(_), None) => {
                return Err(Error::Invalid(
                    "only an engine and its model change together".to_owned(),
                ));
            }
            (None, Some((partner, other))) if name.is_engine() && other.set => {
                // The model was written for the engine that was in effect.
                if name.value_in(&parsed(&after), &engine).value != old.value {
                    after = settings_file::remove(&after, &partner.path())?;
                }
            }
            (None, Some((partner, other))) if !name.is_engine() && !other.set => {
                // With a model, the engine that it is written for is written too.
                if name.found(&parsed(&after)).is_some() {
                    after = with(&after, partner, &other.value)?;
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
        assert_eq!(of(Name::TaskLists), (json!(true), false));
        assert_eq!(
            Name::IdleMinutes.value_in(&json!({}), "opencode").value,
            json!(10)
        );
    }

    #[test]
    fn notifications_are_on_until_somebody_turns_them_off() {
        let of = |file: Value| {
            let value = Name::Notifications.value_in(&file, "opencode");
            (value.value, value.set)
        };
        assert_eq!(of(json!({})), (json!(true), false));
        assert_eq!(of(json!({"notifications": null})), (json!(true), false));
        assert_eq!(of(json!({"notifications": false})), (json!(false), true));

        let settings = Settings::default();
        let set = |value: Value| checked(&Name::Notifications, value, &settings);
        assert_eq!(set(json!(false)).unwrap(), json!(false));
        for value in [json!("false"), json!(0), json!(null), json!({})] {
            assert!(matches!(set(value), Err(Error::Invalid(_))));
        }
    }

    #[test]
    fn keys_are_text_under_the_name_of_an_action() {
        let settings = Settings::default();
        let set = |name: &str, value: Value| {
            let name = Name::try_from(name.to_owned()).unwrap();
            checked(&name, value, &settings)
        };
        assert_eq!(
            set("keys.new_work", json!("Ctrl+Shift+K")).unwrap(),
            json!("Ctrl+Shift+K")
        );
        for (name, value) in [
            ("keys.new_work", json!(5)),
            ("keys.new_work", json!("")),
            ("keys.new_work", json!("a\nb")),
            ("keys.new_work", json!("x".repeat(65))),
            ("keys.", json!("Ctrl+K")),
            ("keys.a.b", json!("Ctrl+K")),
        ] {
            assert!(set(name, value.clone()).is_err(), "{name} {value}");
        }
        let text = changed(
            "{}",
            &Name::Keys("commands".to_owned()),
            Some(json!("Alt+K")),
            false,
            &settings,
        );
        let file = parsed(&text.unwrap());
        assert_eq!(file, json!({"keys": {"commands": "Alt+K"}}));
    }

    #[test]
    fn a_model_without_an_engine_stays_with_opencode() {
        let file = json!({"conversation": {"model": "m"}});
        let engine = |name: Name| name.value_in(&file, "claude").value;
        assert_eq!(engine(Name::ConversationEngine), json!("opencode"));
        assert_eq!(engine(Name::ToolMakerEngine), json!("claude"));
    }

    #[test]
    fn the_usual_model_of_an_engine_is_named_after_it() {
        let name = |written: &str| Name::try_from(written.to_owned()).unwrap();
        assert_eq!(
            name("models.my.engine"),
            Name::Model("my.engine".to_owned())
        );
        for written in ["conversation.model", "models.claude"] {
            assert_eq!(String::from(name(written)), written);
        }
        assert!(Name::try_from("engines".to_owned()).is_err());

        // An older `conversation.model` counts for its engine, and for no other.
        let file = json!({"conversation": {"model": "m"}, "models": {"claude": "c"}});
        let of = |written: &str| {
            let value = name(written).value_in(&file, "claude");
            (value.value, value.set)
        };
        assert_eq!(of("models.opencode"), (json!("m"), false));
        assert_eq!(of("models.claude"), (json!("c"), true));
        assert_eq!(of("models.other"), (Value::Null, false));
        // For making tools nothing is named, so the usual one of the usual engine shows.
        assert_eq!(of("tool_maker.model"), (json!("c"), false));
    }
}
