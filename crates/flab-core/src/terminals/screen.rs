//! What a terminal printed, as far as it is kept, and how somebody follows it.

use std::collections::VecDeque;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::ExitStatus;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

use super::Running;
use crate::{Error, Result};

/// How much of what a terminal printed is kept, so that a reload or a second window shows it again.
/// The oldest goes first.
pub const KEPT: usize = 1024 * 1024;
/// The most that one piece of a stream has.
pub const PIECE: usize = 256 * 1024;
/// At least this long between two pieces, so that a page gets at most 33 of them a second.
const BETWEEN: Duration = Duration::from_millis(30);
/// Where a line ends within this after the cut, what is kept starts with the next one.
const LINE: usize = 4 * 1024;
const LONGEST_TITLE: usize = 200;
const LARGEST_SIDE: u16 = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
}

impl Size {
    pub(super) fn check(self) -> Result<()> {
        let fits = |side| (1..=LARGEST_SIDE).contains(&side);
        if fits(self.columns) && fits(self.rows) {
            return Ok(());
        }
        Err(Error::Invalid(format!(
            "`columns` and `rows` are 1 to {LARGEST_SIDE}"
        )))
    }
}

/// How a shell ended: with a `code`, or by a `signal`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Ended {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<i32>,
}

impl From<io::Result<ExitStatus>> for Ended {
    fn from(status: io::Result<ExitStatus>) -> Self {
        status.map_or_else(
            |_| Self::default(),
            |status| Self {
                code: status.code(),
                signal: status.signal(),
            },
        )
    }
}

/// The terminal was closed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Closed {
    /// What still runs from it. Flab left it alone.
    pub running: Vec<Running>,
}

pub(super) struct Screen {
    /// The latest bytes that were printed.
    output: VecDeque<u8>,
    /// How many were printed in all, so that one has a place that stays.
    end: u64,
    pub size: Size,
    titles: Titles,
    pub ended: Option<Ended>,
    pub closed: Option<Closed>,
}

impl Screen {
    pub fn new(size: Size) -> Self {
        Self {
            output: VecDeque::new(),
            end: 0,
            size,
            titles: Titles::default(),
            ended: None,
            closed: None,
        }
    }

    pub fn print(&mut self, bytes: &[u8]) {
        self.titles.read(bytes);
        self.output.extend(bytes);
        self.end += bytes.len() as u64;
        if self.output.len() > KEPT {
            let over = self.output.len() - KEPT;
            let mut next = self.output.range(over..).take(LINE);
            let line = next.position(|byte| *byte == b'\n');
            self.output.drain(..over + line.map_or(0, |line| line + 1));
        }
    }

    pub fn title(&self, shell: &Path) -> String {
        match &self.titles.title {
            Some(title) => title.clone(),
            None => shell
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// The first byte that is still kept.
    fn start(&self) -> u64 {
        self.end - self.output.len() as u64
    }
}

/// Finds the title that a program gives its terminal: `ESC ] 0 ; title BEL`, or `2`.
#[derive(Default)]
struct Titles {
    at: At,
    number: Vec<u8>,
    text: Vec<u8>,
    title: Option<String>,
}

#[derive(Default, PartialEq)]
enum At {
    #[default]
    Text,
    Escape,
    Number,
    Title,
    TitleEscape,
}

impl Titles {
    fn read(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.at = match (&self.at, byte) {
                (At::TitleEscape, b'\\') | (At::Title, 0x07) => {
                    let text = String::from_utf8_lossy(&self.text);
                    let text: String = text.chars().filter(|c| !c.is_control()).collect();
                    self.title = (!text.is_empty()).then_some(text);
                    At::Text
                }
                (At::Title, 0x1b) => At::TitleEscape,
                (At::Title, _) => {
                    if self.text.len() < LONGEST_TITLE {
                        self.text.push(byte);
                    }
                    At::Title
                }
                (_, 0x1b) => At::Escape,
                (At::Escape, b']') => {
                    self.number.clear();
                    At::Number
                }
                (At::Number, b'0'..=b'9') if self.number.len() < 3 => {
                    self.number.push(byte);
                    At::Number
                }
                (At::Number, b';') if matches!(&self.number[..], b"0" | b"2") => {
                    self.text.clear();
                    At::Title
                }
                _ => At::Text,
            };
        }
    }
}

/// A part of the stream of a terminal.
#[derive(Clone, Debug, Serialize)]
pub struct Piece {
    /// What was printed, in base64. It can be empty, and can end within a character.
    pub data: String,
    /// The place after it: `from` of the next stream.
    pub next: u64,
    /// So many bytes before it are lost, because more was printed than is kept.
    #[serde(skip_serializing_if = "is_zero")]
    pub skipped: u64,
    /// It was printed before this stream began, so the screen must not answer what it asks.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replay: bool,
    pub title: String,
    #[serde(flatten)]
    pub size: Size,
    /// The shell has ended. What it left behind can still print.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
    /// The last piece: the terminal was closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed: Option<Closed>,
}

fn is_zero(count: &u64) -> bool {
    *count == 0
}

/// What a piece says besides the bytes, by which a stream knows whether there is news.
type State = (String, Size, Option<Ended>, Option<Closed>);

/// Somebody who follows a terminal. It gets what is there, and then what follows, as fast as it
/// takes it. One that is too slow misses the oldest, and never holds up the terminal.
pub struct Following {
    screen: watch::Receiver<Screen>,
    shell: std::path::PathBuf,
    next: u64,
    /// What was there when it began.
    replay: u64,
    told: Option<State>,
    not_before: Instant,
    done: bool,
}

impl Following {
    pub(super) fn new(
        screen: watch::Receiver<Screen>,
        shell: std::path::PathBuf,
        from: u64,
    ) -> Self {
        let replay = screen.borrow().end;
        Self {
            screen,
            shell,
            // A place that is ahead is of something else.
            next: if from > replay { 0 } else { from },
            replay,
            told: None,
            not_before: Instant::now(),
            done: false,
        }
    }

    /// The next piece, once there is one. Nothing after the one that says that it was closed.
    pub async fn next(&mut self) -> Option<Piece> {
        if self.done {
            return None;
        }
        sleep_until(self.not_before).await;
        loop {
            let piece = {
                let screen = self.screen.borrow_and_update();
                let from = self.next.max(screen.start());
                let skipped = from - self.next;
                let at = (from - screen.start()) as usize;
                let until = screen.output.len().min(at + PIECE);
                let bytes: Vec<u8> = screen.output.range(at..until).copied().collect();
                let next = from + bytes.len() as u64;
                // The word that it was closed comes after all that was printed.
                let closed = screen.closed.clone().filter(|_| next == screen.end);
                let state = (screen.title(&self.shell), screen.size, screen.ended, closed);
                let news = !bytes.is_empty() || self.told.as_ref() != Some(&state);
                news.then(|| {
                    self.told = Some(state.clone());
                    let replay = from < self.replay;
                    self.next = next;
                    let (title, size, ended, closed) = state;
                    Piece {
                        data: STANDARD.encode(&bytes),
                        next,
                        skipped,
                        replay,
                        title,
                        size,
                        ended,
                        closed,
                    }
                })
            };
            if let Some(piece) = piece {
                self.done = piece.closed.is_some();
                self.not_before = Instant::now() + BETWEEN;
                return Some(piece);
            }
            self.screen.changed().await.ok()?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size {
        columns: 80,
        rows: 24,
    };

    #[test]
    fn only_the_latest_is_kept() {
        let mut screen = Screen::new(SIZE);
        let line = [b"y".repeat(99), b"\n".to_vec()].concat();
        for _ in 0..30_000 {
            screen.print(&line);
        }
        assert_eq!(screen.end, 3_000_000);
        assert!(screen.output.len() <= KEPT, "{}", screen.output.len());
        assert!(screen.output.len() > KEPT - 200);
        // It starts with a whole line.
        assert_eq!(screen.start() % 100, 0);
        // Also where nothing ends a line.
        screen.print(&b"x".repeat(3 * KEPT));
        assert_eq!(screen.output.len(), KEPT);
    }

    #[test]
    fn a_program_can_name_its_terminal() {
        let shell = Path::new("/bin/sh");
        let mut screen = Screen::new(SIZE);
        assert_eq!(screen.title(shell), "sh");
        // In two parts, and with both ways to end it.
        screen.print(b"a\x1b]0;one");
        screen.print(b" two\x07b");
        assert_eq!(screen.title(shell), "one two");
        screen.print(b"\x1b]2;three\x1b\\");
        assert_eq!(screen.title(shell), "three");
        screen.print(b"\x1b]8;;http://example.com\x07\x1b[31m");
        assert_eq!(screen.title(shell), "three");
        screen.print(b"\x1b]0;\x07");
        assert_eq!(screen.title(shell), "sh");
    }

    #[tokio::test]
    async fn who_is_too_slow_misses_the_oldest_and_learns_how_much() {
        let (shown, screen) = watch::channel(Screen::new(SIZE));
        shown.send_modify(|screen| screen.print(b"first"));
        let mut following = Following::new(screen, "/bin/sh".into(), 0);
        let first = following.next().await.unwrap();
        assert_eq!((first.next, first.skipped, first.replay), (5, 0, true));
        shown.send_modify(|screen| screen.print(&b"z".repeat(KEPT + 10)));
        let piece = following.next().await.unwrap();
        assert_eq!((piece.skipped, piece.replay), (10, false));
        assert_eq!(piece.next, 5 + 10 + PIECE as u64);
        shown.send_modify(|screen| screen.closed = Some(Closed::default()));
        // All that is left, and then the end.
        let mut last = piece;
        while last.closed.is_none() {
            last = following.next().await.unwrap();
        }
        assert_eq!(last.next, 5 + 10 + KEPT as u64);
        assert!(following.next().await.is_none());
    }
}
