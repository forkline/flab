use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::{
    fields::{Fields, check_name, own_name, read_file, resolve, some_texts, text},
    limits::{ForemanLimits, Limits, read_foreman_limits, read_limits},
    problem::{Problem, Reporter, closest, quoted},
    worker::{Worker, read_worker},
    yaml::{self, Entry, Node, Value},
};

/// The outcome of a command that exits with 0, or of checks that all do.
pub const PASSED: &str = "passed";
/// The outcome of a command that doesn't exit with 0, or of checks when one doesn't.
pub const FAILED: &str = "failed";
/// The only outcome of a stage written with the short form `next: review`, unless commands decide
/// its outcome.
pub const FINISHED: &str = "finished";

const DONE: &str = "done";
const STOPPED: &str = "stopped";

const FACTORY_FILE: &str = "factory.yaml";
const STAGE_KINDS: [&str; 4] = ["worker", "run", "ask", "foreman"];
/// What a stage does that has none of [`STAGE_KINDS`]. In one with a worker, it is a part of it.
const CHECKS: &str = "checks";
const STAGE_FIELDS: [&str; 8] = [
    "worker", "checks", "run", "ask", "foreman", "workers", "limits", "next",
];

/// How work gets done: a validated `factory.yaml` with its workers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Factory {
    pub name: String,
    pub limits: Limits,
    /// The name of the first stage.
    pub start: String,
    /// In the order they were written.
    pub stages: Vec<Stage>,
    /// By name, which is the file name without `.md`.
    pub workers: BTreeMap<String, Worker>,
}

impl Factory {
    /// Whether an agent works in any of its stages.
    pub fn has_agents(&self) -> bool {
        let mut all = self.stages.iter();
        all.any(|stage| matches!(stage.work, Work::Worker { .. } | Work::Foreman { .. }))
    }
}

/// One step of a factory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    pub name: String,
    pub work: Work,
    /// Where each outcome leads, in the order they were written. There is at least one.
    ///
    /// When commands decide the outcome, these are exactly [`PASSED`] and [`FAILED`]. For such a
    /// stage, the short form `next: review` sends [`PASSED`] to `review` and [`FAILED`] to
    /// [`Target::Stopped`].
    pub next: Vec<Route>,
}

/// What a stage does, which also settles who picks its outcome.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// An agent works. The checks decide the outcome, or the agent if there are none.
    Worker { worker: String, checks: Vec<String> },
    /// The checks of the product run without an agent, and decide.
    Checks { checks: Vec<String> },
    /// A command runs, and its exit code decides.
    Run { command: String },
    /// A person decides.
    Ask { question: String },
    /// An agent delegates to the listed workers, and decides.
    Foreman {
        foreman: String,
        workers: Vec<String>,
        limits: ForemanLimits,
    },
}

/// Where one outcome leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    pub outcome: String,
    pub to: Target,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Stage(String),
    /// The run ends because the work is done.
    Done,
    /// The run ends without the work being done.
    Stopped,
}

impl Factory {
    /// Reads the factory in `folder`. On failure, returns every mistake found.
    ///
    /// The folder may have any name, so a version can be loaded from a temporary copy.
    pub fn load(folder: &Path) -> Result<Self, Vec<Problem>> {
        read_factory(folder, None)
    }

    pub fn stage(&self, name: &str) -> Option<&Stage> {
        self.stages.iter().find(|stage| stage.name == name)
    }
}

impl Stage {
    /// Where `outcome` leads, or `None` if this stage has no such outcome.
    pub fn target(&self, outcome: &str) -> Option<&Target> {
        let route = self.next.iter().find(|route| route.outcome == outcome)?;
        Some(&route.to)
    }
}

/// Like [`Factory::load`], but also checks the name if `expected_name` is given.
pub(crate) fn read_factory(
    folder: &Path,
    expected_name: Option<&str>,
) -> Result<Factory, Vec<Problem>> {
    read_factory_with(folder, expected_name, None, Links::Follow)
}

/// What `flab check` says about the factory in `folder` if this is the text of its `factory.yaml`.
/// Its workers are read from the folder, but never through a link: what this says goes to the page
/// and to tools, and whoever reads it there may not read what a link leads to.
pub fn check_factory_text(folder: &Path, expected_name: Option<&str>, text: &str) -> Vec<Problem> {
    read_factory_with(folder, expected_name, Some(text), Links::Leave)
        .err()
        .unwrap_or_default()
}

/// The workers of the factory in `folder` that have no mistakes, by name. Like
/// [`check_factory_text`], it reads none through a link.
pub fn workers_of(folder: &Path) -> BTreeMap<String, Worker> {
    let (workers, _) = read_workers(folder, Links::Leave);
    let valid = workers.unwrap_or_default().into_iter();
    valid
        .filter_map(|(name, worker)| Some((name, worker?)))
        .collect()
}

/// What to do with workers that are behind a link.
#[derive(Clone, Copy, PartialEq)]
enum Links {
    Follow,
    Leave,
}

/// With `text`, the file isn't read.
fn read_factory_with(
    folder: &Path,
    expected_name: Option<&str>,
    text: Option<&str>,
    links: Links,
) -> Result<Factory, Vec<Problem>> {
    let (workers, worker_problems) = read_workers(folder, links);
    let file = folder.join(FACTORY_FILE);
    let mut report = Reporter::new(&file);
    let content = match text {
        Some(text) => Some(text.strip_prefix('\u{feff}').unwrap_or(text).to_owned()),
        None => read_file(&file, &mut report),
    };
    let factory =
        content.and_then(|content| read_definition(&content, expected_name, workers, &mut report));
    let mut problems = report.finish();
    problems.extend(worker_problems);
    match factory {
        Some(factory) if problems.is_empty() => Ok(factory),
        _ => {
            debug_assert!(!problems.is_empty(), "failed without saying why");
            Err(problems)
        }
    }
}

/// Workers by name. A worker with mistakes is `None`, so that stages can still refer to it.
type Workers = BTreeMap<String, Option<Worker>>;

/// `None` if the folder of the workers is behind a link that was left alone, so that nobody knows
/// which there are.
fn read_workers(factory: &Path, links: Links) -> (Option<Workers>, Vec<Problem>) {
    let folder = &factory.join("workers");
    // The folder of all factories, of this one, and of its workers.
    let way = [factory.parent(), Some(factory), Some(folder.as_path())];
    if links == Links::Leave && way.into_iter().flatten().any(Path::is_symlink) {
        return (None, vec![linked(folder)]);
    }
    let mut workers = Workers::new();
    let mut problems = Vec::new();
    let entries = fs::read_dir(folder).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let mut paths: Vec<_> = match entries {
        Ok(entries) => entries.iter().map(fs::DirEntry::path).collect(),
        // A factory without agents is fine. If one is missing, the stage that needs it says so.
        Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
        Err(error) => {
            let mut report = Reporter::new(folder);
            report.add_unreadable(
                format!("This folder can't be read: {error}."),
                "Check that it is a folder and that you may read it.",
            );
            problems = report.finish();
            Vec::new()
        }
    };
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "md"));
    paths.sort();
    for path in paths {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let mut report = Reporter::new(&path);
        check_name(&name, 1, "a worker's file name", &mut report);
        let worker = if links == Links::Leave && path.is_symlink() {
            problems.push(linked(&path));
            None
        } else {
            read_worker(&path, &mut report)
        };
        workers.insert(name.into_owned(), worker);
        problems.extend(report.finish());
    }
    (Some(workers), problems)
}

fn linked(path: &Path) -> Problem {
    Problem {
        file: path.to_owned(),
        line: None,
        message: "It is a link, and Flab only reads workers that are really there.".to_owned(),
        fix: "Put the files themselves there.".to_owned(),
    }
}

/// What a stage can refer to.
struct Names<'a> {
    stages: Vec<&'a str>,
    /// `None` if they weren't read, so every name may be one.
    workers: Option<Vec<&'a str>>,
    /// Workers that lead a foreman stage.
    foremen: BTreeSet<String>,
}

fn read_definition(
    content: &str,
    expected_name: Option<&str>,
    workers: Option<Workers>,
    report: &mut Reporter,
) -> Option<Factory> {
    let node = yaml::parse(content, 1, report)?;
    let known = ["name", "limits", "start", "stages"];
    let mut fields = Fields::read(node, 1, "a factory", &known, report)?;
    let name = own_name(&mut fields, expected_name, report);
    let limits = fields
        .take("limits")
        .map(|node| read_limits(node, report))
        .unwrap_or_default();
    let stages = fields
        .require(
            "stages",
            "stages: { build: { worker: builder, next: done } }",
            report,
        )
        .and_then(|node| stage_entries(node, report));
    let Some(entries) = stages else {
        fields.require("start", "start: build", report);
        return None;
    };

    let stage_names: Vec<_> = entries.iter().map(|entry| entry.key.clone()).collect();
    let names = Names {
        stages: stage_names.iter().map(String::as_str).collect(),
        workers: workers
            .as_ref()
            .map(|workers| workers.keys().map(String::as_str).collect()),
        foremen: entries.iter().filter_map(foreman_of).collect(),
    };
    let start = fields
        .require("start", &format!("start: {}", names.stages[0]), report)
        .and_then(|node| {
            let line = node.line;
            let start = text(node, "`start`", report)?;
            let message = format!("`start` is `{start}`, but there is no such stage.");
            resolve(&start, &names.stages, line, message, report)
        });

    let mut stages = Vec::new();
    let mut graph = Graph::new();
    for Entry { key, line, value } in entries {
        let (work, next) = read_stage(&key, line, value, &limits, &names, report);
        graph.insert(key.clone(), (line, next.clone()));
        if let (Some(work), Some(next)) = (work, next) {
            stages.push(Stage {
                name: key,
                work,
                next,
            });
        }
    }
    let start = start?;
    check_paths(&start, &graph, report);
    Some(Factory {
        name: name?,
        limits,
        start,
        stages,
        workers: workers
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(name, worker)| Some((name, worker?)))
            .collect(),
    })
}

/// Returns the stages, of which there is at least one.
fn stage_entries(node: Node, report: &mut Reporter) -> Option<Vec<Entry>> {
    match node.value {
        Value::Map(entries) if !entries.is_empty() => {
            for Entry { key, line, .. } in &entries {
                if key == DONE || key == STOPPED {
                    report.add(
                        *line,
                        format!("A stage can't be called `{key}`, because that name ends the run."),
                        "Give the stage another name.",
                    );
                } else {
                    check_name(key, *line, "a stage name", report);
                }
            }
            Some(entries)
        }
        Value::Invalid => None,
        _ => {
            report.add(
                node.line,
                "`stages` has no stages.",
                "Write each stage as its name followed by its fields, such as `build: { worker: builder, next: done }`.",
            );
            None
        }
    }
}

fn foreman_of(stage: &Entry) -> Option<String> {
    let Value::Map(fields) = &stage.value.value else {
        return None;
    };
    let foreman = fields.iter().find(|field| field.key == "foreman")?;
    match &foreman.value.value {
        Value::Text(name) => Some(name.clone()),
        _ => None,
    }
}

/// Reads what a stage does and where it leads. Either can be unusable without the other being so.
fn read_stage(
    name: &str,
    line: usize,
    node: Node,
    run_limits: &Limits,
    names: &Names,
    report: &mut Reporter,
) -> (Option<Work>, Option<Vec<Route>>) {
    let owner = format!("stage `{name}`");
    let Some(mut fields) = Fields::read(node, line, &owner, &STAGE_FIELDS, report) else {
        return (None, None);
    };
    let kinds: Vec<_> = STAGE_KINDS
        .into_iter()
        .filter(|kind| fields.has(kind))
        .collect();
    let only_checks = kinds.is_empty() && fields.has(CHECKS);
    let kind = kinds.first().copied().or(only_checks.then_some(CHECKS));
    match kinds.len() {
        0 if only_checks => {}
        0 => report.add(
            line,
            format!("Stage `{name}` doesn't say what it does."),
            format!("Add one of {}, `{CHECKS}`.", quoted(&STAGE_KINDS)),
        ),
        1 => {}
        _ => report.add(
            line,
            format!(
                "Stage `{name}` does more than one thing: {}.",
                quoted(&kinds)
            ),
            "Keep one and move the others to their own stages.",
        ),
    }
    // With several kinds it isn't clear which one the other fields are for.
    if kinds.len() == 1 || only_checks {
        for (field, owner) in [
            (CHECKS, "worker"),
            ("workers", "foreman"),
            ("limits", "foreman"),
        ] {
            if fields.has(field) && kind != Some(owner) && kind != Some(field) {
                report.add(
                    fields.line_of(field),
                    format!("`{field}` only works in a stage with `{owner}`."),
                    match field {
                        "limits" => {
                            "Remove it, or move it to the top of the file to limit the whole run."
                        }
                        CHECKS => "Remove it, or give the checks a stage of their own.",
                        _ => "Remove it.",
                    },
                );
            }
        }
    }

    let commands_decide =
        only_checks || kinds == ["run"] || (kinds == ["worker"] && fields.has(CHECKS));
    let next = fields
        .require("next", "next: done", report)
        .and_then(|node| read_next(name, node, commands_decide, names, report));
    let work = kind.and_then(|kind| read_work(kind, &mut fields, run_limits, names, report));
    (work, next)
}

fn read_work(
    kind: &str,
    fields: &mut Fields,
    run_limits: &Limits,
    names: &Names,
    report: &mut Reporter,
) -> Option<Work> {
    let node = fields.take(kind)?;
    if kind == CHECKS {
        let checks = read_checks(node, report);
        return Some(Work::Checks { checks });
    }
    let line = node.line;
    let value = text(node, &format!("`{kind}`"), report);
    match kind {
        "run" => Some(Work::Run { command: value? }),
        "ask" => Some(Work::Ask { question: value? }),
        "worker" => {
            let checks = fields
                .take(CHECKS)
                .map(|node| read_checks(node, report))
                .unwrap_or_default();
            let worker = find_worker(&value?, line, names, report)?;
            Some(Work::Worker { worker, checks })
        }
        _ => {
            let limits = fields
                .take("limits")
                .map(|node| read_foreman_limits(node, run_limits, report))
                .unwrap_or_default();
            let foreman = value.and_then(|name| find_worker(&name, line, names, report));
            let workers = fields
                .require("workers", "workers: [builder]", report)
                .map(|node| read_team(node, foreman.as_deref(), names, report));
            Some(Work::Foreman {
                foreman: foreman?,
                workers: workers?,
                limits,
            })
        }
    }
}

fn read_checks(node: Node, report: &mut Reporter) -> Vec<String> {
    let mut checks = Vec::new();
    for (check, line) in some_texts(node, "`checks`", report) {
        check_name(&check, line, "the name of a check", report);
        checks.push(check);
    }
    checks
}

/// Reads the workers that a foreman may start.
fn read_team(
    node: Node,
    foreman: Option<&str>,
    names: &Names,
    report: &mut Reporter,
) -> Vec<String> {
    let mut team = Vec::new();
    for (name, line) in some_texts(node, "`workers`", report) {
        let Some(worker) = find_worker(&name, line, names, report) else {
            continue;
        };
        if Some(worker.as_str()) == foreman {
            report.add(
                line,
                format!("The foreman `{worker}` lists itself as a worker."),
                "Remove it from `workers`.",
            );
        } else if names.foremen.contains(&worker) {
            report.add(
                line,
                format!("`{worker}` is a foreman, and a foreman can't start another one."),
                "Remove it from `workers`, or give its stage a different foreman.",
            );
        }
        team.push(worker);
    }
    team
}

fn find_worker(name: &str, line: usize, names: &Names, report: &mut Reporter) -> Option<String> {
    let Some(known) = &names.workers else {
        return Some(name.to_owned());
    };
    let message = format!("There is no worker `{name}` (`workers/{name}.md`).");
    resolve(name, known, line, message, report)
}

/// Returns `None` if it isn't certain where every outcome leads.
fn read_next(
    stage: &str,
    node: Node,
    commands_decide: bool,
    names: &Names,
    report: &mut Reporter,
) -> Option<Vec<Route>> {
    let line = node.line;
    let entries = match node.value {
        Value::Text(_) => {
            let to = read_target(node, "`next`", names, report)?;
            return Some(if commands_decide {
                vec![route(PASSED, to), route(FAILED, Target::Stopped)]
            } else {
                vec![route(FINISHED, to)]
            });
        }
        Value::Map(entries) if !entries.is_empty() => entries,
        Value::Invalid => return None,
        Value::Map(_) | Value::List(_) => {
            report.add(
                line,
                format!("`next` doesn't say where stage `{stage}` leads."),
                "Write a stage name, or each outcome with a stage, such as `{ approved: done, changes: build }`.",
            );
            return None;
        }
    };
    if commands_decide {
        check_command_outcomes(stage, line, &entries, report);
        if entries.len() < 2 {
            return None;
        }
    }
    let mut routes = Some(Vec::new());
    for Entry { key, line, value } in entries {
        check_name(&key, line, "an outcome", report);
        let to = read_target(value, &format!("`{key}`"), names, report);
        routes = routes.zip(to).map(|(mut routes, to)| {
            routes.push(route(&key, to));
            routes
        });
    }
    routes
}

/// Checks that the outcomes are exactly the two that commands can have.
fn check_command_outcomes(stage: &str, line: usize, entries: &[Entry], report: &mut Reporter) {
    let missing: Vec<_> = [PASSED, FAILED]
        .into_iter()
        .filter(|outcome| entries.iter().all(|entry| entry.key != *outcome))
        .collect();
    let wrong = entries
        .iter()
        .find(|entry| entry.key != PASSED && entry.key != FAILED);
    let fix = match wrong {
        None if missing.is_empty() => return,
        None => format!("Say where {} leads too.", quoted(&missing)),
        Some(entry) => match closest(&entry.key, &missing) {
            Some(outcome) => format!("Did you mean `{outcome}` instead of `{}`?", entry.key),
            None => format!(
                "Replace `{}`, or let a person or an agent decide.",
                entry.key
            ),
        },
    };
    report.add(
        wrong.map_or(line, |entry| entry.line),
        format!(
            "The outcomes of stage `{stage}` have to be `passed` and `failed`, because commands decide them."
        ),
        fix,
    );
}

fn route(outcome: &str, to: Target) -> Route {
    Route {
        outcome: outcome.to_owned(),
        to,
    }
}

fn read_target(node: Node, what: &str, names: &Names, report: &mut Reporter) -> Option<Target> {
    let line = node.line;
    let name = text(node, what, report)?;
    let stages = names.stages.iter().copied();
    let known: Vec<_> = stages
        .filter(|stage| ![DONE, STOPPED].contains(stage))
        .chain([DONE, STOPPED])
        .collect();
    let message = format!("{what} leads to `{name}`, but there is no such stage.");
    Some(
        match resolve(&name, &known, line, message, report)?.as_str() {
            DONE => Target::Done,
            STOPPED => Target::Stopped,
            stage => Target::Stage(stage.to_owned()),
        },
    )
}

/// The line of each stage and where it leads, or `None` if that isn't certain.
type Graph = BTreeMap<String, (usize, Option<Vec<Route>>)>;

/// Checks that the run can get to every stage and to `done`.
fn check_paths(start: &str, graph: &Graph, report: &mut Reporter) {
    let mut reached = BTreeSet::new();
    let mut pending = vec![start];
    let mut done = false;
    while let Some(name) = pending.pop() {
        if !reached.insert(name) {
            continue;
        }
        let Some((_, Some(routes))) = graph.get(name) else {
            // This stage may lead anywhere, so anything said about the rest could be wrong.
            return;
        };
        for route in routes {
            match &route.to {
                Target::Stage(stage) => pending.push(stage),
                Target::Done => done = true,
                Target::Stopped => {}
            }
        }
    }
    for (name, (line, _)) in graph {
        let reserved = name == DONE || name == STOPPED;
        if !reserved && !reached.contains(name.as_str()) {
            report.add(
                *line,
                format!("Nothing leads to stage `{name}`."),
                "Send an outcome of a stage that is used to it, or remove it.",
            );
        }
    }
    if !done {
        report.add(
            graph[start].0,
            format!("The run can never reach `done` from the first stage, `{start}`."),
            "Send at least one outcome to `done`.",
        );
    }
}
