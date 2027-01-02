use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, at, record};

const FILE: &str = "stage.json";

/// What to run.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    /// The user's repository. It is only read.
    pub repository: PathBuf,
    /// Where to start from. Any name git understands; it is pinned to a full hash.
    pub commit: String,
    /// The command that speaks ACP on stdin and stdout, such as `["opencode", "acp"]`.
    pub engine: Vec<String>,
    /// The engine's own name for the model. Without it, the engine picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// One of the engine's own modes, which can limit what it may do. Without it, the engine picks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Without `mode`, the engine stays in the one that the person has set up, if it asks less than
    /// one that writes files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_mode: bool,
    pub prompt: String,
    #[serde(default)]
    pub permissions: Permissions,
    /// How long the engine may take, from starting it to the end of its turn.
    pub timeout_seconds: u64,
    #[serde(default)]
    pub checks: Vec<Check>,
    /// What prepares the working copy once it is made, before anything works in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepare: Option<crate::Preparation>,
}

/// A command that judges the work. Exit code 0 means it passed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// Also names the output file, so only letters, digits, `-`, `_` and `.`.
    pub name: String,
    /// Run by `sh` in the working copy.
    pub command: String,
    pub timeout_seconds: u64,
}

/// How to answer when the engine asks for permission.
///
/// What an engine asks about, and what it may do without asking, is up to its own configuration.
/// OpenCode's shell can write anywhere without asking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permissions {
    #[default]
    Reject,
    /// Allow each request by itself. Flab never picks an "always" option.
    Allow,
    /// Allow a request to run one of these commands in a shell, written exactly so, and reject every
    /// other one. Nothing of a shell is read: a command with anything added is another command.
    Commands(Vec<String>),
}

impl Stage {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.engine.is_empty() {
            return Err(Error::Invalid("the engine command is empty".into()));
        }
        let mut names = HashSet::new();
        for Check { name, .. } in &self.checks {
            let valid = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
            if name.is_empty() || !name.chars().all(valid) {
                return Err(Error::Invalid(format!("invalid check name {name:?}")));
            }
            if !names.insert(name) {
                return Err(Error::Invalid(format!("two checks are called {name:?}")));
            }
        }
        Ok(())
    }

    /// Written in one step, so the file is either complete or missing.
    pub(crate) fn save(&self, run_dir: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(self).expect("a stage is valid JSON");
        record::write_whole(&run_dir.join(FILE), &json)
    }

    pub(crate) fn load(run_dir: &Path) -> Result<Self> {
        let path = run_dir.join(FILE);
        let json = fs::read(&path).map_err(at(&path))?;
        serde_json::from_slice(&json)
            .map_err(|error| Error::Invalid(format!("{}: {error}", path.display())))
    }
}
