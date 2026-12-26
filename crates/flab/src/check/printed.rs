//! `flab check --output flab/ticket`: whether Flab understands what a provider prints. It runs nothing.

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::process::ExitCode;

use anyhow::bail;
use flab_core::tickets::Printed;
use flab_factory::PROVIDED;
use serde_json::json;

/// As much as a provider may print at most.
const MOST: u64 = 16_000_000;
/// What a ticket doesn't have to say.
const CAN_BE_UNKNOWN: [&str; 7] = [
    "container",
    "people",
    "labels",
    "milestone",
    "changed",
    "text",
    "changes",
];

pub fn run(kind: &str, as_json: bool) -> anyhow::Result<ExitCode> {
    if !PROVIDED.contains(&kind) {
        bail!(
            "a provider can't give `{kind}`. Use `{}`",
            PROVIDED.join("`, `")
        );
    }
    let mut output = Vec::new();
    io::stdin().lock().take(MOST + 1).read_to_end(&mut output)?;
    if output.len() as u64 > MOST {
        bail!(
            "this is more than the {} MB that a provider may print",
            MOST / 1_000_000
        );
    }
    let printed = Printed::read(&output);
    let is_valid = printed.left_out == 0;
    let mut out = Vec::new();
    if as_json {
        let result = json!({
            "valid": is_valid,
            "tickets": printed.tickets.len(),
            "more": printed.more(),
            "left_out": printed.left_out,
            "wrong": printed.wrong,
            "ignored_fields": printed.unknown,
            "never_known": never_known(&printed),
            "notes": printed.notes,
            "problem": printed.trouble.as_ref().map(|trouble| &trouble.problem),
            "todo": printed.trouble.as_ref().map(|trouble| &trouble.todo),
        });
        writeln!(out, "{result:#}")?;
    } else {
        write!(out, "{}", said(&printed)?)?;
    }
    super::quietly(io::stdout().lock().write_all(&out))?;
    Ok(if is_valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn said(printed: &Printed) -> Result<String, std::fmt::Error> {
    let mut said = String::new();
    for wrong in &printed.wrong {
        let id = wrong.id.as_ref().map(|id| format!(" ({id})"));
        writeln!(
            said,
            "Line {}{}: {}",
            wrong.line,
            id.unwrap_or_default(),
            wrong.message
        )?;
    }
    let more = printed.left_out - printed.wrong.len();
    if more > 0 {
        writeln!(said, "And {more} more.")?;
    }
    if printed.left_out > 0 {
        writeln!(said)?;
    }
    if let Some(trouble) = &printed.trouble {
        writeln!(
            said,
            "It says why it can't give any: {} {}",
            trouble.problem, trouble.todo
        )?;
    }
    for note in &printed.notes {
        writeln!(said, "It notes: {note}")?;
    }
    if !printed.unknown.is_empty() {
        writeln!(
            said,
            "Flab doesn't read these fields: {}.",
            list(&printed.unknown)
        )?;
    }
    let unknown = never_known(printed);
    if !unknown.is_empty() {
        writeln!(
            said,
            "No ticket says these, so Flab shows them as not known: {}.",
            list(unknown)
        )?;
    }
    let count = super::counted(printed.tickets.len(), "ticket fits", "tickets fit");
    let more = match printed.more() {
        0 => String::new(),
        more => format!(" There are {more} more."),
    };
    match printed.left_out {
        0 => writeln!(said, "{count}.{more}")?,
        wrong => writeln!(
            said,
            "{count}, and {}.{more}",
            super::counted(wrong, "line doesn't", "lines don't")
        )?,
    }
    Ok(said)
}

/// Probably forgotten, or the tracker doesn't have it.
fn never_known(printed: &Printed) -> Vec<&'static str> {
    if printed.tickets.is_empty() {
        return Vec::new();
    }
    let says = |name: &str| {
        let mut tickets = printed.tickets.iter();
        tickets.any(|one| one.data.contains_key(name) || name == "text" && one.text.is_some())
    };
    CAN_BE_UNKNOWN
        .into_iter()
        .filter(|name| !says(name))
        .collect()
}

fn list<T: std::fmt::Display>(names: impl IntoIterator<Item = T>) -> String {
    let names = names.into_iter().map(|name| format!("`{name}`"));
    names.collect::<Vec<_>>().join(", ")
}
