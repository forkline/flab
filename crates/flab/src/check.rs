mod compare;
mod only_in_page;
mod printed;
mod recorded;
mod stale;

pub use stale::{BUILT_FROM, hash_of, is_built_from};

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use flab_factory::{Problem, Report, Tool};
use serde_json::json;

/// Check a factory, a tool or a connector, or everything in a Flab repository
///
/// Exits with 0 if everything is valid and with 1 if there are problems.
#[derive(clap::Args)]
pub struct Args {
    /// A folder with a factory.yaml or an extension.yaml, or the root of a Flab repository
    #[arg(default_value = ".")]
    path: PathBuf,

    /// Read what a provider printed, such as of `flab/ticket`, and say what Flab doesn't understand
    #[arg(long, value_name = "KIND", conflicts_with = "path")]
    output: Option<String>,

    /// Print the result as JSON
    #[arg(long)]
    json: bool,
}

pub async fn run(args: &Args) -> anyhow::Result<ExitCode> {
    if let Some(kind) = &args.output {
        return printed::run(kind, args.json);
    }
    let mut report = flab_factory::check(&args.path);
    check_code(&mut report, None).await?;
    let (cases, notes) = recorded::run(&mut report).await?;
    let valid = report.problems.is_empty();
    quietly(shown(args, &report, &cases, &notes))?;
    Ok(if valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// Whoever reads this may stop before its end, such as `head`, and that is no error.
fn quietly(written: io::Result<()>) -> io::Result<()> {
    match written {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        written => written,
    }
}

fn shown(
    args: &Args,
    report: &Report,
    cases: &[recorded::Outcome],
    notes: &[String],
) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if args.json {
        let mut result = json!({
            "valid": report.problems.is_empty(),
            "factories": report.factories,
            "products": report.products,
            "product_notes": report.product_notes,
            "tools": report.tools,
            "workspaces": report.workspaces,
            "connectors": report.connectors,
            "connections": report.connections,
            "problems": report.problems,
        });
        if report.added > 0 {
            result["added"] = json!(report.added);
        }
        // Only a connector with recorded answers has some.
        if !cases.is_empty() {
            result["recorded"] = json!(cases);
        }
        let all: Vec<_> = notes
            .iter()
            .cloned()
            .chain(report.notes.iter().map(ToString::to_string))
            .collect();
        if !all.is_empty() {
            result["notes"] = json!(all);
        }
        writeln!(out, "{result:#}")
    } else {
        for problem in &report.problems {
            writeln!(out, "{problem}\n")?;
        }
        // What went wrong is said above.
        for case in cases.iter().filter(|case| case.has_more_to_say()) {
            writeln!(out, "{case}")?;
        }
        for note in &report.notes {
            writeln!(out, "Note: {note}")?;
        }
        for note in notes {
            writeln!(out, "Note: {note}")?;
        }
        writeln!(out, "{}", summary(report))
    }
}

/// What is wrong with the tool in this folder, as [`run`] says it.
pub async fn problems_of(folder: &Path, library: Option<&Path>) -> anyhow::Result<Vec<Problem>> {
    let mut report = flab_factory::check(folder);
    check_code(&mut report, library).await?;
    Ok(report.problems)
}

/// Builds each tool and throws the result away, to find the mistakes in its code. Also looks for what
/// only the page would refuse.
async fn check_code(report: &mut Report, library: Option<&Path>) -> anyhow::Result<()> {
    let builder = crate::tools::builder(library)?;
    for folder in &report.valid_tools {
        let tool = Tool::load(folder);
        // A panel has no code.
        if tool.as_ref().is_ok_and(|tool| tool.panel.is_some()) {
            continue;
        }
        if let Ok(tool) = &tool {
            report.problems.extend(
                only_in_page::problems(folder, tool)
                    .into_iter()
                    .map(shortened),
            );
        }
        let problems = builder.build(folder, "", None).await.err();
        for mut problem in problems.unwrap_or_default() {
            problem.file = folder.join(&problem.file);
            report.problems.push(shortened(problem));
        }
    }
    Ok(())
}

/// `./main.ts` reads better as `main.ts`.
fn shortened(mut problem: Problem) -> Problem {
    if let Ok(file) = problem.file.strip_prefix(".") {
        problem.file = file.to_owned();
    }
    problem
}

fn summary(report: &Report) -> String {
    let checked = [
        (report.factories, "factory", "factories"),
        (report.products, "product", "products"),
        (report.product_notes, "note", "notes"),
        (report.tools, "tool", "tools"),
        (report.workspaces, "workspace", "workspaces"),
        (report.connectors, "connector", "connectors"),
        (report.connections, "connection", "connections"),
        (report.added, "extension of others", "extensions of others"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, one, many)| counted(count, one, many))
    .collect::<Vec<_>>();
    let checked = match checked.as_slice() {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        checked => checked.concat(),
    };
    match report.problems.len() {
        0 if checked.is_empty() => "There are no factories, products or tools yet.".to_owned(),
        0 => format!("Checked {checked}. Everything is valid."),
        count if checked.is_empty() => format!("Found {}.", counted(count, "problem", "problems")),
        count => format!(
            "Checked {checked} and found {}.",
            counted(count, "problem", "problems")
        ),
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
