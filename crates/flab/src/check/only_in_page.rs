//! Mistakes that code builds with, and that only show when it runs in the page, so that whoever wrote
//! it would hear of them from the person: a kind that is asked for by name and that the tool may not
//! read, reading through the connection, which only a view does, and `connect` that wasn't imported.

use std::fs;
use std::path::Path;

use flab_factory::{Problem, Tool};

/// What comes before the name of a kind where code asks for all of it.
const ASKS: [&str; 2] = ["from:", ".list("];

/// What a view has and the connection of `connect()` doesn't.
const OF_A_VIEW: [&str; 7] = [
    "read", "list", "query", "entries", "follow", "history", "notes",
];

pub fn problems(folder: &Path, tool: &Tool) -> Vec<Problem> {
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
            if let Some(line) = not_imported(&code) {
                problems.push(Problem {
                    file: path.clone(),
                    line: Some(line),
                    message: "`connect` is used and not imported.".to_owned(),
                    fix: "Add `import { connect } from '@forkline/flab-tool'`.".to_owned(),
                });
            }
            for (line, name, method) in through_connection(&code) {
                problems.push(Problem {
                    file: path.clone(),
                    line: Some(line),
                    message: format!("`{name}.{method}` isn't there: only a view reads."),
                    fix: format!(
                        "Read through the view that `watch` gives, as in `{name}.watch((_, view) => \
                         view.{method}(…))`."
                    ),
                });
            }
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

/// The lines of code, numbered from 1, without those that are a comment.
fn lines(code: &str) -> impl Iterator<Item = (usize, &str)> {
    let numbered = code.lines().enumerate().map(|(at, line)| (at + 1, line));
    numbered.filter(|(_, line)| {
        let start = line.trim_start();
        !["//", "/*", "*"].iter().any(|mark| start.starts_with(mark))
    })
}

/// Where `connect` is first called, if the file neither imports nor makes it. A build takes it for
/// something that the page has, and the page has none.
fn not_imported(code: &str) -> Option<usize> {
    let has_word = |text: &str| {
        let mut words = text.split(|c: char| !(c.is_alphanumeric() || c == '_'));
        words.any(|word| word == "connect")
    };
    let call = lines(code)
        .find(|(_, line)| line.contains("await connect(") || line.contains("await connect<"))?;
    // What an import names, up to the module that it is from. It can take several lines.
    let imported = code.split("import ").skip(1).any(|one| {
        let names = one.split(['\'', '"']).next().unwrap_or_default();
        has_word(names)
    });
    let made = ["function connect", "const connect", "let connect"];
    (!imported && !made.iter().any(|one| code.contains(one))).then_some(call.0)
}

/// Each call of something of a view on what `connect` gave, in the file that connects.
fn through_connection(code: &str) -> Vec<(usize, &str, &str)> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    let names = lines(code).filter_map(|(_, line)| {
        let (before, _) = line.split_once("= await connect")?;
        before.trim_end().rsplit(|c| !is_word(c)).next()
    });
    let names: Vec<&str> = names.filter(|name| !name.is_empty()).collect();
    let mut found = Vec::new();
    for (number, line) in lines(code) {
        for name in &names {
            for (at, _) in line.match_indices(name) {
                // Not a part of a longer name, and not a field of something else.
                if line[..at].ends_with(|c| is_word(c) || c == '.') {
                    continue;
                }
                let Some(after) = line[at + name.len()..].strip_prefix('.') else {
                    continue;
                };
                let method = after.split(|c| !is_word(c)).next().unwrap_or_default();
                let is_call = after[method.len()..].starts_with(['(', '<']);
                if is_call && OF_A_VIEW.contains(&method) {
                    found.push((number, *name, method));
                }
            }
        }
    }
    found
}

/// Each kind that is named where it is asked for, with its line. A name that is put together isn't
/// seen, and comments are left out.
fn asked(code: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    for (number, line) in lines(code) {
        for before in ASKS {
            for (at, _) in line.match_indices(before) {
                if let Some(kind) = kind_in_quotes(&line[at + before.len()..]) {
                    found.push((number, kind));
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
    fn connect_without_its_import_is_found() {
        let call = "const flab = await connect()\n";
        assert_eq!(
            not_imported(&format!("import './a.css'\n\n{call}")),
            Some(3)
        );
        let other = "import { table } from '@forkline/flab-tool'\n";
        assert_eq!(not_imported(&format!("{other}{call}")), Some(2));
        for import in [
            "import { connect, table } from '@forkline/flab-tool'\n",
            "import {\n  table,\n  connect,\n} from \"@forkline/flab-tool\"\n",
            "import { connect } from './own.ts'\n",
        ] {
            assert_eq!(not_imported(&format!("{import}{call}")), None, "{import}");
        }
    }

    #[test]
    fn reading_through_the_connection_is_found() {
        let code = "const flab = await connect<{ selects: { run: 'flab/run' } }>()\n\
                    const rows = await flab.query({ from: 'flab/run' })\n\
                    flab.watch((_, view) => view.query(rows))\n\
                    other.flab.list('x'); myflab.read(ref); flab.run('a'); flab.queryX()\n";
        assert_eq!(through_connection(code), [(2, "flab", "query")]);
    }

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
