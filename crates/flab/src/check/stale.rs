//! Whether `main.wasm` of a connector in Rust was built from the code that is there. Flab runs the
//! `.wasm` as it is, so an old one would pass for the new code.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use flab_factory::Problem;
use sha2::{Digest, Sha256};

/// What `build.sh` writes next to `main.wasm`: what it was built from, as `sha256sum` says it.
pub const BUILT_FROM: &str = "built-from.sha256";

/// Whether a file of the folder goes into the build.
pub fn is_built_from(file: &str) -> bool {
    file == "Cargo.toml" || file.starts_with("src/") || file.starts_with("flab-connector/")
}

pub fn hash_of(content: &[u8]) -> String {
    let hash = Sha256::digest(content);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub enum Stale {
    Wrong(Box<Problem>),
    /// Only the times of the files say it, and a checkout can set them in any order.
    Perhaps(String),
}

/// Looks only at a folder with a `Cargo.toml`: without one, there is nothing to build here.
pub fn look(folder: &Path, shown: &Path, main: &str) -> Option<Stale> {
    fs::metadata(folder.join("Cargo.toml")).ok()?;
    let mut files = vec!["Cargo.toml".to_owned()];
    for part in ["src", "flab-connector"] {
        under(folder, part, &mut files);
    }
    files.sort();
    let build = match folder.join("build.sh").is_file() {
        true => format!(" with `sh {}`", shown.join("build.sh").display()),
        false => String::new(),
    };
    let Ok(listed) = fs::read_to_string(folder.join(BUILT_FROM)) else {
        let changed = |file: &str| fs::metadata(folder.join(file)).ok()?.modified().ok();
        let built = changed(main)?;
        let newer = files.iter().find(|file| changed(file) > Some(built))?;
        return Some(Stale::Perhaps(format!(
            "{main} is older than {newer}. Flab runs the {main} that is there, so build it \
             again{build}."
        )));
    };
    let mut listed: BTreeMap<_, _> = listed
        .lines()
        .filter_map(|line| line.split_once("  "))
        .map(|(hash, file)| (file, hash))
        .collect();
    let changed = files.iter().find(|file| {
        let now = fs::read(folder.join(file)).map(|content| hash_of(&content));
        listed.remove(file.as_str()) != now.ok().as_deref()
    });
    // One that was built from and is gone.
    let changed = changed
        .map(String::as_str)
        .or(listed.keys().next().copied())?;
    Some(Stale::Wrong(Box::new(Problem {
        file: shown.join(main),
        line: None,
        message: format!(
            "{main} wasn’t built from the code as it is now: {changed} has changed since. Flab runs \
             {main}, so no case was run."
        ),
        fix: format!("Build it again{build}."),
    })))
}

/// All files below `part`, by their names from `folder`.
fn under(folder: &Path, part: &str, into: &mut Vec<String>) {
    for entry in fs::read_dir(folder.join(part))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = format!("{part}/{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => under(folder, &name, into),
            Ok(kind) if kind.is_file() => into.push(name),
            _ => {}
        }
    }
}
