//! What is in a folder that the person chose: which checks it probably has. Only files are read.
//! Nothing from the folder runs.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

/// A larger file isn't read.
const LARGEST: u64 = 256 * 1024;
const MOST_HINTS: usize = 8;
const LONGEST_HINT: usize = 200;
/// Recipes and scripts that are checks. The first are ticked.
const NAMES: [(&str, bool); 6] = [
    ("test", true),
    ("lint", true),
    ("check", true),
    ("typecheck", true),
    ("fmt-check", false),
    ("build", false),
];

/// A check that Flab suggests. The person confirms it.
#[derive(Debug, Serialize)]
pub struct Suggested {
    pub name: String,
    pub command: String,
    /// The file that says so.
    pub from: String,
    /// Ticked at the beginning.
    pub on: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct Found {
    pub checks: Vec<Suggested>,
    /// What files of a CI run, as they say it. Only to read.
    pub hints: Vec<String>,
}

pub fn look(folder: &Path) -> Found {
    let mut found = Found::default();
    justfile(folder, &mut found);
    makefile(folder, &mut found);
    package_json(folder, &mut found);
    cargo(folder, &mut found);
    continuous_integration(folder, &mut found);
    found.checks.sort_by_key(|check| {
        NAMES
            .iter()
            .position(|(name, _)| *name == check.name)
            .unwrap_or(NAMES.len())
    });
    found
}

fn read(path: &Path) -> Option<String> {
    let about = fs::symlink_metadata(path).ok()?;
    if !about.is_file() || about.len() > LARGEST {
        return None;
    }
    String::from_utf8(fs::read(path).ok()?).ok()
}

/// The first source of a name wins.
fn add(found: &mut Found, name: &str, command: String, from: &str) {
    let Some((_, on)) = NAMES.iter().find(|(known, _)| *known == name) else {
        return;
    };
    if found.checks.iter().all(|check| check.name != name) {
        found.checks.push(Suggested {
            name: name.to_owned(),
            command,
            from: from.to_owned(),
            on: *on,
        });
    }
}

/// The names before a `:` at the start of a line, without parameters.
fn targets(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter_map(|line| {
        let (name, rest) = line.split_once(':')?;
        let name = name.strip_prefix('@').unwrap_or(name);
        let plain = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        (plain && !rest.starts_with('=')).then_some(name)
    })
}

fn justfile(folder: &Path, found: &mut Found) {
    for file in ["justfile", "Justfile", ".justfile"] {
        if let Some(text) = read(&folder.join(file)) {
            for name in targets(&text) {
                add(found, name, format!("just {name}"), file);
            }
            return;
        }
    }
}

fn makefile(folder: &Path, found: &mut Found) {
    for file in ["Makefile", "makefile", "GNUmakefile"] {
        if let Some(text) = read(&folder.join(file)) {
            for name in targets(&text) {
                add(found, name, format!("make {name}"), file);
            }
            return;
        }
    }
}

fn package_json(folder: &Path, found: &mut Found) {
    let Some(text) = read(&folder.join("package.json")) else {
        return;
    };
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        return;
    };
    let scripts: BTreeMap<String, Value> = json
        .get("scripts")
        .and_then(|scripts| serde_json::from_value(scripts.clone()).ok())
        .unwrap_or_default();
    let has = |file: &str| folder.join(file).exists();
    let runner = if has("pnpm-lock.yaml") {
        "pnpm"
    } else if has("yarn.lock") {
        "yarn"
    } else if has("bun.lock") || has("bun.lockb") {
        "bun"
    } else {
        "npm"
    };
    for name in scripts.keys() {
        let command = match (runner, name.as_str()) {
            ("npm", "test") => "npm test".to_owned(),
            // `yarn check` is a command of Yarn's own.
            ("npm" | "bun" | "yarn", _) => format!("{runner} run {name}"),
            _ => format!("{runner} {name}"),
        };
        add(found, name, command, "package.json");
    }
}

fn cargo(folder: &Path, found: &mut Found) {
    if read(&folder.join("Cargo.toml")).is_some() {
        add(found, "test", "cargo test".to_owned(), "Cargo.toml");
        let lint = "cargo clippy --all-targets -- -D warnings";
        add(found, "lint", lint.to_owned(), "Cargo.toml");
    }
}

fn continuous_integration(folder: &Path, found: &mut Found) {
    let mut files = Vec::new();
    for place in [".github/workflows", ".forgejo/workflows"] {
        // Not through a link.
        let parts = [
            Path::new(place).parent().expect("it has two parts"),
            Path::new(place),
        ];
        let is_folder = |part| fs::symlink_metadata(folder.join(part)).is_ok_and(|it| it.is_dir());
        let place_there = parts.into_iter().all(is_folder);
        let Some(entries) = place_there
            .then(|| fs::read_dir(folder.join(place)).ok())
            .flatten()
        else {
            continue;
        };
        let mut names: Vec<_> = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
            .collect();
        names.sort();
        files.extend(names.into_iter().map(|name| format!("{place}/{name}")));
    }
    files.extend([".gitlab-ci.yml", ".woodpecker.yml"].map(str::to_owned));
    for file in files.into_iter().take(10) {
        let Some(text) = read(&folder.join(&file)) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim().trim_start_matches("- ");
            let Some(command) = line.strip_prefix("run:") else {
                continue;
            };
            let mut command = command.trim().to_owned();
            if let Some((end, _)) = command.char_indices().nth(LONGEST_HINT) {
                command.replace_range(end.., "…");
            }
            let hint = format!("{file} runs: {command}");
            if !matches!(command.as_str(), "" | "|" | ">") && !found.hints.contains(&hint) {
                found.hints.push(hint);
                if found.hints.len() == MOST_HINTS {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_are_suggested_from_the_files() {
        let folder = tempfile::tempdir().unwrap();
        let write = |file: &str, text: &str| {
            let path = folder.path().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "justfile",
            "set shell := [\"sh\"]\nx := 'a'\n@test:\n  cargo test\nrun name:\n  echo\nbuild: test\n",
        );
        write(
            "package.json",
            r#"{"scripts": {"lint": "x", "test": "y", "dev": "z"}}"#,
        );
        write("pnpm-lock.yaml", "");
        write("Cargo.toml", "[package]");
        write(
            ".github/workflows/ci.yml",
            "steps:\n  - run: just test\n  - run: |\n      x\n",
        );
        let found = look(folder.path());
        let checks: Vec<_> = found
            .checks
            .iter()
            .map(|check| (check.name.as_str(), check.command.as_str(), check.on))
            .collect();
        assert_eq!(
            checks,
            [
                ("test", "just test", true),
                ("lint", "pnpm lint", true),
                ("build", "just build", false)
            ]
        );
        assert_eq!(found.hints, [".github/workflows/ci.yml runs: just test"]);
    }

    #[test]
    fn a_suggestion_runs_the_script_and_a_link_leads_nowhere() {
        let folder = tempfile::tempdir().unwrap();
        let path = |file: &str| folder.path().join(file);
        fs::write(path("package.json"), r#"{"scripts": {"check": "x"}}"#).unwrap();
        fs::write(path("yarn.lock"), "").unwrap();
        fs::create_dir_all(path("aside/workflows")).unwrap();
        fs::write(path("aside/workflows/ci.yml"), "- run: secret").unwrap();
        std::os::unix::fs::symlink("aside", path(".github")).unwrap();
        fs::write(path(".gitlab-ci.yml"), format!("run: {}", "é".repeat(9000))).unwrap();
        let found = look(folder.path());
        assert_eq!(found.checks[0].command, "yarn run check");
        assert_eq!(found.hints.len(), 1, "{:?}", found.hints);
        assert!(found.hints[0].ends_with("é…") && found.hints[0].len() < 500);
    }

    #[test]
    fn an_empty_folder_suggests_nothing() {
        let folder = tempfile::tempdir().unwrap();
        assert!(look(folder.path()).checks.is_empty());
    }
}
