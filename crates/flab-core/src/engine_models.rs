//! The models that each engine offers, for a person to choose from, and the usual one of each. See
//! `docs/decisions/0101-shared-and-yours.md#the-model-of-each-engine`.
//!
//! The lists are what [`flab_runner::offered`] kept in Flab's data folder, so they are there at
//! once. They can be old or incomplete, so a model can still be written by hand.

use std::collections::BTreeMap;

use flab_runner::Model;
use flab_runner::asker::Asker;
use jiff::Timestamp;
use serde::Serialize;

use crate::definitions::Settings;
use crate::{Core, Error, Result};

/// The models of one engine, as Flab last heard them.
#[derive(Debug, Serialize)]
pub struct EngineModels {
    /// The usual one of this engine, for a new conversation that names none. From `settings.json`.
    pub usual: Option<String>,
    /// When Flab heard the rest. `null` if it never did.
    pub at: Option<Timestamp>,
    /// The name and version that the engine gave for itself then.
    pub version: Option<String>,
    /// Whether it lets a model be chosen. `null` if Flab never heard it.
    pub choice: Option<bool>,
    /// The one that the engine uses unless somebody chooses another.
    pub own: Option<String>,
    pub models: Vec<Model>,
    /// The engine sent more than Flab keeps.
    pub more: bool,
}

#[derive(Debug, Serialize)]
pub struct AllModels {
    /// By the name of the engine.
    pub engines: BTreeMap<String, EngineModels>,
}

/// What came of asking an engine anew.
#[derive(Debug, Serialize)]
pub struct AskedModels {
    pub ok: bool,
    /// Why it didn't answer, in one sentence.
    pub said: Option<String>,
    /// As Flab has it now. Without an answer, as it was before.
    pub engine: EngineModels,
}

/// The one that asks an engine. Nobody else does while this is there.
pub(crate) struct Asking {
    core: Core,
    engine: String,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.core.busy_engines().remove(&self.engine);
    }
}

impl Core {
    /// Takes the one place for starting the engine of this name to ask it something.
    pub(crate) fn start_asking(&self, engine: &str) -> Result<Asking> {
        if !self.busy_engines().insert(engine.to_owned()) {
            return Err(Error::Conflict(format!(
                "Flab is asking the engine `{engine}` already. Wait for its answer"
            )));
        }
        Ok(Asking {
            core: self.clone(),
            engine: engine.to_owned(),
        })
    }

    fn of_engine(&self, settings: &Settings, name: &str, command: &[String]) -> EngineModels {
        let usual = settings.model_for(name, &settings.conversation);
        let Some(offered) = flab_runner::offered(self.data(), command) else {
            return EngineModels {
                usual,
                at: None,
                version: None,
                choice: None,
                own: None,
                models: Vec::new(),
                more: false,
            };
        };
        EngineModels {
            usual,
            at: Some(offered.at),
            version: offered.version,
            choice: Some(offered.choice),
            own: offered.own,
            models: offered.models,
            more: offered.more,
        }
    }

    /// The models of all engines. Starts nothing.
    pub fn engine_models(&self) -> Result<AllModels> {
        let settings = self.settings()?;
        let engines = settings
            .engines
            .iter()
            .map(|(name, command)| (name.clone(), self.of_engine(&settings, name, command)))
            .collect();
        Ok(AllModels { engines })
    }

    /// Asks an engine which models it has now, as [`Core::try_engine`] does: it opens a session and
    /// deletes it again, and nothing is asked of a model. Only for a person on Flab's page.
    pub async fn ask_engine_models(&self, name: &str, by: &Asker) -> Result<AskedModels> {
        let tried = self.try_engine(name, by).await?;
        let settings = self.settings()?;
        let command = settings.engines.get(name);
        let command =
            command.ok_or_else(|| Error::NotFound(format!("there is no engine `{name}`")))?;
        Ok(AskedModels {
            ok: tried.ok,
            said: tried.said,
            engine: self.of_engine(&settings, name, command),
        })
    }
}
