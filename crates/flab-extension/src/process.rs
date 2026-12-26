//! What a process writes, line by line.

use tokio::io::{AsyncRead, AsyncReadExt};

/// Of what an extension writes to its errors. The reason for its end is at the end.
const LAST_ERRORS: usize = 16 * 1024;

pub enum Next {
    /// Without its end.
    Line(Vec<u8>),
    /// This line is longer than allowed.
    TooLong,
    /// Everything together is more than allowed.
    TooMuch,
    End,
}

/// The lines of an output that may have so many bytes.
pub struct Lines<R> {
    from: R,
    buffer: Vec<u8>,
    /// Where the next line begins, and up to where there is no end of it.
    start: usize,
    searched: usize,
    left: usize,
    longest: usize,
    is_over: bool,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub fn new(from: R, most: usize, longest: usize) -> Self {
        Self {
            from,
            buffer: Vec::new(),
            start: 0,
            searched: 0,
            left: most,
            longest,
            is_over: false,
        }
    }

    /// Nothing is lost if this is dropped before it's done.
    pub async fn next(&mut self) -> std::io::Result<Next> {
        loop {
            let end = self.buffer[self.searched..]
                .iter()
                .position(|byte| *byte == b'\n');
            // Also before its end is there, so that Flab never holds more.
            let length = end.map_or(self.buffer.len(), |end| self.searched + end) - self.start;
            if length > self.longest {
                return Ok(Next::TooLong);
            }
            if let Some(end) = end {
                let end = self.searched + end;
                let line = self.buffer[self.start..end].to_vec();
                self.start = end + 1;
                self.searched = self.start;
                return Ok(Next::Line(line));
            }
            if self.is_over {
                // One without its end is still a line.
                let rest = self.buffer.split_off(self.start);
                (self.buffer, self.start, self.searched) = (Vec::new(), 0, 0);
                return Ok(if rest.is_empty() {
                    Next::End
                } else {
                    Next::Line(rest)
                });
            }
            self.buffer.drain(..self.start);
            self.start = 0;
            self.searched = self.buffer.len();
            self.buffer.reserve(16 * 1024);
            let read = self.from.read_buf(&mut self.buffer).await?;
            if read == 0 {
                self.is_over = true;
            }
            match self.left.checked_sub(read) {
                Some(left) => self.left = left,
                None => return Ok(Next::TooMuch),
            }
        }
    }
}

/// Reads some more of the errors, and keeps the end of them. Returns whether there can be more.
pub async fn hear(from: &mut (impl AsyncRead + Unpin), into: &mut Vec<u8>) -> bool {
    let mut some = [0; 4 * 1024];
    let read = from.read(&mut some).await.unwrap_or(0);
    into.extend_from_slice(&some[..read]);
    let too_many = into.len().saturating_sub(LAST_ERRORS);
    into.drain(..too_many);
    read > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn all(text: &[u8], most: usize) -> (Vec<String>, bool) {
        let mut lines = Lines::new(text, most, 100_000);
        let mut all = Vec::new();
        loop {
            match lines.next().await.unwrap() {
                Next::Line(line) => all.push(String::from_utf8(line).unwrap()),
                Next::End => return (all, true),
                Next::TooMuch | Next::TooLong => return (all, false),
            }
        }
    }

    #[tokio::test]
    async fn lines() {
        for (text, expected) in [
            ("", vec![]),
            ("a", vec!["a"]),
            ("a\n", vec!["a"]),
            ("a\n\nb", vec!["a", "", "b"]),
        ] {
            let expected = expected.into_iter().map(str::to_owned).collect();
            assert_eq!(all(text.as_bytes(), 100).await, (expected, true));
        }
        let long = "x".repeat(100_000);
        let two = format!("{long}\n{long}\n");
        assert_eq!(
            all(two.as_bytes(), 300_000).await.0,
            [long.clone(), long.clone()]
        );
        assert!(!all(two.as_bytes(), 200_000).await.1);
    }

    #[tokio::test]
    async fn only_the_end_of_the_errors_is_kept() {
        let text = format!("{}end", "x".repeat(50_000));
        let (mut from, mut kept) = (text.as_bytes(), Vec::new());
        while hear(&mut from, &mut kept).await {}
        assert_eq!(kept.len(), LAST_ERRORS);
        assert!(kept.ends_with(b"end"));
    }
}
