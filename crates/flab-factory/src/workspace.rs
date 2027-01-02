//! A workspace of the Flab repository, `workspaces/<name>.yaml`: which tools are where, and what each
//! one follows. See `docs/decisions/0099-a-workspace-is-a-file.md`.
//!
//! A mistake costs only what it is about, so a file with mistakes is still read, as far as it has a
//! layout.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{
    added::is_added_name,
    fields::{Fields, check_name, text},
    problem::{Problem, Reporter},
    setting::{MOST_TOOL_SETTINGS, check_setting_value},
    tool::{self, LONGEST_NAME, Tool},
    yaml::{self, Entry, Node, Value},
};

/// The folder of the Flab repository that the files are in.
pub const WORKSPACES: &str = "workspaces";
/// Flab's own workspaces. A file with one of these names takes the place of Flab's only after the
/// person said so on this computer.
pub const OWN_WORKSPACES: [&str; 5] = ["today", "queue", "work", "runs", "factories"];
/// Pages of Flab that aren't made of panels, or not from a file.
const TAKEN: [&str; 5] = ["tools", "repository", "setup", "settings", "ready"];
/// The tools whose panel can stay out while there is nothing to show. The page has to know how to
/// tell, so it is only these.
const CAN_BE_EMPTY: [&str; 5] = [
    "flab/automations",
    "flab/conversations",
    "flab/notes",
    "flab/work-item",
    "flab/work-list",
];
/// Columns in a panel's place, in the columns of the file, and no deeper.
const DEEPEST: usize = 3;
const LARGEST_FILE: u64 = 100_000;
const MOST_PANELS: usize = 20;
const MOST_INPUTS: usize = 20;
const LONGEST_TITLE: usize = 60;
const LONGEST_NOTE: usize = 120;
/// Of a width or a height, which are shares of the room.
const LARGEST_SHARE: u32 = 100;
/// The icons that a workspace can have. The page draws them, and none is a path from a file.
pub const ICONS: [&str; 8] = [
    "board", "chart", "chat", "check", "flag", "list", "people", "star",
];
/// The name that inputs use for what the workspace is about.
const ITSELF: &str = "workspace";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Workspace {
    /// The name of the file takes its place if it is missing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// One of [`ICONS`]. Without one, the first letter of the title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Like a page: each column fills up on its own, and the page scrolls.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub flows: bool,
    /// Like one page: a line between the panels, and no heading above them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    /// The ids of panels in the order on a phone. Those that aren't named come after.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub phone: Vec<String>,
    /// From left to right.
    pub columns: Vec<WorkspaceColumn>,
}

impl Workspace {
    /// Every panel, also those in tabs and in columns within panels, as the file writes them.
    pub fn panels(&self) -> Vec<&WorkspacePanel> {
        let mut all = Vec::new();
        walk(&self.columns, &mut all);
        all
    }
}

fn walk<'a>(columns: &'a [WorkspaceColumn], all: &mut Vec<&'a WorkspacePanel>) {
    for place in columns.iter().flat_map(|column| &column.panels) {
        match place {
            Place::Panel(panel) => all.push(panel),
            Place::Tabs { tabs, .. } => all.extend(tabs),
            Place::Columns { columns, .. } => walk(columns, all),
        }
    }
}

fn walk_mut<'a>(columns: &'a mut [WorkspaceColumn], all: &mut Vec<&'a mut WorkspacePanel>) {
    for place in columns.iter_mut().flat_map(|column| &mut column.panels) {
        match place {
            Place::Panel(panel) => all.push(panel),
            Place::Tabs { tabs, .. } => all.extend(tabs),
            Place::Columns { columns, .. } => walk_mut(columns, all),
        }
    }
}

/// Also read from what a person arranged, which is kept as this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceColumn {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// From top to bottom.
    pub panels: Vec<Place>,
}

/// What has one place in a column.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Place {
    /// Only this one has an `id`, which is how what was kept is read again.
    Panel(Box<WorkspacePanel>),
    /// Panels on top of each other, of which one is seen.
    Tabs {
        tabs: Vec<WorkspacePanel>,
        height: u32,
    },
    Columns {
        columns: Vec<WorkspaceColumn>,
        height: u32,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkspacePanel {
    /// Also for one without an id in the file, which then is one that nothing can follow.
    pub id: String,
    /// Missing for one that can't be shown, and `mistake` says why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default = "one")]
    pub height: u32,
    /// The panel stays out while there is nothing to show.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden_when_empty: bool,
    /// By the name that the tool gives them. One that is missing does what the tool does when it
    /// is opened.
    #[serde(
        default,
        serialize_with = "as_fields",
        deserialize_with = "from_fields"
    )]
    pub inputs: Vec<(String, Source)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mistake: Option<String>,
    /// The values of its tool's settings that the file gives, for everybody.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,
    /// The line of each of those, for `flab check`.
    #[serde(skip)]
    pub setting_lines: BTreeMap<String, usize>,
    /// The tool that a panel without code is, read from its part of the file. `tool` then has
    /// its name, `local/<workspace>.<id>`, which no folder can have.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub own: Option<Box<Tool>>,
}

const fn one() -> u32 {
    1
}

fn as_fields<S: Serializer>(inputs: &[(String, Source)], to: S) -> Result<S::Ok, S::Error> {
    to.collect_map(inputs.iter().map(|(name, source)| (name, source)))
}

fn from_fields<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<(String, Source)>, D::Error> {
    BTreeMap::<String, Source>::deserialize(from).map(|map| map.into_iter().collect())
}

/// What an input shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "lowercase")]
pub enum Source {
    /// What another panel selects with this name, or the conversation that is talked in there.
    Follow {
        panel: String,
        name: String,
    },
    /// The product chosen at the top.
    Product,
    /// The repository chosen there.
    Repository,
    Pin {
        id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        connection: Option<String>,
    },
    None,
    /// What is wrong with it. It shows nothing.
    Broken {
        why: String,
    },
}

/// A file of the folder, with what is wrong with getting at it.
#[derive(Debug)]
pub struct WorkspaceFile {
    pub name: String,
    /// The end of its path, `workspaces/<name>.yaml`.
    pub file: PathBuf,
    pub text: Result<String, Problem>,
}

/// The files in `workspaces/` of the Flab repository, by name, and what keeps them from being read.
pub fn workspace_files(flab: &Path) -> (Vec<WorkspaceFile>, Vec<Problem>) {
    let folder = flab.join(WORKSPACES);
    let problem = |message: String, fix: &str| {
        let mut report = Reporter::new(Path::new(WORKSPACES));
        report.add_unreadable(message, fix);
        (Vec::new(), report.finish())
    };
    if folder.is_symlink() {
        return problem(
            "This is a link, and Flab only reads what is really in your Flab repository."
                .to_owned(),
            "Replace it with the folder itself.",
        );
    }
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Default::default(),
        Err(error) => {
            return problem(
                format!("This folder can't be read: {error}."),
                "Check that it is a folder and that you may read it.",
            );
        }
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let name = name.strip_suffix(".yaml")?.to_owned();
            if name.starts_with('.') {
                return None;
            }
            let file = Path::new(WORKSPACES).join(entry.file_name());
            let text = read(&path, &file);
            Some(WorkspaceFile { name, file, text })
        })
        .collect();
    files.sort_by(|a, b| a.name.cmp(&b.name));
    (files, Vec::new())
}

fn read(path: &Path, shown: &Path) -> Result<String, Problem> {
    let problem = |message: &str, fix: &str| {
        Err(Problem {
            file: shown.to_owned(),
            line: None,
            message: message.to_owned(),
            fix: fix.to_owned(),
        })
    };
    // A message can repeat what is in a file, and a link can lead to any.
    let Ok(about) = fs::symlink_metadata(path) else {
        return problem("This file can't be read.", "Check that you may read it.");
    };
    if about.is_symlink() {
        return problem(
            "This is a link, and Flab only reads files that are really there.",
            "Copy the file instead.",
        );
    }
    if !about.is_file() {
        return problem("This isn't a file.", "Remove it or rename it.");
    }
    if about.len() > LARGEST_FILE {
        return problem("This file is larger than 100 KB.", "Make it shorter.");
    }
    match fs::read_to_string(path) {
        Ok(text) => Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned()),
        Err(_) => problem(
            "This file can't be read as UTF-8 text.",
            "Save it with UTF-8 encoding, and check that you may read it.",
        ),
    }
}

/// Why a file with this name isn't a workspace, if it isn't.
pub fn check_workspace_name(name: &str, file: &Path) -> Option<Problem> {
    let mut report = Reporter::new(file);
    check_name(name, 0, "the name of a workspace", &mut report);
    if name.len() > LONGEST_NAME {
        report.add(
            0,
            format!("The name of this file is longer than {LONGEST_NAME} characters."),
            "Give it a shorter name.",
        );
    }
    if TAKEN.contains(&name) {
        report.add(
            0,
            format!("`{name}` is the name of one of Flab's own, so Flab doesn't read this file."),
            "Give it another name.",
        );
    }
    let problem = report.finish().into_iter().next();
    problem.map(|problem| Problem {
        line: None,
        ..problem
    })
}

/// Reads the text of a workspace. `None` if it has no layout that can be read. `file` is only for
/// messages.
pub fn read_workspace(content: &str, file: &Path) -> (Option<Workspace>, Vec<Problem>) {
    let mut report = Reporter::new(file);
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let workspace = read_top(content, &name, &mut report);
    (workspace, report.finish())
}

fn read_top(content: &str, name: &str, report: &mut Reporter) -> Option<Workspace> {
    let node = yaml::parse(content, 1, report)?;
    let known = [
        "title", "note", "icon", "layout", "flows", "joined", "phone",
    ];
    let mut fields = Fields::read(node, 1, "a workspace", &known, report)?;
    let title = fields.require("title", "title: Requests", report);
    let title = title.and_then(|node| line(node, "`title`", LONGEST_TITLE, report));
    let note = fields.take("note");
    let note = note.and_then(|node| line(node, "`note`", LONGEST_NOTE, report));
    let icon = fields.take("icon");
    let icon = icon.and_then(|node| {
        let line = node.line;
        let icon = text(node, "`icon`", report)?;
        let is_known = ICONS.contains(&icon.as_str());
        if !is_known {
            report.add(
                line,
                format!("`{icon}` isn't an icon."),
                format!("Use one of {}, or remove `icon`.", ICONS.join(", ")),
            );
        }
        is_known.then_some(icon)
    });
    let flows = fields.take("flows");
    let flows = flows.is_some_and(|node| yes(node, "flows", report));
    let joined = fields.take("joined").is_some_and(|node| {
        let line = node.line;
        let joined = yes(node, "joined", report);
        if joined && flows {
            report.add(
                line,
                "A workspace that flows can't be joined.",
                "Remove `joined`, or `flows`.",
            );
        }
        joined && !flows
    });
    let phone = fields.take("phone");
    let layout = fields.require("layout", "layout: { columns: [] }", report)?;
    let line = layout.line;
    let mut layout = Fields::read(layout, line, "a layout", &["columns"], report)?;
    let columns = layout.require("columns", "columns: []", report)?;
    let line = columns.line;
    let Value::List(columns) = columns.value else {
        report.add(
            line,
            "`columns` should be a list.",
            "Start each column with `- panels:`.",
        );
        return None;
    };
    let mut panels = Panels {
        workspace: name.to_owned(),
        flows,
        ..Panels::default()
    };
    let columns = columns
        .into_iter()
        .filter_map(|node| read_column(node, 1, &mut panels, report))
        .collect();
    let phone = phone.map(|node| read_phone(node, &panels.ids, report));
    let mut workspace = Workspace {
        title,
        note,
        icon,
        flows,
        joined,
        phone: phone.unwrap_or_default(),
        columns,
    };
    check_follows(&mut workspace, &panels.follows, report);
    Some(workspace)
}

/// Whether this field of the workspace is `true`.
fn yes(node: Node, field: &str, report: &mut Reporter) -> bool {
    let line = node.line;
    match text(node, &format!("`{field}`"), report).as_deref() {
        Some("true") => true,
        Some("false") | None => false,
        Some(_) => {
            report.add(
                line,
                format!("`{field}` is `true` or `false`."),
                format!("Write `{field}: true`."),
            );
            false
        }
    }
}

/// The order on a phone, which names panels by their ids.
fn read_phone(node: Node, ids: &[String], report: &mut Reporter) -> Vec<String> {
    let how = "Write it as `phone: [list, run]`.";
    let line = node.line;
    let Value::List(list) = node.value else {
        report.add(line, "`phone` should be a list.", how);
        return Vec::new();
    };
    let mut order: Vec<String> = Vec::new();
    for node in list.into_iter().take(MOST_PANELS) {
        let line = node.line;
        let Some(id) = text(node, "`phone`", report) else {
            continue;
        };
        if !ids.contains(&id) {
            report.add(
                line,
                format!("`phone` names `{id}`, which isn't a panel here."),
                how,
            );
        } else if !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

/// One line of text of at most so many characters. A longer one is cut.
fn line(node: Node, what: &str, longest: usize, report: &mut Reporter) -> Option<String> {
    let at = node.line;
    let text = text(node, what, report)?;
    let first = text.trim().lines().next().unwrap_or_default();
    if first != text.trim() || first.chars().count() > longest {
        report.add(
            at,
            format!("{what} should be one line of at most {longest} characters."),
            "Make it shorter.",
        );
    }
    Some(first.chars().take(longest).collect())
}

#[derive(Default)]
struct Panels {
    /// The name of the file.
    workspace: String,
    flows: bool,
    ids: Vec<String>,
    count: usize,
    /// For the messages: the panel and input that follows, and the line.
    follows: Vec<(String, String, usize)>,
}

fn read_column(
    node: Node,
    depth: usize,
    panels: &mut Panels,
    report: &mut Reporter,
) -> Option<WorkspaceColumn> {
    let line = node.line;
    let mut fields = Fields::read(node, line, "a column", &["width", "panels"], report)?;
    let width = fields.take("width");
    let width = width.and_then(|node| share(node, "`width`", report));
    let list = fields.require("panels", "panels: []", report)?;
    let line = list.line;
    let Value::List(list) = list.value else {
        report.add(
            line,
            "`panels` should be a list.",
            "Start each panel with `- id:`.",
        );
        return None;
    };
    let mut places = Vec::new();
    for node in list {
        read_place(node, depth, panels, report, &mut places);
    }
    Some(WorkspaceColumn {
        width,
        panels: places,
    })
}

fn has_field(node: &Node, name: &str) -> bool {
    matches!(&node.value, Value::Map(entries) if entries.iter().any(|entry| entry.key == name))
}

/// One entry of `panels`: a panel, tabs, or columns. What flows has no columns there, and takes
/// their panels one below the other.
fn read_place(
    node: Node,
    depth: usize,
    panels: &mut Panels,
    report: &mut Reporter,
    places: &mut Vec<Place>,
) {
    let at = node.line;
    let group = ["tabs", "columns"]
        .into_iter()
        .find(|name| has_field(&node, name));
    let Some(group) = group else {
        places
            .extend(read_panel_entry(node, panels, report).map(|one| Place::Panel(Box::new(one))));
        return;
    };
    let what = if group == "tabs" { "tabs" } else { "columns" };
    let Some(mut fields) = Fields::read(node, at, what, &[group, "height"], report) else {
        return;
    };
    let height = fields.take("height");
    let height = height.and_then(|node| share(node, "`height`", report));
    let height = height.unwrap_or(1);
    let Some(list) = fields.take(group) else {
        return;
    };
    let line = list.line;
    let Value::List(list) = list.value else {
        report.add(
            line,
            format!("`{group}` should be a list."),
            "Start each entry with `-`.",
        );
        return;
    };
    if list.is_empty() {
        report.add(
            line,
            format!("`{group}` is empty."),
            "Put a panel into it, or remove it.",
        );
        return;
    }
    if group == "tabs" {
        let tabs: Vec<_> = list
            .into_iter()
            .filter_map(|node| {
                if has_field(&node, "tabs") || has_field(&node, "columns") {
                    report.add(node.line, "A tab is one panel.", "Put it next to the tabs.");
                    return None;
                }
                read_panel_entry(node, panels, report)
            })
            .collect();
        if !tabs.is_empty() {
            places.push(Place::Tabs { tabs, height });
        }
        return;
    }
    if depth >= DEEPEST {
        report.add(
            at,
            format!("Columns go at most {DEEPEST} deep."),
            "Put these panels one below the other.",
        );
        return;
    }
    let columns: Vec<_> = list
        .into_iter()
        .filter_map(|node| read_column(node, depth + 1, panels, report))
        .collect();
    if panels.flows {
        report.add(
            at,
            "A workspace that flows has only panels and tabs in its columns.",
            "Remove these columns, or `flows`.",
        );
        places.extend(columns.into_iter().flat_map(|column| column.panels));
    } else {
        places.push(Place::Columns { columns, height });
    }
}

fn share(node: Node, what: &str, report: &mut Reporter) -> Option<u32> {
    let at = node.line;
    let text = text(node, what, report)?;
    let share = text.parse().ok();
    let share = share.filter(|share| (1..=LARGEST_SHARE).contains(share));
    if share.is_none() {
        report.add(
            at,
            format!("{what} should be a number from 1 to {LARGEST_SHARE}."),
            "Write how large its share of the room is.",
        );
    }
    share
}

/// One entry of `panels`. What can't be shown keeps its place, and says why.
fn read_panel_entry(
    node: Node,
    panels: &mut Panels,
    report: &mut Reporter,
) -> Option<WorkspacePanel> {
    let at = node.line;
    panels.count += 1;
    if panels.count > MOST_PANELS {
        if panels.count == MOST_PANELS + 1 {
            report.add(
                at,
                format!("A workspace has at most {MOST_PANELS} panels, and the rest are left out."),
                "Put them into another workspace.",
            );
        }
        return None;
    }
    let mut panel = WorkspacePanel {
        id: format!("#{}", panels.count),
        height: 1,
        ..WorkspacePanel::default()
    };
    if has_field(&node, "query") || has_field(&node, "show") {
        return Some(read_own_panel(node, panel, panels, report));
    }
    let known = [
        "id",
        "tool",
        "title",
        "height",
        "inputs",
        "when_empty",
        "settings",
    ];
    let mistaken = |mut panel: WorkspacePanel| {
        panel.mistake = Some("This panel isn't written as Flab reads it.".to_owned());
        Some(panel)
    };
    let Some(mut fields) = Fields::read(node, at, "a panel", &known, report) else {
        return mistaken(panel);
    };
    let id = fields.require("id", "id: runs", report);
    let id = id.and_then(|node| {
        let line = node.line;
        let id = text(node, "`id`", report)?;
        take_id(id, line, panels, report)
    });
    if let Some(id) = id {
        panel.id = id;
    }
    let title = fields.take("title");
    panel.title = title.and_then(|node| line(node, "`title`", LONGEST_TITLE, report));
    let height = fields.take("height");
    if let Some(height) = height.and_then(|node| share(node, "`height`", report)) {
        panel.height = height;
    }
    let tool = fields.require("tool", "tool: flab/run-list", report);
    panel.tool = tool.and_then(|node| read_tool_name(node, report));
    if let Some(inputs) = fields.take("inputs") {
        panel.inputs = read_inputs(inputs, &panel.id, panels, report);
    }
    if let Some(node) = fields.take("settings") {
        read_setting_values(node, &mut panel, report);
    }
    if let Some(node) = fields.take("when_empty") {
        let line = node.line;
        let value = text(node, "`when_empty`", report);
        let can = panel
            .tool
            .as_deref()
            .is_some_and(|tool| CAN_BE_EMPTY.contains(&tool));
        if !can {
            report.add(
                line,
                format!(
                    "Only these can stay out while empty: {}.",
                    CAN_BE_EMPTY.join(", ")
                ),
                "Remove `when_empty`.",
            );
        } else if value.as_deref() == Some("hidden") {
            panel.hidden_when_empty = true;
        } else if value.is_some() {
            report.add(
                line,
                "`when_empty` is `hidden`.",
                "Write `when_empty: hidden`.",
            );
        }
    }
    if panel.tool.is_none() {
        return mistaken(panel);
    }
    Some(panel)
}

/// A panel with `query` and `show` in place of a tool. It is read as the `extension.yaml` of a
/// panel is, so the same text means the same in both places.
fn read_own_panel(
    node: Node,
    mut panel: WorkspacePanel,
    panels: &mut Panels,
    report: &mut Reporter,
) -> WorkspacePanel {
    let at = node.line;
    let problems = report.count();
    let known = [
        "id", "tool", "title", "height", "inputs", "selects", "reads", "query", "show", "commands",
        "settings",
    ];
    if let Some(mut fields) = Fields::read(node, at, "a panel", &known, report) {
        let id = fields.require("id", "id: requests", report);
        let id = id.and_then(|node| {
            let line = node.line;
            let id = text(node, "`id`", report)?;
            take_id(id, line, panels, report)
        });
        let title = fields.take("title");
        panel.title = title.and_then(|node| line(node, "`title`", LONGEST_TITLE, report));
        let height = fields.take("height");
        if let Some(height) = height.and_then(|node| share(node, "`height`", report)) {
            panel.height = height;
        }
        if let Some(id) = id {
            panel.id = id;
            let (tool, values) = read_own_tool(at, fields, &mut panel, panels, report);
            if let Some(tool) = tool.filter(|_| report.count() == problems) {
                panel.tool = Some(format!("local/{}.{}", panels.workspace, panel.id));
                // A value with a mistake costs only that value, and not the panel.
                for entry in values {
                    let name = entry.key.clone();
                    let line = entry.line;
                    read_setting_value(entry, &mut panel, report);
                    let choices = tool.settings.iter().find(|(one, _)| *one == name);
                    let choices = choices.map_or(&[][..], |(_, one)| one.choices.as_slice());
                    let value = panel.settings.get(&name);
                    if value.is_some_and(|value| !choices.is_empty() && !choices.contains(value)) {
                        let message = format!("`{name}` isn't one of its choices here.");
                        report.add(
                            line,
                            message,
                            "Use one of its `choices`, or remove `value`.",
                        );
                    }
                }
                panel.own = Some(Box::new(tool));
            }
        }
    }
    if panel.own.is_none() {
        panel.mistake = Some("This panel isn't written as Flab reads it.".to_owned());
        panel.inputs.clear();
    }
    panel
}

fn read_own_tool(
    at: usize,
    mut fields: Fields,
    panel: &mut WorkspacePanel,
    panels: &mut Panels,
    report: &mut Reporter,
) -> (Option<Tool>, Vec<Entry>) {
    let needs_tool = "Give it a folder in `tools/`, and name that with `tool:`.";
    if fields.has("tool") {
        report.add(
            fields.line_of("tool"),
            "A panel has `tool`, or `query` and `show`, and this has both.",
            "Remove one.",
        );
        return (None, Vec::new());
    }
    if fields.has("commands") {
        report.add(
            fields.line_of("commands"),
            "A panel in a workspace runs no command, so that the file holds nothing that runs.",
            needs_tool,
        );
        return (None, Vec::new());
    }
    let query = fields.take("query");
    if let Some(Value::Map(entries)) = query.as_ref().map(|query| &query.value)
        && let Some(from) = entries.iter().find(|entry| entry.key == "from")
        && let Value::Text(name) = &from.value.value
        && !name.contains('/')
    {
        report.add(
            from.line,
            format!("`{name}` isn't a kind, and only a tool with a folder has commands."),
            needs_tool,
        );
        return (None, Vec::new());
    }
    let inputs = fields.take("inputs").map(|node| {
        let declared = read_own_inputs(node, &panel.id, panels, report);
        let (kinds, sources): (Vec<_>, Vec<_>) = declared.into_iter().unzip();
        panel.inputs = sources.into_iter().flatten().collect();
        kinds
    });
    let (settings, values) = fields.take("settings").map(split_values).unzip();
    let title = panel.title.clone().unwrap_or_else(|| panel.id.clone());
    let text = |key: &str, value: &str| Entry {
        key: key.to_owned(),
        line: at,
        value: Node {
            line: at,
            value: Value::Text(value.to_owned()),
        },
    };
    let mut entries = vec![text("kind", "tool"), text("title", &title)];
    let inputs = inputs.map(|kinds| Node {
        line: fields.line_of("inputs"),
        value: Value::Map(kinds),
    });
    let rest = [
        ("inputs", inputs),
        ("selects", fields.take("selects")),
        ("reads", fields.take("reads")),
        ("settings", settings),
        ("query", query),
        ("show", fields.take("show")),
    ];
    for (key, value) in rest {
        if let Some(value) = value {
            entries.push(Entry {
                key: key.to_owned(),
                line: value.line,
                value,
            });
        }
    }
    let node = Node {
        line: at,
        value: Value::Map(entries),
    };
    let tool = tool::read_node(node, None, report);
    (tool, values.unwrap_or_default())
}

/// A panel without code says the `value` of a setting where it declares it. The declaration goes to
/// the tool, and the values are the panel's, so that changing one builds nothing.
fn split_values(mut node: Node) -> (Node, Vec<Entry>) {
    let mut values = Vec::new();
    if let Value::Map(entries) = &mut node.value {
        for entry in entries {
            let Value::Map(fields) = &mut entry.value.value else {
                continue;
            };
            if let Some(at) = fields.iter().position(|field| field.key == "value") {
                let value = fields.remove(at);
                values.push(Entry {
                    key: entry.key.clone(),
                    line: value.line,
                    value: value.value,
                });
            }
        }
    }
    (node, values)
}

/// `settings: { period: 30d }`. A mistake costs only the one value.
fn read_setting_values(node: Node, panel: &mut WorkspacePanel, report: &mut Reporter) {
    let how = "Write it as `settings: { period: 30d }`.";
    let Value::Map(entries) = node.value else {
        report.add(
            node.line,
            "`settings` should give each setting a value.",
            how,
        );
        return;
    };
    for entry in entries.into_iter().take(MOST_TOOL_SETTINGS) {
        read_setting_value(entry, panel, report);
    }
}

fn read_setting_value(entry: Entry, panel: &mut WorkspacePanel, report: &mut Reporter) {
    let Entry { key, line, value } = entry;
    let value = match value.value {
        Value::Text(value) => value,
        Value::Invalid => return,
        _ => {
            let message = format!("The setting `{key}` should be a single value.");
            report.add(line, message, "Write it as plain text, in quotes.");
            return;
        }
    };
    let value = value.trim().to_owned();
    if let Some(why) = check_setting_value(&value) {
        let message = format!("The setting `{key}` {why}.");
        report.add(
            line,
            message,
            "Write it on one line, with plain characters.",
        );
        return;
    }
    panel.setting_lines.insert(key.clone(), line);
    panel.settings.insert(key, value);
}

/// An input of a panel without code says its `kind`, and beside it what it shows. Returns each
/// as the tool has it, and what the file says it shows, if it does.
fn read_own_inputs(
    node: Node,
    panel: &str,
    panels: &mut Panels,
    report: &mut Reporter,
) -> Vec<(Entry, Option<(String, Source)>)> {
    let how = "Write it as `run: { kind: flab/run, follow: runs.run }`.";
    let line = node.line;
    let Value::Map(entries) = node.value else {
        report.add(line, "`inputs` should be fields.", how);
        return Vec::new();
    };
    check_count(&entries, report);
    let mut inputs = Vec::new();
    for Entry { key, line, value } in entries.into_iter().take(MOST_INPUTS) {
        let mut said = match value.value {
            Value::Map(said) => said,
            _ => Vec::new(),
        };
        let kind = said.iter().position(|entry| entry.key == "kind");
        let Some(kind) = kind.map(|at| said.remove(at)) else {
            let message = format!("The input `{key}` doesn't say its `kind`.");
            report.add(line, message, how);
            continue;
        };
        let kind = Entry {
            key: key.clone(),
            line: kind.line,
            value: kind.value,
        };
        // `follow: none` says that it shows nothing.
        let is_none = matches!(&said[..], [entry] if entry.key == "follow"
            && matches!(&entry.value.value, Value::Text(text) if text == "none"));
        let source = if is_none {
            Some(Source::None)
        } else if said.is_empty() {
            None
        } else {
            let value = Node {
                line,
                value: Value::Map(said),
            };
            Some(read_source(value, &key, report))
        };
        if matches!(source, Some(Source::Follow { .. })) {
            panels.follows.push((panel.to_owned(), key.clone(), line));
        }
        inputs.push((kind, source.map(|source| (key, source))));
    }
    inputs
}

fn take_id(id: String, line: usize, panels: &mut Panels, report: &mut Reporter) -> Option<String> {
    if id == ITSELF {
        report.add(
            line,
            "`workspace` stands for the workspace itself, so no panel can have this id.",
            "Choose another id.",
        );
        return None;
    }
    let mut problems = Reporter::new(Path::new(""));
    check_name(&id, line, "an id", &mut problems);
    if let Some(problem) = problems.finish().pop() {
        report.add(line, problem.message, problem.fix);
        return None;
    }
    if panels.ids.contains(&id) {
        report.add(
            line,
            format!("There is another panel `{id}`, and only that one is followed."),
            "Give each panel its own id.",
        );
        return None;
    }
    panels.ids.push(id.clone());
    Some(id)
}

fn read_tool_name(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let name = text(node, "`tool`", report)?;
    let is_name = name.split_once('/').is_some_and(|(owner, folder)| {
        let folder_is_name = folder
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        ["flab", "local"].contains(&owner) && !folder.is_empty() && folder_is_name
    });
    if !is_name && !is_added_name(&name) {
        report.add(
            line,
            format!("`{name}` can't be the name of a tool."),
            "Write `flab/…` for one of Flab's, `local/…` for one in `tools/`, or the author and the \
             name for one of somebody else, such as `acme/tasks`.",
        );
        return None;
    }
    Some(name)
}

fn read_inputs(
    node: Node,
    panel: &str,
    panels: &mut Panels,
    report: &mut Reporter,
) -> Vec<(String, Source)> {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                "`inputs` should be fields.",
                "Write them as `inputs: { run: { follow: runs.run } }`.",
            );
            return Vec::new();
        }
    };
    check_count(&entries, report);
    entries
        .into_iter()
        .take(MOST_INPUTS)
        .map(|entry| {
            let line = entry.line;
            let source = read_source(entry.value, &entry.key, report);
            if matches!(source, Source::Follow { .. }) {
                panels
                    .follows
                    .push((panel.to_owned(), entry.key.clone(), line));
            }
            (entry.key, source)
        })
        .collect()
}

fn check_count(inputs: &[Entry], report: &mut Reporter) {
    if let Some(first) = inputs.get(MOST_INPUTS) {
        report.add(
            first.line,
            format!("A panel has at most {MOST_INPUTS} inputs, and the rest are left out."),
            "Remove the others.",
        );
    }
}

fn read_source(node: Node, input: &str, report: &mut Reporter) -> Source {
    let line = node.line;
    let how = "Write `{ follow: panel.name }`, `{ pin: id }` or `none`.";
    let broken = |report: &mut Reporter, why: String| {
        report.add(line, why.clone(), how);
        Source::Broken { why }
    };
    if let Value::Text(text) = &node.value {
        return match text.as_str() {
            "none" => Source::None,
            _ => broken(report, format!("`{input}` can't be `{text}`.")),
        };
    }
    let known = ["follow", "pin", "connection"];
    let owner = format!("the input `{input}`");
    let Some(mut fields) = Fields::read(node, line, owner, &known, report) else {
        return Source::Broken {
            why: format!("`{input}` isn't written as Flab reads it."),
        };
    };
    let mut value = |name: &str, report: &mut Reporter| {
        let node = fields.take(name)?;
        text(node, &format!("`{name}`"), report)
    };
    let follow = value("follow", report);
    let pin = value("pin", report);
    let connection = value("connection", report);
    match (follow, pin) {
        (Some(follow), None) => match follow.split_once('.') {
            Some((ITSELF, "product")) => Source::Product,
            Some((ITSELF, "repository")) => Source::Repository,
            Some((panel, name)) if !panel.is_empty() && !name.is_empty() && panel != ITSELF => {
                Source::Follow {
                    panel: panel.to_owned(),
                    name: name.to_owned(),
                }
            }
            _ => broken(
                report,
                format!("`{input}` follows `{follow}`, which isn't a panel and a name."),
            ),
        },
        (None, Some(id)) => Source::Pin { id, connection },
        _ => broken(report, format!("`{input}` needs `follow` or `pin`.")),
    }
}

/// An input that follows no panel, or would wait for itself, shows nothing.
fn check_follows(
    workspace: &mut Workspace,
    lines: &[(String, String, usize)],
    report: &mut Reporter,
) {
    let lines: HashMap<_, _> = lines
        .iter()
        .map(|(panel, input, line)| ((panel.as_str(), input.as_str()), *line))
        .collect();
    let mut follows: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for panel in workspace.panels() {
        let on = panel.inputs.iter().filter_map(|(_, source)| match source {
            Source::Follow { panel: on, .. } => Some(on.clone()),
            _ => None,
        });
        follows.insert(panel.id.clone(), on.collect());
    }
    // For each panel, those that it follows, also by way of others.
    let reached: BTreeMap<&str, BTreeSet<&str>> = follows
        .keys()
        .map(|id| {
            let mut seen = BTreeSet::new();
            let mut next = vec![id.as_str()];
            while let Some(now) = next.pop() {
                if seen.insert(now) {
                    next.extend(follows.get(now).into_iter().flatten().map(String::as_str));
                }
            }
            (id.as_str(), seen)
        })
        .collect();
    let mut all = Vec::new();
    walk_mut(&mut workspace.columns, &mut all);
    {
        for panel in all {
            let id = panel.id.clone();
            for (input, source) in &mut panel.inputs {
                let Source::Follow { panel: on, .. } = source else {
                    continue;
                };
                let why = match reached.get(on.as_str()) {
                    None => format!("`{input}` follows `{on}`, which isn't a panel here."),
                    Some(reached) if reached.contains(id.as_str()) => {
                        format!("`{input}` follows `{on}`, which goes round in a circle.")
                    }
                    Some(_) => continue,
                };
                let line = lines.get(&(id.as_str(), input.as_str()));
                let line = line.copied().unwrap_or(1);
                report.add(line, why.clone(), "Follow another panel, or none.");
                *source = Source::Broken { why };
            }
        }
    }
}
