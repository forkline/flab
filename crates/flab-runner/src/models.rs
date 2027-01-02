//! The models that an engine offers and the mode in which it begins, as it said when a session of it
//! was last opened: by the check of an engine, by a conversation or by a stage of a run. Kept in
//! Flab's data folder, so that a page has them before anything starts. An engine is told apart by its
//! command, so another command doesn't get what this one said.
//!
//! Every text in it is a stranger's: an engine sends it, and a project's own settings of an engine
//! can put it there. So how many models and how much text of each are kept is limited, and nothing
//! of it can break a line or hide other text.

use std::collections::{HashMap, HashSet};
use std::env;
use std::fs::{self, DirBuilder};
use std::io::{self, Write as _};
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{
    SessionConfigKind, SessionConfigOption, SessionConfigSelect, SessionConfigSelectOption,
    SessionConfigSelectOptions,
};
use flab_factory::is_unseen;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::engine::{mode_of, modes_of};
use crate::record::Mode;
use crate::talk::Place;

/// The folder of these files in Flab's data folder.
const FOLDER: &str = "engine-models";
/// As many models of one engine are kept.
const MOST_MODELS: usize = 2_000;
/// The longest value of a model, which is what an engine calls it.
pub const LONGEST_MODEL: usize = 200;
const LONGEST_NAME: usize = 200;
/// The mode is kept for as many places of one engine, those of the latest sessions.
const MOST_PLACES: usize = 50;
/// Flab's own mode of a session: it says yes, each time once, to what the engine asks before it runs
/// something. For an engine without such a mode of its own. See
/// `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.
pub const FULL_ACCESS: &str = "flab:full-access";
/// An engine without modes, in which Flab answers nothing.
pub const AS_IT_IS: &str = "flab:own";
/// Before the names of those two. No engine and no repository can give a mode such a name.
pub(crate) const FLABS: &str = "flab:";

const LONGEST_GROUP: usize = 100;
/// More levels of effort than a person chooses from.
const MOST_EFFORTS: usize = 20;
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
    /// How much effort it can take, as far as the engine said it, from little to much.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub efforts: Vec<Effort>,
    /// The level that it takes if nobody chooses one, as the engine used it last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usual_effort: Option<String>,
}

/// A level of effort, as an engine calls it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effort {
    pub value: String,
    pub name: String,
}

/// The mode in which a new session began, before anybody chose one, so it is the one of the engine's
/// own settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Begins {
    /// Nothing if the engine has no modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// Those to choose from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Mode>,
    /// What the latest conversation there that the person began had instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person: Option<Box<ForPerson>>,
}

fn of_flab(mode: &str, name: &str, asks: Option<&str>) -> Mode {
    Mode {
        mode: mode.to_owned(),
        name: Some(name.to_owned()),
        description: None,
        asks: asks.map(str::to_owned),
        paid: false,
    }
}

/// See [`FULL_ACCESS`].
pub fn full_access() -> Mode {
    of_flab(FULL_ACCESS, "Full access", Some("never"))
}

/// Whether this is that one, and not one that an engine calls the same.
pub(crate) fn is_flabs(mode: &Mode) -> bool {
    mode.mode == FULL_ACCESS
}

/// See [`AS_IT_IS`].
pub(crate) fn as_it_is() -> Mode {
    of_flab(AS_IT_IS, "As in its settings", None)
}

/// The modes of an engine with Flab's own, which stands where Claude Code has its own.
pub(crate) fn with_full_access(mut modes: Vec<Mode>) -> Vec<Mode> {
    if modes.is_empty() {
        modes.push(as_it_is());
    }
    modes.push(full_access());
    modes
}

/// The modes of a conversation that a person begins in Flab's field. They can be more than those of
/// any other session, because only such a conversation may have the one that asks nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForPerson {
    /// The one in which it begins if the person chose none so far. Nothing if the engine has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// Those to choose from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Mode>,
}

/// Whether a mode is only a step of one task, so that a choice of it says nothing about the next
/// conversation. Every engine that has one calls it so.
pub fn is_one_step(mode: &str) -> bool {
    mode == "plan"
}

/// Where a session worked. The settings of a project can say another mode than the person's own, and
/// a private copy doesn't have those that Git ignores.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Spot {
    /// A new folder.
    Empty,
    /// A private copy of this repository.
    Copy { repository: PathBuf },
    /// This folder itself.
    Folder { path: PathBuf },
}

impl From<&Place> for Spot {
    fn from(place: &Place) -> Self {
        match place {
            Place::Empty => Self::Empty,
            Place::Copy { repository, .. } => Self::Copy {
                repository: repository.clone(),
            },
            Place::Folder { path, .. } => Self::Folder { path: path.clone() },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct BeginsIn {
    spot: Spot,
    begins: Begins,
}

/// A place that another version of Flab wrote, and that this one can't read, isn't known here. It is
/// written back as it was, and the others count.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Kept {
    Known(BeginsIn),
    Unread(Value),
}

/// What one engine said about its models and its modes.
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
    /// How its latest new session began, wherever that was. Missing if Flab never heard it, also in
    /// a file of an earlier version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub begins: Option<Begins>,
    /// The same for each place, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    places: Vec<Kept>,
}

impl Offered {
    /// How its latest new session in this place began, if there was one.
    pub fn begins_in(&self, spot: &Spot) -> Option<&Begins> {
        self.places.iter().find_map(|one| match one {
            Kept::Known(one) if one.spot == *spot => Some(&one.begins),
            _ => None,
        })
    }

    /// A new session began so, in this place if that says something about later ones. What is for
    /// the person's own conversations stays, if this was another one.
    fn began(&mut self, spot: Option<&Spot>, mut now: Begins) {
        if let Some(spot) = spot {
            if now.for_person.is_none() {
                now.for_person = self.begins_in(spot).and_then(|one| one.for_person.clone());
            }
            let is_here = |one: &Kept| matches!(one, Kept::Known(one) if one.spot == *spot);
            self.places.retain(|one| !is_here(one));
            let (spot, begins) = (spot.clone(), now.clone());
            self.places
                .insert(0, Kept::Known(BeginsIn { spot, begins }));
            self.places.truncate(MOST_PLACES);
        }
        if now.for_person.is_none() {
            now.for_person = self.begins.take().and_then(|one| one.for_person);
        }
        self.begins = Some(now);
    }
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

/// What a session that was just opened says about models and modes.
pub(crate) struct Heard<'a> {
    pub command: &'a [String],
    /// Where it works, if that says something about later ones.
    pub spot: Option<&'a Spot>,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
    pub options: Option<&'a [SessionConfigOption]>,
    /// The session began now. One that was loaded can have the model that a conversation chose.
    pub is_new: bool,
    /// The mode in which it began is kept later, by [`keep_mode`].
    pub mode_later: bool,
}

/// Keeps it in the data folder. It is only for showing, so a failure is told and nothing more.
pub(crate) fn keep(data: &Path, heard: Heard) {
    if let Err(error) = write(data, heard) {
        eprintln!("the models and the mode of an engine weren't kept: {error}");
    }
}

/// The same for the mode in which a new session began, if that is only known after its model was set.
pub(crate) fn keep_mode(data: &Path, command: &[String], spot: Option<&Spot>, now: Begins) {
    let Some(mut known) = offered(data, command) else {
        return;
    };
    known.began(spot, now);
    if let Err(error) = save(data, &known) {
        eprintln!("the mode of an engine wasn't kept: {error}");
    }
}

/// The same for the levels of effort of this model, which the session uses now. `usual` is the one that
/// it takes by itself, if that is known.
pub(crate) fn keep_efforts(
    data: &Path,
    command: &[String],
    model: &str,
    efforts: Vec<Effort>,
    usual: Option<String>,
) {
    let Some(mut known) = offered(data, command) else {
        return;
    };
    let before = known.clone();
    if let Some(one) = known.models.iter_mut().find(|one| one.value == model) {
        one.has(efforts, usual);
    }
    if known != before
        && let Err(error) = save(data, &known)
    {
        eprintln!("the levels of effort of a model weren't kept: {error}");
    }
}

impl Model {
    /// What the engine says of it while it uses it. Without levels, the model has none.
    fn has(&mut self, efforts: Vec<Effort>, usual: Option<String>) {
        self.usual_effort = usual.or(self.usual_effort.take());
        self.efforts = efforts;
        let efforts = &self.efforts;
        self.usual_effort
            .take_if(|usual| !efforts.iter().any(|one| one.value == *usual));
    }
}

/// The levels of the model that a session uses now.
pub(crate) fn efforts_of(options: Option<&[SessionConfigOption]>) -> Vec<Effort> {
    match select_of(options, "effort").map(|select| &select.options) {
        Some(SessionConfigSelectOptions::Ungrouped(all)) => {
            levels(all.iter().map(|one| (&*one.value.0, one.name.as_str())))
        }
        _ => Vec::new(),
    }
}

fn levels<'a>(all: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<Effort> {
    let mut levels: Vec<Effort> = Vec::new();
    for (value, name) in all.filter(|(value, _)| fits(value)).take(MOST_EFFORTS) {
        if !levels.iter().any(|one| one.value == value) {
            levels.push(Effort {
                value: value.to_owned(),
                name: shown(name, LONGEST_NAME).unwrap_or_else(|| value.to_owned()),
            });
        }
    }
    levels
}

fn write(data: &Path, heard: Heard) -> io::Result<()> {
    let before = offered(data, heard.command);
    let found = listed(heard.options);
    // An engine that leaves its settings out when it loads a session says nothing by that.
    if found.is_none() && !heard.is_new {
        return Ok(());
    }
    let choice = found.is_some();
    let (mut models, current, more) = found.unwrap_or_default();
    let (own, begins, places, known) = match before {
        Some(before) => (before.own, before.begins, before.places, before.models),
        None => (None, None, Vec::new(), Vec::new()),
    };
    // Some engines say the levels of effort only of the model that they use. Those of the others are as
    // it said them last.
    let mut known: HashMap<_, _> = known
        .into_iter()
        .map(|one| (one.value.clone(), one))
        .collect();
    for model in &mut models {
        let before = known.remove(&model.value);
        let before = before.map_or_else(Default::default, |one| (one.efforts, one.usual_effort));
        let says = std::mem::take(&mut model.efforts);
        model.has(if says.is_empty() { before.0 } else { says }, before.1);
        if current.as_ref() == Some(&model.value) {
            let usual = select_of(heard.options, "effort").map(|one| one.current_value.to_string());
            model.has(efforts_of(heard.options), usual.filter(|_| heard.is_new));
        }
    }
    let mut offered = Offered {
        at: Timestamp::now(),
        command: heard.command.to_vec(),
        path: heard.path,
        version: heard.version.and_then(|text| shown(&text, LONGEST_NAME)),
        choice,
        own: if heard.is_new { current } else { own },
        models,
        more,
        begins,
        places,
    };
    if heard.is_new && !heard.mode_later {
        let now = Begins {
            mode: mode_of(heard.options),
            modes: modes_of(heard.options),
            for_person: None,
        };
        offered.began(heard.spot, now);
    }
    save(data, &offered)
}

fn save(data: &Path, offered: &Offered) -> io::Result<()> {
    let file = file_of(data, &offered.command);
    let folder = file.parent().expect("it is in a folder");
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(&serde_json::to_vec(offered).expect("it is valid JSON"))?;
    new.persist(file).map_err(|error| error.error)?;
    Ok(())
}

fn select_of<'a>(
    options: Option<&'a [SessionConfigOption]>,
    id: &str,
) -> Option<&'a SessionConfigSelect> {
    match &options?.iter().find(|one| &*one.id.0 == id)?.kind {
        SessionConfigKind::Select(select) => Some(select),
        _ => None,
    }
}

/// The models, the current one, and whether something was left out. Nothing without a setting
/// `model`.
fn listed(options: Option<&[SessionConfigOption]>) -> Option<(Vec<Model>, Option<String>, bool)> {
    let select = select_of(options, "model")?;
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
                efforts: says_of(one),
                usual_effort: None,
            });
        }
    }
    let current = select.current_value.to_string();
    let current = Some(current).filter(|current| fits(current));
    Some((models, current, more))
}

/// The levels that an engine says of a model which it doesn't use now, as Flab's adapter for Claude
/// Code does.
fn says_of(choice: &SessionConfigSelectOption) -> Vec<Effort> {
    let meta = choice.meta.as_ref();
    let all = meta.and_then(|meta| meta.get("flab/efforts")?.as_array());
    let all = all.into_iter().flatten().filter_map(Value::as_str);
    levels(all.map(|one| (one, one)))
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

/// Text of a stranger for between “ and ”. Nothing in it can look like the quote that ends it, so
/// what comes after that isn't taken for what Flab says. One apostrophe stays as it is. The page has
/// the same in `ui/shell/src/visibly.ts`.
pub fn in_quotes(text: &str, longest: usize) -> String {
    let mut quoted = String::new();
    let mut was_mark = false;
    for c in shown(text, longest).unwrap_or_default().chars() {
        let mark = if c == '“' {
            Some('‘')
        } else if DOUBLE.contains(c) {
            Some('’')
        } else {
            SINGLE.contains(c).then_some(c)
        };
        // Two halves beside each other look like a whole one.
        match mark {
            Some(_) if was_mark => {}
            _ => quoted.push(mark.unwrap_or(c)),
        }
        was_mark = mark.is_some();
    }
    quoted
}

/// What looks like a double quote, and what looks like one half of it.
const DOUBLE: &str = "\"”„‟«»″‴⁗‶‷❝❞❠⹂〃〝〞〟＂\u{1f676}\u{1f677}\u{1f678}¨ʺ˝ˮ˵˶״";
const SINGLE: &str = "'`´‘’‚‛′‵‹›❛❜❟＇｀ʹʻʼʽʾʿˈˊˋ˴՚՛՝׳ߴߵ᾽᾿`´῾Ꞌꞌ";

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
    use serde_json::json;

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
            spot: None,
            path: None,
            version: Some("Engine 1\n\u{202e}".to_owned()),
            options,
            is_new,
            mode_later: false,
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
    fn each_model_keeps_its_own_levels_of_effort() {
        let data = tempfile::tempdir().unwrap();
        let command = vec!["engine".to_owned()];
        let of = |name: &str| {
            let known = offered(data.path(), &command).unwrap();
            let one = known.models.into_iter().find(|one| one.value == name);
            let one = one.unwrap();
            let levels: Vec<_> = one.efforts.into_iter().map(|one| one.name).collect();
            (levels.join(" "), one.usual_effort)
        };
        // One engine says them for each model, another one only for the model that it uses.
        let choices = json!([
            {"value": "a", "name": "A"},
            {"value": "b", "name": "B", "_meta": {"flab/efforts": ["low", "low", "high", 3]}},
        ]);
        let mut first = options("a", &choices);
        let effort = json!({
            "id": "effort", "name": "Effort", "type": "select", "currentValue": "medium",
            "options": [
                {"value": "medium", "name": "Medium"},
                {"value": "high", "name": "High\n\u{202e}"},
                {"value": "x\u{200b}", "name": "Hidden"},
            ],
        });
        first.push(serde_json::from_value(effort).unwrap());
        keep(data.path(), heard(Some(&first), true));
        assert_eq!(
            of("a"),
            ("Medium High".to_owned(), Some("medium".to_owned()))
        );
        assert_eq!(of("b"), ("low high".to_owned(), None));

        // A list that says nothing of them takes nothing away.
        keep(data.path(), heard(Some(&options("b", &choices)), false));
        assert_eq!(
            of("a"),
            ("Medium High".to_owned(), Some("medium".to_owned()))
        );

        let level = |name: &str| Effort {
            value: name.to_owned(),
            name: name.to_owned(),
        };
        let usual = Some("high".to_owned());
        keep_efforts(
            data.path(),
            &command,
            "b",
            vec![level("high")],
            usual.clone(),
        );
        assert_eq!(of("b"), ("high".to_owned(), usual));
        // Without the level that was the usual one, nobody knows which one is.
        keep_efforts(data.path(), &command, "b", vec![level("low")], None);
        assert_eq!(of("b"), ("low".to_owned(), None));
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

    /// A session in the mode `current`, of an engine that says how much some of its modes ask.
    fn in_mode(current: &str) -> Vec<SessionConfigOption> {
        let mode = |value, name, asks: Value| json!({"value": value, "name": name, "_meta": asks});
        let modes = json!([
            mode("ask", "Ask", json!({"flab/asks": "changes"})),
            mode("free", "Free", json!({"flab/asks": "never"})),
            {"value": "odd", "name": "Odd", "description": "Does\n odd things"},
        ]);
        let option = json!({
            "id": "mode", "name": "Mode", "type": "select",
            "currentValue": current, "options": modes,
        });
        serde_json::from_value(json!([option])).unwrap()
    }

    #[test]
    fn the_mode_of_the_settings_is_that_of_a_new_session_in_each_place() {
        let data = tempfile::tempdir().unwrap();
        let command = vec!["engine".to_owned()];
        let kept = || offered(data.path(), &command).unwrap();
        let keep_in = |mode: &str, spot: Option<&Spot>, is_new| {
            let options = in_mode(mode);
            let heard = Heard {
                spot,
                ..heard(Some(&options), is_new)
            };
            keep(data.path(), heard);
        };
        let copy = Spot::Copy {
            repository: "/shop".into(),
        };
        let folder = Spot::Folder {
            path: "/shop".into(),
        };
        let mode = |begins: Option<&Begins>| {
            let mode = begins.unwrap().mode.clone().unwrap();
            (mode.mode, mode.asks)
        };

        keep_in("ask", Some(&copy), true);
        keep_in("free", Some(&folder), true);
        let (ask, free) = (
            ("ask".to_owned(), Some("changes".to_owned())),
            ("free".to_owned(), Some("never".to_owned())),
        );
        assert_eq!(mode(kept().begins.as_ref()), free);
        assert_eq!(mode(kept().begins_in(&copy)), ask);
        assert_eq!(mode(kept().begins_in(&folder)), free);
        assert_eq!(kept().begins_in(&Spot::Empty), None);
        assert_eq!(kept().begins.unwrap().modes.len(), 3);

        // Whoever goes on may have chosen the mode.
        keep_in("odd", Some(&copy), false);
        assert_eq!(mode(kept().begins_in(&copy)), ask);
        assert_eq!(mode(kept().begins.as_ref()), free);
        // The one of a run says something about none of them.
        keep_in("odd", None, true);
        assert_eq!(mode(kept().begins.as_ref()), ("odd".to_owned(), None));
        assert_eq!(mode(kept().begins_in(&copy)), ask);

        for n in 0..=MOST_PLACES {
            let path = format!("/{n}").into();
            keep_in("ask", Some(&Spot::Folder { path }), true);
        }
        assert_eq!(kept().places.len(), MOST_PLACES);
        assert_eq!(kept().begins_in(&copy), None);
    }

    #[test]
    fn a_place_of_a_newer_version_is_not_known_and_stays_in_the_file() {
        let data = tempfile::tempdir().unwrap();
        let command = vec!["engine".to_owned()];
        let kept = || offered(data.path(), &command).unwrap();
        let options = in_mode("ask");
        let keep_in = |spot: &Spot| {
            let spot = Some(spot);
            let heard = Heard {
                spot,
                ..heard(Some(&options), true)
            };
            keep(data.path(), heard);
        };
        let folder = |path: &str| Spot::Folder { path: path.into() };
        keep_in(&folder("/one"));

        let file = file_of(data.path(), &command);
        let read = || -> Value { serde_json::from_slice(&fs::read(&file).unwrap()).unwrap() };
        let newer = json!({"spot": {"type": "elsewhere", "host": "a"}, "begins": {"x": [1]}});
        let mut all = read();
        all["places"]
            .as_array_mut()
            .unwrap()
            .insert(0, newer.clone());
        fs::write(&file, all.to_string()).unwrap();

        assert!(kept().begins_in(&folder("/one")).is_some());
        assert_eq!(kept().begins_in(&Spot::Empty), None);
        keep_in(&folder("/two"));
        assert!(kept().begins_in(&folder("/one")).is_some());
        assert!(kept().begins_in(&folder("/two")).is_some());
        assert_eq!(read()["places"][1], newer);
    }

    #[test]
    fn the_words_of_a_mode_have_nothing_that_cannot_be_seen() {
        let mode = json!({
            "value": "x",
            "name": "Asks\u{200b} \u{202e}before\nchanges",
            "description": format!("Plans\u{200b}\nonly{}", ".".repeat(300)),
        });
        let option = json!({
            "id": "mode", "name": "Mode", "type": "select", "currentValue": "x", "options": [mode],
        });
        let options: Vec<SessionConfigOption> = serde_json::from_value(json!([option])).unwrap();
        let mode = mode_of(Some(&options)).unwrap();
        assert_eq!(mode.name.as_deref(), Some("Asks before changes"));
        let described = mode.description.unwrap();
        assert!(described.starts_with("Plans only..."), "{described}");
        assert_eq!(described.chars().count(), 200);
    }

    #[test]
    fn words_of_a_stranger_cannot_end_their_quotes() {
        let quoted = |text| in_quotes(text, 100);
        assert_eq!(quoted("The engine's own"), "The engine's own");
        assert_eq!(quoted("x”, and it asks"), "x’, and it asks");
        assert_eq!(quoted("x'', \"y\" ‘’z"), "x', ’y’ ‘z");
        assert_eq!(quoted("a “b” c"), "a ‘b’ c");
        assert_eq!(quoted("x\u{200b}\n"), "x");
    }

    #[test]
    fn an_engine_without_modes_and_one_that_was_never_heard_are_told_apart() {
        let data = tempfile::tempdir().unwrap();
        let command = vec!["engine".to_owned()];
        keep(data.path(), heard(None, true));
        let found = offered(data.path(), &command).unwrap();
        let none = Begins {
            mode: None,
            modes: Vec::new(),
            for_person: None,
        };
        assert_eq!(found.begins, Some(none));

        // A file of a version that kept no mode.
        let file = file_of(data.path(), &command);
        let mut older: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        older.as_object_mut().unwrap().remove("begins");
        fs::write(&file, older.to_string()).unwrap();
        let found = offered(data.path(), &command).unwrap();
        assert_eq!((found.begins, found.places), (None, Vec::new()));
        // A session that is loaded again doesn't say it either.
        let models = options("a", &json!([{"value": "a", "name": "A"}]));
        let options = [in_mode("free"), models].concat();
        keep(data.path(), heard(Some(&options), false));
        assert_eq!(offered(data.path(), &command).unwrap().begins, None);
    }

    #[test]
    fn only_folders_of_runs_and_conversations_have_a_data_folder() {
        let data = Some(Path::new("/data"));
        assert_eq!(data_of(Path::new("/data/runs/1")), data);
        assert_eq!(data_of(Path::new("/data/conversations/1")), data);
        assert_eq!(data_of(Path::new("/data/other/1")), None);
    }
}
