use std::fs;
use std::io;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

/// A path such as `src/index.ts`, and what is in the file.
pub type LibraryFile = (&'static str, &'static [u8]);

/// `@forkline/flab-tool`, as source: `src/`, `base.css` and the one package it needs.
#[derive(Clone, Debug)]
pub enum Library {
    BuiltIn(&'static [LibraryFile]),
    /// The folder `ui/tool` of Flab's source, with its packages installed.
    Folder(PathBuf),
}

/// What the library calls its package, and where that is.
const MARKED: &str = "node_modules/marked/lib/marked.esm.js";

impl Library {
    /// Reads one file. Only the library itself asks for paths in it, so they are trusted.
    pub(crate) fn read(&self, path: &str) -> io::Result<String> {
        match self {
            Self::BuiltIn(files) => {
                let found = files.iter().find(|(known, _)| *known == path);
                let (_, bytes) = found.ok_or(io::ErrorKind::NotFound)?;
                Ok(String::from_utf8_lossy(bytes).into_owned())
            }
            Self::Folder(folder) => fs::read_to_string(folder.join(path)),
        }
    }

    /// The file that `specifier` means inside the library.
    pub(crate) fn resolve(&self, importer: &str, specifier: &str) -> Option<String> {
        if specifier == "marked" {
            return Some(MARKED.to_owned());
        }
        let folder = importer.rsplit_once('/').map_or("", |(folder, _)| folder);
        crate::files::join(folder, specifier)
    }

    /// Another text for every other content, so that tools are built again after an update of Flab.
    pub fn fingerprint(&self) -> io::Result<String> {
        let mut hash = Sha256::new();
        let mut add = |path: &str, bytes: &[u8]| {
            hash.update((path.len() as u64).to_le_bytes());
            hash.update(path);
            hash.update((bytes.len() as u64).to_le_bytes());
            hash.update(bytes);
        };
        match self {
            Self::BuiltIn(files) => files.iter().for_each(|(path, bytes)| add(path, bytes)),
            Self::Folder(folder) => {
                let mut paths = vec!["base.css".to_owned(), MARKED.to_owned()];
                let mut parts = vec!["src".to_owned()];
                while let Some(part) = parts.pop() {
                    for entry in fs::read_dir(folder.join(&part))? {
                        let entry = entry?;
                        let path = format!("{part}/{}", entry.file_name().to_string_lossy());
                        match entry.file_type()? {
                            kind if kind.is_dir() => parts.push(path),
                            kind if kind.is_file() => paths.push(path),
                            _ => {}
                        }
                    }
                }
                paths.sort();
                for path in paths {
                    add(&path, &fs::read(folder.join(&path))?);
                }
            }
        }
        let hash = hash.finalize();
        Ok(hash
            .iter()
            .take(8)
            .map(|byte| format!("{byte:02x}"))
            .collect())
    }
}
