//! Finding words in conversations: their titles, what the person wrote and what the engines
//! answered. See `docs/decisions/0088-finding-and-deleting.md`.
//!
//! The index is `search.db`, made with SQLite's FTS5 from the entries, which follow from the files.
//! Without it, Flab makes a new one. It is brought up to date when somebody searches, so writing a
//! conversation costs nothing.
//!
//! Every word in a result that isn't a name of this module comes from a person or an engine.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::conversations::ConversationSummary;
use crate::index::write;
use crate::{Core, Error, Result};

/// Goes up when the tables change, or what goes into them, such as how a title is made. Then the
/// index is made again.
const VERSION: usize = 2;
const TABLES: &str = "
    CREATE TABLE indexed (
        conversation TEXT PRIMARY KEY,
        -- Newer conversations have higher ones.
        number INTEGER NOT NULL UNIQUE,
        -- The record that was read, up to where, and how long `said.jsonl` was.
        file INTEGER NOT NULL,
        read INTEGER NOT NULL,
        said INTEGER NOT NULL
    ) STRICT;
    -- One for each title and text. `id` is the number of the conversation times 2^32, plus the
    -- number of the entry, which is 0 for the title.
    CREATE TABLE doc (id INTEGER PRIMARY KEY, kind TEXT NOT NULL, agent TEXT NOT NULL) STRICT;
    CREATE VIRTUAL TABLE words USING fts5(
        text, tokenize = 'unicode61 remove_diacritics 2', prefix = '2 3'
    );
    INSERT INTO words (words, rank) VALUES ('secure-delete', 1);
    CREATE TABLE size (conversation TEXT PRIMARY KEY, stamp TEXT NOT NULL, bytes INTEGER NOT NULL)
        STRICT;
";
/// Where the entries of one conversation begin among the ids.
const EACH: u64 = 1 << 32;
/// How many conversations there are in an answer, and how many places of each beside its title.
const CONVERSATIONS: usize = 20;
const HITS: usize = 3;
/// More words than these, or a longer text, find nothing more.
const WORDS: usize = 12;
const LONGEST: usize = 500;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct SearchFilter {
    /// Words that all have to be there. The last one may be only the beginning of a word.
    pub text: String,
    pub product: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    /// The newest conversations first.
    pub conversations: Vec<FoundIn>,
    /// There are more conversations with these words.
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FoundIn {
    #[serde(flatten)]
    pub conversation: ConversationSummary,
    /// The title, if it has the words, and then the last places, in their order.
    pub hits: Vec<Hit>,
    /// There are more places before these. The title is never missing.
    pub more_hits: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Hit {
    /// `title`, `message` for what the person wrote, or `answer` for what an engine wrote.
    pub kind: String,
    /// The number of the entry to show. Missing for the title. For what an agent below the main
    /// one wrote, it is the entry where that agent began.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry: Option<u64>,
    /// An agent below the main one wrote it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub below: bool,
    /// What the map of agents calls that agent, if it has a title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// The text around the words, in pieces.
    pub text: Vec<Piece>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Piece {
    pub text: String,
    /// It is one of the words that were looked for.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
}

/// A text of an entry, to be found again.
pub(crate) struct Text {
    pub n: u64,
    pub agent: String,
    pub kind: String,
    pub text: String,
}

/// A conversation with the words: the last places of them, and its title.
struct Match {
    conversation: String,
    ids: Vec<u64>,
    more: bool,
}

/// One place where the words are.
struct Place {
    kind: String,
    agent: String,
    text: Vec<Piece>,
}

pub struct Search {
    db: Connection,
}

/// What the files of a conversation were when they were last read into the index.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Read {
    file: u64,
    read: u64,
    said: u64,
}

impl Read {
    /// Two looks at a file, however long it is.
    fn now(dir: &Path) -> Self {
        let record = fs::metadata(dir.join("events.jsonl")).ok();
        let said = fs::metadata(dir.join("said.jsonl")).ok();
        Self {
            file: record.as_ref().map_or(0, MetadataExt::ino),
            read: record.map_or(0, |about| about.len()),
            said: said.map_or(0, |about| about.len()),
        }
    }
}

impl Search {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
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
                for table in ["indexed", "doc", "words", "size"] {
                    index.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))?;
                }
                index.execute_batch(TABLES)?;
                index.pragma_update(None, "user_version", VERSION)?;
            }
            index.commit()?;
        }
        Ok(Self { db })
    }

    /// Every conversation that is in the index, with what it was read from.
    fn all(&self) -> Result<HashMap<String, Read>> {
        let query = "SELECT conversation, file, read, said FROM indexed";
        let mut query = self.db.prepare_cached(query)?;
        let all = query.query_map([], |row| {
            let read = Read {
                file: row.get(1)?,
                read: row.get(2)?,
                said: row.get(3)?,
            };
            Ok((row.get(0)?, read))
        })?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// Puts what is new of one conversation into the index. With `again`, what was there goes.
    fn put(
        &mut self,
        dir: &Path,
        id: &str,
        title: &str,
        read: Read,
        again: bool,
        texts: &[Text],
    ) -> Result<()> {
        let index = write(&mut self.db)?;
        // Once somebody deletes it, nothing of it comes back. Whoever does has the folder moved
        // before they take it out of here.
        if !dir.join("conversation.json").is_file() {
            return Ok(());
        }
        let query = "SELECT number FROM indexed WHERE conversation = ?";
        let number: Option<u64> = index.query_row(query, [id], |row| row.get(0)).optional()?;
        let number = match number {
            Some(number) => number,
            None => index.query_row(
                "SELECT coalesce(max(number), 0) + 1 FROM indexed",
                [],
                |row| row.get(0),
            )?,
        };
        let first = number * EACH;
        if again {
            let range = params![first, first + EACH];
            index.execute("DELETE FROM words WHERE rowid >= ?1 AND rowid < ?2", range)?;
            index.execute("DELETE FROM doc WHERE id >= ?1 AND id < ?2", range)?;
        }
        {
            let mut old = index.prepare_cached("DELETE FROM words WHERE rowid = ?")?;
            let mut doc = index.prepare_cached("INSERT OR REPLACE INTO doc VALUES (?, ?, ?)")?;
            let mut add = index.prepare_cached("INSERT INTO words (rowid, text) VALUES (?, ?)")?;
            let title = Text {
                n: 0,
                agent: String::new(),
                kind: "title".to_owned(),
                text: title.to_owned(),
            };
            for one in std::iter::once(&title).chain(texts) {
                let id = first + one.n.min(EACH - 1);
                old.execute([id])?;
                doc.execute(params![id, one.kind, one.agent])?;
                add.execute(params![id, one.text])?;
            }
        }
        index.execute(
            "INSERT OR REPLACE INTO indexed VALUES (?, ?, ?, ?, ?)",
            params![id, number, read.file, read.read, read.said],
        )?;
        Ok(index.commit()?)
    }

    /// Takes all of a conversation out, also out of the pages that the database doesn't use any
    /// more and out of the file beside it.
    pub(crate) fn forget(&mut self, id: &str) -> Result<()> {
        let index = write(&mut self.db)?;
        let query = "SELECT number FROM indexed WHERE conversation = ?";
        let number: Option<u64> = index.query_row(query, [id], |row| row.get(0)).optional()?;
        if let Some(number) = number {
            let (first, next) = (number * EACH, (number + 1) * EACH);
            index.execute(
                "DELETE FROM words WHERE rowid >= ?1 AND rowid < ?2",
                params![first, next],
            )?;
            index.execute(
                "DELETE FROM doc WHERE id >= ?1 AND id < ?2",
                params![first, next],
            )?;
            // FTS5 keeps beginnings of words to find its pages by. Making the index anew from
            // what is left is the one way that is sure to drop them.
            index.execute("INSERT INTO words (words) VALUES ('rebuild')", [])?;
        }
        index.execute("DELETE FROM indexed WHERE conversation = ?", [id])?;
        index.execute("DELETE FROM size WHERE conversation = ?", [id])?;
        index.commit()?;
        empty_log(&self.db)
    }

    /// The size of a folder, measured again only if `stamp` says that something changed.
    pub(crate) fn size(&mut self, id: &str, stamp: &str, dir: &Path) -> Result<u64> {
        let query = "SELECT bytes FROM size WHERE conversation = ? AND stamp = ?";
        let known = self
            .db
            .query_row(query, [id, stamp], |row| row.get(0))
            .optional()?;
        if let Some(known) = known {
            return Ok(known);
        }
        let bytes = crate::removal::size_of(dir);
        let index = write(&mut self.db)?;
        if dir.join("conversation.json").is_file() {
            index.execute(
                "INSERT OR REPLACE INTO size VALUES (?, ?, ?)",
                params![id, stamp, bytes],
            )?;
        }
        index.commit()?;
        Ok(bytes)
    }

    /// The ids of what matches, the newest conversations first, until there are enough.
    fn matches(&self, wanted: &str, among: &HashSet<&str>) -> Result<(Vec<Match>, bool)> {
        let mut names = HashMap::new();
        let mut query = self
            .db
            .prepare_cached("SELECT number, conversation FROM indexed")?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            names.insert(row.get::<_, u64>(0)?, row.get::<_, String>(1)?);
        }
        let mut query = self
            .db
            .prepare_cached("SELECT rowid FROM words WHERE words MATCH ? ORDER BY rowid DESC")?;
        let mut rows = query.query([wanted])?;
        let mut found: Vec<Match> = Vec::new();
        let mut last = None;
        while let Some(row) = rows.next()? {
            let id: u64 = row.get(0)?;
            let number = id / EACH;
            let Some(name) = names
                .get(&number)
                .filter(|name| among.contains(name.as_str()))
            else {
                continue;
            };
            if last != Some(number) {
                if found.len() == CONVERSATIONS {
                    return Ok((found, true));
                }
                found.push(Match {
                    conversation: name.clone(),
                    ids: Vec::new(),
                    more: false,
                });
                last = Some(number);
            }
            let one = found.last_mut().expect("one was added");
            // The title comes last here. Whoever shows a conversation has to know that it has them.
            let is_title = id.is_multiple_of(EACH);
            if is_title || one.ids.len() < HITS {
                one.ids.push(id);
            } else {
                one.more = true;
            }
        }
        Ok((found, false))
    }

    /// The text around the words in each of these. In one query, because FTS5 puts together all
    /// places of the beginning of a word again for each one.
    fn hits(&self, wanted: &str, ids: &[u64]) -> Result<HashMap<u64, Place>> {
        let mut places = HashMap::new();
        let (Some(first), Some(last)) = (ids.iter().min(), ids.iter().max()) else {
            return Ok(places);
        };
        // No text can know these, so none can mark its own words as found.
        let mark = flab_runner::talk::mark()?;
        let (open, close) = (format!("<{mark}>"), format!("</{mark}>"));
        // Numbers only. The `+` keeps FTS5 from looking each of them up by itself.
        let listed: Vec<_> = ids.iter().map(u64::to_string).collect();
        let query = format!(
            "SELECT words.rowid, kind, agent, snippet(words, 0, ?2, ?3, '…', 24)
             FROM words JOIN doc ON doc.id = words.rowid
             WHERE words MATCH ?1 AND words.rowid >= ?4 AND words.rowid <= ?5
                 AND +words.rowid IN ({})",
            listed.join(",")
        );
        let mut query = self.db.prepare(&query)?;
        let mut rows = query.query(params![wanted, open, close, first, last])?;
        while let Some(row) = rows.next()? {
            let snippet: String = row.get(3)?;
            let place = Place {
                kind: row.get(1)?,
                agent: row.get(2)?,
                text: pieces(&snippet, &open, &close),
            };
            places.insert(row.get(0)?, place);
        }
        Ok(places)
    }
}

/// Moves what was written beside the database into it, and empties that file. Otherwise what was
/// deleted stays there for a while.
pub(crate) fn empty_log(db: &Connection) -> Result<()> {
    let checkpoint = "PRAGMA wal_checkpoint(TRUNCATE)";
    let busy: u64 = db.query_row(checkpoint, [], |row| row.get(0))?;
    if busy == 0 {
        return Ok(());
    }
    Err(Error::Failed(
        "somebody reads the database right now, so it keeps a copy for a moment".to_owned(),
    ))
}

fn pieces(snippet: &str, open: &str, close: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut add = |text: &str, found| {
        if !text.is_empty() {
            let text = text.to_owned();
            pieces.push(Piece { text, found });
        }
    };
    let mut parts = snippet.split(open);
    add(parts.next().unwrap_or_default(), false);
    for part in parts {
        let (found, rest) = part.split_once(close).unwrap_or((part, ""));
        add(found, true);
        add(rest, false);
    }
    pieces
}

/// What somebody typed, as words for FTS5. All of them are quoted, so nothing in them is read as
/// a command of its query language.
fn query_of(text: &str) -> Option<String> {
    let text: String = text.chars().take(LONGEST).collect();
    let words = text
        .split(|one: char| one.is_whitespace() || one.is_control())
        .filter(|word| word.chars().any(char::is_alphanumeric));
    let mut quoted: Vec<_> = words
        .take(WORDS)
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect();
    quoted.last_mut()?.push('*');
    Some(quoted.join(" "))
}

impl Core {
    /// Where the words are.
    pub fn search(&self, filter: &SearchFilter) -> Result<Found> {
        let none = Found {
            conversations: Vec::new(),
            more: false,
        };
        let Some(wanted) = query_of(&filter.text) else {
            return Ok(none);
        };
        let all = self.index()?.conversations()?;
        self.index_texts(&all)?;
        let among: HashSet<&str> = all
            .iter()
            .filter(|one| {
                let product = filter.product.as_ref();
                product.is_none_or(|product| one.product.as_ref() == Some(product))
            })
            .map(|one| one.reference.id.as_str())
            .collect();
        let (matches, more) = self.search_index()?.matches(&wanted, &among)?;
        let by_id: HashMap<&str, &ConversationSummary> = all
            .iter()
            .map(|one| (one.reference.id.as_str(), one))
            .collect();
        let ids: Vec<_> = matches
            .iter()
            .flat_map(|one| one.ids.iter().copied())
            .collect();
        let mut places = self.search_index()?.hits(&wanted, &ids)?;
        let mut conversations = Vec::new();
        for Match {
            conversation: id,
            mut ids,
            more: more_hits,
        } in matches
        {
            ids.reverse();
            let dir = self.conversations_dir().join(&id);
            let mut hits = Vec::new();
            // As the map has them. Read only if one of them wrote something that was found.
            let mut agents = None;
            for found in ids {
                // Somebody may take the conversation out of the index right now.
                let Some(Place { kind, agent, text }) = places.remove(&found) else {
                    continue;
                };
                let n = found % EACH;
                let below = !agent.is_empty() && agent != flab_runner::talk::MAIN;
                let entry = match n {
                    0 => None,
                    // It is gone if somebody deletes the conversation right now.
                    n if below => self
                        .entry_index()?
                        .agent_began(&dir, &id, &agent)?
                        .or(Some(n)),
                    n => Some(n),
                };
                let by = if below {
                    let agents = agents.get_or_insert_with(|| {
                        let conversation = self.conversation(&id).ok();
                        let details = conversation.and_then(|one| one.more);
                        details.map(|details| details.agents).unwrap_or_default()
                    });
                    let one = agents.iter().find(|one| one.id == agent);
                    one.and_then(|one| one.title.clone())
                } else {
                    None
                };
                hits.push(Hit {
                    kind,
                    entry,
                    below,
                    by,
                    text,
                });
            }
            conversations.push(FoundIn {
                conversation: by_id[id.as_str()].clone(),
                hits,
                more_hits,
            });
        }
        Ok(Found {
            conversations,
            more,
        })
    }

    /// Brings the index up to what the files say. Costs two looks at each conversation that didn't
    /// change.
    pub(crate) fn index_texts(&self, all: &[ConversationSummary]) -> Result<()> {
        let mut known = self.search_index()?.all()?;
        // The oldest first, so that newer ones get higher numbers.
        for one in all.iter().rev() {
            let id = one.reference.id.as_str();
            let dir = self.conversations_dir().join(id);
            let before = known.remove(id);
            let now = Read::now(&dir);
            if before == Some(now) || one.state.is_none() {
                continue;
            }
            // Another record, or a shorter one, is read from its beginning.
            let after = before.filter(|before| before.file == now.file && before.read <= now.read);
            let after = after.map_or(0, |before| before.read);
            let texts = self.entry_index()?.texts(&dir, id, after);
            let (read, texts) = match texts {
                Ok(texts) => texts,
                Err(error) => {
                    eprintln!("flab: conversation {id} isn't in the search: {error}");
                    continue;
                }
            };
            let read = Read { read, ..now };
            let again = before.is_some() && after == 0;
            self.search_index()?
                .put(&dir, id, &one.title, read, again, &texts)?;
        }
        // Somebody removed their folders.
        for id in known.into_keys() {
            self.search_index()?.forget(&id)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_only_words() {
        assert_eq!(query_of("one cent").as_deref(), Some(r#""one" "cent"*"#));
        assert_eq!(
            query_of(r#"a" OR text:x NEAR( -y"#).as_deref(),
            Some(r#""a""" "OR" "text:x" "NEAR(" "-y"*"#)
        );
        assert_eq!(query_of("  * \"\" ( "), None);
        assert_eq!(query_of(""), None);
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(TABLES).unwrap();
        for text in [
            r#"a" OR b"#,
            "x AND",
            "^y",
            "col:",
            "{z}",
            "\u{202e}abc",
            "a+b",
        ] {
            let wanted = query_of(text).unwrap();
            let query = "SELECT count(*) FROM words WHERE words MATCH ?";
            let count: u64 = db.query_row(query, [wanted], |row| row.get(0)).unwrap();
            assert_eq!(count, 0, "{text}");
        }
    }

    #[test]
    fn a_text_cannot_mark_its_own_words() {
        let got = pieces("a <<m>>b</<m>> </x> c", "<<m>>", "</<m>>");
        let got: Vec<_> = got
            .iter()
            .map(|one| (one.text.as_str(), one.found))
            .collect();
        assert_eq!(got, [("a ", false), ("b", true), (" </x> c", false)]);
    }
}
