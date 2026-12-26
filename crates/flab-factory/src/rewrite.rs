//! Changes the text of a YAML file without touching what stays the same, so that comments and the
//! way somebody writes survive. See `docs/decisions/0015-three-ways-to-make-a-tool.md#the-form-changes-only-the-parts-that-you-changed`.
//!
//! Only for text that `yaml.rs` has read without a complaint. The caller reads the result again and
//! compares, so a case that this gets wrong can't reach a file. Block lists are in `list.rs`.

mod list;

use std::{collections::HashMap, ops::Range};

use saphyr_parser::{Event, Parser, ScalarStyle, Span, StrInput};
use serde_json::{Map, Value as Json};

/// A line that is longer gets one line for each part.
const WIDTH: usize = 80;
/// More fields than this never share a line.
const ON_ONE_LINE: usize = 2;

/// A value and where it is in the text, in bytes.
struct Part {
    place: Range<usize>,
    /// Written with brackets or braces, or a plain value.
    inline: bool,
    value: Value,
}

enum Value {
    Text(String),
    List(Vec<Part>),
    Map(Vec<Field>),
}

struct Field {
    key: String,
    place: Range<usize>,
    value: Part,
}

/// Parts of the text that get another one.
type Edits = Vec<(Range<usize>, String)>;

/// The text with these values instead, or nothing if it isn't written in a way that this knows.
pub(crate) fn rewrite(text: &str, wanted: &Json) -> Option<String> {
    let Json::Object(fields) = wanted else {
        return None;
    };
    // Lines end in the same way everywhere while this works on them, also the last one.
    let lines = text.matches('\n').count();
    let windows = lines > 0 && text.matches("\r\n").count() == lines;
    let mut plain = if windows {
        text.replace("\r\n", "\n")
    } else {
        text.to_owned()
    };
    let is_open = !plain.ends_with('\n');
    if is_open {
        plain.push('\n');
    }
    let root = Reader::new(&plain).document()?;
    let Value::Map(known) = &root.value else {
        return None;
    };
    if root.inline {
        return None;
    }
    let writer = Writer::new(&plain, &root, wanted);
    let mut edits = Vec::new();
    if !writer.change_map(known, fields, 0, &mut edits) {
        return None;
    }
    let mut result = writer.apply(0..plain.len(), edits);
    if is_open && result.ends_with('\n') {
        result.pop();
    }
    Some(if windows {
        result.replace('\n', "\r\n")
    } else {
        result
    })
}

/// The whole file, as a person would write it.
pub(crate) fn write(wanted: &Json) -> String {
    let writer = Writer::default();
    let mut text = String::new();
    if let Json::Object(fields) = wanted {
        for (key, value) in fields {
            text += &writer.entry(key, value, 0, 0);
            text.push('\n');
        }
    }
    text
}

/// Every comment in the text, in order.
pub(crate) fn comments(text: &str) -> Vec<&str> {
    let mut reader = Reader::new(text);
    // Without a tree there are still the places of the values.
    let _ = reader.document();
    let mut found = Vec::new();
    let mut at = 0;
    let mut values = reader.texts.iter().peekable();
    let mut fresh = true;
    while let Some(c) = text[at..].chars().next() {
        while values.next_if(|place| place.end <= at).is_some() {}
        if let Some(place) = values.peek()
            && place.contains(&at)
        {
            at = place.end;
            fresh = false;
            continue;
        }
        if c == '#' && fresh {
            let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
            found.push(text[at..end].trim_end());
            at = end;
            continue;
        }
        fresh = c.is_whitespace();
        at += c.len_utf8();
    }
    found
}

/// Writes values, into an old text or without one.
#[derive(Default)]
struct Writer<'a> {
    text: &'a str,
    /// Entries of lists that may go into another list, by their `id`.
    pool: HashMap<String, list::Entry<'a>>,
}

impl<'a> Writer<'a> {
    fn new(text: &'a str, root: &'a Part, wanted: &Json) -> Self {
        let mut writer = Self {
            text,
            pool: HashMap::new(),
        };
        writer.pool = writer.movable(root, wanted);
        writer
    }

    /// The text of this range with the edits, which are all inside of it.
    fn apply(&self, range: Range<usize>, mut edits: Edits) -> String {
        // From the end, so that the places before stay right.
        edits.sort_by_key(|(place, _)| (place.start, place.end));
        let mut result = self.text[range.clone()].to_owned();
        for (place, new) in edits.into_iter().rev() {
            result.replace_range(place.start - range.start..place.end - range.start, &new);
        }
        result
    }

    fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |end| end + 1)
    }

    fn next_line(&self, at: usize) -> usize {
        let rest = &self.text[at..];
        rest.find('\n').map_or(self.text.len(), |end| at + end + 1)
    }

    fn line_end(&self, at: usize) -> usize {
        let line = &self.text[at..self.next_line(at)];
        at + line.trim_end_matches(['\r', '\n']).len()
    }

    fn column(&self, at: usize) -> usize {
        self.text[self.line_start(at)..at].chars().count()
    }

    /// Changes the fields of a map that is written over several lines. Says no if the first one
    /// can't go, because nothing would be left after the dash of its list.
    fn change_map(
        &self,
        known: &[Field],
        wanted: &Map<String, Json>,
        depth: usize,
        edits: &mut Edits,
    ) -> bool {
        let indent = known
            .first()
            .map_or(0, |first| self.column(first.place.start));
        let follows_a_dash = known.first().is_some_and(|first| {
            let start = first.place.start;
            !self.text[self.line_start(start)..start].trim().is_empty()
        });
        // The first fields go together, so that the next one comes up behind the dash.
        let mut gone = 0;
        if follows_a_dash {
            let stays = known
                .iter()
                .position(|field| wanted.contains_key(&field.key));
            let Some(stays) = stays else {
                return false;
            };
            gone = stays;
            if gone > 0 {
                let place = known[0].place.start..known[gone].place.start;
                edits.push((place, String::new()));
            }
        }
        for field in &known[gone..] {
            let Some(new) = wanted.get(&field.key) else {
                // With its line, and what is said about it there.
                let end = self.next_line(field.value.place.end);
                edits.push((self.line_start(field.place.start)..end, String::new()));
                continue;
            };
            if is_same(&field.value, new) || self.change_value(&field.value, new, depth, edits) {
                continue;
            }
            if self.empty_list(field, new, edits) {
                continue;
            }
            let place = field.place.start..field.value.place.end.max(field.place.end + 1);
            edits.push((place, self.entry(&field.key, new, indent, depth)));
        }
        // New ones go below the one that they follow, or above the first.
        let mut below: Option<&Field> = None;
        let mut waiting: Vec<(usize, String)> = Vec::new();
        for (key, value) in wanted {
            if let Some(field) = known.iter().find(|field| field.key == *key) {
                below = Some(field);
                continue;
            }
            let new = self.entry(key, value, indent, depth);
            let spaces = " ".repeat(indent);
            match below {
                Some(field) => {
                    let at = self.line_end(field.value.place.end.max(field.place.end));
                    waiting.push((at, format!("\n{spaces}{new}")));
                }
                None => {
                    let first = known.first().map_or(0, |first| first.place.start);
                    waiting.push(if follows_a_dash {
                        (first, format!("{new}\n{spaces}"))
                    } else {
                        (self.line_start(first), format!("{spaces}{new}\n"))
                    });
                }
            }
        }
        for (at, new) in waiting {
            match edits.iter_mut().find(|(place, _)| *place == (at..at)) {
                Some((_, text)) => *text += &new,
                None => edits.push((at..at, new)),
            }
        }
        true
    }

    /// Changes a value inside of what it is written as, if it can.
    fn change_value(&self, old: &Part, new: &Json, depth: usize, edits: &mut Edits) -> bool {
        if old.inline {
            return false;
        }
        match (&old.value, new) {
            (Value::Map(known), Json::Object(new))
                if known.iter().any(|field| new.contains_key(&field.key)) =>
            {
                let mut inner = Vec::new();
                let done = self.change_map(known, new, depth + 1, &mut inner);
                if done {
                    edits.append(&mut inner);
                }
                done
            }
            (Value::List(items), Json::Array(new)) if !new.is_empty() => {
                self.change_list(items, new, depth, edits)
            }
            _ => false,
        }
    }

    /// A field with its value. The first line has no spaces in front, and the last one no line
    /// break.
    fn entry(&self, key: &str, value: &Json, indent: usize, depth: usize) -> String {
        let key = scalar(key, false);
        // A command often has braces, and is easier to read without quotes around it.
        let may_share = !(depth == 0 && key == "commands");
        if let Some(line) = self.inline(value, may_share)
            && (matches!(value, Json::String(_)) || indent + key.len() + 2 + line.len() <= WIDTH)
        {
            return format!("{key}: {line}");
        }
        let inner = indent + 2;
        let spaces = " ".repeat(inner);
        let mut text = format!("{key}:");
        match value {
            Json::Object(fields) => {
                for (key, value) in fields {
                    let entry = self.entry(key, value, inner, depth + 1);
                    text += &format!("\n{spaces}{entry}");
                }
            }
            Json::Array(items) => {
                for item in items {
                    text.push('\n');
                    let lines = self.list_entry(item, inner, depth);
                    text += lines.strip_suffix('\n').unwrap_or(&lines);
                }
            }
            _ => text += &format!(" {}", flow(value, false)),
        }
        text
    }

    /// A value on the line of its field, if a person would put it there.
    fn inline(&self, value: &Json, may_share: bool) -> Option<String> {
        let is_short = match value {
            Json::Object(fields) => may_share && is_small(fields),
            Json::Array(items) => items.iter().all(|item| self.fits_a_line(item)),
            _ => true,
        };
        is_short.then(|| flow(value, false))
    }

    /// Whether an entry of a list is written on one line.
    fn fits_a_line(&self, value: &Json) -> bool {
        match value {
            Json::Object(fields) => is_brief(fields) && self.moved(value).is_none(),
            Json::Array(items) => items.iter().all(|item| self.fits_a_line(item)),
            _ => true,
        }
    }

    /// An entry of a list, after its dash or the spaces in front of it.
    fn item(&self, value: &Json, indent: usize, depth: usize) -> String {
        if self.fits_a_line(value) {
            let line = flow(value, false);
            if !value.is_object() || indent + line.chars().count() <= WIDTH {
                return line;
            }
        }
        let spaces = " ".repeat(indent);
        match value {
            Json::Object(fields) => {
                let lines = fields
                    .iter()
                    .map(|(key, value)| self.entry(key, value, indent, depth + 1));
                lines.collect::<Vec<_>>().join(&format!("\n{spaces}"))
            }
            Json::Array(items) => {
                let lines: String = items
                    .iter()
                    .map(|item| self.list_entry(item, indent, depth))
                    .collect();
                lines.trim_start().trim_end_matches('\n').to_owned()
            }
            _ => flow(value, false),
        }
    }
}

/// Few and short enough to share a line.
fn is_small(fields: &Map<String, Json>) -> bool {
    let simple = |value: &Json| match value {
        Json::Array(items) => items.iter().all(Json::is_string),
        value => value.is_string(),
    };
    fields.len() <= ON_ONE_LINE && fields.values().all(simple)
}

/// An entry of a list that reads well on one line, if there is room: few fields, and no list of
/// fields anywhere inside. Such as `{ title: Close?, where: { last_at: { older_than: 2w } } }`.
fn is_brief(fields: &Map<String, Json>) -> bool {
    fn flat(value: &Json) -> bool {
        match value {
            Json::Object(fields) => fields.values().all(flat),
            Json::Array(items) => items.iter().all(Json::is_string),
            _ => true,
        }
    }
    fields.len() <= ON_ONE_LINE && fields.values().all(flat)
}

/// Whether the file already says this. The order of names doesn't matter.
fn is_same(part: &Part, wanted: &Json) -> bool {
    match (&part.value, wanted) {
        (Value::Text(text), Json::String(wanted)) => text == wanted,
        (Value::List(items), Json::Array(wanted)) => {
            let mut pairs = items.iter().zip(wanted);
            items.len() == wanted.len() && pairs.all(|(item, wanted)| is_same(item, wanted))
        }
        (Value::Map(fields), Json::Object(wanted)) => {
            fields.len() == wanted.len()
                && fields.iter().all(|field| {
                    let wanted = wanted.get(&field.key);
                    wanted.is_some_and(|wanted| is_same(&field.value, wanted))
                })
        }
        // `{product}` without quotes. See `unquoted` in `query.rs`.
        (Value::Map(fields), Json::String(wanted)) => match fields.as_slice() {
            [Field { key, value, .. }] => {
                matches!(&value.value, Value::Text(text) if text.is_empty())
                    && *wanted == format!("{{{key}}}")
            }
            _ => false,
        },
        _ => false,
    }
}

fn flow(value: &Json, inside: bool) -> String {
    match value {
        Json::Object(fields) => {
            let fields = fields.iter();
            let fields =
                fields.map(|(key, value)| format!("{}: {}", scalar(key, true), flow(value, true)));
            format!("{{ {} }}", fields.collect::<Vec<_>>().join(", "))
        }
        Json::Array(items) => {
            let items: Vec<_> = items.iter().map(|item| flow(item, true)).collect();
            format!("[{}]", items.join(", "))
        }
        Json::String(text) => scalar(text, inside),
        other => other.to_string(),
    }
}

/// A text, with quotes only if it needs them.
fn scalar(text: &str, inside: bool) -> String {
    let mut chars = text.chars();
    let first = chars.next();
    let second = chars.next();
    let begins_plain = match first {
        None => false,
        Some('-' | '?' | ':') => second.is_some_and(|c| !c.is_whitespace() && c != '-'),
        Some(c) => !",[]{}#&*!|>'\"%@`".contains(c),
    };
    let is_plain = begins_plain
        && text.trim() == text
        && !text.contains(": ")
        && !text.contains(" #")
        && !text.ends_with(':')
        && !text.starts_with("...")
        && !text.contains(|c: char| c.is_control() || is_hidden(c))
        && !(inside && text.contains([',', '[', ']', '{', '}']));
    if is_plain {
        return text.to_owned();
    }
    let mut quoted = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => quoted += "\\\"",
            '\\' => quoted += "\\\\",
            '\n' => quoted += "\\n",
            '\t' => quoted += "\\t",
            c if c.is_control() || is_hidden(c) => {
                quoted += &format!("\\U{:08X}", u32::from(c));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Characters that nobody would see in the file.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// Up to the closing quote. The parser counts the spaces and the comment behind it as well, and does
/// the same behind a closing bracket.
fn quoted_length(place: &str, quote: char) -> usize {
    let mut chars = place.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        let is_escaped = (c == '\\' && quote == '"')
            || (c == '\'' && quote == '\'' && chars.peek().is_some_and(|(_, next)| *next == '\''));
        if is_escaped {
            chars.next();
        } else if c == quote {
            return at + 1;
        }
    }
    place.len()
}

struct Reader<'a> {
    text: &'a str,
    parser: Parser<'a, StrInput<'a>>,
    /// Where each character begins, because the parser counts characters.
    starts: Vec<usize>,
    /// The places of all plain values and names.
    texts: Vec<Range<usize>>,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        let starts = text.char_indices().map(|(at, _)| at);
        Self {
            text,
            parser: Parser::new_from_str(text),
            starts: starts.chain([text.len()]).collect(),
            texts: Vec::new(),
        }
    }

    fn next(&mut self) -> Option<(Event<'a>, Range<usize>)> {
        let (event, span): (_, Span) = self.parser.next_event()?.ok()?;
        let at = |index: usize| self.starts.get(index).copied().unwrap_or(self.text.len());
        let place = at(span.start.index())..at(span.end.index());
        Some((event, place))
    }

    fn document(&mut self) -> Option<Part> {
        loop {
            match self.next()? {
                (Event::StreamEnd, _) => return None,
                (Event::Nothing | Event::StreamStart | Event::DocumentStart(_), _) => {}
                (event, place) => {
                    let root = self.part(event, place)?;
                    // The rest, for the comments after it.
                    while self
                        .next()
                        .is_some_and(|(event, _)| event != Event::StreamEnd)
                    {}
                    return Some(root);
                }
            }
        }
    }

    fn part(&mut self, event: Event<'a>, start: Range<usize>) -> Option<Part> {
        let inline = self.text[start.start..].starts_with(['{', '[']);
        let part = |end: usize, inline: bool, value: Value| {
            Some(Part {
                place: start.start..end,
                inline,
                value,
            })
        };
        match event {
            Event::Scalar(text, style, ..) => {
                let place = &self.text[start.clone()];
                let length = match style {
                    ScalarStyle::SingleQuoted => quoted_length(place, '\''),
                    ScalarStyle::DoubleQuoted => quoted_length(place, '"'),
                    // What ends a block of text isn't a part of it.
                    _ => place.trim_end().len(),
                };
                let end = start.start + length;
                self.texts.push(start.start..end);
                part(end, true, Value::Text(text.into_owned()))
            }
            Event::SequenceStart(..) => {
                let mut items: Vec<Part> = Vec::new();
                loop {
                    let (event, place) = self.next()?;
                    if event == Event::SequenceEnd {
                        let last = items.last().map_or(start.end, |item| item.place.end);
                        let end = if inline { place.start + 1 } else { last };
                        return part(end, inline, Value::List(items));
                    }
                    items.push(self.part(event, place)?);
                }
            }
            Event::MappingStart(..) => {
                let mut fields: Vec<Field> = Vec::new();
                loop {
                    let (event, place) = self.next()?;
                    if event == Event::MappingEnd {
                        let last = fields.last();
                        let last = last.map_or(start.end, |field| {
                            field.value.place.end.max(field.place.end)
                        });
                        let end = if inline { place.start + 1 } else { last };
                        return part(end, inline, Value::Map(fields));
                    }
                    let key = self.part(event, place)?;
                    let (event, place) = self.next()?;
                    let mut value = self.part(event, place)?;
                    if value.place.is_empty() {
                        // The parser places a missing value wherever the next thing starts.
                        value.place = key.place.end..key.place.end;
                    }
                    let Value::Text(name) = key.value else {
                        return None;
                    };
                    fields.push(Field {
                        key: name,
                        place: key.place,
                        value,
                    });
                }
            }
            _ => None,
        }
    }
}
