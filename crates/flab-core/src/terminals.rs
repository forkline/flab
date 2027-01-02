//! Terminals: the person's own shell in a pseudo terminal, in the folder of a conversation.
//! See `docs/decisions/0110-a-terminal-is-a-part-of-flab.md`.
//!
//! A terminal is a part of Flab and never a tool. Only the HTTP routes of Flab's page reach it: it
//! isn't part of [`Core`], so no command, no operation for agents and no run has it. Nothing of what
//! is typed or printed is written down.
//!
//! Flab stops only what it started. To close a terminal, it closes its side of it, as closing a
//! window does, and then ends the one shell that it started, through its handle. It signals no group
//! and nothing by name. What still runs from that terminal is named, and left alone.

mod process;
mod screen;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Child;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until, timeout};

pub use process::{Running, become_shell};
pub use screen::{Closed, Ended, Following, Piece, Size};

use crate::{Core, Error, Result, new_id};
use screen::Screen;

/// How many one conversation has at the same time.
pub const MOST_IN_A_CONVERSATION: usize = 8;
/// How many there are in all, so that what is kept of them stays small.
pub const MOST: usize = 32;
/// The most that one request types.
pub const LARGEST_INPUT: usize = 64 * 1024;
/// As much as waits for a program that doesn't read it.
const WAITING_INPUT: usize = 1024 * 1024;
/// As much as is read of one terminal in [`PACE`]: 8 MiB a second. What a program prints beyond that
/// waits in the program, so one that prints without end costs little.
const READ_IN_PACE: usize = 80 * 1024;
const PACE: Duration = Duration::from_millis(10);
/// How long what a shell printed last is read before it is said that it ended.
const LAST_WORDS: Duration = Duration::from_millis(100);
/// How long the shell has to end by itself after its terminal was closed.
const HANG_UP: Duration = Duration::from_secs(1);

/// The terminals of one running Flab. They end with it.
#[derive(Clone)]
pub struct Terminals {
    core: Core,
    /// The program that makes the terminal its own and becomes the shell.
    program: Arc<[OsString]>,
    open: Arc<Mutex<Open>>,
}

#[derive(Default)]
struct Open {
    /// In the order in which they were opened.
    terminals: Vec<Terminal>,
    /// Flab stops, so none is opened any more.
    stopping: bool,
}

#[derive(Clone)]
struct Terminal {
    id: String,
    conversation: String,
    folder: PathBuf,
    shell: PathBuf,
    asks: mpsc::Sender<Ask>,
    screen: watch::Receiver<Screen>,
}

/// What is asked of the task that holds a terminal.
enum Ask {
    /// Answered with whether it was taken.
    Type(Vec<u8>, oneshot::Sender<bool>),
    Resize(Size),
    Close,
}

/// A terminal, as the page lists it.
#[derive(Clone, Debug, serde::Serialize)]
pub struct About {
    pub id: String,
    pub conversation: String,
    /// The folder in which the shell started.
    pub folder: PathBuf,
    /// The program, such as `/usr/bin/zsh`.
    pub shell: PathBuf,
    /// What the program in it calls it, or else the name of the shell.
    pub title: String,
    pub columns: u16,
    pub rows: u16,
    /// Only once the shell has ended by itself. The terminal stays until it is closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<Ended>,
}

impl Terminal {
    fn about(&self) -> About {
        let screen = self.screen.borrow();
        About {
            id: self.id.clone(),
            conversation: self.conversation.clone(),
            folder: self.folder.clone(),
            shell: self.shell.clone(),
            title: screen.title(&self.shell),
            columns: screen.size.columns,
            rows: screen.size.rows,
            ended: screen.ended,
        }
    }

    /// Closes it, and says what still runs from it. Whoever asks meanwhile gets the same.
    async fn close(mut self) -> Vec<Running> {
        // If the task is about to end, there is nobody to tell.
        let _ = self.asks.send(Ask::Close).await;
        let closed = self.screen.wait_for(|screen| screen.closed.is_some()).await;
        closed.map_or_else(
            |_| Vec::new(),
            |screen| screen.closed.clone().unwrap_or_default().running,
        )
    }
}

impl Terminals {
    /// `program` is what starts [`become_shell`] with the shell as its last argument.
    pub fn new(core: Core, program: Vec<OsString>) -> Self {
        Self {
            core,
            program: program.into(),
            open: Arc::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Those of a conversation, the oldest first.
    pub fn list(&self, conversation: &str) -> Vec<About> {
        let open = self.lock();
        let its = open.terminals.iter();
        let its = its.filter(|terminal| terminal.conversation == conversation);
        its.map(Terminal::about).collect()
    }

    /// Starts the person's shell in the folder of a conversation: its private copy, if it has one.
    pub async fn open(&self, conversation: &str, size: Size) -> Result<About> {
        size.check()?;
        let (core, id) = (self.core.clone(), conversation.to_owned());
        let folder = tokio::task::spawn_blocking(move || core.folder_to_open(&id)).await;
        let folder = folder.map_err(|error| Error::Failed(error.to_string()))??;
        let shell = process::shell();
        let id = new_id()?;

        let mut open = self.lock();
        if open.stopping {
            return Err(Error::Conflict("Flab is stopping".to_owned()));
        }
        let its = open.terminals.iter();
        let its = its.filter(|terminal| terminal.conversation == conversation);
        if its.count() >= MOST_IN_A_CONVERSATION {
            return Err(Error::Conflict(format!(
                "this conversation has {MOST_IN_A_CONVERSATION} terminals, which is the most. Close \
                 one first"
            )));
        }
        if open.terminals.len() >= MOST {
            return Err(Error::Conflict(format!(
                "there are {MOST} terminals, which is the most. Close one first"
            )));
        }
        let (tty, child) = process::start(&self.program, &shell, &folder, size)
            .map_err(|error| Error::Failed(format!("can't start {}: {error}", shell.display())))?;
        let (shown, screen) = watch::channel(Screen::new(size));
        let (asks, asked) = mpsc::channel(16);
        let terminal = Terminal {
            id: id.clone(),
            conversation: conversation.to_owned(),
            folder,
            shell,
            asks,
            screen,
        };
        let about = terminal.about();
        open.terminals.push(terminal);
        drop(open);
        let all = self.open.clone();
        tokio::spawn(async move {
            let running = hold(tty, child, &shown, asked).await;
            let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
            all.terminals.retain(|terminal| terminal.id != id);
            drop(all);
            shown.send_modify(|screen| screen.closed = Some(Closed { running }));
        });
        Ok(about)
    }

    fn terminal(&self, id: &str) -> Result<Terminal> {
        let open = self.lock();
        let found = open.terminals.iter().find(|terminal| terminal.id == id);
        found.cloned().ok_or_else(|| gone(id))
    }

    /// What it printed from this byte on, as far as that is still kept, and then what follows.
    pub fn follow(&self, id: &str, from: u64) -> Result<Following> {
        let terminal = self.terminal(id)?;
        Ok(Following::new(terminal.screen, terminal.shell, from))
    }

    /// Types into it, as a keyboard does.
    pub async fn type_into(&self, id: &str, data: String) -> Result<()> {
        if data.len() > LARGEST_INPUT {
            let message = format!("type at most {LARGEST_INPUT} bytes at once");
            return Err(Error::Invalid(message));
        }
        let terminal = self.terminal(id)?;
        if terminal.screen.borrow().ended.is_some() {
            return Err(Error::Conflict("the shell has ended".to_owned()));
        }
        let (told, taken) = oneshot::channel();
        let asked = terminal.asks.send(Ask::Type(data.into_bytes(), told)).await;
        asked.map_err(|_| gone(id))?;
        match taken.await {
            Ok(true) => Ok(()),
            Ok(false) => Err(Error::Conflict(
                "the program in this terminal doesn't read what is typed".to_owned(),
            )),
            Err(_) => Err(gone(id)),
        }
    }

    pub async fn resize(&self, id: &str, size: Size) -> Result<()> {
        size.check()?;
        let terminal = self.terminal(id)?;
        let asked = terminal.asks.send(Ask::Resize(size)).await;
        asked.map_err(|_| gone(id))
    }

    /// Closes it, and says what still runs from it.
    pub async fn close(&self, id: &str) -> Result<Vec<Running>> {
        Ok(self.terminal(id)?.close().await)
    }

    async fn close_those(&self, which: impl Fn(&Terminal) -> bool) -> Vec<Running> {
        let those: Vec<_> = {
            let open = self.lock();
            let those = open.terminals.iter().filter(|terminal| which(terminal));
            those.cloned().collect()
        };
        // At the same time, so that many take no longer than one.
        let closing: Vec<_> = those
            .into_iter()
            .map(|terminal| tokio::spawn(terminal.close()))
            .collect();
        let mut running = Vec::new();
        for closed in closing {
            running.extend(closed.await.unwrap_or_default());
        }
        running
    }

    /// After a removal: closes those of a conversation that has no folder any more.
    pub async fn close_without_a_folder(&self, conversation: &str) {
        if self.list(conversation).is_empty() {
            return;
        }
        let (core, id) = (self.core.clone(), conversation.to_owned());
        let there = tokio::task::spawn_blocking(move || core.folder_to_open(&id).is_ok()).await;
        if !there.unwrap_or(false) {
            self.close_those(|terminal| terminal.conversation == conversation)
                .await;
        }
    }

    /// For when Flab stops. None can be opened afterwards.
    pub async fn close_all(&self) -> Vec<Running> {
        self.lock().stopping = true;
        self.close_those(|_| true).await
    }
}

fn gone(id: &str) -> Error {
    Error::NotFound(format!(
        "there is no terminal {id}. It may have been closed"
    ))
}

/// Holds one terminal from the start of its shell until it is closed, and returns what still runs
/// from it.
async fn hold(
    mut tty: process::Tty,
    mut child: Child,
    screen: &watch::Sender<Screen>,
    mut asks: mpsc::Receiver<Ask>,
) -> Vec<Running> {
    // Missing only once it was waited for, which is below.
    let shell = child.id().unwrap_or_default();
    let mut buffer = vec![0; 16 * 1024];
    let mut typed: Vec<u8> = Vec::new();
    let mut reading = true;
    let mut ended = false;
    // Whether anything of the shell's session was left when it ended by itself.
    let mut left = true;
    let (mut since, mut read) = (Instant::now(), 0);
    loop {
        if since.elapsed() >= PACE {
            (since, read) = (Instant::now(), 0);
        }
        let may_read = reading && read < READ_IN_PACE;
        tokio::select! {
            ask = asks.recv() => match ask {
                Some(Ask::Type(bytes, told)) => {
                    let fits = typed.len() + bytes.len() <= WAITING_INPUT;
                    if fits {
                        typed.extend(bytes);
                    }
                    let _ = told.send(fits);
                }
                Some(Ask::Resize(size)) => {
                    if tty.resize(size).is_ok() {
                        screen.send_modify(|screen| screen.size = size);
                    }
                }
                Some(Ask::Close) | None => break,
            },
            got = tty.reader.read(&mut buffer), if may_read => match got {
                // Nobody has the other side open any more.
                Ok(0) | Err(_) => reading = false,
                Ok(count) => {
                    screen.send_modify(|screen| screen.print(&buffer[..count]));
                    read += count;
                }
            },
            () = sleep_until(since + PACE), if reading && !may_read => {}
            put = tty.writer.write(&typed), if !typed.is_empty() => match put {
                Ok(count) => drop(typed.drain(..count)),
                Err(_) => typed.clear(),
            },
            status = child.wait(), if !ended => {
                ended = true;
                typed.clear();
                // What it printed last comes before the word that it ended. Only so much and so long,
                // because something that it left behind can go on printing.
                let (until, mut more) = (Instant::now() + LAST_WORDS, 0);
                while more < screen::KEPT
                    && Instant::now() < until
                    && let Ok(Ok(count)) = timeout(PACE, tty.reader.read(&mut buffer)).await
                    && count > 0
                {
                    screen.send_modify(|screen| screen.print(&buffer[..count]));
                    more += count;
                }
                left = process::anything_left(shell).await;
                screen.send_modify(|screen| screen.ended = Some(Ended::from(status)));
            }
        }
    }
    // Closes the terminal, as closing a window does.
    drop(tty);
    if !ended && timeout(HANG_UP, child.wait()).await.is_err() {
        // The one child that Flab started here, through its handle.
        let _ = child.start_kill();
        let _ = child.wait().await;
    }
    if !left {
        return Vec::new();
    }
    process::still_running(shell).await
}
