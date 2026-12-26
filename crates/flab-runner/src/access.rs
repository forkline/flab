//! What lets the agent of one turn of a run use Flab, and the engine of a conversation. See
//! `docs/decisions/0031` and `0057`.
//!
//! The runner makes a key for each turn and hands it to the engine. The run folder only gets a hash of
//! it, in `agent.json`, so nobody can get the key from there. It stops working at the end of the turn,
//! and also if the runner dies, because then nobody holds the run's lock.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::asker::Turn;
use crate::{Error, Result, at, record};

const FILE: &str = "agent.json";
/// The variable that has the key, for the server that the engine starts.
pub const KEY: &str = "FLAB_AGENT_KEY";
/// The variable that says where that server notes that the engine listed its operations.
pub const NOTE: &str = "FLAB_AGENT_NOTE";
/// How often the runner looks for that note.
const LOOK: Duration = Duration::from_millis(50);

/// How an engine starts the server with Flab's operations. It has to be a program that speaks MCP on
/// stdin and stdout.
#[derive(Debug, Clone)]
pub struct Server {
    /// A full path, and its arguments.
    pub command: Vec<String>,
    /// Besides the key. Not everything that starts a server passes its own variables on.
    pub env: Vec<(String, String)>,
}

/// The access of the current turn. It ends when this is dropped.
pub struct Access {
    pub server: Server,
    pub key: String,
    file: PathBuf,
    /// Its name comes from the key, so each engine process has its own.
    pub note: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Granted {
    key_sha256: String,
    #[serde(flatten)]
    turn: Turn,
}

#[derive(Serialize, Deserialize)]
struct Talking {
    key_sha256: String,
    conversation: String,
    /// The engine is told that it can write `flab` blocks, and gets the operation that says how.
    #[serde(default)]
    blocks: bool,
}

/// Ends the access that a runner left when it died. Its engine may still be there, and its key would
/// work again as soon as someone else holds the lock.
pub fn revoke(run_dir: &Path) -> Result<()> {
    let path = run_dir.join(FILE);
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(&path)(error)),
        _ => Ok(()),
    }
}

impl Access {
    pub fn grant(run_dir: &Path, server: Server, turn: Turn) -> Result<Self> {
        // It starts with the run, so that whoever checks it knows where to look.
        let key = new_key(&turn.run)?;
        let granted = Granted {
            key_sha256: hash(&key),
            turn,
        };
        Self::keep(run_dir, server, key, &granted)
    }

    /// For the engine of a conversation, as long as its process lasts.
    pub fn grant_talk(
        dir: &Path,
        server: Server,
        conversation: &str,
        blocks: bool,
    ) -> Result<Self> {
        let key = new_key(conversation)?;
        let granted = Talking {
            key_sha256: hash(&key),
            conversation: conversation.to_owned(),
            blocks,
        };
        Self::keep(dir, server, key, &granted)
    }

    fn keep(dir: &Path, server: Server, key: String, granted: &impl Serialize) -> Result<Self> {
        let json = serde_json::to_vec_pretty(granted).expect("it is valid JSON");
        let file = dir.join(FILE);
        record::write_whole(&file, &json)?;
        let note = dir.join(format!("listed-{}", &hash(&key)[..16]));
        Ok(Self {
            server,
            key,
            file,
            note,
        })
    }
}

fn new_key(of: &str) -> Result<String> {
    let mut secret = [0; 32];
    getrandom::fill(&mut secret)
        .map_err(|error| Error::Invalid(format!("no random numbers: {error}")))?;
    Ok(format!("{of}.{}", hex(&secret)))
}

impl Drop for Access {
    fn drop(&mut self) {
        // If this fails, the lock still ends it together with the runner.
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_file(&self.note);
    }
}

impl Access {
    /// Whether the engine has listed the operations.
    pub fn is_listed(&self) -> bool {
        fs::read_to_string(&self.note).is_ok_and(|note| note == listed_mark(&self.key))
    }

    /// Waits for that, for as long as it takes.
    pub async fn listed(&self) {
        while !self.is_listed() {
            tokio::time::sleep(LOOK).await;
        }
    }
}

/// Notes that the engine listed the operations. Only who has the key can write what counts: the
/// run folder has another hash of it, from which this one can't be made.
pub fn say_listed(note: &Path, key: &str) -> Result<()> {
    record::write_whole(note, listed_mark(key).as_bytes())
}

fn listed_mark(key: &str) -> String {
    hash(&format!("listed:{key}"))
}

/// The run that a key says it is for. It isn't checked yet.
pub fn claimed_run(key: &str) -> Option<&str> {
    let (run, secret) = key.split_once('.')?;
    (secret.len() == 64).then_some(run)
}

/// What the engine of a conversation was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given {
    /// It is told that it can write `flab` blocks.
    pub blocks: bool,
}

/// What this key gives, if it was made for the engine of this conversation and that one is still
/// there.
pub fn talk_of(dir: &Path, key: &str) -> Result<Option<Given>> {
    let path = dir.join(FILE);
    let json = match fs::read(&path) {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(at(&path)(error)),
    };
    // A run's file says nothing about a conversation.
    let Ok(granted) = serde_json::from_slice::<Talking>(&json) else {
        return Ok(None);
    };
    let is_its = claimed_run(key) == Some(granted.conversation.as_str());
    let valid = is_its && granted.key_sha256 == hash(key) && record::is_locked(dir)?;
    let blocks = granted.blocks;
    Ok(valid.then_some(Given { blocks }))
}

/// The turn that this key was made for, if that turn is still going on.
pub fn turn_of(run_dir: &Path, key: &str) -> Result<Option<Turn>> {
    let path = run_dir.join(FILE);
    let json = match fs::read(&path) {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(at(&path)(error)),
    };
    let granted: Granted = serde_json::from_slice(&json)
        .map_err(|error| Error::Invalid(format!("{}: {error}", path.display())))?;
    // Comparing hashes takes a different time, but tells nothing about the key.
    let valid = granted.key_sha256 == hash(key) && record::is_locked(run_dir)?;
    Ok(valid.then_some(granted.turn))
}

fn hash(key: &str) -> String {
    hex(&Sha256::digest(key))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Recorder;

    #[test]
    fn the_key_of_a_conversation_is_only_for_that_one_and_only_while_it_lasts() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let runner = Recorder::open(dir).unwrap();
        let server = Server {
            command: Vec::new(),
            env: Vec::new(),
        };
        let access = Access::grant_talk(dir, server, "abc", true).unwrap();
        let key = access.key.clone();
        assert_eq!(talk_of(dir, &key).unwrap(), Some(Given { blocks: true }));
        let other = key.replacen("abc", "abd", 1);
        for wrong in ["", "abc.", &other, &format!("{key}0")] {
            assert_eq!(talk_of(dir, wrong).unwrap(), None, "{wrong}");
        }
        // It opens nothing of a run.
        assert!(turn_of(dir, &key).is_err());
        drop(runner);
        assert_eq!(talk_of(dir, &key).unwrap(), None);
        let _runner = Recorder::open(dir).unwrap();
        drop(access);
        assert_eq!(talk_of(dir, &key).unwrap(), None);
    }

    #[test]
    fn only_the_key_of_this_engine_says_that_it_listed_the_operations() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let grant = |attempt| {
            let server = Server {
                command: Vec::new(),
                env: Vec::new(),
            };
            let turn = Turn {
                run: "abc".into(),
                attempt,
                stage: "build".into(),
                visit: 1,
            };
            Access::grant(dir, server, turn).unwrap()
        };
        let old = grant(1);
        let new = grant(2);
        assert!(!new.is_listed());
        // Neither an older engine, nor what the folder says about the key.
        say_listed(&old.note, &old.key).unwrap();
        assert!(old.is_listed() && !new.is_listed());
        for wrong in [&old.key, &hash(&new.key)] {
            say_listed(&new.note, wrong).unwrap();
            assert!(!new.is_listed(), "{wrong}");
        }
        say_listed(&new.note, &new.key).unwrap();
        assert!(new.is_listed());
        let note = new.note.clone();
        drop(new);
        assert!(!note.exists());
    }

    #[test]
    fn a_key_works_only_for_its_turn_and_while_a_runner_works() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let runner = Recorder::open(dir).unwrap();
        let grant = |attempt| {
            let server = Server {
                command: Vec::new(),
                env: Vec::new(),
            };
            let turn = Turn {
                run: "abc".into(),
                stage: "build".into(),
                visit: 1,
                attempt,
            };
            Access::grant(dir, server, turn).unwrap()
        };
        let first = grant(1);
        assert_eq!(claimed_run(&first.key), Some("abc"));
        assert_eq!(turn_of(dir, &first.key).unwrap().unwrap().attempt, 1);
        let file = fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(
            !file.contains(first.key.split_once('.').unwrap().1),
            "{file}"
        );
        for wrong in ["", "abc.", &first.key[1..], &format!("{}0", first.key)] {
            assert_eq!(turn_of(dir, wrong).unwrap(), None, "{wrong}");
        }

        let second = grant(2);
        assert_eq!(turn_of(dir, &first.key).unwrap(), None);
        let turn = turn_of(dir, &second.key).unwrap();
        assert_eq!(turn.unwrap().attempt, 2);
        // The runner dies, and another one takes over.
        drop(runner);
        assert_eq!(turn_of(dir, &second.key).unwrap(), None);
        let _runner = Recorder::open(dir).unwrap();
        revoke(dir).unwrap();
        assert_eq!(turn_of(dir, &second.key).unwrap(), None);
        revoke(dir).unwrap();

        let third = grant(3);
        let key = third.key.clone();
        assert!(turn_of(dir, &key).unwrap().is_some());
        drop(third);
        assert_eq!(turn_of(dir, &key).unwrap(), None);
        assert!(!dir.join(FILE).exists());
    }
}
