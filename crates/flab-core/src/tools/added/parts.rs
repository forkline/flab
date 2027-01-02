//! What is in an extension of somebody else, in words for the person who may add it. Everything here
//! comes from its files, as Flab itself reads them, and nothing from what it says about itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use flab_build::Builder;
use flab_factory::{
    By, Command, Connector, Problem, TOOL_FILE, Tool, WORKSPACES, check_tool_name, code_files,
    is_compiled, is_connector, is_unseen,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::super::hex;

/// A tool, a panel or a connector, and what it can do.
#[derive(Clone, Debug, Default, Serialize)]
pub struct AddedPart {
    /// `tool`, `panel` or `connector`.
    pub kind: &'static str,
    /// Such as `acme/tasks.board`.
    pub name: String,
    pub title: String,
    /// What it gets to see, a few words each.
    pub reads: Vec<String>,
    /// What it can change or ask Flab to do.
    pub changes: Vec<String>,
    /// The servers that it talks to.
    pub reaches: Vec<String>,
    /// What it starts on this computer.
    pub commands: Vec<Starts>,
    /// What other tools can use of it.
    pub adds: Vec<String>,
    /// What else a person should know, a sentence each.
    pub says: Vec<String>,
}

/// Something that starts on the computer of the person, and can do whatever they can.
#[derive(Clone, Debug, Serialize)]
pub struct Starts {
    pub name: String,
    /// What it runs, on one line. For code that chooses its words itself, only the program.
    pub text: String,
    /// The code chooses what the program is told to do.
    pub chooses: bool,
    /// What the tool puts into the words each time.
    pub values: Vec<String>,
    /// The files of the extension that it uses.
    pub files: Vec<String>,
    /// The variables that it gets besides the usual ones.
    pub environment: Vec<String>,
    /// It has no limits, and ends when nobody looks at its output any more.
    pub follows: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// Stands for the content of the files.
    pub content: String,
}

/// Something in the repository that doesn't come along, and why.
#[derive(Clone, Debug, Serialize)]
pub struct SomeoneElses {
    pub what: &'static str,
    pub path: String,
    pub why: &'static str,
}

/// Where the parts are.
#[derive(Debug, Default)]
pub(in crate::tools) struct Contents {
    /// By their full names.
    pub tools: Vec<(String, PathBuf)>,
    pub connectors: Vec<(String, PathBuf)>,
    pub workspaces: Vec<String>,
    pub others: Vec<SomeoneElses>,
    pub problems: Vec<Problem>,
}

const LEADS: &str = "it is a text that leads an agent, which works with your rights. No question \
                     could say honestly what it would do. Get the repository and read it, if you \
                     want it";
const PLACES: &str = "it names tools by where they are, and stands among your own. It comes along \
                      when you copy the extension into your repository";
const YOURS: &str = "this is about the work of whoever wrote it, and not about yours";
const LATER: &str = "Flab has none of these yet";

/// Finds the parts in the folder of an extension with this name.
pub(in crate::tools) fn contents(folder: &Path, name: &str) -> Contents {
    let mut found = Contents::default();
    let file = folder.join(TOOL_FILE);
    if file.is_file() {
        let place = if is_connector(&file) {
            &mut found.connectors
        } else {
            &mut found.tools
        };
        place.push((name.to_owned(), folder.to_owned()));
        return found;
    }
    for (within, place) in [
        ("tools", &mut found.tools),
        ("connectors", &mut found.connectors),
    ] {
        for one in entries(&folder.join(within)) {
            let path = folder.join(within).join(&one);
            if !path.is_dir() {
                continue;
            }
            match check_tool_name(&one, &Path::new(within).join(&one)) {
                Some(problem) => found.problems.push(problem),
                None => place.push((format!("{name}.{one}"), path)),
            }
        }
    }
    let mut other = |what, path: String, why| found.others.push(SomeoneElses { what, path, why });
    for (within, what, why) in [
        ("factories", "a factory", LEADS),
        ("skills", "a skill", LEADS),
        (WORKSPACES, "a workspace", PLACES),
        ("products", "a product", YOURS),
        ("connections", "a connection", YOURS),
        ("themes", "a theme", LATER),
    ] {
        for one in entries(&folder.join(within)) {
            other(what, format!("{within}/{one}"), why);
        }
    }
    for (file, what) in [("factory.yaml", "a factory"), ("SKILL.md", "a skill")] {
        if folder.join(file).is_file() {
            other(what, file.to_owned(), LEADS);
        }
    }
    let workspaces = entries(&folder.join(WORKSPACES));
    found.workspaces = workspaces
        .into_iter()
        .filter_map(|file| file.strip_suffix(".yaml").map(str::to_owned))
        .collect();
    found
}

/// Reads and builds all parts, as `flab check` does. Nothing of them runs.
pub(in crate::tools) async fn read(
    builder: &Builder,
    contents: &Contents,
) -> Result<Vec<AddedPart>, Vec<Problem>> {
    let mut parts = Vec::new();
    let mut problems = contents.problems.clone();
    for (name, folder) in &contents.tools {
        let read = match Tool::load(folder) {
            // A panel has no code.
            Ok(tool) if tool.panel.is_some() => Ok(tool),
            Ok(tool) => {
                let built = builder.build(folder, &tool.title, None).await;
                built.map(|()| tool)
            }
            Err(problems) => Err(problems),
        };
        match read {
            Ok(tool) => parts.push(visibly(of_tool(name, folder, &tool))),
            Err(wrong) => problems.extend(within(name, folder, wrong)),
        }
    }
    for (name, folder) in &contents.connectors {
        let mut wrong = Vec::new();
        let connector = match Connector::load(folder) {
            Ok(connector) => connector,
            Err(all) => {
                problems.extend(within(name, folder, all));
                continue;
            }
        };
        for provided in connector.provides.values() {
            if let By::Code { main, .. } = &provided.by {
                if let Err(message) = code_files(name, Some(folder)) {
                    wrong.push(Problem {
                        file: PathBuf::new(),
                        line: None,
                        message,
                        fix: "Keep only the connector in its folder.".to_owned(),
                    });
                } else if !is_compiled(main) {
                    let built = builder.build_connector(folder, main, None).await;
                    wrong.extend(built.err().unwrap_or_default());
                }
            }
        }
        if wrong.is_empty() {
            parts.push(visibly(of_connector(name, folder, &connector)));
        }
        problems.extend(within(name, folder, wrong));
    }
    if problems.is_empty() {
        Ok(parts)
    } else {
        Err(problems)
    }
}

/// Shows characters that hide or turn around other text, because somebody else wrote these.
fn visibly(mut part: AddedPart) -> AddedPart {
    let texts = [
        &mut part.reads,
        &mut part.changes,
        &mut part.reaches,
        &mut part.adds,
        &mut part.says,
    ];
    let starts = part.commands.iter_mut();
    let starts = starts.flat_map(|one| {
        let more = one.values.iter_mut().chain(&mut one.environment);
        [&mut one.name, &mut one.text].into_iter().chain(more)
    });
    let texts = texts.into_iter().flatten().chain(starts);
    for text in texts.chain([&mut part.title]) {
        if text.contains(is_unseen) {
            let shown = text.chars().map(|c| match c {
                c if is_unseen(c) => format!("⟨{:04X}⟩", u32::from(c)),
                c => c.to_string(),
            });
            *text = shown.collect();
        }
    }
    part
}

/// Names the files from the extension, because its folder says nothing to a person.
fn within(name: &str, folder: &Path, problems: Vec<Problem>) -> Vec<Problem> {
    let problems = problems.into_iter().map(|mut problem| {
        let file = problem.file.strip_prefix(folder).unwrap_or(&problem.file);
        problem.file = Path::new(name).join(file);
        problem
    });
    problems.collect()
}

/// The names of what is in a folder, in order, without hidden ones.
fn entries(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let names = entries.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<_> = names.filter(|name| !name.starts_with('.')).collect();
    names.sort();
    names
}

fn of_tool(name: &str, folder: &Path, tool: &Tool) -> AddedPart {
    let mut part = AddedPart {
        kind: if tool.panel.is_some() {
            "panel"
        } else {
            "tool"
        },
        name: name.to_owned(),
        title: tool.title.clone(),
        ..AddedPart::default()
    };
    let asked = tool.panel.as_ref().map(|panel| panel.query.from.as_str());
    let mut reads: BTreeSet<&str> = tool.reads.iter().map(String::as_str).collect();
    reads.extend(asked.filter(|from| from.contains('/')));
    part.reads.extend(reads.iter().map(|kind| all_of(kind)));
    for (_, kind) in &tool.inputs {
        if !reads.contains(kind.as_str()) {
            let one = one_of(kind);
            if !part.reads.contains(&one) {
                part.reads.push(one);
            }
        }
    }
    let hears = tool.listens.iter();
    part.reads
        .extend(hears.map(|event| format!("what other tools announce as {event}")));

    part.changes
        .extend(tool.requests.iter().map(|action| request(action)));
    let writes = tool.writes.iter();
    part.changes.extend(writes.map(|kind| {
        format!("everything of the kind {kind}, which tools share. Flab doesn’t ask you for that")
    }));
    for (command, how) in &tool.commands {
        let mut starts = starts(command, how, folder);
        if asked == Some(command) {
            starts.name = format!("{command}, by itself while the panel is open");
        }
        part.commands.push(starts);
    }
    let kinds = tool.kinds.iter();
    part.adds
        .extend(kinds.map(|kind| format!("the kind {} (“{}”)", kind.name, kind.title)));
    part.adds.extend(tool.actions.iter().map(|action| {
        format!(
            "the action “{}” for {}, which runs {}",
            action.title, action.on, action.run
        )
    }));
    let events = tool.events.iter();
    part.adds
        .extend(events.map(|event| format!("the event {event}")));
    if tool.talks.is_some() {
        part.says.push(
            "Flab shows its field for writing to an agent below it. What you write there, the tool \
             doesn’t get from the field."
                .to_owned(),
        );
    }
    part
}

fn of_connector(name: &str, folder: &Path, connector: &Connector) -> AddedPart {
    let mut part = AddedPart {
        kind: "connector",
        name: name.to_owned(),
        title: connector.title.clone(),
        ..AddedPart::default()
    };
    let server = |server: &String| match server.contains('{') {
        true => format!("the server that you write into the connection ({server})"),
        false => server.clone(),
    };
    part.reaches.extend(connector.talks_to.iter().map(server));
    for (kind, provided) in &connector.provides {
        part.adds.push(match kind.as_str() {
            "flab/ticket" => "tickets and pull requests".to_owned(),
            "flab/agent" => "agents that run elsewhere".to_owned(),
            "flab/automation" => "what starts by itself elsewhere".to_owned(),
            other => format!("things of the kind {other}"),
        });
        if let By::Command { command, .. } = &provided.by {
            part.commands.push(starts(kind, command, folder));
        }
    }
    let files = || code_files(name, Some(folder)).unwrap_or_default();
    for (program, _) in &connector.runs {
        part.commands.push(Starts {
            name: program.clone(),
            text: program.clone(),
            chooses: true,
            values: Vec::new(),
            files: Vec::new(),
            environment: Vec::new(),
            follows: false,
            seconds: None,
            content: content(&files()),
        });
    }
    if connector.changes {
        part.changes
            .push("things on these servers, whenever its code wants to".to_owned());
    }
    let first = connector.talks_to.first().map_or("", String::as_str);
    let writes = connector.writes.iter();
    part.changes.extend(writes.map(|(change, write)| {
        let what = change.name();
        format!(
            "{what}, only when you press a button: {}",
            write.text(first)
        )
    }));
    let tokens = connector.settings.iter();
    for (_, setting) in tokens.filter(|(_, setting)| setting.secret.is_some()) {
        part.says.push(if part.commands.is_empty() {
            format!(
                "It works with a token of yours (“{}”). Flab adds that to the requests, and the \
                 code never sees it.",
                setting.title
            )
        } else {
            format!(
                "It works with a token of yours (“{}”). A program on your computer can read the \
                 file that it is in.",
                setting.title
            )
        });
    }
    part.says.push(
        "It does nothing without a connection. One that is in your Flab repository already, such as \
         from a colleague, begins to work with your yes. If a connection has a token or starts \
         anything, Flab asks you again."
            .to_owned(),
    );
    part
}

fn starts(name: &str, command: &Command, folder: &Path) -> Starts {
    let files = command.files.iter();
    let bytes = files.map(|file| {
        let bytes = fs::read(folder.join(file)).unwrap_or_default();
        (file.clone(), bytes)
    });
    Starts {
        name: name.to_owned(),
        text: command.to_string(),
        chooses: false,
        values: command.values().into_iter().map(str::to_owned).collect(),
        files: command.files.clone(),
        environment: command.environment.clone(),
        follows: command.follows,
        seconds: (!command.follows).then_some(command.seconds),
        content: content(&bytes.collect()),
    }
}

fn content(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hash = Sha256::new();
    for (name, bytes) in files {
        for part in [name.as_bytes(), bytes] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    hex(&hash.finalize()[..16])
}

/// A tool that names a kind under `reads` gets all things of it.
fn all_of(kind: &str) -> String {
    let words = match kind {
        "flab/automation" => "what starts by itself for you, without its addresses and reasons",
        "flab/connection" => "the names of your connections and the agents that they show",
        "flab/conversation" => "all your conversations with agents, with every message",
        "flab/day" => "what happened on each of your days",
        "flab/evidence" => "what your runs left: logs, results and checks",
        "flab/factory" => "your factories, with what they tell agents",
        "flab/note" => "the notes of your products",
        "flab/product" => "your products and their repositories",
        "flab/run" => "all your runs",
        "flab/stage" => "the stages of your runs",
        "flab/ticket" => "the tickets and pull requests that your connections show",
        "flab/work" => "all your work items and their notes",
        other => return format!("everything of the kind {other}"),
    };
    words.to_owned()
}

/// What it follows, it gets for the one that the person selected.
fn one_of(kind: &str) -> String {
    let words = match kind {
        "flab/conversation" => "the conversation that you select, with every message",
        "flab/day" => "the day that you select",
        "flab/product" => "the product that you select",
        "flab/repository" => "the address of the repository that you select",
        "flab/run" => "the run that you select, with what it left",
        "flab/ticket" => "the ticket that you select",
        "flab/work" => "the work item that you select",
        other => return format!("the one of {other} that you select"),
    };
    words.to_owned()
}

/// Flab's page asks the person each time before it does one of these for a tool that isn't its own,
/// except for a draft. See `asksAlways` and `asksForOthers` in `ui/shell/src/host.ts`. The words are
/// those of `ui/shell/src/rights.ts`.
fn request(action: &str) -> String {
    let words = match action {
        "flab/branch.check" => "open the form to run a pull request’s code here",
        "flab/conversation.aside" => "go on from a message in a second conversation",
        "flab/conversation.back" => "go back to a message of a conversation, with its files",
        "flab/conversation.comment" => {
            "put what you write in it at the field of a conversation, which you can send"
        }
        "flab/conversation.draft" => {
            "put a text into the field of a conversation, which you can send"
        }
        "flab/conversation.start" => "open the form for a conversation on a work item",
        "flab/conversation.stop_agent" => {
            "stop one agent of a conversation, and those that it started"
        }
        "flab/factory.draft" => {
            return "keep a draft of a factory, which runs nothing before you save it".to_owned();
        }
        "flab/factory.save" => "save a factory, which you see first",
        "flab/note.edit" => "open the form for a note of a product, which only you can commit",
        "flab/note.confirm" => "ask you whether a note of a product is still right",
        "flab/panel.make" => "open the form for a panel, which only you can save",
        "flab/run.answer" => "answer a run",
        "flab/run.cancel" => "cancel a run",
        "flab/run.resume" => "go on with a run",
        "flab/run.start" => "start a run from a work item",
        "flab/work.attach" => "open the form for the notes of products on a work item",
        "flab/work.change" => "change a work item",
        "flab/work.close" => "close a work item",
        "flab/work.create" => "make a work item",
        "flab/work.link" => "open the form for the links of a work item",
        "flab/work.notes" => "open the form for the notes of a goal",
        "flab/work.reopen" => "open a closed work item again",
        other => return format!("ask for {other}, an action of a tool. Flab asks you each time"),
    };
    format!("{words}. Flab asks you each time")
}

/// What a new version can do that the old one couldn't, in words for a person. Each part counts for
/// itself: one that reads and another one that sends are less than one that does both. A part with
/// another name asks nobody, if one that is gone could do all of the same.
pub(super) fn gained(old: &[AddedPart], new: &[AddedPart]) -> Vec<String> {
    let is_same = |a: &AddedPart, b: &AddedPart| (a.kind, &a.name) == (b.kind, &b.name);
    let mut gone: Vec<_> = old
        .iter()
        .filter(|was| !new.iter().any(|now| is_same(was, now)))
        .map(powers)
        .collect();
    let mut gained = Vec::new();
    for part in new {
        let can = powers(part);
        let was = match old.iter().find(|was| is_same(was, part)) {
            Some(was) => powers(was),
            None => {
                let has_all = |was: &BTreeMap<_, _>| can.keys().all(|key| was.contains_key(key));
                let renamed = gone.iter().position(has_all);
                renamed.map(|at| gone.swap_remove(at)).unwrap_or_default()
            }
        };
        let more = can.into_iter().filter(|(key, _)| !was.contains_key(key));
        gained.extend(more.map(|(_, words)| words));
    }
    gained
}

/// What starts as before, and is another program or script by now.
pub(super) fn runs_other(old: &[AddedPart], new: &[AddedPart]) -> Vec<String> {
    let started = |text: &str, content: &str| {
        let mut before = old.iter().flat_map(|part| &part.commands);
        before.any(|was| was.text == text && was.content == content)
    };
    let of = |part: &AddedPart| {
        let others = part.commands.iter();
        let others = others.filter(|one| !started(&one.text, &one.content));
        let title = &part.title;
        let words = others.map(|one| format!("“{title}” runs {}, which changed", one.text));
        words.collect::<Vec<_>>()
    };
    new.iter().flat_map(of).collect()
}

/// Everything that a part can do, each with the words for a person.
fn powers(part: &AddedPart) -> BTreeMap<String, String> {
    let title = &part.title;
    let mut powers = BTreeMap::new();
    for (verb, things) in [
        ("reads", &part.reads),
        ("changes", &part.changes),
        ("talks to", &part.reaches),
    ] {
        powers.extend(things.iter().map(|thing| {
            let key = format!("{verb} {thing}");
            (key, format!("“{title}” now {verb}: {thing}"))
        }));
    }
    for one in &part.commands {
        // Not the content of its files: a program could do anything before too.
        let key = format!(
            "runs {} {:?} {} {}",
            one.text, one.environment, one.follows, one.chooses
        );
        powers.insert(key, format!("“{title}” now runs: {}", one.text));
    }
    powers
}

#[cfg(test)]
mod tests {
    use super::*;
    use flab_factory::{KINDS, REQUESTS};

    #[test]
    fn every_kind_and_request_of_flab_has_words() {
        for kind in KINDS {
            assert!(!all_of(kind).contains("flab/"), "{kind}");
        }
        for action in REQUESTS {
            assert!(!request(action).contains("flab/"), "{action}");
        }
    }
}
