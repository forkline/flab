//! Writing what a person arranged into the file of the workspace, in the Flab repository: the plan
//! with the difference, and then one commit of that file. See
//! `docs/decisions/0099-a-workspace-is-a-file.md#into-the-repository`.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::Path;

use flab_factory::{
    OWN_WORKSPACES, Place, Source, WORKSPACES, Workspace, WorkspaceColumn, WorkspacePanel,
    check_workspace_name, connections, connectors, lost_comments, read_draft, read_workspace,
    repository_address, warning_about_value, write_yaml,
};
use flab_runner::asker::Asker;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::made::Made;
use super::{Arrangement, PanelSettings, SharedSettings, each_panel, key_of, remember, wiring_of};
use crate::repository::{Change, Edits, File, Repository};
use crate::tools::commands::compare;
use crate::tools::edit::{Edited, Plan, Touched, hash_of, may_edit};
use crate::tools::{Tools, lock};
use crate::{Error, Result};

/// What somebody wants to do with the file of a workspace.
#[derive(Debug, Default, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum FileEdit {
    /// What is arranged, into the file.
    #[default]
    Save,
    /// The file as it was after a commit.
    GoBack { commit: String },
    /// The file, out of the repository.
    Remove,
}

#[derive(Debug, Default, Deserialize)]
pub struct WorkspaceEdit {
    #[serde(flatten)]
    pub edit: FileEdit,
    /// The `turn` of what the person arranged, which they saw. Only for [`FileEdit::Save`].
    #[serde(default)]
    pub seen: u64,
    /// The settings of yours that go into the file too. None without saying so.
    #[serde(default)]
    pub ticks: Vec<Tick>,
    /// From the plan that the person saw.
    #[serde(default)]
    pub agree: Option<String>,
}

/// A value of yours, by the panel and the setting that it is for.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Tick {
    pub panel: String,
    pub name: String,
}

/// A value of yours that could go into the file.
#[derive(Debug, Serialize)]
pub struct YourValue {
    pub panel: String,
    pub name: String,
    pub value: String,
    /// Why it may be better not to share it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WorkspaceSaved {
    #[serde(flatten)]
    pub edited: Edited,
    /// What is arranged and doesn't go into the file, each in words.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<String>,
    /// Your settings of panels of the file, where it says something else. Each can get a tick.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<YourValue>,
    /// What is in the text of the file although it may be about you.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

/// Besides the plan, what the person has to know.
#[derive(Default)]
struct Said {
    out: Vec<String>,
    values: Vec<YourValue>,
    warnings: Vec<String>,
}

type Sides = BTreeMap<String, String>;

enum Step {
    Done(Edited),
    /// With the difference still to make, from the first to the second.
    Plan(Plan, Sides, Sides),
}

/// Flab's own files, which are what one of yours begins from.
pub(super) fn flabs_own(name: &str) -> Option<&'static str> {
    Some(match name {
        "today" => include_str!("../../workspaces/today.yaml"),
        "queue" => include_str!("../../workspaces/queue.yaml"),
        "work" => include_str!("../../workspaces/work.yaml"),
        "runs" => include_str!("../../workspaces/runs.yaml"),
        "factories" => include_str!("../../workspaces/factories.yaml"),
        _ => return None,
    })
}

impl Tools {
    /// Changes the file of a workspace. First answers with a plan, and does it when `agree` names
    /// that plan. Only the person, on Flab's page. Never pushes.
    pub async fn save_workspace(
        &self,
        name: &str,
        wanted: WorkspaceEdit,
        by: &Asker,
    ) -> Result<WorkspaceSaved> {
        may_edit(by)?;
        let (step, said) = self
            .blocking(name, move |tools, name| {
                tools.try_save_workspace(name, &wanted)
            })
            .await?;
        let edited = match step {
            Step::Done(edited) => edited,
            Step::Plan(mut plan, before, after) => {
                plan.diff = compare(&before, &after).await?;
                Edited::Plan { plan }
            }
        };
        Ok(WorkspaceSaved {
            edited,
            out: said.out,
            values: said.values,
            warnings: said.warnings,
        })
    }

    /// The commits that changed the file of a workspace, the newest first.
    pub fn workspace_history(&self, name: &str, by: &Asker) -> Result<Vec<Change>> {
        may_edit(by)?;
        let (flab, _) = self.workspace_place(name)?;
        Repository::open_at_top(&flab)?.changes(&format!("{WORKSPACES}/{name}.yaml"))
    }

    /// The Flab repository, and the file of this workspace from there.
    fn workspace_place(&self, name: &str) -> Result<(std::path::PathBuf, String)> {
        let flab = self.flab_repository()?.ok_or_else(|| {
            let message = "Flab doesn't know where your Flab repository is on this machine";
            Error::Invalid(message.to_owned())
        })?;
        let path = format!("{WORKSPACES}/{name}.yaml");
        if self.is_safe() || check_workspace_name(name, Path::new(&path)).is_some() {
            return Err(Error::NotFound("there is no such workspace".to_owned()));
        }
        for place in [flab.join(WORKSPACES), flab.join(&path)] {
            if place.is_symlink() {
                let message =
                    format!("{path} goes through a link, and Flab doesn't write through those");
                return Err(Error::Conflict(message));
            }
        }
        Ok((flab, path))
    }

    fn try_save_workspace(&self, name: &str, wanted: &WorkspaceEdit) -> Result<(Step, Said)> {
        let _one = lock(&self.shared.editing);
        let (flab, path) = self.workspace_place(name)?;
        let file = format!("{name}.yaml");
        let repository = Repository::open_at_top(&flab)?;
        repository.check()?;
        let held = match wanted.agree {
            Some(_) => Some(repository.hold()?),
            None => None,
        };
        let now = repository.now(WORKSPACES)?;
        let text = |bytes: &[u8]| {
            String::from_utf8(bytes.to_vec())
                .map_err(|_| Error::Conflict(format!("{path} isn't text")))
        };
        let before = now
            .files
            .get(&file)
            .map(|one| text(&one.bytes))
            .transpose()?;
        // Also if Git ignores it.
        if before.is_none() && flab.join(&path).exists() {
            return Err(Error::Conflict(format!(
                "{path} is there, but not in Git, so there would be no way back. Add it to Git, or \
                 move it away"
            )));
        }
        let committed = repository.committed(WORKSPACES, &file)?;
        let committed = committed.map(|bytes| text(&bytes)).transpose()?;
        if now.uncommitted.contains(&file) {
            return Err(Error::Conflict(format!(
                "{path} has changes that nobody committed, and this would mix them with yours. \
                 Commit them first, with `git add {path}` and `git commit {path}`, or drop them with \
                 `git restore {path}`. Then try again"
            )));
        }

        let kept = self.kept(name);
        let mut said = Said::default();
        let (content, message, arranged) = match &wanted.edit {
            FileEdit::Save => {
                if kept.turn != wanted.seen {
                    return Err(Error::Conflict(
                        "another tab arranged this workspace first. Look at it again".to_owned(),
                    ));
                }
                let arranged = kept.yours.clone();
                let arranged =
                    arranged.and_then(|value| serde_json::from_value::<Arrangement>(value).ok());
                if arranged.is_none() && kept.settings.is_empty() {
                    return Err(Error::Conflict(
                        "there is nothing arranged or set here to save".to_owned(),
                    ));
                }
                if kept.made.is_some() && before.is_some() {
                    return Err(Error::Conflict(format!(
                        "{path} came meanwhile. Look at your workspaces again"
                    )));
                }
                let empty = arranged.as_ref().is_some_and(|one| one.columns.is_empty());
                if kept.made.is_some() && empty {
                    return Err(Error::Conflict(
                        "there is no panel in it yet, so there is nothing to save".to_owned(),
                    ));
                }
                let content = self.text_with(
                    &flab,
                    (name, &kept.made, &kept.own),
                    before.as_deref(),
                    arranged.as_ref(),
                    (&kept.settings, &wanted.ticks),
                    &mut said,
                )?;
                if let Some(content) = &content {
                    said.warnings = self.about_you(content);
                    said.warnings
                        .extend(uncommitted_tools(&flab, name, content));
                }
                let what = match (&before, &arranged) {
                    (None, _) => "Add",
                    (_, Some(_)) => "Arrange",
                    _ => "Set",
                };
                let message = match what {
                    "Set" => format!("Set values in the workspace {name}"),
                    _ => format!("{what} the workspace {name}"),
                };
                (content, message, arranged)
            }
            FileEdit::GoBack { commit } => {
                let mut then = repository.then(WORKSPACES, commit)?;
                let content = then.remove(&file).map(|one| text(&one.bytes)).transpose()?;
                let message = format!("Bring the workspace {name} back to how it was");
                (content, message, None)
            }
            FileEdit::Remove => (None, format!("Remove the workspace {name}"), None),
        };
        let is_save = matches!(wanted.edit, FileEdit::Save);
        let settled = Settled {
            before: before.as_deref(),
            arranged: arranged.as_ref(),
            out: said.out.is_empty(),
            ticks: &wanted.ticks,
        };
        if content == before {
            // Also whoever agreed to this and never got the reply.
            if is_save && (arranged.is_some() || !wanted.ticks.is_empty()) {
                self.settle(name, before.as_deref(), &settled)?;
            }
            return Ok((Step::Done(Edited::Same {}), said));
        }
        let edits = Edits::from([(
            file.clone(),
            content.as_ref().map(|content| File {
                bytes: content.clone().into_bytes(),
                runs: now.files.get(&file).is_some_and(|one| one.runs),
            }),
        )]);
        repository.check_edits(WORKSPACES, &now, &edits)?;
        let seen = json!([
            flab,
            path,
            content,
            committed,
            wanted.seen,
            said.out,
            wanted.ticks
        ]);
        let agree = hash_of(&seen.to_string());
        if let Some(held) = held.filter(|_| wanted.agree.as_deref() == Some(&agree)) {
            let commit =
                repository.change(&held, WORKSPACES, &now, &edits, [&message, &message])?;
            drop(held);
            if is_save {
                self.settle(name, content.as_deref(), &settled)?;
            } else {
                self.tell_about_workspaces()?;
            }
            return Ok((Step::Done(Edited::Done { commit }), said));
        }
        let lost = match (&before, &content) {
            (Some(before), Some(content)) => lost_comments(before, content),
            _ => Vec::new(),
        };
        let what = match (&committed, &content) {
            (_, None) => "removed",
            (Some(_), _) => "changed",
            (None, _) => "new",
        };
        let plan = Plan {
            runs: Vec::new(),
            agree,
            folder: flab,
            files: vec![Touched {
                path: path.clone(),
                what,
            }],
            diff: String::new(),
            first: Vec::new(),
            commits: vec![message],
            lost,
            stays: Vec::new(),
            notes: repository.left_out(),
        };
        let sides = |text: Option<String>| Sides::from_iter(text.map(|text| (path.clone(), text)));
        Ok((Step::Plan(plan, sides(committed), sides(content)), said))
    }

    /// The text of the file with this arrangement in it, and with the values that have a tick.
    /// Nothing if there is nothing to write.
    fn text_with(
        &self,
        flab: &Path,
        (name, made, own): (&str, &Option<Made>, &BTreeMap<String, Value>),
        before: Option<&str>,
        arranged: Option<&Arrangement>,
        (settings, ticks): (&PanelSettings, &[Tick]),
        said: &mut Said,
    ) -> Result<Option<String>> {
        let shown = Path::new(WORKSPACES).join(format!("{name}.yaml"));
        let unreadable = || {
            Error::Conflict(format!(
                "{} has a mistake, so Flab can't change it. `flab check` says where",
                shown.display()
            ))
        };
        let template;
        let base = match before {
            Some(before) => {
                if read_workspace(before, &shown).0.is_none() {
                    return Err(unreadable());
                }
                before
            }
            None => {
                template = match (made, flabs_own(name)) {
                    (Some(made), _) => made.text().ok_or_else(unreadable)?,
                    // The comments at its top are about Flab's own.
                    (None, Some(flabs)) => flabs
                        .lines()
                        .filter(|line| !line.starts_with('#'))
                        .map(|line| format!("{line}\n"))
                        .collect(),
                    (None, None) => {
                        return Err(Error::Conflict(format!(
                            "{} isn't there any more. Bring it back from its history first",
                            shown.display()
                        )));
                    }
                };
                &template
            }
        };
        let mut draft = read_draft(base).map_err(|_| unreadable())?;
        if let Some(arranged) = arranged {
            let shareable = |id: &str, connection: Option<&str>| shareable(flab, id, connection);
            draft = merged(draft, arranged, (name, own), &shareable, &mut said.out);
        }
        said.values = self.your_values(&draft, settings);
        let mut set = false;
        for tick in ticks {
            let value = settings
                .get(&tick.panel)
                .and_then(|values| values.get(&tick.name))
                .ok_or_else(|| {
                    Error::Conflict("a value that you ticked isn't set any more".to_owned())
                })?;
            set |= put_value(&mut draft["layout"]["columns"], tick, value);
        }
        if arranged.is_none() && !set {
            return Ok(before.map(str::to_owned));
        }
        let written = write_yaml(before, &draft)
            .ok_or_else(|| Error::Invalid("YAML can't say what you arranged".to_owned()))?;
        if read_workspace(&written.text, &shown).0.is_none() {
            return Err(Error::Failed(
                "Flab couldn't read what it would write".to_owned(),
            ));
        }
        Ok(Some(written.text))
    }

    /// Your values for panels that the file will have, where it says something else.
    fn your_values(&self, draft: &Value, settings: &PanelSettings) -> Vec<YourValue> {
        let names = self.names_of_people();
        let home = env::var("HOME").ok();
        let mut all = Vec::new();
        for (panel, values) in settings {
            let Some(said) = find_panel(&draft["layout"]["columns"], panel) else {
                continue;
            };
            for (name, value) in values {
                let shared = &said["settings"][name];
                let shared = match shared.get("value") {
                    Some(value) => value,
                    None => shared,
                };
                if shared.as_str() == Some(value) {
                    continue;
                }
                let lower = value.to_lowercase();
                let is_name = || {
                    let words = lower.split(|c: char| !c.is_alphanumeric() && c != '-');
                    words.into_iter().any(|word| names.contains(word))
                };
                let warning = warning_about_value(value, home.as_deref())
                    .or_else(|| is_name().then_some("has the name of a person in it"));
                all.push(YourValue {
                    panel: panel.clone(),
                    name: name.clone(),
                    value: value.clone(),
                    warning: warning.map(|why| format!("This {why}.")),
                });
            }
        }
        all
    }

    /// Names that are about you, in small letters.
    fn names_of_people(&self) -> BTreeSet<String> {
        let flab = self.flab_repository().ok().flatten();
        let author = flab
            .and_then(|flab| Repository::open_at_top(&flab).ok())
            .and_then(|repository| repository.author());
        let mut names = BTreeSet::new();
        if let Some((name, email)) = author {
            names.extend(name.split_whitespace().map(str::to_owned));
            names.extend(email.split('@').next().map(str::to_owned));
        }
        names.extend(env::var("USER").ok());
        names.extend(self.values_about_you());
        names
            .into_iter()
            .map(|name| name.to_lowercase())
            .filter(|name| name.len() > 2)
            .collect()
    }

    /// What your own connections say that a connector marks as about you, such as an account.
    fn values_about_you(&self) -> Vec<String> {
        let flab = self.flab_repository().ok().flatten();
        let known = connectors(flab.as_deref());
        let data = self.shared.core.data();
        let all = connections(flab.as_deref(), Some(data), &known);
        let mut values = Vec::new();
        for side in all.values().filter_map(|one| one.yours.as_ref()) {
            let connector = known.get(&side.uses);
            let connector = connector.and_then(|found| found.connector.as_ref().ok());
            for (name, value) in &side.settings {
                let settings = connector.into_iter().flat_map(|one| &one.settings);
                let about = settings
                    .into_iter()
                    .any(|(known, one)| known == name && one.is_yours(name));
                if about && value.len() > 2 {
                    values.push(value.clone());
                }
            }
        }
        values
    }

    /// What is in the text although it may be about this person.
    fn about_you(&self, text: &str) -> Vec<String> {
        let mut warnings = Vec::new();
        let home = env::var("HOME").ok().filter(|home| home.len() > 1);
        if home.is_some_and(|home| text.contains(&home)) {
            warnings.push("The path of your home folder is in this file.".to_owned());
        }
        for value in self.values_about_you() {
            if text.contains(&value) {
                warnings.push(format!(
                    "“{value}”, which your connections say about you, is in this file."
                ));
            }
        }
        for (number, line) in text.lines().enumerate() {
            if let Some(why) = flab_factory::secret_in_line(line) {
                warnings.push(format!("Line {} of this file {why}.", number + 1));
            }
        }
        warnings.dedup();
        warnings
    }

    /// After the file says it, nothing is arranged only here, and a ticked value isn't yours any
    /// more. What was arranged can be brought back. For one of Flab's own, the file counts here at
    /// once.
    fn settle(&self, name: &str, content: Option<&str>, settled: &Settled) -> Result<()> {
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            // What you opened is open in the file too, unless something stayed out.
            if let Some(content) = content.filter(|_| settled.out) {
                let was = match settled.arranged {
                    Some(arranged) => Some(yours_as_seen(name, settled.before, arranged)),
                    None => settled.before.and_then(|text| read_file_of(name, text)),
                };
                if let (Some(was), Some(file)) = (was, read_file_of(name, content)) {
                    keep_open(&mut kept.opened, &was, &file);
                }
            }
            for tick in settled.ticks {
                if let Some(values) = kept.settings.get_mut(&tick.panel) {
                    values.remove(&tick.name);
                }
            }
            kept.settings.retain(|_, values| !values.is_empty());
            if settled.arranged.is_some() && kept.yours.is_some() {
                kept.turn += 1;
                kept.before = kept.yours.take();
            }
            // It has its file now.
            kept.made = None;
            if settled.arranged.is_some() || !settled.ticks.is_empty() {
                kept.used = OWN_WORKSPACES.contains(&name);
            }
            self.keep_workspace(name, &kept)?;
        }
        self.tell_about_workspaces()
    }
}

/// What a save did to what is yours.
struct Settled<'a> {
    /// The file before.
    before: Option<&'a str>,
    arranged: Option<&'a Arrangement>,
    /// Whether all of what was arranged is in the file.
    out: bool,
    ticks: &'a [Tick],
}

fn read_file_of(name: &str, text: &str) -> Option<Workspace> {
    let shown = Path::new(WORKSPACES).join(format!("{name}.yaml"));
    read_workspace(text, &shown).0
}

/// The tools that this file shows and that others don't have as they are here.
fn uncommitted_tools(flab: &Path, name: &str, content: &str) -> Vec<String> {
    let changed = Repository::open(flab).and_then(|tools| tools.changed());
    let shown = json!(read_file_of(name, content)).to_string();
    let used = changed.unwrap_or_default().into_iter();
    used.filter(|tool| shown.contains(&format!("\"tool\":\"local/{tool}\"")))
        .map(|tool| format!("The tool “{tool}” has changes that nobody committed, so others don’t get them with this file. To give them the tool as it is here, commit `tools/{tool}` too."))
        .collect()
}

/// What was arranged, with what the file set then.
fn yours_as_seen(name: &str, before: Option<&str>, arranged: &Arrangement) -> Workspace {
    let file = before.and_then(|text| read_file_of(name, text));
    let shared = SharedSettings::of_workspace(file.as_ref());
    let mut yours = Workspace {
        columns: arranged.columns.clone(),
        ..Workspace::default()
    };
    // What a panel without code is doesn't count.
    each_panel(&mut yours.columns, &mut |panel| {
        panel.own = None;
        panel.settings = shared.of(panel);
    });
    yours
}

/// The panel with this id in the columns of a draft.
pub(super) fn find_panel<'a>(places: &'a Value, id: &str) -> Option<&'a Value> {
    places.as_array()?.iter().find_map(|one| {
        if one["id"] == id {
            return Some(one);
        }
        ["panels", "tabs", "columns"]
            .iter()
            .find_map(|field| find_panel(&one[*field], id))
    })
}

/// Writes the value of a setting into the panel: as its `value` where the panel declares it, and
/// else as its value.
fn put_value(places: &mut Value, tick: &Tick, value: &str) -> bool {
    let Some(places) = places.as_array_mut() else {
        return false;
    };
    places.iter_mut().any(|one| {
        if one["id"] != tick.panel.as_str() {
            return ["panels", "tabs", "columns"].iter().any(|field| {
                one.get_mut(*field)
                    .is_some_and(|in_it| put_value(in_it, tick, value))
            });
        }
        let is_own = one.get("query").is_some() || one.get("show").is_some();
        let Some(fields) = one.as_object_mut() else {
            return false;
        };
        if is_own {
            let declared = fields
                .get_mut("settings")
                .and_then(|it| it.get_mut(&tick.name));
            let Some(declared) = declared.and_then(Value::as_object_mut) else {
                return false;
            };
            declared.insert("value".to_owned(), json!(value));
        } else {
            let settings = fields.entry("settings").or_insert_with(|| json!({}));
            let Some(settings) = settings.as_object_mut() else {
                return false;
            };
            settings.insert(tick.name.clone(), json!(value));
        }
        true
    })
}

/// Carries the yes for tools with commands from what the person saw to what the file says now.
fn keep_open(opened: &mut Vec<String>, was_seen: &Workspace, file: &Workspace) {
    let (was, is) = (wiring_of(was_seen), wiring_of(file));
    let given = |panel: &WorkspacePanel| {
        let inputs: BTreeMap<_, _> = panel.inputs.iter().cloned().map(said_as).collect();
        (panel.tool.clone(), inputs)
    };
    for panel in file.panels() {
        let had = was_seen
            .panels()
            .into_iter()
            .find(|one| one.id == panel.id && given(one) == given(panel));
        if let Some(had) = had
            && opened.contains(&key_of(had, &was))
        {
            remember(opened, key_of(panel, &is));
        }
    }
}

fn said_as((name, source): (String, Source)) -> (String, String) {
    (name, json!(source).to_string())
}

/// Whether others have the thing that an input is pinned to: it is in the repository, or the
/// address of one, or a thing of a connection that the repository has.
fn shareable(flab: &Path, id: &str, connection: Option<&str>) -> bool {
    let is_path = |id: &str| {
        id.starts_with(['/', '~', '.'])
            || id.contains('\\')
            || id.split('/').any(|part| part == "..")
    };
    if is_path(id) {
        return false;
    }
    let has = |path: String| flab.join(path).exists();
    if let Some(connection) = connection.filter(|one| *one != "local") {
        return !is_path(connection) && has(format!("connections/{connection}.yaml"));
    }
    let note = id
        .split_once('/')
        .is_some_and(|(product, note)| has(format!("products/{product}/notes/{note}.md")));
    note || has(format!("products/{id}/product.yaml"))
        || has(format!("factories/{id}"))
        || repository_address(id).is_some_and(|address| address == id)
}

/// The draft of a file with the layout that was arranged. What a panel, a group or a column has in
/// the file and the arrangement doesn't say stays.
pub(super) fn merged(
    mut draft: Value,
    arranged: &Arrangement,
    (name, own): (&str, &BTreeMap<String, Value>),
    shareable: &dyn Fn(&str, Option<&str>) -> bool,
    out: &mut Vec<String>,
) -> Value {
    let mut was = Was::default();
    was.columns(draft["layout"]["columns"].as_array());
    let mut writer = Writer {
        was,
        prefix: format!("local/{name}."),
        own,
        shareable,
        out,
        written: Vec::new(),
    };
    let columns = writer.columns(&arranged.columns);
    let written = writer.written;

    // The order on a phone, only if it isn't the one of the file anyway.
    let in_order = |first: Vec<&str>| {
        let mut order = first;
        order.retain(|id| written.iter().any(|one| one == id));
        for id in &written {
            if !order.contains(&id.as_str()) {
                order.push(id);
            }
        }
        order.into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    let old: Option<Vec<String>> = draft["phone"].as_array().map(|old| {
        let ids = old.iter().filter_map(Value::as_str);
        ids.map(str::to_owned).collect()
    });
    let new = in_order(arranged.phone.iter().map(String::as_str).collect());
    if let Some(fields) = draft.as_object_mut() {
        match old {
            Some(old) if in_order(old.iter().map(String::as_str).collect()) == new => {
                let still: Vec<_> = old.into_iter().filter(|id| written.contains(id)).collect();
                fields.insert("phone".to_owned(), json!(still));
            }
            None if in_order(Vec::new()) == new => {}
            _ => {
                fields.insert("phone".to_owned(), json!(new));
            }
        }
    }
    draft["layout"]["columns"] = json!(columns);
    draft
}

/// What the file says now, to keep what an arrangement doesn't say.
#[derive(Default)]
struct Was {
    /// By id, or `#n` for one without, as the file is read.
    panels: BTreeMap<String, Map<String, Value>>,
    /// Tabs, columns within columns, and columns, by the panels in them.
    groups: BTreeMap<String, Map<String, Value>>,
    count: usize,
}

impl Was {
    fn columns(&mut self, columns: Option<&Vec<Value>>) -> BTreeSet<String> {
        let mut all = BTreeSet::new();
        for column in columns.into_iter().flatten() {
            let mut ids = BTreeSet::new();
            for place in column["panels"].as_array().into_iter().flatten() {
                if let Some(tabs) = place["tabs"].as_array() {
                    let inner: BTreeSet<_> = tabs.iter().map(|one| self.panel(one)).collect();
                    self.group("tabs", &inner, place);
                    ids.extend(inner);
                } else if let Some(columns) = place["columns"].as_array() {
                    let inner = self.columns(Some(columns));
                    self.group("columns", &inner, place);
                    ids.extend(inner);
                } else {
                    ids.insert(self.panel(place));
                }
            }
            self.group("column", &ids, column);
            all.extend(ids);
        }
        all
    }

    fn panel(&mut self, panel: &Value) -> String {
        self.count += 1;
        let id = panel["id"].as_str().map(str::to_owned);
        let id = id
            .filter(|id| !self.panels.contains_key(id))
            .unwrap_or_else(|| format!("#{}", self.count));
        let fields = panel.as_object().cloned().unwrap_or_default();
        self.panels.insert(id.clone(), fields);
        id
    }

    fn group(&mut self, what: &str, ids: &BTreeSet<String>, value: &Value) {
        let fields = value.as_object().cloned().unwrap_or_default();
        self.groups.insert(group_key(what, ids), fields);
    }
}

fn group_key(what: &str, ids: &BTreeSet<String>) -> String {
    format!(
        "{what} {}",
        ids.iter().cloned().collect::<Vec<_>>().join(" ")
    )
}

struct Writer<'a> {
    was: Was,
    /// Of the name of a panel without code.
    prefix: String,
    /// The panels without code that the person made, which the file doesn't have yet.
    own: &'a BTreeMap<String, Value>,
    shareable: &'a dyn Fn(&str, Option<&str>) -> bool,
    out: &'a mut Vec<String>,
    /// The ids in the file, in the order of reading.
    written: Vec<String>,
}

impl Writer<'_> {
    fn columns(&mut self, columns: &[WorkspaceColumn]) -> Vec<Value> {
        let mut all = Vec::new();
        for column in columns {
            let first = self.written.len();
            let mut places = Vec::new();
            for place in &column.panels {
                places.extend(self.place(place));
            }
            if places.is_empty() {
                continue;
            }
            let ids = self.written[first..].iter().cloned().collect();
            let mut fields = self.old_group("column", &ids);
            set_share(&mut fields, "width", column.width);
            fields.insert("panels".to_owned(), json!(places));
            all.push(Value::Object(fields));
        }
        all
    }

    fn old_group(&self, what: &str, ids: &BTreeSet<String>) -> Map<String, Value> {
        let old = self.was.groups.get(&group_key(what, ids));
        old.cloned().unwrap_or_default()
    }

    fn place(&mut self, place: &Place) -> Option<Value> {
        let first = self.written.len();
        let (what, entries, height) = match place {
            Place::Panel(panel) => return self.panel(panel),
            Place::Tabs { tabs, height } => {
                let tabs: Vec<_> = tabs.iter().filter_map(|one| self.panel(one)).collect();
                ("tabs", tabs, *height)
            }
            Place::Columns { columns, height } => ("columns", self.columns(columns), *height),
        };
        if entries.is_empty() {
            return None;
        }
        let ids = self.written[first..].iter().cloned().collect();
        let mut fields = self.old_group(what, &ids);
        fields.insert(what.to_owned(), json!(entries));
        set_height(&mut fields, height);
        Some(Value::Object(fields))
    }

    fn panel(&mut self, panel: &WorkspacePanel) -> Option<Value> {
        let old = self.was.panels.get(&panel.id).cloned();
        let shown = panel.title.as_deref().unwrap_or(&panel.id);
        let is_own = panel
            .tool
            .as_deref()
            .is_some_and(|tool| tool.starts_with(&self.prefix));
        let has_query =
            |old: &Map<String, Value>| old.contains_key("query") || old.contains_key("show");
        let mut fields = match (&panel.tool, old) {
            // One that the file doesn't say well enough stays as it is written.
            (None, Some(old)) => old,
            (None, None) => {
                self.out
                    .push(format!("The panel “{shown}”, which can’t be shown."));
                return None;
            }
            (Some(tool), old) if is_own => {
                let made = tool
                    .strip_prefix(&self.prefix)
                    .and_then(|id| self.own.get(id));
                let made = made.and_then(Value::as_object).cloned();
                let Some(old) = old.filter(&has_query).or(made) else {
                    self.out.push(format!(
                        "The panel “{shown}”, as the file doesn’t say any more what it is."
                    ));
                    return None;
                };
                old
            }
            (Some(tool), old) => {
                let mut fields = old.filter(|old| !has_query(old)).unwrap_or_default();
                // Settings are those of its tool.
                if fields.get("tool").is_some_and(|was| was != tool.as_str()) {
                    fields.remove("settings");
                }
                if fields.is_empty() {
                    fields.insert("id".to_owned(), json!(panel.id));
                }
                fields.insert("tool".to_owned(), json!(tool));
                fields
            }
        };
        if panel.tool.is_some() {
            if !panel.id.starts_with('#') {
                fields.insert("id".to_owned(), json!(panel.id));
            }
            if let Some(title) = &panel.title {
                fields.insert("title".to_owned(), json!(title));
            } else if !is_own {
                // One without code is called as its own part says, and that stays.
                fields.remove("title");
            }
            self.inputs(&mut fields, panel, is_own, shown);
            if panel.hidden_when_empty {
                fields.insert("when_empty".to_owned(), json!("hidden"));
            }
        }
        set_height(&mut fields, panel.height);
        self.written.push(panel.id.clone());
        Some(Value::Object(fields))
    }

    fn inputs(
        &mut self,
        fields: &mut Map<String, Value>,
        panel: &WorkspacePanel,
        is_own: bool,
        shown: &str,
    ) {
        let mut inputs = fields
            .get("inputs")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (name, source) in &panel.inputs {
            // A panel without code has the inputs that it says, and no more.
            if is_own && !inputs.contains_key(name) {
                continue;
            }
            let said = match source {
                Source::Follow { panel, name } if !name.is_empty() => {
                    json!({"follow": format!("{panel}.{name}")})
                }
                Source::Product => json!({"follow": "workspace.product"}),
                Source::Repository => json!({"follow": "workspace.repository"}),
                Source::None if is_own => json!({"follow": "none"}),
                Source::None => json!("none"),
                Source::Pin { id, connection } => {
                    let old = inputs.get(name);
                    let is_there = old.is_some_and(|old| old["pin"] == id.as_str());
                    if !is_there && !(self.shareable)(id, connection.as_deref()) {
                        self.out.push(format!(
                            "In the panel “{shown}”, the input “{name}” is pinned to {id}, which \
                             only this computer has."
                        ));
                        // What the file says for it stays. A new one does what its tool does.
                        continue;
                    }
                    let mut said = json!({"pin": id});
                    if let Some(connection) = connection {
                        said["connection"] = json!(connection);
                    }
                    said
                }
                Source::Follow { .. } | Source::Broken { .. } => continue,
            };
            let said = match inputs.get(name).and_then(|old| old.get("kind")) {
                Some(kind) => {
                    let mut with = Map::from_iter([("kind".to_owned(), kind.clone())]);
                    with.extend(said.as_object().cloned().unwrap_or_default());
                    Value::Object(with)
                }
                None => said,
            };
            inputs.insert(name.clone(), said);
        }
        if !inputs.is_empty() {
            fields.insert("inputs".to_owned(), Value::Object(inputs));
        }
    }
}

/// A height of 1 goes without saying, unless the file says it.
fn set_height(fields: &mut Map<String, Value>, height: u32) {
    if height != 1 || fields.contains_key("height") {
        fields.insert("height".to_owned(), json!(height.max(1).to_string()));
    }
}

fn set_share(fields: &mut Map<String, Value>, name: &str, share: Option<u32>) {
    match share {
        Some(share) => {
            fields.insert(name.to_owned(), json!(share.to_string()));
        }
        None => {
            fields.remove(name);
        }
    }
}

#[cfg(test)]
mod tests;
