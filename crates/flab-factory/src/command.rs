//! The commands that a tool names in its `extension.yaml`. See
//! `docs/decisions/0016-named-commands.md#a-command-is-a-list-of-words`.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::{fs, ops::RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::{
    fields::{Fields, check_name, text, texts},
    problem::Reporter,
    yaml::{Entry, Node, Value},
};

const FIELDS: [&str; 6] = [
    "run",
    "files",
    "environment",
    "follows",
    "seconds",
    "megabytes",
];
const SECONDS: u64 = 30;
const MOST_SECONDS: u64 = 600;
const MEGABYTES: u64 = 5;
const MOST_MEGABYTES: u64 = 16;
/// All files of one command together, in bytes. They are read again for each start.
const LARGEST_FILES: u64 = 5_000_000;
/// What a shell would do something with. Only a command that is written as a list can have them.
const SHELL_SIGNS: &str = "'\"`|&;<>()$\\*?";
pub(crate) const SHELLS: [&str; 6] = ["sh", "bash", "dash", "zsh", "ksh", "fish"];

/// A program with its arguments, which Flab starts without a shell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Command {
    /// The program and its arguments. `{name}` in one stands for a value that the tool gives.
    pub words: Vec<String>,
    /// The files of the tool that it uses, from the tool's folder. Those that `words` name are here
    /// too.
    pub files: Vec<String>,
    /// The names of the variables it gets besides the usual ones.
    pub environment: Vec<String>,
    /// Its output is shown as it comes, until nobody looks any more. Then the two limits below don't
    /// count.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follows: bool,
    /// How long it may take.
    pub seconds: u64,
    /// How much it may print.
    pub megabytes: u64,
}

/// A part of a word.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Text(&'a str),
    Value(&'a str),
}

impl Command {
    /// The values that it needs, in the order they appear.
    pub fn values(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for piece in self.words.iter().flat_map(|word| pieces(word)) {
            if let Piece::Value(name) = piece
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        names
    }

    /// The words with their values. Each word stays one word, whatever is in its values. Fails with
    /// a message for people.
    pub fn fill(&self, values: &BTreeMap<String, String>) -> Result<Vec<String>, String> {
        let known = self.values();
        if let Some(name) = known.iter().find(|name| !values.contains_key(**name)) {
            return Err(format!("it needs a value for `{name}`"));
        }
        if let Some(name) = values.keys().find(|name| !known.contains(&name.as_str())) {
            return Err(format!("it has no value called `{name}`"));
        }
        let mut words = Vec::new();
        for word in &self.words {
            let mut filled = String::new();
            for piece in pieces(word) {
                filled += match piece {
                    Piece::Text(text) => text,
                    Piece::Value(name) => &values[name],
                };
            }
            if filled.contains('\0') {
                return Err("a value has a character that no program can get".to_owned());
            }
            let can_be_an_option = !words.iter().any(|word| word == "--");
            if can_be_an_option
                && filled.starts_with('-')
                && let Some(Piece::Value(name)) = pieces(word).first()
            {
                return Err(format!(
                    "the value of `{name}` begins with a dash, so the program could take it for an \
                     option. In extension.yaml, write `--` before it if the program knows that, or \
                     something like `--{name}={{{name}}}`"
                ));
            }
            words.push(filled);
        }
        Ok(words)
    }
}

/// One line for people. A word that could be mistaken for something else is in quotes.
impl std::fmt::Display for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let is_plain = |c: char| c.is_ascii_graphic() && !SHELL_SIGNS.contains(c);
        for (index, word) in self.words.iter().enumerate() {
            let space = if index == 0 { "" } else { " " };
            if !word.is_empty() && word.chars().all(is_plain) {
                write!(f, "{space}{word}")?;
            } else {
                // Shows characters that nobody could see as their code.
                write!(f, "{space}{word:?}")?;
            }
        }
        Ok(())
    }
}

/// Cuts a word into text and values. Braces with anything but a name in them are text.
fn pieces(word: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let (mut start, mut from) = (0, 0);
    while let Some(open) = word[from..].find('{').map(|at| from + at) {
        from = open + 1;
        let Some(close) = word[from..].find('}').map(|at| from + at) else {
            break;
        };
        let name = &word[from..close];
        if !is_value_name(name) {
            continue;
        }
        if start < open {
            pieces.push(Piece::Text(&word[start..open]));
        }
        pieces.push(Piece::Value(name));
        (start, from) = (close + 1, close + 1);
    }
    if start < word.len() {
        pieces.push(Piece::Text(&word[start..]));
    }
    pieces
}

fn is_value_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Reads the field `commands`. Without the tool's `folder`, nothing is known about its files.
pub(crate) fn read_commands(
    node: Node,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> Vec<(String, Command)> {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                "`commands` should give each command a name.",
                "Write it as `commands: { pods: kubectl get pods }`.",
            );
            return Vec::new();
        }
    };
    let mut commands = Vec::new();
    for Entry { key, line, value } in entries {
        check_name(&key, line, "the name of a command", report);
        if let Some(command) = read_command(&key, value, line, folder, report) {
            commands.push((key, command));
        }
    }
    commands
}

pub(crate) fn read_command(
    name: &str,
    node: Node,
    line: usize,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> Option<Command> {
    let owner = format!("the command `{name}`");
    let mut command = Command {
        words: Vec::new(),
        files: Vec::new(),
        environment: Vec::new(),
        follows: false,
        seconds: SECONDS,
        megabytes: MEGABYTES,
    };
    let (run, listed) = if matches!(node.value, Value::Map(_)) {
        let mut fields = Fields::read(node, line, owner.as_str(), &FIELDS, report)?;
        let run = fields.require("run", "run: kubectl get pods", report);
        let mut list = |field: &str, report: &mut Reporter| {
            let node = fields.take(field);
            node.map(|node| texts(node, &format!("`{field}`"), report))
                .unwrap_or_default()
        };
        let files = list("files", report);
        for (name, line) in list("environment", report) {
            check_variable(&name, line, report);
            command.environment.push(name);
        }
        let follows = fields.take("follows");
        command.follows =
            follows.is_some_and(|node| crate::adds::read_yes_or_no(node, "`follows`", report));
        for field in ["seconds", "megabytes"] {
            if command.follows && fields.has(field) {
                report.add(
                    fields.line_of(field),
                    format!("`{field}` is a limit, and a command that follows has none."),
                    "Remove it. The command ends when nobody looks at its output any more.",
                );
                fields.take(field);
            }
        }
        let mut number = |field: &str, most: u64, usual: u64, report: &mut Reporter| {
            let node = fields.take(field);
            node.and_then(|node| read_number(node, field, 1..=most, report))
                .unwrap_or(usual)
        };
        command.seconds = number("seconds", MOST_SECONDS, SECONDS, report);
        command.megabytes = number("megabytes", MOST_MEGABYTES, MEGABYTES, report);
        (run?, files)
    } else {
        (node, Vec::new())
    };
    let line = run.line;
    command.words = read_words(run, &owner, report)?;
    check_program(&command.words, line, report);
    if let Some(folder) = folder {
        for (file, line) in listed {
            command
                .files
                .extend(file_of(folder, &file, true, line, report));
        }
        let (program, others) = command.words.split_first().expect("it has a program");
        if program.contains('/') {
            command
                .files
                .extend(file_of(folder, program, true, line, report));
        } else if folder.join(program).is_file() {
            report.add(
                line,
                format!("`{program}` is a file of this tool, and Flab would look for a program."),
                format!("Write `./{program}`."),
            );
        }
        for word in others {
            // `--config=pods.yaml` names a file too.
            let after = word.split_once('=').map(|(_, after)| after);
            for name in [Some(word.as_str()), after].into_iter().flatten() {
                command
                    .files
                    .extend(file_of(folder, name, false, line, report));
            }
        }
        command.files.sort();
        command.files.dedup();
        check_size(folder, &command.files, line, report);
    }
    Some(command)
}

fn read_words(node: Node, owner: &str, report: &mut Reporter) -> Option<Vec<String>> {
    let line = node.line;
    let Value::List(items) = node.value else {
        let line_of_words = text(node, owner, report)?;
        if let Some(sign) = line_of_words.chars().find(|c| SHELL_SIGNS.contains(*c)) {
            report.add(
                line,
                format!("Flab starts {owner} without a shell, so `{sign}` does nothing special."),
                "Put what needs a shell into a script in the tool's folder, such as \
                 `bash report.sh`. If you mean the character itself, write the command as a list, \
                 such as `[grep, \"two words\", notes.txt]`.",
            );
        }
        let words: Vec<_> = line_of_words.split_whitespace().collect();
        if let Some(word) = words.iter().find(|word| word.starts_with('~')) {
            report.add(
                line,
                format!(
                    "Flab starts {owner} without a shell, so `{word}` isn't in your home folder."
                ),
                "Write the full path, or use a script that has `$HOME`.",
            );
        }
        let is_left =
            |piece: &Piece| matches!(piece, Piece::Text(text) if text.contains(['{', '}']));
        if let Some(word) = words.iter().find(|word| pieces(word).iter().any(is_left)) {
            report.add(
                line,
                format!("`{word}` has a brace that doesn't belong to a value."),
                "Write a value as `{name}`, with letters, digits, `-` and `_`. If you mean the \
                 character itself, write the command as a list, such as `[grep, \"{\", notes.txt]`.",
            );
        }
        return Some(words.into_iter().map(str::to_owned).collect());
    };
    let mut words = Vec::new();
    for item in items {
        match item.value {
            Value::Text(word) if word.contains('\0') => report.add(
                item.line,
                format!("A word of {owner} has a character that no program can get."),
                "Remove the character with the code 0.",
            ),
            Value::Text(word) => words.push(word),
            Value::Invalid => {}
            Value::List(_) | Value::Map(_) => report.add(
                item.line,
                format!("A word of {owner} should be plain text."),
                "Put it in quotes.",
            ),
        }
    }
    if words.first().is_none_or(String::is_empty) {
        report.add(
            line,
            format!("There is no program in {owner}."),
            "Begin with one, such as `kubectl`.",
        );
        return None;
    }
    Some(words)
}

fn check_program(words: &[String], line: usize, report: &mut Reporter) {
    let is_value = |piece: &Piece| matches!(piece, Piece::Value(_));
    if pieces(&words[0]).iter().any(is_value) {
        report.add(
            line,
            "A value can't choose the program.",
            "Name the program, and use values only after it.",
        );
    }
    let is_shell = |word: &String| {
        let name = Path::new(word).file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| SHELLS.contains(&name))
    };
    let runs_text = |word: &str| {
        let letters = word.strip_prefix('-').unwrap_or_default();
        let is_letters = letters.chars().all(|c| c.is_ascii_alphabetic());
        word.starts_with("--command") || is_letters && letters.contains('c')
    };
    let Some(shell) = words.iter().position(is_shell) else {
        return;
    };
    // Finds `bash -lc`, `env sh -c` and `bash -o pipefail -c`, but not `bash report.sh -c`.
    let mut options = words[shell + 1..].iter();
    while let Some(word) = options.next()
        && word.starts_with(['-', '+'])
    {
        if runs_text(word) {
            report.add(
                line,
                format!(
                    "`{} {word}` runs text, and a value could change it.",
                    words[shell]
                ),
                "Put the text into a script in the tool's folder, such as `bash report.sh`.",
            );
            return;
        }
        if word == "-o" || word == "-O" {
            options.next();
        }
    }
}

/// The file of the tool with this name, if there is one. `has_to` says that there should be.
fn file_of(
    folder: &Path,
    name: &str,
    has_to: bool,
    line: usize,
    report: &mut Reporter,
) -> Option<String> {
    let path = Path::new(name);
    let real = folder.canonicalize().ok()?;
    if path.is_absolute() {
        // A program of the computer, or any other file. Flab has nothing to do with it.
        let inside = path.canonicalize().ok()?;
        let inside = inside.strip_prefix(&real).ok()?;
        report.add(
            line,
            format!("`{name}` is the full path of a file of this tool."),
            format!("Write it from the tool's folder: `./{}`.", inside.display()),
        );
        return None;
    }
    if path.components().any(|part| part == Component::ParentDir) && !name.contains("://") {
        report.add(
            line,
            format!("`{name}` has `..` in it."),
            "A command starts with only the files of its tool. Write the path of one from the \
             tool's folder, and copy what is outside into it.",
        );
        return None;
    }
    let parts = path.components().filter(|part| *part != Component::CurDir);
    let clean: PathBuf = parts.collect();
    let place = folder.join(&clean);
    let says_file = has_to || name.starts_with("./");
    // Also a link to nothing counts as there.
    if fs::symlink_metadata(&place).is_err() {
        let is_value = |piece: &Piece| matches!(piece, Piece::Value(_));
        if says_file && !pieces(name).iter().any(is_value) {
            report.add(
                line,
                format!(
                    "There is no file `{}` in the tool's folder.",
                    clean.display()
                ),
                "Create it, or repair the name.",
            );
        }
        return None;
    }
    let problem = |message: String, fix: &str, report: &mut Reporter| {
        report.add(line, message, fix);
        None
    };
    let shown = clean.display();
    let Ok(target) = place.canonicalize() else {
        return problem(
            format!("`{shown}` is a link to nothing."),
            "Replace it with the file itself.",
            report,
        );
    };
    if !target.starts_with(&real) {
        return problem(
            format!("`{shown}` is a link that leads out of the tool's folder."),
            "Replace it with a copy of the file.",
            report,
        );
    }
    if !target.is_file() {
        if has_to {
            return problem(
                format!("`{shown}` isn't a file."),
                "Name each file that the command uses.",
                report,
            );
        }
        return None;
    }
    let unseen = |part: Component| {
        let part = part.as_os_str().to_string_lossy();
        part.starts_with('.') || part == "node_modules"
    };
    if clean.components().any(unseen) {
        return problem(
            format!(
                "A command can't use `{shown}`, because Flab leaves out hidden files and `node_modules`."
            ),
            "Give the file another name or place in the tool's folder.",
            report,
        );
    }
    clean.to_str().map(str::to_owned)
}

fn check_variable(name: &str, line: usize, report: &mut Reporter) {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if name.starts_with(|c: char| c.is_ascii_digit()) || !name.chars().all(allowed) {
        report.add(
            line,
            format!("`{name}` can't be the name of a variable."),
            "Write only its name, such as `KUBECONFIG`. Its value comes from your environment.",
        );
    }
}

fn check_size(folder: &Path, files: &[String], line: usize, report: &mut Reporter) {
    let size = |file: &String| fs::metadata(folder.join(file)).map_or(0, |about| about.len());
    let all: u64 = files.iter().map(size).sum();
    if all > LARGEST_FILES {
        report.add(
            line,
            format!(
                "The files of this command have more than {} MB.",
                LARGEST_FILES / 1_000_000
            ),
            "Keep large files outside the tool's folder, and use their full path.",
        );
    }
}

pub(crate) fn read_number(
    node: Node,
    field: &str,
    allowed: RangeInclusive<u64>,
    report: &mut Reporter,
) -> Option<u64> {
    let line = node.line;
    let written = text(node, &format!("`{field}`"), report)?;
    let number = written.parse().ok().filter(|it| allowed.contains(it));
    if number.is_none() {
        report.add(
            line,
            format!("`{field}` can't be `{written}`."),
            format!(
                "Write a whole number from {} to {}.",
                allowed.start(),
                allowed.end()
            ),
        );
    }
    number
}
