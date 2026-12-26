//! What a tool adds to Flab for all others: kinds, actions on them and events. See
//! `docs/decisions/0017`.
//!
//! Every name has an owner in front, such as `acme/migration`. `flab/` is for Flab alone.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{
    fields::{Fields, check_name, text, texts},
    problem::{Problem, Reporter, closest, quoted, suggest},
    tool::{KINDS, REQUESTS, Tool, read_title},
    yaml::{Entry, Node, Value},
};

const FLAB: &str = "flab/";
const LONGEST_NAME: usize = 100;

/// A kind of thing that a tool adds, and how to show one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kind {
    /// Such as `acme/migration`.
    pub name: String,
    pub title: String,
    /// The fields that a list shows. The first one is the name of the thing.
    pub row: Vec<String>,
    /// The folder of the tool that shows one in full.
    pub page: Option<String>,
}

/// Something that can be done to a kind of thing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Action {
    /// Such as `acme/migration.undo`.
    pub name: String,
    pub title: String,
    /// The kind it is for. It can be someone else's.
    pub on: String,
    /// The name of one of the tool's commands.
    pub run: String,
    /// Whether a person always has to agree first.
    pub confirm: bool,
}

/// What a tool added, and the full name of that tool, such as `local/pods`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Added<T> {
    #[serde(flatten)]
    pub what: T,
    pub from: String,
}

/// What all tools together add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Registry {
    /// `page` is the full name of a tool here.
    pub kinds: Vec<Added<Kind>>,
    pub actions: Vec<Added<Action>>,
}

/// A tool as the registry sees it.
pub struct Installed<'a> {
    /// Such as `local/pods`.
    pub name: String,
    /// For messages.
    pub file: PathBuf,
    /// Missing if it's there, but can't be read.
    pub tool: Option<&'a Tool>,
}

impl Registry {
    /// Puts together what the tools add. If two describe the same name in different ways, the first one
    /// by name counts, so that it doesn't depend on which was there earlier. The person's own come
    /// first, and then an author's own names, such as `acme/pod` of `acme/tasks`. Somebody else could
    /// take their place otherwise.
    pub fn new(tools: &[Installed]) -> (Self, Vec<Problem>) {
        let mut tools: Vec<_> = tools.iter().collect();
        let is_others = |tool: &Installed| !tool.name.starts_with("local/");
        tools.sort_by(|a, b| (is_others(a), &a.name).cmp(&(is_others(b), &b.name)));
        let mut registry = Self::default();
        let mut problems = Vec::new();
        let owner = |name: &str| {
            name.split('/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase()
        };
        let turns = [true, false].into_iter();
        for (is_first, tool_named) in turns.flat_map(|turn| tools.iter().map(move |it| (turn, it)))
        {
            let Installed { name, file, tool } = tool_named;
            let has_turn = |thing: &str| {
                let is_own = !is_others(tool_named) || owner(thing) == owner(name);
                is_own == is_first
            };
            let mut problem = |message: String, fix: String| {
                problems.push(Problem {
                    file: file.clone(),
                    line: None,
                    message,
                    fix,
                });
            };
            let kinds = tool.iter().flat_map(|tool| &tool.kinds);
            for kind in kinds.filter(|kind| has_turn(&kind.name)) {
                let mut kind = kind.clone();
                if let Some(page) = &mut kind.page {
                    let folder = std::mem::take(page);
                    // The other tools of `acme/tasks.board` are called `acme/tasks.…`.
                    *page = match name.split_once('/') {
                        Some((owner, rest)) if is_others(tool_named) => {
                            let extension = rest.split('.').next().unwrap_or_default();
                            format!("{owner}/{extension}.{folder}")
                        }
                        _ => format!("local/{folder}"),
                    };
                    let shows = |tool: &Tool| tool.inputs.iter().any(|(_, of)| *of == kind.name);
                    let found = tools.iter().find(|tool| tool.name == *page);
                    // One that can't be read has a problem of its own.
                    if found.is_none_or(|found| found.tool.is_some_and(|tool| !shows(tool))) {
                        problem(
                            format!(
                                "There is no tool `{folder}` that can show a `{}`, so its page is \
                                 a plain table.",
                                kind.name
                            ),
                            format!("Give that tool an input of the kind `{}`.", kind.name),
                        );
                        kind.page = None;
                    }
                }
                let same = |other: &&Added<Kind>| other.what.name == kind.name;
                match registry.kinds.iter().find(same) {
                    None => registry.kinds.push(Added {
                        what: kind,
                        from: name.clone(),
                    }),
                    Some(first) if first.what == kind => {}
                    Some(first) => {
                        let (message, fix) = twice("kind", &kind.name, &first.from);
                        problem(message, fix);
                    }
                }
            }
            let actions = tool.iter().flat_map(|tool| &tool.actions);
            for action in actions.filter(|action| has_turn(&action.name)) {
                let same = |other: &&Added<Action>| other.what.name == action.name;
                match registry.actions.iter().find(same) {
                    None => registry.actions.push(Added {
                        what: action.clone(),
                        from: name.clone(),
                    }),
                    Some(first) => {
                        let (message, fix) = twice("action", &action.name, &first.from);
                        problem(message, fix);
                    }
                }
            }
        }
        (registry, problems)
    }

    pub fn action(&self, name: &str) -> Option<&Added<Action>> {
        self.actions.iter().find(|action| action.what.name == name)
    }
}

fn twice(what: &str, name: &str, first: &str) -> (String, String) {
    (
        format!("The tool `{first}` already describes the {what} `{name}`, and only that counts."),
        "Remove one of them, or give it a name of your own.".to_owned(),
    )
}

/// Whether this can name a kind that an extension adds, such as `acme/migration`.
pub fn is_added_kind(name: &str) -> bool {
    let mut parts = name.split('/');
    let (owner, thing, more) = (parts.next(), parts.next(), parts.next());
    let is_word = |word: Option<&str>| {
        word.is_some_and(|word| {
            word.starts_with(|c: char| c.is_ascii_alphanumeric())
                && word
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
    };
    name.len() <= LONGEST_NAME
        && is_word(owner)
        && is_word(thing)
        && more.is_none()
        && !name.to_ascii_lowercase().starts_with(FLAB)
}

/// Whether an extension can publish an event with this name, such as `acme/run.checked`.
pub fn is_event_name(name: &str) -> bool {
    split_verb(name).is_some()
}

/// The kind in front of the name of an action or an event, if an extension could have added it.
fn split_verb(name: &str) -> Option<(&str, &str)> {
    let (kind, verb) = name.split_once('.')?;
    // The same letters are allowed, so this is the same check.
    let is_verb = is_added_kind(&format!("x/{verb}"));
    (is_added_kind(kind) && is_verb).then_some((kind, verb))
}

/// Reads the name of a kind: one of Flab's, or one that some extension adds. That one may not be here,
/// because tools don't depend on each other.
pub(crate) fn read_kind_name(name: &str, line: usize, report: &mut Reporter) -> Option<String> {
    if KINDS.contains(&name) {
        return Some(name.to_owned());
    }
    let message = format!("There is no kind `{name}`.");
    let (owner, thing) = name.split_once('/').unwrap_or(("flab", name));
    let of_flab = format!("{FLAB}{thing}");
    // `flba/run` is a kind of nobody.
    let meant_flab = closest(owner, &["flab"]).is_some();
    // All of Flab's kinds have its owner, which says nothing about which one was meant.
    let things = KINDS.map(|kind| kind.strip_prefix(FLAB).unwrap_or(kind));
    if meant_flab && closest(thing, &things).is_some() {
        report.add(line, message, suggest(&of_flab, &KINDS));
        return None;
    }
    if is_added_kind(name) {
        return Some(name.to_owned());
    }
    report.add(
        line,
        message,
        format!(
            "Flab has {}. One that a tool adds has an owner in front, such as `acme/migration`.",
            quoted(&KINDS)
        ),
    );
    None
}

/// Reads a list of kinds.
pub(crate) fn read_kind_names(node: Node, field: &str, report: &mut Reporter) -> Vec<String> {
    let listed = texts(node, &format!("`{field}`"), report);
    let named = listed
        .into_iter()
        .filter_map(|(name, line)| read_kind_name(&name, line, report));
    named.collect()
}

/// Reads a list of kinds that can be written. Flab's own have their own actions.
pub(crate) fn read_writes(node: Node, report: &mut Reporter) -> Vec<String> {
    let mut writes = Vec::new();
    for (name, line) in texts(node, "`writes`", report) {
        if KINDS.contains(&name.as_str()) {
            report.add(
                line,
                format!("A tool can't write `{name}`."),
                "Remove it. What a tool may do to Flab's own things is in `requests`.",
            );
        } else {
            writes.extend(read_kind_name(&name, line, report));
        }
    }
    writes
}

/// Reads what a tool may ask for: Flab's own actions, and those that some extension adds.
pub(crate) fn read_requests(node: Node, report: &mut Reporter) -> Vec<String> {
    let mut requests = Vec::new();
    for (name, line) in texts(node, "`requests`", report) {
        if REQUESTS.contains(&name.as_str()) || split_verb(&name).is_some() {
            requests.push(name);
            continue;
        }
        let message = format!("There is nothing to ask for that is called `{name}`.");
        let full = format!("{FLAB}{name}");
        let near = [name.as_str(), &full].into_iter();
        let near = near.filter_map(|name| closest(name, &REQUESTS)).next();
        let fix = match near {
            Some(near) => format!("Did you mean `{near}`?"),
            None => format!(
                "Flab has {}. One that a tool adds looks like `acme/migration.undo`.",
                quoted(&REQUESTS)
            ),
        };
        report.add(line, message, fix);
    }
    requests
}

/// Reads `events`, which a tool publishes, or `listens`, which it wants to hear.
pub(crate) fn read_events(node: Node, field: &str, report: &mut Reporter) -> Vec<String> {
    let mut events = Vec::new();
    for (name, line) in texts(node, &format!("`{field}`"), report) {
        if split_verb(&name).is_some() {
            events.push(name);
        } else if name.starts_with(FLAB) {
            let (message, fix) = if field == "events" {
                (
                    format!("Only Flab can publish `{name}`."),
                    "Give it an owner of your own, such as `acme/run.checked`.",
                )
            } else {
                (
                    format!("A tool can't hear `{name}` yet."),
                    "Remove it. `watch` runs again when something that the tool reads changes.",
                )
            };
            report.add(line, message, fix);
        } else {
            report.add(
                line,
                format!("`{name}` can't be the name of an event."),
                "Write the kind it is about and what happened, such as `acme/migration.finished`.",
            );
        }
    }
    events
}

pub(crate) fn read_kinds(node: Node, report: &mut Reporter) -> Vec<Kind> {
    let example = "kinds: { acme/migration: { title: Migration } }";
    let mut kinds = Vec::new();
    for Entry { key, line, value } in entries(node, "kinds", example, report) {
        if !check_added(&key, is_added_kind(&key), "acme/migration", line, report) {
            continue;
        }
        let owner = format!("the kind `{key}`");
        let Some(mut fields) = Fields::read(value, line, owner, &["title", "row", "page"], report)
        else {
            continue;
        };
        let title = fields.require("title", "title: Migration", report);
        let title = title.and_then(|node| read_title(node, report));
        let row = fields.take("row");
        let row = row.map(|node| texts(node, "`row`", report));
        let page = fields.take("page");
        let page = page.and_then(|node| {
            let line = node.line;
            let page = text(node, "`page`", report)?;
            check_name(&page, line, "the name of a tool", report);
            Some(page)
        });
        kinds.extend(title.map(|title| Kind {
            name: key,
            title,
            row: row.into_iter().flatten().map(|(field, _)| field).collect(),
            page,
        }));
    }
    kinds
}

/// `commands` are the names of those that the tool has. An action can't wait for the end of one in
/// `following`.
pub(crate) fn read_actions(
    node: Node,
    commands: &[String],
    following: &[&str],
    report: &mut Reporter,
) -> Vec<Action> {
    let example = "actions: { acme/migration.undo: { title: Undo, run: undo } }";
    let mut actions = Vec::new();
    for Entry { key, line, value } in entries(node, "actions", example, report) {
        let split = split_verb(&key);
        if !check_added(&key, split.is_some(), "acme/migration.undo", line, report) {
            continue;
        }
        let owner = format!("the action `{key}`");
        let known = ["title", "on", "run", "confirm"];
        let Some(mut fields) = Fields::read(value, line, owner, &known, report) else {
            continue;
        };
        let title = fields.require("title", "title: Undo", report);
        let title = title.and_then(|node| read_title(node, report));
        let on = match fields.take("on") {
            Some(node) => {
                let line = node.line;
                text(node, "`on`", report).and_then(|kind| read_kind_name(&kind, line, report))
            }
            None => split.map(|(kind, _)| kind.to_owned()),
        };
        let run = fields.require("run", "run: undo", report);
        let run = run.and_then(|node| {
            let line = node.line;
            let run = text(node, "`run`", report)?;
            if !commands.contains(&run) {
                let known: Vec<_> = commands.iter().map(String::as_str).collect();
                let fix = match closest(&run, &known) {
                    Some(near) => format!("Did you mean `{near}`?"),
                    None => format!("Add `{run}` under `commands`."),
                };
                let message = format!("This tool has no command `{run}`.");
                report.add(line, message, fix);
            } else if following.contains(&run.as_str()) {
                report.add(
                    line,
                    format!("`{run}` follows its output, so an action would never be done."),
                    "Use a command that ends by itself.",
                );
            }
            Some(run)
        });
        let confirm = fields.take("confirm");
        let confirm = confirm.map(|node| read_yes_or_no(node, "`confirm`", report));
        if let (Some(title), Some(on), Some(run)) = (title, on, run) {
            actions.push(Action {
                name: key,
                title,
                on,
                run,
                confirm: confirm.unwrap_or_default(),
            });
        }
    }
    actions
}

/// Anything but a clear yes or no is a mistake.
pub(crate) fn read_yes_or_no(node: Node, what: &str, report: &mut Reporter) -> bool {
    let line = node.line;
    match text(node, what, report).as_deref() {
        Some("true") => true,
        Some("false") | None => false,
        Some(_) => {
            report.add(
                line,
                format!("{what} should be `true` or `false`."),
                "Write one of them, without quotes.",
            );
            false
        }
    }
}

fn check_added(key: &str, valid: bool, example: &str, line: usize, report: &mut Reporter) -> bool {
    if key.starts_with(FLAB) {
        report.add(
            line,
            format!("`{key}` starts with `flab/`, which is for Flab alone."),
            format!("Give it an owner of your own, such as `{example}`."),
        );
        return false;
    }
    if !valid {
        report.add(
            line,
            format!("`{key}` can't be used as a name here."),
            format!(
                "Put an owner in front, such as `{example}`. Use only letters, digits, `-` and `_`."
            ),
        );
    }
    valid
}

/// The names in a map.
pub(crate) fn keys(node: &Node) -> Vec<String> {
    match &node.value {
        Value::Map(entries) => entries.iter().map(|entry| entry.key.clone()).collect(),
        _ => Vec::new(),
    }
}

fn entries(node: Node, field: &str, example: &str, report: &mut Reporter) -> Vec<Entry> {
    match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => Vec::new(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                format!("`{field}` should have a name for each of them."),
                format!("Write it as `{example}`."),
            );
            Vec::new()
        }
    }
}
