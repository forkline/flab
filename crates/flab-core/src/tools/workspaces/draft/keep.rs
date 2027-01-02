//! "Keep": the tools of the conversation that the draft uses, and the arrangement as the person's
//! own, or a new workspace. All of it or nothing.
//!
//! The tools go into the Flab repository as one commit. What the data folder keeps of the workspace
//! is written first, because putting that back is one file, and a commit that fails leaves nothing
//! behind.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::MutexGuard;
use std::{fmt, fs};

use flab_factory::{MOST_TOOL_SETTINGS, Workspace, WorkspaceFile, workspace_files};
use flab_runner::asker::Asker;
use jiff::Timestamp;
use serde::de::{Error as _, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::json;

use super::{
    About, Actor, Before, Did, Draft, Keeping, KeptMark, Step, check, drafted_of, hash_of, known,
    last_entry, live, read, write_drafted,
};
use crate::error::at;
use crate::interface::Interface;
use crate::repository::{Edits, Now, Repository};
use crate::tools::edit::{Edit, Planned, Wanted, may_edit, plan};
use crate::tools::shown::{self, Decided, InTalk, ShownTool};
use crate::tools::workspaces::made::{Made, keep_panels, slug};
use crate::tools::workspaces::{
    Arrangement, Kept, LARGEST_ARRANGED, MOST_ARRANGED_PANELS, MOST_SET_PANELS, SharedSettings,
    each_panel, key_of, read_kept, remember, wiring_of,
};
use crate::tools::{Tools, lock};
use crate::{Error, Result};

/// As long as one can be.
const LONGEST_KEY: usize = 100;

/// What a person presses "Keep" with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeepDraft {
    /// The `turn` of the draft that they saw.
    pub turn: u64,
    /// The `turn` of what they arranged in the workspace itself, which they saw.
    #[serde(default)]
    pub seen: u64,
    /// What the page calls what an arrangement of this workspace began from. Not for a new one.
    #[serde(default)]
    pub base: Option<String>,
    /// For a new workspace that has none.
    #[serde(default)]
    pub title: Option<String>,
    /// The ids of panels whose tools the person had opened.
    #[serde(default)]
    pub opened: Vec<String>,
    /// The tools of the conversation in it, by folder, each with the revision that they saw. One
    /// that is there twice is refused, because nobody knows then which one they saw.
    #[serde(default, deserialize_with = "each_once")]
    pub tools: BTreeMap<String, u64>,
    /// New for each press, and the same when it's sent again.
    pub key: String,
}

fn each_once<'de, D: Deserializer<'de>>(
    from: D,
) -> std::result::Result<BTreeMap<String, u64>, D::Error> {
    struct Seen;
    impl<'de> Visitor<'de> for Seen {
        type Value = BTreeMap<String, u64>;

        fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("tools, each with its revision")
        }

        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut seen = BTreeMap::new();
            while let Some((name, revision)) = map.next_entry::<String, u64>()? {
                if seen.contains_key(&name) {
                    return Err(A::Error::custom(format!("the tool {name} is there twice")));
                }
                seen.insert(name, revision);
            }
            Ok(seen)
        }
    }
    from.deserialize_map(Seen)
}

#[derive(Debug, Serialize)]
pub struct DraftKept {
    /// Of the workspace.
    pub name: String,
    /// The tools of the conversation that were kept with it.
    pub tools: Vec<String>,
    /// The commit that has them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Of the draft now.
    pub turn: u64,
}

/// The tools of the conversation that go into the Flab repository.
struct ToolsToKeep {
    /// Each with its revision.
    all: Vec<(String, u64)>,
    planned: Vec<(String, Planned)>,
}

impl Tools {
    /// Only a person does this, on Flab's page. `flab` has Flab's own tools.
    pub async fn keep_draft(
        &self,
        id: &str,
        wanted: KeepDraft,
        flab: Interface,
        by: &Asker,
    ) -> Result<DraftKept> {
        may_edit(by)?;
        if wanted.key.is_empty() || wanted.key.len() > LONGEST_KEY {
            return Err(Error::Invalid("`key` is missing or too long".to_owned()));
        }
        let by = by.clone();
        self.blocking(id, move |tools, id| {
            tools.try_keep_draft(id, &wanted, &flab, &by)
        })
        .await
    }

    fn try_keep_draft(
        &self,
        id: &str,
        wanted: &KeepDraft,
        flab: &Interface,
        by: &Asker,
    ) -> Result<DraftKept> {
        // Two pages of this process wait for each other. Others meet at Git's own lock.
        let _one = lock(&self.shared.editing);
        let core = self.core();
        let dir = core.conversation_folder(id)?;
        let mut draft = Draft::open(&dir)?;
        let Some(About {
            name: bound,
            set_by,
        }) = &draft.meta.about
        else {
            let message = "this conversation is about no workspace";
            return Err(Error::NotFound(message.to_owned()));
        };
        let (bound, set_by) = (bound.clone(), *set_by);
        if let Some(kept) = draft
            .meta
            .kept
            .as_ref()
            .filter(|kept| kept.key == wanted.key)
        {
            return Ok(DraftKept {
                name: kept.name.clone(),
                tools: kept.tools.clone(),
                commit: kept.commit.clone(),
                turn: kept.turn,
            });
        }
        if wanted.turn != draft.meta.turn {
            let message = "the draft changed meanwhile. Look at it again";
            return Err(Error::Conflict(message.to_owned()));
        }
        let half = self.put_half_back(&mut draft)?;
        let stem = draft.stem(id);
        let text = draft.now()?;
        let mut workspace = read(&text, &stem);
        let is_new = bound.is_none();
        // The one that the person gives counts for a new one, also over the agent's.
        let given = wanted.title.as_deref().map(str::trim);
        let given = given.filter(|one| is_new && !one.is_empty());
        let title = given.map(str::to_owned).or_else(|| workspace.title.clone());
        let name = match (&bound, &half) {
            (Some(name), _) => name.clone(),
            (None, Some(half)) => half.name.clone(),
            (None, None) => {
                let title = title.as_deref().ok_or_else(|| {
                    Error::Conflict("the new workspace needs a title first".to_owned())
                })?;
                if title.chars().count() > 60 || title.lines().count() > 1 {
                    let message = "a title is one line of at most 60 characters";
                    return Err(Error::Invalid(message.to_owned()));
                }
                let files = core.flab_folder()?;
                let files: Vec<WorkspaceFile> = files
                    .as_deref()
                    .map(|flab| workspace_files(flab).0)
                    .unwrap_or_default();
                self.free_name(&slug(title), &files)?
            }
        };
        let live = bound.as_deref().map(|name| live(core, name)).transpose()?;
        let now_shown = live.as_ref().map(|live| read(&live.text, &stem));
        let file = live.as_ref().and_then(|live| live.file.clone());
        // What the draft began from, to tell what the agent changed.
        let base = read(&draft.content(draft.meta.base_turn)?, &stem);
        let kept = read_kept(core.data(), &name).unwrap_or_default();

        let live_now = now_shown.as_ref();
        let tools = self.tools_to_keep(id, &draft, &workspace, live_now, &wanted.tools, flab)?;
        if !is_new && draft.is_clean() && tools.all.is_empty() {
            let message = "there is nothing to keep in this draft";
            return Err(Error::Conflict(message.to_owned()));
        }

        // What is different from the workspace as it is.
        let changes_workspace = is_new || live.as_ref().is_some_and(|live| live.text != text);
        let own = drafted_of(&text, &stem, now_shown.as_ref());
        let title = title.unwrap_or_else(|| name.clone());
        each_panel(&mut workspace.columns, &mut |panel| {
            if panel.own.is_some() {
                panel.tool = Some(format!("local/{name}.{}", panel.id));
            }
        });
        let next = changes_workspace.then(|| NextKept {
            name: &name,
            title: &title,
            is_titled: workspace.title.is_some(),
            workspace: &workspace,
            base: &base,
            file: file.as_deref().map(|text| read(text, &stem)),
            own,
            is_new,
        });
        let seen = marks(&kept);
        if let Some(next) = &next {
            // The page may have looked at what an earlier "Keep" had written, which is put back.
            let is_half = half.as_ref().is_some_and(|half| half.turn == wanted.seen);
            if wanted.seen != kept.turn && !is_half {
                return Err(arranged_meanwhile());
            }
            // Whether it can be kept at all, before anything is written.
            next.of(kept, wanted)?;
        }

        // Before anything is written, so that another Git command stops it early.
        let repository = (!tools.planned.is_empty())
            .then(|| -> Result<_> {
                let flab = core
                    .flab_folder()?
                    .ok_or_else(|| Error::Conflict("there is no Flab repository".to_owned()))?;
                let repository = Repository::open_at_top(&flab)?;
                repository.check()?;
                let held = repository.hold()?;
                Ok((repository, held))
            })
            .transpose()?;

        // A new one asks for itself, whatever had its name before.
        for (tool, one) in &tools.planned {
            if one.now.files.is_empty() {
                self.forget_yes(tool)?;
            }
        }
        // Until the tools are committed too, nobody arranges what may have to go back.
        let opening = lock(&self.shared.opening);
        let swapped = match &next {
            Some(next) => {
                let file = fs::read_to_string(self.kept_file(&name)).ok();
                // Noted before it is written, for a "Keep" that doesn't get to its end.
                let to = |kept| {
                    let next = next.of(kept, wanted)?;
                    draft.meta.keeping = Some(Keeping {
                        name: name.clone(),
                        file,
                        marks: marks(&next),
                    });
                    draft.save()?;
                    Ok(Some(next))
                };
                let Some(swapped) = self.swap_kept(&opening, &name, &seen, to)? else {
                    return Err(arranged_meanwhile());
                };
                Some(swapped)
            }
            None => None,
        };
        let was = Before {
            name: bound.clone(),
            base_turn: draft.meta.base_turn,
            base_hash: draft.meta.base_hash.clone(),
            file: swapped
                .as_ref()
                .and_then(|swapped| String::from_utf8(swapped.before.clone()?).ok()),
            marks: swapped.as_ref().map(|swapped| swapped.marks.clone()),
            committed: tools.planned.iter().map(|(tool, _)| tool.clone()).collect(),
        };
        let commit = match repository {
            Some((repository, held)) => {
                match commit(&repository, &held, &name, &tools.planned, None) {
                    Ok(commit) => Some(commit),
                    Err(error) => {
                        // Nothing was committed, so the workspace goes back too.
                        if let Some(swapped) = &swapped {
                            self.swap_back(&opening, &name, swapped)?;
                        }
                        draft.meta.keeping = None;
                        draft.save()?;
                        return Err(error);
                    }
                }
            }
            None => None,
        };
        drop(opening);
        // The page names no commands beside this "Keep", so it is no yes to them, as that of a single
        // tool is. One that the person allowed before stays allowed.
        for (tool, revision) in &tools.all {
            let of = InTalk {
                id: id.to_owned(),
                revision: *revision,
            };
            let made = shown::made(core, tool, &of)?;
            let edit = Edit::Take {
                run: None,
                conversation: Some(of),
                base: None,
            };
            self.note(tool, (&edit, Some(&made)), flab, by)?;
            self.note_talk(tool, &edit, None, by)?;
        }
        let names: Vec<_> = tools.all.iter().map(|(name, _)| name.clone()).collect();
        draft.meta.about = Some(About {
            name: Some(name.clone()),
            set_by,
        });
        draft.meta.keeping = None;
        // The draft goes on from the workspace as it is now.
        let now = super::live(core, &name)?.text;
        let turn = draft.meta.turn + 1;
        draft.meta.kept = Some(KeptMark {
            turn,
            key: wanted.key.clone(),
            name: name.clone(),
            at: Timestamp::now(),
            tools: names.clone(),
            commit: commit.clone(),
            before: was,
        });
        draft.meta.base_turn = turn;
        draft.meta.base_hash = hash_of(&now);
        let step = Step {
            by: Actor::Person,
            did: Did::Kept,
            source: None,
            ahead: Vec::new(),
            message: 0,
            after: last_entry(core, id),
            known: &known::known(core, &dir, &flab.manifests()?),
        };
        draft.push(&now, &name, step)?;
        write_drafted(core, id, &draft)?;
        self.tell_about_workspaces()?;
        self.want();
        Ok(DraftKept {
            name,
            tools: names,
            commit,
            turn,
        })
    }

    /// A "Keep" that wrote the workspace and didn't get to its end is put back, so that the next one
    /// does all of it, whichever press that is. If somebody changed the workspace since, it is
    /// theirs and stays.
    fn put_half_back(&self, draft: &mut Draft) -> Result<Option<Half>> {
        let Some(Keeping { name, file, marks }) = draft.meta.keeping.take() else {
            return Ok(None);
        };
        let opening = lock(&self.shared.opening);
        let written = self.kept(&name);
        if self::marks(&written) != marks {
            return Ok(None);
        }
        let swapped = Swapped {
            before: file.map(String::into_bytes),
            marks,
        };
        self.swap_back(&opening, &name, &swapped)?;
        draft.save()?;
        self.tell_about_workspaces()?;
        Ok(Some(Half {
            name,
            turn: written.turn,
        }))
    }

    /// Writes what the data folder has of a workspace, unless somebody arranged it since `seen`,
    /// which are the marks of what they looked at. Nothing is written then, and there is no answer.
    /// `to` gets what is there now, and gives nothing if the file has to go. The caller holds
    /// `opening` until it knows whether this stays.
    pub(super) fn swap_kept(
        &self,
        _opening: &MutexGuard<'_, ()>,
        name: &str,
        seen: &str,
        to: impl FnOnce(Kept) -> Result<Option<Kept>>,
    ) -> Result<Option<Swapped>> {
        let file = self.kept_file(name);
        let before = fs::read(&file).ok();
        let now = self.kept(name);
        if marks(&now) != seen {
            return Ok(None);
        }
        let next = to(now)?;
        match &next {
            Some(next) => self.keep_workspace(name, next)?,
            None => fs::remove_file(&file).map_err(at(&file))?,
        }
        let marks = marks(&next.unwrap_or_default());
        Ok(Some(Swapped { before, marks }))
    }

    /// Puts back what was there, unless another process of Flab changed the workspace since.
    pub(super) fn swap_back(
        &self,
        _opening: &MutexGuard<'_, ()>,
        name: &str,
        swapped: &Swapped,
    ) -> Result<()> {
        if marks(&self.kept(name)) != swapped.marks {
            return Ok(());
        }
        let file = self.kept_file(name);
        let put_back = match &swapped.before {
            Some(before) => fs::write(&file, before),
            None => fs::remove_file(&file),
        };
        put_back.map_err(at(&file))
    }

    /// What is in the draft and only in the conversation, and how it goes into the Flab repository.
    /// Fails if a tool of the draft isn't there, or isn't the one that the person saw.
    fn tools_to_keep(
        &self,
        id: &str,
        draft: &Draft,
        workspace: &Workspace,
        live: Option<&Workspace>,
        seen: &BTreeMap<String, u64>,
        flab: &Interface,
    ) -> Result<ToolsToKeep> {
        let core = self.core();
        let known = known::known(core, &draft.dir, &flab.manifests()?);
        let diff = check::diff(&live.cloned().unwrap_or_default(), workspace);
        let is_news = |id: &String| diff.new.contains(id) || diff.changed.contains(id);
        let shown = known::shown_tools(&draft.dir);
        let mut wanted = BTreeMap::new();
        for panel in workspace.panels() {
            let Some(tool) = panel.tool.as_deref().filter(|_| panel.own.is_none()) else {
                continue;
            };
            if let Some((name, revision)) = tool
                .strip_prefix("local/")
                .and_then(|name| shown.get_key_value(name))
            {
                wanted.insert(name.clone(), *revision);
            } else if !tool.starts_with("flab/") && !known.contains_key(tool) && is_news(&panel.id)
            {
                return Err(Error::Conflict(format!(
                    "the draft has a panel with the tool {tool}, which isn't there. Ask the agent \
                     to change that"
                )));
            }
        }
        as_seen(&wanted, seen, &shown::read(&draft.dir))?;
        let mut planned = Vec::new();
        let repository = (!wanted.is_empty())
            .then(|| self.repository())
            .transpose()?;
        for (tool, revision) in &wanted {
            let repository = repository.as_ref().expect("there are tools");
            repository.check()?;
            let of = InTalk {
                id: id.to_owned(),
                revision: *revision,
            };
            let made = shown::made(core, tool, &of)?;
            let now = repository.now(tool)?;
            let edit = Edit::Take {
                run: None,
                conversation: Some(of),
                base: None,
            };
            match self.wanted(repository, tool, (&edit, Some(&made)), &now, flab)? {
                Wanted::Edits {
                    files,
                    message,
                    lost,
                } => {
                    let one = plan(repository, tool, now, files, message, lost, Vec::new())?;
                    planned.extend(one.map(|one| (tool.clone(), one)));
                }
                Wanted::Changed { .. } => {
                    return Err(Error::Conflict(format!(
                        "the tool {tool} was changed since the agent made its change. Keep that \
                         tool by itself first, which shows you both"
                    )));
                }
            }
        }
        Ok(ToolsToKeep {
            all: wanted.into_iter().collect(),
            planned,
        })
    }
}

fn arranged_meanwhile() -> Error {
    let message = "the workspace was arranged meanwhile, outside of this draft. Look at it again, \
                   and keep it if the draft is still what you want";
    Error::Conflict(message.to_owned())
}

/// The person keeps what they saw, so each of these tools has to be the one that they looked at. One
/// that was kept already, as they saw it, is no difference.
fn as_seen(
    wanted: &BTreeMap<String, u64>,
    seen: &BTreeMap<String, u64>,
    shown: &[ShownTool],
) -> Result<()> {
    let is_kept = |(name, revision): &(&String, &u64)| {
        shown.iter().any(|one| {
            one.name == **name && one.revision == **revision && one.decided == Some(Decided::Kept)
        })
    };
    let newer = wanted
        .iter()
        .find(|(name, now)| seen.get(*name) != Some(now));
    let gone = || {
        let mut others = seen.iter().filter(|(name, _)| !wanted.contains_key(*name));
        others.find(|one| !is_kept(one))
    };
    match newer.or_else(gone) {
        Some((name, _)) => Err(Error::Conflict(format!(
            "the tool {name} isn't the one that you saw any more, so nothing was kept. Look at it \
             again"
        ))),
        None => Ok(()),
    }
}

/// What a "Keep" that didn't get to its end had written.
struct Half {
    /// Of the workspace.
    name: String,
    /// Of what was arranged in it.
    turn: u64,
}

/// What the data folder had of a workspace before something else was written.
pub(super) struct Swapped {
    /// The file. Missing if there was none.
    before: Option<Vec<u8>>,
    /// Of what was written.
    marks: String,
}

/// What of a workspace's file in the data folder "Keep" writes.
pub(super) fn marks(kept: &Kept) -> String {
    let marks = json!([kept.turn, kept.yours, kept.made, kept.own, kept.settings]);
    hash_of(&marks.to_string())
}

/// All tools in one commit, so that it's all of them or none.
pub(super) fn commit(
    repository: &Repository,
    held: &crate::repository::Held,
    workspace: &str,
    planned: &[(String, Planned)],
    message: Option<String>,
) -> Result<String> {
    let mut edits = Edits::new();
    for (tool, one) in planned {
        let own = one.edits.iter();
        edits.extend(own.map(|(name, file)| (format!("{tool}/{name}"), file.clone())));
    }
    let now = Now::of_all(planned.iter().map(|(tool, one)| (tool.as_str(), &one.now)));
    let names: Vec<_> = planned.iter().map(|(tool, _)| tool.as_str()).collect();
    let names = names.join(", ");
    let keep = format!("Keep what was changed by hand in {names}");
    let message = match (planned, message) {
        (_, Some(message)) => message,
        ([(_, one)], None) => one.plan.commits.last().cloned().unwrap_or_default(),
        _ => format!("Keep the tools {names} of the workspace {workspace}"),
    };
    repository.change(held, "tools", &now, &edits, [&keep, &message])
}

/// What the data folder keeps of a workspace after "Keep".
struct NextKept<'a> {
    name: &'a str,
    title: &'a str,
    /// The draft says a title.
    is_titled: bool,
    workspace: &'a Workspace,
    base: &'a Workspace,
    file: Option<Workspace>,
    own: BTreeMap<String, serde_json::Value>,
    is_new: bool,
}

impl NextKept<'_> {
    fn of(&self, mut kept: Kept, wanted: &KeepDraft) -> Result<Kept> {
        let mut columns = self.workspace.columns.clone();
        let mut ids = Vec::new();
        each_panel(&mut columns, &mut |panel| {
            panel.own = None;
            panel.settings.clear();
            ids.push(panel.id.clone());
        });
        let base = match (&wanted.base, self.is_new) {
            (_, true) => "new".to_owned(),
            (Some(base), false) => base.clone(),
            (None, false) => {
                return Err(Error::Invalid("`base` is missing".to_owned()));
            }
        };
        let arranged = Arrangement {
            base,
            columns,
            phone: self.workspace.phone.clone(),
        };
        let written = json!(&arranged);
        if ids.len() > MOST_ARRANGED_PANELS || written.to_string().len() > LARGEST_ARRANGED {
            return Err(Error::Invalid(
                "that is more than a workspace can keep".to_owned(),
            ));
        }
        keep_panels(self.name, &mut kept, &self.own)?;
        let changed_own: BTreeSet<_> = self.own.keys().cloned().collect();
        let changed_settings = self.settings(&mut kept)?;
        if self.is_new {
            let mut made = Made::new(
                self.title.to_owned(),
                self.workspace.icon.clone(),
                self.workspace.flows,
                self.workspace.note.clone(),
            );
            made.joined = self.workspace.joined;
            kept.made = Some(made);
        } else if let (Some(made), None) = (&mut kept.made, &self.file) {
            if self.is_titled {
                made.title = self.title.to_owned();
            }
            made.icon.clone_from(&self.workspace.icon);
            made.note.clone_from(&self.workspace.note);
            made.flows = self.workspace.flows;
            made.joined = self.workspace.joined;
        }

        // Which panels the person had opened, as when they arrange.
        let shared = SharedSettings::of_workspace(self.file.as_ref());
        let mut seen = Workspace {
            columns: arranged.columns.clone(),
            ..Workspace::default()
        };
        each_panel(&mut seen.columns, &mut |panel| {
            panel.settings = shared.of(panel)
        });
        let wiring = wiring_of(&seen);
        for panel in seen.panels() {
            let key = key_of(panel, &wiring);
            // A tool with commands gets no other value of the agent's, and no other command, without
            // a new yes.
            if changed_settings.contains(&panel.id) || changed_own.contains(&panel.id) {
                kept.opened.retain(|one| *one != key);
            }
            if wanted.opened.contains(&panel.id) {
                remember(&mut kept.opened, key);
            }
        }

        kept.turn += 1;
        let was = kept.yours.replace(written);
        if was.is_some() {
            kept.before = was;
        }
        Ok(kept)
    }

    /// The settings that the agent gave become the person's own. Says in which panels.
    fn settings(&self, kept: &mut Kept) -> Result<BTreeSet<String>> {
        let mut changed = BTreeSet::new();
        let before = self.base.panels();
        for panel in self.workspace.panels() {
            let was = before
                .iter()
                .find(|one| one.id == panel.id && (one.own.is_some() || one.tool == panel.tool));
            let in_file = self.file.as_ref().and_then(|file| {
                let panels = file.panels();
                panels.into_iter().find(|one| one.id == panel.id)
            });
            let mut values = kept.settings.remove(&panel.id).unwrap_or_default();
            for (name, value) in &panel.settings {
                if was.and_then(|was| was.settings.get(name)) == Some(value) {
                    continue;
                }
                changed.insert(panel.id.clone());
                if in_file.and_then(|one| one.settings.get(name)) == Some(value) {
                    values.remove(name);
                } else {
                    values.insert(name.clone(), value.clone());
                }
            }
            for name in was.into_iter().flat_map(|was| was.settings.keys()) {
                if !panel.settings.contains_key(name) {
                    values.remove(name);
                    changed.insert(panel.id.clone());
                }
            }
            if values.len() > MOST_TOOL_SETTINGS
                || (kept.settings.len() >= MOST_SET_PANELS && !values.is_empty())
            {
                return Err(Error::Invalid(
                    "that is more than a workspace can keep".to_owned(),
                ));
            }
            if !values.is_empty() {
                kept.settings.insert(panel.id.clone(), values);
            }
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Core;

    /// The data folder of a workspace called `mine`, which somebody arranged once.
    fn arranged(dir: &std::path::Path) -> (Tools, Kept) {
        let core = Core::open(&dir.join("flab"), vec!["unused".into()]).unwrap();
        let builder = flab_build::Builder::new(vec!["unused".into()]);
        let host = flab_extension::Host::new(Vec::new());
        let token = "token".to_owned();
        let tools = Tools::new(core, builder, host, String::new(), Vec::new(), token, false);
        let tools = tools.unwrap();
        let kept = Kept {
            turn: 1,
            ..Kept::default()
        };
        tools.keep_workspace("mine", &kept).unwrap();
        (tools, kept)
    }

    fn next(mut kept: Kept) -> Result<Option<Kept>> {
        kept.turn += 1;
        Ok(Some(kept))
    }

    #[tokio::test]
    async fn an_arrangement_made_while_a_draft_is_kept_stays() {
        let dir = tempfile::tempdir().unwrap();
        let (tools, looked) = arranged(dir.path());
        let seen = marks(&looked);
        let meanwhile = Kept { turn: 7, ..looked };
        tools.keep_workspace("mine", &meanwhile).unwrap();
        let opening = lock(&tools.shared.opening);
        let swapped = tools.swap_kept(&opening, "mine", &seen, next).unwrap();
        assert!(swapped.is_none());
        assert_eq!(tools.kept("mine").turn, 7);

        // Also one that comes before a commit fails.
        let seen = marks(&meanwhile);
        let swapped = tools.swap_kept(&opening, "mine", &seen, next).unwrap();
        let swapped = swapped.unwrap();
        assert_eq!(tools.kept("mine").turn, 8);
        let later = Kept {
            turn: 9,
            ..meanwhile
        };
        tools.keep_workspace("mine", &later).unwrap();
        tools.swap_back(&opening, "mine", &swapped).unwrap();
        assert_eq!(tools.kept("mine").turn, 9);
    }

    #[tokio::test]
    async fn what_a_kept_draft_wrote_goes_back() {
        let dir = tempfile::tempdir().unwrap();
        let (tools, looked) = arranged(dir.path());
        let opening = lock(&tools.shared.opening);
        let swapped = tools.swap_kept(&opening, "mine", &marks(&looked), next);
        let swapped = swapped.unwrap().unwrap();
        tools.swap_back(&opening, "mine", &swapped).unwrap();
        assert_eq!(tools.kept("mine").turn, 1);

        let none = marks(&Kept::default());
        let swapped = tools.swap_kept(&opening, "new", &none, next).unwrap();
        assert!(tools.kept_file("new").exists());
        let swapped = swapped.unwrap();
        tools.swap_back(&opening, "new", &swapped).unwrap();
        assert!(!tools.kept_file("new").exists());
    }
}
