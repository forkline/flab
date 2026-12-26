//! What a person chose on Flab's page and the runner has to know. It is `choices.json` in the data
//! folder, which only Flab writes. `settings.json` is the person's own file.

use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, at, record};

const FILE: &str = "choices.json";

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Choices {
    /// Whether the engine of a conversation is told that it can write `flab` blocks. See
    /// `docs/decisions/0028`. On until you choose otherwise.
    pub tell_agents_about_blocks: bool,
}

/// What holds for somebody who never chose.
impl Default for Choices {
    fn default() -> Self {
        Self {
            tell_agents_about_blocks: true,
        }
    }
}

impl Choices {
    /// Without the file, nothing is chosen, and the defaults hold.
    pub fn load(data: &Path) -> Result<Self> {
        let path = data.join(FILE);
        match fs::read(&path) {
            Ok(json) => serde_json::from_slice(&json)
                .map_err(|error| Error::Invalid(format!("{}: {error}", path.display()))),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(at(&path)(error)),
        }
    }

    pub fn save(&self, data: &Path) -> Result<()> {
        let json = serde_json::to_vec_pretty(self).expect("it is valid JSON");
        record::write_whole(&data.join(FILE), &json)
    }
}
