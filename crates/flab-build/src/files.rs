//! Which files belong to a tool.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use flab_factory::Problem;

use crate::{LARGEST_BUILT, LARGEST_RESULT, MAIN, MB, MOST_BUILT_FILES, problem};

/// How a tool becomes a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Flab builds `main.ts`.
    Main,
    /// The tool brings the result of its own build, in `dist/`.
    Dist,
}

/// What Flab does with the tool in `folder`.
pub fn way(folder: &Path) -> Result<Way, Problem> {
    if fs::symlink_metadata(folder.join(MAIN)).is_ok() {
        if folder.join("index.html").exists() {
            return Err(problem(
                "index.html",
                None,
                "Flab makes the page for `main.ts` itself, so it wouldn't use this file.",
                "Remove it and make its elements in `main.ts`. Or build the page yourself into \
                 `dist/`, and move `main.ts` to `src/main.ts`.",
            ));
        }
        return Ok(Way::Main);
    }
    if folder.join("dist/index.html").exists() {
        return Ok(Way::Dist);
    }
    let fix = if folder.join("package.json").exists() || folder.join("src").exists() {
        "This looks like a project with its own build. Run that build, so that there is a \
         `dist/index.html`. For a tool that Flab builds, name the file `main.ts` and put it next to \
         `extension.yaml`."
    } else {
        "Write the tool in `main.ts`, next to `extension.yaml`."
    };
    Err(problem(MAIN, None, "This file doesn't exist.", fix))
}

/// Joins two paths with `/` without looking at the disk. `None` if the result is above the start.
pub fn join(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Why a file of the tool isn't used.
#[derive(Debug)]
pub enum NotUsed {
    Missing,
    /// Itself or a folder above it, also after following links.
    Hidden,
    LeadsOut,
    Unreadable(io::Error),
}

/// The real place of a file of the tool, if it is one. `root` is the real place of the tool.
pub fn real_file(root: &Path, path: &str) -> Result<PathBuf, NotUsed> {
    if is_hidden(Path::new(path)) {
        return Err(NotUsed::Hidden);
    }
    let real = root.join(path).canonicalize().map_err(|error| {
        // A link to nowhere, or one that goes round in circles, isn't simply missing.
        match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => NotUsed::Missing,
            _ => NotUsed::Unreadable(error),
        }
    })?;
    let inside = real.strip_prefix(root).map_err(|_| NotUsed::LeadsOut)?;
    if is_hidden(inside) {
        return Err(NotUsed::Hidden);
    }
    // A pipe or a device would never end.
    if real.is_file() {
        Ok(real)
    } else {
        Err(NotUsed::Missing)
    }
}

fn is_hidden(path: &Path) -> bool {
    let hidden = |part: Component| {
        let name = part.as_os_str().to_string_lossy();
        name.starts_with('.') && name != "." && name != ".."
    };
    path.components().any(hidden)
}

/// Copies `dist/` of a tool to `out`. Hidden files aren't copied.
pub fn copy_dist(folder: &Path, out: &Path) -> Result<(), Problem> {
    let unreadable = |path: &str, error: io::Error| {
        problem(
            path,
            None,
            format!("This can't be read: {error}."),
            "Check that you may read it.",
        )
    };
    let root = folder
        .canonicalize()
        .map_err(|error| unreadable("dist", error))?;
    let (mut files, mut size) = (0, 0);
    let mut folders = vec!["dist".to_owned()];
    while let Some(path) = folders.pop() {
        let entries = fs::read_dir(root.join(&path)).map_err(|error| unreadable(&path, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| unreadable(&path, error))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let path = format!("{path}/{name}");
            // Not following a link, so a folder can't lead anywhere else or go round in circles.
            let kind = entry
                .file_type()
                .map_err(|error| unreadable(&path, error))?;
            if kind.is_dir() {
                folders.push(path);
                continue;
            }
            let real = real_file(&root, &path).map_err(|why| match why {
                NotUsed::LeadsOut => problem(
                    &path,
                    None,
                    "This is a link that leads out of the tool's folder.",
                    "Copy the file instead.",
                ),
                NotUsed::Unreadable(error) => unreadable(&path, error),
                NotUsed::Hidden => problem(
                    &path,
                    None,
                    "This is a link to a hidden file, and Flab never serves those.",
                    "Remove the link.",
                ),
                NotUsed::Missing => problem(
                    &path,
                    None,
                    "This is not a file, or a link to a file that doesn't exist.",
                    "Remove it, or build the tool again.",
                ),
            })?;
            let bytes = fs::read(real).map_err(|error| unreadable(&path, error))?;
            files += 1;
            size += bytes.len() as u64;
            if files > MOST_BUILT_FILES || size > LARGEST_BUILT {
                return Err(problem(
                    "dist",
                    None,
                    format!(
                        "This folder is too large. Flab takes at most {MOST_BUILT_FILES} files with \
                         {} MB together.",
                        LARGEST_BUILT / MB
                    ),
                    "Leave out what the tool doesn't need.",
                ));
            }
            if path == "dist/index.html" {
                check_page(&path, &String::from_utf8_lossy(&bytes))?;
            }
            let target = out.join(path.strip_prefix("dist/").expect("it is in there"));
            let parent = target.parent().expect("it is in `out`");
            let written = fs::create_dir_all(parent).and_then(|()| fs::write(&target, bytes));
            written.map_err(|error| {
                let message = format!("Flab can't keep a copy of this file: {error}.");
                problem(&path, None, message, "Check that there is space left.")
            })?;
        }
    }
    Ok(())
}

/// Copies the built module of a connector, and its map if there is one, to `out` as `main.js`.
pub fn copy_module(folder: &Path, entry: &str, out: Option<&Path>) -> Result<(), Problem> {
    let root = folder.canonicalize().map_err(|error| {
        let message = format!("This folder can't be read: {error}.");
        problem(entry, None, message, "Check that you may read it.")
    })?;
    let take = |file: &str, name: &str| {
        let wrong = |message: String| problem(file, None, message, "Build the connector again.");
        let real = real_file(&root, file).map_err(|why| {
            wrong(match why {
                NotUsed::Missing => "This file doesn't exist.".to_owned(),
                NotUsed::Hidden => "Flab never uses hidden files.".to_owned(),
                NotUsed::LeadsOut => "This is a link that leads out of the folder.".to_owned(),
                NotUsed::Unreadable(error) => format!("This file can't be read: {error}."),
            })
        })?;
        let unreadable = |error| wrong(format!("This file can't be read: {error}."));
        if fs::metadata(&real).map_err(unreadable)?.len() > LARGEST_RESULT {
            let message = format!("This file is larger than {} MB.", LARGEST_RESULT / MB);
            return Err(wrong(message));
        }
        let bytes = fs::read(&real).map_err(unreadable)?;
        if let Some(out) = out {
            let written = fs::write(out.join(name), bytes);
            written.map_err(|error| wrong(format!("Flab can't keep a copy of it: {error}.")))?;
        }
        Ok(())
    };
    take(entry, "main.js")?;
    let map = format!("{entry}.map");
    if root.join(&map).exists() {
        take(&map, "main.js.map")?;
    }
    Ok(())
}

/// Finds what would leave the panel empty without a word: files that aren't where the page looks.
fn check_page(path: &str, page: &str) -> Result<(), Problem> {
    for (line, text) in (1..).zip(page.lines()) {
        for start in ["src=\"/", "href=\"/", "src='/", "href='/"] {
            if let Some((_, rest)) = text.split_once(start) {
                let address: String = rest.chars().take_while(|c| !"\"'".contains(*c)).collect();
                return Err(problem(
                    path,
                    Some(line),
                    format!("`/{address}` starts with `/`, so the browser won't find it."),
                    "Have your build write relative addresses, such as `./app.js`. With Vite, set \
                     `base: './'`.",
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joining_stays_below_the_start() {
        for (folder, path, expected) in [
            ("", "./a", Some("a")),
            ("a/b", "../c", Some("a/c")),
            ("a", "../../c", None),
            ("", "..", None),
            ("a", "../a/../../a", None),
            ("a", ".//b/./c", Some("a/b/c")),
            ("", ".", Some("")),
        ] {
            assert_eq!(join(folder, path).as_deref(), expected, "{folder} + {path}");
        }
    }
}
