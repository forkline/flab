//! What a new version of a draft may be, and how two differ.

use std::collections::{BTreeMap, BTreeSet};

use flab_factory::{
    Place, Problem, Source, Workspace, WorkspaceColumn, WorkspacePanel, read_workspace,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::known::Known;
use super::{MOST_NEW_PANELS, file_of};
use crate::{Error, Result};

pub(super) fn each_panel(
    columns: &mut [WorkspaceColumn],
    with: &mut dyn FnMut(&mut WorkspacePanel),
) {
    super::super::each_panel(columns, with);
}

/// What the agent sent, and what it is measured against.
pub(super) struct Wanted<'a> {
    pub content: &'a str,
    /// The name that the text is read with.
    pub stem: &'a str,
    /// The text of the newest version, which the agent read.
    pub current: &'a str,
    /// The file of the workspace, or Flab's own, without what the person arranged.
    pub file: Option<&'a str>,
    /// The workspace itself as it is now.
    pub live: Option<&'a Workspace>,
    pub known: &'a BTreeMap<String, Known>,
    /// The agent sends its first version of this draft.
    pub is_first: bool,
}

/// Fails with all that is wrong, in words that say how to repair it.
pub(super) fn check(wanted: &Wanted) -> Result<()> {
    let file = file_of(wanted.stem);
    let (read, problems) = read_workspace(wanted.content, &file);
    let (current, before) = read_workspace(wanted.current, &file);
    let current = current.unwrap_or_default();
    // What was wrong before and isn't the agent's doesn't keep it from working. And a title is
    // needed only when the person keeps it.
    let is_old = |problem: &Problem| {
        problem.message.starts_with("`title` is missing")
            || before.iter().any(|one| one.message == problem.message)
    };
    let mut wrong: Vec<String> = problems
        .iter()
        .filter(|problem| !is_old(problem))
        .map(|problem| {
            let line = problem
                .line
                .map_or_else(String::new, |line| format!("line {line}: "));
            format!("{line}{} {}", problem.message, problem.fix)
        })
        .collect();
    if let Some(workspace) = &read {
        check_panels(wanted, &current, workspace, &mut wrong);
        check_top(wanted, workspace, &mut wrong);
    } else if wrong.is_empty() {
        wrong.push("That isn't a workspace.".to_owned());
    }
    if wrong.is_empty() {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "nothing was changed. Repair this and send the whole workspace again:\n- {}",
        wrong.join("\n- ")
    )))
}

fn check_panels(
    wanted: &Wanted,
    current: &Workspace,
    workspace: &Workspace,
    wrong: &mut Vec<String>,
) {
    let before: BTreeMap<_, _> = current
        .panels()
        .into_iter()
        .map(|panel| (panel.id.as_str(), panel))
        .collect();
    let live: BTreeSet<_> = wanted
        .live
        .into_iter()
        .flat_map(Workspace::panels)
        .map(|panel| panel.id.as_str())
        .collect();
    let all = workspace.panels();
    let new = all.iter().filter(|panel| !live.contains(panel.id.as_str()));
    let new = new.count();
    if new > MOST_NEW_PANELS {
        wrong.push(format!(
            "{new} panels are new, and {MOST_NEW_PANELS} are the most. Say what else there could be, \
             and let the person ask for it."
        ));
    }
    let by_id: BTreeMap<_, _> = all
        .iter()
        .map(|panel| (panel.id.as_str(), *panel))
        .collect();
    let in_file = wanted.file.map(|text| super::read(text, wanted.stem));
    check_ids(wanted, &before, &all, wrong);
    for panel in &all {
        let old = before.get(panel.id.as_str()).copied();
        if old.is_some_and(|old| same(old, panel)) {
            continue;
        }
        let id = &panel.id;
        if let Some(file) = &in_file
            && let Some(theirs) = file.panels().into_iter().find(|one| one.id == *id)
        {
            if theirs.own.is_some() && panel.own.is_some() && theirs.own != panel.own {
                wrong.push(format!(
                    "The panel `{id}` without code is written in the file of the workspace, which \
                     stays as it is. Give your changed one another `id`, and leave that one out."
                ));
            }
            if theirs.tool == panel.tool {
                for name in theirs.settings.keys() {
                    if !panel.settings.contains_key(name) {
                        wrong.push(format!(
                            "The file of the workspace sets `{name}` of the panel `{id}`, which you \
                             can't take away. Keep it, or give it another value."
                        ));
                    }
                }
            }
        }
        check_wiring(wanted, panel, &by_id, wrong);
    }
}

/// A panel that stays keeps its id, so that the page doesn't load it anew. And what this
/// conversation showed is in one place in the first draft, where the page finds the one that it has.
fn check_ids(
    wanted: &Wanted,
    before: &BTreeMap<&str, &WorkspacePanel>,
    all: &[&WorkspacePanel],
    wrong: &mut Vec<String>,
) {
    let stays: BTreeSet<_> = all.iter().map(|panel| panel.id.as_str()).collect();
    for panel in all {
        let Some(tool) = panel.tool.as_ref().filter(|_| panel.own.is_none()) else {
            continue;
        };
        if before.contains_key(panel.id.as_str()) {
            continue;
        }
        let renamed = before
            .values()
            .find(|old| !stays.contains(old.id.as_str()) && old.tool.as_ref() == Some(tool));
        if let Some(old) = renamed {
            wrong.push(format!(
                "The panel `{}` with `{tool}` keeps its id: call it `{}`, not `{}`.",
                old.id, old.id, panel.id
            ));
        }
    }
    if !wanted.is_first {
        return;
    }
    let mut places: BTreeMap<&String, usize> = BTreeMap::new();
    for tool in all.iter().filter_map(|panel| panel.tool.as_ref()) {
        if wanted
            .known
            .get(tool)
            .is_some_and(|known| known.shown.is_some())
        {
            *places.entry(tool).or_default() += 1;
        }
    }
    for (tool, count) in places {
        if count > 1 {
            wrong.push(format!(
                "`{tool}` is in {count} panels. In the first draft it is in one, which the person                  sees already."
            ));
        }
    }
}

/// The tool is there, and has what the panel gives it.
fn check_wiring(
    wanted: &Wanted,
    panel: &WorkspacePanel,
    by_id: &BTreeMap<&str, &WorkspacePanel>,
    wrong: &mut Vec<String>,
) {
    let id = &panel.id;
    let Some(tool) = &panel.tool else {
        return;
    };
    if panel.own.is_none() {
        let Some(known) = wanted.known.get(tool) else {
            wrong.push(format!(
                "There is no tool `{tool}` for the panel `{id}`. `read_workspace` lists those that \
                 there are, and `show_tool` makes one."
            ));
            return;
        };
        for name in panel.settings.keys() {
            if !known.settings.contains(name) {
                wrong.push(format!(
                    "`{tool}` has no setting `{name}`, in the panel `{id}`. {}",
                    has(known.settings.iter())
                ));
            }
        }
    }
    for (name, source) in &panel.inputs {
        let inputs: Vec<_> = match &panel.own {
            Some(own) => own.inputs.iter().map(|(name, _)| name.clone()).collect(),
            None => wanted
                .known
                .get(tool)
                .map_or_else(Vec::new, |known| known.inputs.keys().cloned().collect()),
        };
        if !inputs.contains(name) {
            wrong.push(format!(
                "`{tool}` follows no `{name}`, in the panel `{id}`. {}",
                has(inputs.iter())
            ));
        }
        let Source::Follow {
            panel: from,
            name: selected,
        } = source
        else {
            continue;
        };
        let Some(other) = by_id.get(from.as_str()) else {
            continue;
        };
        let selects: Vec<_> = match (&other.own, &other.tool) {
            (Some(own), _) => own.selects.iter().map(|(name, _)| name.clone()).collect(),
            (None, Some(tool)) => wanted
                .known
                .get(tool)
                .map_or_else(Vec::new, |known| known.selects.keys().cloned().collect()),
            (None, None) => continue,
        };
        if !selected.is_empty() && !selects.contains(selected) {
            wrong.push(format!(
                "The panel `{id}` follows `{from}.{selected}`, and `{from}` selects no `{selected}`. {}",
                has(selects.iter())
            ));
        }
    }
}

fn has<'a>(names: impl Iterator<Item = &'a String>) -> String {
    let all: Vec<_> = names.map(|name| format!("`{name}`")).collect();
    match all.is_empty() {
        true => "It has none.".to_owned(),
        false => format!("It has: {}.", all.join(", ")),
    }
}

/// An arrangement can't say what the file of a workspace says above its layout.
fn check_top(wanted: &Wanted, workspace: &Workspace, wrong: &mut Vec<String>) {
    let Some(file) = wanted.file.map(|text| super::read(text, wanted.stem)) else {
        return;
    };
    let is_same = file.title == workspace.title
        && file.note == workspace.note
        && file.icon == workspace.icon
        && file.flows == workspace.flows
        && file.joined == workspace.joined;
    if !is_same {
        wrong.push(
            "`title`, `note`, `icon`, `flows` and `joined` of this workspace stay as you read them. Only \
             its layout can be changed."
                .to_owned(),
        );
    }
}

/// What a panel is, apart from where it is.
fn what(panel: &WorkspacePanel) -> Value {
    let mut panel = panel.clone();
    // The name of one without code says where it was read, and not what it is.
    if panel.own.is_some() {
        panel.tool = None;
    }
    panel.setting_lines.clear();
    json!(panel)
}

fn same(one: &WorkspacePanel, other: &WorkspacePanel) -> bool {
    what(one) == what(other)
}

/// By the id of a panel: the columns that it is in, and the panel above it there.
type Places = BTreeMap<String, (Vec<usize>, Option<String>)>;

fn places(
    columns: &[WorkspaceColumn],
    at: &mut Vec<usize>,
    common: &BTreeSet<&str>,
    all: &mut Places,
) {
    for (index, column) in columns.iter().enumerate() {
        at.push(index);
        let mut above: Option<String> = None;
        let put = |id: &str, at: &[usize], above: &mut Option<String>, all: &mut Places| {
            if common.contains(id) {
                all.insert(id.to_owned(), (at.to_vec(), above.take()));
                *above = Some(id.to_owned());
            }
        };
        for place in &column.panels {
            match place {
                Place::Panel(panel) => put(&panel.id, at, &mut above, all),
                Place::Tabs { tabs, .. } => {
                    for tab in tabs {
                        put(&tab.id, at, &mut above, all);
                    }
                }
                Place::Columns { columns, .. } => places(columns, at, common, all),
            }
        }
        at.pop();
    }
}

/// The ids of panels that are new, that say something else, that are somewhere else, and gone.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Diff {
    pub new: Vec<String>,
    pub changed: Vec<String>,
    pub moved: Vec<String>,
    pub removed: Vec<String>,
}

pub(super) fn diff(before: &Workspace, after: &Workspace) -> Diff {
    let ids = |workspace: &Workspace| -> Vec<(String, Value)> {
        let panels = workspace.panels().into_iter();
        panels
            .map(|panel| (panel.id.clone(), what(panel)))
            .collect()
    };
    let (old, new) = (ids(before), ids(after));
    let old_by: BTreeMap<_, _> = old.iter().map(|(id, what)| (id.as_str(), what)).collect();
    let new_ids: BTreeSet<_> = new.iter().map(|(id, _)| id.as_str()).collect();
    let common: BTreeSet<_> = new_ids
        .iter()
        .copied()
        .filter(|id| old_by.contains_key(id))
        .collect();
    let (mut were, mut are) = (Places::new(), Places::new());
    places(&before.columns, &mut Vec::new(), &common, &mut were);
    places(&after.columns, &mut Vec::new(), &common, &mut are);
    let mut diff = Diff::default();
    for (id, what) in &new {
        match old_by.get(id.as_str()) {
            None => diff.new.push(id.clone()),
            Some(old) if *old != what => diff.changed.push(id.clone()),
            Some(_) if were.get(id) != are.get(id) => diff.moved.push(id.clone()),
            Some(_) => {}
        }
    }
    let gone = old.iter().filter(|(id, _)| !new_ids.contains(id.as_str()));
    diff.removed = gone.map(|(id, _)| id.clone()).collect();
    diff
}

/// What happened to one panel in a step, so that the page can say it in words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PanelChange {
    pub what: What,
    /// The id of the panel.
    pub panel: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// Where it is now. Missing for one that was taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Spot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum What {
    Added,
    Changed,
    Moved,
    Removed,
}

/// Where a panel is, by the ones around it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Spot {
    /// From the left, beginning with 0, and how many columns there are beside each other.
    pub column: usize,
    pub columns: usize,
    /// It is above this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub above: Option<Neighbour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub below: Option<Neighbour>,
    /// It is left of this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_of: Option<Neighbour>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_of: Option<Neighbour>,
    /// It is one of several tabs.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tab: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Neighbour {
    pub panel: String,
    pub title: String,
}

/// The title that a person sees on a panel.
pub(super) fn title_of(panel: &WorkspacePanel, known: &BTreeMap<String, Known>) -> String {
    let own = || panel.own.as_ref().map(|own| own.title.clone());
    let of_tool = || {
        let tool = panel.tool.as_ref()?;
        known.get(tool).map(|known| known.title.clone())
    };
    let title = panel.title.clone().or_else(own).or_else(of_tool);
    title.unwrap_or_else(|| panel.id.clone())
}

fn first_panel(place: &Place) -> Option<&WorkspacePanel> {
    match place {
        Place::Panel(panel) => Some(panel),
        Place::Tabs { tabs, .. } => tabs.first(),
        Place::Columns { columns, .. } => columns.iter().find_map(first_of),
    }
}

fn first_of(column: &WorkspaceColumn) -> Option<&WorkspacePanel> {
    column.panels.iter().find_map(first_panel)
}

fn spot(columns: &[WorkspaceColumn], id: &str, known: &BTreeMap<String, Known>) -> Option<Spot> {
    let near = |panel: Option<&WorkspacePanel>| {
        panel.map(|panel| Neighbour {
            panel: panel.id.clone(),
            title: title_of(panel, known),
        })
    };
    for (index, column) in columns.iter().enumerate() {
        for (at, place) in column.panels.iter().enumerate() {
            let tab = match place {
                Place::Panel(panel) if panel.id == id => false,
                Place::Tabs { tabs, .. } if tabs.iter().any(|tab| tab.id == id) => true,
                Place::Columns { columns, .. } => match spot(columns, id, known) {
                    Some(found) => return Some(found),
                    None => continue,
                },
                _ => continue,
            };
            let beside = |index: Option<usize>| {
                index
                    .and_then(|index| columns.get(index))
                    .and_then(first_of)
            };
            return Some(Spot {
                column: index,
                columns: columns.len(),
                above: near(column.panels.get(at + 1).and_then(first_panel)),
                below: near(
                    at.checked_sub(1)
                        .and_then(|at| column.panels.get(at))
                        .and_then(first_panel),
                ),
                left_of: near(beside(Some(index + 1))),
                right_of: near(beside(index.checked_sub(1))),
                tab,
            });
        }
    }
    None
}

/// What a step did, panel by panel.
pub(super) fn changes(
    before: &Workspace,
    after: &Workspace,
    known: &BTreeMap<String, Known>,
) -> Vec<PanelChange> {
    let diff = diff(before, after);
    let all = [
        (What::Added, &diff.new, after),
        (What::Changed, &diff.changed, after),
        (What::Moved, &diff.moved, after),
        (What::Removed, &diff.removed, before),
    ];
    let mut changes = Vec::new();
    for (what, ids, of) in all {
        let panels = of.panels();
        for id in ids {
            let Some(panel) = panels.iter().find(|panel| panel.id == *id) else {
                continue;
            };
            changes.push(PanelChange {
                what,
                panel: id.clone(),
                title: title_of(panel, known),
                tool: panel.tool.clone().filter(|_| panel.own.is_none()),
                place: (what != What::Removed)
                    .then(|| spot(&after.columns, id, known))
                    .flatten(),
            });
        }
    }
    changes
}
