//! The workspaces of the Flab repository, which are files there. See
//! `docs/decisions/0099-a-workspace-is-a-file.md`.
//!
//! The data folder keeps, in `workspaces/<name>.json`, the last text that had a layout, so that a
//! mistake costs only what it is about, which tools with commands the person opened, and what they
//! arranged for themselves.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use flab_factory::{
    MOST_TOOL_SETTINGS, OWN_WORKSPACES, Place, Problem, WORKSPACES, Workspace, WorkspaceColumn,
    WorkspaceFile, WorkspacePanel, check_setting_value, check_tool_name, check_workspace_name,
    read_workspace, workspace_files,
};
use flab_runner::asker::Asker;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::edit::may_edit;
use super::{Found, SETTLED, SURE, Tools, hex, lock, manifest};
use crate::error::at;
use crate::model::Ref;
use crate::off::Extension;
use crate::{Error, Result, index};

mod draft;
mod made;
mod save;

pub(super) use draft::needs as draft_needs;
pub use draft::{
    DraftChange, DraftKept, KeepDraft, READ_WORKSPACE, SHOW_WORKSPACE, TakeBack, TalkWorkspace,
    WishNew, WorkspaceWish,
};
pub(crate) use draft::{
    FILES as DRAFT_FILES, forget as forget_draft, set_in, summary as draft_summary,
};
pub use made::{NewWorkspace, Order, OrderChange, RemovedWorkspace};
pub use save::{FileEdit, Tick, WorkspaceEdit, WorkspaceSaved, YourValue};

const KIND: &str = "flab/workspace";
const CHANGED: &str = "workspace.changed";
/// How many openings of one workspace are kept. Older ones are asked about again.
const MOST_OPENED: usize = 200;
/// How many kept files of workspaces that are gone stay. Those with an arrangement are never
/// among them.
const MOST_GONE: usize = 100;
/// Of what a person arranged.
const MOST_ARRANGED_PANELS: usize = 40;
const LARGEST_ARRANGED: usize = 100_000;
/// Of panels with settings of the person, in one workspace.
const MOST_SET_PANELS: usize = 60;

/// Every workspace of the Flab repository, as it is now.
#[derive(Debug, Serialize)]
pub struct Workspaces {
    pub workspaces: Vec<ListedWorkspace>,
    /// Files that are no workspace, and why.
    pub refused: Vec<Refused>,
    /// What isn't about one of them.
    pub problems: Vec<Problem>,
    /// What the person arranged for themselves, also for Flab's own.
    pub yours: Vec<Yours>,
    /// The settings of panels that the person set for themselves, by workspace and panel.
    pub settings: BTreeMap<String, PanelSettings>,
    /// The order of the workspaces and which are hidden, which are the person's.
    pub order: Order,
    /// Those that the person made and removed, to bring back.
    pub removed: Vec<RemovedWorkspace>,
}

/// By panel, then by setting.
pub type PanelSettings = BTreeMap<String, BTreeMap<String, String>>;

/// What the person set for one panel. A setting with `null` goes back to what is shared.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSettings {
    pub panel: String,
    pub values: BTreeMap<String, Option<String>>,
}

/// What the person arranged, which counts before the file.
#[derive(Debug, Serialize)]
pub struct Yours {
    pub name: String,
    /// Goes up with every change, which each one has to name.
    pub turn: u64,
    /// What the workspace was when the person began, as the page names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// Missing if the person went back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phone: Vec<String>,
    /// It is there, and can't be read. It stays as it is until the person arranges again.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unreadable: bool,
    /// There is one before this, to go back to.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub before: bool,
}

/// A whole arrangement: not the differences from a file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Arrangement {
    pub base: String,
    pub columns: Vec<WorkspaceColumn>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phone: Vec<String>,
}

/// One change of what is yours.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    /// The `turn` that the person saw.
    pub seen: u64,
    /// The arrangement to keep. Without one, and without `undo`, there is none any more.
    #[serde(default)]
    pub to: Option<Arrangement>,
    /// The ids of panels in it whose tools the person had opened.
    #[serde(default)]
    pub opened: Vec<String>,
    /// Back to the one before.
    #[serde(default)]
    pub undo: bool,
    /// Panels without code that the person made for this workspace, by id, each as a file
    /// writes it.
    #[serde(default)]
    pub own: BTreeMap<String, Value>,
}

#[derive(Debug, Serialize)]
pub struct ListedWorkspace {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// It was made in the page, and has no file yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub made: bool,
    /// Its name before a file with that name came.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_from: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flows: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phone: Vec<String>,
    /// From the last file that had a layout.
    pub columns: Vec<Value>,
    /// What is wrong with the file as it is now.
    pub problems: Vec<Problem>,
    /// Changes with what the file says, and only then.
    pub revision: String,
    /// Changes with what is connected to what: the panels in their order, their tools and inputs.
    pub wiring: String,
    /// The person turned it off here, so none of its panels is shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// It has the name of one of Flab's own, and the person said that it takes its place here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub used: bool,
}

#[derive(Debug, Serialize)]
pub struct Refused {
    pub name: String,
    pub problems: Vec<Problem>,
}

/// The file in the data folder.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    worked: Option<String>,
    opened: Vec<String>,
    /// For a file with the name of one of Flab's own.
    used: bool,
    /// The settings that the person set for themselves, which are no part of what they arranged.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    settings: PanelSettings,
    /// How often the arrangement changed. It never goes down, so that an old tab can't win.
    turn: u64,
    /// As it was written, so that what a newer Flab wrote isn't lost by reading it.
    yours: Option<Value>,
    before: Option<Value>,
    /// The workspace that the person made in the page, until it has a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    made: Option<made::Made>,
    /// The panels without code that the person made for it, as a file writes them. They stay
    /// once made, so that undo and "Bring it back" find them.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    own: BTreeMap<String, Value>,
}

/// What this process last said about the files.
#[derive(Default)]
pub(super) struct Watched {
    stamp: String,
    announced: String,
    since: Option<Instant>,
}

impl Tools {
    /// Looks at the files soon after, and tells what is different.
    pub fn workspaces(&self) -> Result<Workspaces> {
        self.want();
        self.read_workspaces()
    }

    fn read_workspaces(&self) -> Result<Workspaces> {
        // Taken before `opening`, never while it is held.
        let _one = lock(&self.shared.reading);
        // Those that come with Flab are in its page.
        let flab = self.shared.core.flab_folder()?.filter(|_| !self.is_safe());
        let (files, problems) = flab.as_deref().map(workspace_files).unwrap_or_default();
        self.move_aside(&files)?;
        self.forget_gone(&files)?;
        let mut list = Workspaces {
            workspaces: Vec::new(),
            refused: Vec::new(),
            problems,
            yours: Vec::new(),
            settings: BTreeMap::new(),
            order: self.order(),
            removed: Vec::new(),
        };
        let mut in_files = BTreeMap::new();
        for file in files {
            let WorkspaceFile { name, file, text } = file;
            if let Some(problem) = check_workspace_name(&name, &file) {
                list.refused.push(Refused {
                    name,
                    problems: vec![problem],
                });
                continue;
            }
            let (listed, workspace) = self.one_workspace(name, &file, text)?;
            in_files.insert(
                listed.name.clone(),
                (flab.clone().unwrap_or_default().join(&file), workspace),
            );
            list.workspaces.push(listed);
        }
        if !self.is_safe() {
            self.list_made(&mut list);
            list.yours = self.all_yours(&in_files);
            list.settings = self.all_settings();
        }
        Ok(list)
    }

    fn one_workspace(
        &self,
        name: String,
        file: &Path,
        text: std::result::Result<String, Problem>,
    ) -> Result<(ListedWorkspace, Workspace)> {
        let _one = lock(&self.shared.opening);
        let mut kept = self.kept(&name);
        let (mut workspace, problems) = match &text {
            Ok(text) => read_workspace(text, file),
            Err(problem) => (None, vec![problem.clone()]),
        };
        if workspace.is_some() {
            let worked = text.ok();
            if kept.worked != worked {
                kept.worked = worked;
                self.keep_workspace(&name, &kept)?;
            }
        } else {
            let worked = kept.worked.as_deref();
            workspace = worked.and_then(|text| read_workspace(text, file).0);
        }
        let workspace = workspace.unwrap_or_default();
        let as_read = workspace.clone();
        let opened: BTreeSet<_> = kept.opened.iter().collect();
        let wiring = wiring_of(&workspace);
        let flab = self.shared.core.flab_folder()?.unwrap_or_default();
        let columns = columns(&workspace, &wiring, &opened, |panel| {
            panel
                .own
                .as_ref()
                .map(|_| self.own_panel(&name, flab.join(file), panel))
        });
        let revision = hash(&json!(&workspace));
        let off = self.off().has(Extension::Workspace, &name);
        let listed = ListedWorkspace {
            icon: workspace.icon,
            made: false,
            moved_from: None,
            off,
            used: kept.used && OWN_WORKSPACES.contains(&name.as_str()),
            flows: workspace.flows,
            joined: workspace.joined,
            phone: workspace.phone,
            name,
            title: workspace.title,
            note: workspace.note,
            columns: if off { Vec::new() } else { columns },
            problems,
            revision,
            wiring,
        };
        Ok((listed, as_read))
    }

    fn all_yours(&self, in_files: &BTreeMap<String, (PathBuf, Workspace)>) -> Vec<Yours> {
        let folder = self.shared.core.data().join(WORKSPACES);
        let _one = lock(&self.shared.opening);
        let off = self.off();
        let mut names: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                name.strip_suffix(".json").map(str::to_owned)
            })
            .filter(|name| !off.has(Extension::Workspace, name) && !self.is_removed(name))
            .collect();
        names.sort();
        names
            .into_iter()
            .filter_map(|name| self.one_yours(name, in_files))
            .collect()
    }

    fn one_yours(
        &self,
        name: String,
        in_files: &BTreeMap<String, (PathBuf, Workspace)>,
    ) -> Option<Yours> {
        let mut yours = Yours {
            turn: 0,
            base: None,
            columns: None,
            phone: Vec::new(),
            unreadable: false,
            before: false,
            name,
        };
        let Some(kept) = self.read_kept(&yours.name) else {
            yours.unreadable = self.kept_file(&yours.name).exists();
            return yours.unreadable.then_some(yours);
        };
        if kept.turn == 0 {
            return None;
        }
        yours.turn = kept.turn;
        yours.before = kept.before.is_some();
        let Some(written) = kept.yours else {
            return Some(yours);
        };
        let Ok(mut arranged) = serde_json::from_value::<Arrangement>(written) else {
            yours.unreadable = true;
            return Some(yours);
        };
        // What the file sets for a panel is not part of what was arranged.
        let shared = self.shared_settings(&yours.name, kept.used);
        // What a panel without code is, the file says, as a folder does for a tool.
        let file = in_files.get(&yours.name);
        let mut own: BTreeMap<_, _> = made::kept_panels(&yours.name, &kept.own);
        let in_file = file.iter().flat_map(|(_, workspace)| workspace.panels());
        own.extend(in_file.filter_map(|panel| Some((panel.tool.clone()?, panel.own.clone()?))));
        let kept_at = self.panel_folder(&yours.name);
        each_panel(&mut arranged.columns, &mut |panel| {
            panel.own = panel.tool.as_ref().and_then(|tool| own.get(tool)).cloned();
            panel.settings = shared.of(panel);
        });
        let workspace = Workspace {
            columns: arranged.columns,
            ..Workspace::default()
        };
        let opened: BTreeSet<_> = kept.opened.iter().collect();
        let wiring = wiring_of(&workspace);
        yours.columns = Some(columns(&workspace, &wiring, &opened, |panel| {
            panel.own.as_ref()?;
            let path = file.map_or_else(|| kept_at.clone(), |(path, _)| path.clone());
            Some(self.own_panel(&yours.name, path, panel))
        }));
        yours.base = Some(arranged.base);
        yours.phone = arranged.phone;
        Some(yours)
    }

    /// Changes what is yours in a workspace. Only the person does, on Flab's page.
    pub fn arrange(&self, name: &str, change: Change, by: &Asker) -> Result<()> {
        may_edit(by)?;
        let list = self.read_workspaces()?;
        let is_there = OWN_WORKSPACES.contains(&name)
            || list.workspaces.iter().any(|one| one.name == name)
            || list.yours.iter().any(|one| one.name == name);
        if self.is_safe() || !is_there {
            return Err(Error::NotFound("there is no such workspace".to_owned()));
        }
        let mut change = change;
        let mut opened = Vec::new();
        let used = self.kept(name).used;
        let shared = self.shared_settings(name, used);
        let to = match change.to.take() {
            Some(mut to) => {
                let mut ids = Vec::new();
                each_panel(&mut to.columns, &mut |panel| {
                    panel.own = None;
                    panel.settings.clear();
                    ids.push(panel.id.clone());
                });
                let written = json!(&to);
                if ids.len() > MOST_ARRANGED_PANELS || written.to_string().len() > LARGEST_ARRANGED
                {
                    return Err(Error::Invalid(
                        "that is more than a workspace can keep".to_owned(),
                    ));
                }
                let mut workspace = Workspace {
                    columns: to.columns,
                    ..Workspace::default()
                };
                each_panel(&mut workspace.columns, &mut |panel| {
                    panel.settings = shared.of(panel);
                });
                let wiring = wiring_of(&workspace);
                let had = workspace.panels().into_iter();
                let had = had.filter(|panel| change.opened.contains(&panel.id));
                opened.extend(had.map(|panel| key_of(panel, &wiring)));
                Some(written)
            }
            None => None,
        };
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            // The page sends a change again if no answer reached it, and Flab may have it already.
            let is_there = kept.turn == change.seen + 1
                && !change.undo
                && change.own.is_empty()
                && kept.yours == to;
            if is_there {
                return Ok(());
            }
            if kept.turn != change.seen {
                return Err(Error::Conflict(
                    "another tab arranged this workspace first".to_owned(),
                ));
            }
            kept.turn += 1;
            made::keep_panels(name, &mut kept, &change.own)?;
            if change.undo {
                std::mem::swap(&mut kept.yours, &mut kept.before);
            } else {
                // Going back twice doesn't lose the one to go back to.
                let was = kept.yours.take();
                if was.is_some() {
                    kept.before = was;
                }
                kept.yours = to;
            }
            for key in opened {
                remember(&mut kept.opened, key);
            }
            self.keep_workspace(name, &kept)?;
        }
        self.tell_about_workspaces()
    }

    /// What the person set for a panel. Only they do, on Flab's page. A value that a tool can't have
    /// stays, and the page says so.
    pub fn set_settings(&self, name: &str, wanted: SetSettings, by: &Asker) -> Result<()> {
        may_edit(by)?;
        let list = self.read_workspaces()?;
        let is_there = OWN_WORKSPACES.contains(&name)
            || list.workspaces.iter().any(|one| one.name == name)
            || list.yours.iter().any(|one| one.name == name);
        if self.is_safe() || !is_there {
            return Err(Error::NotFound("there is no such workspace".to_owned()));
        }
        let named = |text: &str| check_tool_name(text, Path::new("")).is_none();
        if !named(&wanted.panel) || !wanted.values.keys().all(|key| named(key)) {
            let message = "that isn't the name of a panel or of a setting";
            return Err(Error::Invalid(message.to_owned()));
        }
        if let Some(why) = wanted
            .values
            .values()
            .flatten()
            .find_map(|v| check_setting_value(v))
        {
            return Err(Error::Invalid(format!("this value {why}")));
        }
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            let mut values = kept.settings.remove(&wanted.panel).unwrap_or_default();
            for (setting, value) in wanted.values {
                match value {
                    Some(value) => values.insert(setting, value),
                    None => values.remove(&setting),
                };
            }
            if values.len() > MOST_TOOL_SETTINGS
                || (kept.settings.len() >= MOST_SET_PANELS && !values.is_empty())
            {
                let message = "that is more than a workspace can keep";
                return Err(Error::Invalid(message.to_owned()));
            }
            if !values.is_empty() {
                kept.settings.insert(wanted.panel, values);
            }
            self.keep_workspace(name, &kept)?;
        }
        self.tell_about_workspaces()
    }

    /// What the person set, in every workspace.
    fn all_settings(&self) -> BTreeMap<String, PanelSettings> {
        let folder = self.shared.core.data().join(WORKSPACES);
        let _one = lock(&self.shared.opening);
        fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let name = name.strip_suffix(".json")?.to_owned();
                let settings = self.read_kept(&name)?.settings;
                (!settings.is_empty()).then_some((name, settings))
            })
            .collect()
    }

    /// What the file of a workspace gives its panels, from the last text that had a layout.
    fn shared_settings(&self, name: &str, used: bool) -> SharedSettings {
        let counts = !OWN_WORKSPACES.contains(&name) || used;
        let worked = self.kept(name).worked.filter(|_| counts);
        let file = PathBuf::from(WORKSPACES).join(format!("{name}.yaml"));
        let workspace = worked.and_then(|text| read_workspace(&text, &file).0);
        SharedSettings::of_workspace(workspace.as_ref())
    }

    /// The person pressed "Open it" for the panel with this key, which they saw.
    pub fn open_in_workspace(&self, name: &str, key: &str, by: &Asker) -> Result<()> {
        may_edit(by)?;
        let list = self.read_workspaces()?;
        let workspace = list.workspaces.iter().find(|one| one.name == name);
        let yours = list.yours.iter().find(|one| one.name == name);
        let is_there = workspace.is_some_and(|one| has_key(&one.columns, key))
            || yours.is_some_and(|one| one.columns.as_deref().is_some_and(|c| has_key(c, key)));
        if !is_there {
            return Err(Error::Conflict(
                "the workspace has changed, so look at it again".to_owned(),
            ));
        }
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            if remember(&mut kept.opened, key.to_owned()) {
                self.keep_workspace(name, &kept)?;
            }
        }
        self.tell_about_workspaces()
    }

    /// The person said that the file with the name of one of Flab's own takes its place here, or
    /// that it doesn't any more.
    pub fn use_workspace(&self, name: &str, used: bool, by: &Asker) -> Result<()> {
        may_edit(by)?;
        let list = self.read_workspaces()?;
        if !OWN_WORKSPACES.contains(&name) || !list.workspaces.iter().any(|one| one.name == name) {
            return Err(Error::Conflict(
                "there is no file of yours with the name of one of Flab's".to_owned(),
            ));
        }
        {
            let _one = lock(&self.shared.opening);
            let mut kept = self.kept(name);
            kept.used = used;
            self.keep_workspace(name, &kept)?;
        }
        self.tell_about_workspaces()
    }

    /// A file with the name of one of Flab's own counts only if the person said so.
    fn counts(&self, name: &str) -> bool {
        !OWN_WORKSPACES.contains(&name) || self.kept(name).used
    }

    /// The values that this person set for panels, in all workspaces.
    pub(in crate::tools) fn values_set_for_panels(&self) -> Vec<String> {
        let folder = self.shared.core.data().join("workspaces");
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let names = entries.filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_suffix(".json").map(str::to_owned)
        });
        let settings = names.flat_map(|name| self.kept(&name).settings.into_values());
        settings.flat_map(BTreeMap::into_values).collect()
    }

    fn kept_file(&self, name: &str) -> PathBuf {
        self.shared
            .core
            .data()
            .join(WORKSPACES)
            .join(format!("{name}.json"))
    }

    /// A file that can't be read only costs what is in it.
    fn kept(&self, name: &str) -> Kept {
        self.read_kept(name).unwrap_or_default()
    }

    fn read_kept(&self, name: &str) -> Option<Kept> {
        read_kept(self.shared.core.data(), name)
    }

    fn keep_workspace(&self, name: &str, kept: &Kept) -> Result<()> {
        let file = self.kept_file(name);
        let folder = file.parent().expect("it is in a folder");
        fs::create_dir_all(folder).map_err(at(folder))?;
        // One that can't be read can hold what somebody arranged, so it is put aside.
        if file.exists() && self.read_kept(name).is_none() {
            let aside = file.with_extension("json.unreadable");
            fs::rename(&file, &aside).map_err(at(&file))?;
        }
        let new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        serde_json::to_writer(&new, kept).map_err(|error| Error::Failed(error.to_string()))?;
        new.persist(&file).map_err(|error| at(&file)(error.error))?;
        Ok(())
    }

    /// What the page needs about a panel without code, like about a tool of a folder.
    fn own_panel(&self, workspace: &str, file: PathBuf, panel: &WorkspacePanel) -> Value {
        let name = format!("{workspace}.{}", panel.id);
        let found = Found {
            name,
            folder: file,
            own: panel.own.clone(),
        };
        let (state, built) = self.last_working(&found);
        let is_built = built.is_some();
        let mut about = self.describe_as(&found, state, built);
        // Until it's built, the file says what it will follow and select.
        if let Some(own) = panel.own.as_deref().filter(|_| !is_built)
            && let (Value::Object(about), Value::Object(said)) =
                (&mut about, manifest("local", &found.name, own))
        {
            about.extend(said);
        }
        about["inFile"] = json!(format!("{WORKSPACES}/{workspace}.yaml"));
        about
    }

    /// The panels without code in the files, and those that the person made and has in no file
    /// yet, each as a tool that Flab builds. From the last text that could be read, like the page
    /// shows them.
    pub(super) fn file_panels(&self) -> Result<Vec<Found>> {
        if self.is_safe() {
            return Ok(Vec::new());
        }
        let flab = self.shared.core.flab_folder()?;
        let data = self.shared.core.data().join(WORKSPACES);
        let drafted = draft::drafted_folder(self.shared.core.data());
        let stamp = format!(
            "{}{}{}",
            stamp(flab.as_deref()),
            kept_stamp(&data),
            kept_stamp(&drafted)
        );
        let mut known = lock(&self.shared.file_panels);
        if known.0 != stamp {
            let mut found = Vec::new();
            let files = flab.as_deref().map(workspace_files).unwrap_or_default().0;
            for WorkspaceFile { name, file, text } in files {
                // A file of one of Flab's own that doesn't take its place counts as not used.
                if check_workspace_name(&name, &file).is_some() || !self.counts(&name) {
                    continue;
                }
                let Some(flab) = flab.as_deref() else {
                    continue;
                };
                let read = |text: &str| read_workspace(text, &file).0;
                let workspace = text.ok().and_then(|text| read(&text));
                let workspace = workspace.or_else(|| read(&self.kept(&name).worked?));
                for panel in workspace.iter().flat_map(Workspace::panels) {
                    if panel.own.is_some() {
                        let own = panel.own.clone();
                        found.push((format!("{name}.{}", panel.id), flab.join(&file), own));
                    }
                }
            }
            for name in made::kept_names(&data) {
                let kept = self.kept(&name);
                for (tool, own) in made::kept_panels(&name, &kept.own) {
                    let tool = tool.trim_start_matches("local/").to_owned();
                    if found.iter().all(|(known, ..)| *known != tool) {
                        found.push((tool, self.panel_folder(&name), Some(own)));
                    }
                }
            }
            // Those that only the draft of a conversation has.
            for stem in made::kept_names(&drafted) {
                let own = draft::drafted_panels(&drafted, &stem);
                for (tool, own) in made::kept_panels(&stem, &own) {
                    let tool = tool.trim_start_matches("local/").to_owned();
                    let file = drafted.join(format!("{stem}.json"));
                    found.push((tool, file, Some(own)));
                }
            }
            *known = (stamp, found);
        }
        let off = self.off();
        let on = known.1.iter().filter(|(name, ..)| {
            let workspace = name.split_once('.').map_or(name.as_str(), |(one, _)| one);
            !off.has(Extension::Workspace, workspace)
        });
        let found = on.map(|(name, folder, own)| Found {
            name: name.clone(),
            folder: folder.clone(),
            own: own.clone(),
        });
        Ok(found.collect())
    }

    /// Where Flab says that a panel without code of this workspace is: its file, also before there
    /// is one, so that saving builds nothing again.
    fn panel_folder(&self, name: &str) -> PathBuf {
        let flab = self.shared.core.flab_folder().ok().flatten();
        let file = flab.map(|flab| flab.join(WORKSPACES).join(format!("{name}.yaml")));
        file.unwrap_or_else(|| self.kept_file(name))
    }

    /// A workspace that is gone can come back, with what the person opened. Only so many are
    /// kept, so that they don't pile up: those that were written last.
    fn forget_gone(&self, files: &[WorkspaceFile]) -> Result<()> {
        let folder = self.shared.core.data().join(WORKSPACES);
        let here: BTreeSet<_> = files.iter().map(|file| file.name.as_str()).collect();
        let _one = lock(&self.shared.opening);
        let mut gone: Vec<_> = fs::read_dir(&folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_str().and_then(|name| name.strip_suffix(".json"));
                name.is_some_and(|name| {
                    !here.contains(name)
                        && !OWN_WORKSPACES.contains(&name)
                        && self
                            .read_kept(name)
                            .is_some_and(|kept| kept.turn == 0 && kept.settings.is_empty())
                })
            })
            .map(|entry| {
                let written = entry.metadata().and_then(|about| about.modified());
                (written.ok(), entry.path())
            })
            .collect();
        gone.sort();
        for (_, path) in &gone[..gone.len().saturating_sub(MOST_GONE)] {
            fs::remove_file(path).map_err(at(path))?;
        }
        Ok(())
    }

    fn tell_about_workspaces(&self) -> Result<()> {
        let mut index = self.shared.core.unsynced_index();
        let change = index::write(&mut index.db)?;
        index::announce(&change, CHANGED, &Ref::local(KIND, WORKSPACES.to_owned()))?;
        change.commit()?;
        drop(index);
        self.shared.news.send_replace(());
        Ok(())
    }

    /// Tells when the files are others than the last time, once they have settled. A file that is
    /// gone for a moment, while an editor saves it, doesn't take its workspace off the page.
    pub(super) fn look_at_workspaces(&self) -> Result<()> {
        let stamp = stamp(self.shared.core.flab_folder()?.as_deref());
        let gone = {
            let mut watched = lock(&self.shared.workspaces);
            if watched.stamp != stamp {
                watched.stamp = stamp;
                watched.since = Some(Instant::now());
            }
            let Some(since) = watched.since else {
                return Ok(());
            };
            let fewer = watched.stamp.lines().count() < watched.announced.lines().count();
            if since.elapsed() < if fewer { SURE } else { SETTLED } {
                return Ok(());
            }
            watched.since = None;
            if watched.stamp == watched.announced {
                return Ok(());
            }
            watched.announced = watched.stamp.clone();
            fewer
        };
        // Also so that the last one that worked is kept while nobody looks at it.
        if !gone {
            self.read_workspaces()?;
        }
        self.tell_about_workspaces()
    }
}

/// What the data folder keeps about a workspace.
fn read_kept(data: &Path, name: &str) -> Option<Kept> {
    let json = fs::read(data.join(WORKSPACES).join(format!("{name}.json"))).ok()?;
    serde_json::from_slice(&json).ok()
}

/// An input that the file leaves open follows the first panel that selects such a thing, so the
/// order counts too.
fn wiring_of(workspace: &Workspace) -> String {
    let wired: Vec<_> = workspace
        .panels()
        .into_iter()
        .map(|panel| (&panel.id, &panel.tool, &panel.inputs))
        .collect();
    hash(&json!(wired))
}

/// Stands for a panel, the whole wiring and what the file sets for it, so that a tool with commands
/// waits again before it gets another value.
fn key_of(panel: &WorkspacePanel, wiring: &str) -> String {
    if panel.settings.is_empty() {
        hash(&json!([&panel.id, wiring]))
    } else {
        hash(&json!([&panel.id, wiring, &panel.settings]))
    }
}

/// What a file sets, by the id of a panel and its tool.
#[derive(Default)]
pub(super) struct SharedSettings(BTreeMap<(String, String), BTreeMap<String, String>>);

impl SharedSettings {
    pub(super) fn of_workspace(workspace: Option<&Workspace>) -> Self {
        let panels = workspace.into_iter().flat_map(Workspace::panels);
        Self(
            panels
                .filter_map(|panel| {
                    let tool = panel.tool.clone()?;
                    Some(((panel.id.clone(), tool), panel.settings.clone()))
                })
                .collect(),
        )
    }

    pub(super) fn of(&self, panel: &WorkspacePanel) -> BTreeMap<String, String> {
        let key = panel.tool.clone().map(|tool| (panel.id.clone(), tool));
        key.and_then(|key| self.0.get(&key).cloned())
            .unwrap_or_default()
    }
}

/// The columns for the page, each panel with its `key` and whether the person `opened` it. A key
/// stands for the panel and the whole wiring, so no change of it hands a tool other values.
fn columns(
    workspace: &Workspace,
    wiring: &str,
    opened: &BTreeSet<&String>,
    own: impl Fn(&WorkspacePanel) -> Option<Value>,
) -> Vec<Value> {
    let panel = |panel: &WorkspacePanel| {
        let key = key_of(panel, wiring);
        let mut about = json!(panel);
        if let Some(own) = own(panel) {
            about["own"] = own;
        }
        about["opened"] = json!(opened.contains(&key));
        about["key"] = json!(key);
        about
    };
    each_column(&workspace.columns, &panel)
}

fn each_column(
    columns: &[WorkspaceColumn],
    panel: &dyn Fn(&WorkspacePanel) -> Value,
) -> Vec<Value> {
    columns
        .iter()
        .map(|column| {
            let places = column.panels.iter().map(|place| match place {
                Place::Panel(one) => panel(one),
                Place::Tabs { tabs, height } => {
                    json!({"tabs": tabs.iter().map(panel).collect::<Vec<_>>(), "height": height})
                }
                Place::Columns { columns, height } => {
                    json!({"columns": each_column(columns, panel), "height": height})
                }
            });
            let mut about = json!({"panels": places.collect::<Vec<_>>()});
            if let Some(width) = column.width {
                about["width"] = json!(width);
            }
            about
        })
        .collect()
}

/// Whether a panel with this key is anywhere in what the page gets.
fn has_key(places: &[Value], key: &str) -> bool {
    places.iter().any(|one| {
        one["key"] == key
            || ["panels", "tabs", "columns"].iter().any(|field| {
                one[*field]
                    .as_array()
                    .is_some_and(|list| has_key(list, key))
            })
    })
}

/// Keeps a yes, of which only so many stay. Says whether it is new.
fn remember(opened: &mut Vec<String>, key: String) -> bool {
    if opened.contains(&key) {
        return false;
    }
    opened.push(key);
    let many = opened.len().saturating_sub(MOST_OPENED);
    opened.drain(..many);
    true
}

fn each_panel(columns: &mut [WorkspaceColumn], with: &mut dyn FnMut(&mut WorkspacePanel)) {
    for place in columns.iter_mut().flat_map(|column| &mut column.panels) {
        match place {
            Place::Panel(panel) => with(panel),
            Place::Tabs { tabs, .. } => tabs.iter_mut().for_each(&mut *with),
            Place::Columns { columns, .. } => each_panel(columns, with),
        }
    }
}

/// Changes when something that Flab keeps of a workspace is written.
fn kept_stamp(folder: &Path) -> String {
    use std::os::unix::fs::MetadataExt;
    let mut lines: Vec<_> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
        .map(|entry| {
            let about = entry.metadata().ok();
            let about = about.map(|about| (about.mtime(), about.mtime_nsec(), about.ino()));
            format!("{:?} {about:?}\n", entry.file_name())
        })
        .collect();
    lines.sort();
    lines.concat()
}

fn hash(value: &Value) -> String {
    hex(&Sha256::digest(value.to_string())[..16])
}

/// One line for each file, which changes when it's saved.
fn stamp(flab: Option<&Path>) -> String {
    use std::os::unix::fs::MetadataExt;
    let folder = flab.map(|flab| flab.join(WORKSPACES));
    let entries = folder.and_then(|folder| fs::read_dir(folder).ok());
    let mut lines: Vec<_> = entries
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".yaml"))
        .map(|entry| {
            let about = fs::symlink_metadata(entry.path()).ok();
            let about =
                about.map(|about| (about.size(), about.mtime(), about.mtime_nsec(), about.ino()));
            format!("{:?} {about:?}\n", entry.file_name())
        })
        .collect();
    lines.sort();
    lines.concat()
}
