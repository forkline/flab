//! What each tool keeps for itself, such as a sort order: `stored/<owner>/<tool>.json`, one object
//! with a value for each key. No other tool can read it. See `docs/decisions/0003`.

use std::fs;
use std::io;
use std::path::PathBuf;

use flab_factory::is_added_name;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::error::at;
use crate::interface::is_tool_name;
use crate::{Core, Error, Result, index, lines};

/// The whole file is written again for each change.
const LARGEST: usize = 5 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewStored {
    pub key: String,
    pub value: Value,
    /// Leaves a value alone that is there already, for what an older page kept in the browser.
    #[serde(default)]
    pub only_if_missing: bool,
}

impl Core {
    /// `None` if the tool never stored anything under this key.
    pub fn stored(&self, tool: &str, key: &str) -> Result<Option<Value>> {
        Ok(read(&self.stored_path(tool)?)?.remove(key))
    }

    /// Returns what is there afterwards.
    pub fn store(&self, tool: &str, new: NewStored) -> Result<Value> {
        let path = self.stored_path(tool)?;
        // Only one process at a time does this.
        let mut index = self.unsynced_index();
        let _turn = index::write(&mut index.db)?;
        let mut all = read(&path)?;
        if new.only_if_missing
            && let Some(value) = all.get(&new.key)
        {
            return Ok(value.clone());
        }
        all.insert(new.key, new.value.clone());
        let json = serde_json::to_vec_pretty(&all).expect("it is valid JSON");
        if json.len() > LARGEST {
            let message = "a tool can store at most 5 MB for itself. Use shared records for more";
            return Err(Error::Invalid(message.to_owned()));
        }
        let folder = path.parent().expect("it is in a folder");
        fs::create_dir_all(folder).map_err(at(folder))?;
        // Complete before it gets its name, so that nobody ever finds a half.
        let file = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        let written = io::Write::write_all(&mut file.as_file(), &json);
        let written = written.and_then(|()| file.as_file().sync_all());
        written.map_err(at(&path))?;
        file.persist(&path)
            .map_err(|error| at(&path)(error.error))?;
        lines::sync_folder(folder)?;
        Ok(new.value)
    }

    /// Forgets what the tools of an extension of somebody else stored.
    pub(crate) fn forget_stored(&self, extension: &str) -> Result<()> {
        let Some((author, name)) = extension
            .split_once('/')
            .filter(|_| is_added_name(extension))
        else {
            return Ok(());
        };
        let folder = self.data().join("stored").join(author);
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let file = entry.file_name().to_string_lossy().into_owned();
            let tool = file.strip_suffix(".json").unwrap_or_default();
            if tool.split('.').next() == Some(name) {
                fs::remove_file(entry.path()).map_err(at(&entry.path()))?;
            }
        }
        Ok(())
    }

    fn stored_path(&self, tool: &str) -> Result<PathBuf> {
        let parts = tool.split_once('/');
        let valid = parts.filter(|(owner, name)| {
            let is_one = ["flab", "local"].contains(owner) && is_tool_name(name);
            is_one && !name.contains('/') || is_added_name(tool)
        });
        let (owner, name) =
            valid.ok_or_else(|| Error::NotFound(format!("there is no tool {tool:?}")))?;
        let folder = self.data().join("stored").join(owner);
        Ok(folder.join(format!("{name}.json")))
    }
}

/// A file that can't be read is an error, because the next change would lose what is in it.
fn read(path: &std::path::Path) -> Result<Map<String, Value>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(error) => return Err(at(path)(error)),
    };
    serde_json::from_slice(&bytes)
        .map_err(|error| Error::Failed(format!("{} is damaged: {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn new(key: &str, value: Value, only_if_missing: bool) -> NewStored {
        NewStored {
            key: key.to_owned(),
            value,
            only_if_missing,
        }
    }

    #[test]
    fn each_tool_has_its_own_and_nothing_gets_lost() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        assert_eq!(core.stored("local/a", "sort").unwrap(), None);
        core.store("local/a", new("sort", json!("-cost"), false))
            .unwrap();
        core.store("flab/a", new("sort", json!(null), false))
            .unwrap();
        // `null` is a value too, and not the same as nothing.
        assert_eq!(core.stored("flab/a", "sort").unwrap(), Some(json!(null)));
        assert_eq!(
            core.stored("local/a", "sort").unwrap(),
            Some(json!("-cost"))
        );

        // What comes from an older page never replaces something newer.
        let kept = core
            .store("local/a", new("sort", json!("old"), true))
            .unwrap();
        assert_eq!(kept, json!("-cost"));
        core.store("local/a", new("open", json!([1]), true))
            .unwrap();
        assert_eq!(core.stored("local/a", "open").unwrap(), Some(json!([1])));

        // Two at once, each with other keys.
        std::thread::scope(|scope| {
            for thread in 0..4 {
                let core = &core;
                scope.spawn(move || {
                    for n in 0..5 {
                        core.store("local/b", new(&format!("{thread} {n}"), json!(n), false))
                            .unwrap();
                    }
                });
            }
        });
        assert_eq!(
            read(&dir.path().join("flab/stored/local/b.json"))
                .unwrap()
                .len(),
            20
        );

        let damaged = dir.path().join("flab/stored/local/a.json");
        fs::write(&damaged, "{").unwrap();
        assert!(core.store("local/a", new("sort", json!(1), false)).is_err());
        assert_eq!(fs::read_to_string(&damaged).unwrap(), "{");
        for name in [
            "a",
            "f1ab/a",
            "folder/a.b.c",
            "local/../a",
            "local/a/b",
            "local/",
            "local/.a",
        ] {
            assert!(
                core.store(name, new("x", json!(1), false)).is_err(),
                "{name}"
            );
        }
        let large = json!("x".repeat(LARGEST));
        assert!(core.store("local/c", new("x", large, false)).is_err());
    }
}
