//! Turns YAML into a tree that remembers line numbers.
//!
//! Every scalar stays the text that was written. What a value means depends on the field it is in,
//! so `on`, `yes`, `no` and `1` are ordinary names wherever a name is expected.

use std::collections::HashMap;

use saphyr_parser::{Event, Parser, ScanError};

use crate::problem::Reporter;

#[derive(Debug)]
pub(crate) struct Node {
    pub line: usize,
    pub value: Value,
}

#[derive(Debug)]
pub(crate) enum Value {
    Text(String),
    List(Vec<Node>),
    Map(Vec<Entry>),
    /// Something unsupported that has already been reported.
    Invalid,
}

#[derive(Debug)]
pub(crate) struct Entry {
    pub key: String,
    pub line: usize,
    pub value: Node,
}

/// Definitions are a few levels deep. The cap keeps a broken file from exhausting the stack.
const MAX_DEPTH: usize = 32;

/// Parses a file with one YAML document, whose first line is line `first_line` of the file.
///
/// Returns `None` if there is nothing to work with, which is always reported.
pub(crate) fn parse(text: &str, first_line: usize, report: &mut Reporter) -> Option<Node> {
    let mut builder = Builder {
        parser: Parser::new_from_str(text),
        offset: first_line - 1,
        report,
    };
    match builder.document() {
        Ok(Some(node)) => Some(node),
        Ok(None) => {
            report.add(first_line, "There is nothing here.", "Add the definition.");
            None
        }
        Err(error) => {
            // An unclosed bracket is only noticed past the end of the text.
            let last_line = text.lines().count().max(1);
            report.add(
                error.marker().line().min(last_line) + first_line - 1,
                format!("This isn't valid YAML: {}.", error.info()),
                "Check the indentation and brackets here and just above. Text needs quotes if it contains `: ` or ` #`, or starts with a symbol such as `*` or `@`.",
            );
            None
        }
    }
}

struct Builder<'a> {
    parser: Parser<'a, saphyr_parser::StrInput<'a>>,
    offset: usize,
    report: &'a mut Reporter,
}

impl<'a> Builder<'a> {
    fn next(&mut self) -> Result<(Event<'a>, usize), ScanError> {
        match self.parser.next_event() {
            Some(event) => event.map(|(event, span)| (event, span.start.line() + self.offset)),
            None => Ok((Event::StreamEnd, self.offset + 1)),
        }
    }

    fn document(&mut self) -> Result<Option<Node>, ScanError> {
        let mut root = None;
        loop {
            let (event, line) = self.next()?;
            match event {
                Event::StreamEnd => return Ok(root),
                Event::Nothing
                | Event::StreamStart
                | Event::DocumentStart(_)
                | Event::DocumentEnd => {}
                event if root.is_none() => root = Some(self.node(event, line, 0)?),
                event => {
                    self.report.add(
                        line,
                        "This file has a second YAML document.",
                        "Remove the `---` and everything after it.",
                    );
                    self.node(event, line, 0)?;
                }
            }
        }
    }

    fn node(&mut self, event: Event<'a>, line: usize, depth: usize) -> Result<Node, ScanError> {
        if depth > MAX_DEPTH {
            let marker = saphyr_parser::Marker::new(0, line - self.offset, 0);
            return Err(ScanError::new_str(marker, "it is nested too deeply"));
        }
        let (value, tag) = match event {
            Event::Scalar(text, _, _, tag) => (Value::Text(text.into_owned()), tag),
            Event::SequenceStart(_, tag) => {
                let mut items = Vec::new();
                loop {
                    let (event, line) = self.next()?;
                    if event == Event::SequenceEnd {
                        break;
                    }
                    items.push(self.node(event, line, depth + 1)?);
                }
                (Value::List(items), tag)
            }
            Event::MappingStart(_, tag) => (Value::Map(self.entries(depth)?), tag),
            _ => {
                self.report.add(
                    line,
                    "This uses a YAML alias (`*name`), which Flab doesn't support.",
                    "Write the value out here.",
                );
                (Value::Invalid, None)
            }
        };
        if let Some(tag) = tag {
            self.report.add(
                line,
                format!("This uses a YAML tag (`{tag}`), which Flab doesn't support."),
                "Remove the tag.",
            );
        }
        Ok(Node { line, value })
    }

    fn entries(&mut self, depth: usize) -> Result<Vec<Entry>, ScanError> {
        let mut entries: Vec<Entry> = Vec::new();
        // A file can have many thousands, too many to compare each with all others.
        let mut lines: HashMap<String, usize> = HashMap::new();
        loop {
            let (event, line) = self.next()?;
            if event == Event::MappingEnd {
                return Ok(entries);
            }
            let key = self.node(event, line, depth + 1)?;
            let (event, value_line) = self.next()?;
            let mut value = self.node(event, value_line, depth + 1)?;
            if matches!(&value.value, Value::Text(text) if text.is_empty()) {
                // The parser places a missing value wherever the next thing starts.
                value.line = line;
            }
            let Value::Text(key) = key.value else {
                self.report.add(
                    line,
                    "A list or a group of fields can't be used as a name.",
                    "Write a plain name before the `:`.",
                );
                continue;
            };
            if let Some(first) = lines.get(&key) {
                self.report.add(
                    line,
                    format!("`{key}` is here twice. The first one is on line {first}."),
                    "Keep one of them.",
                );
                continue;
            }
            lines.insert(key.clone(), line);
            entries.push(Entry { key, line, value });
        }
    }
}
