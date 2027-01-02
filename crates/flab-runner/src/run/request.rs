use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flab_factory::{Factory, Work, Worker};
use serde::{Deserialize, Serialize};

use crate::{Check, Error, Permissions, Result, Stage, at, record};

const FILE: &str = "run.json";
/// How many characters of a branch name come from the work item's title.
const NAME_LIMIT: usize = 40;

/// What to run. A copy is kept in the run folder, so later changes to the factory or the product
/// don't affect the run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub factory: Factory,
    /// The checks that the product defines.
    pub checks: Vec<flab_factory::Check>,
    /// The user's repository. It is only read.
    pub repository: PathBuf,
    /// Where to start from. Any name git understands; it is pinned to a full hash.
    pub commit: String,
    pub work_item: String,
    /// What the workers read about the goal that the item is for, whole and with its headings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// What the workers read about the notes of the product, word for word.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// For each engine that the workers name, the command that speaks ACP on stdin and stdout.
    pub engines: BTreeMap<String, Vec<String>>,
    /// How long an engine may take for one turn. More than that counts as not answering.
    pub turn_timeout_seconds: u64,
    /// How long each check, and the command of a `run` stage, may take.
    pub command_timeout_seconds: u64,
    /// The commands that a worker's engine may run when it asks, each written exactly so. Every other
    /// request for permission is rejected. Only Flab's own code fills this in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed_commands: Vec<String>,
    /// When a person answers "continue" for a visits limit, every stage gets as much again.
    /// Old runs that were recorded before this change have no such field, and keep their old
    /// meaning: "continue" gives as much again only to the stage that was asked about.
    #[serde(default)]
    pub continue_counts_all_stages: bool,
    /// The commit came from elsewhere. It is in [`FETCHED`](super::FETCHED) in the run's folder, and
    /// the repository may not have it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_fetched: bool,
    /// What prepares each working copy of the run, as the product named it and a person allowed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepare: Option<crate::Preparation>,
}

impl Request {
    /// Finds everything that would stop the run half way, and reports all of it.
    pub(super) fn validate(&self) -> Result<()> {
        let mut problems = Vec::new();
        if self.title().is_empty() {
            problems.push("the work item is empty".to_owned());
        }
        for stage in &self.factory.stages {
            let name = &stage.name;
            match &stage.work {
                Work::Worker { worker, checks } => {
                    let engine = &self.worker(worker).engine;
                    if self.engines.get(engine).is_none_or(Vec::is_empty) {
                        problems.push(format!(
                            "stage `{name}` needs the engine `{engine}`, and there is no command for it"
                        ));
                    }
                    problems.extend(self.missing(name, checks));
                }
                Work::Checks { checks } => problems.extend(self.missing(name, checks)),
                Work::Foreman { .. } => problems.push(format!(
                    "stage `{name}` needs a foreman, which Flab can't run yet"
                )),
                Work::Run { .. } | Work::Ask { .. } => {}
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(Error::Invalid(problems.join("\n")))
        }
    }

    fn missing(&self, stage: &str, checks: &[String]) -> impl Iterator<Item = String> {
        let missing = checks.iter().filter(|check| self.check(check).is_none());
        missing.map(move |check| {
            format!("stage `{stage}` needs the check `{check}`, which the product doesn't define")
        })
    }

    pub(super) fn title(&self) -> &str {
        title(&self.work_item)
    }

    /// The title as a branch name, without the part before the slash.
    pub(super) fn short_name(&self) -> String {
        let name = short_name(self.title());
        if name.is_empty() {
            self.factory.name.clone()
        } else {
            name
        }
    }

    pub(super) fn stage(&self, name: &str) -> &flab_factory::Stage {
        let stage = self.factory.stage(name);
        stage.expect("a loaded factory leads only to its own stages")
    }

    pub(super) fn worker(&self, name: &str) -> &Worker {
        let worker = self.factory.workers.get(name);
        worker.expect("a loaded factory names only its own workers")
    }

    fn check(&self, name: &str) -> Option<&flab_factory::Check> {
        self.checks.iter().find(|check| check.name == name)
    }

    /// What one attempt at a stage needs. A stage without a worker has no engine.
    pub(super) fn attempt(&self, stage: &flab_factory::Stage, prompt: String) -> Stage {
        let (worker, checks) = match &stage.work {
            Work::Worker { worker, checks } => (Some(self.worker(worker)), checks.as_slice()),
            Work::Checks { checks } => (None, checks.as_slice()),
            _ => (None, [].as_slice()),
        };
        let checks = checks.iter().filter_map(|name| self.check(name));
        Stage {
            prepare: self.prepare.clone(),
            repository: self.repository.clone(),
            commit: self.commit.clone(),
            engine: worker
                .map(|worker| self.engines[&worker.engine].clone())
                .unwrap_or_default(),
            model: worker.and_then(|worker| worker.model.clone()),
            mode: worker.and_then(|worker| worker.mode.clone()),
            // What a stranger wrote doesn't get more than writing files, unless the worker says so.
            own_mode: !self.is_fetched,
            prompt,
            permissions: match self.allowed_commands.as_slice() {
                [] => Permissions::Reject,
                commands => Permissions::Commands(commands.to_vec()),
            },
            timeout_seconds: self.turn_timeout_seconds,
            checks: checks
                .map(|check| Check {
                    name: check.name.clone(),
                    command: check.command.clone(),
                    timeout_seconds: self.command_timeout_seconds,
                })
                .collect(),
        }
    }

    /// Written in one step, so the file is either complete or missing.
    pub(super) fn save(&self, run_dir: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(self).expect("a request is valid JSON");
        record::write_whole(&run_dir.join(FILE), &json)
    }

    /// Reads the copy in the run folder.
    pub fn load(run_dir: &Path) -> Result<Self> {
        let path = run_dir.join(FILE);
        let json = fs::read(&path).map_err(at(&path))?;
        serde_json::from_slice(&json)
            .map_err(|error| Error::Invalid(format!("{}: {error}", path.display())))
    }
}

/// The first line of a work item that says something.
pub fn title(work_item: &str) -> &str {
    let lines = work_item.lines();
    let mut lines = lines.map(|line| line.trim_start_matches(['#', ' ']).trim());
    lines.find(|line| !line.is_empty()).unwrap_or_default()
}

/// The first words of a title as a name for a branch. Empty if it has no letters or digits.
pub(crate) fn short_name(title: &str) -> String {
    let title = title.to_lowercase();
    let words = title.split(|c: char| !c.is_alphanumeric());
    let mut name = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        if name.is_empty() {
            name.extend(word.chars().take(NAME_LIMIT));
        } else if name.chars().count() + 1 + word.chars().count() <= NAME_LIMIT {
            name = format!("{name}-{word}");
        } else {
            break;
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Request {
        let factory =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factories/feature");
        Request {
            prepare: None,
            factory: Factory::load(&factory).unwrap(),
            checks: Vec::new(),
            repository: PathBuf::new(),
            commit: String::new(),
            work_item: String::new(),
            goal: None,
            notes: None,
            engines: BTreeMap::new(),
            turn_timeout_seconds: 1,
            command_timeout_seconds: 1,
            allowed_commands: Vec::new(),
            continue_counts_all_stages: true,
            is_fetched: false,
        }
    }

    #[test]
    fn what_came_from_elsewhere_does_not_get_the_persons_own_mode() {
        let mut request = request();
        for worker in request.factory.workers.values() {
            let command = vec!["an-engine".to_owned()];
            request.engines.insert(worker.engine.clone(), command);
        }
        let stage = request.factory.stages[0].clone();
        assert!(request.attempt(&stage, String::new()).own_mode);
        request.is_fetched = true;
        assert!(!request.attempt(&stage, String::new()).own_mode);
    }

    #[test]
    fn a_branch_is_named_after_the_first_line_of_the_work_item() {
        let mut request = request();
        for (work_item, title, name) in [
            (
                "\n# Fix receipt rounding\nMore",
                "Fix receipt rounding",
                "fix-receipt-rounding",
            ),
            ("../../HEAD.lock~1", "../../HEAD.lock~1", "head-lock-1"),
            ("Añade 1 €", "Añade 1 €", "añade-1"),
            ("🚀", "🚀", "feature"),
            (
                "One two three four five six seven eight nine",
                "One two three four five six seven eight nine",
                "one-two-three-four-five-six-seven-eight",
            ),
            ("#\n \n", "", "feature"),
        ] {
            request.work_item = work_item.to_owned();
            assert_eq!(request.title(), title);
            assert_eq!(request.short_name(), name);
        }
    }
}
