//! Every link in the documents leads somewhere.
//!
//! In `docs/`, `README.md` and `AGENTS.md`, each relative link has to name a file that exists, and
//! each `#heading` a heading of that file. In `crates/`, `ui/`, `connectors/` and `examples/`, each
//! path that starts with `docs/` has to exist too, with its heading if it names one, and so has the
//! record that "decision 0012" names. Such a path between backticks in a document counts as well. So
//! a document
//! can't be moved, renamed or folded into another one while something still points at the old place.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

/// Documents that show the form of a link and not a real one.
const TEMPLATES: &[&str] = &["docs/decisions/template.md"];

/// Folders that hold what was downloaded or built, and nothing of ours.
const NOT_OURS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "test-results",
    "playwright-report",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

#[test]
fn every_link_in_the_documents_leads_somewhere() {
    let root = root();
    let mut files = vec![root.join("README.md"), root.join("AGENTS.md")];
    walk(&root.join("docs"), &mut files);
    files.retain(|file| file.extension().is_some_and(|ext| ext == "md"));
    assert!(
        files.len() > 2,
        "no documents found below {}",
        root.display()
    );

    let mut headings = Headings::default();
    let mut broken = Vec::new();
    for file in &files {
        let name = relative(&root, file);
        if TEMPLATES.contains(&name.as_str()) {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for (line, target) in links(&text) {
            if let Err(why) = check(&root, file, &target, &mut headings) {
                broken.push(format!("{name}:{line}: ({target}) {why}"));
            }
        }
        for (line, path) in quoted(&text) {
            if let Err(why) = check_named(&root, &path, &mut headings) {
                broken.push(format!("{name}:{line}: `{path}` {why}"));
            }
        }
    }
    assert!(broken.is_empty(), "broken links:\n{}", broken.join("\n"));
}

#[test]
fn every_document_that_the_sources_name_exists() {
    let root = root();
    let mut files = Vec::new();
    for folder in ["crates", "ui", "connectors", "examples"] {
        walk(&root.join(folder), &mut files);
    }
    assert!(
        !files.is_empty(),
        "no sources found below {}",
        root.display()
    );

    let mut headings = Headings::default();
    let mut broken = Vec::new();
    let mut seen = 0;
    for file in &files {
        // This file names documents that don't exist, to test itself.
        if file.ends_with(file!()) {
            continue;
        }
        // What isn't text names no document.
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for (line, path) in named(&text).into_iter().chain(numbered(&text)) {
            seen += 1;
            if let Err(why) = check_named(&root, &path, &mut headings) {
                broken.push(format!("{}:{line}: {path} {why}", relative(&root, file)));
            }
        }
    }
    assert!(seen > 0, "the sources name no document at all");
    assert!(
        broken.is_empty(),
        "documents that are named but aren't there:\n{}",
        broken.join("\n")
    );
}

#[test]
fn a_heading_gets_the_anchor_that_the_reader_of_markdown_gives_it() {
    let text = "# Flab\n\n## 3. One relation: \"works on\"\n\n```\n## not one\n```\n\n\
                ## If lines aren't enough, an extension judges\n\n### `watch` and [a link](x.md)\n\n\
                ## Open\n\n## Open\n";
    let found = anchors(text);
    for anchor in [
        "flab",
        "3-one-relation-works-on",
        "if-lines-arent-enough-an-extension-judges",
        "watch-and-a-link",
        "open",
        "open-1",
    ] {
        assert!(found.contains(anchor), "{anchor} is missing in {found:?}");
    }
    assert!(!found.contains("not-one"));
}

#[test]
fn links_are_found_where_they_are_links() {
    let text = "See [one](a.md#b) and ![two](c.png \"title\"), not `[three](d.md)`.\n\
                ```\n[four](e.md)\n```\n[five]: f.md\n[six](<g h.md>)\n";
    let found: Vec<String> = links(text).into_iter().map(|(_, target)| target).collect();
    assert_eq!(found, ["a.md#b", "c.png", "f.md", "g h.md"]);
}

#[test]
fn paths_are_found_in_sources() {
    let text = "// See docs/decisions/0001-x.md#why, `../docs/stack.md`. And docs/decisions/0098.\n\
                // Not https://example.com/docs/guide.md, not mydocs/a.md and not docs/ alone.\n";
    let found: Vec<String> = named(text).into_iter().map(|(_, path)| path).collect();
    assert_eq!(
        found,
        [
            "docs/decisions/0001-x.md#why",
            "docs/stack.md",
            "docs/decisions/0098"
        ]
    );
}

#[test]
fn records_are_found_by_their_number_and_between_backticks() {
    let text = "// See decision 0084. Decision 0004 too, but not experiment 0059.\n";
    let found: Vec<String> = numbered(text).into_iter().map(|(_, path)| path).collect();
    assert_eq!(found, ["docs/decisions/0084", "docs/decisions/0004"]);

    let text = "In `docs/plan.md`, not docs/a.md.\n```\n`docs/b.md`\n```\n";
    let found: Vec<String> = quoted(text).into_iter().map(|(_, path)| path).collect();
    assert_eq!(found, ["docs/plan.md"]);
}

/// The headings of each document, read once.
#[derive(Default)]
struct Headings(HashMap<PathBuf, HashSet<String>>);

impl Headings {
    fn has(&mut self, file: &Path, anchor: &str) -> bool {
        self.0
            .entry(file.to_owned())
            .or_insert_with(|| anchors(&fs::read_to_string(file).unwrap_or_default()))
            .contains(anchor)
    }
}

/// Checks one link of a document.
fn check(root: &Path, from: &Path, target: &str, headings: &mut Headings) -> Result<(), String> {
    // A link with a scheme, such as `https:` or `mailto:`, leads out of the repository.
    let scheme = target.split(['/', '#', '?']).next().unwrap_or_default();
    if scheme.contains(':') {
        return Ok(());
    }
    let (path, anchor) = match target.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (target, None),
    };
    let file = if path.is_empty() {
        from.to_owned()
    } else if path.starts_with('/') {
        return Err("starts at the root of the computer".to_owned());
    } else {
        tidy(&from.parent().unwrap().join(path))
    };
    if !file.starts_with(root) {
        return Err("leads out of the repository".to_owned());
    }
    if !file.exists() {
        return Err("names a file that isn't there".to_owned());
    }
    heading(&file, anchor, headings)
}

/// Checks one path that a source names, from the root of the repository.
fn check_named(root: &Path, named: &str, headings: &mut Headings) -> Result<(), String> {
    let (path, anchor) = match named.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (named, None),
    };
    let file = root.join(path);
    if file.exists() {
        return heading(&file, anchor, headings);
    }
    // `docs/decisions/0098` names a record by its number alone.
    let (Some(folder), Some(start)) = (file.parent(), file.file_name()) else {
        return Err("isn't there".to_owned());
    };
    let start = format!("{}-", start.to_string_lossy());
    let by_number = fs::read_dir(folder).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().starts_with(&start))
    });
    if by_number {
        Ok(())
    } else {
        Err("isn't there".to_owned())
    }
}

fn heading(file: &Path, anchor: Option<&str>, headings: &mut Headings) -> Result<(), String> {
    match anchor {
        Some(anchor)
            if !anchor.is_empty()
                && file.extension().is_some_and(|ext| ext == "md")
                && !headings.has(file, anchor) =>
        {
            Err("names a heading that isn't there".to_owned())
        }
        _ => Ok(()),
    }
}

/// The targets of the links of a document, each with its line. Code isn't read.
fn links(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut fence = false;
    for (number, line) in text.lines().enumerate() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let line = without_code(line);
        // `[name]: target`, at the start of a line.
        if let Some(rest) = line.trim_start().strip_prefix('[')
            && let Some((_, target)) = rest.split_once("]:")
            && let Some(target) = target.split_whitespace().next()
        {
            found.push((number + 1, target.to_owned()));
            continue;
        }
        let mut rest = line.as_str();
        while let Some(at) = rest.find("](") {
            rest = &rest[at + 2..];
            let target = if let Some(inside) = rest.strip_prefix('<') {
                inside.split('>').next()
            } else {
                rest.split(')')
                    .next()
                    .and_then(|target| target.split_whitespace().next())
            };
            if let Some(target) = target
                && !target.is_empty()
            {
                found.push((number + 1, target.to_owned()));
            }
        }
    }
    found
}

/// The paths below `docs/` that a document names between backticks, each with its line.
fn quoted(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut fence = false;
    for (number, line) in text.lines().enumerate() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        for code in line.split('`').skip(1).step_by(2) {
            found.extend(named(code).into_iter().map(|(_, path)| (number + 1, path)));
        }
    }
    found
}

/// The records that a source names as "decision 0012", each as a path with its line.
fn numbered(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.to_ascii_lowercase();
        for (at, word) in line.match_indices("decision ") {
            let rest = &line[at + word.len()..];
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if digits.len() == 4 {
                found.push((number + 1, format!("docs/decisions/{digits}")));
            }
        }
    }
    found
}

/// The paths below `docs/` that a source names, each with its line.
fn named(text: &str) -> Vec<(usize, String)> {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/');
    let mut found = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(at) = line[from..].find("docs/") {
            let start = from + at;
            from = start + "docs/".len();
            let before = &line[..start];
            // Part of a longer name, such as `mydocs/`.
            if before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            {
                continue;
            }
            // Part of an address on the web.
            let word = before
                .rsplit(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | '<'))
                .next()
                .unwrap_or_default();
            if word.contains("://") {
                continue;
            }
            let rest = &line[start..];
            let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
            let path = rest[..end].trim_end_matches(['.', '/', '-']);
            if path == "docs" {
                continue;
            }
            let mut name = path.to_owned();
            // A heading counts only right after the name of a document.
            if path.len() == end
                && path.ends_with(".md")
                && let Some(after) = rest[end..].strip_prefix('#')
            {
                let anchor: String = after
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
                    .collect();
                let anchor = anchor.trim_end_matches('-');
                if !anchor.is_empty() {
                    name = format!("{path}#{anchor}");
                }
            }
            found.push((number + 1, name));
        }
    }
    found
}

/// The anchors of a document's headings, as GitHub and other readers of Markdown make them:
/// lower case, without punctuation, a hyphen for each space, and a number after one that repeats.
fn anchors(text: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut times: HashMap<String, usize> = HashMap::new();
    let mut fence = false;
    for line in text.lines() {
        if is_fence(line) {
            fence = !fence;
            continue;
        }
        if fence {
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if !(1..=6).contains(&hashes) || !line[hashes..].starts_with(' ') {
            continue;
        }
        let title = shown(line[hashes..].trim().trim_end_matches('#').trim());
        let anchor: String = title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .map(|c| if c == ' ' { '-' } else { c })
            .collect();
        let count = times.entry(anchor.clone()).or_default();
        found.insert(if *count == 0 {
            anchor
        } else {
            format!("{anchor}-{count}")
        });
        *count += 1;
    }
    found
}

/// A heading as it is shown: a link leaves only its words.
fn shown(title: &str) -> String {
    let mut out = String::new();
    let mut rest = title;
    while let Some(open) = rest.find('[') {
        let Some(close) = rest[open..].find("](") else {
            break;
        };
        let Some(end) = rest[open + close..].find(')') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&rest[open + 1..open + close]);
        rest = &rest[open + close + end + 1..];
    }
    out.push_str(rest);
    out
}

fn is_fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// A line without what stands between backticks.
fn without_code(line: &str) -> String {
    let mut out = String::new();
    for (index, part) in line.split('`').enumerate() {
        if index % 2 == 0 {
            out.push_str(part);
        } else {
            out.push(' ');
        }
    }
    out
}

/// A path without `.` and `..`, and without asking the file system.
fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            part => out.push(part),
        }
    }
    out
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .into_owned()
}

/// What a program leaves behind when it crashes, as `.gitignore` names it. It can have many
/// gigabytes.
fn is_core_dump(name: &str) -> bool {
    let number = name.strip_prefix("core.");
    number.is_some_and(|number| number.starts_with(|first: char| first.is_ascii_digit()))
}

/// All files below a folder, in the order of their names. Links to other places aren't followed.
fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if !name.starts_with('.') && !NOT_OURS.contains(&name.as_ref()) {
                walk(&entry.path(), files);
            }
        } else if kind.is_file() && !is_core_dump(&name) {
            files.push(entry.path());
        }
    }
}
