use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::query;
use crate::{
    adds::{self, Action, Kind},
    command::{Command, read_commands},
    fields::{Fields, check_name, read_file, text},
    problem::{Problem, Reporter},
    query::{Around, Panel, Show, read_panel},
    setting::{ToolSetting, read_tool_settings},
    yaml::{self, Entry, Node, Value},
};

/// The file that describes a tool.
pub const TOOL_FILE: &str = "extension.yaml";
const LONGEST_TITLE: usize = 60;
/// Room for one or two sentences on what to choose.
pub(crate) const LONGEST_ADVICE: usize = 300;
pub(crate) const LONGEST_NAME: usize = 50;

/// Flab's own kinds. Extensions can add more, see [`crate::Registry`]. The same ones as in `ui/tool/src/model.ts`.
pub const KINDS: [&str; 12] = [
    "flab/automation",
    "flab/connection",
    "flab/conversation",
    "flab/day",
    "flab/evidence",
    "flab/factory",
    "flab/note",
    "flab/product",
    "flab/run",
    "flab/stage",
    "flab/ticket",
    "flab/work",
];
/// What an input of a tool holds for a repository. Its id is the address.
pub const REPOSITORY: &str = "flab/repository";
/// The kind that a person can talk in.
const TALK: &str = "flab/conversation";
/// Flab's own actions. The same ones as in `ui/tool/src/model.ts`.
pub const REQUESTS: [&str; 23] = [
    // The page does this one: it opens a form of its own for a pull request.
    "flab/branch.check",
    // The page does these two: only a person can go back, or on in a second conversation.
    "flab/conversation.aside",
    "flab/conversation.back",
    // The page does this one: it puts a text into the field below a tool that `talks`.
    "flab/conversation.comment",
    "flab/conversation.draft",
    // The page does these as well: it opens a form of its own.
    "flab/conversation.start",
    // The page does this one too, as the person.
    "flab/conversation.stop_agent",
    "flab/factory.draft",
    "flab/factory.save",
    "flab/note.confirm",
    "flab/note.edit",
    // The page does this one: its form for a new panel, begun with what a tool shows.
    "flab/panel.make",
    "flab/run.answer",
    "flab/run.cancel",
    "flab/run.resume",
    "flab/run.start",
    "flab/work.attach",
    "flab/work.change",
    "flab/work.close",
    "flab/work.create",
    "flab/work.link",
    "flab/work.notes",
    "flab/work.reopen",
];

pub(crate) const FIELDS: [&str; 17] = [
    "kind", "title", "wide", "inputs", "talks", "selects", "reads", "writes", "requests", "kinds",
    "actions", "events", "listens", "commands", "query", "show", "settings",
];
/// The page keeps what a tool reads for each of these, so nobody can have any number of them.
const MOST_THINGS: usize = 20;
/// Of everything else that a tool lists. A person has to be able to read it before they say yes.
const MOST_OTHERS: usize = 50;
/// Fields that only code can use. A panel has none.
const ONLY_CODE: [&str; 6] = ["talks", "reads", "writes", "requests", "events", "listens"];
/// The files that a tool's code can be in.
const CODE: [&str; 2] = ["main.ts", "dist/index.html"];
/// Kinds of extensions that are planned.
const LATER_KINDS: [&str; 3] = ["engine", "checker", "theme"];

/// What a tool says about itself: a validated `extension.yaml`. It is all that the tool may do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tool {
    /// One line for people.
    pub title: String,
    /// Whether it needs room next to others, such as a board. A tool that selects something is as
    /// narrow as a list without it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wide: bool,
    /// What it follows, by name, each with its kind.
    pub inputs: Vec<(String, String)>,
    /// What can be set, by name. A tool sees only the values of these.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<(String, ToolSetting)>,
    /// The input with the conversation that a person talks in below this tool. The page shows what
    /// that needs, and the tool can't reach any of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub talks: Option<String>,
    /// What other tools can follow, by name, each with its kind.
    pub selects: Vec<(String, String)>,
    /// The kinds it may read. With code, also those that it follows or writes.
    pub reads: Vec<String>,
    /// The kinds it may create, change and remove. Never Flab's own.
    pub writes: Vec<String>,
    /// The actions it may ask for.
    pub requests: Vec<String>,
    /// The kinds it adds to Flab.
    pub kinds: Vec<Kind>,
    /// The actions it adds to Flab.
    pub actions: Vec<Action>,
    /// The events it may publish.
    pub events: Vec<String>,
    /// The events of others that it hears.
    pub listens: Vec<String>,
    /// The commands it may run, by name.
    #[serde(default)]
    pub commands: Vec<(String, Command)>,
    /// What it asks for and shows, if it has no code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<Panel>,
}

impl Tool {
    /// Reads the tool in `folder`. On failure, returns every mistake found.
    pub fn load(folder: &Path) -> Result<Self, Vec<Problem>> {
        let file = folder.join(TOOL_FILE);
        let mut report = Reporter::new(&file);
        // A message can repeat what is in the file, so it has to be one of the tool's own.
        let real = folder.canonicalize().ok().zip(file.canonicalize().ok());
        if real.is_some_and(|(folder, file)| !file.starts_with(folder)) {
            report.add_unreadable(
                "This is a link that leads out of the tool's folder.",
                "Copy the file instead.",
            );
            return finished(None, report);
        }
        let text = read_file(&file, &mut report);
        let tool = text.and_then(|text| read_tool(&text, Some(folder), &mut report));
        finished(tool, report)
    }

    /// Reads the text of an `extension.yaml`, without looking for the files of its commands. `file`
    /// is only for messages.
    pub fn parse(text: &str, file: &Path) -> Result<Self, Vec<Problem>> {
        let mut report = Reporter::new(file);
        let tool = read_tool(text, None, &mut report);
        finished(tool, report)
    }
}

/// Why this can't be the name of a tool's folder, if it can't.
pub fn check_tool_name(name: &str, folder: &Path) -> Option<Problem> {
    let mut report = Reporter::new(folder);
    check_name(name, 0, "the name of a tool", &mut report);
    let mut problem = report.finish().pop();
    if problem.is_none() && name.len() > LONGEST_NAME {
        problem = Some(Problem {
            file: folder.to_owned(),
            line: None,
            message: format!("The name of this folder is longer than {LONGEST_NAME} characters."),
            fix: "Give it a shorter name.".to_owned(),
        });
    }
    problem.map(|problem| Problem {
        line: None,
        fix: problem
            .fix
            .replacen("Use only", "Rename the folder. Use only", 1),
        ..problem
    })
}

fn finished(tool: Option<Tool>, report: Reporter) -> Result<Tool, Vec<Problem>> {
    let problems = report.finish();
    match tool {
        Some(tool) if problems.is_empty() => Ok(tool),
        _ => {
            debug_assert!(!problems.is_empty(), "failed without saying why");
            Err(problems)
        }
    }
}

fn read_tool(content: &str, folder: Option<&Path>, report: &mut Reporter) -> Option<Tool> {
    let node = yaml::parse(content, 1, report)?;
    read_node(node, folder, report)
}

pub(crate) fn read_node(
    mut node: Node,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> Option<Tool> {
    let is_tool = take_what_does_not_work(&mut node, report);
    let mut fields = Fields::read(node, 1, "a tool", &FIELDS, report)?;
    if is_tool {
        let kind = fields.require("kind", "kind: tool", report);
        kind.and_then(|node| read_kind(node, report));
    }
    check_counts(&fields, report);
    let title = fields.require("title", "title: Cost by factory", report);
    let title = title.and_then(|node| read_title(node, report));
    let wide = fields.take("wide");
    let wide = wide.map(|node| adds::read_yes_or_no(node, "`wide`", report));
    let mut named = |field: &str, example: &str, report: &mut Reporter| {
        let node = fields.take(field);
        node.map(|node| read_named(node, field, example, report))
            .unwrap_or_default()
    };
    let inputs = named("inputs", "{ run: flab/run }", report);
    let selects = named("selects", "{ run: flab/run }", report);
    let settings = fields.take("settings");
    let settings = settings.map(|node| read_tool_settings(node, report));
    let settings = settings.unwrap_or_default();
    let panel = read_parts_of_panel(&mut fields, folder, report);
    let talks = fields.take("talks");
    let talks = talks.and_then(|node| read_talks(node, &inputs, report));
    let mut list = |field: &str| fields.take(field);
    let reads = list("reads").map(|node| adds::read_kind_names(node, "reads", report));
    let writes = list("writes").map(|node| adds::read_writes(node, report));
    let requests = list("requests").map(|node| adds::read_requests(node, report));
    let kinds = list("kinds").map(|node| adds::read_kinds(node, report));
    let events = list("events").map(|node| adds::read_events(node, "events", report));
    let listens = list("listens").map(|node| adds::read_events(node, "listens", report));
    let commands = list("commands");
    // Also those with a mistake, so that nothing else is said about them.
    let named = commands.as_ref().map(adds::keys).unwrap_or_default();
    let commands = commands.map(|node| read_commands(node, folder, report));
    let commands = commands.unwrap_or_default();
    let following: Vec<_> = commands
        .iter()
        .filter(|(_, command)| command.follows)
        .map(|(name, _)| name.as_str())
        .collect();
    let actions = list("actions").map(|node| adds::read_actions(node, &named, &following, report));
    let around = Around {
        inputs: &inputs,
        selects: &selects,
        commands: &commands,
        command_names: &named,
        settings: &settings,
    };
    let panel = panel.and_then(|(query, show)| {
        read_panel(query, show, &around, |field| fields.line_of(field), report)
    });
    let mut reads = reads.unwrap_or_default();
    if let Some(panel) = &panel {
        check_reads_of_panel(panel, &reads, |field| fields.line_of(field), report);
    }
    // A panel reads what it asks for, and nothing else. Code has to look at what it follows and what
    // it saves, so it doesn't have to say that again.
    let known: Vec<_> = match &panel {
        Some(panel) if panel.query.is_kept() => vec![&panel.query.from],
        Some(_) => Vec::new(),
        None => {
            let follows = inputs.iter().map(|(_, kind)| kind);
            follows.chain(writes.iter().flatten()).collect()
        }
    };
    for kind in known {
        if !reads.contains(kind) {
            reads.push(kind.clone());
        }
    }
    let mut requests = requests.unwrap_or_default();
    // Each row or card of a panel of tickets can be made a work item, and a pull request can be
    // checked here. Flab asks first, or opens its own form.
    if panel.as_ref().is_some_and(shows_tickets) {
        requests.push("flab/work.create".to_owned());
        requests.push("flab/branch.check".to_owned());
    }
    let is_board = |panel: &Panel| matches!(panel.show, Show::Board(_));
    let wide = wide.unwrap_or_else(|| panel.as_ref().is_some_and(is_board));
    Some(Tool {
        title: title?,
        wide,
        inputs,
        settings,
        talks,
        selects,
        reads,
        writes: writes.unwrap_or_default(),
        requests,
        kinds: kinds.unwrap_or_default(),
        actions: actions.unwrap_or_default(),
        events: events.unwrap_or_default(),
        listens: listens.unwrap_or_default(),
        commands,
        panel,
    })
}

/// Whatever a tool lists here, the page or a person has to do something for each.
fn check_counts(fields: &Fields, report: &mut Reporter) {
    let most = |field| match field {
        "inputs" | "selects" => (
            MOST_THINGS,
            "Remove some. To show many things, read them with one list or query.",
        ),
        _ => (
            MOST_OTHERS,
            "Remove some, or make more than one tool of this one.",
        ),
    };
    for field in FIELDS
        .into_iter()
        .filter(|name| !["query", "show"].contains(name))
    {
        let ((most, fix), count) = (most(field), fields.count(field));
        if count > most {
            let message = format!("`{field}` has {count} entries. A tool can have {most} there.");
            report.add(fields.line_of(field), message, fix);
        }
    }
}

fn shows_tickets(panel: &Panel) -> bool {
    panel.query.from == "flab/ticket"
        && !panel.query.has_results()
        && matches!(panel.show, Show::List(_) | Show::Board(_))
}

/// A panel reads what `from` says. Only the notes on the work item made from a ticket are of another
/// kind, so it has to say that it reads them.
fn check_reads_of_panel(
    panel: &Panel,
    reads: &[String],
    line_of: impl Fn(&str) -> usize,
    report: &mut Reporter,
) {
    let of_ticket = panel.query.from == "flab/ticket";
    if reads.iter().any(|kind| !of_ticket || kind != "flab/work") {
        report.add(
            line_of("reads"),
            "`reads` is only for a tool with code, and this is a panel.",
            "Remove it. A panel reads what `from` says.",
        );
        return;
    }
    if of_ticket
        && reads.is_empty()
        && let Some((place, field)) = panel.note_named()
    {
        report.add_or(
            line_of(place),
            (
                format!(
                    "`{field}` is from your work item, and this panel doesn't read work items."
                ),
                "Add the line `reads: [flab/work]`.",
            ),
            (
                format!("“{field}” comes from your work items, which this panel doesn't read yet."),
                query::READ_WORK_FIX,
            ),
        );
    }
}

/// Takes the query and the block of a panel, if this is one. Reports what doesn't go together with
/// them.
fn read_parts_of_panel(
    fields: &mut Fields,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> Option<(Node, Node)> {
    let (query, show) = (fields.take("query"), fields.take("show"));
    if query.is_none() && show.is_none() {
        return None;
    }
    let (has, needs, example) = match (&query, &show) {
        (Some(_), None) => ("query", "show", "show: bars"),
        (None, _) => ("show", "query", "query: { from: flab/run, group: factory }"),
        _ => ("query", "", ""),
    };
    if !needs.is_empty() {
        report.add(
            fields.line_of(has),
            format!("A tool with `{has}` needs `{needs}` too."),
            format!("Add it, for example `{example}`."),
        );
    }
    for field in ONLY_CODE {
        // A panel of tickets says `reads: [flab/work]`, which is checked with its query.
        if field == "reads" || !fields.has(field) {
            continue;
        }
        let message = format!("`{field}` is only for a tool with code, and this is a panel.");
        report.add(
            fields.line_of(field),
            message,
            "Remove it, or write the tool with code.",
        );
        // Nothing else is said about it.
        fields.take(field);
    }
    let code = folder.and_then(|folder| CODE.iter().find(|file| folder.join(file).exists()));
    if let Some(code) = code {
        report.add(
            fields.line_of(has),
            format!("This is a panel, but the folder also has a `{code}`."),
            format!("Remove `query` and `show` to use the code, or remove `{code}`."),
        );
    }
    query.zip(show)
}

/// Reports what doesn't work here, and takes it out so that nothing else is said about it. Returns
/// whether this can still be a tool.
fn take_what_does_not_work(node: &mut Node, report: &mut Reporter) -> bool {
    let Value::Map(entries) = &mut node.value else {
        return true;
    };
    let mut is_tool = true;
    entries.retain(|Entry { key, line, value }| {
        if key == "name" {
            report.add(
                *line,
                "A tool has no `name` here.",
                "Remove it. The name of the folder is the name of the tool.",
            );
            return false;
        }
        if key == "kind"
            && let Value::Text(kind) = &value.value
            && kind == "connector"
        {
            report.add(
                *line,
                "A connector isn't a tool.",
                "Move its folder to `connectors/` in your Flab repository.",
            );
            is_tool = false;
            return false;
        }
        if key == "kind"
            && let Value::Text(kind) = &value.value
            && LATER_KINDS.contains(&kind.as_str())
        {
            report.add(
                *line,
                format!("Flab can't load an extension of kind `{kind}` yet."),
                "Only `kind: tool` works for now.",
            );
            is_tool = false;
            return false;
        }
        true
    });
    is_tool
}

/// An input can also be the repository that the person chose. It isn't a kind of things that a
/// tool could read.
fn input_kind(kind: &str, field: &str, line: usize, report: &mut Reporter) -> Option<String> {
    if field == "inputs" && kind == REPOSITORY {
        return Some(kind.to_owned());
    }
    adds::read_kind_name(kind, line, report)
}

fn read_kind(node: Node, report: &mut Reporter) -> Option<()> {
    let line = node.line;
    let kind = text(node, "`kind`", report)?;
    if kind != "tool" {
        let message = format!("`{kind}` isn't a kind of extension.");
        report.add(line, message, "Write `kind: tool`.");
    }
    Some(())
}

pub(crate) fn read_title(node: Node, report: &mut Reporter) -> Option<String> {
    read_shown(node, "`title`", LONGEST_TITLE, report)
}

/// What to choose and why, beside a setting.
pub(crate) fn read_advice(node: Node, report: &mut Reporter) -> Option<String> {
    read_shown(node, "`advice`", LONGEST_ADVICE, report)
}

/// A text that Flab shows as it is: one line, plain and not too long.
fn read_shown(node: Node, what: &str, longest: usize, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let title = text(node, what, report)?;
    let title = title.trim();
    if title.contains(hides_text) {
        report.add(
            line,
            format!("{what} has a line break or a character that nobody can see."),
            "Write it on one line, with plain characters.",
        );
    }
    let length = title.chars().count();
    if length > longest {
        report.add(
            line,
            format!("{what} has {length} characters."),
            format!("Use at most {longest}."),
        );
    }
    Some(title.to_owned())
}

/// Characters that break a line, or that change how other text looks without being seen.
pub fn hides_text(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// The same, and every other character that draws nothing, for text of others that a person agrees to.
/// As in `ui/tool/src/visibly.ts`.
pub fn is_unseen(c: char) -> bool {
    let blank = matches!(c, '\u{34f}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}');
    blank || hides_text(c)
}

/// Reads the name of the input that the person talks in.
fn read_talks(node: Node, inputs: &[(String, String)], report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let name = text(node, "`talks`", report)?;
    if inputs
        .iter()
        .any(|(input, kind)| *input == name && kind == TALK)
    {
        return Some(name);
    }
    report.add(
        line,
        format!("`talks` names `{name}`, and that isn't an input with a conversation."),
        format!(
            "Add it to the inputs, for example `inputs: {{ conversation: {TALK} }}` and `talks: \
             conversation`."
        ),
    );
    None
}

/// Reads names with a kind each, such as `{ run: flab/run }`.
fn read_named(
    node: Node,
    field: &str,
    example: &str,
    report: &mut Reporter,
) -> Vec<(String, String)> {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                format!("`{field}` should give each name a kind."),
                format!("Write it as `{field}: {example}`."),
            );
            return Vec::new();
        }
    };
    let mut named = Vec::new();
    for Entry { key, line, value } in entries {
        check_name(&key, line, &format!("a name in `{field}`"), report);
        let what = format!("The kind of `{key}`");
        if let Some(kind) = text(value, &what, report)
            && let Some(kind) = input_kind(&kind, field, line, report)
        {
            named.push((key, kind));
        }
    }
    named
}
