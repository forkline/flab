//! Whether an engine answers: it is started, opens one session and is ended. The session is deleted
//! again if the engine offers that. Nothing is asked of a model, so a sign-in that has run out shows
//! first in a conversation.

use std::fs;
use std::path::Path;
use std::time::Duration;

use agent_client_protocol as acp;

use crate::engine::{Asked, Connected, End, Engine};
use crate::record::{Recorder, Stopped};
use crate::rest::Live;
use crate::{Result, at};

const LOG: &str = "engine.log";
/// An engine that answered isn't broken because deleting takes long.
const DELETE: Duration = Duration::from_secs(10);
/// As much of what the engine wrote is kept for the person.
const SAID: usize = 600;

/// The engine started and opened a session.
pub struct Answered {
    /// What it says it uses unless somebody chooses another.
    pub model: Option<String>,
    /// It deleted the session again.
    pub deleted: bool,
}

/// Tries the engine that `command` starts, in the empty folder `folder`. The inner error says why
/// it didn't answer, for a person.
pub async fn try_engine(
    command: &[String],
    folder: &Path,
    limit: Duration,
) -> Result<std::result::Result<Answered, String>> {
    let recorder = Recorder::open(folder)?;
    let engine = Engine {
        recorder: &recorder,
        command,
        folder,
        log: LOG.into(),
        forms: false,
        blocks: false,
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
        let session = engine.open(None, None).await.map_err(acp::Error::from)?;
        let model = session.model();
        let deleted = tokio::time::timeout(DELETE, session.delete()).await;
        Ok(Answered {
            model,
            deleted: deleted.unwrap_or(false),
        })
    };
    Ok(match engine.hold(&live, &asked, stop, work).await? {
        End::Done(answered) => Ok(answered),
        End::Stopped(_) => Err(format!(
            "it didn't answer within {} seconds",
            limit.as_secs()
        )),
        End::Failed(reason) | End::NotStarted(reason) => {
            let log = folder.join(LOG);
            let said = match fs::read(&log) {
                Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(error) => return Err(at(&log)(error)),
            };
            let said = said.trim();
            let start = said.len().saturating_sub(SAID);
            let start = (start..said.len())
                .find(|&at| said.is_char_boundary(at))
                .unwrap_or(said.len());
            if said.is_empty() {
                Err(reason)
            } else {
                Err(format!("{reason}. It said: {}", &said[start..]))
            }
        }
    })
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
            let answer = try_engine(&command, folder.path(), limit).await.unwrap();
            let why = answer.err().expect("it has not answered");
            assert!(!why.is_empty() && start.elapsed() < Duration::from_secs(20));
            let pid = fs::read_to_string(folder.path().join("pid")).unwrap();
            assert!(!Path::new("/proc").join(pid.trim()).exists(), "{script}");
        }
    }
}
