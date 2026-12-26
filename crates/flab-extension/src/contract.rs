//! The lines that Flab and an extension write to each other. See
//! `docs/decisions/0072-what-an-extension-is-made-of.md#the-contract`.
//!
//! What an extension writes comes from a stranger. Nothing here trusts it.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::marker::PhantomData;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeOwned, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

/// The version of the contract that Flab speaks.
pub const VERSION: u64 = 1;
/// What the lines of the contract are called. No kind of thing can have one of these names.
pub const RESERVED: [&str; 5] = ["count", "note", "problem", "todo", "ask"];

/// The longest line that an extension can write, in bytes and without its end. It can become more one
/// day, and never less.
pub const LONGEST_LINE: usize = 1_000_000;
/// The longest line that an extension has to be able to read. It never becomes more.
pub const LONGEST_FROM_FLAB: usize = 32_000_000;

/// The names of the lines between Flab and its own process, which aren't part of the contract. A
/// thing of a kind can't be called like this, because of the slash.
pub const CODE: &str = "flab/code";
/// The first line of Flab's own process, before it gets anything. Until then nothing of a stranger is
/// in it, so nobody else can have said it.
pub const LOCKED: &str = "flab/locked";
pub const ENDED: &str = "flab/ended";

/// The first line, which says what is wanted.
#[derive(Serialize)]
pub struct First<'a> {
    pub flab: u64,
    /// The kind of thing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub give: Option<&'a str>,
    /// Instead of `give`: what a person changes with this run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<&'a serde_json::Value>,
    /// With `give`: only what is known about the one thing with this id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<&'a str>,
    /// With `give`: ids that something of this kind names and that Flab didn't get, to be read one
    /// by one.
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    pub find: &'a [String],
    pub settings: std::collections::BTreeMap<&'a str, &'a str>,
    /// Only the names.
    pub secrets: Vec<&'a str>,
    /// What it asked Flab to hold for it the last time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept: Option<&'a str>,
    pub limits: Told,
}

/// The limits, as far as an extension can plan with them.
#[derive(Serialize)]
pub struct Told {
    pub seconds: u64,
    pub megabytes: usize,
    pub lines: usize,
    /// In bytes, for each line.
    pub line: usize,
    pub at_once: usize,
}

/// What a line of an extension means for Flab.
#[derive(Debug, PartialEq)]
pub enum Said {
    Ask {
        id: u64,
        question: Result<Question, Failed>,
    },
    Problem {
        problem: String,
        todo: String,
    },
    /// Not a question that Flab could answer, with the reason.
    Broken(String),
    /// Only from Flab's own process.
    Locked,
    /// Only from Flab's own process: why the code ended before its time.
    Ended(Ended),
    /// Not a question, and it has a name twice. Two readers could understand it differently.
    Unclear,
    /// Something of the kind that was asked for, or nothing that Flab knows.
    Other,
}

/// What an extension asks Flab for.
#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    Fetch(Fetch),
    Run(Run),
    Keep(Keep),
    Send(Send),
}

/// To send the one request that a person asked for. Flab knows all of it, so there is nothing to say.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Send {}

/// The longest text that Flab holds for an extension until it asks it again, in bytes.
pub const LONGEST_KEPT: usize = 512_000;

/// To hand this back the next time.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Keep {
    pub text: String,
}

/// To start a program that the extension names. Its arguments are a list, so nothing in them is
/// ever read by a shell.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// How a program ended, and what it wrote.
#[derive(Debug)]
pub struct Ran {
    /// Nothing if it was ended by a signal.
    pub code: Option<i32>,
    pub output: Vec<u8>,
    pub errors: Vec<u8>,
}

/// A request to a server.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fetch {
    pub url: String,
    #[serde(default = "get")]
    pub method: String,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    pub text: Option<String>,
    pub base64: Option<String>,
    #[serde(default)]
    pub redirect: Redirect,
}

fn get() -> String {
    "GET".to_owned()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Redirect {
    #[default]
    Follow,
    /// The answer that sends on is the answer.
    Manual,
}

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Failed {
    pub why: Reason,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Reason {
    Unknown,
    Refused,
    Late,
    Large,
    Network,
}

impl Failed {
    pub fn new(why: Reason, message: impl Into<String>) -> Self {
        Self {
            why,
            message: message.into(),
        }
    }
}

/// What a server said.
#[derive(Debug)]
pub struct Got {
    pub status: u16,
    /// Where it came from, after all redirects.
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Why the code in Flab's own process ended before its time. It isn't a part of the contract, because
/// both sides are the same program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ended {
    pub why: Cause,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub stack: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cause {
    /// The process couldn't be locked, so nothing ran.
    Unlocked,
    /// It calculated for too long without a pause.
    Busy,
    Memory,
    /// All of the process was needed, which happens when a component is compiled.
    Process,
    /// It waits for something that never comes.
    Stuck,
    /// A mistake that nobody caught.
    #[default]
    Threw,
}

/// What Flab's own process gets before the first line.
#[derive(Debug, Serialize, Deserialize)]
pub struct Load {
    /// One module, in JavaScript.
    pub code: String,
    /// How long it may calculate without a pause.
    pub busy_ms: u64,
    /// For the code and its data, in bytes.
    pub memory: usize,
    /// A component is only compiled, and nothing of it runs.
    #[serde(default)]
    pub only_compile: bool,
}

/// What a thing of a kind is called in its line: `ticket` for `flab/ticket`.
pub fn name_of(kind: &str) -> &str {
    kind.rsplit('/').next().unwrap_or(kind)
}

/// Reads a line of an extension. `is_flab` says that it's from Flab's own process, and `only_prints` that
/// it isn't from one that speaks the contract.
///
/// Only the names on top are read at first, and nothing is built of a line that nobody understands:
/// a small list of lists would become many times its size.
pub fn read(line: &[u8], is_flab: bool, only_prints: bool) -> Said {
    let Ok(top) = serde_json::from_slice::<Top>(line) else {
        return Said::Other;
    };
    if top.asks_twice {
        return Said::Broken("`ask` is there twice.".to_owned());
    }
    if let Some(id) = top.ask {
        let Simple::Number(id) = id else {
            return Said::Broken("The number of the question isn’t a whole number.".to_owned());
        };
        let mut names: Vec<_> = top.others.iter().map(String::as_str).collect();
        // Known in other lines, and not in a question.
        names.extend(top.problem.is_some().then_some("problem"));
        names.extend(top.todo.is_some().then_some("todo"));
        let question = match names[..] {
            _ if top.twice.is_some() => {
                let name = top.twice.unwrap_or_default();
                let message =
                    format!("This Flab can’t read the question: `{name}` is there twice.");
                Err(Failed::new(Reason::Unknown, message))
            }
            ["fetch"] => asked("fetch", line).map(Question::Fetch),
            ["run"] => asked("run", line).map(Question::Run),
            ["keep"] => asked("keep", line).map(Question::Keep),
            ["send"] => asked("send", line).map(Question::Send),
            [] => Err(Failed::new(Reason::Unknown, "Nothing is asked.")),
            _ => {
                let names = names.join("`, `");
                let message = format!(
                    "This Flab doesn’t know the question `{}`.",
                    cut(&names, 100)
                );
                Err(Failed::new(Reason::Unknown, message))
            }
        };
        return Said::Ask { id, question };
    }
    if top.twice.is_some() && !only_prints {
        return Said::Unclear;
    }
    if is_flab && top.others.iter().any(|name| name == LOCKED) {
        return Said::Locked;
    }
    if is_flab && top.others.iter().any(|name| name == ENDED) {
        return field(ENDED, line).map_or(Said::Other, Said::Ended);
    }
    if let Some(Simple::Text(problem)) = top.problem {
        let todo = match top.todo {
            Some(Simple::Text(todo)) => todo,
            _ => String::new(),
        };
        return Said::Problem { problem, todo };
    }
    Said::Other
}

fn asked<T: DeserializeOwned>(name: &'static str, line: &[u8]) -> Result<T, Failed> {
    field(name, line).map_err(|error| {
        let message = format!("This Flab can’t read the question `{name}`: {error}.");
        Failed::new(Reason::Unknown, message)
    })
}

/// The line with the answer to `keep`.
pub fn answer_keep(id: u64) -> Vec<u8> {
    #[derive(Serialize)]
    struct Line {
        answer: u64,
        keep: BTreeMap<(), ()>,
    }
    line_of(&Line {
        answer: id,
        keep: BTreeMap::new(),
    })
}

/// The line with the answer to `run`.
pub fn answer_run(id: u64, answer: &Result<Ran, Failed>) -> Vec<u8> {
    #[derive(Serialize)]
    struct Line<'a> {
        answer: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        run: Option<Ended<'a>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        failed: Option<&'a Failed>,
    }
    #[derive(Serialize)]
    struct Ended<'a> {
        code: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        base64: Option<String>,
        /// What it wrote for a person, as far as it is text.
        errors: std::borrow::Cow<'a, str>,
    }
    let run = answer.as_ref().ok().map(|ran| {
        let (text, base64) = packed(&ran.output);
        Ended {
            code: ran.code,
            text,
            base64,
            errors: String::from_utf8_lossy(&ran.errors),
        }
    });
    line_of(&Line {
        answer: id,
        run,
        failed: answer.as_ref().err(),
    })
}

/// As a text, or in base 64 where that is shorter or it isn't UTF-8.
fn packed(bytes: &[u8]) -> (Option<&str>, Option<String>) {
    let text = std::str::from_utf8(bytes)
        .ok()
        .filter(|text| is_short(text));
    (text, text.is_none().then(|| BASE64.encode(bytes)))
}

/// The object with this name in the object of a line.
fn field<T: DeserializeOwned>(name: &'static str, line: &[u8]) -> serde_json::Result<T> {
    struct Field<T>(&'static str, PhantomData<T>);
    impl<'de, T: DeserializeOwned> Visitor<'de> for Field<T> {
        type Value = T;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<T, A::Error> {
            let mut found = None;
            while let Some(name) = map.next_key::<String>()? {
                if name == self.0 {
                    found = Some(map.next_value::<Object<T>>()?.0);
                } else {
                    map.next_value::<IgnoredAny>()?;
                }
            }
            found.ok_or_else(|| A::Error::missing_field(self.0))
        }
    }
    serde_json::Deserializer::from_slice(line).deserialize_map(Field(name, PhantomData))
}

/// Only an object. Of a list, its parts would be taken by their order.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct It<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for It<T> {
            type Value = T;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map))
            }
        }
        deserializer.deserialize_any(It(PhantomData)).map(Self)
    }
}

/// The names on top of a line.
#[derive(Default)]
struct Top {
    ask: Option<Simple>,
    problem: Option<Simple>,
    todo: Option<Simple>,
    /// Only the first ones.
    others: Vec<String>,
    asks_twice: bool,
    /// The first name that is there again.
    twice: Option<String>,
}

impl<'de> Deserialize<'de> for Top {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct It;
        impl<'de> Visitor<'de> for It {
            type Value = Top;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Top, A::Error> {
                let mut top = Top::default();
                let mut names = HashSet::new();
                while let Some(name) = map.next_key::<String>()? {
                    if !names.insert(name.clone()) {
                        top.asks_twice |= name == "ask";
                        top.twice.get_or_insert_with(|| cut(&name, 100));
                    }
                    let into = match name.as_str() {
                        "ask" => &mut top.ask,
                        "problem" => &mut top.problem,
                        "todo" => &mut top.todo,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                            if top.others.len() < 5 {
                                top.others.push(cut(&name, 100));
                            }
                            continue;
                        }
                    };
                    *into = Some(map.next_value()?);
                }
                Ok(top)
            }
        }
        deserializer.deserialize_any(It)
    }
}

/// Something without parts.
enum Simple {
    Number(u64),
    Text(String),
    Other,
}

impl<'de> Deserialize<'de> for Simple {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct It;
        impl<'de> Visitor<'de> for It {
            type Value = Simple;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("anything")
            }

            fn visit_u64<E>(self, number: u64) -> Result<Simple, E> {
                Ok(Simple::Number(number))
            }

            fn visit_str<E>(self, text: &str) -> Result<Simple, E> {
                Ok(Simple::Text(text.to_owned()))
            }

            fn visit_i64<E>(self, _: i64) -> Result<Simple, E> {
                Ok(Simple::Other)
            }

            fn visit_f64<E>(self, _: f64) -> Result<Simple, E> {
                Ok(Simple::Other)
            }

            fn visit_bool<E>(self, _: bool) -> Result<Simple, E> {
                Ok(Simple::Other)
            }

            fn visit_unit<E>(self) -> Result<Simple, E> {
                Ok(Simple::Other)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Simple, A::Error> {
                while list.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Simple::Other)
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Simple, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Simple::Other)
            }
        }
        deserializer.deserialize_any(It)
    }
}

/// The line with the answer to `fetch`.
pub fn answer(id: u64, got: &Result<Got, Failed>) -> Vec<u8> {
    answer_of("fetch", id, got)
}

/// The line with the answer to `send`.
pub fn answer_send(id: u64, got: &Result<Got, Failed>) -> Vec<u8> {
    answer_of("send", id, got)
}

fn answer_of(name: &str, id: u64, answer: &Result<Got, Failed>) -> Vec<u8> {
    #[derive(Serialize)]
    struct Line<'a> {
        answer: u64,
        #[serde(flatten)]
        got: BTreeMap<&'a str, Fetched<'a>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        failed: Option<&'a Failed>,
    }
    #[derive(Serialize)]
    struct Fetched<'a> {
        status: u16,
        url: &'a str,
        headers: &'a [(String, String)],
        #[serde(skip_serializing_if = "Option::is_none")]
        text: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        base64: Option<String>,
    }
    let got = answer.as_ref().ok().map(|got| {
        let (text, base64) = packed(&got.body);
        let fetched = Fetched {
            status: got.status,
            url: &got.url,
            headers: &got.headers,
            text,
            base64,
        };
        (name, fetched)
    });
    let line = Line {
        answer: id,
        got: got.into_iter().collect(),
        failed: answer.as_ref().err(),
    };
    line_of(&line)
}

/// One line, with its end.
pub fn line_of(it: &impl Serialize) -> Vec<u8> {
    // Only maps with keys that aren't texts could fail, and there are none.
    let mut line = serde_json::to_vec(it).unwrap_or_default();
    line.push(b'\n');
    line
}

/// What a question sends.
pub fn body(fetch: &Fetch) -> Result<Vec<u8>, Failed> {
    match (&fetch.text, &fetch.base64) {
        (Some(_), Some(_)) => Err(Failed::new(
            Reason::Unknown,
            "A request has `text` or `base64`, and not both.",
        )),
        (Some(text), None) => Ok(text.clone().into_bytes()),
        (None, Some(packed)) => BASE64
            .decode(packed)
            .map_err(|error| Failed::new(Reason::Unknown, format!("`base64` is wrong: {error}."))),
        (None, None) => Ok(Vec::new()),
    }
}

/// Whether it isn't longer as a text in JSON than in base 64. A character that a line can't have
/// takes six there, so an answer full of them would be a line of six times its size.
fn is_short(text: &str) -> bool {
    let control = text.bytes().filter(|byte| *byte < 0x20).count();
    let quoted = text
        .bytes()
        .filter(|byte| matches!(byte, b'"' | b'\\'))
        .count();
    // Line breaks and tabs take two, but that is rarely enough to matter.
    let breaks = text
        .bytes()
        .filter(|byte| matches!(byte, b'\n' | b'\r' | b'\t'))
        .count();
    let longer = (control - breaks) * 5 + breaks + quoted;
    longer <= text.len() / 3 + 1_000
}

/// At most so many characters.
pub fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn said(line: &str) -> Said {
        read(line.as_bytes(), false, false)
    }

    #[test]
    fn a_question() {
        let Said::Ask {
            id: 3,
            question: Ok(Question::Fetch(fetch)),
        } = said(r#"{"ask": 3, "fetch": {"url": "https://a.example"}}"#)
        else {
            panic!("it is a question");
        };
        assert_eq!(fetch.method, "GET");
        assert_eq!(fetch.redirect, Redirect::Follow);
        assert_eq!(body(&fetch), Ok(Vec::new()));
    }

    #[test]
    fn questions_that_this_flab_does_not_know() {
        for (line, message) in [
            (r#"{"ask": 1}"#, "Nothing is asked."),
            (
                r#"{"ask": 1, "read": "notes.txt"}"#,
                "This Flab doesn’t know the question `read`.",
            ),
            (
                r#"{"ask": 1, "fetch": {"url": "https://a.example", "wait": 5}}"#,
                "This Flab can’t read the question `fetch`: unknown field `wait`",
            ),
            // These two have a meaning in other lines, and none in a question.
            (
                r#"{"ask": 1, "fetch": {"url": "x"}, "todo": "y"}"#,
                "the question `fetch`, `todo`",
            ),
            (
                r#"{"problem": null, "ask": 1, "fetch": {"url": "x"}}"#,
                "the question `fetch`, `problem`",
            ),
            (r#"{"ask": 1, "problem": "x"}"#, "the question `problem`"),
            // Nobody but Flab says what is sent.
            (
                r#"{"ask": 1, "send": {"url": "https://a.example"}}"#,
                "This Flab can’t read the question `send`: unknown field `url`",
            ),
            (r#"{"ask": 1, "send": true}"#, "expected an object"),
            (r#"{"ask": 1, "fetch": {}}"#, "missing field `url`"),
            (
                r#"{"ask": 1, "fetch": ["https://a.example"]}"#,
                "expected an object",
            ),
            (
                r#"{"ask": 1, "fetch": {"url": "x"}, "fetch": {"url": "y"}}"#,
                "`fetch` is there twice",
            ),
            (
                r#"{"todo": 1, "ask": 1, "fetch": {"url": "x"}, "t\u006fdo": 2}"#,
                "`todo` is there twice",
            ),
            (
                r#"{"ask": 1, "fetch": {"url": "x", "url": "y"}}"#,
                "duplicate field `url`",
            ),
            (
                r#"{"ask": 1, "fetch": {"url": "x", "text": "", "text": null}}"#,
                "duplicate field `text`",
            ),
            (r#"{"ask": 1, "fetch": {"url": 7}}"#, "invalid type"),
            (
                r#"{"ask": 1, "fetch": {"url": "x"}, "more": 1}"#,
                "This Flab doesn’t know the question `fetch`, `more`.",
            ),
        ] {
            let Said::Ask {
                id: 1,
                question: Err(failed),
            } = said(line)
            else {
                panic!("{line} is a question");
            };
            assert_eq!(failed.why, Reason::Unknown);
            assert!(failed.message.contains(message), "{}", failed.message);
        }
    }

    #[test]
    fn a_question_to_start_a_program() {
        let Said::Ask {
            id: 1,
            question: Ok(Question::Run(run)),
        } = said(r#"{"ask": 1, "run": {"program": "gh", "args": ["a b", "$(x)"]}}"#)
        else {
            panic!("it is a question");
        };
        assert_eq!((run.program.as_str(), run.args.len()), ("gh", 2));
        for line in [
            r#"{"ask": 1, "run": "gh api"}"#,
            r#"{"ask": 1, "run": ["id"]}"#,
            r#"{"ask": 1, "run": {"program": "gh", "args": "a"}}"#,
            r#"{"ask": 1, "run": {"program": "gh", "shell": true}}"#,
        ] {
            assert!(
                matches!(
                    said(line),
                    Said::Ask {
                        id: 1,
                        question: Err(_)
                    }
                ),
                "{line}"
            );
        }
        let ran = Ran {
            code: Some(1),
            output: b"\xff".to_vec(),
            errors: b"no".to_vec(),
        };
        let line: Value = serde_json::from_slice(&answer_run(1, &Ok(ran))).unwrap();
        let expected = json!({"answer": 1, "run": {"code": 1, "base64": "/w==", "errors": "no"}});
        assert_eq!(line, expected);
    }

    #[test]
    fn a_question_without_a_number_can_not_be_answered() {
        for line in [
            r#"{"ask": "1", "fetch": {"url": "x"}}"#,
            r#"{"ask": null}"#,
            r#"{"ask": -1}"#,
            r#"{"ask": 1.5}"#,
            r#"{"ask": [1]}"#,
            r#"{"ask": {"a": [1]}}"#,
            r#"{"ask": true}"#,
            r#"{"ask": 1, "ask": 2, "fetch": {"url": "x"}}"#,
            r#"{"ask": 1, "fetch": {"url": "x"}, "fetch": {"url": "x"}, "\u0061sk": 1}"#,
            r#"{"ask": "1", "ask": 1}"#,
        ] {
            assert!(matches!(said(line), Said::Broken(_)), "{line}");
        }
    }

    #[test]
    fn other_lines_are_handed_on() {
        let deep = "[".repeat(100_000);
        for line in ["", "hello", "[1]", "7", "{", r#"{"ticket": {}}"#, &deep] {
            assert_eq!(said(line), Said::Other, "{line:.20}");
        }
        assert_eq!(read(b"\xff\xfe", false, false), Said::Other);
        let problem = said(r#"{"problem": "No.", "todo": "Wait."}"#);
        let expected = Said::Problem {
            problem: "No.".to_owned(),
            todo: "Wait.".to_owned(),
        };
        assert_eq!(problem, expected);
    }

    #[test]
    fn only_flabs_own_process_says_why_code_ended() {
        let line = br#"{"flab/ended": {"why": "busy"}}"#;
        assert_eq!(read(line, false, false), Said::Other);
        let Said::Ended(ended) = read(line, true, false) else {
            panic!("it says so");
        };
        assert_eq!(ended.why, Cause::Busy);
    }

    #[test]
    fn an_answer_is_text_if_that_is_shorter() {
        let got = |body: &[u8]| {
            let got = Got {
                status: 200,
                url: "https://a.example/".to_owned(),
                headers: Vec::new(),
                body: body.to_owned(),
            };
            let line = answer(7, &Ok(got));
            assert_eq!(line.iter().filter(|byte| **byte == b'\n').count(), 1);
            serde_json::from_slice::<Value>(&line).unwrap()
        };
        assert_eq!(got(b"a\n\"b\"")["fetch"]["text"], "a\n\"b\"");
        assert_eq!(got(b"\xff")["fetch"]["base64"], "/w==");
        let nothing = vec![0; 9_000];
        let line = got(&nothing);
        assert_eq!(line["fetch"]["text"], Value::Null);
        assert_eq!(line["fetch"]["base64"].as_str().map(str::len), Some(12_000));
        let failed = Failed::new(Reason::Late, "Too late.");
        let line: Value = serde_json::from_slice(&answer(8, &Err(failed))).unwrap();
        let expected = json!({"answer": 8, "failed": {"why": "late", "message": "Too late."}});
        assert_eq!(line, expected);
    }

    #[test]
    fn cutting_keeps_whole_characters() {
        assert_eq!(cut("äöü", 2), "äö…");
        assert_eq!(cut("äöü", 3), "äöü");
    }
}
