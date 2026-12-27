//! A panel on its way into a file: its parts as JSON, with the same names as in `extension.yaml`.
//! That is what a form changes. See `docs/decisions/0015-three-ways-to-make-a-tool.md#the-form-changes-only-the-parts-that-you-changed`.
//!
//! Every value is a text, as it's written in the file.

use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value as Json};

use crate::{
    problem::{Problem, Reporter},
    query, rewrite,
    tool::{self, TOOL_FILE, Tool},
    yaml::{self, Entry, Node, Value},
};

/// A mistake, and the part of the draft that it's about, such as `["query", "group"]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Mistake {
    pub path: Vec<String>,
    pub message: String,
    pub fix: String,
    /// The kind that one press in the form adds to `reads`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reads: Option<&'static str>,
}

/// The text for a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Written {
    pub text: String,
    /// The comments of the file that aren't in it any more.
    pub lost: Vec<String>,
}

/// Reads the parts of an `extension.yaml`. Only what isn't YAML or can't be told apart is a problem
/// here: a wrong field is for the form.
pub fn read_draft(text: &str) -> Result<Json, Vec<Problem>> {
    let mut report = Reporter::new(Path::new(TOOL_FILE));
    let node = yaml::parse(text, 1, &mut report);
    if let Some(node) = &node
        && !matches!(node.value, Value::Map(_))
    {
        let fix = "Write them as `field: value`, beginning with `kind: tool`.";
        report.add(node.line, "Expected the fields of a tool here.", fix);
    }
    let problems = report.finish();
    match node {
        Some(node) if problems.is_empty() => Ok(json_of(node, false)),
        _ => Err(problems),
    }
}

/// Reads a draft as if it were in a file in `folder`. A mistake says which part it's about.
pub fn check_draft(draft: &Json, folder: &Path) -> Result<Tool, Vec<Mistake>> {
    let mut report = Reporter::new(Path::new(TOOL_FILE));
    let mut paths = Vec::new();
    // Each part has a line of its own, so the line of a problem names the part.
    let node = numbered(draft, Vec::new(), &mut paths);
    report.form = true;
    let tool = tool::read_node(node, Some(folder), &mut report);
    let problems = report.finish();
    if let Some(tool) = tool
        && problems.is_empty()
    {
        return Ok(tool);
    }
    let mistakes = problems.into_iter().map(|problem| {
        let path = problem.line.and_then(|line| paths.get(line - 1));
        let mut path = path.cloned().unwrap_or_default();
        let mut reads = None;
        // These two are about a field that the line of the problem doesn't name.
        if problem.fix == query::READ_WORK_FIX {
            path = note_place(draft).unwrap_or(path);
            reads = Some("flab/work");
        } else if problem.fix == query::TITLE_FIX
            && let Some(block) = block_of(draft)
        {
            path = vec!["show".to_owned(), block.to_owned(), "title".to_owned()];
        }
        Mistake {
            path,
            message: problem.message,
            fix: problem.fix,
            reads,
        }
    });
    Err(mistakes.collect())
}

fn block_of(draft: &Json) -> Option<&str> {
    let show = draft.get("show")?;
    let first = || show.as_object()?.keys().next().map(String::as_str);
    show.as_str().or_else(first)
}

/// The first part that asks for a note on a work item, or shows it: a condition, or a field.
fn note_place(draft: &Json) -> Option<Vec<String>> {
    fn find(part: &Json, path: &mut Vec<String>) -> bool {
        match part {
            Json::String(text) => query::is_note(text.strip_prefix('-').unwrap_or(text)),
            Json::Array(items) => items.iter().enumerate().any(|(at, item)| {
                path.push(at.to_string());
                find(item, path) || path.pop().is_none()
            }),
            Json::Object(entries) => entries.iter().any(|(key, value)| {
                path.push(key.clone());
                (path.iter().any(|part| part == "where") && query::is_note(key))
                    || find(value, path)
                    || path.pop().is_none()
            }),
            _ => false,
        }
    }
    ["query", "show"].into_iter().find_map(|part| {
        let mut path = vec![part.to_owned()];
        find(draft.get(part)?, &mut path).then_some(path)
    })
}

/// The text of a tool's file with what the draft says, its parts in the usual order. See
/// [`write_yaml`].
pub fn write_draft(before: Option<&str>, draft: &Json) -> Option<Written> {
    write_yaml(before, &in_order(texts(draft)))
}

/// The text of a YAML file that says what `wanted` says, which is a map. What is the same as in
/// `before` stays as it was written there, with its comments. Entries of lists move with theirs: they
/// are known by their `id`, also from one list to another, and others such as columns by what is in
/// them. Nothing if YAML can't say it.
///
/// [`read_draft`] gives the value of a file to change. If `before` is written in a way that can't be
/// changed in place, the file is written anew, and `lost` has all its comments.
pub fn write_yaml(before: Option<&str>, wanted: &Json) -> Option<Written> {
    let draft = &texts(wanted);
    let says = |text: &String| read_draft(text).is_ok_and(|now| is_same(&now, draft));
    let changed = before.and_then(|before| rewrite::rewrite(before, draft));
    let text = changed
        .filter(says)
        .or_else(|| Some(rewrite::write(draft)).filter(says))?;
    let lost = before.map(|before| lost_comments(before, &text));
    let lost = lost.unwrap_or_default();
    Some(Written { text, lost })
}

/// As [`write_yaml`], but nothing if `before` can't be changed in place: it is never written anew.
pub fn change_yaml(before: &str, wanted: &Json) -> Option<Written> {
    let wanted = &texts(wanted);
    let text = rewrite::rewrite(before, wanted)?;
    let says = read_draft(&text).is_ok_and(|now| is_same(&now, wanted));
    says.then(|| Written {
        lost: lost_comments(before, &text),
        text,
    })
}

/// The comments of a file that aren't in the other one.
pub fn lost_comments(before: &str, now: &str) -> Vec<String> {
    let mut lost = rewrite::comments(before);
    for kept in rewrite::comments(now) {
        if let Some(at) = lost.iter().position(|comment| *comment == kept) {
            lost.remove(at);
        }
    }
    lost.into_iter().map(str::to_owned).collect()
}

/// Whether two drafts say the same. The order of names doesn't matter.
fn is_same(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Object(a), Json::Object(b)) => {
            let same = |(key, value): (&String, &Json)| {
                b.get(key).is_some_and(|other| is_same(value, other))
            };
            a.len() == b.len() && a.iter().all(same)
        }
        (Json::Array(a), Json::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| is_same(a, b))
        }
        _ => a == b,
    }
}

/// `values` are those of `where`, in which `{product}` without quotes is a text.
fn json_of(node: Node, values: bool) -> Json {
    match node.value {
        Value::Text(text) => Json::String(text),
        Value::Invalid => Json::String(String::new()),
        Value::List(items) => {
            let items = items.into_iter().map(|item| json_of(item, values));
            Json::Array(items.collect())
        }
        Value::Map(entries) => {
            if values
                && let [Entry { key, value, .. }] = entries.as_slice()
                && matches!(&value.value, Value::Text(text) if text.is_empty())
            {
                return Json::String(format!("{{{key}}}"));
            }
            let fields = entries.into_iter().map(|Entry { key, value, .. }| {
                let value = match (key.as_str(), value.value) {
                    ("where", Value::Map(fields)) => {
                        let fields = fields.into_iter();
                        let fields = fields.map(|entry| (entry.key, json_of(entry.value, true)));
                        Json::Object(fields.collect())
                    }
                    (_, other) => {
                        let line = value.line;
                        json_of(Node { line, value: other }, false)
                    }
                };
                (key, value)
            });
            Json::Object(fields.collect())
        }
    }
}

/// Every value as the text that it is in a file.
fn texts(draft: &Json) -> Json {
    match draft {
        Json::Null => Json::String(String::new()),
        Json::Bool(is) => Json::String(is.to_string()),
        Json::Number(number) => Json::String(number.to_string()),
        Json::String(_) => draft.clone(),
        Json::Array(items) => Json::Array(items.iter().map(texts).collect()),
        Json::Object(fields) => {
            let fields = fields.iter();
            Json::Object(
                fields
                    .map(|(key, value)| (key.clone(), texts(value)))
                    .collect(),
            )
        }
    }
}

fn in_order(draft: Json) -> Json {
    let sorted = |fields: Map<String, Json>, order: &[&str]| {
        let mut fields: Vec<_> = fields.into_iter().collect();
        fields.sort_by_key(|(key, _)| order.iter().position(|name| name == key));
        // Those that nobody knows go to the end.
        let (mut known, unknown): (Vec<_>, Vec<_>) = fields
            .into_iter()
            .partition(|(key, _)| order.contains(&key.as_str()));
        known.extend(unknown);
        known.into_iter().collect::<Map<_, _>>()
    };
    let Json::Object(fields) = draft else {
        return draft;
    };
    let mut fields = sorted(fields, &tool::FIELDS);
    if let Some(Json::Object(query)) = fields.get_mut("query") {
        *query = sorted(std::mem::take(query), &query::FIELDS);
    }
    Json::Object(fields)
}

fn numbered(json: &Json, path: Vec<String>, paths: &mut Vec<Vec<String>>) -> Node {
    paths.push(path.clone());
    let line = paths.len();
    let below = |name: String| {
        let mut path = path.clone();
        path.push(name);
        path
    };
    let value = match json {
        Json::Null => Value::Text(String::new()),
        Json::Bool(is) => Value::Text(is.to_string()),
        Json::Number(number) => Value::Text(number.to_string()),
        Json::String(text) => Value::Text(text.clone()),
        Json::Array(items) => {
            let items = items.iter().enumerate();
            let items = items.map(|(at, item)| numbered(item, below(at.to_string()), paths));
            Value::List(items.collect())
        }
        Json::Object(fields) => {
            let entries = fields.iter().map(|(key, value)| {
                let value = numbered(value, below(key.clone()), paths);
                Entry {
                    key: key.clone(),
                    line: value.line,
                    value,
                }
            });
            Value::Map(entries.collect())
        }
    };
    Node { line, value }
}
