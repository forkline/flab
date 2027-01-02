//! Workspaces that a person makes in the page, their order, and what is removed. See
//! `docs/decisions/0099-a-workspace-is-a-file.md#new-ones`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use flab_factory::{
    ICONS, OWN_WORKSPACES, Tool, WORKSPACES, WorkspaceFile, check_workspace_name, read_draft,
    read_workspace, write_yaml,
};
use flab_runner::asker::Asker;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::save::find_panel;
use super::{
    Arrangement, Kept, LARGEST_ARRANGED, ListedWorkspace, MOST_ARRANGED_PANELS, Workspaces,
    each_panel, key_of, remember, wiring_of,
};
use crate::tools::edit::may_edit;
use crate::tools::{Tools, lock};
use crate::{Error, Result};

/// Where the order is, in the data folder. It is beside the folder of the workspaces, whose
/// names are those of workspaces.
const ORDER: &str = "workspace-order.json";
const LONGEST_TITLE: usize = 60;
/// Names that are pages of Flab.
const PAGES: [&str; 3] = ["tools", "repository", "ready"];
/// Of the names that are tried for a title.
const MOST_NAMES: usize = 200;
/// The revision of a workspace that has no file, which what is arranged began from.
const NEW: &str = "new";

/// A workspace that has no file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Made {
    pub(super) title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) icon: Option<String>,
    #[serde(default)]
    pub(super) flows: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) joined: bool,
    #[serde(default)]
    pub(super) removed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) note: Option<String>,
    /// Its name before a file with that name came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    moved_from: Option<String>,
}

impl Made {
    pub(super) fn new(
        title: String,
        icon: Option<String>,
        flows: bool,
        note: Option<String>,
    ) -> Self {
        Self {
            title,
            icon,
            flows,
            joined: false,
            removed: false,
            note,
            moved_from: None,
        }
    }

    /// The text that a file of it begins with.
    pub(super) fn text(&self) -> Option<String> {
        let mut draft = json!({"title": self.title});
        if let Some(icon) = &self.icon {
            draft["icon"] = json!(icon);
        }
        if let Some(note) = &self.note {
            draft["note"] = json!(note);
        }
        if self.flows {
            draft["flows"] = json!("true");
        }
        if self.joined {
            draft["joined"] = json!("true");
        }
        draft["layout"] = json!({"columns": []});
        Some(write_yaml(None, &draft)?.text)
    }
}

/// What a person wants to make.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewWorkspace {
    pub title: String,
    #[serde(default)]
    pub icon: Option<String>,
    /// The name of its file and its address. Made from the title without it.
    #[serde(default)]
    pub name: Option<String>,
    /// The workspace that this is a copy of.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub flows: bool,
    #[serde(default)]
    pub joined: bool,
    /// What the copy has, which is what the person sees there.
    #[serde(default)]
    pub to: Option<Arrangement>,
    /// The ids of panels in it whose tools the person had opened.
    #[serde(default)]
    pub opened: Vec<String>,
    /// One of the examples that Flab brings, to begin from. See [`EXAMPLES`].
    #[serde(default)]
    pub example: Option<String>,
}

/// An example of `examples/`, which is a workspace file and at most one connection that it asks.
struct Example {
    name: &'static str,
    workspace: &'static str,
    connection: Option<(&'static str, &'static str)>,
}

/// The examples that need no code of their own.
const EXAMPLES: [Example; 2] = [
    Example {
        name: "requests",
        workspace: include_str!("../../../../../examples/workspaces/requests.yaml"),
        connection: Some((
            "requests",
            include_str!("../../../../../examples/connections/requests.yaml"),
        )),
    },
    Example {
        name: "one-repository",
        workspace: include_str!("../../../../../examples/workspaces/one-repository.yaml"),
        connection: None,
    },
];

/// The order of the workspaces, which is the person's.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    /// Goes up with every change, which each one has to name.
    pub turn: u64,
    /// Those that aren't named come after.
    pub order: Vec<String>,
    pub hidden: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrderChange {
    /// The `turn` that the person saw.
    pub seen: u64,
    pub order: Vec<String>,
    pub hidden: Vec<String>,
}

/// One that the person made and removed.
#[derive(Debug, Serialize)]
pub struct RemovedWorkspace {
    pub name: String,
    pub title: String,
}

/// The names of the workspaces that Flab keeps something of.
pub(super) fn kept_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".json").map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// A panel without code as its file writes it, read as a file is.
fn read_entry(workspace: &str, id: &str, entry: &Value) -> Option<Box<Tool>> {
    let mut entry = entry.clone();
    // What it follows is in the arrangement, and no part of what it is. Alone here, the panel that
    // it follows would be missing.
    if let Some(inputs) = entry.get_mut("inputs").and_then(Value::as_object_mut) {
        for input in inputs.values_mut() {
            let follows_a_panel = input["follow"]
                .as_str()
                .is_some_and(|from| from != "none" && !from.starts_with("workspace."));
            if follows_a_panel {
                input["follow"] = json!("none");
            }
        }
    }
    let draft = json!({"title": "A panel", "layout": {"columns": [{"panels": [entry]}]}});
    let text = write_yaml(None, &draft)?.text;
    let file = Path::new(WORKSPACES).join(format!("{workspace}.yaml"));
    let (read, problems) = read_workspace(&text, &file);
    let read = read.filter(|_| problems.is_empty())?;
    let panel = read.panels().into_iter().find(|panel| panel.id == id)?;
    panel.own.clone()
}

/// The tools that the panels which the person made are, by their names.
pub(super) fn kept_panels(
    workspace: &str,
    own: &BTreeMap<String, Value>,
) -> BTreeMap<String, Box<Tool>> {
    own.iter()
        .filter_map(|(id, entry)| {
            let tool = read_entry(workspace, id, entry)?;
            Some((format!("local/{workspace}.{id}"), tool))
        })
        .collect()
}

/// Takes in panels that the person made, each only if a file could say it.
pub(super) fn keep_panels(
    workspace: &str,
    kept: &mut Kept,
    own: &BTreeMap<String, Value>,
) -> Result<()> {
    for (id, entry) in own {
        if read_entry(workspace, id, entry).is_none() {
            let message = "a workspace can't hold this panel";
            return Err(Error::Invalid(message.to_owned()));
        }
        kept.own.insert(id.clone(), entry.clone());
    }
    let size = json!(&kept.own).to_string().len();
    if kept.own.len() > MOST_ARRANGED_PANELS || size > LARGEST_ARRANGED {
        let message = "that is more than a workspace can keep";
        return Err(Error::Invalid(message.to_owned()));
    }
    Ok(())
}

/// A name for a file, from a title.
pub(super) fn slug(title: &str) -> String {
    let mut name = String::new();
    for one in title.to_lowercase().chars() {
        if one.is_ascii_alphanumeric() {
            name.push(one);
        } else if !name.ends_with('-') && !name.is_empty() {
            name.push('-');
        }
    }
    let name: String = name.chars().take(40).collect();
    let name = name.trim_end_matches('-');
    if name.is_empty() {
        "workspace".to_owned()
    } else {
        name.to_owned()
    }
}

/// Puts `local/<to>.` where a tool of a panel says `local/<from>.`.
pub(super) fn rename_tools(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(|one| rename_tools(one, from, to)),
        Value::Object(fields) => {
            if let Some(Value::String(tool)) = fields.get_mut("tool")
                && let Some(id) = tool.strip_prefix(&format!("local/{from}."))
            {
                *tool = format!("local/{to}.{id}");
            }
            fields
                .values_mut()
                .for_each(|one| rename_tools(one, from, to));
        }
        _ => {}
    }
}

impl Tools {
    fn is_taken(&self, name: &str, files: &[WorkspaceFile]) -> bool {
        OWN_WORKSPACES.contains(&name)
            || PAGES.contains(&name)
            || files.iter().any(|file| file.name == name)
            || self.kept_file(name).exists()
    }

    pub(super) fn free_name(&self, wanted: &str, files: &[WorkspaceFile]) -> Result<String> {
        (1..MOST_NAMES)
            .map(|at| match at {
                1 => wanted.to_owned(),
                _ => format!("{wanted}-{at}"),
            })
            .find(|name| {
                !self.is_taken(name, files) && check_workspace_name(name, Path::new(name)).is_none()
            })
            .ok_or_else(|| Error::Conflict(format!("there is no free name like “{wanted}”")))
    }

    fn workspace_texts(&self) -> Result<Vec<WorkspaceFile>> {
        let flab = self.shared.core.flab_folder()?;
        Ok(flab
            .as_deref()
            .map(flab_factory::workspace_files)
            .unwrap_or_default()
            .0)
    }

    /// Makes a workspace of the person's, empty or as a copy, and says its name. Only the person
    /// does, on Flab's page. It has no file until "Save to the file".
    pub fn create_workspace(&self, wanted: NewWorkspace, by: &Asker) -> Result<String> {
        may_edit(by)?;
        let invalid = |message: &str| Err(Error::Invalid(message.to_owned()));
        if self.is_safe() {
            return invalid("Flab runs with --safe");
        }
        let title = wanted.title.trim().to_owned();
        if title.is_empty() {
            return invalid("Give it a name");
        }
        if title.chars().count() > LONGEST_TITLE || title.lines().count() > 1 {
            return invalid("A name is one line of at most 60 characters");
        }
        if wanted
            .icon
            .as_deref()
            .is_some_and(|icon| !ICONS.contains(&icon))
        {
            return invalid("that isn't an icon");
        }
        let example = match &wanted.example {
            Some(name) => Some(
                EXAMPLES
                    .iter()
                    .find(|example| example.name == name)
                    .ok_or_else(|| Error::Invalid("that isn't an example".to_owned()))?,
            ),
            None => None,
        };
        let mut wanted = wanted;
        let mut files = self.workspace_texts()?;
        let mut note = None;
        let mut flows = wanted.flows;
        let mut joined = wanted.joined;
        // An example is copied as a workspace of the same file would be, but it has no file here.
        if let Some(example) = example {
            if wanted.from.is_some() || wanted.to.is_some() {
                return invalid("an example isn't also a copy");
            }
            let file = Path::new(WORKSPACES).join(format!("{}.yaml", example.name));
            let (read, _) = read_workspace(example.workspace, &file);
            let read = read.ok_or_else(|| Error::Failed("the example can't be read".to_owned()))?;
            note = read.note;
            flows = read.flows;
            joined = read.joined;
            wanted.to = Some(Arrangement {
                base: String::new(),
                columns: read.columns,
                phone: read.phone,
            });
            wanted.from = Some(example.name.to_owned());
            files.retain(|one| one.name != example.name);
            files.push(WorkspaceFile {
                name: example.name.to_owned(),
                file,
                text: Ok(example.workspace.to_owned()),
            });
        }
        // What the file of the source sets for its panels, to set it in the copy too.
        let (shared, source) = match &wanted.from {
            Some(_) if example.is_some() => (Default::default(), Some(Kept::default())),
            Some(from) => (
                self.shared_settings(from, self.kept(from).used),
                Some(self.kept(from)),
            ),
            None => Default::default(),
        };
        {
            let _one = lock(&self.shared.opening);
            let name = match &wanted.name {
                Some(name) => {
                    if let Some(problem) = check_workspace_name(name, Path::new(name)) {
                        return Err(Error::Invalid(problem.message));
                    }
                    if self.is_taken(name, &files) {
                        return Err(Error::Conflict(format!(
                            "the name “{name}” is taken. Choose another one"
                        )));
                    }
                    name.clone()
                }
                None => self.free_name(&slug(&title), &files)?,
            };
            let mut kept = Kept {
                turn: 1,
                made: Some(Made {
                    title,
                    icon: wanted.icon,
                    flows,
                    joined: joined && !flows,
                    note,
                    removed: false,
                    moved_from: None,
                }),
                ..Kept::default()
            };
            let mut to = wanted.to.unwrap_or_else(|| Arrangement {
                base: String::new(),
                columns: Vec::new(),
                phone: Vec::new(),
            });
            NEW.clone_into(&mut to.base);
            if let (Some(from), Some(source)) = (&wanted.from, &source) {
                self.copy_panels(from, &name, source, &files, &to, &mut kept)?;
            }
            let prefix = |panel: Option<&str>| {
                let from = wanted.from.as_deref()?;
                let id = panel?.strip_prefix(&format!("local/{from}."))?;
                Some(format!("local/{name}.{id}"))
            };
            let mine = source.as_ref().map(|source| source.settings.clone());
            let mut ids = Vec::new();
            each_panel(&mut to.columns, &mut |panel| {
                let mut values = shared.of(panel);
                if example.is_some() {
                    values.extend(panel.settings.clone());
                }
                if let Some(yours) = mine.as_ref().and_then(|all| all.get(&panel.id)) {
                    values.extend(yours.clone());
                }
                if !values.is_empty() {
                    kept.settings.insert(panel.id.clone(), values);
                }
                if let Some(tool) = prefix(panel.tool.as_deref()) {
                    panel.tool = Some(tool);
                }
                panel.own = None;
                panel.settings.clear();
                ids.push(panel.id.clone());
            });
            if ids.len() > MOST_ARRANGED_PANELS || json!(&to).to_string().len() > LARGEST_ARRANGED {
                return invalid("that is more than a workspace can keep");
            }
            let workspace = flab_factory::Workspace {
                columns: to.columns.clone(),
                ..Default::default()
            };
            let wiring = wiring_of(&workspace);
            for panel in workspace.panels() {
                if wanted.opened.contains(&panel.id) {
                    remember(&mut kept.opened, key_of(panel, &wiring));
                }
            }
            kept.yours = Some(json!(to));
            self.keep_workspace(&name, &kept)?;
            drop(_one);
            if let Some((connection, text)) = example.and_then(|one| one.connection) {
                self.add_example_connection(connection, text)?;
            }
            self.tell_about_workspaces()?;
            Ok(name)
        }
    }

    /// The panels without code of the source, which the copy gets as its own.
    fn copy_panels(
        &self,
        from: &str,
        name: &str,
        source: &Kept,
        files: &[WorkspaceFile],
        to: &Arrangement,
        kept: &mut Kept,
    ) -> Result<()> {
        let text = files.iter().find(|file| file.name == from);
        let text = text.and_then(|file| file.text.as_ref().ok().cloned());
        let draft = text
            .or_else(|| source.worked.clone())
            .and_then(|text| read_draft(&text).ok());
        let mut columns = to.columns.clone();
        let mut wanted = BTreeSet::new();
        each_panel(&mut columns, &mut |panel| {
            let tool = panel.tool.as_deref();
            if let Some(id) = tool.and_then(|tool| tool.strip_prefix(&format!("local/{from}."))) {
                wanted.insert(id.to_owned());
            }
        });
        let mut own = BTreeMap::new();
        for id in wanted {
            let in_file = draft
                .as_ref()
                .and_then(|draft| find_panel(&draft["layout"]["columns"], &id));
            if let Some(entry) = in_file.or_else(|| source.own.get(&id)) {
                own.insert(id, entry.clone());
            }
        }
        keep_panels(name, kept, &own)
    }

    pub(super) fn order(&self) -> Order {
        let file = self.shared.core.data().join(ORDER);
        let read = fs::read(file).ok();
        read.and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default()
    }

    /// Changes the order of the workspaces and which are hidden. Only the person does.
    pub fn order_workspaces(&self, wanted: OrderChange, by: &Asker) -> Result<()> {
        may_edit(by)?;
        let list = self.read_workspaces()?;
        let there = OWN_WORKSPACES
            .iter()
            .map(|name| (*name).to_owned())
            .chain(list.workspaces.iter().map(|one| one.name.clone()));
        let there: BTreeSet<_> = there.collect();
        if there.iter().all(|name| wanted.hidden.contains(name)) {
            let message = "one workspace has to stay, to land on";
            return Err(Error::Conflict(message.to_owned()));
        }
        let many = wanted.order.len().max(wanted.hidden.len());
        if many > MOST_NAMES {
            return Err(Error::Invalid("that is too many".to_owned()));
        }
        {
            let _one = lock(&self.shared.opening);
            if self.order().turn != wanted.seen {
                return Err(Error::Conflict(
                    "another tab changed the order first".to_owned(),
                ));
            }
            let order = Order {
                turn: wanted.seen + 1,
                order: wanted.order,
                hidden: wanted.hidden,
            };
            let data = self.shared.core.data();
            let new = tempfile::NamedTempFile::new_in(data)
                .map_err(|error| Error::Failed(error.to_string()))?;
            serde_json::to_writer(&new, &order)
                .map_err(|error| Error::Failed(error.to_string()))?;
            new.persist(data.join(ORDER))
                .map_err(|error| Error::Failed(error.to_string()))?;
        }
        self.tell_about_workspaces()
    }

    pub(super) fn is_removed(&self, name: &str) -> bool {
        self.kept(name).made.is_some_and(|made| made.removed)
    }

    /// Removes a workspace that the person made and that has no file, or brings it back. Nothing
    /// of it is deleted.
    pub fn remove_workspace(&self, name: &str, back: bool, by: &Asker) -> Result<()> {
        may_edit(by)?;
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            let Some(made) = kept.made.as_mut() else {
                let message = "only a workspace that you made and that has no file";
                return Err(Error::Conflict(message.to_owned()));
            };
            made.removed = !back;
            self.keep_workspace(name, &kept)?;
        }
        self.tell_about_workspaces()
    }

    /// Those without a file, for the list.
    pub(super) fn list_made(&self, list: &mut Workspaces) {
        let folder = self.shared.core.data().join(WORKSPACES);
        let off = self.off();
        let _one = lock(&self.shared.opening);
        for name in kept_names(&folder) {
            let Some(made) = self.kept(&name).made else {
                continue;
            };
            if made.removed {
                list.removed.push(RemovedWorkspace {
                    name,
                    title: made.title,
                });
                continue;
            }
            if list.workspaces.iter().any(|one| one.name == name) {
                continue;
            }
            let off = off.has(crate::off::Extension::Workspace, &name);
            list.workspaces.push(ListedWorkspace {
                off,
                title: Some(made.title),
                note: made.note,
                icon: made.icon,
                made: true,
                moved_from: made.moved_from,
                flows: made.flows,
                joined: made.joined,
                phone: Vec::new(),
                columns: Vec::new(),
                problems: Vec::new(),
                revision: NEW.to_owned(),
                wiring: NEW.to_owned(),
                used: false,
                name,
            });
        }
    }

    /// A file that came with the name of a workspace that the person made, such as with a
    /// `git pull`, is another one. So the person's gets the next free name.
    pub(super) fn move_aside(&self, files: &[WorkspaceFile]) -> Result<()> {
        // While a file is saved, it is there a moment before the workspace knows that it is its own.
        let Ok(_saving) = self.shared.editing.try_lock() else {
            return Ok(());
        };
        for file in files {
            let _one = lock(&self.shared.opening);
            let old = &file.name;
            let mut kept = self.kept(old);
            if kept.made.is_none() {
                continue;
            }
            let name = self.free_name(old, files)?;
            for value in [&mut kept.yours, &mut kept.before].into_iter().flatten() {
                rename_tools(value, old, &name);
            }
            if let Some(made) = kept.made.as_mut() {
                made.moved_from = Some(old.clone());
            }
            // What the file of this name said isn't about this one.
            kept.worked = None;
            self.keep_workspace(&name, &kept)?;
            let path = self.kept_file(old);
            fs::remove_file(&path).map_err(crate::error::at(&path))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_becomes_the_name_of_a_file() {
        assert_eq!(slug("Requests"), "requests");
        assert_eq!(slug("  My team’s board! "), "my-team-s-board");
        assert_eq!(slug("Привет"), "workspace");
        assert_eq!(slug(&"a".repeat(60)).len(), 40);
    }

    #[test]
    fn a_panel_is_read_as_a_file_would_say_it() {
        let entry = json!({"id": "open", "query": {"from": "flab/run"}, "show": "list"});
        assert!(read_entry("requests", "open", &entry).is_some());
        assert!(read_entry("requests", "other", &entry).is_none());
        let command = json!({"id": "pods", "query": {"from": "pods"}, "show": "list"});
        assert!(read_entry("requests", "pods", &command).is_none());
        let own = BTreeMap::from([("open".to_owned(), entry)]);
        assert!(kept_panels("requests", &own).contains_key("local/requests.open"));
    }

    #[test]
    fn a_workspace_that_moves_takes_its_panels_along() {
        let mut yours = json!({"columns": [{"panels": [
            {"id": "a", "tool": "local/x.a"}, {"id": "b", "tool": "local/pods"},
        ]}]});
        rename_tools(&mut yours, "x", "x-2");
        assert_eq!(yours["columns"][0]["panels"][0]["tool"], "local/x-2.a");
        assert_eq!(yours["columns"][0]["panels"][1]["tool"], "local/pods");
    }

    #[test]
    fn a_new_workspace_is_a_file_that_can_be_read() {
        let made = Made {
            title: "Requests".to_owned(),
            icon: Some("list".to_owned()),
            flows: false,
            joined: true,
            removed: false,
            note: Some("What is new.".to_owned()),
            moved_from: None,
        };
        let text = made.text().unwrap();
        let (read, problems) = read_workspace(&text, Path::new("workspaces/requests.yaml"));
        assert!(problems.is_empty(), "{problems:?}\n{text}");
        let read = read.unwrap();
        assert_eq!(read.icon.as_deref(), Some("list"));
        assert!(read.joined && !read.flows);
    }

    #[test]
    fn every_example_can_be_read_without_mistakes() {
        for example in &EXAMPLES {
            let file = Path::new(WORKSPACES).join(format!("{}.yaml", example.name));
            let (read, problems) = read_workspace(example.workspace, &file);
            assert!(problems.is_empty(), "{}: {problems:?}", example.name);
            let read = read.expect("it can be read");
            // No panel of an example has a tool of the person's, which would be code of its own.
            for panel in read.panels() {
                let tool = panel.tool.as_deref().unwrap_or_default();
                let own = panel.own.is_some();
                assert!(tool.starts_with("flab/") || own, "{}: {tool}", example.name);
            }
        }
    }
}
