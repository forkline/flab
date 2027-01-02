//! The database: an index of the work items, the runs, the shared records and the journal, what changed,
//! and which pages are signed in.
//!
//! What it says about them always comes from their files. Before anything is
//! read, [`Index::sync`] compares them, so it doesn't matter who changed something, or whether Flab was
//! running at the time. Several processes can use the same database.
//!
//! Without the database, Flab makes a new one from the files. Then pages have to sign in again.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;

use flab_runner::run::{RunResult, State};
use flab_runner::talk;
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::conversations::{self, Conversation, ConversationSummary, Watches};
use crate::error::at;
use crate::folder::{self, Origin, Stamp, WorkThen};
use crate::lines;
use crate::model::{Below, Change, Changes, NotesNow, Ref, Summary, Work, WorkState};
use crate::work_file::{self, CREATED, Fields, Line};
use crate::{Error, Result, journal, new_id, notes, query, records, work};

/// Each one brings a database from the version before to its own. Never change one that was
/// released: add another.
const MIGRATIONS: [&str; 14] = [
    "
    -- Tells the cursors of this database from those of an earlier one.
    CREATE TABLE flab (epoch TEXT NOT NULL) STRICT;
    CREATE TABLE work (
        id TEXT PRIMARY KEY,
        created TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
    CREATE TABLE run (
        id TEXT PRIMARY KEY,
        work TEXT,
        product TEXT,
        key TEXT,
        created TEXT,
        -- The state of the folder when it was read.
        stamp TEXT NOT NULL,
        steps INTEGER NOT NULL,
        summary TEXT NOT NULL
    ) STRICT;
    CREATE INDEX run_key ON run (key);
    CREATE TABLE change (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        type TEXT NOT NULL,
        ref TEXT NOT NULL,
        at TEXT NOT NULL
    ) STRICT;
",
    "
    CREATE TABLE sign_in_link (
        code TEXT PRIMARY KEY,
        -- In seconds since 1970, also below.
        expires INTEGER NOT NULL,
        -- What the code was exchanged for.
        key TEXT
    ) STRICT;
    -- What pages in the browser use instead of the token.
    CREATE TABLE page_key (
        key TEXT PRIMARY KEY,
        expires INTEGER NOT NULL
    ) STRICT;
",
    // After this, `move_work` takes the items out of the table `work`.
    r#"
    CREATE TABLE work_item (
        id TEXT PRIMARY KEY,
        created TEXT,
        -- The state of the file when it was read.
        stamp TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
    CREATE INDEX run_work ON run (work);
    -- Every run is read again, because its summary now says when it ended.
    UPDATE run SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // What tools share: see `records` and `journal`.
    "
    CREATE TABLE shared_record (
        kind TEXT NOT NULL,
        id TEXT NOT NULL,
        created TEXT,
        -- The state of the file when it was read.
        stamp TEXT NOT NULL,
        -- Missing if it was removed.
        json TEXT,
        PRIMARY KEY (kind, id)
    ) STRICT;
    CREATE TABLE journal_file (
        name TEXT PRIMARY KEY,
        stamp TEXT NOT NULL,
        -- How much of it is in the two tables below.
        length INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE event (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        id TEXT NOT NULL UNIQUE,
        name TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
    CREATE TABLE action (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        id TEXT NOT NULL UNIQUE,
        kind TEXT NOT NULL,
        target TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
    CREATE INDEX action_target ON action (kind, target);
",
    // What a panel can ask about a run. Every run is read again for it.
    r#"
    ALTER TABLE run ADD COLUMN fields TEXT NOT NULL DEFAULT '{}';
    UPDATE run SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // Their entries are in a database of their own: see `entries`.
    "
    CREATE TABLE conversation (
        id TEXT PRIMARY KEY,
        key TEXT,
        created TEXT,
        -- The state of the folder when it was read.
        stamp TEXT NOT NULL,
        summary TEXT NOT NULL,
        -- With the summary.
        json TEXT NOT NULL
    ) STRICT;
    CREATE INDEX conversation_key ON conversation (key);
",
    // What a person changed through a connection, each time that Flab sent it: see `journal`.
    "
    CREATE TABLE sending (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        id TEXT NOT NULL UNIQUE,
        key TEXT NOT NULL,
        connection TEXT NOT NULL,
        target TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
    CREATE INDEX sending_target ON sending (connection, target);
    CREATE INDEX sending_key ON sending (connection, key);
",
    // What was started elsewhere is new in a conversation, so each one is read again.
    r#"
    UPDATE conversation SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // A run says which branch it left, so each one is read again.
    r#"
    UPDATE run SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // What is known of the notes of each goal: see `notes`.
    "
    CREATE TABLE notes (
        id TEXT PRIMARY KEY,
        -- The state of the file when it was read.
        stamp TEXT NOT NULL,
        json TEXT NOT NULL
    ) STRICT;
",
    // A conversation says when it last answered, so each one is read again.
    r#"
    UPDATE conversation SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // A list says what conversations make, so each one is read again.
    r#"
    UPDATE conversation SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // A list says more of each conversation, such as since when it is in its state.
    r#"
    -- The long words, apart from what every list reads of every conversation.
    CREATE TABLE conversation_words (
        id TEXT PRIMARY KEY,
        wanted TEXT,
        came TEXT
    ) STRICT;
    UPDATE conversation SET stamp = '{"length":0,"record":"","others":""}';
"#,
    // A title can be the engine's, so each one is read again. A list still finds it by the
    // beginning of its first message.
    r#"
    ALTER TABLE conversation_words ADD COLUMN beginning TEXT;
    UPDATE conversation SET stamp = '{"length":0,"record":"","others":""}';
"#,
];
/// The number of migrations after which work items have files.
const WORK_HAS_FILES: usize = 3;
/// How many changes are returned at once.
const BATCH: usize = 1000;

pub struct Index {
    pub(crate) db: Connection,
    path: PathBuf,
    folders: Folders,
    epoch: String,
    /// For runs whose engine is talking, how much of the record this process has heard. Only saves
    /// reading it again.
    heard: HashMap<String, u64>,
    /// The same for conversations, with what is known about each one that works.
    heard_talk: HashMap<String, u64>,
    watches: Watches,
    /// The conversations that went away since somebody took this list.
    pub gone: Vec<String>,
}

/// What the index is about. They are next to the database.
struct Folders {
    runs: PathBuf,
    work: PathBuf,
    conversations: PathBuf,
    /// These three are made when they are needed.
    notes: PathBuf,
    records: PathBuf,
    journal: PathBuf,
}

impl Index {
    pub fn open(path: &Path) -> Result<Self> {
        let data = path.parent().unwrap_or(Path::new("."));
        let folders = Folders {
            runs: data.join("runs"),
            work: data.join("work"),
            conversations: data.join("conversations"),
            notes: data.join("notes"),
            records: data.join("records"),
            journal: data.join("journal"),
        };
        for folder in [&folders.runs, &folders.work, &folders.conversations] {
            if !folder.is_dir() {
                let mut private = fs::DirBuilder::new();
                let made = private.recursive(true).mode(0o700).create(folder);
                made.map_err(at(folder))?;
                lines::sync_folder(data)?;
            }
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(PATIENCE)?;
        // It has the titles of conversations, and what somebody deletes is really gone.
        db.pragma_update(None, "secure_delete", true)?;
        migrate(&mut db, path, &folders.work)?;
        let epoch = db.query_row("SELECT epoch FROM flab", [], |row| row.get(0))?;
        Ok(Self {
            db,
            path: path.to_owned(),
            folders,
            epoch,
            heard: HashMap::new(),
            heard_talk: HashMap::new(),
            watches: Watches::default(),
            gone: Vec::new(),
        })
    }

    /// Writes the database anew, without what older versions of its rows left behind.
    /// The copies from before an upgrade go too, because they still have it.
    pub(crate) fn vacuum(&self) -> Result<()> {
        remove_copies(&self.path, None)?;
        Ok(self.db.execute_batch("VACUUM")?)
    }

    /// Reads the files and folders that changed since the last time.
    pub fn sync(&mut self) -> Result<()> {
        let Self {
            db,
            folders,
            heard,
            heard_talk,
            watches,
            gone,
            ..
        } = self;
        if changed_files(db, "work_item", &folders.work, work_file::stamp)?.is_empty()
            && changed_files(db, "notes", &folders.notes, notes::stamp)?.is_empty()
            && changed(db, "run", &folders.runs, heard, folder::stamp)?.is_empty()
            && changed(
                db,
                "conversation",
                &folders.conversations,
                heard_talk,
                folder::talk_stamp,
            )?
            .is_empty()
            && records::changed(db, &folders.records)?.is_empty()
            && journal::changed(db, &folders.journal)?.is_empty()
        {
            return Ok(());
        }
        // Looks again, because another process may be doing the same.
        let index = write(db)?;
        for (id, stamp) in changed_files(&index, "work_item", &folders.work, work_file::stamp)? {
            update_work(&index, folders, &id, stamp.as_deref())?;
        }
        for (id, stamp) in changed_files(&index, "notes", &folders.notes, notes::stamp)? {
            update_notes(&index, &folders.notes, &id, stamp.as_deref())?;
        }
        for (id, stamp) in changed(&index, "run", &folders.runs, heard, folder::stamp)? {
            update(&index, folders, &id, stamp.as_ref())?;
        }
        let dir = &folders.conversations;
        for (id, stamp) in changed(&index, "conversation", dir, heard_talk, folder::talk_stamp)? {
            if stamp.is_none() {
                gone.push(id.clone());
            }
            update_conversation(&index, dir, watches, &id, stamp.as_ref())?;
        }
        for record in records::changed(&index, &folders.records)? {
            records::update(&index, &record)?;
        }
        let journals = journal::changed(&index, &folders.journal)?;
        journal::update(&index, &folders.journal, journals)?;
        Ok(index.commit()?)
    }

    /// Makes a new item, with its file.
    pub fn add_work(&mut self, id: &str, line: &Line) -> Result<()> {
        let index = write(&mut self.db)?;
        if !work_file::create(&self.folders.work, id, &lines::to_line(line))? {
            // One in a million million, and nothing was overwritten.
            let message = format!("there is already a work item {id}. Try again");
            return Err(Error::Failed(message));
        }
        let stamp = work_file::stamp(&self.folders.work, id);
        update_work(&index, &self.folders, id, stamp.as_deref())?;
        Ok(index.commit()?)
    }

    /// With what the other files say about it: whether it is below the one that it names, and how
    /// many are below it.
    pub fn work(&self, id: &str) -> Result<Option<Work>> {
        let Some(mut work) = find_work(&self.db, id)? else {
            return Ok(None);
        };
        work.notes = notes_of(&self.db, id)?;
        if let Some(above) = &work.part_of {
            let query = "SELECT json_extract(json, '$.part_of') FROM work_item WHERE id = ?";
            let names = self.db.query_row(query, [above], |row| row.get(0));
            let names: Option<Option<String>> = names.optional()?;
            work::settle_one(&mut work, names.as_ref().map(Option::as_deref));
            // One whose file names another has nothing below it that counts.
            return Ok(Some(work));
        }
        let mut query = self.db.prepare_cached(
            "SELECT json_extract(json, '$.state'), count(*) FROM work_item
             WHERE json_extract(json, '$.part_of') = ?1 AND id != ?1 GROUP BY 1",
        )?;
        let counts = query.query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut below = Below::default();
        for count in counts {
            let (state, count): (String, u32) = count?;
            match state.as_str() {
                "closed" => below.closed += count,
                _ => below.open += count,
            }
        }
        work.below = Some(below).filter(|below| below.open + below.closed > 0);
        Ok(Some(work))
    }

    /// How many items have a file that names this one as the one above.
    pub fn named_above(&self, id: &str) -> Result<u64> {
        let query = "SELECT count(*) FROM work_item
                     WHERE json_extract(json, '$.part_of') = ?1 AND id != ?1";
        Ok(self.db.query_row(query, [id], |row| row.get(0))?)
    }

    /// The items whose file names this one as the one above.
    pub fn below(&self, id: &str) -> Result<Vec<Work>> {
        let mut query = self.db.prepare_cached(
            "SELECT json FROM work_item WHERE json_extract(json, '$.part_of') = ?1 AND id != ?1",
        )?;
        let works = query.query_map([id], json)?;
        Ok(works.collect::<rusqlite::Result<_>>()?)
    }

    /// The newest first.
    pub fn works(&self) -> Result<Vec<Work>> {
        let mut query = self
            .db
            .prepare("SELECT json FROM work_item ORDER BY created DESC, id")?;
        let works = query.query_map([], json)?;
        let works = works.map(|work| with_suggestion(&self.db, work?));
        let mut works: Vec<Work> = works.collect::<Result<_>>()?;
        work::settle(&mut works);
        for work in &mut works {
            work.notes = notes_of(&self.db, &work.reference.id)?;
        }
        Ok(works)
    }

    pub fn has_run(&self, id: &str) -> Result<bool> {
        let query = "SELECT count(*) > 0 FROM run WHERE id = ?";
        Ok(self.db.query_row(query, [id], |row| row.get(0))?)
    }

    /// The newest first, optionally only those of a product or a work item.
    pub fn runs(&self, product: Option<&str>, work: Option<&str>) -> Result<Vec<Summary>> {
        let mut query = self.db.prepare(
            "SELECT summary FROM run
             WHERE (?1 IS NULL OR product = ?1) AND (?2 IS NULL OR work = ?2)
             ORDER BY created DESC, id",
        )?;
        let runs = query.query_map([product, work], json)?;
        Ok(runs.collect::<rusqlite::Result<_>>()?)
    }

    /// What a query can ask about each run, the newest first. See [`query::run_fields`].
    pub fn run_fields(&self) -> Result<Vec<Value>> {
        let mut query = self
            .db
            .prepare_cached("SELECT fields FROM run ORDER BY created DESC, id")?;
        let runs = query.query_map([], json)?;
        Ok(runs.collect::<rusqlite::Result<_>>()?)
    }

    /// The newest first, without what [`Index::works`] suggests, which takes a look at the runs of each.
    pub fn plain_works(&self) -> Result<Vec<Work>> {
        let mut query = self
            .db
            .prepare_cached("SELECT json FROM work_item ORDER BY created DESC, id")?;
        let works = query.query_map([], json)?;
        Ok(works.collect::<rusqlite::Result<_>>()?)
    }

    /// The run that was started with this key.
    pub fn run_of(&self, key: &str) -> Result<Option<String>> {
        run_of(&self.db, key)
    }

    /// Moves a prepared run folder to its place and adds it to the index, unless a run
    /// with the same key exists. Returns the id of the run with that key.
    pub fn add_run(&mut self, id: &str, prepared: &Path, key: Option<&str>) -> Result<String> {
        // A run that was added right before a crash is in its place, but not in the index.
        self.sync()?;
        let index = write(&mut self.db)?;
        if let Some(key) = key
            && let Some(existing) = run_of(&index, key)?
        {
            return Ok(existing);
        }
        let dir = self.folders.runs.join(id);
        fs::rename(prepared, &dir).map_err(at(&dir))?;
        update(&index, &self.folders, id, Some(&folder::stamp(&dir)))?;
        index.commit()?;
        Ok(id.to_owned())
    }

    pub fn has_conversation(&self, id: &str) -> Result<bool> {
        let query = "SELECT count(*) > 0 FROM conversation WHERE id = ?";
        Ok(self.db.query_row(query, [id], |row| row.get(0))?)
    }

    pub fn conversation(&self, id: &str) -> Result<Option<Conversation>> {
        let query = "SELECT json FROM conversation WHERE id = ?";
        Ok(self.db.query_row(query, [id], json).optional()?)
    }

    /// The outer value is missing if there is no such conversation.
    pub fn conversation_state(&self, id: &str) -> Result<Option<Option<talk::State>>> {
        let query = "SELECT json_extract(summary, '$.state') FROM conversation WHERE id = ?";
        let state: Option<Option<String>> = self
            .db
            .prepare_cached(query)?
            .query_row([id], |row| row.get(0))
            .optional()?;
        let state = state.map(|state| serde_json::from_value(state?.into()).ok());
        Ok(state)
    }

    /// The newest first.
    pub fn conversations(&self) -> Result<Vec<ConversationSummary>> {
        let query = "SELECT summary FROM conversation ORDER BY created DESC, id";
        let mut query = self.db.prepare_cached(query)?;
        let conversations = query.query_map([], json)?;
        Ok(conversations.collect::<rusqlite::Result<_>>()?)
    }

    /// Puts `wanted` and `came` into these, which `conversations` leaves out.
    pub fn add_words(&self, some: &mut [ConversationSummary]) -> Result<()> {
        // Out of `json`, this would cost a list a read of all that is known of each one.
        let query = "SELECT wanted, came FROM conversation_words WHERE id = ?";
        let mut query = self.db.prepare_cached(query)?;
        for one in some {
            let words = |row: &Row<'_>| Ok((row.get(0)?, row.get(1)?));
            let found = query.query_row([&one.reference.id], words).optional()?;
            (one.wanted, one.came) = found.unwrap_or_default();
        }
        Ok(())
    }

    /// The beginning of each one's first message, by its id, for a list that looks for words.
    pub fn beginnings(&self) -> Result<HashMap<String, String>> {
        let query = "SELECT id, beginning FROM conversation_words WHERE beginning IS NOT NULL";
        let mut query = self.db.prepare_cached(query)?;
        let all = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// The conversation that was made with this key.
    pub fn conversation_of(&self, key: &str) -> Result<Option<String>> {
        conversation_of(&self.db, key)
    }

    /// Moves a prepared folder to its place, unless there is a conversation with the same key.
    /// Returns the id of the one with that key.
    pub fn add_conversation(
        &mut self,
        id: &str,
        prepared: &Path,
        key: Option<&str>,
    ) -> Result<String> {
        // As for a run.
        self.sync()?;
        let index = write(&mut self.db)?;
        if let Some(key) = key
            && let Some(existing) = conversation_of(&index, key)?
        {
            return Ok(existing);
        }
        let all = &self.folders.conversations;
        let dir = all.join(id);
        fs::rename(prepared, &dir).map_err(at(&dir))?;
        lines::sync_folder(all)?;
        let stamp = folder::talk_stamp(&dir);
        update_conversation(&index, all, &mut self.watches, id, Some(&stamp))?;
        index.commit()?;
        Ok(id.to_owned())
    }

    pub fn changes(&self, after: Option<&str>) -> Result<Changes> {
        let query = "SELECT coalesce(max(seq), 0) FROM change";
        let last: i64 = self.db.query_row(query, [], |row| row.get(0))?;
        let cursor = |seq: i64| format!("{}-{seq}", self.epoch);
        let known = after
            .and_then(|cursor| cursor.split_once('-'))
            .filter(|(epoch, _)| *epoch == self.epoch)
            .and_then(|(_, seq)| seq.parse().ok())
            .filter(|seq| (0..=last).contains(seq));
        let Some(known) = known else {
            return Ok(Changes {
                reset: true,
                cursor: cursor(last),
                changes: Vec::new(),
            });
        };

        let mut query = self
            .db
            .prepare("SELECT seq, type, ref, at FROM change WHERE seq > ? ORDER BY seq LIMIT ?")?;
        let changes = query.query_map(params![known, BATCH], |row| {
            Ok(Change {
                cursor: cursor(row.get(0)?),
                kind: row.get(1)?,
                reference: parse(row, 2)?,
                at: parse(row, 3)?,
            })
        })?;
        let changes = changes.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Changes {
            reset: false,
            cursor: changes
                .last()
                .map_or(cursor(known), |change| change.cursor.clone()),
            changes,
        })
    }
}

/// How long one process waits for another one that writes. Whoever brings the index up to date
/// holds that right while it reads what changed, which takes seconds after an update of Flab with
/// many conversations, and longer on a busy disk. A "Stop" must not fail meanwhile.
const PATIENCE: Duration = Duration::from_secs(30);

/// Takes the only right to write, also among processes, until it is committed or dropped.
pub fn write(db: &mut Connection) -> Result<Transaction<'_>> {
    Ok(db.transaction_with_behavior(TransactionBehavior::Immediate)?)
}

/// The name of the database with this before `.from-version-`.
const COPY: &str = ".from-version-";

/// Where the database of this version is kept before it is upgraded.
fn copy_of(path: &Path, version: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!("{COPY}{version}"));
    name.into()
}

/// Keeps one copy of the database as it is now, before an upgrade changes it. The caller holds the
/// right to write, so nothing changes it meanwhile.
fn copy_before_upgrade(path: &Path, version: usize) -> Result<()> {
    let copy = copy_of(path, version);
    let mut partial = copy.clone().into_os_string();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    match fs::remove_file(&partial) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(at(&partial)(error)),
        _ => {}
    }
    let written = Connection::open(path)
        .and_then(|other| other.execute("VACUUM INTO ?", [partial.to_string_lossy()]));
    if let Err(error) = written {
        // Half a copy is of no use.
        let _ = fs::remove_file(&partial);
        return Err(Error::Failed(format!(
            "Flab couldn't copy {} before upgrading it, so it left it as it was: {error}. Free some \
             space and start Flab again",
            path.display()
        )));
    }
    fs::set_permissions(&partial, fs::Permissions::from_mode(0o600)).map_err(at(&partial))?;
    // Before the database changes, it is really on the disk.
    let file = fs::File::open(&partial).map_err(at(&partial))?;
    file.sync_all().map_err(at(&partial))?;
    fs::rename(&partial, &copy).map_err(at(&copy))?;
    lines::sync_folder(path.parent().unwrap_or(Path::new(".")))?;
    remove_copies(path, Some(&copy))
}

fn remove_copies(path: &Path, keep: Option<&Path>) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return Ok(());
    };
    let begins = format!("{name}{COPY}");
    for entry in fs::read_dir(folder).map_err(at(folder))? {
        let entry = entry.map_err(at(folder))?;
        let is_copy = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(&begins));
        if is_copy && keep != Some(entry.path().as_path()) {
            match fs::remove_file(entry.path()) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(at(&entry.path())(error));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn newer(path: &Path, version: usize) -> Error {
    let mine = MIGRATIONS.len();
    let back = (1..=mine)
        .rev()
        .map(|version| copy_of(path, version))
        .find(|copy| copy.is_file())
        .map(|copy| {
            format!(
                " To go back to an older Flab instead, stop Flab, remove {name}-wal and {name}-shm if \
                 they are there, and put {} in the place of {name}; pages sign in again.",
                copy.display(),
                name = path.file_name().unwrap_or_default().display()
            )
        })
        .unwrap_or_default();
    Error::Failed(format!(
        "{} was written by a newer version of Flab (version {version} of the database, and this one \
         knows up to {mine}), so this one leaves it as it is. Use the newer Flab.{back}",
        path.display()
    ))
}

fn migrate(db: &mut Connection, path: &Path, work: &Path) -> Result<()> {
    // Every command opens the index, so only an old one makes it wait for the right to write.
    let version: usize = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version == MIGRATIONS.len() {
        return Ok(());
    }
    let index = write(db)?;
    let version: usize = index.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let missing = MIGRATIONS
        .get(version..)
        .ok_or_else(|| newer(path, version))?;
    // A new database has nothing to keep.
    if version > 0 && !missing.is_empty() {
        copy_before_upgrade(path, version)?;
    }
    for (number, migration) in (version + 1..).zip(missing) {
        index.execute_batch(migration)?;
        if number == WORK_HAS_FILES {
            move_work(&index, work)?;
        }
    }
    if version == 0 {
        index.execute("INSERT INTO flab VALUES (?)", [new_id()?])?;
    }
    index.pragma_update(None, "user_version", MIGRATIONS.len())?;
    Ok(index.commit()?)
}

/// Gives each work item of an older Flab a file.
///
/// The old table goes away only together with everything else in this transaction, and by then all
/// files are on the device. If this ends half way, the next one finds the table as it was, and the
/// files that were made. It leaves those alone, because someone may have changed them since.
///
/// An older Flab that is still running can't add an item without a file afterwards. It fails, because
/// its table is gone.
fn move_work(index: &Connection, dir: &Path) -> Result<()> {
    let mut query = index.prepare("SELECT id, json FROM work ORDER BY created, id")?;
    let old = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let old = old.collect::<rusqlite::Result<Vec<(String, String)>>>()?;
    for (id, json) in old {
        let content = match serde_json::from_str::<WorkThen>(&json) {
            Ok(work) => lines::to_line(&first_line(&work)),
            // It is kept as it is, and shown as damaged.
            Err(_) => json.into_bytes(),
        };
        work_file::create_unlisted(dir, &id, &content)?;
        let stamp = work_file::stamp(dir, &id);
        let work = work_file::read(dir, &id)?.work(&id);
        // It isn't new to anyone, so this announces nothing.
        put_work(index, &work, &stamp.unwrap_or_default())?;
    }
    // Also those that an earlier attempt made.
    lines::sync_folder(dir)?;
    Ok(index.execute_batch("DROP TABLE work")?)
}

fn first_line(work: &WorkThen) -> Line {
    let mut fields = Fields::new();
    fields.insert("text".to_owned(), work.text.clone().into());
    if let Some(product) = &work.product {
        fields.insert("product".to_owned(), product.clone().into());
    }
    if let Some(source) = &work.source {
        let source = serde_json::to_value(source).expect("it is valid JSON");
        fields.insert("source".to_owned(), source);
    }
    Line {
        at: work.created,
        kind: CREATED.to_owned(),
        by: work.created_by.clone(),
        fields,
    }
}

/// The work items whose file in this folder isn't as the table last saw it, with its new stamp.
/// Without one, the file is gone.
fn changed_files(
    index: &Connection,
    table: &str,
    dir: &Path,
    stamp: fn(&Path, &str) -> Option<String>,
) -> Result<Vec<(String, Option<String>)>> {
    let mut query = index.prepare_cached(&format!("SELECT id, stamp FROM {table}"))?;
    let seen = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut seen = seen.collect::<rusqlite::Result<HashMap<String, String>>>()?;
    let mut changed = Vec::new();
    let entries = match fs::read_dir(dir) {
        // It is made with the first file.
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        entries => Some(entries.map_err(at(dir))?),
    };
    for entry in entries.into_iter().flatten() {
        let name = entry.map_err(at(dir))?.file_name();
        let Some(id) = name.to_str().and_then(work_file::id_of) else {
            continue;
        };
        let Some(stamp) = stamp(dir, id) else {
            continue;
        };
        if seen.remove(id).as_ref() != Some(&stamp) {
            changed.push((id.to_owned(), Some(stamp)));
        }
    }
    changed.extend(seen.into_keys().map(|id| (id, None)));
    Ok(changed)
}

/// Makes the index say about a work item what its file says. `stamp` is from before this reads it.
fn update_work(index: &Connection, folders: &Folders, id: &str, stamp: Option<&str>) -> Result<()> {
    let reference = Ref::work(id);
    let Some(stamp) = stamp else {
        index.execute("DELETE FROM work_item WHERE id = ?", [id])?;
        // A run still has a copy, from which a new index would make it again. So does this one.
        let query = "SELECT id FROM run WHERE work = ? ORDER BY created DESC";
        let mut runs = index.prepare_cached(query)?;
        let runs = runs.query_map([id], |row| row.get::<_, String>(0))?;
        for run in runs.collect::<rusqlite::Result<Vec<_>>>()? {
            if let Ok(origin) = Origin::load(&folders.runs.join(run))
                && let Some(work) = &origin.work
                && work.reference.id == id
                && restore(index, folders, work)?
            {
                return Ok(());
            }
        }
        return announce(index, "work.removed", &reference);
    };
    let work = match work_file::read(&folders.work, id) {
        Ok(record) => record.work(id),
        Err(error) => {
            let mut work = work_file::Record::default().work(id);
            work.problems = vec![error.to_string()];
            work
        }
    };
    let query = "SELECT json FROM work_item WHERE id = ?";
    let before: Option<String> = index.query_row(query, [id], |row| row.get(0)).optional()?;
    put_work(index, &work, stamp)?;
    match before {
        None => announce(index, work_file::CREATED, &reference),
        Some(before) if before != to_json(&work) => announce(index, work_file::CHANGED, &reference),
        Some(_) => Ok(()),
    }
}

/// The same for the notes of one. They belong to the item, so that is what changed.
fn update_notes(index: &Connection, dir: &Path, id: &str, stamp: Option<&str>) -> Result<()> {
    let now = stamp.and_then(|_| notes::read(dir, id).ok()?.now());
    let before = notes_of(index, id)?;
    match stamp {
        None => index.execute("DELETE FROM notes WHERE id = ?", [id])?,
        Some(stamp) => index.execute(
            "INSERT OR REPLACE INTO notes (id, stamp, json) VALUES (?, ?, ?)",
            [id, stamp, &to_json(&now)],
        )?,
    };
    if now == before {
        return Ok(());
    }
    announce(index, "notes.changed", &Ref::work(id))
}

fn notes_of(index: &Connection, id: &str) -> Result<Option<NotesNow>> {
    let mut query = index.prepare_cached("SELECT json FROM notes WHERE id = ?")?;
    let now = query.query_row([id], json::<Option<NotesNow>>).optional()?;
    Ok(now.flatten())
}

fn put_work(index: &Connection, work: &Work, stamp: &str) -> Result<()> {
    index.execute(
        "INSERT OR REPLACE INTO work_item (id, created, stamp, json) VALUES (?, ?, ?, ?)",
        params![
            work.reference.id,
            work.created.map(sortable),
            stamp,
            to_json(work)
        ],
    )?;
    Ok(())
}

/// Makes sure that the work item of a run is there. Its file is made after the run's folder got its
/// place, so a crash in between leaves this to whoever looks next. Returns whether it is there.
fn restore(index: &Connection, folders: &Folders, work: &WorkThen) -> Result<bool> {
    let id = &work.reference.id;
    // The engine can write to the folder of its run, so this can be anything.
    if !flab_local::is_id(id) {
        return Ok(false);
    }
    let query = "SELECT count(*) > 0 FROM work_item WHERE id = ?";
    if index.query_row(query, [id], |row| row.get(0))? {
        return Ok(true);
    }
    work_file::create(&folders.work, id, &lines::to_line(&first_line(work)))?;
    let stamp = work_file::stamp(&folders.work, id);
    update_work(index, folders, id, Some(&stamp.unwrap_or_default()))?;
    Ok(true)
}

fn find_work(index: &Connection, id: &str) -> Result<Option<Work>> {
    let query = "SELECT json FROM work_item WHERE id = ?";
    let work = index.query_row(query, [id], json).optional()?;
    work.map(|work| with_suggestion(index, work)).transpose()
}

/// Flab never closes an item because a run finished. It only says when that may make sense.
fn with_suggestion(index: &Connection, mut work: Work) -> Result<Work> {
    if work.state == WorkState::Closed {
        return Ok(work);
    }
    let mut query = index.prepare_cached("SELECT summary FROM run WHERE work = ?")?;
    let runs = query.query_map([&work.reference.id], json::<Summary>)?;
    let mut runs = runs.collect::<rusqlite::Result<Vec<_>>>()?;
    // What was checked is there already, so that says nothing about whether the work is done.
    runs.retain(|run| run.of.is_none());
    if runs.iter().any(|run| run.ended.is_none()) {
        return Ok(work);
    }
    let succeeded = |run: &Summary| {
        let result = RunResult::Succeeded;
        matches!(&run.state, State::Finished { result: actual, .. } if *actual == result)
    };
    let last = runs.into_iter().max_by_key(|run| run.ended);
    work.closing_suggested_by = last
        .filter(|run| succeeded(run) && run.ended > work.changed)
        .map(|run| run.reference);
    Ok(work)
}

/// The runs or conversations whose folder isn't as the index last saw it, with its new stamp. Without
/// one, the folder is gone.
fn changed(
    index: &Connection,
    table: &str,
    runs: &Path,
    heard: &mut HashMap<String, u64>,
    stamp: fn(&Path) -> Stamp,
) -> Result<Vec<(String, Option<Stamp>)>> {
    let mut query = index.prepare_cached(&format!("SELECT id, stamp FROM {table}"))?;
    let seen = query.query_map([], |row| Ok((row.get(0)?, parse(row, 1)?)))?;
    let mut seen = seen.collect::<rusqlite::Result<HashMap<String, Stamp>>>()?;
    let mut changed = Vec::new();
    for entry in fs::read_dir(runs).map_err(at(runs))? {
        let entry = entry.map_err(at(runs))?;
        // The hidden ones are being prepared. An id goes into paths and addresses, and an engine
        // can write to a folder of Flab's, so one with another name is none.
        let id = entry.file_name().into_string().ok();
        let Some(id) = id.filter(|id| flab_local::is_id(id) && entry.path().is_dir()) else {
            continue;
        };
        let stamp = stamp(&entry.path());
        if let Some(before) = seen.remove(&id) {
            if before == stamp {
                continue;
            }
            let known = heard.get(&id).copied().unwrap_or(0).max(before.length);
            if folder::only_talk(&entry.path(), &before, &stamp, known) {
                heard.insert(id, stamp.length);
                continue;
            }
        }
        heard.remove(&id);
        changed.push((id, Some(stamp)));
    }
    changed.extend(seen.into_keys().map(|id| (id, None)));
    Ok(changed)
}

/// Makes the index say about a run what its folder says. `stamp` is from before this reads the
/// folder, so whatever happens meanwhile is noticed the next time.
fn update(index: &Connection, folders: &Folders, id: &str, stamp: Option<&Stamp>) -> Result<()> {
    let Some(stamp) = stamp else {
        let query = "SELECT work FROM run WHERE id = ?";
        let work: Option<String> = index.query_row(query, [id], |row| row.get(0))?;
        let suggested = suggestion(index, work.as_deref())?;
        index.execute("DELETE FROM run WHERE id = ?", [id])?;
        announce(index, "run.removed", &Ref::run(id))?;
        return announce_suggestion(index, work.as_deref(), &suggested);
    };
    let folder = folder::read(&folders.runs.join(id), id);
    if let Some(origin) = &folder.origin
        && origin.tool.is_none()
        && let Some(work) = &origin.work
    {
        restore(index, folders, work)?;
    }
    let work = folder
        .run
        .summary
        .work
        .as_ref()
        .map(|work| work.id.as_str());
    let suggested = suggestion(index, work)?;
    let now = (to_json(&folder.run.summary), folder.steps);
    let query = "SELECT summary, steps FROM run WHERE id = ?";
    let before: Option<(String, usize)> = index
        .query_row(query, [id], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    index.execute(
        "INSERT OR REPLACE INTO run
         (id, work, product, key, created, stamp, steps, summary, fields)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            id,
            work,
            folder.run.summary.product,
            folder
                .origin
                .as_ref()
                .and_then(|origin| origin.key.as_ref()),
            folder.run.summary.created.map(sortable),
            to_json(stamp),
            now.1,
            now.0,
            to_json(&query::run_fields(&folder.run)),
        ],
    )?;
    match before {
        None => announce(index, "run.created", &Ref::run(id))?,
        Some(before) if before != now => announce(index, "run.changed", &Ref::run(id))?,
        Some(_) => {}
    }
    announce_suggestion(index, work, &suggested)
}

/// The same for a conversation.
fn update_conversation(
    index: &Connection,
    all: &Path,
    watches: &mut Watches,
    id: &str,
    stamp: Option<&Stamp>,
) -> Result<()> {
    let reference = Ref::conversation(id);
    let Some(stamp) = stamp else {
        watches.forget(id);
        index.execute("DELETE FROM conversation WHERE id = ?", [id])?;
        index.execute("DELETE FROM conversation_words WHERE id = ?", [id])?;
        return announce(index, "conversation.removed", &reference);
    };
    let dir = all.join(id);
    let (conversation, key) = conversations::read(watches.look(&dir, id), &dir, id);
    let now = to_json(&conversation);
    // A list reads the summary of every conversation to give some of them, so the long words are
    // apart. See `Index::add_words`.
    let mut summary = conversation.summary.clone();
    (summary.wanted, summary.came) = (None, None);
    let query = "SELECT json FROM conversation WHERE id = ?";
    let before: Option<String> = index.query_row(query, [id], |row| row.get(0)).optional()?;
    index.execute(
        "INSERT OR REPLACE INTO conversation (id, key, created, stamp, summary, json)
         VALUES (?, ?, ?, ?, ?, ?)",
        params![
            id,
            key,
            conversation.summary.started.map(sortable),
            to_json(stamp),
            to_json(&summary),
            now,
        ],
    )?;
    let words = &conversation.summary;
    index.execute(
        "INSERT OR REPLACE INTO conversation_words (id, wanted, came, beginning) VALUES (?, ?, ?, ?)",
        params![id, words.wanted, words.came, words.beginning],
    )?;
    match before {
        None => announce(index, "conversation.created", &reference),
        Some(before) if before != now => announce(index, "conversation.changed", &reference),
        Some(_) => Ok(()),
    }
}

fn conversation_of(index: &Connection, key: &str) -> Result<Option<String>> {
    let query = "SELECT id FROM conversation WHERE key = ?";
    let id = index.query_row(query, [key], |row| row.get(0));
    Ok(id.optional()?)
}

fn suggestion(index: &Connection, work: Option<&str>) -> Result<Option<Ref>> {
    let work = work.map(|id| find_work(index, id)).transpose()?.flatten();
    Ok(work.and_then(|work| work.closing_suggested_by))
}

/// What a work item says about closing can change with its runs, although its file is the same.
fn announce_suggestion(index: &Connection, work: Option<&str>, before: &Option<Ref>) -> Result<()> {
    match work {
        Some(id) if suggestion(index, work)? != *before => {
            announce(index, work_file::CHANGED, &Ref::work(id))
        }
        _ => Ok(()),
    }
}

pub fn announce(index: &Connection, kind: &str, reference: &Ref) -> Result<()> {
    index.execute(
        "INSERT INTO change (type, ref, at) VALUES (?, ?, ?)",
        [kind, &to_json(reference), &to_json(&Timestamp::now())],
    )?;
    Ok(())
}

fn run_of(index: &Connection, key: &str) -> Result<Option<String>> {
    let query = "SELECT id FROM run WHERE key = ?";
    let id = index.query_row(query, [key], |row| row.get(0));
    Ok(id.optional()?)
}

/// With a fixed number of digits, so that the order of the texts is the order in time.
pub fn sortable(time: Timestamp) -> String {
    format!("{time:.9}")
}

pub fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("it is valid JSON")
}

pub fn json<T: DeserializeOwned>(row: &Row<'_>) -> rusqlite::Result<T> {
    parse(row, 0)
}

fn parse<T: DeserializeOwned>(row: &Row<'_>, column: usize) -> rusqlite::Result<T> {
    let text = row.get_ref(column)?.as_str()?;
    serde_json::from_str(text).map_err(|error| {
        let kind = rusqlite::types::Type::Text;
        rusqlite::Error::FromSqlConversionFailure(column, kind, Box::new(error))
    })
}

#[cfg(test)]
mod tests {
    use flab_runner::asker::Asker;

    use super::*;

    fn work(id: &str) -> Line {
        let fields = [("text".to_owned(), id.into())];
        Line::new(CREATED, &Asker::command(), fields.into_iter().collect())
    }

    /// Somebody else holds the only right to write for longer than SQLite waits by itself.
    #[test]
    fn a_command_waits_while_another_one_writes_and_opening_needs_no_right_to_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flab.db");
        let mut index = Index::open(&path).unwrap();
        let (ready, taken) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            let path = &path;
            scope.spawn(move || {
                let mut other = Connection::open(path).unwrap();
                let held = write(&mut other).unwrap();
                ready.send(()).unwrap();
                std::thread::sleep(Duration::from_secs(8));
                drop(held);
            });
            taken.recv().unwrap();
            let before = std::time::Instant::now();
            drop(Index::open(path).unwrap());
            assert!(before.elapsed() < Duration::from_secs(1));
            index.add_work("one", &work("one")).unwrap();
        });
    }

    #[test]
    fn opening_again_changes_nothing_and_a_newer_index_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flab.db");
        let mut index = Index::open(&path).unwrap();
        index.add_work("one", &work("one")).unwrap();
        let cursor = index.changes(None).unwrap().cursor;
        assert_eq!(Index::open(&path).unwrap().works().unwrap().len(), 1);
        assert_eq!(index.changes(None).unwrap().cursor, cursor);

        let newer = MIGRATIONS.len() + 1;
        index.db.pragma_update(None, "user_version", newer).unwrap();
        let error = Index::open(&path).err().unwrap().to_string();
        assert!(error.contains("newer version of Flab"), "{error}");
        assert!(error.contains("Use the newer Flab"), "{error}");
        // Nothing was changed, so the newer one still reads it.
        let db = Connection::open(&path).unwrap();
        let kept: usize = db
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(kept, newer);
    }

    #[test]
    fn an_upgrade_copies_the_database_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("flab.db");
        drop(older(dir.path(), &[("one", &old_json("one"))]));
        fs::write(dir.path().join("flab.db.from-version-1"), "an earlier one").unwrap();
        let mut index = Index::open(&path).unwrap();
        index.sync().unwrap();
        let copy = dir.path().join("flab.db.from-version-2");
        let db = Connection::open(&copy).unwrap();
        let count = |sql: &str| db.query_row(sql, [], |row| row.get::<_, usize>(0)).unwrap();
        assert_eq!(count("PRAGMA user_version"), 2);
        assert_eq!(count("SELECT count(*) FROM work"), 1);
        assert!(
            !dir.path().join("flab.db.from-version-1").exists(),
            "one is kept"
        );

        // It is what somebody goes back to, and a newer database says so.
        index.db.pragma_update(None, "user_version", 99).unwrap();
        let error = Index::open(&path).err().unwrap().to_string();
        assert!(error.contains("from-version-2"), "{error}");
        // With what a crash leaves next to it, the newer one would come back.
        assert!(error.contains("flab.db-wal"), "{error}");

        // What somebody deletes is really gone, also from the copy.
        index.vacuum().unwrap();
        assert!(!copy.exists());
    }

    #[test]
    fn a_cursor_misses_nothing_and_one_from_elsewhere_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        let mut index = Index::open(&dir.path().join("flab.db")).unwrap();
        let start = index.changes(None).unwrap();
        assert!(start.reset);
        for number in 0..BATCH + 1 {
            let id = number.to_string();
            index.add_work(&id, &work(&id)).unwrap();
        }
        let first = index.changes(Some(&start.cursor)).unwrap();
        assert!(!first.reset);
        assert_eq!(first.changes.len(), BATCH);
        let second = index.changes(Some(&first.cursor)).unwrap();
        assert_eq!(second.changes.len(), 1);
        assert_eq!(second.changes[0].reference, Ref::work(&BATCH.to_string()));
        let third = index.changes(Some(&second.cursor)).unwrap();
        assert_eq!((third.changes.len(), third.reset), (0, false));

        let other = Index::open(&dir.path().join("other.db")).unwrap();
        for cursor in [
            second.cursor.as_str(),
            "",
            "x-1",
            &format!("{}-99", other.epoch),
        ] {
            assert!(other.changes(Some(cursor)).unwrap().reset, "{cursor}");
        }
    }

    /// A data folder as the version before work items had files left it.
    fn older(dir: &Path, items: &[(&str, &str)]) -> Connection {
        let db = Connection::open(dir.join("flab.db")).unwrap();
        db.execute_batch(MIGRATIONS[0]).unwrap();
        db.execute_batch(MIGRATIONS[1]).unwrap();
        db.execute("INSERT INTO flab VALUES ('old')", []).unwrap();
        for (number, (id, json)) in items.iter().enumerate() {
            let created = format!("2026-01-0{}T00:00:00.000000000Z", number + 1);
            db.execute(
                "INSERT INTO work VALUES (?, ?, ?)",
                [*id, created.as_str(), *json],
            )
            .unwrap();
        }
        db.execute(
            "INSERT INTO change (type, ref, at) VALUES ('work.created', '{}', '')",
            [],
        )
        .unwrap();
        db.pragma_update(None, "user_version", 2).unwrap();
        db
    }

    fn old_json(id: &str) -> String {
        format!(
            r#"{{"ref":{{"connection":"local","kind":"flab/work","id":"{id}"}},"title":"Do {id}","text":"Do {id}\nplease","product":"shop","created":"2026-01-01T00:00:00Z"}}"#
        )
    }

    #[test]
    fn the_items_of_an_older_flab_get_files() {
        let dir = tempfile::tempdir().unwrap();
        let old = older(dir.path(), &[("a", &old_json("a")), ("b", "damaged")]);
        let path = dir.path().join("flab.db");
        let mut index = Index::open(&path).unwrap();
        let check = |index: &mut Index| {
            index.sync().unwrap();
            let work = index.work("a").unwrap().unwrap();
            assert_eq!(
                (
                    work.title.as_str(),
                    work.text.as_str(),
                    work.product.as_deref()
                ),
                ("Do a", "Do a\nplease", Some("shop"))
            );
            assert_eq!(work.created.unwrap().to_string(), "2026-01-01T00:00:00Z");
            // Nobody wrote down who created it.
            assert_eq!((work.created_by, work.revision), (None, 1));
            let damaged = index.work("b").unwrap().unwrap();
            assert_eq!(damaged.problems.len(), 1);
            assert_eq!(index.works().unwrap().len(), 2);
        };
        check(&mut index);
        // Whoever listens has seen these items, and goes on from the same cursor.
        let changes = index.changes(Some("old-1")).unwrap();
        assert_eq!((changes.reset, changes.changes.len()), (false, 0));
        let kept = fs::read_to_string(dir.path().join("work/b.jsonl")).unwrap();
        assert_eq!(kept, "damaged");

        // An older Flab that still runs can't write where nobody looks.
        let insert = "INSERT INTO work VALUES ('c', '', '')";
        assert!(old.execute(insert, []).is_err());
        // And a new index has the same.
        drop((index, old));
        fs::remove_file(&path).unwrap();
        check(&mut Index::open(&path).unwrap());
    }

    /// Version 9 lets a query ask which branch a run left. An index from before has each run's
    /// fields without it, and a folder that hasn't changed since wouldn't be read again.
    #[test]
    fn the_runs_of_an_older_index_are_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("runs/a");
        fs::create_dir_all(&folder).unwrap();
        let path = dir.path().join("flab.db");
        let db = Connection::open(&path).unwrap();
        for migration in &MIGRATIONS[..8] {
            db.execute_batch(migration).unwrap();
        }
        db.execute("INSERT INTO flab VALUES ('old')", []).unwrap();
        db.execute(
            "INSERT INTO run (id, stamp, steps, summary, fields) VALUES ('a', ?, 0, '{}', 'old')",
            [to_json(&folder::stamp(&folder))],
        )
        .unwrap();
        db.pragma_update(None, "user_version", 8).unwrap();
        drop(db);

        let mut index = Index::open(&path).unwrap();
        index.sync().unwrap();
        let fields: String = index
            .db
            .query_row("SELECT fields FROM run WHERE id = 'a'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_ne!(fields, "old");
    }

    #[test]
    fn the_conversations_of_an_older_index_are_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("conversations/c");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("conversation.json"), "{}").unwrap();
        let path = dir.path().join("flab.db");
        let db = Connection::open(&path).unwrap();
        for migration in &MIGRATIONS[..12] {
            db.execute_batch(migration).unwrap();
        }
        db.execute("INSERT INTO flab VALUES ('old')", []).unwrap();
        db.execute(
            "INSERT INTO conversation (id, stamp, summary, json) VALUES ('c', ?, 'old', '{}')",
            [to_json(&folder::talk_stamp(&folder))],
        )
        .unwrap();
        db.pragma_update(None, "user_version", 12).unwrap();
        drop(db);

        let mut index = Index::open(&path).unwrap();
        index.sync().unwrap();
        let summary: String = index
            .db
            .query_row(
                "SELECT summary FROM conversation WHERE id = 'c'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_ne!(summary, "old");
    }

    #[test]
    fn a_folder_whose_name_is_no_id_is_no_run_and_no_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let strange = r#"x"><img src=y>"#;
        for kind in ["runs", "conversations"] {
            for name in ["fine", strange] {
                fs::create_dir_all(dir.path().join(kind).join(name)).unwrap();
            }
        }
        let mut index = Index::open(&dir.path().join("flab.db")).unwrap();
        index.sync().unwrap();
        for table in ["run", "conversation"] {
            let query = format!("SELECT id FROM {table}");
            let mut query = index.db.prepare(&query).unwrap();
            let ids = query.query_map([], |row| row.get::<_, String>(0)).unwrap();
            let ids: Vec<String> = ids.collect::<rusqlite::Result<_>>().unwrap();
            assert_eq!(ids, ["fine"], "{table}");
        }
    }

    #[test]
    fn a_move_to_files_that_ends_half_way_loses_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let ids = ["a", "b", "c", "d", "e"];
        let items = ids.map(|id| (id, old_json(id)));
        let items = items.each_ref().map(|(id, json)| (*id, json.as_str()));
        let old = older(dir.path(), &items);
        let path = dir.path().join("flab.db");
        // With this in the way, it returns after two files.
        let obstacle = dir.path().join("work/c.jsonl");
        fs::create_dir_all(&obstacle).unwrap();
        assert!(Index::open(&path).is_err());

        let count = |query: &str| -> usize { old.query_row(query, [], |row| row.get(0)).unwrap() };
        assert_eq!(count("SELECT count(*) FROM work"), ids.len());
        assert_eq!(count("PRAGMA user_version"), 2);
        let files = || fs::read_dir(dir.path().join("work")).unwrap().count();
        assert_eq!(files(), 3);

        // Meanwhile a file was changed, and something unfinished was left behind.
        let fields = Fields::from_iter([("next_step".to_owned(), "Ask".into())]);
        let line = Line::new(work_file::CHANGED, &Asker::command(), fields);
        work_file::change(&dir.path().join("work"), "a", |_| Ok(Some(line))).unwrap();
        fs::write(dir.path().join("work/.new-x"), "{").unwrap();
        fs::remove_dir(&obstacle).unwrap();

        let mut index = Index::open(&path).unwrap();
        index.sync().unwrap();
        let mut works = index.works().unwrap();
        works.sort_by(|a, b| a.text.cmp(&b.text));
        let found = works.iter().map(|work| work.reference.id.as_str());
        assert_eq!(found.collect::<Vec<_>>(), ids);
        assert!(works.iter().all(|work| work.problems.is_empty()));
        assert_eq!(works[0].next_step.as_deref(), Some("Ask"));
        assert_eq!(files(), ids.len() + 1);
    }
}
