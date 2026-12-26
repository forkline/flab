//! What this person turned off on this computer. See `docs/decisions/0105-the-recovery-screen.md`.
//!
//! It is `off.json` in the data folder. Nothing in the Flab repository changes, because a tool that
//! is broken for one person can work for a colleague ([0101](../../docs/decisions/0101-shared-and-yours.md)).

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};

use flab_factory::is_added_name;
use flab_runner::asker::{Asker, Who};
use serde::{Deserialize, Serialize};

use crate::error::at;
use crate::model::Ref;
use crate::{Core, Error, Result, index};

const FILE: &str = "off.json";
/// A list of names is far smaller.
const MOST_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Extension {
    Tool,
    Connector,
    Workspace,
    /// One of somebody else, with all that is in it.
    Added,
}

/// The names of what is off, by kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Off {
    tools: BTreeSet<String>,
    connectors: BTreeSet<String>,
    workspaces: BTreeSet<String>,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    added: BTreeSet<String>,
}

impl Off {
    pub fn has(&self, kind: Extension, name: &str) -> bool {
        match kind {
            Extension::Tool => self.tools.contains(name),
            Extension::Connector => self.connectors.contains(name),
            Extension::Workspace => self.workspaces.contains(name),
            Extension::Added => self.added.contains(name),
        }
    }

    fn of(&mut self, kind: Extension) -> &mut BTreeSet<String> {
        match kind {
            Extension::Tool => &mut self.tools,
            Extension::Connector => &mut self.connectors,
            Extension::Workspace => &mut self.workspaces,
            Extension::Added => &mut self.added,
        }
    }
}

impl Core {
    /// An error if the file can't be read. Then nothing counts as off.
    pub fn off(&self) -> Result<Off> {
        let file = self.data().join(FILE);
        // It is read often, so nothing that isn't a small file is opened: a pipe would never end.
        let about = match fs::metadata(&file) {
            Ok(about) => about,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Off::default()),
            Err(error) => return Err(at(&file)(error)),
        };
        if !about.is_file() || about.len() > MOST_BYTES {
            return Err(Error::Failed(format!(
                "{} isn't a file of at most {MOST_BYTES} bytes",
                file.display()
            )));
        }
        let mut json = Vec::new();
        let opened = fs::File::open(&file).map_err(at(&file))?;
        let read = opened.take(MOST_BYTES + 1).read_to_end(&mut json);
        read.map_err(at(&file))?;
        serde_json::from_slice(&json)
            .map_err(|error| Error::Failed(format!("{}: {error}", file.display())))
    }

    /// Only a person on Flab's page. A file that can't be read is written anew.
    pub fn set_off(&self, kind: Extension, name: &str, off: bool, by: &Asker) -> Result<()> {
        if by.who != Who::Person {
            let message = "only a person can turn this off or on, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let has_folder = name.contains(['/', '\\', '\0']);
        let is_name = match kind {
            Extension::Added => is_added_name(name),
            _ => !name.is_empty() && name.len() <= 200 && !has_folder,
        };
        if !is_name {
            return Err(Error::Invalid(format!("{name:?} isn't a name of one")));
        }
        // So that two changes don't lose one.
        let mut index = self.unsynced_index();
        let mut all = self.off().unwrap_or_default();
        if off {
            all.of(kind).insert(name.to_owned());
        } else {
            all.of(kind).remove(name);
        }
        let file = self.data().join(FILE);
        let new = tempfile::NamedTempFile::new_in(self.data()).map_err(at(&file))?;
        serde_json::to_writer(&new, &all).map_err(|error| Error::Failed(error.to_string()))?;
        new.persist(&file).map_err(|error| at(&file)(error.error))?;
        // So that pages that are open read it again.
        let changed = match kind {
            Extension::Tool => (
                "tool.changed",
                Ref::local("flab/tool", format!("local/{name}")),
            ),
            Extension::Added => ("tool.changed", Ref::local("flab/tool", name.to_owned())),
            Extension::Workspace => (
                "workspace.changed",
                Ref::local("flab/workspace", "workspaces".to_owned()),
            ),
            // Pages look at connections by themselves.
            Extension::Connector => return Ok(()),
        };
        let change = index::write(&mut index.db)?;
        index::announce(&change, changed.0, &changed.1)?;
        change.commit()?;
        Ok(())
    }
}
