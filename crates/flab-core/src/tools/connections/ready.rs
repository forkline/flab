//! What "Get ready" says about connections: which there are, what each still needs, and which
//! programs their connectors start. It reads files and looks for programs on `PATH`, and starts
//! nothing.

use std::path::PathBuf;

use flab_factory::{Connector, FoundConnection, FoundConnector, Problem};
use flab_runner::asker::Asker;
use serde::Serialize;

use super::{Everything, Tools, kind_of, made_plain, titles_of};
use crate::Result;
use crate::ready::Ready;
use crate::tickets::{Trouble, clean};
use crate::tools::connectors::find;

/// A connection that there is.
#[derive(Debug, Serialize)]
pub struct ReadyConnection {
    pub name: String,
    pub title: String,
    /// Its connector, if its files can be read far enough to tell.
    pub uses: Option<String>,
    /// The person turned the shared one off.
    pub off: bool,
    /// The titles of the settings that nobody has said yet.
    pub lacks: Vec<String>,
    /// Flab may only ask it after a yes, which it doesn't have.
    pub waits_for_yes: bool,
    /// What is wrong with its files, and what to do.
    pub problem: Option<String>,
    /// The shared file, or else the person's own.
    pub file: PathBuf,
}

/// Something that can be connected.
#[derive(Debug, Serialize)]
pub struct ReadyConnector {
    pub name: String,
    pub title: String,
    /// It comes with Flab.
    pub builtin: bool,
    /// What it gives, such as `flab/ticket`.
    pub kinds: Vec<String>,
    /// Those that it starts, as `runs` in its `extension.yaml` names them.
    pub programs: Vec<ReadyProgram>,
    /// What is wrong with its files, and what to do.
    pub problem: Option<String>,
}

/// A program that a connector starts.
#[derive(Debug, Serialize)]
pub struct ReadyProgram {
    pub name: String,
    /// Where it is. Missing if it isn't on this computer.
    pub path: Option<PathBuf>,
    /// The connector's words on how to get it and sign in.
    pub install: String,
}

pub(super) fn programs_of(connector: &Connector) -> Vec<ReadyProgram> {
    let programs = connector.runs.iter().map(|(name, install)| ReadyProgram {
        name: name.clone(),
        path: find(name),
        install: install.clone(),
    });
    programs.collect()
}

/// What to know about the programs that are missing, in the connector's words.
pub(super) fn missing_programs(runs: &[(String, String)]) -> Option<String> {
    let missing = runs.iter().filter(|(name, _)| find(name).is_none());
    let said: Vec<_> = missing
        .map(|(name, install)| format!("“{name}” isn’t installed. {install}"))
        .collect();
    (!said.is_empty()).then(|| said.join(" "))
}

/// Whether a connector says that the program that it starts has no sign-in.
fn says_signed_out(trouble: &Trouble) -> bool {
    let said = format!("{} {}", trouble.problem, trouble.todo).to_lowercase();
    [
        "isn’t signed in",
        "isn't signed in",
        "not signed in",
        "not logged in",
    ]
    .iter()
    .any(|words| said.contains(words))
}

/// Why a connection can't be asked, if that is a program of its connector: it is missing, or it
/// isn't signed in. Only the connector's own words from its `extension.yaml` are in it, so a tool
/// gets it too.
pub(super) fn why_of(runs: &[(String, String)], trouble: Option<&Trouble>) -> Option<String> {
    if let Some(missing) = missing_programs(runs) {
        return Some(clean(&missing, false));
    }
    let trouble = trouble.filter(|trouble| says_signed_out(trouble))?;
    let named = |(name, _): &&(String, String)| trouble.problem.contains(name.as_str());
    let (name, install) = runs.iter().find(named).or_else(|| runs.first())?;
    Some(clean(
        &format!("“{name}” isn’t signed in. {install}"),
        false,
    ))
}

fn first_of(problems: &[Problem]) -> Option<String> {
    let first = problems.first()?;
    Some(format!("{} {}", first.message, first.fix))
}

fn connector_of(name: &str, found: &FoundConnector) -> ReadyConnector {
    let connector = found.connector.as_ref();
    ReadyConnector {
        name: name.to_owned(),
        title: connector.map_or_else(|_| name.to_owned(), |one| one.title.clone()),
        builtin: found.folder.is_none(),
        kinds: connector.map_or_else(|_| Vec::new(), |one| one.provides.keys().cloned().collect()),
        programs: connector.map_or_else(|_| Vec::new(), programs_of),
        problem: connector.err().and_then(|problems| first_of(problems)),
    }
}

impl Tools {
    /// Everything of "Get ready", for a person on Flab's page.
    pub async fn ready_state(&self, by: &Asker) -> Result<Ready> {
        let by = by.clone();
        self.blocking("", move |tools, _| {
            // This says who may.
            let mut ready = tools.shared.core.ready(&by)?;
            let Everything {
                flab,
                connectors,
                all,
            } = tools.found()?;
            for (name, found) in all {
                let file = tools.file_of(flab.as_deref(), &name);
                let one = tools.ready_connection(name, file, found, &connectors);
                ready.connections.push(one);
            }
            ready.connectors = connectors
                .iter()
                .map(|(name, found)| connector_of(name, found))
                .collect();
            Ok(ready)
        })
        .await
    }

    fn ready_connection(
        &self,
        name: String,
        file: PathBuf,
        found: FoundConnection,
        connectors: &std::collections::BTreeMap<String, FoundConnector>,
    ) -> ReadyConnection {
        let FoundConnection { shared, merged, .. } = found;
        let mut about = ReadyConnection {
            title: name.clone(),
            name,
            uses: None,
            off: false,
            lacks: Vec::new(),
            waits_for_yes: false,
            problem: None,
            file,
        };
        let merged = match merged {
            Ok(merged) => merged,
            Err(problems) => {
                if let Some(shared) = shared {
                    about.title = shared.title.unwrap_or(about.title);
                    about.uses = Some(shared.uses);
                }
                about.problem = first_of(&problems);
                return about;
            }
        };
        let one = &merged.connection;
        about.title.clone_from(&one.title);
        about.uses = Some(one.uses.clone());
        about.off = merged.off;
        let connector = connectors.get(&one.uses);
        let connector = connector.and_then(|found| found.connector.as_ref().ok());
        // Only what has a kind can be asked at all.
        if connector.is_some_and(|connector| kind_of(connector).is_some()) {
            about.lacks = titles_of(connector, &one.lacks);
        }
        if merged.gone {
            about.problem = Some("The shared file of this connection is gone.".to_owned());
        } else if !merged.made_plain.is_empty() {
            about.problem = first_of(&[made_plain(self.your_file(&about.name), &merged)]);
        } else if !merged.off && one.lacks.is_empty() {
            match self.current_connection(&about.name, &merged, connectors) {
                Ok(asked) => about.waits_for_yes = !self.may(&about.name, &asked),
                Err(problem) => about.problem = first_of(&[*problem]),
            }
        }
        about
    }
}
