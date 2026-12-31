//! The models that an engine offers, as it said when a session of it was last opened: by the check of
//! an engine, by a conversation or by a stage of a run. Kept in Flab's data folder, so that a page
//! has them before anything starts. An engine is told apart by its command, so another command
//! doesn't get what this one said.
//!
//! Every text in it is a stranger's: an engine sends it, and a project's own settings of an engine
//! can put it there. So how many models and how much text of each are kept is limited, and nothing
//! of it can break a line or hide other text.

use std::collections::HashSet;
use std::env;
use std::fs::{self, DirBuilder};
use std::io::{self, Write as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{
    SessionConfigKind, SessionConfigOption, SessionConfigSelectOption, SessionConfigSelectOptions,
};
use flab_factory::is_unseen;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The folder of these files in Flab's data folder.
const FOLDER: &str = "engine-models";
/// As many models of one engine are kept.
const MOST_MODELS: usize = 2_000;
/// The longest value of a model, which is what an engine calls it.
pub const LONGEST_MODEL: usize = 200;
const LONGEST_NAME: usize = 200;
const LONGEST_GROUP: usize = 100;
pub(crate) const LONGEST_DESCRIPTION: usize = 500;

/// Whether this can be written as a model: one line of reasonable length, without space around it.
pub fn is_model(text: &str) -> bool {
    !text.is_empty()
        && text.trim() == text
        && text.chars().count() <= LONGEST_MODEL
        && !text.chars().any(char::is_control)
}

/// One model that an engine offers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// What the engine calls it, and what is sent back to choose it.
    pub value: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// What one engine said about its models.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    pub at: Timestamp,
    /// The command of the engine, as the settings have it.
    pub command: Vec<String>,
    /// The program that was started.
    pub path: Option<PathBuf>,
    /// The name and version that the engine gave for itself.
    pub version: Option<String>,
    /// It lets a model be chosen. Some engines don't.
    pub choice: bool,
    /// The one that it uses unless somebody chooses another, as a new session had it.
    pub own: Option<String>,
    pub models: Vec<Model>,
    /// It sent more than is kept, or something that Flab can't keep.
    #[serde(default)]
    pub more: bool,
}

/// What the engine that `command` starts said last, if Flab has heard it. A file that can't be read
/// is only something that nobody remembers.
pub fn offered(data: &Path, command: &[String]) -> Option<Offered> {
    let bytes = fs::read(file_of(data, command)).ok()?;
    let found: Offered = serde_json::from_slice(&bytes).ok()?;
    (found.command == command).then_some(found)
}

/// The data folder that has this folder of a run or of a conversation.
pub(crate) fn data_of(folder: &Path) -> Option<&Path> {
    let kind = folder.parent()?;
    let is_one = matches!(kind.file_name()?.to_str()?, "runs" | "conversations");
    kind.parent().filter(|_| is_one)
}

fn file_of(data: &Path, command: &[String]) -> PathBuf {
    let command = serde_json::to_vec(command).expect("it is valid JSON");
    let name: String = Sha256::digest(command)
        .iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    data.join(FOLDER).join(format!("{name}.json"))
}

/// What a session that was just opened says about models.
pub(crate) struct Heard<'a> {
    pub command: &'a [String],
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub options: Option<&'a [SessionConfigOption]>,
    /// The session began now. One that was loaded can have the model that a conversation chose.
    pub is_new: bool,
}

/// Keeps it in the data folder. It is only for showing, so a failure is told and nothing more.
pub(crate) fn keep(data: &Path, heard: Heard) {
    if let Err(error) = write(data, heard) {
        eprintln!("the models of an engine weren't kept: {error}");
    }
}

fn write(data: &Path, heard: Heard) -> io::Result<()> {
    let before = offered(data, heard.command);
    let found = listed(heard.options);
    // An engine that leaves its settings out when it loads a session says nothing by that.
    if found.is_none() && !heard.is_new {
        return Ok(());
    }
    let choice = found.is_some();
    let (models, current, more) = found.unwrap_or_default();
    let own = match heard.is_new {
        true => current,
        false => before.and_then(|before| before.own),
    };
    let offered = Offered {
        at: Timestamp::now(),
        command: heard.command.to_vec(),
        path: heard.path,
        version: heard.version.and_then(|text| shown(&text, LONGEST_NAME)),
        choice,
        own,
        models,
        more,
    };
    let file = file_of(data, heard.command);
    let folder = file.parent().expect("it is in a folder");
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(&serde_json::to_vec(&offered).expect("it is valid JSON"))?;
    new.persist(file).map_err(|error| error.error)?;
    Ok(())
}

/// The models, the current one, and whether something was left out. Nothing without a setting
/// `model`.
fn listed(options: Option<&[SessionConfigOption]>) -> Option<(Vec<Model>, Option<String>, bool)> {
    let option = options?.iter().find(|option| &*option.id.0 == "model")?;
    let SessionConfigKind::Select(select) = &option.kind else {
        return None;
    };
    let all: Vec<(Option<&str>, &SessionConfigSelectOption)> = match &select.options {
        SessionConfigSelectOptions::Ungrouped(all) => all.iter().map(|one| (None, one)).collect(),
        SessionConfigSelectOptions::Grouped(groups) => groups
            .iter()
            .flat_map(|group| {
                let name = Some(group.name.as_str());
                group.options.iter().map(move |one| (name, one))
            })
            .collect(),
        _ => Vec::new(),
    };
    let mut seen = HashSet::new();
    let mut models = Vec::new();
    let mut more = false;
    for (group, one) in all {
        let value = &*one.value.0;
        if !fits(value) || models.len() == MOST_MODELS {
            more = true;
        } else if seen.insert(value.to_owned()) {
            models.push(Model {
                value: value.to_owned(),
                name: shown(&one.name, LONGEST_NAME).unwrap_or_else(|| value.to_owned()),
                group: group.and_then(|group| shown(group, LONGEST_GROUP)),
                description: one
                    .description
                    .as_deref()
                    .and_then(|text| shown(text, LONGEST_DESCRIPTION)),
            });
        }
    }
    let current = select.current_value.to_string();
    let current = Some(current).filter(|current| fits(current));
    Some((models, current, more))
}

/// Whether a name of a stranger can be kept and sent back as it is: not too long, on one line, and
/// with nothing that can't be seen.
pub(crate) fn fits(value: &str) -> bool {
    is_model(value) && !value.chars().any(is_unseen)
}

/// Text of a stranger on one line, with nothing that can't be seen, and not longer than `longest`.
pub(crate) fn shown(text: &str, longest: usize) -> Option<String> {
    let line: String = text
        .chars()
        // Far more than is kept, so that a text of spaces doesn't take long.
        .take(longest * 4)
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|&c| !is_unseen(c))
        .collect();
    let cut: String = line.trim().chars().take(longest).collect();
    let cut = cut.trim_end();
    (!cut.is_empty()).then(|| cut.to_owned())
}

/// Text of a stranger on one line, with one space between words and nothing that can't be seen, for
/// whoever cuts it. It can be longer than `longest`, but not by much more than four times.
pub(crate) fn one_line(text: &str, longest: usize) -> String {
    let words = text.split(|c: char| c.is_whitespace() || c.is_control());
    let mut line = String::new();
    for word in words {
        let mut seen = word.chars().filter(|&c| !is_unseen(c)).peekable();
        if seen.peek().is_none() {
            continue;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.extend(seen.take(longest + 1));
        // A text can be very long, and no more than this is used.
        if line.len() > 4 * longest {
            break;
        }
    }
    line
}

/// Where a program of this name is, if it's on the `PATH`.
pub(crate) fn program_path(program: &str) -> Option<PathBuf> {
    let program = Path::new(program);
    if program.is_absolute() {
        return Some(program.to_owned());
    }
    // A relative path is read from the folder of the work, which says nothing about the engine.
    if program.components().count() != 1 {
        return None;
    }
    let path = env::var_os("PATH")?;
    let mut places = env::split_paths(&path).map(|folder| folder.join(program));
    places.find(|place| place.is_file())
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn options(current: &str, choices: &Value) -> Vec<SessionConfigOption> {
        let option = json!({
            "id": "model", "name": "Model", "type": "select",
            "currentValue": current, "options": choices,
        });
        serde_json::from_value(json!([option])).unwrap()
    }

    fn heard<'a>(options: Option<&'a [SessionConfigOption]>, is_new: bool) -> Heard<'a> {
        static COMMAND: std::sync::LazyLock<Vec<String>> =
            std::sync::LazyLock::new(|| vec!["engine".to_owned()]);
        Heard {
            command: &COMMAND,
            path: None,
            version: Some("Engine 1\n\u{202e}".to_owned()),
            options,
            is_new,
        }
    }

    #[test]
    fn groups_and_odd_text_of_a_stranger_are_kept_within_limits() {
        let long = "x".repeat(LONGEST_MODEL + 1);
        let choices = json!([
            {"group": "a", "name": "An\u{1b}[2J maker", "options": [
                {"value": "a/one", "name": "One\n\u{202e}evil", "description": "d".repeat(9_000)},
                {"value": "a/one", "name": "Again"},
                {"value": long, "name": "Long"},
                {"value": "a/\u{200b}hidden", "name": "Hidden"},
                {"value": " a/space", "name": "Space"},
                {"value": "a/two", "name": "  "},
            ]},
        ]);
        let found = options("a/one", &choices);
        let (models, current, more) = listed(Some(&found)).unwrap();
        assert!(more);
        assert_eq!(current.as_deref(), Some("a/one"));
        let values: Vec<_> = models.iter().map(|one| one.value.as_str()).collect();
        assert_eq!(values, ["a/one", "a/two"]);
        assert_eq!(models[0].name, "One evil");
        assert_eq!(models[0].group.as_deref(), Some("An [2J maker"));
        let description = models[0].description.as_ref().unwrap();
        assert_eq!(description.len(), LONGEST_DESCRIPTION);
        assert_eq!(models[1].name, "a/two");
    }

    #[test]
    fn many_models_are_cut() {
        let many: Vec<_> = (0..=MOST_MODELS)
            .map(|n| json!({"value": format!("m{n}"), "name": "M"}))
            .collect();
        let found = options("m0", &json!(many));
        let (models, _, more) = listed(Some(&found)).unwrap();
        assert_eq!((models.len(), more), (MOST_MODELS, true));
    }

    #[test]
    fn the_own_model_is_that_of_a_new_session() {
        let data = tempfile::tempdir().unwrap();
        let command = vec!["engine".to_owned()];
        let kept = || offered(data.path(), &command).unwrap();
        let choices = json!([{"value": "a", "name": "A"}, {"value": "b", "name": "B"}]);

        let first = options("a", &choices);
        keep(data.path(), heard(Some(&first), true));
        assert_eq!(kept().own.as_deref(), Some("a"));
        assert_eq!(kept().version.as_deref(), Some("Engine 1"));

        let chosen = options("b", &choices);
        keep(data.path(), heard(Some(&chosen), false));
        assert_eq!(kept().own.as_deref(), Some("a"));
        // A loaded session without settings changes nothing, a new one says there is no choice.
        keep(data.path(), heard(None, false));
        assert_eq!(kept().models.len(), 2);
        keep(data.path(), heard(None, true));
        assert_eq!((kept().choice, kept().models.len()), (false, 0));
        assert_eq!(offered(data.path(), &["other".to_owned()]), None);
    }

    #[test]
    fn only_folders_of_runs_and_conversations_have_a_data_folder() {
        let data = Some(Path::new("/data"));
        assert_eq!(data_of(Path::new("/data/runs/1")), data);
        assert_eq!(data_of(Path::new("/data/conversations/1")), data);
        assert_eq!(data_of(Path::new("/data/other/1")), None);
    }
}
