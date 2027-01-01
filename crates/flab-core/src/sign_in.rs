//! How a page in the browser gets a key to the API. See `docs/decisions/0027`.
//!
//! A link has a code that works once and expires soon. The page exchanges it for a key of its own.
//! Both are in the database, so any process of this user can make a link, and any other one that
//! serves the same data folder accepts it.
//!
//! The page never sends that key. It first asks whoever has Flab's port to prove that it knows the
//! key too, and then sends a pass, which is made of the key and counts for one `flab serve`.

use jiff::{SignedDuration, Timestamp};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::index::write;
use crate::{Core, Error, Result, secret};

/// Long enough for a browser that still has to start.
pub const LINK_LIFE: SignedDuration = SignedDuration::from_mins(2);
const KEY_LIFE: SignedDuration = SignedDuration::from_hours(30 * 24);

/// Signs in one page, once.
#[derive(Clone, Debug, Serialize)]
pub struct Link {
    pub url: String,
    pub expires: Timestamp,
}

impl Link {
    /// The same link, and the page then goes to this address of its own. It doesn't need the code to
    /// get there: whoever is signed in can open `#<place>` as well.
    #[must_use]
    pub fn at(mut self, place: &str) -> Self {
        self.url.push('/');
        self.url.push_str(place);
        self
    }
}

/// What a page keeps from then on, to ask for Flab and to make its passes.
#[derive(Clone, Debug, Serialize)]
pub struct Key {
    pub key: String,
    pub expires: Timestamp,
}

/// One `flab serve`, from its start to its end.
#[derive(Clone, Debug)]
pub struct ThisServe {
    pub port: u16,
    /// Random, and another one after each start. It isn't a secret.
    pub start: String,
}

impl ThisServe {
    pub fn new(port: u16) -> Result<Self> {
        let start = secret::new()?;
        Ok(Self { port, start })
    }

    /// What the page sends as `Authorization: Bearer <pass>`. Whoever hears one after this `flab
    /// serve` ended can do nothing with it, and the port isn't free any sooner.
    fn pass(&self, key: &str) -> String {
        let port = self.port.to_string();
        secret::sign(key, &["pass of a Flab page", &port, &self.start])
    }
}

/// What a page asks before it sends anything. `asks` is made of the page's secret and `number`, so
/// only who knows the secret can ask, and nobody else learns which one it is.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    /// 64 characters that the page made for this question.
    pub number: String,
    pub asks: String,
}

/// Shows that Flab knows the same secret.
#[derive(Clone, Debug, Serialize)]
pub struct Proof {
    pub start: String,
    pub answer: String,
}

impl Core {
    /// Answers a page that asks whether this is Flab. The secret is its key, or the code of a link
    /// that it hasn't used yet. Gives back nothing if Flab doesn't know it, or if the page is on
    /// another port, because then something in between passed the question on.
    pub fn prove(&self, question: &Question, serve: &ThisServe) -> Result<Option<Proof>> {
        let Question { number, asks } = question;
        if number.len() != 64 || !number.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            let message = "the number of a question has 64 characters from 0 to f";
            return Err(Error::Invalid(message.to_owned()));
        }
        let port = serve.port.to_string();
        let secrets = known(&self.unsynced_index().db, Timestamp::now())?;
        let secret = secrets.iter().find(|secret| {
            secret::same(
                asks,
                &secret::sign(secret, &["is Flab here?", &port, number]),
            )
        });
        Ok(secret.map(|secret| Proof {
            start: serve.start.clone(),
            answer: secret::sign(secret, &["Flab is here", &port, number, &serve.start]),
        }))
    }

    /// The key of the page that sent this, which is its pass or the key itself.
    pub fn page_of(&self, given: &str, serve: &ThisServe) -> Result<Option<String>> {
        let keys = keys(&self.unsynced_index().db, Timestamp::now())?;
        let is_its =
            |key: &String| secret::same(given, key) || secret::same(given, &serve.pass(key));
        Ok(keys.into_iter().find(is_its))
    }

    /// A link to the page that is served on this port.
    pub fn new_link(&self, port: u16) -> Result<Link> {
        let (code, expires) = add_link(&mut self.unsynced_index().db, Timestamp::now())?;
        // Browsers don't send what follows `#`, so the code isn't in a server log or a referrer.
        // The page also has addresses such as `#runs`, which never have a `=`.
        let url = format!("http://localhost:{port}/#sign-in={code}");
        Ok(Link { url, expires })
    }

    /// Exchanges the code of a link for a key.
    pub fn sign_in(&self, code: &str) -> Result<Key> {
        use_link(&mut self.unsynced_index().db, code, Timestamp::now())
    }

    pub fn has_key(&self, key: &str) -> Result<bool> {
        has_key(&self.unsynced_index().db, key, Timestamp::now())
    }
}

fn add_link(db: &mut Connection, now: Timestamp) -> Result<(String, Timestamp)> {
    let (code, expires) = (secret::new()?, now + LINK_LIFE);
    let db = write(db)?;
    forget_expired(&db, now)?;
    let add = "INSERT INTO sign_in_link (code, expires) VALUES (?, ?)";
    db.execute(add, params![code, expires.as_second()])?;
    db.commit()?;
    Ok((code, expires))
}

/// If a link is used twice, one of the two may have stolen it. Nobody can tell which one, so the
/// key that the first one got stops working too.
fn use_link(db: &mut Connection, code: &str, now: Timestamp) -> Result<Key> {
    let db = write(db)?;
    forget_expired(&db, now)?;
    let links: Vec<(String, Option<String>)> = db
        .prepare("SELECT code, key FROM sign_in_link")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let link = links
        .into_iter()
        .find(|(known, _)| secret::same(code, known));
    let result = match link {
        None => {
            let message = "this link has expired or isn't complete. Get a new one with `flab`";
            Err(Error::NotSignedIn(message.to_owned()))
        }
        Some((code, Some(key))) => {
            db.execute("DELETE FROM page_key WHERE key = ?", [key])?;
            db.execute("DELETE FROM sign_in_link WHERE code = ?", [code])?;
            let message = "this link was used before. In case someone else did that, the page that \
                           used it is signed out too. Get a new link with `flab`";
            Err(Error::NotSignedIn(message.to_owned()))
        }
        Some((code, None)) => {
            let (key, expires) = (secret::new()?, now + KEY_LIFE);
            let add = "INSERT INTO page_key (key, expires) VALUES (?, ?)";
            db.execute(add, params![key, expires.as_second()])?;
            let used = "UPDATE sign_in_link SET key = ? WHERE code = ?";
            db.execute(used, [&key, &code])?;
            Ok(Key { key, expires })
        }
    };
    db.commit()?;
    result
}

fn has_key(db: &Connection, key: &str, now: Timestamp) -> Result<bool> {
    let keys = keys(db, now)?;
    Ok(keys.iter().any(|known| secret::same(key, known)))
}

fn keys(db: &Connection, now: Timestamp) -> Result<Vec<String>> {
    texts(db, "SELECT key FROM page_key WHERE expires > ?", now)
}

/// Everything that a page can have.
fn known(db: &Connection, now: Timestamp) -> Result<Vec<String>> {
    let codes = "SELECT code FROM sign_in_link WHERE expires > ?";
    Ok([keys(db, now)?, texts(db, codes, now)?].concat())
}

fn texts(db: &Connection, query: &str, now: Timestamp) -> Result<Vec<String>> {
    let mut query = db.prepare(query)?;
    let texts = query.query_map([now.as_second()], |row| row.get(0))?;
    Ok(texts.collect::<rusqlite::Result<_>>()?)
}

fn forget_expired(db: &Connection, now: Timestamp) -> Result<()> {
    let now = now.as_second();
    db.execute("DELETE FROM sign_in_link WHERE expires <= ?", [now])?;
    db.execute("DELETE FROM page_key WHERE expires <= ?", [now])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Index;

    fn database() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let index = Index::open(&dir.path().join("flab.db")).unwrap();
        (dir, index.db)
    }

    #[test]
    fn a_link_and_a_key_expire() {
        let (_dir, mut db) = database();
        let start = Timestamp::now();
        let (code, expires) = add_link(&mut db, start).unwrap();
        assert_eq!(expires, start + LINK_LIFE);
        let late = use_link(&mut db, &code, expires);
        assert!(late.unwrap_err().to_string().contains("has expired"));

        let (code, expires) = add_link(&mut db, start).unwrap();
        let in_time = expires - SignedDuration::from_secs(1);
        let key = use_link(&mut db, &code, in_time).unwrap();
        assert!(has_key(&db, &key.key, in_time).unwrap());
        let before = key.expires - SignedDuration::from_secs(1);
        assert!(has_key(&db, &key.key, before).unwrap());
        assert!(!has_key(&db, &key.key, key.expires).unwrap());
    }

    #[test]
    fn using_a_link_again_signs_out_only_the_page_that_used_it() {
        let (_dir, mut db) = database();
        let now = Timestamp::now();
        let mut sign_in = || {
            let (code, _) = add_link(&mut db, now).unwrap();
            let key = use_link(&mut db, &code, now).unwrap();
            (code, key.key)
        };
        let (_, other) = sign_in();
        let (code, key) = sign_in();
        for reason in ["was used before", "has expired"] {
            let again = use_link(&mut db, &code, now).unwrap_err().to_string();
            assert!(again.contains(reason), "{again}");
        }
        assert!(!has_key(&db, &key, now).unwrap());
        assert!(has_key(&db, &other, now).unwrap());
    }

    #[test]
    fn a_code_is_not_a_key() {
        let (_dir, mut db) = database();
        let now = Timestamp::now();
        let (code, _) = add_link(&mut db, now).unwrap();
        for wrong in ["", &code[1..], &"0".repeat(64)] {
            assert!(use_link(&mut db, wrong, now).is_err(), "{wrong}");
        }
        assert!(!has_key(&db, &code, now).unwrap());
        let key = use_link(&mut db, &code, now).unwrap().key;
        assert_ne!(key, code);
        for wrong in ["", &code, &key[1..]] {
            assert!(!has_key(&db, wrong, now).unwrap(), "{wrong}");
        }
    }
}
