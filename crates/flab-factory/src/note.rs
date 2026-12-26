//! A note of a product: a Markdown file with a few optional fields at the top. See
//! `docs/decisions/0106-notes-of-a-product.md`.

use std::{fs, io, path::Path};

use crate::{
    address::has_password,
    fields::{Fields, text, texts},
    problem::{Problem, Reporter, closest},
    secret::token_in_line,
    yaml::{self, Entry, Node, Value},
};

mod choice;

pub use choice::{
    Choosing, Chosen, SAY_WHAT_TO_KEEP, card_heading, choose_notes, note_lines, note_text,
    notes_for_card, notes_for_run, words_that_may_be_files,
};

/// In bytes. One note always fits on one card.
pub const LARGEST_NOTE: usize = 20 * 1024;
/// As many notes of one product are read.
pub const MOST_NOTES: usize = 500;
pub const LONGEST_NOTE_NAME: usize = 64;
const LONGEST_TITLE: usize = 120;
const MOST_ABOUT: usize = 20;
const LONGEST_ABOUT: usize = 200;
const MOST_FROM: usize = 20;
const LONGEST_FROM: usize = 500;
const LONGEST_QUESTION: usize = 1_000;
const MOST_OPTIONS: usize = 10;
const LONGEST_OPTION: usize = 200;

/// The fields that Flab knows, in the order in which it writes them.
const KNOWN: [&str; 7] = [
    "title",
    "about",
    "from",
    "confirmed",
    "question",
    "options",
    "answer",
];

/// What a note says. What has a mistake is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProductNote {
    pub title: Option<String>,
    /// Paths and globs in the product's repository.
    pub about: Vec<String>,
    /// Addresses of where it came from.
    pub from: Vec<String>,
    /// The commit of each repository at which somebody last said that it is right.
    pub confirmed: Vec<(String, String)>,
    /// How many files that it is about changed since it was confirmed. No field of the file: Flab
    /// counts them in a checkout.
    pub changed_since: Option<usize>,
    pub question: Option<String>,
    pub options: Vec<String>,
    pub answer: Option<String>,
    /// The Markdown below the fields.
    pub text: String,
}

impl ProductNote {
    /// Its title, or else its name.
    pub fn title_or<'a>(&'a self, name: &'a str) -> &'a str {
        self.title.as_deref().unwrap_or(name)
    }
}

/// What a person writes in the form. What is empty is left out of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WrittenProductNote {
    pub title: String,
    pub about: Vec<String>,
    pub from: Vec<String>,
    pub question: String,
    pub options: Vec<String>,
    pub answer: String,
    pub text: String,
}

/// A note as far as it could be read, with what is wrong with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadProductNote {
    pub note: ProductNote,
    /// With one of these, no agent gets the note.
    pub mistakes: Vec<Problem>,
    /// Good to know, and the note is used as it is.
    pub warnings: Vec<Problem>,
}

/// Whether a file can be a note with this name.
pub fn is_note_name(name: &str) -> bool {
    name.len() <= LONGEST_NOTE_NAME
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The names of the notes in the `notes` folder of a product, sorted. There are none without it.
pub fn note_names(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.file_name()))
        .filter_map(|name| name.into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .filter_map(|name| Some(name.strip_suffix(".md")?.to_owned()))
        .collect();
    names.sort();
    Ok(names)
}

/// The content of the file of a note, or why it can't be read. A link could lead anywhere.
pub fn note_content(file: &Path) -> Result<String, String> {
    let about =
        fs::symlink_metadata(file).map_err(|error| format!("It can't be read: {error}."))?;
    if !about.is_file() {
        return Err("This is no file.".to_owned());
    }
    if about.len() > 1_000_000 {
        return Err("It is much too large.".to_owned());
    }
    fs::read_to_string(file).map_err(|error| format!("It can't be read: {error}."))
}

/// Reads the content of the file of a note. `file` names it in what is wrong.
pub fn read_note(content: &str, file: &Path) -> ReadProductNote {
    let mut mistakes = Reporter::new(file);
    let mut warnings = Reporter::new(file);
    let mut note = ProductNote::default();
    if content.len() > LARGEST_NOTE {
        mistakes.add_unreadable(
            format!(
                "This note is {} bytes, and a note is at most {LARGEST_NOTE}.",
                content.len()
            ),
            "Make it shorter, or split it into two notes.",
        );
    } else {
        check_lines(content, &mut mistakes, &mut warnings);
        let content = content.strip_prefix('\u{feff}').unwrap_or(content);
        match split(content) {
            Split::Unclosed => mistakes.add(
                1,
                "The fields at the top aren't closed.",
                "End them with a line `---`, or remove the first one.",
            ),
            Split::Plain => note.text = content.to_owned(),
            Split::Fields(fields, text) => {
                note.text = text.to_owned();
                read_fields(fields, &mut note, &mut mistakes, &mut warnings);
            }
        }
    }
    ReadProductNote {
        note,
        mistakes: mistakes.finish(),
        warnings: warnings.finish(),
    }
}

enum Split<'a> {
    Plain,
    /// The fields and the text.
    Fields(&'a str, &'a str),
    Unclosed,
}

fn split(content: &str) -> Split<'_> {
    let mut lines = content.split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == "---") else {
        return Split::Plain;
    };
    let mut end = first.len();
    for line in lines {
        if line.trim_end() == "---" {
            return Split::Fields(&content[first.len()..end], &content[end + line.len()..]);
        }
        end += line.len();
    }
    Split::Unclosed
}

fn read_fields(
    settings: &str,
    note: &mut ProductNote,
    mistakes: &mut Reporter,
    warnings: &mut Reporter,
) {
    if settings.trim().is_empty() {
        return;
    }
    let Some(mut node) = yaml::parse(settings, 2, mistakes) else {
        return;
    };
    if let Value::Map(entries) = &mut node.value {
        entries.retain(|entry| {
            let is_known = KNOWN.contains(&entry.key.as_str());
            if !is_known {
                warn_unknown(entry, warnings);
            }
            is_known
        });
    }
    let Some(mut fields) = Fields::read(node, 2, "a note", &KNOWN, mistakes) else {
        return;
    };
    let shown = ["title", "about", "question", "options", "answer"];
    let shown = shown.map(|name| (name, fields.line_of(name)));
    if let Some(node) = fields.take("title") {
        note.title = line(node, "`title`", LONGEST_TITLE, mistakes);
    }
    if let Some(node) = fields.take("about") {
        note.about = list(node, "`about`", MOST_ABOUT, LONGEST_ABOUT, mistakes);
        let at = fields.line_of("about");
        for pattern in &note.about {
            if pattern.starts_with('/') || pattern.split('/').any(|part| part == "..") {
                mistakes.add(
                    at,
                    format!("`{pattern}` isn't a path in a repository."),
                    "Write it from the top of the repository, such as `src/tax.rs`.",
                );
            }
        }
    }
    if let Some(node) = fields.take("from") {
        let at = node.line;
        note.from = list(node, "`from`", MOST_FROM, LONGEST_FROM, mistakes);
        if note.from.iter().any(|address| !is_address(address)) {
            mistakes.add(
                at,
                "`from` has something that isn't an address that works on every computer.",
                "Write an `https` address, or a commit such as `github.com/acme/shop@4f1c2ab`.",
            );
        }
    }
    if let Some(node) = fields.take("confirmed") {
        note.confirmed = read_confirmed(node, mistakes);
    }
    let has_question = fields.has("question");
    if let Some(node) = fields.take("question") {
        note.question = bounded(node, "`question`", LONGEST_QUESTION, mistakes);
    }
    let options_line = fields.line_of("options");
    if let Some(node) = fields.take("options") {
        note.options = list(node, "`options`", MOST_OPTIONS, LONGEST_OPTION, mistakes);
    }
    let answer_line = fields.line_of("answer");
    if let Some(node) = fields.take("answer") {
        note.answer = bounded(node, "`answer`", LONGEST_QUESTION, mistakes);
    }
    if !has_question {
        for (is_there, at, name) in [
            (!note.options.is_empty(), options_line, "options"),
            (note.answer.is_some(), answer_line, "answer"),
        ] {
            if is_there {
                mistakes.add(
                    at,
                    format!("`{name}` needs a `question`."),
                    "Add the question that was decided, or remove this.",
                );
            }
        }
    }
    let lines = |values: &[String]| values.join("\n");
    let values = [
        note.title.clone().unwrap_or_default(),
        lines(&note.about),
        note.question.clone().unwrap_or_default(),
        lines(&note.options),
        note.answer.clone().unwrap_or_default(),
    ];
    for ((name, at), value) in shown.into_iter().zip(values) {
        // `"\u202E"` stands for a character that the line itself doesn't have.
        let spelled = |c: &char| (is_hidden(*c) || *c == '\r') && !settings.contains(*c);
        if let Some(c) = value.chars().find(spelled) {
            mistakes.add(
                at,
                format!(
                    "`{name}` stands for a character that can't be seen, U+{:04X}.",
                    u32::from(c)
                ),
                "Leave it out.",
            );
        }
    }
}

fn warn_unknown(entry: &Entry, warnings: &mut Reporter) {
    let meant = closest(&entry.key, &KNOWN);
    let fix = match meant {
        Some(name) => format!("Did you mean `{name}`? Flab goes on without it."),
        None => "Flab goes on without it.".to_owned(),
    };
    let message = format!("Flab doesn't know the field `{}`.", entry.key);
    warnings.add(entry.line, message, fix);
}

fn bounded(node: Node, what: &str, most: usize, report: &mut Reporter) -> Option<String> {
    let at = node.line;
    let value = text(node, what, report)?;
    if value.chars().count() > most {
        report.add(
            at,
            format!("{what} is longer than {most} characters."),
            "Make it shorter. The rest can go into the text.",
        );
        return None;
    }
    Some(value)
}

/// Text on one line.
fn line(node: Node, what: &str, most: usize, report: &mut Reporter) -> Option<String> {
    let at = node.line;
    let value = bounded(node, what, most, report)?;
    if value.trim_end().contains('\n') {
        report.add(
            at,
            format!("{what} has more than one line."),
            "Write it on one.",
        );
        return None;
    }
    Some(value.trim().to_owned())
}

fn list(node: Node, what: &str, most: usize, longest: usize, report: &mut Reporter) -> Vec<String> {
    let at = node.line;
    let found = texts(node, what, report);
    if found.len() > most {
        report.add(
            at,
            format!("{what} has {} entries, and at most {most}.", found.len()),
            "Leave some out.",
        );
    }
    let entries = found.into_iter().take(most).filter_map(|(value, at)| {
        let is_short = value.chars().count() <= longest && !value.contains('\n');
        if !is_short {
            report.add(
                at,
                format!("An entry of {what} is one line of at most {longest} characters."),
                "Make it shorter.",
            );
        }
        is_short.then_some(value)
    });
    entries.collect()
}

fn read_confirmed(node: Node, report: &mut Reporter) -> Vec<(String, String)> {
    let at = node.line;
    let wrong = |report: &mut Reporter, line| {
        report.add(
            line,
            "`confirmed` gives each repository the full hash of a commit.",
            "Leave it to Flab, or remove it.",
        );
    };
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::List(_) => {
            wrong(report, at);
            return Vec::new();
        }
    };
    let found = entries
        .into_iter()
        .filter_map(|Entry { key, line, value }| {
            let commit = match value.value {
                Value::Text(commit) if is_hash(&commit, 40) && !has_password(&key) => commit,
                _ => {
                    wrong(report, line);
                    return None;
                }
            };
            Some((key, commit))
        });
    found.collect()
}

fn is_hash(text: &str, shortest: usize) -> bool {
    (shortest..=64).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// An `https` address without a password, or a repository and one of its commits.
fn is_address(text: &str) -> bool {
    if text.chars().any(|c| c.is_whitespace() || c == '\\') || has_password(text) {
        return false;
    }
    if let Some(rest) = text.strip_prefix("https://") {
        return !rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or_default()
            .is_empty();
    }
    let Some((repository, commit)) = text.rsplit_once('@') else {
        return false;
    };
    is_hash(commit, 7)
        && repository
            .split_once('/')
            .is_some_and(|(host, path)| host.contains('.') && !path.is_empty())
}

/// Characters that draw nothing or turn the text around, also the tags, which can carry words that
/// nobody sees. Not the joiner of an emoji.
fn is_hidden(c: char) -> bool {
    let is_break = matches!(c, '\n' | '\r' | '\t' | '\u{200d}');
    !is_break && (crate::tool::hides_text(c) || matches!(c, '\u{e0000}'..='\u{e007f}'))
}

/// What a line must not have, and what it looks like it shouldn't.
fn check_lines(content: &str, mistakes: &mut Reporter, warnings: &mut Reporter) {
    let home = std::env::var("HOME").ok().filter(|home| home.len() > 1);
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    for (at, line) in content.lines().enumerate().map(|(at, line)| (at + 1, line)) {
        if let Some(c) = line.chars().find(|c| is_hidden(*c)) {
            mistakes.add(
                at,
                format!(
                    "This line has a character that can't be seen, U+{:04X}.",
                    u32::from(c)
                ),
                "Delete it. Type the line again if you can't find it.",
            );
        }
        // Git writes these around what two people changed. A line of `=` alone is also Markdown.
        if line.starts_with("<<<<<<< ") || line.starts_with(">>>>>>> ") {
            mistakes.add(
                at,
                "A Git conflict left this line.",
                "Choose what stays, and remove the lines that Git added.",
            );
        }
        if home
            .as_ref()
            .is_some_and(|home| line.contains(home.as_str()))
        {
            warnings.add(
                at,
                "The path of your home folder is in this line.",
                "Write a path that is right on every computer.",
            );
        }
        if looks_secret(line) {
            warnings.add(
                at,
                "This line looks like it has a token, a key or a password.",
                "Take it out. What is committed stays in Git's history.",
            );
        }
    }
}

/// Only the plain kinds. No check can find every secret.
pub(crate) fn looks_secret(line: &str) -> bool {
    token_in_line(line).is_some()
}

/// The fields that the form writes. The others stay in the file as they are.
const WRITTEN: [&str; 6] = ["title", "about", "from", "question", "options", "answer"];

/// The content of the file of a note that says `wanted`, or why Flab can't write it. `before` is the
/// file as it is now. Its other fields and its comments stay, and so do all fields of the top if the
/// form says the same as they do.
pub fn write_note(before: Option<&str>, wanted: &WrittenProductNote) -> Result<String, String> {
    let wanted = tidied(wanted);
    let before = before.unwrap_or_default();
    let breaks = if before.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let plain = before
        .strip_prefix('\u{feff}')
        .unwrap_or(before)
        .replace("\r\n", "\n");
    let (top, text) = match split(&plain) {
        Split::Plain => ("", plain.as_str()),
        Split::Fields(top, text) => (top, text),
        Split::Unclosed => {
            return Err(
                "The fields at the top aren't closed, so Flab can't tell them from the text. \
                 Repair the file in an editor."
                    .to_owned(),
            );
        }
    };
    let was = read_note(&plain, Path::new("")).note;
    let was = tidied(&WrittenProductNote {
        title: was.title.unwrap_or_default(),
        about: was.about,
        from: was.from,
        question: was.question.unwrap_or_default(),
        options: was.options,
        answer: was.answer.unwrap_or_default(),
        text: text.to_owned(),
    });
    if was == wanted && !before.is_empty() {
        return Ok(before.to_owned());
    }
    let same_fields = WrittenProductNote {
        text: wanted.text.clone(),
        ..was
    } == wanted;
    let top = if same_fields {
        top.to_owned()
    } else {
        fields_of(&wanted) + &kept(top)
    };
    let mut content = String::new();
    // A text that begins with such a line would be read as fields.
    let needs_top = !top.is_empty() || wanted.text.starts_with("---");
    if needs_top {
        content = format!("---\n{top}---\n");
        if !wanted.text.is_empty() {
            content.push('\n');
        }
    }
    content.push_str(&wanted.text);
    Ok(content.replace('\n', breaks))
}

fn tidied(note: &WrittenProductNote) -> WrittenProductNote {
    let one = |text: &str| text.replace("\r\n", "\n").trim().to_owned();
    let many = |all: &[String]| {
        let all = all.iter().map(|text| one(text));
        all.filter(|text| !text.is_empty()).collect()
    };
    let text = note.text.replace("\r\n", "\n");
    let text = text.trim_start_matches('\n').trim_end();
    WrittenProductNote {
        title: one(&note.title),
        about: many(&note.about),
        from: many(&note.from),
        question: one(&note.question),
        options: many(&note.options),
        answer: one(&note.answer),
        text: match text {
            "" => String::new(),
            text => format!("{text}\n"),
        },
    }
}

fn fields_of(note: &WrittenProductNote) -> String {
    // A string of JSON is one of YAML too, whatever it has.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut top = String::new();
    let mut field = |name: &str, one: &str, many: &[String]| {
        if !one.is_empty() {
            top += &format!("{name}: {}\n", quoted(one));
        }
        if !many.is_empty() {
            top += &format!("{name}:\n");
            for entry in many {
                top += &format!("  - {}\n", quoted(entry));
            }
        }
    };
    field("title", &note.title, &[]);
    field("about", "", &note.about);
    field("from", "", &note.from);
    field("question", &note.question, &[]);
    field("options", "", &note.options);
    field("answer", &note.answer, &[]);
    top
}

/// The lines of the top without the fields that the form writes. A field goes on until the next line
/// that begins one, or a comment.
fn kept(top: &str) -> String {
    let mut kept = String::new();
    let mut is_written = false;
    for line in top.split_inclusive('\n') {
        if line.starts_with('#') {
            is_written = false;
        } else if !line.starts_with([' ', '\t', '-', '\n', ']', '}']) {
            let key = line.split(':').next().unwrap_or_default();
            let key = key.trim().trim_matches(['"', '\'']);
            is_written = WRITTEN.contains(&key);
        }
        if !is_written {
            kept.push_str(line);
        }
    }
    kept
}

/// The content of the file with `confirmed` saying these, and nothing else changed. What it says of
/// another repository stays.
pub fn set_confirmed(content: &str, commits: &[(String, String)]) -> Result<String, String> {
    let breaks = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let plain = content
        .strip_prefix('\u{feff}')
        .unwrap_or(content)
        .replace("\r\n", "\n");
    let Split::Fields(top, text) = split(&plain) else {
        return Err("The note has no fields at the top to add `confirmed` to.".to_owned());
    };
    let mut all = read_note(&plain, Path::new("")).note.confirmed;
    for (repository, commit) in commits {
        match all.iter_mut().find(|(one, _)| one == repository) {
            Some(entry) => entry.1.clone_from(commit),
            None => all.push((repository.clone(), commit.clone())),
        }
    }
    // A string of JSON is one of YAML too, whatever it has.
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let entries: Vec<_> = all
        .iter()
        .map(|(repository, commit)| format!("{}: {}", quoted(repository), quoted(commit)))
        .collect();
    let line = format!("confirmed: {{ {} }}\n", entries.join(", "));
    let (mut new, mut is_old, mut is_written) = (String::new(), false, false);
    for one in top.split_inclusive('\n') {
        if one.starts_with('#') {
            is_old = false;
        } else if !one.starts_with([' ', '\t', '-', '\n', ']', '}']) {
            let key = one.split(':').next().unwrap_or_default();
            is_old = key.trim().trim_matches(['"', '\'']) == "confirmed";
            if is_old && !is_written {
                new.push_str(&line);
                is_written = true;
            }
        }
        if !is_old {
            new.push_str(one);
        }
    }
    if !is_written {
        new.push_str(&line);
    }
    let mut content = format!("---\n{new}---\n{text}");
    if content.len() > LARGEST_NOTE {
        return Err("With `confirmed`, the note is too long.".to_owned());
    }
    content = content.replace('\n', breaks);
    Ok(content)
}

/// The pattern of an entry of `about`, if it counts in `repository`. An entry that begins with the
/// address of one of the product's repositories and a `:` counts only there.
pub fn about_in<'a>(entry: &'a str, repositories: &[String], repository: &str) -> Option<&'a str> {
    let named = repositories.iter().find_map(|one| {
        let pattern = entry.strip_prefix(one.as_str())?.strip_prefix(':')?;
        Some((one, pattern))
    });
    match named {
        Some((one, pattern)) => (one == repository).then_some(pattern),
        None => Some(entry),
    }
}

/// Whether a pattern of `about` covers a path of a repository. `*` and `?` stay within one folder,
/// `**` goes across them, and a folder covers all below it.
pub fn matches_path(pattern: &str, path: &str) -> bool {
    Pattern::new(pattern).matches(path)
}

/// A pattern of `about`, taken apart once for many paths.
pub(crate) struct Pattern<'a> {
    /// What every path that it covers begins with.
    begin: &'a str,
    /// The same for the end.
    end: &'a str,
    /// Its folders and its file. None without a wildcard: then `begin` is a file or a folder.
    parts: Vec<&'a str>,
}

impl<'a> Pattern<'a> {
    pub fn new(pattern: &'a str) -> Self {
        let pattern = pattern.trim_end_matches('/');
        let is_wild = |c| matches!(c, '*' | '?');
        let Some(first) = pattern.find(is_wild) else {
            let (begin, end, parts) = (pattern, "", Vec::new());
            return Self { begin, end, parts };
        };
        let parts: Vec<_> = pattern.split('/').collect();
        let last = parts.last().expect("a split has a part");
        Self {
            // Without the slash before a `**`, which can stand for no folder.
            begin: pattern[..first].trim_end_matches('/'),
            end: last.rsplit(is_wild).next().unwrap_or_default(),
            parts,
        }
    }

    pub fn matches(&self, path: &str) -> bool {
        let Some(after) = path.strip_prefix(self.begin) else {
            return false;
        };
        if self.parts.is_empty() {
            return !self.begin.is_empty() && (after.is_empty() || after.starts_with('/'));
        }
        path.ends_with(self.end) && self.matches_parts(path)
    }

    /// Whether it covers one of these, which are in order. Looks only at those that begin as it does.
    pub fn matches_any(&self, paths: &[&str]) -> bool {
        let from = |begin: &str| &paths[paths.partition_point(|path| *path < begin)..];
        if self.parts.is_empty() {
            let below = format!("{}/", self.begin);
            let near = [from(self.begin).first(), from(&below).first()];
            return near.into_iter().flatten().any(|path| self.matches(path));
        }
        let near = from(self.begin).iter();
        near.take_while(|path| path.starts_with(self.begin))
            .any(|path| self.matches(path))
    }

    fn matches_parts(&self, path: &str) -> bool {
        // Where to go back to after a `**`, as in `matches_name`. The path is what is left of it.
        let (mut p, mut rest, mut stars) = (0, Some(path), None);
        while let Some(now) = rest {
            let part = self.parts.get(p);
            if part == Some(&"**") {
                p += 1;
                stars = Some((p, now));
                continue;
            }
            let (name, after) = first_part(now);
            if part.is_some_and(|part| matches_name(part, name)) {
                (p, rest) = (p + 1, after);
            } else if let Some((at, from)) = stars {
                // The `**` takes one more.
                let (_, after) = first_part(from);
                (p, rest) = (at, after);
                stars = after.map(|after| (at, after));
            } else {
                return false;
            }
        }
        self.parts[p..].iter().all(|part| *part == "**")
    }
}

fn first_part(path: &str) -> (&str, Option<&str>) {
    match path.split_once('/') {
        Some((name, rest)) => (name, Some(rest)),
        None => (path, None),
    }
}

fn matches_name(pattern: &str, name: &str) -> bool {
    // Where to go back to after a `*`, so that many of them don't take forever.
    let (mut pattern, mut name, mut star) = (pattern.chars(), name.chars(), None);
    loop {
        let mut rest = name.clone();
        match (pattern.next(), rest.next()) {
            (Some('*'), _) => star = Some((pattern.clone(), name.clone())),
            (Some(wanted), Some(c)) if wanted == '?' || wanted == c => name = rest,
            (None, None) => return true,
            _ => {
                // The `*` takes one more.
                let Some((after, from)) = star.as_mut() else {
                    return false;
                };
                if from.next().is_none() {
                    return false;
                }
                (pattern, name) = (after.clone(), from.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests;
