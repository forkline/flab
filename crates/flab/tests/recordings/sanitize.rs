//! Takes out of what an engine said all that belongs to one run or one computer, and most of what is
//! long and that nobody reads.

use std::collections::HashMap;
use std::path::Path;

use serde_json::{Map, Value};

use crate::lines::{Entry, kind};

/// A time, in the three forms that the engines use.
const ISO: &str = "2026-12-24T10:00:00Z";
const SECONDS: u64 = 1_798_106_400;
const MILLISECONDS: u64 = SECONDS * 1000;
/// Longer texts and lists are cut.
const TEXT: usize = 160;
const LIST: usize = 4;
/// What Flab doesn't read, and what can hold keys.
const LEFT_OUT: [&str; 3] = ["env", "headers", "config"];
/// What begins an id of OpenCode's.
pub const IDS: [&str; 10] = [
    "ses_", "msg_", "prt_", "per_", "que_", "job_", "evt_", "frm_", "cmp_", "sh_",
];

#[derive(Default)]
struct Names {
    ids: HashMap<String, String>,
    root: Vec<String>,
    session: Option<String>,
}

/// The lines of a recording, from what the tape kept of a run in this folder.
pub fn raw(said: &str, root: &Path) -> String {
    let root = root.display().to_string();
    // As Claude Code names the folder of a project.
    let encoded = root.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    let mut names = Names {
        root: vec![root, encoded],
        ..Names::default()
    };
    let lines = said.lines().filter_map(|line| {
        let (side, json) = line.split_at_checked(1)?;
        Some((side, serde_json::from_str::<Value>(json).ok()?))
    });
    let lines: Vec<_> = lines.collect();
    // Claude Code gets it as an argument, and says it in its messages.
    names.session = lines.iter().find_map(|(side, line)| {
        let id = line["session_id"].as_str()?;
        (*side == "<").then(|| id.to_owned())
    });
    let mut all = String::new();
    for (side, mut line) in lines {
        let entry = match side {
            ">" => {
                let is_request = line["method"].is_string() && !line["id"].is_null();
                let flab = names.text(&kind(&line));
                // Changed like the one in the answer, so that the two still fit.
                let id = is_request.then(|| {
                    let mut id = line["id"].clone();
                    names.clean(&mut id);
                    id
                });
                Entry::Flab { flab, id }
            }
            _ => {
                names.clean(&mut line);
                Entry::Engine { engine: line }
            }
        };
        all += &serde_json::to_string(&entry).expect("it is JSON");
        all += "\n";
    }
    all
}

impl Names {
    fn clean(&mut self, value: &mut Value) {
        match value {
            Value::Object(all) => {
                for name in LEFT_OUT {
                    all.shift_remove(name);
                }
                let mut cleaned = Map::new();
                for (name, mut one) in std::mem::take(all) {
                    match one.as_u64() {
                        Some(number) if is_time(&name, number) => {
                            let fixed = match number < MILLISECONDS / 100 {
                                true => SECONDS,
                                false => MILLISECONDS,
                            };
                            one = fixed.into();
                        }
                        Some(_) if name.contains("duration") => one = 0.into(),
                        _ => self.clean(&mut one),
                    }
                    cleaned.insert(self.text(&name), one);
                }
                *all = cleaned;
            }
            Value::Array(all) => {
                shorten(all);
                all.iter_mut().for_each(|one| self.clean(one));
            }
            Value::String(text) => *text = cut(&self.text(text)),
            _ => {}
        }
    }

    /// Replaces the folder, the session and every id, wherever in a text they are.
    fn text(&mut self, text: &str) -> String {
        let mut text = text.to_owned();
        for root in &self.root {
            text = text.replace(root.as_str(), "{dir}");
        }
        if let Some(session) = &self.session {
            text = text.replace(session.as_str(), "{session}");
            // The adapter names Flab's server with its beginning.
            text = text.replace(&format!("flab_{}", &session[..8]), "flab_{short}");
        }
        let out = words(&text, |word| self.word(word));
        match out.parse::<jiff::Timestamp>() {
            Ok(_) => ISO.to_owned(),
            Err(_) => dates(&out),
        }
    }

    fn word(&mut self, word: &str) -> String {
        if is_hash(word) {
            return "0".repeat(word.len());
        }
        let next = self.ids.len() + 1;
        if let Some(at) = uuid_in(word) {
            let (before, rest) = word.split_at(at);
            let (uuid, after) = rest.split_at(36);
            let known = self.ids.entry(uuid.to_owned());
            let known = known.or_insert_with(|| format!("00000000-0000-4000-8000-{next:012}"));
            return format!("{before}{known}{after}");
        }
        let prefix = IDS.iter().find(|prefix| {
            let rest = word.strip_prefix(**prefix);
            rest.is_some_and(|rest| rest.len() >= 12)
        });
        match prefix {
            Some(prefix) => {
                let known = self.ids.entry(word.to_owned());
                known.or_insert_with(|| format!("{prefix}{next}")).clone()
            }
            None => word.to_owned(),
        }
    }
}

/// Each word of letters, digits, `_` and `-`, as `change` has it.
fn words(text: &str, mut change: impl FnMut(&str) -> String) -> String {
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
        if end == 0 {
            let next = rest.chars().next().map_or(1, char::len_utf8);
            out += &rest[..next];
            rest = &rest[next..];
            continue;
        }
        out += &change(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

/// A long number in hexadecimal, such as the name of a folder that an engine makes.
fn is_hash(word: &str) -> bool {
    word.len() >= 32 && word.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// What a person sees of a text, without what is another one in a recording than in the run that it
/// is of: ids, hashes, and what is cut.
pub fn as_kept(text: &str) -> String {
    let text = words(text, |word| {
        if is_hash(word) {
            return "hash".to_owned();
        }
        let prefix = IDS.iter().find(|prefix| word.starts_with(**prefix));
        match prefix {
            Some(prefix) => format!("{prefix}x"),
            None => word.to_owned(),
        }
    });
    cut(&text)
}

/// Where a UUID begins in this word.
pub fn uuid_in(word: &str) -> Option<usize> {
    let is_uuid = |part: &[u8]| {
        part.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
    };
    word.as_bytes().windows(36).position(is_uuid)
}

/// Replaces each time such as `2027-01-02T10:11:12.5Z`, and the date alone.
fn dates(text: &str) -> String {
    let mut out = text.to_owned();
    let mut from = 0;
    while let Some(at) = date_in(&out[from..]).map(|at| at + from) {
        let end = out[at + 10..]
            .find(|c: char| !(c.is_ascii_digit() || "T:.+Z".contains(c)))
            .map_or(out.len(), |end| at + 10 + end);
        let fixed = if end > at + 10 { ISO } else { &ISO[..10] };
        out.replace_range(at..end, fixed);
        from = at + fixed.len();
    }
    out
}

/// Where a date of this century begins.
pub fn date_in(text: &str) -> Option<usize> {
    let is_date = |part: &[u8]| {
        part.starts_with(b"20")
            && part.iter().enumerate().all(|(at, byte)| match at {
                4 | 7 => *byte == b'-',
                _ => byte.is_ascii_digit(),
            })
    };
    text.as_bytes().windows(10).position(is_date)
}

fn is_time(name: &str, number: u64) -> bool {
    let named = ["time", "Time", "At", "_at", "created", "updated", "reset"];
    number > 1_000_000_000 && named.iter().any(|one| name.contains(one)) || name == "start"
}

/// A list of all that an engine knows says nothing more than a few of it. The scripted model's are
/// kept.
fn shorten(all: &mut Vec<Value>) {
    if all.len() <= LIST {
        return;
    }
    let ours = |one: &Value| {
        let text = one.to_string();
        ["mock/", "haiku", "compact", "\"free\""]
            .iter()
            .any(|word| text.contains(word))
    };
    let mut kept = 0;
    all.retain(|one| {
        kept += 1;
        kept <= LIST || ours(one)
    });
}

fn cut(text: &str) -> String {
    if text.chars().count() <= TEXT {
        return text.to_owned();
    }
    let beginning: String = text.chars().take(TEXT).collect();
    format!("{beginning}…")
}
