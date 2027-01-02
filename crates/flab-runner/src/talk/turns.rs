//! The change of a conversation and of each of its turns, from the trees that the runner keeps.
//! See `docs/decisions/0061-a-conversation.md#the-change-of-each-turn`.
//!
//! A change between two trees says what is different, and not who made it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::time::{Instant, timeout, timeout_at};

use super::said::{Conversation, Place};
use crate::git::trees::{self, Difference, Folder, LeftOut, Pace, Store, Taken};
use crate::git::{self, apart};
use crate::record::{self, Event, Moment, TREE_FORMAT, TreeMoment};
use crate::{Error, Result};

/// As many files of a change are named.
const FILES: usize = 1_000;
/// As many private files are named.
const NAMED: usize = 10;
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
    /// Of the whole conversation: no tree was kept at the end of its latest turn. While a turn
    /// works there is none yet, and right after it one can still come.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub behind: bool,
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
    /// A content of it isn't anywhere any more, as after Git cleaned up the repository that had it.
    /// So its lines aren't shown.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// It changed also while no turn ran.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub between_turns: bool,
    /// The end of the id of its lines, as evidence of the conversation: the file as the change
    /// ends with it. Only for a file that was changed and whose lines the patch can have.
    #[serde(skip)]
    pub lines: Option<String>,
}

/// The top folder and the Git folder of the repository that a person's own folder belongs to. Both
/// are written down when a conversation begins there. None if there is none that Flab can use, or
/// if its path can't be written down.
pub async fn repository_of(path: &Path) -> Option<(PathBuf, PathBuf)> {
    let path = path.to_owned();
    let place = apart(move || git::Place::of(&path)).await.ok()??;
    let (top, git_dir) = (place.top()?.to_owned(), place.git_dir().to_owned());
    let is_text = top.to_str().is_some() && git_dir.to_str().is_some();
    is_text.then_some((top, git_dir))
}

/// Where the folder of a conversation is, for a tree of it. `base` is the commit of the copy with
/// the files that were taken along.
pub(super) async fn folder(dir: &Path, place: &Place, base: Option<&str>) -> Result<Folder> {
    let own = |top: PathBuf, tracked: Option<String>| Folder {
        top,
        sha256: tracked.as_ref().is_some_and(|commit| commit.len() == 64),
        tracked,
        repository: None,
        place: None,
        excludes: None,
        is_copy: false,
    };
    Ok(match place {
        Place::Copy {
            repository, commit, ..
        } => Folder {
            repository: Some(dir.join("repo.git")),
            excludes: trees::excludes_of(repository).await,
            is_copy: true,
            ..own(
                dir.join("worktree"),
                Some(base.unwrap_or(commit).to_owned()),
            )
        },
        Place::Folder { path, top, git, .. } => {
            trees::checkout(path, top.as_deref(), git.as_deref()).await?
        }
        Place::Empty => own(dir.join("files"), None),
    })
}

/// Waits for a tree, and gives up soon after its time is over, which can become less meanwhile.
async fn in_time(taking: impl Future<Output = Result<Taken>>, pace: &Pace) -> Result<Taken> {
    let mut taking = std::pin::pin!(taking);
    loop {
        // What was read has to be written down.
        let end = pace.until() + Duration::from_secs(1);
        let look = end.min(Instant::now() + Duration::from_millis(100));
        match timeout_at(look, &mut taking).await {
            Ok(taken) => return taken,
            Err(_) if Instant::now() >= end => {
                return Err(Error::Invalid("it took too long".into()));
            }
            Err(_) => {}
        }
    }
}

/// The first tree of a private copy that was just made, before anything works in it. Nothing is
/// lost if it fails: the next one then reads all files. None for any other place.
pub(super) async fn begin(
    dir: PathBuf,
    place: Place,
    base: Option<String>,
    pace: Arc<Pace>,
) -> Option<Result<Taken>> {
    let Place::Copy { included, .. } = &place else {
        return None;
    };
    let begun = async {
        let folder = folder(&dir, &place, base.as_deref()).await?;
        Store::new(&dir).begin(&folder, included, &pace).await
    };
    Some(in_time(begun, &pace).await)
}

/// Keeps a tree of the folder.
pub(super) async fn take(
    dir: PathBuf,
    place: Place,
    base: Option<String>,
    pace: Arc<Pace>,
) -> Result<Taken> {
    let take = async {
        let folder = folder(&dir, &place, base.as_deref()).await?;
        Store::new(&dir).take(&folder, &pace).await
    };
    in_time(take, &pace).await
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
    /// The folder as going back left it, each after as many turns as there were then.
    restored: Vec<Point>,
    /// The latest of `points` and `restored`, but for the beginning.
    last: Option<Point>,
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
                    version, moments, ..
                } if version > TREE_FORMAT => {
                    history.fail(&moments, "a newer Flab kept it in a way of its own");
                }
                Event::TreeKept {
                    moments,
                    tree,
                    busy,
                    left_out,
                    ..
                } => {
                    for TreeMoment { turn, moment } in moments {
                        let point = Point {
                            turn,
                            moment,
                            tree: tree.clone(),
                            busy,
                            left_out: left_out.clone(),
                        };
                        if turn > 0 {
                            history.last = Some(point.clone());
                        }
                        history.points.push(point);
                    }
                }
                Event::TreeFailed { moments, reason } => history.fail(&moments, &reason),
                Event::BackDone {
                    tree: Some(tree),
                    left_out,
                    ..
                } => {
                    let point = Point {
                        turn: history.turns,
                        moment: Moment::After,
                        tree,
                        busy: false,
                        left_out,
                    };
                    history.last = Some(point.clone());
                    history.restored.push(point);
                }
                _ => {}
            }
        }
        Ok(history)
    }

    fn fail(&mut self, moments: &[TreeMoment], reason: &str) {
        for TreeMoment { turn, moment } in moments {
            // One that was kept for just before a turn was for an earlier try to send.
            if *moment == Moment::Before {
                let of_it = |one: &Point| one.turn == *turn && one.moment == Moment::Before;
                self.points.retain(|one| !of_it(one));
            }
            let at = (*turn, *moment == Moment::After);
            self.failed.insert(at, reason.to_owned());
        }
    }

    fn point(&self, turn: u32, moment: Moment) -> Option<&Point> {
        let mut points = self.points.iter().rev();
        points.find(|point| point.turn == turn && point.moment == moment)
    }

    /// Where the change of a turn ends.
    fn end(&self, turn: u32) -> Option<&Point> {
        let after = self.point(turn, Moment::After);
        after.or_else(|| {
            // After going back, what is before the next message isn't what this turn left.
            let next = self.restored(turn).is_none();
            self.point(turn + 1, Moment::Before).filter(|_| next)
        })
    }

    /// The folder as going back left it, if that was after this turn and before the next.
    fn restored(&self, turn: u32) -> Option<&Point> {
        let mut all = self.restored.iter().rev();
        all.find(|point| point.turn == turn)
    }

    /// The folder as Flab left it before this turn: what the one before ended with, or what going
    /// back made of it.
    fn left_before(&self, turn: u32, place: &Place) -> Option<Point> {
        let before = turn.saturating_sub(1);
        if let Some(restored) = self.restored(before) {
            return Some(restored.clone());
        }
        match before {
            0 => self.start(place),
            _ => self.end(before).cloned(),
        }
    }

    /// What the conversation began with, if it is known without a tree of the runner's.
    fn start(&self, place: &Place) -> Option<Point> {
        let tree = match place {
            Place::Copy { .. } => match self.point(0, Moment::After) {
                Some(begun) => return Some(begun.clone()),
                None => self.made.clone()?,
            },
            // One that went on aside begins with files.
            Place::Empty => match self.point(0, Moment::After) {
                Some(begun) => return Some(begun.clone()),
                None => EMPTY.to_owned(),
            },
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
        Some((self.left_before(turn, place)?, before))
    }

    fn why_missing(&self, turn: u32, moment: Moment) -> String {
        match self.failed.get(&(turn, moment == Moment::After)) {
            Some(reason) => format!("no tree was kept: {reason}"),
            None => "no tree was kept, as for turns from before Flab kept them".to_owned(),
        }
    }
}

/// The tree of the files as they were just before the message of this turn, and what it names as
/// not being in it. Only that one: what the turn before left lacks what somebody wrote since, which
/// going back would take away.
pub(super) fn files_before(dir: &Path, turn: u32) -> Result<(String, Vec<LeftOut>)> {
    let history = History::read(dir)?;
    let point = history.point(turn, Moment::Before).ok_or_else(|| {
        let why = history.why_missing(turn, Moment::Before);
        Error::Refused(format!(
            "Flab doesn't know what the files were just before that message, so it changes none: \
             {why}"
        ))
    })?;
    Ok((point.tree.clone(), point.left_out.clone()))
}

/// The commit that the folder was on when this tree of it was taken.
pub(super) fn commit_of(dir: &Path, tree: &str) -> Result<Option<String>> {
    let events = record::read(dir)?.into_iter().rev();
    let mut of_it = events.filter_map(|(_, event)| match event {
        Event::TreeKept {
            tree: kept, commit, ..
        } if kept == tree => commit,
        _ => None,
    });
    Ok(of_it.next())
}

/// The files that changed while no turn ran, from the turn after `turn` until now, where the
/// folder is the tree `now`. As far as the trees say it.
pub(super) async fn changed_outside(
    dir: &Path,
    turn: u32,
    now: (&str, &[LeftOut]),
) -> Result<BTreeSet<String>> {
    let place = Conversation::load(dir)?.place;
    let history = History::read(dir)?;
    let store = Store::new(dir);
    let borrowed = borrowed(&store, dir, &place).await;
    let mut all = BTreeSet::new();
    for turn in turn + 1..=history.turns + 1 {
        let until = if turn > history.turns {
            Some(now.0.to_owned())
        } else {
            let before = history.point(turn, Moment::Before);
            before.map(|point| point.tree.clone())
        };
        let Some((from, until)) = history.left_before(turn, &place).zip(until) else {
            continue;
        };
        if from.tree == until {
            continue;
        }
        let differing = store
            .differing(borrowed.as_deref(), &from.tree, &until)
            .await?;
        let paths = differing
            .iter()
            .map(|one| String::from_utf8_lossy(&one.path));
        all.extend(paths.map(std::borrow::Cow::into_owned));
    }
    Ok(all)
}

/// The objects that the trees name and that Flab didn't have to copy. None if the repository isn't
/// the one any more that the conversation began with, and then these contents aren't there.
pub(super) async fn borrowed(store: &Store, dir: &Path, place: &Place) -> Option<PathBuf> {
    let repository = match place {
        Place::Copy { .. } => dir.join("repo.git"),
        Place::Folder { path, top, git, .. } => {
            let place = trees::same_place(path, top.as_deref(), git.as_deref()).await;
            place.ok()?.common_dir().to_owned()
        }
        Place::Empty => return None,
    };
    store.may_read(&repository).ok()
}

/// The change of one turn, or with no turn all of the conversation, as far as trees have it.
pub async fn changes(dir: &Path, turn: Option<u32>) -> Result<Changes> {
    let place = Conversation::load(dir)?.place;
    let history = History::read(dir)?;
    let mut changes = Changes::default();
    let points = match turn {
        Some(turn) => of_turn(&history, &place, turn, &mut changes.notes),
        None => of_all(&history, &place, &mut changes.notes),
    };
    let (from, to) = match points {
        Ok(points) => points,
        Err(missing) => {
            changes.missing = Some(missing);
            return Ok(changes);
        }
    };
    let compared = compare(dir, &place, &history, turn, (&from, &to), &mut changes);
    let missing = match timeout(LIMIT, compared).await {
        Ok(Ok(())) => return Ok(changes),
        Ok(Err(error)) => error.to_string(),
        Err(_) => slow(),
    };
    Ok(Changes {
        missing: Some(missing),
        ..Changes::default()
    })
}

fn slow() -> String {
    format!("reading it took more than {} seconds", LIMIT.as_secs())
}

async fn compare(
    dir: &Path,
    place: &Place,
    history: &History,
    turn: Option<u32>,
    (from, to): (&Point, &Point),
    changes: &mut Changes,
) -> Result<()> {
    let store = Store::new(dir);
    if !store.exists() {
        let missing = "the trees of this conversation aren't there any more";
        return Err(Error::Invalid(missing.into()));
    }
    let borrowed = borrowed(&store, dir, place).await;
    let borrowed = borrowed.as_deref();
    let between: Vec<_> = match turn {
        Some(turn) => history.between(turn, place).into_iter().collect(),
        None => (1..=history.turns)
            .filter_map(|turn| history.between(turn, place))
            .collect(),
    };
    let mut outside = BTreeSet::new();
    for (ended, before) in between {
        if ended.tree != before.tree || ended.left_out != before.left_out {
            let differing = store.differing(borrowed, &ended.tree, &before.tree).await?;
            outside.extend(listed(&differing, &ended, &before).into_keys());
        }
    }
    if turn.is_some() && !outside.is_empty() {
        changes.notes.push(format!(
            "{} files changed while no turn ran, before this one. That isn't part of it",
            outside.len()
        ));
    }

    let differing = store.differing(borrowed, &from.tree, &to.tree).await?;
    let mut files = listed(&differing, from, to);
    let has_new: BTreeSet<_> = differing
        .iter()
        .filter(|one| one.new.is_some())
        .map(|one| one.path.clone())
        .collect();
    let gone = store.gone(borrowed, &differing).await?;
    let hidden = hidden(history, from, to, &differing);
    if let Some(note) = private_note(from, to, &differing) {
        changes.notes.push(note);
    }
    let except = gone.union(&hidden).cloned().collect();
    let shown = store
        .show(borrowed, &from.tree, &to.tree, &except, PATCH)
        .await?;
    for (number, (path, file)) in files.iter_mut().enumerate() {
        file.between_turns = turn.is_none() && outside.contains(path);
        file.not_shown |= hidden.contains(path);
        file.gone = !file.not_shown && gone.contains(path);
        if let Some(lines) = shown.lines.get(path) {
            file.added = lines.map(|(added, _)| added);
            file.removed = lines.map(|(_, removed)| removed);
            file.binary = lines.is_none();
        }
        let has_lines = file.change == "changed" && !file.binary && !file.not_shown && !file.gone;
        if has_lines && number < FILES && has_new.contains(path) {
            file.lines = Some(format!("changes/{}-{}-{number}.txt", from.tree, to.tree));
        }
    }
    changes.more_files = files.len().saturating_sub(FILES);
    changes.files = files.into_values().take(FILES).collect();
    changes.left_out.clone_from(&to.left_out);
    changes.cut = shown.cut;
    changes.patch = Some(format!("changes/{}-{}.diff", from.tree, to.tree));
    changes.behind = turn.is_none() && history.turns > 0 && history.end(history.turns).is_none();
    Ok(())
}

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
            let earlier = history.restored(turn - 1).cloned();
            let earlier = earlier.or_else(|| match turn {
                1 => history.start(place),
                _ => history.point(turn - 1, Moment::After).cloned(),
            });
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
    let mut points = history.points.iter().filter(|point| point.turn > 0);
    let last = history.last.as_ref().ok_or_else(|| {
        let reason = history.failed.values().next_back();
        match reason {
            Some(reason) => format!("no tree was kept: {reason}"),
            None => "no tree was kept for this conversation".to_owned(),
        }
    })?;
    let from = match history.start(place) {
        Some(start) => start,
        None => {
            let first = points.next().expect("there is a last one");
            if first.turn > 1 || first.moment == Moment::After {
                notes.push(format!(
                    "The first tree is from turn {}, so what changed before isn't here",
                    first.turn
                ));
            }
            first.clone()
        }
    };
    let ended = history
        .end(history.turns)
        .or_else(|| history.restored(history.turns));
    // While it works, it has none yet.
    if history.turns > 0 && ended.is_none() && !history.goes_on {
        notes.push(
            "No tree was kept at the end of the last turn, so what it changed may not be here"
                .to_owned(),
        );
    }
    Ok((from, last.clone()))
}

/// The files that differ, also those whose content isn't in the trees.
fn listed(differing: &[Difference], from: &Point, to: &Point) -> BTreeMap<Vec<u8>, ChangedFile> {
    let file = |path: &[u8], change, not_shown| ChangedFile {
        path: String::from_utf8_lossy(path).into_owned(),
        change,
        added: None,
        removed: None,
        binary: false,
        not_shown,
        gone: false,
        between_turns: false,
        lines: None,
    };
    let differing = differing.iter().map(|one| {
        let change = match one.letter {
            'A' => "added",
            'D' => "removed",
            _ => "changed",
        };
        (one.path.clone(), file(&one.path, change, false))
    });
    let mut files: BTreeMap<_, _> = differing.collect();
    let notes = |point: &Point| -> BTreeMap<Vec<u8>, String> {
        let all = point.left_out.iter();
        all.map(|one| (one.name(), one.stamp.clone())).collect()
    };
    let (before, after) = (notes(from), notes(to));
    for path in before.keys().chain(after.keys()) {
        if before.get(path) == after.get(path) {
            continue;
        }
        let was_there = before.contains_key(path);
        let change = if files.contains_key(path) || (was_there && after.contains_key(path)) {
            "changed"
        } else if was_there {
            "removed"
        } else {
            "added"
        };
        files.insert(path.clone(), file(path, change, true));
    }
    files
}

/// The files that differ only because one of the trees hasn't got them. All that is known of both
/// trees counts, so that the patch is the same for whoever asks by their names.
fn hidden(
    history: &History,
    from: &Point,
    to: &Point,
    differing: &[Difference],
) -> BTreeSet<Vec<u8>> {
    let of_both = |point: &&Point| point.tree == from.tree || point.tree == to.tree;
    let points = history.points.iter().filter(of_both);
    let left: BTreeSet<_> = points
        .flat_map(|point| point.left_out.iter().map(LeftOut::name))
        .collect();
    let paths = differing.iter().map(|one| &one.path);
    // A tree from before Flab left private files out can have one, which is still not shown.
    paths
        .filter(|path| left.contains(*path) || trees::is_private(path))
        .cloned()
        .collect()
}

/// That files with private names are left out, by their names.
fn private_note(from: &Point, to: &Point, differing: &[Difference]) -> Option<String> {
    let left = from.left_out.iter().chain(&to.left_out).map(LeftOut::name);
    let differing = differing.iter().map(|one| one.path.clone());
    let all = left.chain(differing).filter(|path| trees::is_private(path));
    let all: BTreeSet<_> = all.collect();
    if all.is_empty() {
        return None;
    }
    let named = all
        .iter()
        .take(NAMED)
        .map(|path| String::from_utf8_lossy(path));
    let mut named = named.collect::<Vec<_>>().join(", ");
    if all.len() > NAMED {
        write!(named, " and {} more", all.len() - NAMED).expect("a string takes all");
    }
    Some(format!(
        "Files whose names are usually private are left out: {named}"
    ))
}

/// Two trees that the record has, with what reading them needs.
struct Between {
    history: History,
    store: Store,
    borrowed: Option<PathBuf>,
    from: Point,
    to: Point,
}

impl Between {
    /// None if the record has no such trees, or they aren't there any more.
    async fn read(dir: &Path, from: &str, to: &str) -> Result<Option<Self>> {
        let place = Conversation::load(dir)?.place;
        let history = History::read(dir)?;
        let start = history.start(&place);
        let point = |tree: &str| {
            let all = start.iter().chain(&history.points);
            let mut points = all.chain(&history.restored).rev();
            points.find(|point| point.tree == tree).cloned()
        };
        let Some((from, to)) = point(from).zip(point(to)) else {
            return Ok(None);
        };
        let store = Store::new(dir);
        if !store.exists() {
            return Ok(None);
        }
        let borrowed = borrowed(&store, dir, &place).await;
        Ok(Some(Self {
            history,
            store,
            borrowed,
            from,
            to,
        }))
    }
}

/// The patch with this name, `<from>-<to>.diff`, between two trees that the record has.
async fn patch(dir: &Path, name: String) -> Result<String> {
    let missing = || Error::Invalid(format!("there is no change {name:?}"));
    let trees = name
        .strip_suffix(".diff")
        .and_then(|name| name.split_once('-'));
    let (from, to) = trees.ok_or_else(missing)?;
    let between = Between::read(dir, from, to).await?.ok_or_else(missing)?;
    let Between {
        history,
        store,
        borrowed,
        from,
        to,
    } = &between;
    let borrowed = borrowed.as_deref();
    let differing = store.differing(borrowed, &from.tree, &to.tree).await?;
    let mut except = store.gone(borrowed, &differing).await?;
    except.extend(hidden(history, from, to, &differing));
    let shown = store.show(borrowed, &from.tree, &to.tree, &except, PATCH);
    Ok(shown.await?.patch)
}

/// A file of the change between two trees that the record has, as the second one has it, by the
/// name `<from>-<to>-<number>.txt`, where the number is its place in the list of the change. Its
/// path and its text. Only what the patch could show too.
async fn text(dir: &Path, name: String) -> Result<(String, String)> {
    let missing = || Error::Invalid(format!("there is no file {name:?}"));
    let parts = name
        .strip_suffix(".txt")
        .and_then(|name| name.rsplit_once('-'))
        .and_then(|(trees, number)| Some((trees.split_once('-')?, number.parse().ok()?)));
    let ((from, to), number): (_, usize) = parts.ok_or_else(missing)?;
    if number >= FILES {
        return Err(missing());
    }
    let between = Between::read(dir, from, to).await?.ok_or_else(missing)?;
    let Between {
        history,
        store,
        borrowed,
        from,
        to,
    } = &between;
    let borrowed = borrowed.as_deref();
    let differing = store.differing(borrowed, &from.tree, &to.tree).await?;
    let files = listed(&differing, from, to);
    let (path, file) = files.iter().nth(number).ok_or_else(missing)?;
    // The same check of the path as for the patch.
    if file.change != "changed"
        || file.not_shown
        || hidden(history, from, to, &differing).contains(path)
        || store.gone(borrowed, &differing).await?.contains(path)
    {
        return Err(missing());
    }
    let new = differing.iter().find(|one| one.path == *path);
    let new = new.and_then(|one| one.new.as_deref()).ok_or_else(missing)?;
    let content = store.content(borrowed, new).await?.ok_or_else(missing)?;
    // A binary file has no lines to show.
    if content.contains(&0) {
        return Err(missing());
    }
    let text = String::from_utf8_lossy(&content).into_owned();
    Ok((file.path.clone(), text))
}

/// Runs one of them for whoever can't wait in an async way.
fn now<T: Send, F: Future<Output = Result<T>>>(reading: impl FnOnce() -> F + Send) -> Result<T> {
    // A thread of its own, so that it doesn't matter where this is called from.
    std::thread::scope(|scope| {
        let reading = scope.spawn(|| {
            let mut runtime = tokio::runtime::Builder::new_current_thread();
            let runtime = runtime.enable_all().build();
            let runtime = runtime.map_err(|error| Error::Git(error.to_string()))?;
            let read = runtime.block_on(async { timeout(LIMIT, reading()).await });
            // What still reads on another thread ends by itself, and nobody waits for it.
            runtime.shutdown_background();
            read.unwrap_or_else(|_| Err(Error::Invalid(slow())))
        });
        reading.join().expect("reading doesn't panic")
    })
}

pub(super) fn patch_now(dir: &Path, name: &str) -> Result<String> {
    now(|| patch(dir, name.to_owned()))
}

pub(super) fn text_now(dir: &Path, name: &str) -> Result<(String, String)> {
    now(|| text(dir, name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message that is written while a tree is being taken makes its time shorter.
    #[tokio::test(start_paused = true)]
    async fn a_tree_whose_time_was_shortened_ends_by_then() {
        let (pace, since) = (Pace::new(Duration::from_secs(60)), Instant::now());
        let shorten = async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            pace.shorten(Duration::from_secs(4));
        };
        let (taken, ()) = tokio::join!(in_time(std::future::pending(), &pace), shorten);
        taken.unwrap_err();
        assert!(
            since.elapsed() < Duration::from_secs(7),
            "{:?}",
            since.elapsed()
        );
    }
}
