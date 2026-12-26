//! The search for what shouldn't be in files that somebody gives away. It says which file and line,
//! and what kind of thing is there. **What it found is never in the answer,** and the values that it
//! is told about are only compared in memory. It can't find everything. See
//! `docs/decisions/0072-what-an-extension-is-made-of.md#sharing`.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::Path;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD_NO_PAD;
use flab_factory::{hidden_in_line, secret_in_line};
use serde::Serialize;

use crate::Result;
use crate::error::at;

/// What is said wherever the places are shown.
pub const NOT_ALL: &str = "Flab's search can't find everything: it knows some forms of tokens and \
                           your own values, and nothing that is encoded, in a picture or worded in \
                           another way. Read the files yourself.";

/// A shorter value is in too many places by chance.
const SHORTEST: usize = 6;
/// A shorter token is only looked for as every value is.
const SHORTEST_TOKEN: usize = 8;
/// Of one file. A longer one is said, and not searched.
const LARGEST: u64 = 2_000_000;
const MOST_IN_FILE: usize = 20;
const MOST_PLACES: usize = 500;
const MOST_FILES: usize = 2_000;

/// Words that a setting often has, and that say nothing about anyone.
const COMMON: &[&str] = &[
    "action",
    "active",
    "always",
    "assigned",
    "author",
    "backend",
    "branch",
    "client",
    "closed",
    "config",
    "database",
    "default",
    "deploy",
    "develop",
    "development",
    "disabled",
    "enabled",
    "example",
    "forgejo",
    "frontend",
    "github",
    "gitlab",
    "history",
    "internal",
    "localhost",
    "master",
    "medium",
    "merged",
    "monitoring",
    "number",
    "origin",
    "private",
    "production",
    "project",
    "projects",
    "public",
    "python",
    "release",
    "review",
    "runner",
    "search",
    "server",
    "service",
    "source",
    "staging",
    "status",
    "system",
    "target",
    "testing",
    "ticket",
    "tickets",
    "update",
    "weekly",
    "workspace",
];
/// Hosts that everybody uses.
const PUBLIC_HOSTS: &[&str] = &[
    "api.github.com",
    "github.com",
    "gitlab.com",
    "codeberg.org",
    "bitbucket.org",
    "localhost",
    "127.0.0.1",
];
/// What examples call a person in a path.
const NOBODY: &[&str] = &[
    "you", "user", "username", "me", "name", "someone", "somebody", "runner", "alice", "bob",
    "robin", "kim",
];
/// Names of files that are usually private, and their ends.
const PRIVATE_NAMES: &[&str] = &[
    "credentials",
    "credentials.json",
    "id_rsa",
    "id_ecdsa",
    "id_ed25519",
    "kubeconfig",
    "secrets.json",
    "secrets.yaml",
    "secrets.yml",
    "token",
];
const PRIVATE_ENDS: &[&str] = &[
    ".env",
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".keystore",
    ".kdbx",
    ".token",
    ".sqlite",
    ".db",
    ".log",
];

/// One place that a person has to look at.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Place {
    pub file: String,
    /// Counted from 1. Nothing if it is about the whole file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// What kind of thing is there, never the thing.
    pub why: &'static str,
    /// The parts of the line to hide until the person asks, from and to, counted in characters.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<(usize, usize)>,
}

/// One place in a file, before it has the name of the file.
type Found = (Option<usize>, &'static str, Vec<(usize, usize)>);

/// What Flab knows about this person, to look for. It is never written anywhere.
#[derive(Default)]
pub struct Known {
    /// In small letters, with what each is.
    values: BTreeMap<String, &'static str>,
    /// Each way that a token can be written, without what [`is_between`].
    tokens: BTreeMap<String, &'static str>,
}

impl std::fmt::Debug for Known {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.values.len() + self.tokens.len();
        write!(formatter, "Known({count} values)")
    }
}

impl Known {
    /// A value to look for, and what to say where it is. A short one or a common word is left.
    pub fn value(&mut self, value: &str, why: &'static str) {
        let value = value.trim().to_lowercase();
        if value.chars().count() >= SHORTEST && !COMMON.contains(&value.as_str()) {
            self.values.entry(value).or_insert(why);
        }
    }

    /// A token, which is also found over several lines, behind other letters and in base64.
    pub fn token(&mut self, token: &str, why: &'static str) {
        let token = token.trim();
        let plain = |text: &str| text.replace(is_between, "");
        if plain(token).len() < SHORTEST_TOKEN {
            return self.value(token, why);
        }
        self.tokens.insert(plain(token), why);
        // Where it begins in three bytes changes all letters of base64. Those that also depend on
        // what is around it are left out.
        for before in 0..3 {
            let bytes = [&vec![0; before], token.as_bytes()].concat();
            let written = BASE64_STANDARD_NO_PAD.encode(&bytes);
            let whole = &written[(before * 4).div_ceil(3)..bytes.len() * 4 / 3];
            self.tokens.insert(plain(whole), why);
            let for_addresses = whole.replace('+', "-").replace('/', "_");
            self.tokens.insert(plain(&for_addresses), why);
        }
    }

    /// The host of an address, if it isn't one that everybody uses.
    pub fn host_of(&mut self, address: &str, why: &'static str) {
        let Some((_, rest)) = address.split_once("://") else {
            return;
        };
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let host = host.split(':').next().unwrap_or_default();
        let host = host.to_lowercase();
        let is_public = PUBLIC_HOSTS.contains(&host.as_str())
            || host.split('.').any(|label| label == "example");
        if !is_public {
            self.value(&host, why);
        }
    }
}

/// Searches the files in a folder, also hidden ones. Links aren't followed, and `.git` and
/// `node_modules` aren't looked into.
pub fn search(folder: &Path, known: &Known) -> Result<Vec<Place>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![String::new()];
    while let Some(inside) = folders.pop() {
        let path = folder.join(&inside);
        for entry in fs::read_dir(&path).map_err(at(&path))? {
            let entry = entry.map_err(at(&path))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = entry.file_type().map_err(at(&entry.path()))?;
            let shown = match inside.as_str() {
                "" => name.clone(),
                inside => format!("{inside}/{name}"),
            };
            if kind.is_dir() && name != ".git" && name != "node_modules" {
                folders.push(shown);
            } else if kind.is_file() && files.len() < MOST_FILES {
                let file = File::open(entry.path()).map_err(at(&entry.path()))?;
                let mut bytes = Vec::new();
                let read = file.take(LARGEST + 1).read_to_end(&mut bytes);
                read.map_err(at(&entry.path()))?;
                files.insert(shown, bytes);
            }
        }
    }
    Ok(search_files(&files, known))
}

/// Searches files by their paths. The places are in the order of the files and lines.
pub fn search_files(files: &BTreeMap<String, Vec<u8>>, known: &Known) -> Vec<Place> {
    let mut places = Vec::new();
    for (path, bytes) in files {
        let mut found = in_file(path, bytes, known);
        if found.len() > MOST_IN_FILE {
            found.truncate(MOST_IN_FILE);
            found.push((None, "has more such places than are listed", Vec::new()));
        }
        places.extend(found.into_iter().map(|(line, why, hide)| Place {
            file: path.clone(),
            line,
            why,
            hide,
        }));
    }
    if places.len() > MOST_PLACES {
        places.truncate(MOST_PLACES);
        places.push(Place {
            file: String::new(),
            line: None,
            why: "There are more places than are listed. Share less at once",
            hide: Vec::new(),
        });
    }
    places
}

fn in_file(path: &str, bytes: &[u8], known: &Known) -> Vec<Found> {
    let mut found = Vec::new();
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    if PRIVATE_NAMES.contains(&name.as_str())
        || PRIVATE_ENDS.iter().any(|end| name.ends_with(end))
        || name.starts_with(".env.")
        || [".netrc", ".npmrc"].contains(&name.as_str())
    {
        found.push((
            None,
            "has the name of a file that is usually private",
            Vec::new(),
        ));
    }
    if let Some((why, _)) = in_text(&path.to_lowercase(), known).into_iter().next() {
        found.push((None, why, Vec::new()));
    }
    if bytes.len() as u64 > LARGEST {
        found.push((
            None,
            "is too big to search, so look at it yourself",
            Vec::new(),
        ));
        return found;
    }
    let (text, readable) = text_of(bytes);
    if !readable {
        found.push((
            None,
            "isn't text that Flab can read, such as a picture, so look at it yourself",
            Vec::new(),
        ));
    }
    let mut tokens = tokens_in(&text, known);
    for (number, line) in text.lines().enumerate() {
        let line_number = readable.then_some(number + 1);
        let lower = line.to_lowercase();
        let chars = |text: &str, (from, to): (usize, usize)| {
            let from_char = text[..from].chars().count();
            (from_char, from_char + text[from..to].chars().count())
        };
        // Where small letters aren't one for one, the whole line is hidden.
        let same = lower.chars().count() == line.chars().count();
        let mut whys: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
        for (why, spans) in tokens.remove(&number).unwrap_or_default() {
            whys.entry(why).or_default().extend(spans);
        }
        for (why, spans) in in_text(&lower, known) {
            let spans = spans.into_iter().map(|span| match same {
                true => chars(&lower, span),
                false => (0, line.chars().count()),
            });
            whys.entry(why).or_default().extend(spans);
        }
        if let Some(why) = secret_in_line(line) {
            let spans = hidden_in_line(line)
                .into_iter()
                .map(|span| chars(line, span));
            whys.entry(why).or_default().extend(spans);
        }
        let homes = homes(line);
        if !homes.is_empty() {
            let spans = homes.into_iter().map(|span| chars(line, span));
            let why = "has the path of somebody's home folder";
            whys.entry(why).or_default().extend(spans);
        }
        found.extend(
            whys.into_iter()
                .map(|(why, spans)| (line_number, why, spans)),
        );
    }
    found.dedup();
    found
}

/// The text, and whether it is all there is in the bytes. What isn't is still searched as far as it
/// can be read.
fn text_of(bytes: &[u8]) -> (String, bool) {
    let wide = match bytes {
        [0xff, 0xfe, rest @ ..] => Some((rest, u16::from_le_bytes as fn([u8; 2]) -> u16)),
        [0xfe, 0xff, rest @ ..] => Some((rest, u16::from_be_bytes as fn([u8; 2]) -> u16)),
        _ => None,
    };
    if let Some((rest, read)) = wide {
        let units: Vec<_> = rest.as_chunks().0.iter().map(|two| read(*two)).collect();
        return (String::from_utf16_lossy(&units), true);
    }
    let text = String::from_utf8_lossy(bytes);
    let readable = !bytes.contains(&0) && matches!(text, std::borrow::Cow::Borrowed(_));
    (text.into_owned(), readable)
}

/// What can be between two parts of a token: the end of a line, and what joins texts in code.
fn is_between(c: char) -> bool {
    !c.is_ascii_graphic() || "\"'`\\,;+".contains(c)
}

type Spans = Vec<(&'static str, Vec<(usize, usize)>)>;

/// The known tokens, by the lines that have a part of one, with where that is.
fn tokens_in(text: &str, known: &Known) -> BTreeMap<usize, Spans> {
    let mut found: BTreeMap<usize, Spans> = BTreeMap::new();
    if known.tokens.is_empty() {
        return found;
    }
    let plain = text.replace(is_between, "");
    let tokens = known.tokens.iter();
    let mut parts: Vec<_> = tokens
        .flat_map(|(token, why)| {
            let all = plain.match_indices(token.as_str());
            all.map(|(at, _)| (at, at + token.len(), *why))
        })
        .collect();
    parts.sort_unstable();
    // Far more than are listed.
    parts.truncate(MOST_IN_FILE * 10);
    for (from, to, why) in parts {
        let mut count = 0;
        for (number, line) in text.lines().enumerate() {
            let mut span: Option<(usize, usize)> = None;
            for (at, _) in line.chars().enumerate().filter(|(_, c)| !is_between(*c)) {
                if (from..to).contains(&count) {
                    span = Some((span.map_or(at, |(start, _)| start), at + 1));
                }
                count += 1;
            }
            if let Some(span) = span {
                found.entry(number).or_default().push((why, vec![span]));
            }
            if count >= to {
                break;
            }
        }
    }
    found
}

/// The known values in a text in small letters, each as a whole word, with where they are.
fn in_text(text: &str, known: &Known) -> Vec<(&'static str, Vec<(usize, usize)>)> {
    let is_word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let found = known.values.iter().filter_map(|(value, why)| {
        let spans: Vec<_> = text
            .match_indices(value.as_str())
            .filter(|(at, _)| {
                let before = text[..*at].chars().next_back();
                let after = text[at + value.len()..].chars().next();
                !is_word(before) && !is_word(after)
            })
            .map(|(at, _)| (at, at + value.len()))
            .collect();
        (!spans.is_empty()).then_some((*why, spans))
    });
    found.collect()
}

/// The names in paths such as `/home/ada/`, and not what examples write.
fn homes(line: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for start in ["/home/", "/Users/", "\\Users\\"] {
        for (at, _) in line.match_indices(start) {
            let from = at + start.len();
            let rest = &line[from..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || "-_.".contains(*c))
                .collect();
            let ends = rest[name.len()..].starts_with(['/', '\\']);
            if ends && name.len() > 1 && !NOBODY.contains(&name.to_lowercase().as_str()) {
                found.push((from, from + name.len()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
