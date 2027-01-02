//! Whether an engine answers: it is started, opens one session and is ended. The session is deleted
//! again if the engine offers that. Nothing is asked of a model, so a sign-in that has run out shows
//! first in a conversation.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::Duration;

use agent_client_protocol as acp;

use crate::engine::{Asked, Connected, End, Engine, Keep};
use crate::models::Spot;
use crate::record::{Recorder, Stopped};
use crate::rest::Live;
use crate::{Result, at};

const LOG: &str = "engine.log";
/// An engine that answered isn't broken because deleting takes long.
const DELETE: Duration = Duration::from_secs(10);
/// As much of what the engine wrote is kept for the person.
const SAID: usize = 2_000;

/// The engine started and opened a session.
pub struct Answered {
    /// What it says it uses unless somebody chooses another.
    pub model: Option<String>,
    /// It deleted the session again.
    pub deleted: bool,
}

/// The engine didn't answer.
#[derive(Debug)]
pub struct Unanswered {
    pub why: Why,
    /// What Flab and the engine said, without repeated lines. For somebody who looks into it.
    pub details: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Why {
    /// The program couldn't be started.
    NotStarted,
    /// Nothing within the time that it has.
    TimedOut,
    /// It ended, or answered with an error, which is what this says.
    Failed(String),
}

/// Tries the engine that `command` starts, in the empty folder `folder`. The inner error says why
/// it didn't answer. With `keeps`, Flab's data folder, which models it offers and in which mode it
/// begins are kept there, for [`crate::offered`].
pub async fn try_engine(
    command: &[String],
    folder: &Path,
    limit: Duration,
    keeps: Option<&Path>,
) -> Result<std::result::Result<Answered, Unanswered>> {
    let recorder = Recorder::open(folder)?;
    let engine = Engine {
        recorder: &recorder,
        command,
        folder,
        log: LOG.into(),
        forms: false,
        blocks: false,
        keeps: keeps.map(|data| Keep {
            data,
            spot: Some(&Spot::Empty),
            mode_later: false,
        }),
        lists: false,
    };
    let live = Live::default();
    // Nothing is sent to it, so it has nothing to ask.
    let asked = |asked: Asked| {
        asked
            .responder
            .respond_with_error(acp::Error::method_not_found())
    };
    let stop = async {
        tokio::time::sleep(limit).await;
        Stopped::Timeout
    };
    let work = async |engine: Connected<'_>| {
        let session = engine
            .open(None, false, false, None, None)
            .await
            .map_err(acp::Error::from)?;
        let model = session.model();
        let deleted = tokio::time::timeout(DELETE, session.delete()).await;
        Ok(Answered {
            model,
            deleted: deleted.unwrap_or(false),
        })
    };
    let (why, reason) = match engine.hold(&live, &asked, stop, work).await? {
        End::Done(answered) => return Ok(Ok(answered)),
        End::Stopped(_) => {
            let reason = format!("it didn't answer within {} seconds", limit.as_secs());
            (Why::TimedOut, reason)
        }
        End::Failed(reason) => (Why::Failed(reason.clone()), reason),
        End::NotStarted(reason) => (Why::NotStarted, reason),
    };
    let log = folder.join(LOG);
    let said = match fs::read(&log) {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(at(&log)(error)),
    };
    let details = details_of(&reason, &said);
    Ok(Err(Unanswered { why, details }))
}

/// The reason and then what the engine wrote, each line once, and only the end of a long one.
fn details_of(reason: &str, said: &str) -> String {
    let mut seen = HashSet::new();
    let lines = reason.lines().chain(said.lines()).map(str::trim_end);
    let lines = lines.filter(|line| !line.trim().is_empty() && seen.insert(line.trim()));
    let all = lines.collect::<Vec<_>>().join("\n");
    let start = all.len().saturating_sub(SAID);
    let start = (start..all.len()).find(|&at| all.is_char_boundary(at));
    all[start.unwrap_or(all.len())..].to_owned()
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[tokio::test]
    async fn an_engine_that_hangs_or_talks_nonsense_is_ended() {
        for script in [
            "exec sleep 60",
            "echo 'not JSON'; echo '{\"jsonrpc\":\"2.0\",\"id\":9,\"result\":7}'; exec sleep 60",
            "trap '' TERM HUP; exec sleep 60",
        ] {
            let folder = tempfile::tempdir().unwrap();
            let script = format!("echo $$ > pid; {script}");
            let command = ["sh", "-c", &script].map(str::to_owned);
            let start = Instant::now();
            let limit = Duration::from_secs(1);
            let answer = try_engine(&command, folder.path(), limit, None)
                .await
                .unwrap();
            let why = answer.err().expect("it has not answered");
            assert!(!why.details.is_empty() && start.elapsed() < Duration::from_secs(20));
            let pid = fs::read_to_string(folder.path().join("pid")).unwrap();
            assert!(!Path::new("/proc").join(pid.trim()).exists(), "{script}");
        }
    }

    #[test]
    fn a_line_that_repeats_is_told_once() {
        let said = "starting\nnot signed in\n\nnot signed in\n  not signed in\nbye\n";
        let details = details_of("the engine exited", said);
        assert_eq!(details, "the engine exited\nstarting\nnot signed in\nbye");
        let long = details_of("é", &"é".repeat(5_000));
        assert!(long.len() <= SAID && long.ends_with('é'));
    }
}
