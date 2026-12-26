//! The lines from Flab, and waiting for them.

use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::{Errno, read};
use rustix::stdio::stdin;

#[derive(Default)]
pub struct Input {
    buffer: Vec<u8>,
    /// Where the next line begins, and up to where there is no end of it.
    start: usize,
    searched: usize,
}

impl Input {
    /// The next line, or nothing if there is no more.
    pub fn line(&mut self) -> Option<String> {
        loop {
            if let Some(line) = self.take() {
                return Some(line);
            }
            if !self.more() {
                return None;
            }
        }
    }

    /// The next line, or nothing if there is none before `end`. If Flab is gone, this process ends,
    /// because there is nobody to work for.
    pub fn line_until(&mut self, end: Option<Instant>) -> Option<String> {
        loop {
            if let Some(line) = self.take() {
                return Some(line);
            }
            if !is_there(end) {
                return None;
            }
            if !self.more() {
                std::process::exit(1);
            }
        }
    }

    fn take(&mut self) -> Option<String> {
        let rest = &self.buffer[self.searched..];
        let Some(end) = rest.iter().position(|byte| *byte == b'\n') else {
            self.searched = self.buffer.len();
            return None;
        };
        let end = self.searched + end;
        let line = String::from_utf8_lossy(&self.buffer[self.start..end]).into_owned();
        self.start = end + 1;
        self.searched = self.start;
        Some(line)
    }

    /// Reads some more. Returns whether there was something.
    fn more(&mut self) -> bool {
        self.buffer.drain(..self.start);
        self.searched -= self.start;
        self.start = 0;
        let filled = self.buffer.len();
        if filled == 0 {
            // Room of a large answer that is gone.
            self.buffer.shrink_to(64 * 1024);
        }
        self.buffer.resize(filled + 64 * 1024, 0);
        let count = loop {
            match read(stdin(), &mut self.buffer[filled..]) {
                Err(Errno::INTR) => {}
                other => break other.unwrap_or(0),
            }
        };
        self.buffer.truncate(filled + count);
        count > 0
    }
}

/// Waits until there is something to read, or until `end`.
fn is_there(end: Option<Instant>) -> bool {
    let stdin = stdin();
    loop {
        let left = end.map(|end| end.saturating_duration_since(Instant::now()));
        let left = left.and_then(|left| Timespec::try_from(left).ok());
        let mut input = [PollFd::new(&stdin, PollFlags::IN)];
        match poll(&mut input, left.as_ref()) {
            Ok(0) => return false,
            Err(Errno::INTR) => {}
            // Reading says what is wrong.
            Ok(_) | Err(_) => return true,
        }
    }
}
