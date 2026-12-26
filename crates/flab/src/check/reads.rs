//! Kinds that the code of a tool asks for by name, and that the tool may not read. The page refuses
//! them only when the code runs, so whoever wrote it would hear of it from the person.

use std::fs;
use std::path::Path;

use flab_factory::{Problem, Tool};

/// What comes before the name of a kind where code asks for all of it.
const ASKS: [&str; 2] = ["from:", ".list("];

pub fn missing(folder: &Path, tool: &Tool) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(within) = folders.pop() {
        for entry in fs::read_dir(within).into_iter().flatten().flatten() {
            let path = entry.path();
            // Not through a link, which can lead anywhere.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
                continue;
            }
            let is_code = path
                .extension()
                .is_some_and(|end| end == "ts" || end == "js");
            let Some(code) = is_code.then(|| fs::read_to_string(&path).ok()).flatten() else {
                continue;
            };
            for (line, kind) in asked(&code) {
                if tool.reads.iter().any(|read| read == kind) {
                    continue;
                }
                problems.push(Problem {
                    file: path.clone(),
                    line: Some(line),
                    message: format!("This reads `{kind}`, and `reads` doesn't have it."),
                    fix: format!("Add `{kind}` to `reads` in extension.yaml."),
                });
            }
        }
    }
    problems.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    problems
}

/// Each kind that is named where it is asked for, with its line. A name that is put together isn't
/// seen, and comments are left out.
fn asked(code: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    for (number, line) in code.lines().enumerate() {
        let start = line.trim_start();
        if ["//", "/*", "*"].iter().any(|mark| start.starts_with(mark)) {
            continue;
        }
        for before in ASKS {
            for (at, _) in line.match_indices(before) {
                if let Some(kind) = kind_in_quotes(&line[at + before.len()..]) {
                    found.push((number + 1, kind));
                }
            }
        }
    }
    found
}

/// The kind of Flab that the text begins with, in quotes.
fn kind_in_quotes(text: &str) -> Option<&str> {
    let text = text.trim_start();
    let quote = text.chars().next().filter(|mark| "'\"`".contains(*mark))?;
    let (kind, _) = text[1..].split_once(quote)?;
    let name = kind.strip_prefix("flab/")?;
    let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    is_name.then_some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_found_where_they_are_asked_for() {
        let code = "const a = await view.query({ from: 'flab/run', limit: 5 })\n\
                    // view.list('flab/work')\n\
                    await view.list(\"flab/note\", of); await view.list(`flab/day`)\n\
                    flab.request('flab/run.answer', { from: 'acme/note' })\n\
                    const kind = 'flab/work'\n";
        assert_eq!(
            asked(code),
            [(1, "flab/run"), (3, "flab/note"), (3, "flab/day")]
        );
    }
}
