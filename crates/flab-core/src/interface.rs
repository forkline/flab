//! The files of Flab's page and of the tools that come with it, from inside the program or from a
//! folder. The tools of the person are in [`crate::tools`].

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use flab_factory::{TOOL_FILE, Tool};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::at;
use crate::repository::{File, Files};
use crate::tools::{hex, manifest};
use crate::{Error, Result};

/// A path such as `tools/run-list/extension.yaml`, and what is in the file.
pub type BuiltIn = (&'static str, &'static [u8]);
pub type Bytes = Cow<'static, [u8]>;

/// A tool is a folder with an `extension.yaml` and its built files in `dist/`. The page's own files are
/// in `shell/dist/`.
#[derive(Clone, Debug)]
pub struct Interface {
    page: Source,
    tools: Source,
    /// The library `@forkline/flab-tool`, for copies of tools that need a build of their own.
    library: Source,
}

#[derive(Clone, Debug)]
enum Source {
    Folder(PathBuf),
    /// The files whose path starts like this.
    BuiltIn(&'static [BuiltIn], &'static str),
}

impl Interface {
    /// What was built into the program. It can be empty: then there is an API, but no page.
    pub fn built_in(files: &'static [BuiltIn]) -> Self {
        Self {
            page: Source::BuiltIn(files, "shell/"),
            tools: Source::BuiltIn(files, "tools/"),
            library: Source::BuiltIn(files, "tool/"),
        }
    }

    /// The `ui` folder of Flab's source, after building it. Files are read again for each request.
    pub fn folder(ui: &Path) -> Result<Self> {
        let interface = Self {
            page: Source::Folder(ui.join("shell")),
            tools: Source::Folder(ui.join("tools")),
            library: Source::Folder(ui.join("tool")),
        };
        if interface.has_page() {
            return Ok(interface);
        }
        Err(Error::Invalid(format!(
            "there is no built page in {}. Choose the `ui` folder of Flab's source, and run \
             `pnpm install` and `pnpm build` in it first",
            ui.display()
        )))
    }

    /// Only the library of the `ui` folder of Flab's source, and what its tools are, for a build that
    /// has none inside.
    pub fn only_library(ui: &Path) -> Self {
        Self {
            page: Source::BuiltIn(&[], ""),
            tools: Source::Folder(ui.join("tools")),
            library: Source::Folder(ui.join("tool")),
        }
    }

    pub fn has_page(&self) -> bool {
        self.page("index.html").is_some()
    }

    /// A file of the page. `file` is a path without `..`.
    pub fn page(&self, file: &str) -> Option<Bytes> {
        self.page.read("dist", file)
    }

    /// A built file of a tool.
    pub fn tool(&self, tool: &str, file: &str) -> Option<Bytes> {
        self.tools.read(tool, TOOL_FILE)?;
        self.tools.read(&format!("{tool}/dist"), file)
    }

    /// What every tool is and may do, by name. These are Flab's own files, so a mistake in one is an
    /// error and not something to show next to the others.
    pub fn manifests(&self) -> Result<Vec<Value>> {
        let mut names = self.tools.tools()?;
        names.sort();
        let mut manifests = Vec::new();
        for name in names {
            let Some(text) = self.tools.read(&name, TOOL_FILE) else {
                continue;
            };
            let text = String::from_utf8_lossy(&text);
            let file = Path::new(&name).join(TOOL_FILE);
            let tool = Tool::parse(&text, &file).map_err(|problems| {
                let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
                Error::Invalid(problems.join("\n\n"))
            })?;
            let mut about = manifest("flab", &name, &tool);
            if let Some(original) = self.original(&name) {
                about["original"] = original.into();
            }
            manifests.push(about);
        }
        Ok(manifests)
    }

    /// The files of a copy of this tool that a person can change. Nothing if it isn't made for that:
    /// one that is has a folder `copy/`, with the files that only a copy has. A `package.json` in
    /// there means that the copy has a build of its own.
    ///
    /// See `docs/decisions/0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original`.
    pub fn copy_of(&self, tool: &str) -> Option<Files> {
        if !is_tool_name(tool) {
            return None;
        }
        let own = self.tools.all(&format!("{tool}/copy"));
        if own.is_empty() {
            return None;
        }
        let source = self.tools.all(&format!("{tool}/src"));
        let yaml = self.tools.read(tool, TOOL_FILE)?;
        let mut files = vec![(TOOL_FILE.to_owned(), yaml)];
        let below = |folder: &'static str, files: Vec<(String, Bytes)>| {
            let files = files.into_iter();
            files.map(move |(name, bytes)| (format!("{folder}/{name}"), bytes))
        };
        if own.iter().any(|(name, _)| name == "package.json") {
            let page = self.tools.read(tool, "index.html")?;
            // Without it, the copy would only work after a build.
            self.tool(tool, "index.html")?;
            files.push(("index.html".to_owned(), page));
            files.extend(below("src", source));
            files.extend(below("dist", self.tools.all(&format!("{tool}/dist"))));
            let base = self.library.read(".", "base.css")?;
            files.push(("flab-tool/base.css".to_owned(), base));
            files.extend(below("flab-tool/src", self.library.all("src")));
        } else {
            files.extend(source);
        }
        files.extend(own);
        let files = files.into_iter().map(|(name, bytes)| {
            let bytes = bytes.into_owned();
            (name, File { bytes, runs: false })
        });
        Some(files.collect())
    }

    /// The source of `@forkline/flab-tool`, to look things up.
    pub fn library(&self) -> Vec<(String, Bytes)> {
        let source = self.library.all("src").into_iter();
        let mut files: Vec<_> = source
            .map(|(name, bytes)| (format!("src/{name}"), bytes))
            .collect();
        files.extend(
            self.library
                .read(".", "base.css")
                .map(|base| ("base.css".to_owned(), base)),
        );
        files
    }

    /// Another text for every other source of this tool, if there can be a copy of it.
    pub fn original(&self, tool: &str) -> Option<String> {
        let mut hash = Sha256::new();
        for (name, file) in self.copy_of(tool)? {
            // Those change with every new version of Flab.
            if name.starts_with("dist/") || name.starts_with("flab-tool/") {
                continue;
            }
            for part in [name.as_bytes(), &file.bytes] {
                hash.update((part.len() as u64).to_le_bytes());
                hash.update(part);
            }
        }
        Some(hex(&hash.finalize()[..16]))
    }
}

/// Reads a file that really is in this folder. A link to elsewhere counts as missing, also if the
/// folder itself is one: whoever writes a tool must not choose what Flab hands out.
pub(crate) fn read_inside(folder: &Path, file: &str) -> Option<Vec<u8>> {
    let folder = folder
        .parent()?
        .canonicalize()
        .ok()?
        .join(folder.file_name()?);
    let real = folder.join(file).canonicalize().ok()?;
    let inside = real.starts_with(&folder) && real.is_file();
    inside.then(|| fs::read(real).ok())?
}

impl Source {
    /// Reads a file that really is in this folder of the source. A link to elsewhere counts as
    /// missing, also if the folder itself is one: whoever writes a tool must not choose what Flab
    /// hands out.
    fn read(&self, folder: &str, file: &str) -> Option<Bytes> {
        match self {
            Self::Folder(source) => {
                let folder = source.canonicalize().ok()?.join(folder);
                let real = folder.join(file).canonicalize().ok()?;
                let inside = real.starts_with(&folder) && real.is_file();
                inside.then(|| fs::read(real).ok())?.map(Cow::Owned)
            }
            Self::BuiltIn(files, start) => {
                let path = match folder {
                    "." => format!("{start}{file}"),
                    _ => format!("{start}{folder}/{file}"),
                };
                let found = files.iter().find(|(known, _)| *known == path);
                found.map(|(_, bytes)| Cow::Borrowed(*bytes))
            }
        }
    }

    /// Every file in a folder and below, by its path in there.
    fn all(&self, folder: &str) -> Vec<(String, Bytes)> {
        match self {
            Self::Folder(source) => {
                let mut names = Vec::new();
                let mut folders = vec![String::new()];
                while let Some(inside) = folders.pop() {
                    let entries = fs::read_dir(source.join(folder).join(&inside));
                    for entry in entries.into_iter().flatten().flatten() {
                        let Ok(name) = entry.file_name().into_string() else {
                            continue;
                        };
                        let name = format!("{inside}{name}");
                        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                            folders.push(name + "/");
                        } else {
                            names.push(name);
                        }
                    }
                }
                names.sort();
                let files = names.into_iter();
                files
                    .filter_map(|name| Some((name.clone(), self.read(folder, &name)?)))
                    .collect()
            }
            Self::BuiltIn(files, start) => {
                let start = format!("{start}{folder}/");
                let files = files.iter().filter_map(|(path, bytes)| {
                    let name = path.strip_prefix(&start)?;
                    Some((name.to_owned(), Cow::Borrowed(*bytes)))
                });
                files.collect()
            }
        }
    }

    /// The folders that may be tools.
    fn tools(&self) -> Result<Vec<String>> {
        let names: Vec<String> = match self {
            Self::Folder(source) => {
                let entries = fs::read_dir(source).map_err(at(source))?;
                let names = entries.map(|entry| Ok(entry.map_err(at(source))?.file_name()));
                let names = names.collect::<Result<Vec<_>>>()?.into_iter();
                names.filter_map(|name| name.into_string().ok()).collect()
            }
            Self::BuiltIn(files, start) => {
                let names = files.iter().filter_map(|(path, _)| {
                    path.strip_prefix(start)?.strip_suffix("/extension.yaml")
                });
                names.map(str::to_owned).collect()
            }
        };
        Ok(names
            .into_iter()
            .filter(|name| is_tool_name(name))
            .collect())
    }
}

/// The name ends up in a content policy, where a `;` would start another rule.
pub fn is_tool_name(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    !name.is_empty() && !name.starts_with('.') && name.chars().all(allowed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_files_are_found_like_the_ones_in_folders() {
        const FILES: &[BuiltIn] = &[
            ("shell/dist/index.html", b"page"),
            ("tools/b/extension.yaml", b"{ kind: tool, title: B }"),
            ("tools/b/dist/index.html", b"b"),
            ("tools/a/extension.yaml", b"{ kind: tool, title: A }"),
            ("tools/a/dist/index.html", b"a"),
            ("tools/a/index.html", b"source"),
            ("tools/a/src/main.ts", b"main"),
            ("tools/a/src/deep/more.ts", b"more"),
            ("tools/a/copy/package.json", b"{}"),
            ("tools/b/src/main.ts", b"main"),
            ("tool/base.css", b"css"),
            ("tool/src/index.ts", b"library"),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (path, bytes) in FILES {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        let folder = Interface::folder(dir.path()).unwrap();
        for interface in [Interface::built_in(FILES), folder] {
            assert_eq!(interface.page("index.html").unwrap().as_ref(), b"page");
            assert_eq!(interface.page("extension.yaml"), None);
            assert_eq!(interface.tool("a", "index.html").unwrap().as_ref(), b"a");
            assert_eq!(interface.tool("a", "extension.yaml"), None);
            assert_eq!(interface.tool("c", "index.html"), None);
            let names = interface.manifests().unwrap();
            let names: Vec<_> = names.iter().map(|tool| &tool["name"]).collect();
            assert_eq!(names, ["flab/a", "flab/b"]);
            let copy = interface.copy_of("a").unwrap();
            let names: Vec<_> = copy.keys().map(String::as_str).collect();
            assert_eq!(
                names,
                [
                    "dist/index.html",
                    "extension.yaml",
                    "flab-tool/base.css",
                    "flab-tool/src/index.ts",
                    "index.html",
                    "package.json",
                    "src/deep/more.ts",
                    "src/main.ts",
                ]
            );
            assert_eq!(copy["index.html"].bytes, b"source");
            assert!(interface.copy_of("b").is_none());
            assert!(interface.copy_of("..").is_none());
        }
        assert!(!Interface::built_in(&[]).has_page());
        assert!(Interface::built_in(&[]).manifests().unwrap().is_empty());
    }
}
