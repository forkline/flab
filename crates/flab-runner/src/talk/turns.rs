//! The change of a conversation and of each of its turns, from the trees that the runner keeps.
//! See `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.
//!
//! A change between two trees says what is different, and not who made it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use tokio::time::{Instant, timeout, timeout_at};

use super::said::{Conversation, Place};
use crate::git::trees::{self, Folder, LeftOut, Store, Taken};
use crate::record::{self, Event, Moment};
use crate::{Error, Result};

/// As many files of a change are named.
const FILES: usize = 1_000;
/// As long as a patch can be.
const PATCH: usize = 4_000_000;
/// How long reading a change may take.
const LIMIT: Duration = Duration::from_secs(60);
/// The tree with nothing in it, which Git knows without having it.
const EMPTY: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// What is different between two trees.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Changes {
    pub files: Vec<ChangedFile>,
    /// How many more there are.
    pub more_files: usize,
    /// The end of the id of the patch, as evidence of the conversation.
    #[serde(skip)]
    pub patch: Option<String>,
    /// The patch ends early: it would be longer than 4 MB.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    /// What the folder has at the end that isn't in the trees, apart from what Git ignores.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
    /// Why there is nothing to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// What else is known about it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChangedFile {
    pub path: String,
    /// `added`, `changed` or `removed`.
    pub change: &'static str,
    /// Lines. Missing for a binary file, and for one that isn't shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub binary: bool,
    /// Its content isn't in the trees: see [`Changes::left_out`].
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_shown: bool,
    /// It changed also while no turn ran.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub between_turns: bool,
}

/// Where the folder of a conversation is, for a tree of it. `base` is the commit of the copy with
/// the files that were taken along.
async fn folder(dir: &Path, place: &Place, base: Option<&str>) -> Result<Folder> {
    let own = |top: PathBuf, tracked: Option<String>| Folder {
        top,
        sha256: tracked.as_ref().is_some_and(|commit| commit.len() == 64),
        tracked,
        objects: None,
        excluded: None,
    };
    Ok(match place {
        Place::Copy { commit, .. } => Folder {
            objects: Some(dir.join("repo.git/objects")),
            excluded: Some(dir.join("repo.git/info/exclude")),
            ..own(
                dir.join("worktree"),
                Some(base.unwrap_or(commit).to_owned()),
            )
        },
        Place::Folder { path, .. } => trees::checkout(dir, path).await?,
        Place::Empty => own(dir.join("files"), None),
    })
}

/// For a private copy that was just made, before anything works in it. Nothing is lost if it
/// fails: the first tree then reads all files.
pub(super) async fn begin(dir: &Path, place: &Place, base: Option<&str>) {
    let Place::Copy { included, .. } = place else {
        return;
    };
    let begun = async {
        let folder = folder(dir, place, base).await?;
        Store::new(dir).begin(&folder, included).await
    };
    if let Ok(Err(error)) = timeout(LIMIT, begun).await {
        eprintln!("flab: the files of the copy couldn't be noted: {error}");
    }
}

/// Keeps a tree of the folder, and gives up soon after `until`.
pub(super) async fn take(
    dir: PathBuf,
    place: Place,
    base: Option<String>,
    until: Instant,
) -> Result<Taken> {
    let take = async {
        let folder = folder(&dir, &place, base.as_deref()).await?;
        Store::new(&dir).take(&folder, until).await
    };
    let slow = || Error::Invalid("it took too long".into());
    timeout_at(until + Duration::from_secs(1), take)
        .await
        .map_err(|_| slow())?
}

/// A tree that was kept, or the one that the conversation began with.
#[derive(Clone)]
struct Point {
    turn: u32,
    moment: Moment,
    tree: String,
    busy: bool,
    left_out: Vec<LeftOut>,
}

/// What the record says of trees and turns.
#[derive(Default)]
struct History {
    points: Vec<Point>,
    /// The reason of the latest failure for each turn and moment.
    failed: BTreeMap<(u32, bool), String>,
    /// The tree of the private copy as it was made.
    made: Option<String>,
    turns: u32,
    /// The latest turn has no end yet.
    goes_on: bool,
}

impl History {
    fn read(dir: &Path) -> Result<Self> {
        let mut history = Self::default();
        let events = match record::read(dir) {
            // No runner wrote anything yet.
            Err(Error::File { source, .. }) if source.kind() == ErrorKind::NotFound => Vec::new(),
            events => events?,
        };
        for (_, event) in events {
            match event {
                Event::WorktreeCreated { tree, .. } => history.made = Some(tree),
                Event::MessageSending { turn, .. } => {
                    history.turns = turn;
                    history.goes_on = true;
                }
                Event::TurnEnded { .. }
                | Event::TurnInterrupted { .. }
                | Event::RunnerStarted { .. } => history.goes_on = false,
                Event::TreeKept {
                    turn,
                    moment,
                    tree,
                    busy,
                    left_out,
                } => history.points.push(Point {
                    turn,
                    moment,
                    tree,
                    busy,
                    left_out,
                }),
                Event::TreeFailed {
                    turn,
                    moment,
                    reason,
                } => {
                    let at = (turn, moment == Moment::After);
                    history.failed.insert(at, reason);
                }
                _ => {}
            }
        }
        Ok(history)
    }

    fn point(&self, turn: u32, moment: Moment) -> Option<&Point> {
        let mut points = self.points.iter().rev();
        points.find(|point| point.turn == turn && point.moment == moment)
    }

    /// Where the change of a turn ends.
    fn end(&self, turn: u32) -> Option<&Point> {
        let after = self.point(turn, Moment::After);
        after.or_else(|| self.point(turn + 1, Moment::Before))
    }

    /// What the conversation began with, if it is known without a tree of the runner's.
    fn start(&self, place: &Place) -> Option<Point> {
        let tree = match place {
            Place::Copy { .. } => self.made.clone()?,
            Place::Empty => EMPTY.to_owned(),
            Place::Folder { .. } => return None,
        };
        Some(Point {
            turn: 1,
            moment: Moment::Before,
            tree,
            busy: false,
            left_out: Vec::new(),
        })
    }

    /// Where the folder was when the turn began to be counted, and where the one before ended.
    fn between(&self, turn: u32, place: &Place) -> Option<(Point, Point)> {
        let before = self.point(turn, Moment::Before)?.clone();
        let ended = match turn {
            1 => self.start(place),
            _ => self.end(turn - 1).cloned(),
        };
        Some((ended?, before))
    }

    fn why_missing(&self, turn: u32, moment: Moment) -> String {
        match self.failed.get(&(turn, moment == Moment::After)) {
            Some(reason) => format!("no tree was kept: {reason}"),
            None => "no tree was kept, as for turns from before Flab kept them".to_owned(),
        }
    }
}

fn borrowed_of(folder: Result<Folder>) -> Option<PathBuf> {
    // Without it, what didn't change is all that may be missed.
    folder.ok().and_then(|folder| folder.objects)
}

/// The change of one turn, or with no turn all of the conversation, as far as trees have it.
pub async fn changes(dir: &Path, turn: Option<u32>) -> Result<Changes> {
    let place = Conversation::load(dir)?.place;
    let history = History::read(dir)?;
    let mut changes = Changes::default();
    let (from, to) = match turn {
        Some(turn) => match of_turn(&history, &place, turn, &mut changes.notes) {
            Ok(points) => points,
            Err(missing) => {
                changes.missing = Some(missing);
                return Ok(changes);
            }
        },
        None => match of_all(&history, &place, &mut changes.notes) {
            Ok(points) => points,
            Err(missing) => {
                changes.missing = Some(missing);
                return Ok(changes);
            }
        },
    };
    let store = Store::new(dir);
    let borrowed = borrowed_of(folder(dir, &place, None).await);
    let borrowed = borrowed.as_deref();
    let compared = async {
        let mut outside = BTreeSet::new();
        let between: Vec<_> = match turn {
            Some(turn) => history.between(turn, &place).into_iter().collect(),
            None => (1..=history.turns)
                .filter_map(|turn| history.between(turn, &place))
                .collect(),
        };
        for (ended, before) in between {
            if ended.tree != before.tree || ended.left_out != before.left_out {
                let files = compare(&store, borrowed, &ended, &before).await?;
                outside.extend(files.into_iter().map(|file| file.path));
            }
        }
        if turn.is_some() && !outside.is_empty() {
            changes.notes.push(format!(
                "{} files changed while no turn ran, before this one. That isn't part of it",
                outside.len()
            ));
        }
        let mut files = compare(&store, borrowed, &from, &to).await?;
        let lines = match store.lines(borrowed, &from.tree, &to.tree).await {
            Ok(lines) => lines,
            Err(_) => {
                changes.missing = Some(GONE.to_owned());
                HashMap::new()
            }
        };
        for file in &mut files {
            file.between_turns = turn.is_none() && outside.contains(&file.path);
        }
        changes.more_files = files.len().saturating_sub(FILES);
        files.truncate(FILES);
        for file in &mut files {
            if !file.not_shown
                && let Some(lines) = lines.get(&file.path)
            {
                file.added = lines.map(|(added, _)| added);
                file.removed = lines.map(|(_, removed)| removed);
                file.binary = lines.is_none();
            }
        }
        changes.files = files;
        changes.left_out.clone_from(&to.left_out);
        if changes.missing.is_none() {
            let except = except(&[&from, &to]);
            let (_, cut) = store
                .patch(borrowed, &from.tree, &to.tree, &except, PATCH)
                .await?;
            changes.cut = cut;
            changes.patch = Some(format!("changes/{}-{}.diff", from.tree, to.tree));
        }
        Ok::<_, Error>(())
    };
    let compared = timeout(LIMIT, compared).await;
    match compared {
        Ok(Ok(())) => Ok(changes),
        // Such as trees that somebody removed.
        Ok(Err(_)) | Err(_) => Ok(Changes {
            missing: Some(GONE.to_owned()),
            ..Changes::default()
        }),
    }
}

const GONE: &str = "it can't be shown any more: what the trees name isn't all there";

fn of_turn(
    history: &History,
    place: &Place,
    turn: u32,
    notes: &mut Vec<String>,
) -> std::result::Result<(Point, Point), String> {
    if turn == 0 || turn > history.turns {
        return Err(format!("there is no turn {turn}"));
    }
    let from = match history.point(turn, Moment::Before) {
        Some(before) => before.clone(),
        None => {
            let earlier = match turn {
                1 => history.start(place),
                _ => history.point(turn - 1, Moment::After).cloned(),
            };
            let earlier = earlier.ok_or_else(|| history.why_missing(turn, Moment::Before))?;
            notes.push(
                "No tree was kept just before this turn, so this also has what changed before it"
                    .to_owned(),
            );
            earlier
        }
    };
    let goes_on = turn == history.turns && history.goes_on;
    let to = history.end(turn).ok_or_else(|| {
        if goes_on {
            "the turn isn't over".to_owned()
        } else {
            history.why_missing(turn, Moment::After)
        }
    })?;
    if goes_on {
        notes.push("The turn isn't over".to_owned());
    }
    if to.turn != turn {
        notes.push(
            "No tree was kept at its end, so this also has what changed until the next message"
                .to_owned(),
        );
    }
    if from.busy {
        notes.push(
            "Something else still worked when this turn began, so a part may be its work"
                .to_owned(),
        );
    }
    if to.turn == turn && to.busy {
        notes.push("Something still worked when the last tree of this turn was taken".to_owned());
    }
    Ok((from, to.clone()))
}

fn of_all(
    history: &History,
    place: &Place,
    notes: &mut Vec<String>,
) -> std::result::Result<(Point, Point), String> {
    let last = history.points.last().ok_or_else(|| {
        let reason = history.failed.values().next_back();
        match reason {
            Some(reason) => format!("no tree was kept: {reason}"),
            None => "no tree was kept for this conversation".to_owned(),
        }
    })?;
    let from = match history.start(place) {
        Some(start) => start,
        None => {
            let first = history.points.first().expect("there is a last one");
            if first.turn > 1 || first.moment == Moment::After {
                notes.push(format!(
                    "The first tree is from turn {}, so what changed before isn't here",
                    first.turn
                ));
            }
            first.clone()
        }
    };
    if history.turns > 0 && history.end(history.turns).is_none() {
        notes.push(
            "No tree was kept at the end of the last turn, so what it changed may not be here"
                .to_owned(),
        );
    }
    Ok((from, last.clone()))
}

/// The files that differ, also those whose content isn't in the trees.
async fn compare(
    store: &Store,
    borrowed: Option<&Path>,
    from: &Point,
    to: &Point,
) -> Result<Vec<ChangedFile>> {
    let differing = store.differing(borrowed, &from.tree, &to.tree).await?;
    let mut files: BTreeMap<String, (&'static str, bool)> = differing
        .into_iter()
        .map(|(path, letter)| {
            let change = match letter {
                'A' => "added",
                'D' => "removed",
                _ => "changed",
            };
            (String::from_utf8_lossy(&path).into_owned(), (change, false))
        })
        .collect();
    let notes = |point: &'_ Point| -> BTreeMap<String, String> {
        let all = point.left_out.iter();
        all.map(|one| (one.path.clone(), one.stamp.clone()))
            .collect()
    };
    let (before, after) = (notes(from), notes(to));
    for path in before.keys().chain(after.keys()) {
        if before.get(path) == after.get(path) {
            continue;
        }
        let change = if files.contains_key(path)
            || (before.contains_key(path) && after.contains_key(path))
        {
            "changed"
        } else if after.contains_key(path) {
            "added"
        } else {
            "removed"
        };
        files.insert(path.clone(), (change, true));
    }
    let files = files
        .into_iter()
        .map(|(path, (change, not_shown))| ChangedFile {
            path,
            change,
            added: None,
            removed: None,
            binary: false,
            not_shown,
            between_turns: false,
        });
    Ok(files.collect())
}

/// What a patch leaves out, because one side of it isn't in its tree.
fn except<'a>(points: &[&'a Point]) -> BTreeSet<&'a str> {
    let all = points.iter().flat_map(|point| &point.left_out);
    all.map(|one| one.path.as_str()).collect()
}

/// The patch with this name, `<from>-<to>.diff`, between two trees that the record has.
async fn patch(dir: &Path, name: &str) -> Result<String> {
    let missing = || Error::Invalid(format!("there is no change {name:?}"));
    let trees = name
        .strip_suffix(".diff")
        .and_then(|name| name.split_once('-'));
    let (from, to) = trees.ok_or_else(missing)?;
    let place = Conversation::load(dir)?.place;
    let history = History::read(dir)?;
    let start = history.start(&place);
    let point = |tree: &str| {
        let mut points = start.iter().chain(&history.points).rev();
        points.find(|point| point.tree == tree).ok_or_else(missing)
    };
    let (from, to) = (point(from)?, point(to)?);
    let store = Store::new(dir);
    if !store.exists() {
        return Err(missing());
    }
    let borrowed = borrowed_of(folder(dir, &place, None).await);
    let except = except(&[from, to]);
    let patch = store.patch(borrowed.as_deref(), &from.tree, &to.tree, &except, PATCH);
    match timeout(LIMIT, patch).await {
        Ok(Ok((patch, _))) => Ok(patch),
        _ => Err(Error::Invalid(GONE.to_owned())),
    }
}

/// The same, for whoever can't wait in an async way.
pub(super) fn patch_now(dir: &Path, name: &str) -> Result<String> {
    // A thread of its own, so that it doesn't matter where this is called from.
    std::thread::scope(|scope| {
        let reading = scope.spawn(|| {
            let mut runtime = tokio::runtime::Builder::new_current_thread();
            let runtime = runtime.enable_all().build();
            let runtime = runtime.map_err(|error| Error::Git(error.to_string()))?;
            runtime.block_on(patch(dir, name))
        });
        reading.join().expect("reading doesn't panic")
    })
}
