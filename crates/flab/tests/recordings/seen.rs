//! What a person sees of a conversation: its lines, and what Flab says about it. Without what
//! differs from one run to the next, such as times.

use std::path::Path;

use flab_runner::talk::{Entries, Step, change};
use serde_json::{Map, Value, json};

use crate::bench::Chat;
use crate::sanitize::as_kept;

/// What differs each time, and what only points somewhere.
const LEFT_OUT: [&str; 5] = ["at", "said", "seconds", "evidence", "by"];

pub fn of(chat: &Chat, root: &Path) -> Result<String, String> {
    let dir = chat.run_dir();
    let mut entries = Entries::new(&dir).map_err(|error| error.to_string())?;
    let mut all: Vec<Map<String, Value>> = Vec::new();
    loop {
        let steps = entries.read(&dir, u64::MAX / 2);
        let steps = steps.map_err(|error| error.to_string())?;
        for step in steps.steps {
            match step {
                Step::New { entry, .. } => all.push(entry),
                Step::Add { n, text } => {
                    let entry = &mut all[n as usize - 1]["text"];
                    let before = entry.as_str().unwrap_or_default();
                    *entry = format!("{before}{text}").into();
                }
                Step::Change { n, fields } => change(&mut all[n as usize - 1], fields),
            }
        }
        if !steps.more {
            break;
        }
    }
    let report = chat.look()?;
    let harness = report.harness.as_ref();
    let operations = harness.map(|one| {
        let all = one.operations.iter();
        let all = all.map(|(name, one)| (name.clone(), json!(one.state)));
        all.collect::<Map<_, _>>()
    });
    let mut seen = json!({
        "entries": all,
        "title": report.title,
        "state": report.state,
        "model": report.model,
        "mode": report.mode.as_ref().map(|mode| &mode.mode),
        "tasks": report.tasks,
        "engine": harness.map(|one| &one.name),
        "operations": operations,
    });
    tidy(&mut seen, &root.display().to_string());
    let text = serde_json::to_string_pretty(&seen).map_err(|error| error.to_string())?;
    Ok(format!("{text}\n"))
}

fn tidy(value: &mut Value, root: &str) {
    match value {
        Value::Object(all) => {
            for name in LEFT_OUT {
                all.shift_remove(name);
            }
            // When a limit ends is another time each time.
            if let Some(until) = all.get_mut("until") {
                *until = "a time".into();
            }
            all.values_mut().for_each(|one| tidy(one, root));
        }
        Value::Array(all) => all.iter_mut().for_each(|one| tidy(one, root)),
        Value::String(text) => *text = as_kept(&text.replace(root, "{dir}")),
        _ => {}
    }
}

/// The first line that differs, with a few before it.
pub fn differ(kept: &str, seen: &str) -> String {
    let (kept, seen): (Vec<_>, Vec<_>) = (kept.lines().collect(), seen.lines().collect());
    let same = kept.iter().zip(&seen).take_while(|(a, b)| a == b).count();
    let around = |all: &[&str]| {
        let from = same.saturating_sub(6).min(all.len());
        all[from..(same + 4).min(all.len())].join("\n")
    };
    format!(
        "what is seen differs from line {} on\n--- kept\n{}\n--- now\n{}",
        same + 1,
        around(&kept),
        around(&seen)
    )
}
