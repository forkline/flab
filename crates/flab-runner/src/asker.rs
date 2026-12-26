//! Who asked Flab for something. See `docs/decisions/0027`.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Who asked, as far as Flab can tell from the way they came in.
///
/// Whatever only the client says is in a field that starts with `claimed_`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asker {
    #[serde(flatten)]
    pub who: Who,
    /// Missing if Flab itself wanted it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Through>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "who", rename_all = "snake_case")]
pub enum Who {
    /// Flab's page asked with the key it got by signing in, and named no tool.
    Person,
    /// Flab's page asked with its key, and says that a tool wanted it. The core can't check which one.
    Tool { claimed_name: String },
    /// An agent asked with a key that Flab made for it.
    Agent(Worker),
    /// Someone or something that runs with your user account: you in a terminal, a script, or an
    /// agent. Flab can't tell which.
    Account,
    /// Flab itself, such as an automation.
    Flab,
}

/// Which agent it is, as the key says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Worker {
    /// In a run.
    Turn(Turn),
    /// The engine of a conversation, or an agent that it started. Flab can't tell these apart.
    Conversation { conversation: String },
}

/// The one time that an engine works on a stage, from its start to the end of its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub run: String,
    pub stage: String,
    pub visit: u64,
    pub attempt: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Through {
    /// Flab's page in the browser, which signed in.
    Page,
    /// A command in a terminal or a script.
    Command,
    /// The HTTP API, with the token of the data folder.
    Api,
    /// The operations for agents.
    Mcp,
}

impl Asker {
    /// Whoever ran a command.
    pub fn command() -> Self {
        Self {
            who: Who::Account,
            through: Some(Through::Command),
        }
    }

    /// Whoever used Flab's token.
    pub fn api() -> Self {
        Self {
            who: Who::Account,
            through: Some(Through::Api),
        }
    }

    /// The engine of a conversation, with one of Flab's operations.
    pub fn conversation(id: &str) -> Self {
        Self {
            who: Who::Agent(Worker::Conversation {
                conversation: id.to_owned(),
            }),
            through: Some(Through::Mcp),
        }
    }

    /// A page that signed in, for itself or for the tool that it names.
    pub fn page(claimed_tool: Option<String>) -> Self {
        Self {
            who: match claimed_tool {
                Some(claimed_name) => Who::Tool { claimed_name },
                None => Who::Person,
            },
            through: Some(Through::Page),
        }
    }
}

/// Reads who asked, if it is there and this version of Flab knows the kind. The rest of an event or a
/// file has to stay readable without it.
pub fn if_known<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Asker>, D::Error> {
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_is_only_a_claim_has_a_name_that_says_so() {
        let turn = Turn {
            run: "r".into(),
            stage: "build".into(),
            visit: 2,
            attempt: 3,
        };
        let agent = Asker {
            who: Who::Agent(Worker::Turn(turn)),
            through: Some(Through::Mcp),
        };
        let flab = Asker {
            who: Who::Flab,
            through: None,
        };
        for (asker, expected) in [
            (
                Asker::page(None),
                json!({"who": "person", "through": "page"}),
            ),
            (
                Asker::page(Some("board".into())),
                json!({"who": "tool", "claimed_name": "board", "through": "page"}),
            ),
            (
                Asker::command(),
                json!({"who": "account", "through": "command"}),
            ),
            (Asker::api(), json!({"who": "account", "through": "api"})),
            (
                agent,
                json!({"who": "agent", "run": "r", "stage": "build", "visit": 2, "attempt": 3, "through": "mcp"}),
            ),
            (
                Asker::conversation("c4p9"),
                json!({"who": "agent", "conversation": "c4p9", "through": "mcp"}),
            ),
            (flab, json!({"who": "flab"})),
        ] {
            assert_eq!(serde_json::to_value(&asker).unwrap(), expected);
            assert_eq!(serde_json::from_value::<Asker>(expected).unwrap(), asker);
        }
    }
}
