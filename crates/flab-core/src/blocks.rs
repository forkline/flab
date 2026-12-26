//! What agents are told about `flab` blocks in their answers, and the setting for it. See
//! `docs/decisions/0028` and `docs/blocks-in-answers.md`.
//!
//! The texts are compared with the reader that draws the blocks, in `ui/tests/instruction-unit.spec.ts`.

use flab_runner::asker::{Asker, Who};
use flab_runner::talk::Choices;
use serde::Serialize;

use crate::{Core, Error, Result};

/// The few lines that go into the instructions of `flab mcp`, if agents are told.
pub const FEW: &str = include_str!("blocks/few.md").trim_ascii_end();
/// What `blocks_in_answers` returns.
pub const WHOLE: &str = include_str!("blocks/whole.md").trim_ascii_end();
/// Only `plan` and `choice`, for an agent that has no `flab mcp`, such as a foreman elsewhere.
pub const SHORT: &str = include_str!("blocks/short.md").trim_ascii_end();

/// What Settings shows.
#[derive(Debug, Serialize)]
pub struct AgentBlocks {
    /// Whether agents in conversations are told.
    pub tell: bool,
    /// After how long an engine ends that nobody uses. `None` if it doesn't.
    pub idle_minutes: Option<f64>,
    /// What to copy for an agent elsewhere.
    pub instruction: &'static str,
}

impl Core {
    pub fn agent_blocks(&self) -> Result<AgentBlocks> {
        Ok(AgentBlocks {
            tell: Choices::load(self.data())?.tell_agents_about_blocks,
            idle_minutes: self.settings()?.idle_minutes,
            instruction: SHORT,
        })
    }

    /// Only you can say what agents are told. It counts from the next start of an engine.
    pub fn tell_agents_about_blocks(&self, tell: bool, by: &Asker) -> Result<()> {
        if !matches!(by.who, Who::Person | Who::Account) {
            let message = "only a person can change what agents are told";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        // A file that can't be read is replaced, so that the setting works again.
        let mut choices = Choices::load(self.data()).unwrap_or_default();
        choices.tell_agents_about_blocks = tell;
        choices.save(self.data())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use flab_runner::asker::{Turn, Worker};

    use super::*;

    #[test]
    fn only_a_person_says_what_agents_are_told() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let turn = Turn {
            run: "r".into(),
            stage: "s".into(),
            visit: 1,
            attempt: 1,
        };
        for who in [
            Who::Tool {
                claimed_name: "a".into(),
            },
            Who::Agent(Worker::Turn(turn)),
            Who::Flab,
        ] {
            let by = Asker { who, through: None };
            let refused = core.tell_agents_about_blocks(true, &by);
            assert!(matches!(refused, Err(Error::NotAllowed(_))), "{refused:?}");
            // Nobody chose, so they are told.
            assert!(core.agent_blocks().unwrap().tell);
        }
        core.tell_agents_about_blocks(false, &Asker::command())
            .unwrap();
        assert!(!core.agent_blocks().unwrap().tell);
        core.tell_agents_about_blocks(true, &Asker::command())
            .unwrap();
        assert!(core.agent_blocks().unwrap().tell);
    }

    #[test]
    fn who_chose_off_stays_off_and_an_empty_file_is_no_choice() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let file = core.data().join("choices.json");
        std::fs::write(&file, "{}").unwrap();
        assert!(core.agent_blocks().unwrap().tell);
        std::fs::write(&file, r#"{"tell_agents_about_blocks": false}"#).unwrap();
        assert!(!core.agent_blocks().unwrap().tell);
    }

    #[test]
    fn a_damaged_file_of_choices_is_said_and_can_be_written_again() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("flab");
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        std::fs::write(core.data().join("choices.json"), "{").unwrap();
        assert!(core.agent_blocks().is_err());
        core.tell_agents_about_blocks(true, &Asker::command())
            .unwrap();
        assert!(core.agent_blocks().unwrap().tell);
    }
}
