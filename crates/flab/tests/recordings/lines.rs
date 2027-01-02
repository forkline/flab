//! A line of a recording, and what tells one line of Flab's from another.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One line of a recording.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    /// The first line: which engine it is, and its version.
    Of { of: String, version: String },
    /// Flab said something of this kind. With the id that the request has in the recording, if it
    /// is one that the engine answers.
    Flab {
        flab: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<Value>,
    },
    /// The engine said this.
    Engine { engine: Value },
}

/// What a line of Flab's is, without what differs from one time to the next. What a person chose is
/// part of it, so that a recording doesn't go on if Flab says something else.
pub fn kind(line: &Value) -> String {
    let text = |at: &str| line.pointer(at).and_then(Value::as_str).unwrap_or_default();
    // ACP.
    if let Some(method) = line["method"].as_str() {
        return match method {
            "session/set_config_option" => {
                let (id, value) = (text("/params/configId"), text("/params/value"));
                format!("{method} {id}={value}")
            }
            _ => method.to_owned(),
        };
    }
    match line["type"].as_str() {
        // Claude Code's stream of JSON lines.
        Some("control_request") => {
            let subtype = text("/request/subtype");
            let chosen = [text("/request/mode"), text("/request/model")].concat();
            format!("{subtype} {chosen}").trim_end().to_owned()
        }
        Some("control_response") => {
            let id = text("/response/request_id");
            let behavior = text("/response/response/behavior");
            format!("answer {id} {behavior}").trim_end().to_owned()
        }
        Some(other) => other.to_owned(),
        // An answer to a request of the engine's.
        None => {
            let chosen = text("/result/outcome/optionId");
            let chosen = [chosen, text("/result/action")].concat();
            format!("answer {} {chosen}", line["id"])
                .trim_end()
                .to_owned()
        }
    }
}
