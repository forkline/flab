//! Mode, model and effort, as ACP's config options.

use serde_json::{Value, json};

/// The mode in which Claude Code asks about nothing.
pub const BYPASS: &str = "bypassPermissions";

/// Those of Claude Code 2.1.358, which it can't be asked for: the value, the name, and for Flab how
/// much it asks, where that can be said in one of its words.
const MODES: [(&str, &str, Option<&str>); 6] = [
    ("default", "Ask", Some("changes")),
    ("acceptEdits", "Accept edits", Some("files")),
    ("plan", "Plan", None),
    ("auto", "Auto", None),
    ("dontAsk", "Don't ask, refuse", None),
    (BYPASS, "Warning: asks nothing", Some("never")),
];

/// What the session uses now.
#[derive(Default)]
pub struct Options {
    /// As `claude` listed them.
    pub models: Vec<Value>,
    pub mode: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// An API key is used, so the person pays for what is used.
    pub paid: bool,
}

impl Options {
    pub fn list(&self) -> Value {
        let modes = MODES.iter().map(|&(value, name, asks)| {
            let mut about = json!({});
            if let Some(asks) = asks {
                about["flab/asks"] = asks.into();
            }
            if self.paid {
                about["flab/paidByUse"] = true.into();
            }
            json!({"value": value, "name": name, "_meta": about})
        });
        let mut all = vec![option("mode", "Mode", &self.mode, modes.collect())];
        let model = self.model.as_deref().unwrap_or("default");
        let models = self.models.iter().filter_map(|one| {
            let value = one["value"].as_str()?;
            let name = one["displayName"].as_str().unwrap_or(value);
            let description = one["description"].as_str();
            Some(json!({"value": value, "name": name, "description": description}))
        });
        all.push(option("model", "Model", model, models.collect()));
        let known = self
            .models
            .iter()
            .find(|one| one["value"] == model || one["resolvedModel"] == model);
        let levels = known.and_then(|one| one["supportedEffortLevels"].as_array());
        if let (Some(effort), Some(levels)) = (&self.effort, levels) {
            let levels = levels.iter().filter_map(Value::as_str);
            let levels = levels.map(|level| json!({"value": level, "name": level}));
            all.push(option("effort", "Effort", effort, levels.collect()));
        }
        all.into()
    }

    /// The request to `claude` that sets one of them.
    pub fn request(name: &str, value: &str) -> Option<Value> {
        Some(match name {
            "mode" => json!({"subtype": "set_permission_mode", "mode": value}),
            "model" => json!({"subtype": "set_model", "model": value}),
            "effort" => {
                json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": value}})
            }
            _ => return None,
        })
    }

    /// Takes over what was set. `claude` names the mode that it uses then.
    pub fn set(&mut self, name: &str, value: String, response: &Value) {
        match name {
            "mode" => self.mode = response["mode"].as_str().map_or(value, str::to_owned),
            "model" => self.model = Some(value),
            _ => self.effort = Some(value),
        }
    }
}

/// With the current value among the choices, also if it is none of them, such as the full name of a
/// model.
fn option(id: &str, name: &str, current: &str, mut choices: Vec<Value>) -> Value {
    if !choices.iter().any(|choice| choice["value"] == current) {
        choices.push(json!({"value": current, "name": current}));
    }
    json!({"id": id, "name": name, "type": "select", "currentValue": current, "options": choices})
}
