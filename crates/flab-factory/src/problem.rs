use std::{
    fmt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// One mistake in a definition, and how to fix it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub file: PathBuf,
    /// Counted from 1. `None` when the file is missing or can't be read.
    pub line: Option<usize>,
    pub message: String,
    pub fix: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}\n  {}", self.message, self.fix)
    }
}

/// Collects the problems of one file.
pub(crate) struct Reporter {
    file: PathBuf,
    problems: Vec<Problem>,
    /// The form reads it, so it is said in the form's words and not in those of a file.
    pub form: bool,
}

impl Reporter {
    pub fn new(file: &Path) -> Self {
        // `./factory.yaml` reads better as `factory.yaml`, but `.` alone has to stay.
        let short = file.strip_prefix(".").ok();
        let short = short.filter(|path| !path.as_os_str().is_empty());
        Self {
            file: short.unwrap_or(file).to_owned(),
            problems: Vec::new(),
            form: false,
        }
    }

    pub fn add(&mut self, line: usize, message: impl Into<String>, fix: impl Into<String>) {
        self.push(Some(line), message.into(), fix.into());
    }

    /// Like [`Reporter::add`], with other words for somebody who fills in the form.
    pub fn add_or(
        &mut self,
        line: usize,
        file: (impl Into<String>, impl Into<String>),
        form: (impl Into<String>, impl Into<String>),
    ) {
        if self.form {
            self.add(line, form.0, form.1);
        } else {
            self.add(line, file.0, file.1);
        }
    }

    /// Reports a problem with the file as a whole.
    pub fn add_unreadable(&mut self, message: impl Into<String>, fix: impl Into<String>) {
        self.push(None, message.into(), fix.into());
    }

    fn push(&mut self, line: Option<usize>, message: String, fix: String) {
        self.problems.push(Problem {
            file: self.file.clone(),
            line,
            message,
            fix,
        });
    }

    pub fn count(&self) -> usize {
        self.problems.len()
    }

    /// The problems found, in the order they appear in the file.
    pub fn finish(mut self) -> Vec<Problem> {
        self.problems.sort_by_key(|problem| problem.line);
        self.problems
    }
}

/// The known name that `name` is probably a typo of.
pub fn closest<'a>(name: &str, known: &[&'a str]) -> Option<&'a str> {
    known
        .iter()
        .map(|candidate| {
            let distance = strsim::osa_distance(&name.to_lowercase(), &candidate.to_lowercase());
            (distance, *candidate)
        })
        .filter(|(distance, candidate)| *distance <= (candidate.chars().count() / 3).max(1))
        // One edit turns any one-letter name into any other, which says nothing about intent.
        .filter(|(distance, candidate)| *distance < candidate.chars().count())
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

/// The fix for a name that isn't one of `known`.
pub(crate) fn suggest(name: &str, known: &[&str]) -> String {
    match closest(name, known) {
        Some(candidate) => format!("Did you mean `{candidate}`?"),
        None if known.is_empty() => "There are none yet, so add it first.".to_owned(),
        None => format!("Use one of: {}.", quoted(known)),
    }
}

/// Formats names as `` `a`, `b` ``.
pub(crate) fn quoted(names: &[&str]) -> String {
    let names: Vec<_> = names.iter().map(|name| format!("`{name}`")).collect();
    names.join(", ")
}
