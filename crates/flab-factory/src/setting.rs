//! What can be set on a tool or a panel: `settings` in its `extension.yaml`, or in a panel of a
//! workspace. See `docs/decisions/0101-shared-and-yours.md#4-settings-of-a-tool-different-behaviour-at-x`.

use serde::{Deserialize, Serialize};

use crate::{
    adds::read_yes_or_no,
    fields::{Fields, check_name, some_texts, text},
    note::looks_secret,
    problem::Reporter,
    tool::{hides_text, read_advice, read_title},
    yaml::{Entry, Node, Value},
};

/// Of one value, as for a connection.
pub const LONGEST_SETTING_VALUE: usize = 1_000;
/// Settings of one tool.
pub const MOST_TOOL_SETTINGS: usize = 20;
const FIELDS: [&str; 5] = ["title", "hint", "advice", "optional", "choices"];

/// One line of text, or one of some choices. Said with the words that connectors have.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolSetting {
    pub title: String,
    /// An example.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// What to choose and why, in a sentence or two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
    /// It can be empty.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// The only values. The first is the usual one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}

/// Why this can't be the value of a setting, if it can't. A value that isn't one of the choices
/// is said where the choices are known.
pub fn check_setting_value(value: &str) -> Option<&'static str> {
    (value.contains(hides_text) || value.chars().count() > LONGEST_SETTING_VALUE).then_some(
        "has a line break, a character that nobody can see, or more than 1000 characters",
    )
}

/// Why a value shouldn't be in a file that others get, if it shouldn't. No check finds everything.
pub fn warning_about_value(value: &str, home: Option<&str>) -> Option<&'static str> {
    let is_path = value.starts_with("~/")
        || value.starts_with("/home/")
        || value.starts_with("/Users/")
        || home.is_some_and(|home| home.len() > 1 && value.contains(home));
    if looks_secret(value) {
        Some("looks like it has a token, a key or a password")
    } else if is_path {
        Some("is a path that only fits one computer")
    } else {
        None
    }
}

pub(crate) fn read_tool_settings(node: Node, report: &mut Reporter) -> Vec<(String, ToolSetting)> {
    let how = "Write it as `settings: { period: { title: From the last, choices: [7d, 30d] } }`.";
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        _ => {
            report.add(
                node.line,
                "`settings` should give each setting a name.",
                how,
            );
            return Vec::new();
        }
    };
    if entries.len() > MOST_TOOL_SETTINGS {
        report.add(
            node.line,
            format!("A tool has at most {MOST_TOOL_SETTINGS} settings."),
            "Remove some.",
        );
    }
    let mut settings = Vec::new();
    for Entry { key, line, value } in entries.into_iter().take(MOST_TOOL_SETTINGS) {
        check_name(&key, line, "the name of a setting", report);
        let owner = format!("the setting `{key}`");
        let Some(mut fields) = Fields::read(value, line, owner, &FIELDS, report) else {
            continue;
        };
        let title = fields.require("title", "title: Only this factory", report);
        let title = title.and_then(|node| read_title(node, report));
        let hint = fields.take("hint");
        let hint = hint.and_then(|node| text(node, "`hint`", report));
        let advice = fields.take("advice");
        let advice = advice.and_then(|node| read_advice(node, report));
        let optional = fields.take("optional");
        let optional = optional.is_some_and(|node| read_yes_or_no(node, "`optional`", report));
        let choices = fields.take("choices");
        let choices = choices.map(|node| some_texts(node, "`choices`", report));
        let mut kept = Vec::new();
        for (choice, line) in choices.unwrap_or_default() {
            if choice.is_empty() || check_setting_value(&choice).is_some() {
                report.add(
                    line,
                    "A choice is one line of plain text, and not empty.",
                    "Write it in quotes, or remove it.",
                );
            } else {
                kept.push(choice);
            }
        }
        settings.push((
            key,
            ToolSetting {
                title: title.unwrap_or_default(),
                hint,
                advice,
                optional,
                choices: kept,
            },
        ));
    }
    settings
}
