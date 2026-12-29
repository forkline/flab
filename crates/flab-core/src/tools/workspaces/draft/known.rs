//! The tools that a workspace of a conversation can use.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use flab_factory::Tool;
use serde_json::Value;

use crate::Core;
use crate::off::Extension;
use crate::tools::edit::check_name;
use crate::tools::{added, shown};

/// What an agent has to know about one.
pub(crate) struct Known {
    /// The full name, such as `flab/run-list`.
    pub name: String,
    pub title: String,
    pub wide: bool,
    /// What it selects and follows, by name, each with its kind.
    pub selects: BTreeMap<String, String>,
    pub inputs: BTreeMap<String, String>,
    pub settings: Vec<String>,
    pub commands: bool,
    /// The revision that this conversation showed and that isn't kept yet.
    pub shown: Option<u64>,
}

impl Known {
    fn of(name: String, tool: &Tool) -> Self {
        let pairs = |pairs: &[(String, String)]| pairs.iter().cloned().collect();
        Self {
            name,
            title: tool.title.clone(),
            wide: tool.wide,
            selects: pairs(&tool.selects),
            inputs: pairs(&tool.inputs),
            settings: tool.settings.iter().map(|(name, _)| name.clone()).collect(),
            commands: !tool.commands.is_empty(),
            shown: None,
        }
    }

    /// From what Flab says about one of its own.
    fn of_manifest(manifest: &Value) -> Option<Self> {
        let pairs = |field: &str| {
            let fields = manifest[field].as_object().into_iter().flatten();
            fields
                .filter_map(|(name, kind)| Some((name.clone(), kind.as_str()?.to_owned())))
                .collect()
        };
        let settings = manifest["settings"].as_array().into_iter().flatten();
        let commands = manifest["commands"].as_object();
        Some(Self {
            name: manifest["name"].as_str()?.to_owned(),
            title: manifest["title"].as_str()?.to_owned(),
            wide: manifest["wide"].as_bool().unwrap_or_default(),
            selects: pairs("selects"),
            inputs: pairs("inputs"),
            settings: settings
                .filter_map(|one| one["name"].as_str().map(str::to_owned))
                .collect(),
            commands: commands.is_some_and(|all| !all.is_empty()),
            shown: None,
        })
    }

    pub(crate) fn describe(&self) -> String {
        let named = |pairs: &BTreeMap<String, String>| {
            let all: Vec<_> = pairs
                .iter()
                .map(|(name, kind)| format!("{name} ({kind})"))
                .collect();
            all.join(", ")
        };
        let mut line = format!("- `{}` “{}”", self.name, self.title);
        let mut say = |what: &str| {
            line.push_str("; ");
            line.push_str(what);
        };
        if !self.selects.is_empty() {
            say(&format!("selects {}", named(&self.selects)));
        }
        if !self.inputs.is_empty() {
            say(&format!("follows {}", named(&self.inputs)));
        }
        if !self.settings.is_empty() {
            say(&format!("settings {}", self.settings.join(", ")));
        }
        if self.wide {
            say("needs room");
        }
        if self.commands {
            say("runs commands");
        }
        if self.shown.is_some() {
            say("shown in this conversation, not kept yet");
        }
        line.push('\n');
        line
    }
}

/// Every tool by its full name: Flab's own, those of the Flab repository and of extensions, and
/// those that this conversation showed and that aren't kept yet, which stand in for the others.
pub(crate) fn known(core: &Core, dir: &Path, flabs: &[Value]) -> BTreeMap<String, Known> {
    let off = core.off().unwrap_or_default();
    let mut all = BTreeMap::new();
    for one in flabs.iter().filter_map(Known::of_manifest) {
        all.insert(one.name.clone(), one);
    }
    let folder = core
        .flab_folder()
        .ok()
        .flatten()
        .map(|flab| flab.join("tools"));
    let entries = folder.as_ref().and_then(|folder| fs::read_dir(folder).ok());
    for entry in entries.into_iter().flatten().flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if check_name(&name).is_err() || off.has(Extension::Tool, &name) {
            continue;
        }
        if let Ok(tool) = Tool::load(&entry.path()) {
            let name = format!("local/{name}");
            all.insert(name.clone(), Known::of(name, &tool));
        }
    }
    for (name, folder) in added::loaded_tools(core) {
        if let Ok(tool) = Tool::load(&folder) {
            all.insert(name.clone(), Known::of(name, &tool));
        }
    }
    for (name, revision) in shown_tools(dir) {
        let folder = shown::place(dir, &name, revision).join("after");
        if let Ok(tool) = Tool::load(&folder) {
            let name = format!("local/{name}");
            let mut one = Known::of(name.clone(), &tool);
            one.shown = Some(revision);
            all.insert(name, one);
        }
    }
    all
}

/// The tools that the conversation in this folder showed and that the person didn't decide about,
/// each with its newest revision.
pub(crate) fn shown_tools(dir: &Path) -> BTreeMap<String, u64> {
    let shown = shown::read(dir).into_iter();
    shown
        .filter(|tool| tool.decided.is_none())
        .map(|tool| (tool.name, tool.revision))
        .collect()
}
