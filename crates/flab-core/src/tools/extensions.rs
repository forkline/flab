//! The extensions and workspaces of the person, as the recovery screen lists them. It looks at the
//! folders itself, so that it also works when nothing in them can be read or built.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use flab_factory::{
    ADDED_FILE, WORKSPACES, Workspace, connectors, read_workspace, workspace_files,
};

use super::Tools;
use crate::off::Extension;

/// A tool, a connector or a workspace that didn't come with Flab.
#[derive(Debug)]
pub struct Installed {
    pub kind: Extension,
    pub name: String,
    pub off: bool,
    /// Where it is in the Flab repository, such as `tools/notes`. Nothing for one from elsewhere.
    pub place: Option<String>,
    pub problems: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Extensions {
    pub list: Vec<Installed>,
    /// The Flab repository, if there is one.
    pub flab: Option<PathBuf>,
    /// What isn't about one of them.
    pub problems: Vec<String>,
}

impl Tools {
    pub fn extensions(&self) -> Extensions {
        let mut all = Extensions::default();
        let core = &self.shared.core;
        let off = core.off().unwrap_or_else(|error| {
            all.problems.push(format!(
                "Flab’s list of what is off can’t be read, so everything is on. Turning something \
                 off writes it anew. {error}"
            ));
            crate::Off::default()
        });
        all.flab = core.flab_folder().unwrap_or_else(|error| {
            all.problems
                .push(format!("Flab’s settings can’t be read. {error}"));
            None
        });
        let flab = all.flab.as_deref();
        if let Some(flab) = flab.filter(|flab| !flab.is_dir()) {
            all.problems
                .push(format!("There is no folder {}.", flab.display()));
        }
        let mut one = |kind, name: String, place: Option<String>, problems: Vec<String>| {
            all.list.push(Installed {
                off: off.has(kind, &name),
                kind,
                name,
                place,
                problems,
            });
        };

        let mut tools = BTreeSet::new();
        let own = flab.map(|flab| (flab.join("tools"), true));
        let more = self
            .shared
            .more
            .iter()
            .map(|folder| (folder.clone(), false));
        for (folder, is_own) in own.into_iter().chain(more) {
            for name in folders(&folder) {
                if !tools.insert(name.clone()) {
                    continue;
                }
                let state = self.state(&name);
                let problems = state.problems.iter().map(ToString::to_string).collect();
                let place = is_own.then(|| format!("tools/{name}"));
                one(Extension::Tool, name, place, problems);
            }
        }

        let found = connectors(flab);
        for (name, found) in found.into_iter().filter(|(_, one)| one.folder.is_some()) {
            let problems = found.connector.err().unwrap_or_default();
            let problems = problems.iter().map(ToString::to_string).collect();
            let place = format!("connectors/{name}");
            one(Extension::Connector, name, Some(place), problems);
        }

        // What is wrong in the lists is about no one of them.
        let others = self.added_as_listed();
        let list_problems = others.problems.iter().map(ToString::to_string);
        let mut others_names = BTreeSet::new();
        for (name, here) in others.names {
            if others_names.insert(name.clone()) {
                let place = (!here).then(|| ADDED_FILE.to_owned());
                one(Extension::Added, name, place, Vec::new());
            }
        }

        let (files, problems) = flab.map(workspace_files).unwrap_or_default();
        for file in files {
            let (workspace, mut found) = match &file.text {
                Ok(text) => read_workspace(text, &file.file),
                Err(problem) => (None, vec![problem.clone()]),
            };
            let mut wrong: Vec<String> = found.drain(..).map(|one| one.to_string()).collect();
            for panel in workspace.iter().flat_map(Workspace::panels) {
                wrong.extend(panel.mistake.clone());
                let named = panel
                    .tool
                    .as_deref()
                    .and_then(|tool| tool.strip_prefix("local/"));
                if let Some(tool) =
                    named.filter(|tool| panel.own.is_none() && !tools.contains(*tool))
                {
                    wrong.push(format!("It names the tool {tool:?}, which isn’t there."));
                }
            }
            let place = format!("{WORKSPACES}/{}.yaml", file.name);
            one(Extension::Workspace, file.name, Some(place), wrong);
        }
        all.problems.extend(list_problems);
        all.problems
            .extend(problems.iter().map(ToString::to_string));
        all
    }
}

/// The names of the folders in it, without hidden ones.
fn folders(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let folders = entries.filter(|entry| entry.path().is_dir());
    let names = folders.filter_map(|entry| entry.file_name().into_string().ok());
    let mut names: Vec<_> = names
        .filter(|name| !name.starts_with('.') && name != "node_modules")
        .collect();
    names.sort();
    names
}
