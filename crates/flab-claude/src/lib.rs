//! Claude Code over ACP: ACP on stdin and stdout, and on the other side the installed `claude`
//! with its stream of JSON lines. See `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.
//!
//! It runs one child, the `claude` that it started, and ends only that one.

mod adapter;
mod agents;
mod ask;
mod claude;
mod lines;
mod mcp;
mod options;
mod program;
mod repository;
mod tally;
mod tools;

use std::ffi::{OsStr, OsString};
use std::process::ExitStatus;
use std::time::Duration;

use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdout};
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::Instant;

use adapter::{Adapter, Start, TRIED};
pub use adapter::{
    CONTEXT_FOLLOWS, CONTEXT_MARK, CONTEXT_OF_SESSION, FORK, LIMIT, MAY_ASK_NOTHING, OWN_MODE,
    POINT, STEER, STEERED, STOP_AGENT,
};
use claude::{Claude, LEFT};
pub use claude::{NESTED, SET_FOR_IT};
use lines::{Line, Lines};
pub use mcp::Writing;
pub use options::usual_modes;
pub use program::{Said, ask_about_itself};
pub use repository::{FILES as REPOSITORY_FILES, Kind, Starts, starts, starts_in};
pub use tally::{file_of as tally_file, is_sum as is_tally};

/// The longest line that the runner sends. A message can carry cards.
const LINE: usize = 64 << 20;
/// What Flab says about an installed `claude` before somebody uses it.
#[derive(Debug, serde::Serialize)]
pub struct About {
    pub version: Option<String>,
    /// Those that the adapter was tried with.
    pub tried: &'static [&'static str],
    /// Missing if it didn't say.
    pub signed_in: Option<bool>,
}

/// Asks it for its version and whether it is signed in, which sends nothing to a model.
pub async fn about(program: &OsStr, folder: &std::path::Path) -> About {
    let version = claude::version(program, folder);
    let signed_in = claude::signed_in(program, folder);
    let (version, signed_in) = tokio::join!(version, signed_in);
    About {
        version,
        tried: &TRIED,
        signed_in,
    }
}

/// How long `claude` has to answer for the first time.
const HELLO: Duration = Duration::from_secs(60);
/// How long to read on after `claude` ended. What it started may hold the pipe open.
const DRAIN: Duration = Duration::from_millis(500);

/// What can happen next.
enum Event {
    Client(Option<Line>),
    Claude(Option<Line>),
    Exited(Option<ExitStatus>),
    Silent,
    Wake,
}

/// Serves one client until it closes the connection, which is a success, or `claude` can't be used
/// any more, which isn't.
///
/// Reading stdin can't be given up, so the caller ends the process after this.
pub async fn run(program: OsString, writing: Writing) -> anyhow::Result<bool> {
    let mut client = Lines::new(BufReader::new(tokio::io::stdin()), LINE);
    let mut out = tokio::io::stdout();
    let mut adapter = Adapter::new(writing);
    let mut claude: Option<Claude> = None;
    let mut start: Option<Start> = None;
    let mut deadline = Instant::now();

    let broken: Option<String> = loop {
        // A client that doesn't read any more is gone, and `claude` still has to end.
        if send(
            &mut adapter,
            claude.as_ref().map(|claude| &claude.input),
            &mut out,
        )
        .await
        .is_err()
        {
            break None;
        }
        let wake = adapter.wake_at().map(Instant::from_std);
        let event = {
            let (lines, child) = claude.as_mut().map(Claude::parts).unzip();
            tokio::select! {
                line = client.next() => Event::Client(line?),
                line = next(lines) => Event::Claude(line),
                status = exit(child) => Event::Exited(status),
                () = tokio::time::sleep_until(deadline), if adapter.is_opening() => Event::Silent,
                () = tokio::time::sleep_until(wake.unwrap_or(deadline)), if wake.is_some() => {
                    Event::Wake
                }
            }
        };
        let has_ended = matches!(event, Event::Claude(None) | Event::Exited(_));
        let mut broken = match event {
            Event::Client(None) => break None,
            Event::Client(Some(line)) => {
                let outcome = adapter.client_line(&line);
                match outcome.start {
                    Some(new) => {
                        // Whoever began this was told before. This is what is there now.
                        for one in starts_in(&new.folder) {
                            let one = serde_json::to_string(&one).unwrap_or_default();
                            eprintln!("flab claude-acp: starts or uses without asking: {one}");
                        }
                        let started = spawn(&program, &new);
                        let why = match started {
                            Ok(started) => {
                                claude = Some(started);
                                deadline = Instant::now() + HELLO;
                                None
                            }
                            Err(error) => {
                                let program = program.to_string_lossy();
                                Some(format!("could not start {program}: {error}"))
                            }
                        };
                        start = Some(new);
                        why
                    }
                    None => outcome.broken,
                }
            }
            Event::Claude(Some(line)) => adapter.claude_line(line).broken,
            Event::Claude(None) => Some(said(match claude.take() {
                Some(claude) => claude.end().await,
                None => None,
            })),
            Event::Exited(status) => {
                let lines = claude.as_mut().map(|claude| &mut claude.lines);
                let why = ended(&mut adapter, lines, status).await;
                claude = None;
                if status.is_none_or(|status| !status.success()) {
                    eprintln!("flab claude-acp: Claude Code ended by itself. {LEFT}");
                }
                Some(why)
            }
            Event::Wake => {
                adapter.woke();
                None
            }
            Event::Silent => {
                let seconds = HELLO.as_secs();
                Some(format!("Claude Code didn't answer within {seconds} s"))
            }
        };
        // As root, or in a version without this option, it ends at once. Then it starts in the mode
        // that it takes by itself.
        if has_ended
            && let Some(start) = start.as_mut().filter(|start| start.may_ask_nothing)
            && adapter.starts_as_ever()
        {
            let why = broken.take().unwrap_or_default();
            eprintln!("flab claude-acp: {why}. It starts again, without {MAY_BYPASS}");
            start.may_ask_nothing = false;
            match spawn(&program, start) {
                Ok(started) => {
                    claude = Some(started);
                    deadline = Instant::now() + HELLO;
                }
                Err(error) => {
                    let program = program.to_string_lossy();
                    broken = Some(format!("could not start {program}: {error}"));
                }
            }
        }
        if broken.is_some() {
            break broken;
        }
    };

    if let Some(mut why) = broken.clone() {
        let opening = adapter.is_opening();
        send(
            &mut adapter,
            claude.as_ref().map(|claude| &claude.input),
            &mut out,
        )
        .await?;
        if let Some(claude) = claude.take() {
            claude.end().await;
        }
        // Another version may speak in another way, so say which one it is.
        if opening && let Some(start) = &start {
            let version = match adapter.version.clone() {
                Some(version) => Some(version),
                None => claude::version(&program, &start.folder).await,
            };
            let version = version.unwrap_or_else(|| "unknown".into());
            if !TRIED.contains(&version.as_str()) {
                let tried = TRIED.join(", ");
                why = format!(
                    "{why}. This is Claude Code {version}, and Flab's adapter was tried with {tried}"
                );
            }
        }
        eprintln!("flab claude-acp: {why}");
        adapter.fail(&why);
        send(&mut adapter, None, &mut out).await?;
        if opening {
            // The runner takes a session for lost only while the connection is open, so it
            // closes first.
            while client.next().await?.is_some() {}
        }
        // After a turn it has the words either way, as the turn's error or as why it ended.
    }
    if let Some(claude) = claude.take() {
        // A run that is cancelled or out of time only closes the connection.
        adapter.cancel();
        let _ = send(&mut adapter, Some(&claude.input), &mut out).await;
        claude.end().await;
    }
    adapter.summary();
    Ok(broken.is_none())
}

/// With this, `claude` takes the mode that asks nothing when it is told to, and begins as without it.
/// See `docs/experiments/0172-full-access-without-beginning-in-it.md`.
const MAY_BYPASS: &str = "--allow-dangerously-skip-permissions";

fn spawn(program: &OsStr, start: &Start) -> std::io::Result<Claude> {
    let id = if start.resume {
        "--resume"
    } else {
        "--session-id"
    };
    let mut args = vec![
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--forward-subagent-text",
        "--permission-prompt-tool",
        "stdio",
    ];
    match &start.copy {
        // `claude` keeps such a session only once a message went into it.
        Some(copy) => {
            args.extend(["--resume", &copy.session, "--fork-session"]);
            if let Some(at) = &copy.at {
                args.extend(["--resume-session-at", at]);
            }
            args.extend(["--session-id", &start.session]);
        }
        None => args.extend([id, &start.session]),
    }
    if start.may_ask_nothing {
        args.push(MAY_BYPASS);
    }
    Claude::start(program, &args, &start.folder)
}

/// The client hears first that a message doesn't wait here any more, and then `claude` gets it. If
/// this ends in between, a message can be taken for one that may have arrived, but never one that
/// arrived for one that wasn't sent. `claude` gets nothing that the client wasn't told of.
async fn send(
    adapter: &mut Adapter,
    claude: Option<&UnboundedSender<String>>,
    out: &mut (impl AsyncWrite + Unpin),
) -> std::io::Result<()> {
    let line = |message: &Value| format!("{message}\n");
    let to_claude = std::mem::take(&mut adapter.to_claude);
    for message in adapter.to_client.drain(..) {
        out.write_all(line(&message).as_bytes()).await?;
    }
    out.flush().await?;
    for message in to_claude {
        if let Some(claude) = claude {
            // It fails only if `claude` is gone, which is heard elsewhere.
            let _ = claude.send(line(&message));
        }
    }
    Ok(())
}

/// Nothing at the end of its output. Waits for ever without a `claude`.
async fn next(lines: Option<&mut Lines<BufReader<ChildStdout>>>) -> Option<Line> {
    match lines {
        Some(lines) => lines.next().await.ok().flatten(),
        None => std::future::pending().await,
    }
}

/// Why a `claude` that ended can't be used. Its end can be noticed before its last lines are read,
/// and the first reason that those give counts more than how it ended.
async fn ended(
    adapter: &mut Adapter,
    lines: Option<&mut Lines<impl AsyncBufRead + Unpin>>,
    status: Option<ExitStatus>,
) -> String {
    let mut why = None;
    if let Some(lines) = lines {
        // One limit for all of it, because something may go on writing.
        let rest = async {
            while why.is_none()
                && let Ok(Some(line)) = lines.next().await
            {
                why = adapter.claude_line(line).broken;
            }
        };
        let _ = tokio::time::timeout(DRAIN, rest).await;
    }
    why.unwrap_or_else(|| said(status))
}

async fn exit(child: Option<&mut Child>) -> Option<ExitStatus> {
    match child {
        Some(child) => child.wait().await.ok(),
        None => std::future::pending().await,
    }
}

fn said(status: Option<ExitStatus>) -> String {
    let status = status.map(|status| format!(" ({status})"));
    format!("Claude Code ended{}", status.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};
    use std::os::unix::process::ExitStatusExt;
    use std::pin::Pin;
    use std::task::{Context, Poll};

    use serde_json::json;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    use super::*;

    /// The runner's end of the pipe. It looks at what `claude` got while it is written to.
    struct Client {
        gone: bool,
        claude: UnboundedReceiver<String>,
    }

    impl AsyncWrite for Client {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<std::io::Result<usize>> {
            assert!(self.claude.try_recv().is_err(), "claude got it first");
            Poll::Ready(if self.gone {
                Err(Error::from(ErrorKind::BrokenPipe))
            } else {
                Ok(bytes.len())
            })
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn what_claude_said_last_is_the_reason_also_when_its_end_was_noticed_first() {
        let status = Some(ExitStatus::from_raw(1 << 8));
        let fails = |why: &str| {
            json!({"type": "result", "subtype": "error_during_execution", "is_error": true,
                "errors": [why]})
        };
        let other = json!({"type": "keep_alive"});
        for (unread, why) in [
            (
                format!("{other}\n{}\n{}\n", fails("It's gone"), fails("Later")),
                "Claude Code didn't start: It's gone",
            ),
            (
                format!("{other}\nnot JSON\nhalf"),
                "Claude Code ended (exit status: 1)",
            ),
        ] {
            let mut adapter = Adapter::default();
            let new = json!({"id": 1, "method": "session/new", "params": {"cwd": "/"}});
            adapter.client_line(&Line::Whole(new.to_string().into_bytes()));
            // Nothing of it was read yet, as when the end is the first that is noticed.
            let mut lines = Lines::new(unread.as_bytes(), LINE);
            assert_eq!(ended(&mut adapter, Some(&mut lines), status).await, why);
        }
    }

    #[tokio::test]
    async fn claude_gets_nothing_that_the_runner_was_not_told_of() {
        for gone in [false, true] {
            let mut adapter = Adapter::default();
            adapter.to_claude.push(json!("the message"));
            adapter.to_client.push(json!("it waits no more"));
            let (input, claude) = unbounded_channel();
            let mut client = Client { gone, claude };
            let sent = send(&mut adapter, Some(&input), &mut client).await;
            assert_eq!(sent.is_err(), gone);
            assert_eq!(client.claude.try_recv().is_err(), gone);
            // Nor later.
            client.gone = false;
            send(&mut adapter, Some(&input), &mut client).await.unwrap();
            assert!(client.claude.try_recv().is_err());
        }
    }
}
