//! The entries of conversations, kept so that a page of a long one is there at once.
//!
//! They come from [`flab_runner::talk::Entries`], which makes them from the files of a conversation.
//! They have a database of their own, `entries.db`, because it is written many times a second while
//! somebody follows an answer. Nothing waits for the device there: what a power cut takes away is
//! read again. Without the file, Flab makes a new one with the same entries.

use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{Duration, Instant};

use flab_runner::talk::{self, MAIN, Step};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::at;
use crate::index::{to_json, write};
use crate::search::Text;
use crate::{Error, Result};

/// Goes up when entries are made in another way or kept in other tables. Then all are made again.
const VERSION: usize = 2;
const TABLES: &str = "
    CREATE TABLE conversation (
        id TEXT PRIMARY KEY,
        -- The number of the file that was read, which is another one if somebody replaced it.
        file INTEGER NOT NULL,
        -- What made the entries, to go on from there.
        maker TEXT NOT NULL
    ) STRICT;
    -- An entry without the text that can grow.
    CREATE TABLE entry (
        conversation TEXT NOT NULL,
        n INTEGER NOT NULL,
        agent TEXT NOT NULL,
        -- How much of the record was read when it last changed.
        changed INTEGER NOT NULL,
        json TEXT NOT NULL,
        PRIMARY KEY (conversation, n)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX entry_agent ON entry (conversation, agent, n);
    CREATE INDEX entry_changed ON entry (conversation, changed);
    -- The parts of a text that grows. `start` counts bytes.
    CREATE TABLE piece (
        conversation TEXT NOT NULL,
        n INTEGER NOT NULL,
        start INTEGER NOT NULL,
        text TEXT NOT NULL,
        PRIMARY KEY (conversation, n, start)
    ) STRICT, WITHOUT ROWID;
";
/// How much of a record is read in one go, in bytes. Others wait for as long as that takes.
const BATCH: u64 = 8 * 1024 * 1024;
/// How many new entries are sent at once to someone who follows. The next ones come right after.
const NEW_AT_ONCE: usize = 200;
/// More texts than this don't grow at once. Those of others are sent whole.
const MOST_GROWING: usize = 50;
/// What the entry of a text says that doesn't grow any more.
const CUT: &str = r#""cut":true"#;

pub struct Entries {
    db: Connection,
}

/// Which entries to read.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryFilter {
    /// Only those before this number.
    pub before: Option<u64>,
    /// How many at most.
    pub limit: Option<usize>,
    /// What is new since this. It is the `end` of an earlier answer.
    pub since: Option<String>,
    /// The id of an agent, or `all`. By default the main one.
    pub agent: Option<String>,
}

/// Some entries, in their order.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Page {
    pub entries: Vec<Map<String, Value>>,
    /// There are older ones.
    pub more: bool,
    /// How far the record went. Following goes on from here.
    pub end: String,
}

/// What is new since an earlier look.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct News {
    pub parts: Vec<Part>,
    /// There is more, so ask again at once.
    pub more: bool,
    pub end: String,
    /// Something works, so it can grow at any moment. Until it doesn't, Flab says when it did, to
    /// whoever asks again before 10 seconds are over.
    pub working: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Part {
    /// Text at the end of an entry.
    Add { entry: u64, add: String },
    /// A new entry, or all of one that changed. Its number says which.
    Entry(Map<String, Value>),
}

/// What somebody who follows has seen, as text such as `1.81234.412.408:77`: the version, how much
/// of the record, the last entry, and how long the texts were that could still grow.
#[derive(Debug, PartialEq)]
struct Seen {
    read: u64,
    last: u64,
    growing: Vec<(u64, u64)>,
}

impl Seen {
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let mut number = || parts.next()?.parse::<u64>().ok();
        if number()? != VERSION as u64 {
            return None;
        }
        let (read, last) = (number()?, number()?);
        let growing = parts.map(|part| {
            let (entry, length) = part.split_once(':')?;
            Some((entry.parse().ok()?, length.parse().ok()?))
        });
        Some(Self {
            read,
            last,
            growing: growing.collect::<Option<_>>()?,
        })
    }

    fn text(&self) -> String {
        let growing = self.growing.iter();
        let growing: String = growing
            .map(|(n, length)| format!(".{n}:{length}"))
            .collect();
        format!("{VERSION}.{}.{}{growing}", self.read, self.last)
    }
}

impl Entries {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        // Others can read while one writes, and a commit doesn't wait for the device.
        db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        // What somebody deletes is really gone.
        db.pragma_update(None, "secure_delete", true)?;
        let version = |db: &Connection| -> rusqlite::Result<usize> {
            db.query_row("PRAGMA user_version", [], |row| row.get(0))
        };
        if version(&db)? != VERSION {
            let index = write(&mut db)?;
            // Another process may have been faster.
            if version(&index)? != VERSION {
                for table in ["conversation", "entry", "piece"] {
                    index.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))?;
                }
                index.execute_batch(TABLES)?;
                index.pragma_update(None, "user_version", VERSION)?;
            }
            index.commit()?;
        }
        Ok(Self { db })
    }

    /// The last `limit` entries before `before`, or of all.
    pub fn page(
        &mut self,
        dir: &Path,
        id: &str,
        filter: &EntryFilter,
        limit: usize,
    ) -> Result<Page> {
        let maker = self.sync(dir, id)?;
        let agent = agent_of(filter);
        let before = filter.before.unwrap_or(u64::MAX >> 1);
        let mut query = self.db.prepare_cached(
            "SELECT n, json FROM entry
             WHERE conversation = ?1 AND n < ?2 AND (?3 IS NULL OR agent = ?3)
             ORDER BY n DESC LIMIT ?4",
        )?;
        let rows = query.query_map(params![id, before, agent, limit + 1], row)?;
        let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        rows.reverse();
        Ok(Page {
            entries: self.with_texts(id, rows)?,
            more,
            end: seen(&maker, agent, maker.count).text(),
        })
    }

    /// The text of the first or last entry of the main agent of this type, with its number. `after`
    /// keeps to what came after that entry and before the next message.
    pub fn main_text(
        &mut self,
        dir: &Path,
        id: &str,
        kind: &str,
        after: Option<u64>,
        last: bool,
    ) -> Result<Option<(u64, String)>> {
        self.sync(dir, id)?;
        let after = after.unwrap_or(0);
        let order = if last { "DESC" } else { "ASC" };
        let query = format!(
            "SELECT n, json FROM entry
             WHERE conversation = ?1 AND agent = 'main' AND n > ?2
                 AND json_extract(json, '$.type') = ?3
                 AND (?2 = 0 OR n < coalesce((SELECT min(n) FROM entry
                     WHERE conversation = ?1 AND agent = 'main' AND n > ?2
                         AND json_extract(json, '$.type') = 'message'), 9223372036854775807))
             ORDER BY n {order} LIMIT 1"
        );
        let found = self
            .db
            .prepare_cached(&query)?
            .query_map(params![id, after, kind], row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let entries = self.with_texts(id, found)?;
        Ok(entries.into_iter().next().and_then(|entry| {
            let n = entry.get("n")?.as_u64()?;
            Some((n, entry.get("text")?.as_str()?.to_owned()))
        }))
    }

    /// The number of the entry of this message.
    pub fn message(&mut self, dir: &Path, id: &str, message: &str) -> Result<Option<u64>> {
        self.sync(dir, id)?;
        let query = "SELECT n FROM entry
             WHERE conversation = ?1 AND agent = 'main' AND json_extract(json, '$.type') = 'message'
                 AND json_extract(json, '$.id') = ?2";
        let found = self
            .db
            .prepare_cached(query)?
            .query_map(params![id, message], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<u64>>>()?;
        Ok(found.into_iter().next())
    }

    /// What is new for somebody who has seen this much.
    pub fn since(
        &mut self,
        dir: &Path,
        id: &str,
        filter: &EntryFilter,
        since: &str,
    ) -> Result<News> {
        let maker = self.sync(dir, id)?;
        let agent = agent_of(filter);
        let before = Seen::parse(since).filter(|seen| seen.read <= maker.read);
        let before = before.ok_or_else(|| {
            let message =
                "Flab doesn't know this place in the conversation. Read the entries again";
            Error::Conflict(message.to_owned())
        })?;
        if before.read == maker.read && before.last == maker.count {
            return Ok(News {
                parts: Vec::new(),
                more: false,
                end: since.to_owned(),
                working: false,
            });
        }

        let mut query = self.db.prepare_cached(
            "SELECT n, json FROM entry
             WHERE conversation = ?1 AND changed > ?2 AND n <= ?3 AND (?4 IS NULL OR agent = ?4)
             ORDER BY n",
        )?;
        let changed = query.query_map(params![id, before.read, before.last, agent], row)?;
        let changed = changed.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut query = self.db.prepare_cached(
            "SELECT n, json FROM entry
             WHERE conversation = ?1 AND n > ?2 AND (?3 IS NULL OR agent = ?3)
             ORDER BY n LIMIT ?4",
        )?;
        let new = query.query_map(params![id, before.last, agent, NEW_AT_ONCE + 1], row)?;
        let mut new = new.collect::<rusqlite::Result<Vec<_>>>()?;
        let more = new.len() > NEW_AT_ONCE;
        new.truncate(NEW_AT_ONCE);
        let last = match new.last() {
            Some((n, _)) if more => *n,
            _ => maker.count,
        };

        let mut parts = Vec::new();
        for (n, json) in changed {
            let known = before.growing.iter().find(|(entry, _)| *entry == n);
            let known = known.filter(|_| !json.contains(CUT));
            let add = known.map(|(_, length)| self.text_after(id, n, *length));
            match add.transpose()?.flatten() {
                Some(add) => parts.push(Part::Add { entry: n, add }),
                None => {
                    let whole = self.with_texts(id, vec![(n, json)])?;
                    parts.extend(whole.into_iter().map(Part::Entry));
                }
            }
        }
        parts.extend(self.with_texts(id, new)?.into_iter().map(Part::Entry));
        Ok(News {
            parts,
            more,
            end: seen(&maker, agent, last).text(),
            working: false,
        })
    }

    /// How many messages of the person, answers, and entries in all there are.
    pub(crate) fn counts(&mut self, dir: &Path, id: &str) -> Result<(u64, u64, u64)> {
        self.sync(dir, id)?;
        let query = "SELECT count(*) FILTER (WHERE json_extract(json, '$.type') = 'message'),
                 count(*) FILTER (WHERE json_extract(json, '$.type') = 'answer'), count(*)
             FROM entry WHERE conversation = ?";
        let mut query = self.db.prepare_cached(query)?;
        let counts = query.query_row([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(counts)
    }

    /// What the person wrote and engines answered, in the entries that are new or changed since
    /// so much of the record was read. Returns how much is read now.
    pub(crate) fn texts(&mut self, dir: &Path, id: &str, after: u64) -> Result<(u64, Vec<Text>)> {
        let maker = self.sync(dir, id)?;
        let query = "SELECT n, json FROM entry
             WHERE conversation = ?1 AND changed > ?2
                 AND json_extract(json, '$.type') IN ('message', 'answer')
             ORDER BY n";
        let mut query = self.db.prepare_cached(query)?;
        let rows = query.query_map(params![id, after], row)?;
        let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        let entries = self.with_texts(id, rows)?;
        let texts = entries.into_iter().filter_map(|entry| {
            let field = |name| Some(entry.get(name)?.as_str()?.to_owned());
            Some(Text {
                n: entry.get("n")?.as_u64()?,
                agent: field("agent")?,
                kind: field("type")?,
                text: field("text")?,
            })
        });
        Ok((maker.read, texts.collect()))
    }

    /// The number of the entry where an agent below the main one began.
    pub(crate) fn agent_began(&mut self, dir: &Path, id: &str, agent: &str) -> Result<Option<u64>> {
        self.sync(dir, id)?;
        let query = "SELECT n FROM entry
             WHERE conversation = ?1 AND json_extract(json, '$.type') = 'agent'
                 AND json_extract(json, '$.id') = ?2
             ORDER BY n LIMIT 1";
        let mut query = self.db.prepare_cached(query)?;
        Ok(query.query_row([id, agent], |row| row.get(0)).optional()?)
    }

    /// The conversations that aren't there any more.
    pub fn forget(&mut self, ids: &[String]) -> Result<()> {
        let index = write(&mut self.db)?;
        for id in ids {
            forget(&index, id)?;
        }
        index.commit()?;
        // Otherwise a copy stays in the file next to it for a while.
        crate::search::empty_log(&self.db)
    }

    /// Reads what is new in the record. Costs one look at the size of a file if there is nothing.
    fn sync(&mut self, dir: &Path, id: &str) -> Result<talk::Entries> {
        let record = dir.join("events.jsonl");
        let Ok(about) = fs::metadata(&record) else {
            // No runner has begun yet.
            return Ok(talk::Entries::new(dir)?);
        };
        if let Some(maker) = maker(&self.db, id, about.ino())?
            && maker.read == about.len()
        {
            return Ok(maker);
        }
        loop {
            let index = write(&mut self.db)?;
            // Looks again, because another process may have done the same.
            let about = fs::metadata(&record).map_err(at(&record))?;
            let known = maker(&index, id, about.ino())?.filter(|maker| maker.read <= about.len());
            let mut maker = match known {
                Some(maker) => maker,
                None => {
                    forget(&index, id)?;
                    talk::Entries::new(dir)?
                }
            };
            let before = maker.read;
            let read = maker.read(dir, BATCH)?;
            if maker.read > before {
                store(&index, id, read.steps, maker.read)?;
                index
                    .prepare_cached("INSERT OR REPLACE INTO conversation VALUES (?, ?, ?)")?
                    .execute(params![id, about.ino(), to_json(&maker)])?;
                index.commit()?;
            }
            if !read.more {
                return Ok(maker);
            }
        }
    }

    /// Everything after so many bytes of a text. Nothing if it isn't one that only grew.
    fn text_after(&self, id: &str, n: u64, length: u64) -> Result<Option<String>> {
        let mut query = self.db.prepare_cached(
            "SELECT start, text FROM piece WHERE conversation = ?1 AND n = ?2 AND start >=
                 (SELECT coalesce(max(start), 0) FROM piece
                  WHERE conversation = ?1 AND n = ?2 AND start <= ?3)
             ORDER BY start",
        )?;
        let pieces =
            query.query_map(params![id, n, length], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut after = String::new();
        for piece in pieces {
            let (start, text): (u64, String) = piece?;
            let from = usize::try_from(length.saturating_sub(start)).unwrap_or(usize::MAX);
            match text.get(from..) {
                Some(rest) => after += rest,
                None => return Ok(None),
            }
        }
        // It changed in another way.
        Ok((!after.is_empty()).then_some(after))
    }

    /// `rows` is in order.
    fn with_texts(&self, id: &str, rows: Vec<(u64, String)>) -> Result<Vec<Map<String, Value>>> {
        let mut query = self.db.prepare_cached(
            "SELECT text FROM piece WHERE conversation = ? AND n = ? ORDER BY start",
        )?;
        let entries = rows.into_iter().map(|(n, json)| {
            let mut entry = parse(&json)?;
            // Only what an agent says grows. An empty one has just begun.
            if entry.get("text") == Some(&Value::from("")) {
                let mut pieces = query.query(params![id, n])?;
                let mut text = String::new();
                while let Some(piece) = pieces.next()? {
                    text += piece.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?;
                }
                entry.insert("text".to_owned(), text.into());
            }
            Ok(entry)
        });
        entries.collect()
    }
}

fn agent_of(filter: &EntryFilter) -> Option<&str> {
    match filter.agent.as_deref() {
        Some("all") => None,
        agent => Some(agent.unwrap_or(MAIN)),
    }
}

fn row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(u64, String)> {
    Ok((row.get(0)?, row.get(1)?))
}

fn parse(json: &str) -> Result<Map<String, Value>> {
    let entry = serde_json::from_str(json);
    entry.map_err(|error| Error::Failed(format!("the index of entries: {error}")))
}

fn seen(maker: &talk::Entries, agent: Option<&str>, last: u64) -> Seen {
    let growing = maker.growing().iter();
    let growing =
        growing.filter(|text| text.n <= last && agent.is_none_or(|agent| text.agent == agent));
    let growing = growing.map(|text| (text.n, text.length() as u64));
    Seen {
        read: maker.read,
        last,
        growing: growing.take(MOST_GROWING).collect(),
    }
}

/// What made the entries that are here, if they are of this file.
fn maker(db: &Connection, id: &str, file: u64) -> Result<Option<talk::Entries>> {
    let mut query =
        db.prepare_cached("SELECT maker FROM conversation WHERE id = ? AND file = ?")?;
    let maker: Option<String> = query
        .query_row(params![id, file], |row| row.get(0))
        .optional()?;
    Ok(maker.and_then(|maker| serde_json::from_str(&maker).ok()))
}

fn forget(index: &Transaction<'_>, id: &str) -> Result<()> {
    index.execute("DELETE FROM conversation WHERE id = ?", [id])?;
    index.execute("DELETE FROM entry WHERE conversation = ?", [id])?;
    index.execute("DELETE FROM piece WHERE conversation = ?", [id])?;
    Ok(())
}

/// Writes down what new events change. `read` is how far the record was read.
fn store(index: &Transaction<'_>, id: &str, steps: Vec<Step>, read: u64) -> Result<()> {
    // Each entry and each text is written once, however many steps there are.
    let mut entries: HashMap<u64, Map<String, Value>> = HashMap::new();
    let mut texts: HashMap<u64, String> = HashMap::new();
    let mut find =
        index.prepare_cached("SELECT json FROM entry WHERE conversation = ? AND n = ?")?;
    for step in steps {
        match step {
            Step::New { n, entry } => {
                entries.insert(n, entry);
            }
            Step::Add { n, text } => *texts.entry(n).or_default() += &text,
            Step::Change { n, fields } => {
                let entry = match entries.entry(n) {
                    std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        let json: String = find.query_row(params![id, n], |row| row.get(0))?;
                        entry.insert(parse(&json)?)
                    }
                };
                talk::change(entry, fields);
            }
        }
    }
    let mut put = index.prepare_cached("INSERT OR REPLACE INTO entry VALUES (?, ?, ?, ?, ?)")?;
    for (n, entry) in &entries {
        let agent = entry.get("agent").and_then(Value::as_str).unwrap_or(MAIN);
        put.execute(params![id, n, agent, read, to_json(entry)])?;
    }
    let mut grew =
        index.prepare_cached("UPDATE entry SET changed = ? WHERE conversation = ? AND n = ?")?;
    let mut add = index.prepare_cached(
        "INSERT INTO piece SELECT ?1, ?2, coalesce(max(start + length(CAST(text AS BLOB))), 0), ?3
         FROM (SELECT start, text FROM piece WHERE conversation = ?1 AND n = ?2 ORDER BY start DESC LIMIT 1)",
    )?;
    for (n, text) in &texts {
        add.execute(params![id, n, text])?;
        if !entries.contains_key(n) {
            grew.execute(params![read, id, n])?;
        }
    }
    Ok(())
}

/// How often to look at the size of a record that somebody follows.
pub const LOOK: Duration = Duration::from_millis(25);
/// For how long a look at the entries counts as following. Whoever still does asks again before.
const FOLLOWS: Duration = Duration::from_secs(10);

/// The conversations that work and that somebody follows. Only in memory: after a new start of the
/// core, whoever follows asks again.
#[derive(Debug, Default)]
pub struct Followed {
    all: HashMap<String, Instant>,
    /// How often it was said that a file has to be looked at. A test counts these.
    looks: u64,
}

impl Followed {
    /// Whether nobody followed this one until now.
    pub fn add(&mut self, id: &str) -> bool {
        let until = Instant::now() + FOLLOWS;
        self.all.insert(id.to_owned(), until).is_none()
    }

    pub fn remove(&mut self, id: &str) {
        self.all.remove(id);
    }

    pub fn now(&mut self) -> Vec<String> {
        self.all.retain(|_, until| *until > Instant::now());
        self.looks += self.all.len() as u64;
        self.all.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_survives_as_text() {
        let seen = Seen {
            read: 81234,
            last: 412,
            growing: vec![(408, 77), (412, 0)],
        };
        assert_eq!(seen.text(), "2.81234.412.408:77.412:0");
        assert_eq!(Seen::parse(&seen.text()), Some(seen));
        for wrong in [
            "",
            "2",
            "2.2",
            "1.1.1",
            "2.1.1.",
            "2.1.1.4",
            "2.1.1.4:-1",
            "2.a.1",
        ] {
            assert_eq!(Seen::parse(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn nobody_who_follows_means_no_look() {
        let mut followed = Followed::default();
        assert_eq!(followed.now(), [""; 0]);
        assert_eq!(followed.looks, 0);
        assert!(followed.add("a"));
        assert!(!followed.add("a"));
        assert_eq!(followed.now(), ["a"]);
        assert_eq!(followed.looks, 1);
        followed.all.insert("a".to_owned(), Instant::now());
        assert_eq!(followed.now(), [""; 0]);
        assert_eq!(followed.looks, 1);
    }
}
