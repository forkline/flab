//! The list of tasks that an agent keeps, in the one shape that Flab has for it: that of ACP's
//! `plan`. A harness translates an engine that says it in another way. See
//! `docs/decisions/0007-acp-for-engines.md`, section "A harness describes itself".

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::shown;

/// As many tasks are kept, and as many characters of each.
const MOST: usize = 100;
const LONGEST: usize = 500;
const LONGEST_STATUS: usize = 40;

/// The latest list, which takes the place of the one before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tasks {
    pub entries: Vec<Task>,
    /// How many of the list aren't in `entries`: those that are too many, and those without a text.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub left_out: usize,
}

/// One of them. Its text is a stranger's, so it is cut and cleaned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub text: String,
    /// `pending`, `in_progress`, `completed`, or whatever else the engine calls it. Empty if it
    /// says nothing.
    pub status: String,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(count: &usize) -> bool {
    *count == 0
}

impl Tasks {
    /// There is no list, which an agent that emptied its one says too.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.left_out == 0
    }

    /// From a list whose entries have `content` and `status`, as those of a `plan` have. Nothing if
    /// it isn't a list.
    pub(crate) fn said(list: &Value) -> Option<Self> {
        let all = list.as_array()?;
        let entries: Vec<_> = all.iter().filter_map(Task::said).take(MOST).collect();
        let left_out = all.len() - entries.len();
        Some(Self { entries, left_out })
    }
}

impl Task {
    fn said(entry: &Value) -> Option<Self> {
        // One more than is kept, to see whether something is left out.
        let mut text = shown(entry["content"].as_str()?, LONGEST + 1)?;
        if text.chars().count() > LONGEST {
            let beginning: String = text.chars().take(LONGEST - 1).collect();
            text = format!("{}…", beginning.trim_end());
        }
        let status = entry["status"].as_str();
        let status = status.and_then(|status| shown(status, LONGEST_STATUS));
        Some(Self {
            text,
            status: status.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_list_is_cut_and_cleaned_and_says_how_much_is_left_out() {
        let odd = json!({"content": "a\u{202e}\nb", "status": "blocked", "due": "soon"});
        let bare = json!({"content": "c"});
        let list = json!([odd, bare, {"content": " "}, {"status": "pending"}, "words", null]);
        let tasks = Tasks::said(&list).unwrap();
        let task = |text: &str, status: &str| Task {
            text: text.into(),
            status: status.into(),
        };
        assert_eq!(tasks.entries, [task("a b", "blocked"), task("c", "")]);
        assert_eq!(tasks.left_out, 4);

        let long = json!({"content": "é".repeat(5_000), "status": "x".repeat(100)});
        let tasks = Tasks::said(&Value::from(vec![long; MOST + 3])).unwrap();
        assert_eq!((tasks.entries.len(), tasks.left_out), (MOST, 3));
        assert_eq!(tasks.entries[0].text.chars().count(), LONGEST);
        assert!(tasks.entries[0].text.ends_with("é…"));
        assert_eq!(tasks.entries[0].status.len(), LONGEST_STATUS);
        let exact = Tasks::said(&json!([{"content": "y".repeat(LONGEST)}])).unwrap();
        assert!(exact.entries[0].text.ends_with('y'));

        assert!(Tasks::said(&json!([])).unwrap().is_empty());
        assert_eq!(Tasks::said(&json!({"0": {"content": "no list"}})), None);
    }
}
