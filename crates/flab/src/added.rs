//! Extensions of others in the terminal: the one question as text, and the yes that a person types.
//! See `docs/decisions/0072-what-an-extension-is-made-of.md#adding`.

use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Write as _};
use std::path::Path;
use std::process::ExitCode;

use flab_core::Core;
use flab_core::http;
use flab_core::tools::{
    AddedAnswer, AddedList, AddedOne, AddedPart, AddedQuestion, AddedState, Broken, ChangeAdded,
    Tools,
};
use flab_extension::Host;
use flab_runner::asker::Asker;

use crate::output::{print, print_json};
use crate::tools;

/// List the extensions of others, or change one. Add one with: flab add <address>
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    /// Print the result as JSON
    #[arg(long, global = true)]
    json: bool,
}

#[derive(clap::Subcommand)]
enum Command {
    /// Get the newest version of one, and see what changed before it counts
    Update { name: String },
    /// Take one out, with what its tools stored
    Remove { name: String },
    /// Copy one into your Flab repository, to change it
    Copy { name: String },
}

/// Whether `flab add` was given an extension and not something to do: an address, or the path of a
/// folder. A line that only has a link in it can stay a work item with `--as-is`.
pub fn is_one(what: &str) -> bool {
    let is_word = !what.contains(char::is_whitespace);
    let starts = [
        "https://", "http://", "ssh://", "git://", "file://", "/", "./", "../", "~/",
    ];
    let is_short_ssh = || {
        let host = what.split_once(':').map(|(host, _)| host);
        host.is_some_and(|host| host.contains('@') && !host.contains('/'))
    };
    let is_here = || [".", ".."].contains(&what);
    is_word
        && (starts.iter().any(|start| what.starts_with(start))
            || is_here()
            || what.contains("::")
            || is_short_ssh())
}

/// Adds one, or everything that is new in the Flab repository.
pub async fn add(core: &Core, what: Option<&str>, json: bool) -> anyhow::Result<ExitCode> {
    let change = match what {
        None => ChangeAdded::New { agree: None },
        Some(what) => ChangeAdded::Add {
            what: full(what)?,
            tag: None,
            agree: None,
        },
    };
    ask(core, change, json).await
}

pub async fn run(core: &Core, args: Args) -> anyhow::Result<ExitCode> {
    let change = match args.command {
        Some(Command::Update { name }) => ChangeAdded::Update {
            name,
            to: None,
            tag: None,
            agree: None,
        },
        Some(Command::Remove { name }) => ChangeAdded::Remove { name, agree: None },
        Some(Command::Copy { name }) => ChangeAdded::Mine { name, agree: None },
        None => {
            let listed = known(core)?.added();
            if args.json {
                print_json(&listed)?;
            } else {
                print(&list(&listed))?;
            }
            return Ok(ExitCode::SUCCESS);
        }
    };
    ask(core, change, args.json).await
}

/// The shell already knows `~`, unless it's in quotes. Flab's page only takes full paths.
fn full(what: &str) -> anyhow::Result<String> {
    if let Some(rest) = what.strip_prefix("~/") {
        let home = std::env::var("HOME")?;
        return Ok(format!("{home}/{rest}"));
    }
    let is_path = what.starts_with('.') && !what.contains("::");
    Ok(if is_path {
        let path = std::path::absolute(Path::new(what))?;
        path.to_string_lossy().into_owned()
    } else {
        what.to_owned()
    })
}

pub(crate) fn known(core: &Core) -> anyhow::Result<Tools> {
    Ok(Tools::new(
        core.clone(),
        tools::builder(None)?,
        Host::new(Vec::new()),
        tools::fingerprint(None)?,
        Vec::new(),
        http::token(core)?.0,
        false,
    )?)
}

/// Shows the question, and does it if the person types yes. Without a terminal nobody can, and
/// nothing is added.
async fn ask(core: &Core, change: ChangeAdded, json: bool) -> anyhow::Result<ExitCode> {
    let tools = known(core)?;
    let by = Asker::command();
    let mut answer = tools.change_added(change, &by).await?;
    loop {
        if json {
            print_json(&answer)?;
        }
        let asked = match &answer {
            _ if json => return Ok(code(&answer)),
            AddedAnswer::Asks { question } => question,
            AddedAnswer::Broken { broken } => {
                let broken: String = broken.iter().map(wrong).collect();
                print(&format!("{broken}Nothing is added.\n"))?;
                return Ok(ExitCode::FAILURE);
            }
            AddedAnswer::Same {} => {
                print("There is nothing new.\n")?;
                return Ok(ExitCode::SUCCESS);
            }
            AddedAnswer::Done { names, commit, .. } => {
                let commit = commit.as_ref().map_or(String::new(), |commit| {
                    format!(" The commit is {}.", &commit[..12])
                });
                print(&format!("Done: {}.{commit}\n", names.join(", ")))?;
                return Ok(ExitCode::SUCCESS);
            }
        };
        print(&question(asked))?;
        if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
            print("Nothing changed. Run this in a terminal, where you can answer.\n")?;
            return Ok(ExitCode::FAILURE);
        }
        print(&format!("{} [y/N] ", asks(asked)))?;
        io::stdout().flush()?;
        if !said_yes().await? {
            print("Nothing changed.\n")?;
            return Ok(ExitCode::FAILURE);
        }
        // If something is different by now, this asks again.
        let agreed = serde_json::from_value(asked.again.clone())?;
        answer = tools.change_added(agreed, &by).await?;
    }
}

fn code(answer: &AddedAnswer) -> ExitCode {
    match answer {
        AddedAnswer::Done { .. } | AddedAnswer::Same {} => ExitCode::SUCCESS,
        AddedAnswer::Asks { .. } | AddedAnswer::Broken { .. } => ExitCode::FAILURE,
    }
}

pub(crate) async fn said_yes() -> anyhow::Result<bool> {
    let line = tokio::task::spawn_blocking(|| {
        let mut line = String::new();
        io::stdin().read_line(&mut line).map(|_| line)
    });
    let line = line.await??.trim().to_lowercase();
    Ok(["y", "yes"].contains(&line.as_str()))
}

fn asks(question: &AddedQuestion) -> &'static str {
    match question.again["do"].as_str() {
        Some("remove") => "Remove it?",
        Some("mine") => "Copy it?",
        Some("update") => "Use the new version?",
        _ if question.of.len() > 1 => "Add all of them?",
        _ => "Add it?",
    }
}

/// The whole question. Nothing in it is shorter than on Flab's page.
fn question(question: &AddedQuestion) -> String {
    let mut text = String::new();
    for one in &question.of {
        text += &about(one);
    }
    for one in &question.broken {
        text += &wrong(one);
    }
    if let Some(plan) = &question.plan {
        let what = match &plan.commit {
            Some(commit) => format!("One commit in {}: {commit}", plan.folder.display()),
            None => format!(
                "A change in {}, only on this computer",
                plan.folder.display()
            ),
        };
        let _ = write!(text, "{what}\n\n{}\n", plan.diff.trim_end());
        for note in &plan.notes {
            let _ = writeln!(text, "Note: {note}");
        }
        text.push('\n');
    }
    visibly(&text)
}

/// Shows what would hide or turn around other text, because strangers wrote most of this.
pub(crate) fn visibly(text: &str) -> String {
    let shown = text.chars().map(|c| match c {
        '\n' => "\n".to_owned(),
        '\t' => "    ".to_owned(),
        c if flab_factory::is_unseen(c) => format!("⟨{:04X}⟩", u32::from(c)),
        c => c.to_string(),
    });
    shown.collect()
}

fn about(one: &AddedOne) -> String {
    let mut text = format!("{}\n", one.name);
    let _ = writeln!(text, "  from    {}", one.from);
    let what = if one.here { "content" } else { "commit " };
    let tag = one
        .tag
        .as_ref()
        .map_or(String::new(), |tag| format!(" ({tag})"));
    let _ = writeln!(text, "  {what} {}{tag}", one.commit);
    let _ = writeln!(text, "  files   {}\n", one.folder.display());
    if let Some(before) = &one.before {
        let tag = before
            .tag
            .as_ref()
            .map_or(String::new(), |tag| format!(" ({tag})"));
        let _ = writeln!(text, "You have {}{tag}.", before.commit);
        if before.asks_again.is_empty() {
            text += "The new version can do nothing that this one couldn’t.\n\n";
        } else {
            text += "The new version can do more:\n";
            for new in &before.asks_again {
                let _ = writeln!(text, "  - {new}");
            }
            text.push('\n');
        }
        for other in &before.runs_other {
            let _ = writeln!(text, "{other}.\n");
        }
        let _ = writeln!(text, "{}\n", before.diff.trim_end());
    }
    for one in &one.parts {
        text += &part(one);
    }
    for left in &one.not_added {
        let _ = writeln!(
            text,
            "Not added: {}, {}. The reason: {}.",
            left.path, left.what, left.why
        );
    }
    for (path, what) in &one.left_out {
        let _ = writeln!(text, "Left out: {path}, because it is {what}.");
    }
    if !one.not_added.is_empty() || !one.left_out.is_empty() {
        text.push('\n');
    }
    for says in &one.says {
        let _ = writeln!(text, "{says}");
    }
    text.push('\n');
    text
}

fn part(part: &AddedPart) -> String {
    let mut text = format!("{} “{}”, {}\n", capital(part.kind), part.title, part.name);
    for (label, things) in [
        ("reads", &part.reads),
        ("changes", &part.changes),
        ("talks to", &part.reaches),
        ("gives", &part.adds),
    ] {
        for thing in things {
            let _ = writeln!(text, "  {label:<9}{thing}");
        }
    }
    for one in &part.commands {
        let _ = writeln!(text, "  {:<9}{}", "runs", one.text);
        let mut more = Vec::new();
        if one.chooses {
            more.push("the extension chooses what this program is told to do".to_owned());
        }
        for (what, names) in [
            ("puts in", &one.values),
            ("uses its files", &one.files),
            ("gets the variables", &one.environment),
        ] {
            if !names.is_empty() {
                more.push(format!("{what} {}", names.join(", ")));
            }
        }
        if one.follows {
            more.push("goes on until you close the tool".to_owned());
        }
        if let Some(seconds) = one.seconds {
            more.push(format!("for at most {seconds} seconds"));
        }
        let _ = writeln!(text, "  {:<9}  ({}: {})", "", one.name, more.join("; "));
    }
    for says in &part.says {
        let _ = writeln!(text, "  {says}");
    }
    text.push('\n');
    text
}

fn capital(word: &str) -> String {
    let (first, rest) = word.split_at(1);
    first.to_uppercase() + rest
}

fn wrong(broken: &Broken) -> String {
    let mut text = format!(
        "{} from {} can’t be used as it is:\n\n",
        broken.name, broken.from
    );
    for problem in &broken.problems {
        let _ = writeln!(text, "{problem}\n");
    }
    visibly(&text)
}

fn list(listed: &AddedList) -> String {
    let mut text = String::new();
    for problem in &listed.problems {
        let _ = writeln!(text, "{problem}\n");
    }
    if listed.list.is_empty() {
        text += "You have no extensions of others. Add one with: flab add <address>\n";
        return visibly(&text);
    }
    for one in &listed.list {
        let state = match one.state {
            AddedState::On => "",
            AddedState::Off => ", off on this computer",
            AddedState::New => ", not in use yet",
            AddedState::Changed => ", a newer line waits for your yes",
            AddedState::Other => ", not used: another one has this name",
        };
        let version = one.tag.as_deref().unwrap_or(&one.commit[..12]);
        let _ = writeln!(text, "{} {version}{state}\n  {}", one.name, one.from);
    }
    let is_new = |state| matches!(state, AddedState::New | AddedState::Changed);
    if listed.list.iter().any(|one| is_new(one.state)) {
        text += "\nSee what is new with: flab add\n";
    }
    visibly(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_told_apart_from_something_to_do() {
        for what in [
            "https://code.example/acme/tasks",
            "git@code.example:acme/tasks.git@v1",
            "./tasks",
            "../tasks",
            ".",
            "/srv/tasks",
            "ext::sh",
        ] {
            assert!(is_one(what), "{what}");
        }
        for what in [
            "Fix the rounding tomorrow at 10",
            "Read https://code.example/acme/tasks",
            "https://code.example/acme/tasks tomorrow",
            "tasks",
            "acme/tasks",
            "ask kim@example.com: when?",
        ] {
            assert!(!is_one(what), "{what}");
        }
    }
}
