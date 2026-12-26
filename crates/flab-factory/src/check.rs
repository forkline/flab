use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    added::{ADDED_FILE, read_added},
    adds::{Installed, Registry},
    connections::{Found, connection_file, connections, connectors},
    connector::{Connection, Connector, not_added},
    factory::read_factory,
    fields::read_file,
    note::{MOST_NOTES, is_note_name, note_content, note_names, read_note},
    problem::{Problem, Reporter, quoted, suggest},
    product::read_product,
    setting::warning_about_value,
    tool::{TOOL_FILE, Tool, check_tool_name},
    workspace::{
        WORKSPACES, Workspace, WorkspaceFile, WorkspacePanel, check_workspace_name, read_workspace,
        workspace_files,
    },
};

/// The result of [`check`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// How many factories were read, valid or not.
    pub factories: usize,
    /// How many products were read, valid or not.
    pub products: usize,
    /// How many notes of products were read, valid or not.
    pub product_notes: usize,
    /// How many tools were read, valid or not.
    pub tools: usize,
    /// How many connectors were read, valid or not. Those inside Flab don't count.
    pub connectors: usize,
    /// How many connections were read, valid or not.
    pub connections: usize,
    /// How many workspaces were read, valid or not.
    pub workspaces: usize,
    /// How many extensions of others the Flab repository names. They aren't read.
    pub added: usize,
    /// The folders of those that are valid. Their code hasn't been looked at.
    pub valid_tools: Vec<PathBuf>,
    /// The folders of the connectors that are valid and not inside Flab, with each one. Their code
    /// hasn't been looked at.
    pub valid_connectors: Vec<(PathBuf, Connector)>,
    pub problems: Vec<Problem>,
    /// What is good to know and no mistake.
    pub notes: Vec<Problem>,
}

/// The folder of a product's notes.
pub const NOTES: &str = "notes";

/// Checks the folder of a factory, a tool or a connector, or everything in a Flab repository.
pub fn check(path: &Path) -> Report {
    if path.join("factory.yaml").is_file() {
        // `path` may be something like `.`, which doesn't say what the folder is called.
        let folder = path.canonicalize().ok();
        let name = folder.as_deref().and_then(Path::file_name);
        let name = name.map(|name| name.to_string_lossy());
        return Report {
            factories: 1,
            problems: read_factory(path, name.as_deref())
                .err()
                .unwrap_or_default(),
            ..Report::default()
        };
    }
    if is_connector(&path.join(TOOL_FILE)) {
        let mut report = Report {
            connectors: 1,
            ..Report::default()
        };
        match Connector::load(path) {
            Ok(one) => report.valid_connectors.push((path.to_owned(), one)),
            Err(problems) => report.problems = problems,
        }
        return report;
    }
    if path.join(TOOL_FILE).is_file() {
        let mut report = Report::default();
        check_tool(path, &mut report);
        return report;
    }

    let [factories_folder, products_folder, tools_folder] =
        ["factories", "products", "tools"].map(|name| path.join(name));
    let others = ["connectors", "connections", WORKSPACES].map(|name| path.join(name));
    if ![&factories_folder, &products_folder, &tools_folder]
        .into_iter()
        .chain(&others)
        .any(|folder| folder.is_dir())
    {
        let mut report = Reporter::new(path);
        report.add_unreadable(
            if path.exists() {
                "This is no factory, no tool and no Flab repository."
            } else {
                "This folder doesn't exist."
            },
            "Choose a folder with a `factory.yaml` or an `extension.yaml`, or one with \
             `factories/`, `products/`, `tools/`, `workspaces/`, `connectors/` or `connections/`.",
        );
        return Report {
            problems: report.finish(),
            ..Report::default()
        };
    }

    let mut problems = Vec::new();
    let factories = subfolders(&factories_folder, &mut problems);
    let products = subfolders(&products_folder, &mut problems);
    let factory_names: Vec<_> = factories.iter().map(String::as_str).collect();
    for name in &factories {
        let result = read_factory(&factories_folder.join(name), Some(name));
        problems.extend(result.err().unwrap_or_default());
    }
    for name in &products {
        let folder = products_folder.join(name);
        let result = read_product(&folder, Some(name), Some(&factory_names));
        problems.extend(result.err().unwrap_or_default());
    }
    let tools = subfolders(&tools_folder, &mut problems);
    let mut report = Report {
        factories: factories.len(),
        products: products.len(),
        problems,
        ..Report::default()
    };
    for name in &products {
        check_notes(&products_folder.join(name), &mut report);
    }
    let mut read = Vec::new();
    for name in &tools {
        let folder = tools_folder.join(name);
        match check_tool_name(name, &folder) {
            Some(problem) => {
                report.tools += 1;
                report.problems.push(problem);
            }
            None => read.push((
                name,
                folder.join(TOOL_FILE),
                check_tool(&folder, &mut report),
            )),
        }
    }
    let installed: Vec<_> = read
        .iter()
        .map(|(name, file, tool)| Installed {
            name: format!("local/{name}"),
            file: file.strip_prefix(".").unwrap_or(file).to_owned(),
            tool: tool.as_ref(),
        })
        .collect();
    report.problems.extend(Registry::new(&installed).1);
    let file = path.join(ADDED_FILE);
    let mut added = Vec::new();
    if file.symlink_metadata().is_ok() {
        let mut problem = Reporter::new(&file);
        let text = read_file(&file, &mut problem);
        report.problems.extend(problem.finish());
        let shown = file.strip_prefix(".").unwrap_or(&file);
        let (lines, problems) = read_added(&text.unwrap_or_default(), shown, false);
        report.added = lines.len();
        report.problems.extend(problems);
        added = lines;
    }
    let known = connectors(Some(path));
    for found in known.values().filter(|found| found.folder.is_some()) {
        report.connectors += 1;
        if let (Some(folder), Ok(one)) = (&found.folder, &found.connector) {
            report.valid_connectors.push((folder.clone(), one.clone()));
        }
        let problems = found.connector.as_ref().err();
        report
            .problems
            .extend(problems.into_iter().flatten().cloned());
    }
    let declared: BTreeMap<_, _> = read
        .iter()
        .filter_map(|(name, _, tool)| Some((format!("local/{name}"), tool.as_ref()?)))
        .collect();
    let (files, problems) = workspace_files(path);
    report.problems.extend(problems);
    for WorkspaceFile { name, file, text } in files {
        report.workspaces += 1;
        let file = path.join(file);
        let file = file.strip_prefix(".").unwrap_or(&file);
        report.problems.extend(check_workspace_name(&name, file));
        match text {
            Ok(text) => {
                let (workspace, problems) = read_workspace(&text, file);
                report.problems.extend(problems);
                for panel in workspace.iter().flat_map(Workspace::panels) {
                    check_values(panel, &declared, file, &mut report);
                }
            }
            Err(problem) => report.problems.push(Problem {
                file: file.to_owned(),
                ..problem
            }),
        }
    }
    for (name, found) in connections(Some(path), None, &known) {
        report.connections += 1;
        match found.merged {
            Ok(merged) => {
                let file = connection_file(path, &name);
                report
                    .notes
                    .extend(notes_of(&file, &merged.connection, &known));
            }
            // Whether this computer has it is no mistake of the file.
            Err(problems) => {
                let is_away = |problem: &Problem| {
                    added.iter().any(|line| {
                        let rest = problem.message.strip_prefix("The connector `");
                        let uses = rest.and_then(|rest| rest.split('`').next()).unwrap_or("");
                        problem.message == not_added(uses)
                            && uses.split('.').next() == Some(&line.name)
                    })
                };
                let (away, wrong): (Vec<_>, Vec<_>) = problems.into_iter().partition(is_away);
                report.problems.extend(wrong);
                report.notes.extend(away.into_iter().map(|problem| {
                    Problem {
                        message:
                            "It uses a connector of somebody else, and only a Flab that has it can \
                              read the settings."
                                .to_owned(),
                        fix: "Open it in Flab.".to_owned(),
                        ..problem
                    }
                }));
            }
        }
    }
    report
}

/// The values that a panel gives its tool, against what the tool declares, and what shouldn't be in
/// a file that others get.
fn check_values(
    panel: &WorkspacePanel,
    declared: &BTreeMap<String, &Tool>,
    file: &Path,
    report: &mut Report,
) {
    let Some(tool) = panel.tool.as_deref() else {
        return;
    };
    let home = std::env::var("HOME").ok();
    let known = declared
        .get(tool)
        .copied()
        .or(panel.own.as_deref())
        .map(|tool| tool.settings.as_slice());
    for (name, value) in &panel.settings {
        let line = panel.setting_lines.get(name).copied();
        let problem = |message: String, fix: String| Problem {
            file: file.to_owned(),
            line,
            message,
            fix,
        };
        if let Some(why) = warning_about_value(value, home.as_deref()) {
            report.notes.push(problem(
                format!("The setting `{name}` {why}."),
                "Take it out of the file, and set it in Flab's page for yourself.".to_owned(),
            ));
        }
        // Flab's own tools have no settings, and a tool that isn't here has its own mistake.
        if tool.starts_with("flab/") {
            report.notes.push(problem(
                format!("`{tool}` has no settings, so `{name}` does nothing."),
                "Remove it.".to_owned(),
            ));
            continue;
        }
        let Some(known) = known else { continue };
        let Some((_, setting)) = known.iter().find(|(one, _)| one == name) else {
            let names: Vec<_> = known.iter().map(|(one, _)| one.as_str()).collect();
            report.problems.push(problem(
                format!("`{tool}` has no setting `{name}`."),
                if names.is_empty() {
                    "Remove it.".to_owned()
                } else {
                    suggest(name, &names)
                },
            ));
            continue;
        };
        // The panel without code said this already.
        if panel.own.is_none() && !setting.choices.is_empty() && !setting.choices.contains(value) {
            let choices: Vec<_> = setting.choices.iter().map(String::as_str).collect();
            report.problems.push(problem(
                format!("`{name}` can't be `{value}`."),
                format!("Use one of: {}.", quoted(&choices)),
            ));
        }
    }
}

/// The notes of a product: the Markdown files in its `notes` folder.
fn check_notes(product: &Path, report: &mut Report) {
    let folder = product.join(NOTES);
    let mut files = match note_names(&folder) {
        Ok(files) => files,
        Err(error) => {
            let mut problem = Reporter::new(&folder);
            problem.add_unreadable(
                format!("This folder can't be read: {error}."),
                "Check that it is a folder and that you may read it.",
            );
            report.problems.extend(problem.finish());
            return;
        }
    };
    if files.len() > MOST_NOTES {
        let mut problem = Reporter::new(&folder);
        problem.add_unreadable(
            format!(
                "There are {} notes here, and Flab reads the first {MOST_NOTES} by name.",
                files.len()
            ),
            "Remove those that nobody needs any more.",
        );
        report.problems.extend(problem.finish());
        files.truncate(MOST_NOTES);
    }
    for name in files {
        let file = folder.join(format!("{name}.md"));
        let mut problem = Reporter::new(&file);
        report.product_notes += 1;
        if !is_note_name(&name) {
            problem.add_unreadable(
                format!("`{name}` can't be used as the name of a note."),
                "Name the file with 1 to 64 letters, digits, `-` and `_`, starting with a letter \
                 or digit.",
            );
        }
        match note_content(&file) {
            Ok(content) => {
                let file = file.strip_prefix(".").unwrap_or(&file);
                let read = read_note(&content, file);
                report.problems.extend(read.mistakes);
                report.notes.extend(read.warnings);
            }
            Err(why) => problem.add_unreadable(why, "Make it a text file in UTF-8."),
        }
        report.problems.extend(problem.finish());
    }
}

/// What each person has to say themselves, and a path that only fits one of them.
fn notes_of(
    file: &Path,
    connection: &Connection,
    connectors: &BTreeMap<String, Found>,
) -> Vec<Problem> {
    let found = connectors.get(&connection.uses);
    let connector = found.and_then(|found| found.connector.as_ref().ok());
    let note = |message: String, fix: &str| Problem {
        file: file.strip_prefix(".").unwrap_or(file).to_owned(),
        line: None,
        message,
        fix: fix.to_owned(),
    };
    let lacks = connection.lacks.iter().map(|name| {
        note(
            format!("`{name}` isn't said here, so each person has to set it."),
            "Flab asks them for it. Or add it here, if it's the same for everybody.",
        )
    });
    let home = std::env::var("HOME").ok().filter(|home| home.len() > 1);
    let settings = connector.into_iter().flat_map(|one| &one.settings);
    let paths = settings.filter_map(|(name, setting)| {
        let value = connection.settings.get(name)?;
        let in_home = value.starts_with("/home/")
            || value.starts_with("/Users/")
            || home.as_ref().is_some_and(|home| value.starts_with(home));
        (setting.secret.is_some() && in_home).then(|| {
            note(
                format!("`{name}` is a path with a home folder in it."),
                "Write it with `~/`, or leave it to each person.",
            )
        })
    });
    lacks.chain(paths).collect()
}

/// Whether this file says that it is one, however wrong the rest is.
pub fn is_connector(file: &Path) -> bool {
    let text = fs::read_to_string(file).unwrap_or_default();
    let mut lines = text.lines();
    lines.any(|line| {
        let kind = line.strip_prefix("kind:").map(str::trim);
        kind.is_some_and(|kind| kind.trim_matches(['"', '\'']) == "connector")
    })
}

fn check_tool(folder: &Path, report: &mut Report) -> Option<Tool> {
    report.tools += 1;
    match Tool::load(folder) {
        Ok(tool) => {
            report.valid_tools.push(folder.to_owned());
            Some(tool)
        }
        Err(problems) => {
            report.problems.extend(problems);
            None
        }
    }
}

/// The names of the folders in `folder`, sorted and without hidden ones.
fn subfolders(folder: &Path, problems: &mut Vec<Problem>) -> Vec<String> {
    if !folder.exists() {
        return Vec::new();
    }
    let entries = match fs::read_dir(folder).and_then(Iterator::collect::<Result<Vec<_>, _>>) {
        Ok(entries) => entries,
        Err(error) => {
            let mut report = Reporter::new(folder);
            report.add_unreadable(
                format!("This folder can't be read: {error}."),
                "Check that it is a folder and that you may read it.",
            );
            problems.extend(report.finish());
            return Vec::new();
        }
    };
    let mut names: Vec<_> = entries
        .iter()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    names
}
