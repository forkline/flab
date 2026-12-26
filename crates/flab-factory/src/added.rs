//! Extensions that somebody else wrote: what they are called, and the lines of `extensions.yaml`
//! that name them. See `docs/decisions/0072-what-an-extension-is-made-of.md#names`.
//!
//! An address is only ever `https` or SSH here, without a password. Whatever Git could take for an
//! option or for a program of its own is refused before anything asks it.

use std::path::{Path, PathBuf};

use crate::{
    address::{has_password, repository_address},
    problem::{Problem, Reporter},
    tool::LONGEST_NAME,
    yaml::{self, Value},
};

/// The file in the Flab repository, and the one in the data folder for what is only on this computer.
pub const ADDED_FILE: &str = "extensions.yaml";
/// The author of everything that comes from a folder on this computer.
const FOLDER: &str = "folder";
/// Names that nobody else can have, however they are written.
const TAKEN: [&str; 3] = ["flab", "local", FOLDER];
/// So many extensions can be in a file.
const MOST: usize = 100;
const LONGEST_TAG: usize = 100;
const HEAD: &str =
    "# Extensions of others: an address, its commit and its tag. `flab add` writes this.\n";

/// Where an extension comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Git {
        /// As it is given to Git and written in the file.
        url: String,
        /// Without the way to get there, such as `code.example/acme/tasks`.
        address: String,
    },
    /// The full path of a folder on this computer.
    Folder(PathBuf),
}

/// Which version of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Version {
    /// What the repository begins with now.
    Newest,
    Tag(String),
    Commit(String),
}

/// One line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddedLine {
    pub origin: Origin,
    /// Such as `acme/tasks`.
    pub name: String,
    /// The hash of the commit, or of what was in the folder.
    pub commit: String,
    pub tag: Option<String>,
    /// Counted from 1.
    pub line: usize,
}

impl Origin {
    /// Reads an address, and which version of it. An error is a sentence for people, and never has a
    /// password of the address in it.
    pub fn parse(text: &str) -> Result<(Self, Version), String> {
        let text = text.trim();
        if text.contains("::") {
            return Err(
                "an address with `::` has Git start a program of its choice, so Flab takes none"
                    .to_owned(),
            );
        }
        if !text.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(
                "this address has a space, or a character that isn't plain and could look like \
                 another one"
                    .to_owned(),
            );
        }
        let (scheme, rest) = match text.split_once("://") {
            Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
            None => (None, text),
        };
        // Behind the host, so that the user of SSH isn't taken for it.
        let slash = rest.find('/').unwrap_or(rest.len());
        let start = match scheme {
            Some(_) => slash,
            None => rest.find(':').map_or(slash, |colon| colon.min(slash)),
        };
        let at = rest[start..].find('@').map(|at| start + at);
        let (rest, version) = match at {
            Some(at) => (&rest[..at], read_version(&rest[at + 1..])),
            None => (rest, Ok(Version::Newest)),
        };
        let whole = match &scheme {
            Some(scheme) => format!("{scheme}://{rest}"),
            None => rest.to_owned(),
        };
        if has_password(&whole) {
            return Err(
                "this address has a name or a password in it, and it would be written into your Flab \
                 repository. Leave it out, and sign in to that host through Git"
                    .to_owned(),
            );
        }
        let version = version?;
        let is_short = scheme.is_none() && rest.find(':').is_some_and(|colon| colon < slash);
        let url = match scheme.as_deref() {
            Some("https" | "ssh") => whole,
            Some(other) => {
                return Err(format!(
                    "Flab gets an extension with https or SSH, and not with {other}"
                ));
            }
            // The short form of SSH.
            None if is_short => whole,
            None if !rest[..slash].contains('.') => {
                return Err("an extension is added by its whole address, such as \
                     https://code.example/acme/tasks. There is no list of names yet"
                    .to_owned());
            }
            None => format!("https://{whole}"),
        };
        let url = url.trim_end_matches('/').to_owned();
        let place = url.split_once("://").map_or(url.as_str(), |(_, rest)| rest);
        let (host, path) = place.split_once(['/', ':']).unwrap_or((place, ""));
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let is_option = [place, host, path].iter().any(|one| one.starts_with('-'));
        // `host:8443/acme/tasks` would be read as a port in one place and as a path in another.
        let port = is_short.then(|| path.split('/').next().unwrap_or_default());
        let is_port = port.is_some_and(|port| port.bytes().all(|byte| byte.is_ascii_digit()));
        let address = repository_address(&url).filter(|_| !is_option && !is_port);
        let Some(address) = address else {
            return Err(
                "this isn't the address of a repository. Write it like \
                 https://code.example/acme/tasks, and @ with a tag or a commit after it if you want \
                 one"
                .to_owned(),
            );
        };
        Ok((Self::Git { url, address }, version))
    }

    /// What it is called on this computer: the author and the name, such as `acme/tasks`. In small
    /// letters, so that no two differ only in that.
    pub fn name(&self) -> Result<String, String> {
        let (author, name) = match self {
            Self::Folder(path) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                (FOLDER.to_owned(), name.into_owned())
            }
            Self::Git { address, .. } => {
                let mut parts = address.rsplit('/');
                let name = parts.next().unwrap_or_default().to_owned();
                // The path can have one part only. Then the host says whose it is.
                (parts.next().unwrap_or_default().to_owned(), name)
            }
        };
        let word = |text: &str| {
            let word: String = text
                .to_ascii_lowercase()
                .chars()
                .map(|c| if ".~+:".contains(c) { '-' } else { c })
                .collect();
            let word = word.trim_matches('-').to_owned();
            (is_word(&word)).then_some(word).ok_or_else(|| {
                format!(
                    "“{text}” can't be a part of its name here. That takes 1 to {LONGEST_NAME} \
                     letters, digits, `-` and `_`"
                )
            })
        };
        let (author, name) = (word(&author)?, word(&name)?);
        if matches!(self, Self::Git { .. }) && looks_taken(&author) {
            return Err(format!(
                "it would be called {author}/{name}, which could be taken for one of Flab's or \
                 yours. Get it with Git yourself, look at it, and add that folder"
            ));
        }
        Ok(format!("{author}/{name}"))
    }

    /// Whether both are the same place, however they are written.
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Git { address: a, .. }, Self::Git { address: b, .. }) => {
                a.eq_ignore_ascii_case(b)
            }
            (a, b) => a == b,
        }
    }

    /// As the file has it.
    pub fn text(&self) -> String {
        match self {
            Self::Git { url, .. } => url.clone(),
            Self::Folder(path) => path.to_string_lossy().into_owned(),
        }
    }
}

fn is_word(word: &str) -> bool {
    word.len() <= LONGEST_NAME
        && word.starts_with(|c: char| c.is_ascii_alphanumeric())
        && word
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

/// Whether somebody could read this as a name that belongs to Flab or to the person.
fn looks_taken(author: &str) -> bool {
    let plain = |text: &str| -> String {
        let text = text.to_ascii_lowercase();
        let letters = text.chars().filter(|c| !"-_".contains(*c));
        letters
            .map(|c| match c {
                '1' | 'i' => 'l',
                '0' => 'o',
                '4' => 'a',
                '8' => 'b',
                other => other,
            })
            .collect()
    };
    let author = plain(author);
    TAKEN.iter().any(|taken| plain(taken) == author)
}

/// Whether this can be the full name of a tool or a connector of an added extension, such as
/// `acme/tasks` or `acme/tasks.board`.
pub fn is_added_name(name: &str) -> bool {
    let Some((author, rest)) = name.split_once('/') else {
        return false;
    };
    let mut parts = rest.splitn(2, '.');
    is_word(author) && (author == FOLDER || !looks_taken(author)) && parts.all(is_word)
}

/// Whether this is a whole hash of Git's, or of a folder.
pub fn is_whole_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn read_version(text: &str) -> Result<Version, String> {
    if is_whole_hash(text) {
        return Ok(Version::Commit(text.to_ascii_lowercase()));
    }
    if is_tag(text) {
        return Ok(Version::Tag(text.to_owned()));
    }
    Err("after the @ comes a tag, or a commit with all its 40 or 64 characters".to_owned())
}

/// As `git check-ref-format` has it, and nothing that YAML or a program could take for more.
fn is_tag(text: &str) -> bool {
    let is_part = |part: &str| {
        let end = part.len().saturating_sub(5);
        !part.is_empty()
            && !part.starts_with('.')
            && !part
                .get(end..)
                .is_some_and(|end| end.eq_ignore_ascii_case(".lock"))
    };
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.+/".contains(&byte);
    text.len() <= LONGEST_TAG
        && text.bytes().all(is_plain)
        && !text.starts_with('-')
        && !text.ends_with('.')
        && !text.contains("..")
        && text.split('/').all(is_part)
}

/// Reads the file. `folders` says that it is the one of the data folder, which has folders of this
/// computer and nothing else. A line with a mistake costs only itself.
pub fn read_added(text: &str, file: &Path, folders: bool) -> (Vec<AddedLine>, Vec<Problem>) {
    let mut report = Reporter::new(file);
    let has_some = text.lines().any(|line| {
        let line = line.trim_start_matches('\u{feff}').trim();
        !line.is_empty() && !line.starts_with('#')
    });
    let node = has_some
        .then(|| yaml::parse(text, 1, &mut report))
        .flatten();
    let items = match node.map(|node| (node.line, node.value)) {
        None | Some((_, Value::Invalid)) => Vec::new(),
        Some((_, Value::List(items))) => items,
        Some((line, _)) => {
            report.add(
                line,
                "This should be a list, with one extension in each line.",
                "Write `- https://code.example/acme/tasks` and the commit after it.",
            );
            Vec::new()
        }
    };
    if items.len() > MOST {
        report.add(
            items[MOST].line,
            format!("There are more than {MOST} extensions, and Flab reads only so many."),
            "Remove those that you don't need.",
        );
    }
    let mut lines: Vec<AddedLine> = Vec::new();
    for item in items.into_iter().take(MOST) {
        let number = item.line;
        let Value::Text(text) = item.value else {
            report.add(
                number,
                "An extension is one line of text.",
                "Write its address, its commit and maybe its tag, with a space between.",
            );
            continue;
        };
        let read = if folders {
            read_folder(&text)
        } else {
            read_git(&text)
        };
        let named =
            read.and_then(|(origin, commit, tag)| Ok((origin.name()?, origin, commit, tag)));
        match named {
            Ok((name, origin, commit, tag)) => {
                if lines
                    .iter()
                    .any(|line| line.name == name && line.origin.is_same(&origin))
                {
                    report.add(
                        number,
                        format!("{name} is here twice, and the first line counts."),
                        "Remove one of them.",
                    );
                    continue;
                }
                lines.push(AddedLine {
                    origin,
                    name,
                    commit,
                    tag,
                    line: number,
                });
            }
            Err(why) => report.add(number, sentence(&why), "Correct the line, or remove it."),
        }
    }
    (lines, report.finish())
}

fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().map(|first| first.to_uppercase().to_string());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

type Read = (Origin, String, Option<String>);

fn read_git(text: &str) -> Result<Read, String> {
    let mut words = text.split_whitespace();
    let address = words.next().unwrap_or_default();
    if address.starts_with(['/', '.', '~']) {
        return Err(
            "a folder of one computer means nothing to a colleague, so this file takes only an \
             address with https or SSH"
                .to_owned(),
        );
    }
    let (origin, version) = Origin::parse(address)?;
    let commit = words.next().unwrap_or_default();
    if version != Version::Newest || !is_whole_hash(commit) {
        return Err(
            "after the address and a space comes its commit, with all its 40 or 64 characters"
                .to_owned(),
        );
    }
    let tag = words.next().map(str::to_owned);
    if words.next().is_some() || tag.as_ref().is_some_and(|tag| !is_tag(tag)) {
        return Err("after the commit there can only be its tag".to_owned());
    }
    Ok((origin, commit.to_ascii_lowercase(), tag))
}

fn read_folder(text: &str) -> Result<Read, String> {
    let read = text.trim().rsplit_once(' ');
    let read = read.filter(|(path, hash)| Path::new(path).is_absolute() && is_whole_hash(hash));
    let (path, hash) = read.ok_or(
        "a line here has the full path of a folder, and the hash of what was in it".to_owned(),
    )?;
    Ok((
        Origin::Folder(path.trim().into()),
        hash.to_ascii_lowercase(),
        None,
    ))
}

/// The text with this line in it: in the place of the one that `before` has for the same extension,
/// or else at the end. Everything else stays as it was written. An error says what to do by hand.
pub fn write_added(before: Option<&str>, new: &AddedLine, folders: bool) -> Result<String, String> {
    let mut written = format!("- {} {}", new.origin.text(), new.commit);
    if let Some(tag) = &new.tag {
        written += &format!(" {tag}");
    }
    let before = before.unwrap_or(HEAD);
    let (lines, _) = read_added(before, Path::new(ADDED_FILE), folders);
    let old = lines.iter().find(|line| line.name == new.name);
    let after = match old {
        Some(old) => with_line(before, old.line, Some(&written)),
        None => {
            let mut after = before.to_owned();
            if !after.is_empty() && !after.ends_with('\n') {
                after.push('\n');
            }
            Some(format!("{after}{written}\n"))
        }
    };
    // Whatever the rest of the file is, it has to say this now, and the others as before.
    let says_this = |after: &String| {
        let (now, _) = read_added(after, Path::new(ADDED_FILE), folders);
        let others = |all: &[AddedLine]| -> Vec<_> {
            let all = all.iter().filter(|line| line.name != new.name);
            all.map(|line| (line.name.clone(), line.commit.clone()))
                .collect()
        };
        let found = now.iter().find(|line| line.name == new.name);
        others(&now) == others(&lines)
            && found.is_some_and(|line| {
                (&line.origin, &line.commit, &line.tag) == (&new.origin, &new.commit, &new.tag)
            })
    };
    after.filter(says_this).ok_or_else(|| {
        format!("Flab can't write into {ADDED_FILE} as it is. Add this line yourself: {written}")
    })
}

/// The text without the line of this extension.
pub fn remove_added(before: &str, name: &str, folders: bool) -> Result<String, String> {
    let (lines, _) = read_added(before, Path::new(ADDED_FILE), folders);
    let mine = lines.iter().filter(|line| line.name == name);
    let mut numbers: Vec<_> = mine.map(|line| line.line).collect();
    numbers.reverse();
    let after = numbers.iter().try_fold(before.to_owned(), |text, line| {
        with_line(&text, *line, None)
    });
    let is_gone = |after: &String| {
        let (now, _) = read_added(after, Path::new(ADDED_FILE), folders);
        now.len() + numbers.len() == lines.len() && now.iter().all(|line| line.name != name)
    };
    after.filter(is_gone).ok_or_else(|| {
        format!("Flab can't take {name} out of {ADDED_FILE} as it is. Remove its line yourself")
    })
}

/// Puts another line in the place of one that is a whole item of a list, or takes it out.
fn with_line(text: &str, number: usize, new: Option<&str>) -> Option<String> {
    let mut lines: Vec<_> = text.split_inclusive('\n').map(str::to_owned).collect();
    let line = lines.get_mut(number.checked_sub(1)?)?;
    if !line.trim_start().starts_with("- ") {
        return None;
    }
    let indent = line.len() - line.trim_start().len();
    let end = if line.ends_with('\n') { "\n" } else { "" };
    *line = match new {
        // What somebody wrote behind it is about the version before.
        Some(new) => format!("{}{new}{end}", &line[..indent]),
        None => String::new(),
    };
    Some(lines.concat())
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "4f2c4f2c4f2c4f2c4f2c4f2c4f2c4f2c4f2c4f2c";

    fn name(text: &str) -> Result<String, String> {
        Origin::parse(text)?.0.name()
    }

    #[test]
    fn an_address_says_what_it_is_called() {
        for (text, expected) in [
            ("https://code.example/acme/tasks", "acme/tasks"),
            ("https://code.example/Acme/Tasks.git", "acme/tasks"),
            ("https://code.example/Acme/flab.tasks/", "acme/flab-tasks"),
            (
                "https://code.example:8443/a/b/acme/tasks@v1.2.0",
                "acme/tasks",
            ),
            ("https://code.example/~acme/tasks", "acme/tasks"),
            ("https://code.example/tasks", "code-example/tasks"),
            ("ssh://git@code.example:2222/acme/tasks.git", "acme/tasks"),
            ("git@code.example:acme/tasks.git@release/1.0", "acme/tasks"),
            ("code.example/acme/tasks", "acme/tasks"),
        ] {
            assert_eq!(name(text).as_deref(), Ok(expected), "{text}");
        }
    }

    #[test]
    fn what_git_could_take_for_something_else_is_refused() {
        for text in [
            "",
            "ext::sh -c touch% x",
            "ext::sh",
            "https://code.example/acme/tasks::x",
            "file:///srv/tasks",
            "http://code.example/acme/tasks",
            "git://code.example/acme/tasks",
            "--upload-pack=touch",
            "-oProxyCommand=x:acme/tasks",
            "ssh://-oProxyCommand=x/acme/tasks",
            "git@-code.example:acme/tasks",
            "git@code.example:-acme/tasks",
            "git@code.example:2222/acme/tasks",
            "https://code.example",
            "https://code.example/acme/../tasks",
            "https://code.example/acme/tasks?x=1",
            "https://code.example/acme/tasks#main",
            "https://code.example/acme/tasks --upload-pack=x",
            // The first letter of the author is a Cyrillic one.
            "https://code.example/\u{430}cme/tasks",
            "https://code.example/acme/tasks@--upload-pack=x",
            "https://code.example/acme/tasks@v1:refs/heads/main",
            "https://code.example/acme/tasks@../x",
            "https://code.example/acme/tasks@",
            "/srv/tasks",
            "../tasks",
            "acme/tasks",
        ] {
            assert!(Origin::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_password_is_refused_and_not_repeated() {
        for text in [
            "https://robin:geheim@code.example/acme/tasks",
            "https://geheim@code.example/acme/tasks",
            "https://geheim@code.example/acme/tasks@v1",
            "ssh://robin:geheim@code.example/acme/tasks",
            "https://code.example@geheim.example/acme/tasks",
        ] {
            let why = Origin::parse(text).unwrap_err();
            assert!(
                why.contains("password") && !why.contains("geheim"),
                "{text}: {why}"
            );
        }
    }

    #[test]
    fn nobody_is_called_like_flab() {
        for author in [
            "flab", "Flab", "FLAB", "f1ab", "fiab", "fl4b", "fla8", "f-l-a-b", "local", "l0cal",
            "folder",
        ] {
            let why = name(&format!("https://code.example/{author}/run-list")).unwrap_err();
            assert!(why.contains("taken for"), "{author}: {why}");
        }
        assert!(name("https://code.example/labour/tasks").is_ok());
        for (name, is_one) in [
            ("acme/tasks", true),
            ("acme/tasks.board", true),
            ("acme/tasks.board.x", false),
            ("folder/tasks", true),
            ("flab/tasks", false),
            ("f1ab/tasks", false),
            ("Flab/tasks", false),
            ("local/tasks", false),
            ("tasks", false),
            ("acme/", false),
            ("acme/../x", false),
            ("acme/a/b", false),
        ] {
            assert_eq!(is_added_name(name), is_one, "{name}");
        }
    }

    #[test]
    fn a_line_is_written_changed_and_removed_and_the_rest_stays() {
        let line = |address: &str, commit: &str, tag: Option<&str>| {
            let origin = Origin::parse(address).unwrap().0;
            AddedLine {
                name: origin.name().unwrap(),
                origin,
                commit: commit.to_owned(),
                tag: tag.map(str::to_owned),
                line: 0,
            }
        };
        let tasks = "https://code.example/acme/tasks";
        let first = write_added(None, &line(tasks, COMMIT, None), false).unwrap();
        assert!(
            first.ends_with(&format!("\n- {tasks} {COMMIT}\n")),
            "{first}"
        );
        let text = format!("# Ours\n{first}  # below\n");
        let notes = line("git@code.example:kim/notes.git", COMMIT, Some("v2"));
        let both = write_added(Some(&text), &notes, false).unwrap();
        let other = COMMIT.replace('4', "5");
        let changed = write_added(Some(&both), &line(tasks, &other, Some("v3")), false).unwrap();
        assert_eq!(changed, both.replacen(COMMIT, &format!("{other} v3"), 1));
        let (lines, problems) = read_added(&changed, Path::new("x"), false);
        assert_eq!(problems, []);
        let names: Vec<_> = lines.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["acme/tasks", "kim/notes"]);
        let left = remove_added(&changed, "acme/tasks", false).unwrap();
        assert!(
            left.starts_with("# Ours\n") && left.contains("kim/notes"),
            "{left}"
        );
        assert!(!left.contains("acme"), "{left}");
        // A list in one line would need more than one line changed.
        let odd = format!("[\"{tasks} {COMMIT}\"]\n");
        assert!(remove_added(&odd, "acme/tasks", false).is_err());
    }

    #[test]
    fn a_line_with_a_mistake_costs_only_itself() {
        let text = format!(
            "- https://code.example/acme/tasks {COMMIT}\n- /srv/tasks {COMMIT}\n\
             - https://code.example/acme/more\n- https://code.example/acme/x {COMMIT} v1 --x\n\
             - {{ a: b }}\n- ext::sh {COMMIT}\n- https://code.example/flab/work {COMMIT}\n\
             - https://code.example/Acme/tasks.git {COMMIT}\n"
        );
        let (lines, problems) = read_added(&text, Path::new("x"), false);
        assert_eq!(lines.len(), 1);
        let numbers: Vec<_> = problems.iter().filter_map(|problem| problem.line).collect();
        assert_eq!(numbers, [2, 3, 4, 5, 6, 7, 8]);
        // Only its own computer knows a folder.
        let hash = "ab".repeat(32);
        let (lines, _) = read_added(
            &format!("- /srv/my tasks/board {hash}\n"),
            Path::new("x"),
            true,
        );
        assert_eq!(
            lines[0].origin,
            Origin::Folder("/srv/my tasks/board".into())
        );
        assert_eq!(lines[0].name, "folder/board");
        for text in ["", "# nothing\n", "\n"] {
            assert_eq!(read_added(text, Path::new("x"), false), (vec![], vec![]));
        }
    }
}
