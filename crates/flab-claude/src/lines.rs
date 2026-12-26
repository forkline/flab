//! Lines of a program that may send anything, with bounded memory.

use std::io;

use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// The longest of the words of [`Top`] that is read.
const WORD: usize = 200;

/// What a line that can't be read says it is: the `type` and `request_id` of its outermost object.
/// Read byte by byte, so that nothing inside of it can stand for them.
#[derive(Debug, Default, PartialEq)]
pub struct Top {
    pub kind: Option<String>,
    pub request_id: Option<String>,
    depth: usize,
    string: Option<Vec<u8>>,
    escaped: bool,
    last: Option<Vec<u8>>,
    key: Option<Vec<u8>>,
}

impl Top {
    pub fn of(line: &[u8]) -> Self {
        let mut top = Self::default();
        top.read(line);
        top
    }

    fn read(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if let Some(string) = &mut self.string {
                if !self.escaped && byte == b'"' {
                    let string = self.string.take().expect("there is one");
                    self.ended(string);
                } else {
                    self.escaped = !self.escaped && byte == b'\\';
                    if string.len() < WORD {
                        string.push(byte);
                    }
                }
                continue;
            }
            match byte {
                b'"' => self.string = Some(Vec::new()),
                b'{' | b'[' => {
                    self.depth = self.depth.saturating_add(1);
                    self.key = None;
                }
                b'}' | b']' => self.depth = self.depth.saturating_sub(1),
                b':' if self.depth == 1 => self.key = self.last.take(),
                b',' if self.depth == 1 => self.key = None,
                _ => {}
            }
        }
    }

    fn ended(&mut self, string: Vec<u8>) {
        if self.depth != 1 {
            return;
        }
        let Some(key) = self.key.take() else {
            self.last = Some(string);
            return;
        };
        let value = || Some(String::from_utf8_lossy(&string).into_owned());
        match key.as_slice() {
            b"type" => self.kind = value(),
            b"request_id" => self.request_id = value(),
            _ => {}
        }
    }
}

#[derive(Debug, PartialEq)]
pub enum Line {
    Whole(Vec<u8>),
    /// Longer than the limit. Only what it says it is is left.
    TooLong(Box<Top>),
    /// The end came in the middle of it.
    Cut,
}

pub struct Lines<R> {
    reader: R,
    limit: usize,
    line: Vec<u8>,
    /// Set once the line is longer than the limit, and then fed with the rest of it.
    too_long: Option<Box<Top>>,
}

impl<R: AsyncBufRead + Unpin> Lines<R> {
    pub fn new(reader: R, limit: usize) -> Self {
        let line = Vec::new();
        let too_long = None;
        Self {
            reader,
            limit,
            line,
            too_long,
        }
    }

    /// Nothing at the end. It can be given up on at any point and asked again.
    pub async fn next(&mut self) -> io::Result<Option<Line>> {
        loop {
            let ready = self.reader.fill_buf().await?;
            if ready.is_empty() {
                let cut = !self.line.is_empty() || self.too_long.is_some();
                self.line.clear();
                self.too_long = None;
                return Ok(cut.then_some(Line::Cut));
            }
            let newline = ready.iter().position(|byte| *byte == b'\n');
            let part = &ready[..newline.unwrap_or(ready.len())];
            let used = part.len() + usize::from(newline.is_some());
            if let Some(top) = &mut self.too_long {
                top.read(part);
            } else {
                self.line.extend_from_slice(part);
                if self.line.len() > self.limit {
                    self.too_long = Some(Box::new(Top::of(&self.line)));
                    self.line = Vec::new();
                }
            }
            self.reader.consume(used);
            if newline.is_some() {
                let line = std::mem::take(&mut self.line);
                return Ok(Some(match self.too_long.take() {
                    Some(top) => Line::TooLong(top),
                    None => Line::Whole(line),
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    #[tokio::test]
    async fn a_line_that_is_too_long_keeps_only_what_it_says_it_is_and_a_cut_one_is_said() {
        let long = format!(
            r#"{{"a":{{"type":"result"}},"type":"control_request","x":"{}","request_id":"7"}}"#,
            "x".repeat(100_000)
        );
        let text = format!("one\n{long}\ntwo\nhalf");
        let mut lines = Lines::new(BufReader::with_capacity(7, text.as_bytes()), 10_000);
        let mut all = Vec::new();
        while let Some(line) = lines.next().await.unwrap() {
            all.push(line);
        }
        assert_eq!(all[0], Line::Whole(b"one".to_vec()));
        let Line::TooLong(top) = &all[1] else {
            panic!("{:?}", all[1]);
        };
        assert_eq!(
            (top.kind.as_deref(), top.request_id.as_deref()),
            (Some("control_request"), Some("7"))
        );
        assert_eq!(all[2..], [Line::Whole(b"two".to_vec()), Line::Cut]);
    }

    #[test]
    fn only_the_outermost_type_counts() {
        for (line, kind) in [
            (
                r#"{"type":"assistant","x":"\ud800","y":{"type":"result"}}"#,
                "assistant",
            ),
            (
                r#"{"x":["type","result"],"s":"\"type\":\"result\"","type":"user""#,
                "user",
            ),
        ] {
            assert_eq!(
                Top::of(line.as_bytes()).kind.as_deref(),
                Some(kind),
                "{line}"
            );
        }
    }
}
