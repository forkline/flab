//! The tools that the agent of a conversation wrote, until a person keeps them. See
//! `docs/decisions/0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too`.
//!
//! The agent hands over texts. They end up in the folder of the conversation, and nowhere else:
//!
//! ```text
//! shown.jsonl                 what was shown, and what the person decided, a line each
//! tools/<name>/               what the agent wrote last, also with mistakes
//! shown/<name>/<revision>/    what the person can look at and keep: `before/` and `after/`
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use flab_factory::{TOOL_FILE, Tool};
use flab_runner::asker::{self, Asker};
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use super::asks::{Made, guide, write_files};
use super::edit::{check_name, may_edit};
use super::workspaces::draft_needs;
use crate::agent::{Part, TalkAgent, part_of};
use crate::error::at;
use crate::interface::{Bytes, read_inside};
use crate::lines::{self, to_line};
use crate::repository::{File, Files, Repository, is_inside};
use crate::{Conversation, Core, Error, Result, folder};

pub const FILE: &str = "shown.jsonl";
const DRAFTS: &str = "tools";
const SHOWN: &str = "shown";
const HOW: &str = include_str!("talker.md");

/// Of one conversation.
const MOST_TOOLS: usize = 20;
/// So that an agent that never stops ends somewhere.
const MOST_IN_AN_HOUR: usize = 60;
const MOST_FILES: usize = 100;
/// Of all files of a tool together, in bytes.
const LARGEST: usize = 1_000_000;
/// The person can still be looking at an earlier one.
const KEPT_REVISIONS: u64 = 3;

/// The operation that hands over a tool. The page opens a preview of it, which can't change anything
/// by itself, so the agent needs no permission for it.
pub const SHOW: &str = "show_tool";

/// A tool that an agent made in a conversation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownTool {
    /// Of its folder.
    pub name: String,
    pub title: String,
    /// Goes up each time that the agent shows it.
    pub revision: u64,
    /// The person had none of this name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new: bool,
    pub at: Timestamp,
    /// What the person decided about this revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided: Option<Decided>,
    /// The commit that kept it. Missing if it was kept with a workspace, which takes it back too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The revision whose files these are, if the person went back to it. 0 is the tool that they
    /// have themselves.
    #[serde(skip)]
    source: Option<u64>,
}

impl ShownTool {
    /// The revision that this one is the same as. What was kept is one of its own, because the form
    /// can have written it in another way, and 0 is the tool that the person has themselves.
    pub(super) fn origin(&self) -> u64 {
        match self.decided {
            Some(Decided::Kept) => self.revision,
            Some(Decided::PutAway) => 0,
            None => self.source.unwrap_or(self.revision),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decided {
    Kept,
    PutAway,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum Event {
    #[serde(rename = "tool.shown")]
    Shown {
        title: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        new: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<u64>,
    },
    #[serde(rename = "tool.kept")]
    Kept {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        commit: Option<String>,
    },
    #[serde(rename = "tool.put_away")]
    PutAway,
    /// What was kept isn't any more, so the person can decide again.
    #[serde(rename = "tool.taken_back")]
    TakenBack {
        /// Whether the person has none of this name since. Missing in old files.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        new: Option<bool>,
    },
}

#[derive(Serialize, Deserialize)]
struct Line {
    at: Timestamp,
    #[serde(flatten)]
    event: Event,
    tool: String,
    revision: u64,
    /// Missing for what the agent did.
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    by: Option<Asker>,
}

/// Names one of them, as a page does that shows it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InTalk {
    /// The conversation.
    pub id: String,
    pub revision: u64,
}

/// A small change of a text that is there.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replace {
    pub file: String,
    pub old: String,
    pub new: String,
}

/// What the conversation in this folder has, in the order in which they were first shown.
pub(crate) fn read(dir: &Path) -> Vec<ShownTool> {
    lines::read(&dir.join(FILE)).map_or_else(|_| Vec::new(), |bytes| tools_in(&bytes))
}

/// Whether all of these lines are ones that are written into [`FILE`].
pub fn is_record(bytes: &[u8]) -> bool {
    lines::all(bytes, |line| serde_json::from_slice::<Line>(line).is_ok())
}

fn lines_in(bytes: &[u8]) -> impl Iterator<Item = Line> {
    let lines = bytes.split(|byte| *byte == b'\n');
    lines.filter_map(|line| serde_json::from_slice::<Line>(line).ok())
}

fn tools_in(bytes: &[u8]) -> Vec<ShownTool> {
    let mut all: Vec<ShownTool> = Vec::new();
    for line in lines_in(bytes) {
        // It becomes the name of a folder, and a file can say anything.
        if check_name(&line.tool).is_err() {
            continue;
        }
        let known = all.iter_mut().find(|one| one.name == line.tool);
        let (decided, commit) = match line.event {
            Event::Shown { title, new, source } => {
                let now = ShownTool {
                    name: line.tool,
                    title,
                    revision: line.revision,
                    new,
                    at: line.at,
                    decided: None,
                    commit: None,
                    source,
                };
                match known {
                    Some(known) => *known = now,
                    None => all.push(now),
                }
                continue;
            }
            Event::Kept { commit } => (Decided::Kept, commit),
            Event::PutAway => (Decided::PutAway, None),
            Event::TakenBack { new } => {
                if let Some(known) = known.filter(|known| known.revision == line.revision) {
                    (known.decided, known.commit) = (None, None);
                    known.new = new.unwrap_or(known.new);
                }
                continue;
            }
        };
        if let Some(known) = known.filter(|known| known.revision == line.revision) {
            (known.decided, known.commit) = (Some(decided), commit);
        }
    }
    all
}

pub(super) fn place(dir: &Path, name: &str, revision: u64) -> PathBuf {
    dir.join(SHOWN).join(name).join(revision.to_string())
}

/// What the person can keep of this revision. Fails if the agent has shown another one since, because
/// then they looked at something else.
pub(super) fn made(core: &Core, name: &str, of: &InTalk) -> Result<Made> {
    let dir = core.conversation_folder(&of.id)?;
    let tool = read(&dir).into_iter().find(|tool| tool.name == name);
    let tool = tool
        .ok_or_else(|| Error::NotFound(format!("the conversation {} has no tool {name}", of.id)))?;
    if tool.revision != of.revision {
        return Err(Error::Conflict(
            "the agent has changed this tool since you looked at it. Look at it again".to_owned(),
        ));
    }
    let place = place(&dir, name, of.revision);
    Ok(Made {
        is_new: tool.new,
        before: files_in(&place.join("before"))?,
        after: files_in(&place.join("after"))?,
        title: core.conversation(&of.id)?.summary.title,
    })
}

/// The commit with which the person kept this revision, to take it back.
pub(super) fn kept_with(core: &Core, name: &str, of: &InTalk) -> Result<String> {
    let known = read(&core.conversation_folder(&of.id)?);
    let known = known.into_iter().find(|tool| tool.name == name);
    let known = known.filter(|tool| tool.revision == of.revision);
    known.and_then(|tool| tool.commit).ok_or_else(|| {
        Error::Conflict("this isn't what you kept last, so nothing was taken back".to_owned())
    })
}

/// The person has it now, as `files`, with a commit if it was kept alone. That is where the agent goes on from, because the form can have
/// written a panel in another way.
pub(super) fn keep(
    core: &Core,
    name: &str,
    of: &InTalk,
    (files, commit): (&Files, Option<&str>),
    by: &Asker,
) -> Result<()> {
    let dir = core.conversation_folder(&of.id)?;
    let after = place(&dir, name, of.revision).join("after");
    let draft = dir.join(DRAFTS).join(name);
    for folder in [&draft, &after] {
        // It has more by now if the agent went on meanwhile.
        if folder == &draft && files_in(&draft)? != files_in(&after)? {
            continue;
        }
        put_folder(folder, |new| write_files(new, files))?;
    }
    let commit = commit.map(str::to_owned);
    decide(core, name, of, Event::Kept { commit }, by)
}

/// The person took back what they had kept. What the conversation shows of the tool is a change of
/// what they have now, so that they can keep it again.
pub(super) fn take_back(core: &Core, name: &str, of: &InTalk, by: &Asker) -> Result<()> {
    let dir = core.conversation_folder(&of.id)?;
    let now = core.flab_repository()?.now(name)?.files;
    lines::change(&dir.join(FILE), |bytes| {
        let known = tools_in(bytes).into_iter().find(|tool| tool.name == name);
        if known.is_none_or(|known| known.revision != of.revision) {
            return Ok(None);
        }
        let before = place(&dir, name, of.revision).join("before");
        put_folder(&before, |new| write_files(new, &now))?;
        Ok(Some(to_line(&Line {
            at: Timestamp::now(),
            event: Event::TakenBack {
                new: Some(now.is_empty()),
            },
            tool: name.to_owned(),
            revision: of.revision,
            by: Some(by.clone()),
        })))
    })
}

/// A revision to add to those that there are.
struct Next<'a> {
    name: &'a str,
    after: Files,
    /// The one that it goes back to.
    source: Option<u64>,
    /// Missing for the agent.
    by: Option<&'a Asker>,
}

/// Adds a revision, as the last of this tool. The three newest stay, and those that a step of the
/// draft can go back to.
fn add_revision(core: &Core, dir: &Path, bytes: &[u8], next: Next) -> Result<(ShownTool, Vec<u8>)> {
    let Next {
        name,
        after,
        mut source,
        by,
    } = next;
    let known = tools_in(bytes).into_iter().find(|tool| tool.name == name);
    let now = || Ok::<_, Error>(core.flab_repository()?.now(name)?.files);
    // What it is a change of: the last one if the person kept it, and otherwise the same as for the
    // last one, unless that was put away.
    let before = match &known {
        Some(last) => {
            let place = place(dir, name, last.revision);
            if source.is_none() && files_in(&place.join("after"))? == after {
                source = Some(last.origin()).filter(|origin| *origin != 0);
            }
            match last.decided {
                Some(Decided::Kept) => files_in(&place.join("after"))?,
                Some(Decided::PutAway) => now()?,
                None => files_in(&place.join("before"))?,
            }
        }
        None => now()?,
    };
    let revision = known.map_or(1, |last| last.revision + 1);
    let folder = place(dir, name, revision);
    put_folder(&folder, |new| {
        write_files(&new.join("before"), &before)?;
        write_files(&new.join("after"), &after)
    })?;
    let needed = draft_needs(dir, name);
    let old = fs::read_dir(dir.join(SHOWN).join(name));
    for old in old.into_iter().flatten().flatten() {
        let number = old.file_name().to_str().and_then(|one| one.parse().ok());
        if number.is_some_and(|one: u64| one + KEPT_REVISIONS <= revision && !needed.contains(&one))
        {
            let _ = fs::remove_dir_all(old.path());
        }
    }
    let title = Tool::load(&folder.join("after")).map_or_else(|_| name.to_owned(), |it| it.title);
    // The person has it like this already, so there is nothing to decide.
    let is_theirs = by.is_some() && before == after;
    let tool = ShownTool {
        name: name.to_owned(),
        title,
        revision,
        new: before.is_empty(),
        at: Timestamp::now(),
        decided: is_theirs.then_some(Decided::Kept),
        commit: None,
        source,
    };
    let line = |event| {
        to_line(&Line {
            at: tool.at,
            event,
            tool: name.to_owned(),
            revision,
            by: by.cloned(),
        })
    };
    let mut lines = line(Event::Shown {
        title: tool.title.clone(),
        new: tool.new,
        source,
    });
    if is_theirs {
        lines.extend(line(Event::Kept { commit: None }));
    }
    Ok((tool, lines))
}

/// Shows a tool as it was in this revision, as a new one, so that numbers only go up. 0 is the tool
/// that the person has themselves. Says whether it could.
pub(super) fn go_back(
    core: &Core,
    dir: &Path,
    name: &str,
    origin: u64,
    by: &Asker,
) -> Result<bool> {
    let mut is_done = false;
    lines::change(&dir.join(FILE), |bytes| {
        let known = tools_in(bytes).into_iter().find(|tool| tool.name == name);
        let Some(last) = known else {
            return Ok(None);
        };
        let shown = files_in(&place(dir, name, last.revision).join("after"))?;
        let after = match (origin, last.decided) {
            (0, Some(Decided::Kept)) => shown.clone(),
            (0, Some(Decided::PutAway)) => core.flab_repository()?.now(name)?.files,
            (0, None) => files_in(&place(dir, name, last.revision).join("before"))?,
            _ => files_in(&place(dir, name, origin).join("after"))?,
        };
        if after.is_empty() {
            return Ok(None);
        }
        // The agent goes on from it too, unless it is writing something else already.
        let folder = dir.join(DRAFTS).join(name);
        if files_in(&folder)? == shown {
            put_folder(&folder, |new| write_files(new, &after))?;
        }
        let next = Next {
            name,
            after,
            source: Some(origin),
            by: Some(by),
        };
        is_done = true;
        Ok(Some(add_revision(core, dir, bytes, next)?.1))
    })?;
    Ok(is_done)
}

/// Writes down what the person decided.
fn decide(core: &Core, name: &str, of: &InTalk, event: Event, by: &Asker) -> Result<()> {
    let decided = match event {
        Event::PutAway => Decided::PutAway,
        _ => Decided::Kept,
    };
    let line = Line {
        at: Timestamp::now(),
        event,
        tool: name.to_owned(),
        revision: of.revision,
        by: Some(by.clone()),
    };
    let path = core.conversation_folder(&of.id)?.join(FILE);
    lines::change(&path, |bytes| {
        let known = tools_in(bytes).into_iter().find(|tool| tool.name == name);
        let is_news = known.is_some_and(|known| {
            known.revision == of.revision && known.decided.is_none_or(|before| before != decided)
        });
        Ok(is_news.then(|| to_line(&line)))
    })
}

impl Core {
    /// The person doesn't want what the agent shows now. It stays in the folder of the conversation.
    pub fn put_tool_away(&self, tool: &str, of: &InTalk, by: &Asker) -> Result<Conversation> {
        may_edit(by)?;
        check_name(tool)?;
        made(self, tool, of)?;
        decide(self, tool, of, Event::PutAway, by)?;
        self.conversation(&of.id)
    }

    /// A tool of the person's, for a message about it. The agent reads the other files with
    /// `tool_guide`, and names the folder to change it.
    pub(crate) fn tool_card(&self, name: &str) -> Result<(String, String)> {
        check_name(name)?;
        let files = self.flab_repository()?.now(name)?.files;
        let about = files.get(TOOL_FILE).ok_or_else(|| {
            Error::NotFound(format!("your Flab repository has no tool in tools/{name}"))
        })?;
        let about = String::from_utf8_lossy(&about.bytes);
        let folder = self.flab_folder()?.unwrap_or_default().join("tools");
        let title = Tool::load(&folder.join(name)).map_or_else(|_| name.to_owned(), |it| it.title);
        let all: Vec<_> = files.keys().map(String::as_str).collect();
        let all = all.join(", ");
        Ok((
            format!("Tool: {title}"),
            format!("Folder: tools/{name}\nFiles: {all}\n\n{TOOL_FILE}:\n{about}"),
        ))
    }

    /// The Flab repository of the person, if something can be put into it now.
    fn flab_repository(&self) -> Result<Repository> {
        let folder = self.flab_folder()?.ok_or_else(|| {
            Error::Conflict(
                "the person has no Flab repository yet, and a tool is kept in there. They choose \
                 one on Flab's page, under “Setup”"
                    .to_owned(),
            )
        })?;
        let repository = Repository::open(&folder)?;
        repository.check()?;
        Ok(repository)
    }
}

impl TalkAgent<'_> {
    /// How to make a tool, or with `read` a file to look something up: `library/…`, or `tools/…` for
    /// what this conversation or the person has.
    pub fn tool_guide(
        &self,
        library: &[(String, Bytes)],
        read: Option<&str>,
        offset: u64,
    ) -> Result<Part> {
        let result = match read {
            // Better now than after the agent has written it.
            None => self.core.flab_repository().and_then(|_| {
                let how = HOW.trim().replace("{tools}", &self.known_tools()?);
                let library: Vec<_> = library.iter().map(|(name, _)| name.as_str()).collect();
                let how = how.replace("{library}", &library.join(", "));
                Ok(part_of(&format!("{how}\n\n{}", guide()), offset))
            }),
            Some(name) => self
                .look_up(library, name)
                .map(|text| part_of(&text, offset)),
        };
        self.recorded("tool_guide", read, result)
    }

    /// The person's tools, with what they select and share, so that names fit together.
    fn known_tools(&self) -> Result<String> {
        let Some(folder) = self.core.flab_folder()?.map(|flab| flab.join("tools")) else {
            return Ok("none".to_owned());
        };
        let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
        let mut all: Vec<String> = entries
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                check_name(&name).ok()?;
                let tool = Tool::load(&entry.path()).ok()?;
                Some(format!("`{name}` ({})", tool.title))
            })
            .collect();
        all.sort();
        Ok(match all.is_empty() {
            true => "none".to_owned(),
            false => all.join(", "),
        })
    }

    fn look_up(&self, library: &[(String, Bytes)], name: &str) -> Result<String> {
        let missing = || {
            Error::NotFound(format!(
                "there is no {name:?}. Read `library/src/model.ts` for the fields of things, \
                 another file of `library/`, or `tools/<name>/<file>`"
            ))
        };
        let (folder, rest) = name.split_once('/').ok_or_else(missing)?;
        if !is_inside(rest) {
            return Err(missing());
        }
        if folder == "library" {
            let file = library.iter().find(|(name, _)| name == rest);
            let (_, bytes) = file.ok_or_else(missing)?;
            return Ok(String::from_utf8_lossy(bytes).into_owned());
        }
        let (tool, file) = rest.split_once('/').ok_or_else(missing)?;
        if folder != "tools" || check_name(tool).is_err() {
            return Err(missing());
        }
        let draft = read_inside(&self.dir.join(DRAFTS).join(tool), file);
        let bytes = match draft {
            Some(bytes) => bytes,
            None => {
                let now = self.core.flab_repository()?.now(tool)?;
                let file = now.files.get(file).ok_or_else(missing)?;
                file.bytes.clone()
            }
        };
        String::from_utf8(bytes).map_err(|_| missing())
    }

    /// Takes over what the agent wrote, and gives the folder to check. A file that isn't named stays
    /// as it was: as the agent wrote it before, or as the person's own tool has it.
    pub fn write_tool(
        &self,
        name: &str,
        files: BTreeMap<String, Option<String>>,
        replace: &[Replace],
    ) -> Result<PathBuf> {
        let result = self.try_write_tool(name, files, replace);
        // What was shown is recorded once it is.
        match result {
            Err(error) => self.recorded(SHOW, Some(name), Err(error)),
            Ok(folder) => Ok(folder),
        }
    }

    fn try_write_tool(
        &self,
        name: &str,
        files: BTreeMap<String, Option<String>>,
        replace: &[Replace],
    ) -> Result<PathBuf> {
        check_name(name)?;
        let since = Timestamp::now() - SignedDuration::from_hours(1);
        // Also those with mistakes, so that an agent which can't repair one comes to an end.
        if folder::talk_operations(&self.dir, SHOW, since) >= MOST_IN_AN_HOUR {
            return Err(Error::NotAllowed(format!(
                "{MOST_IN_AN_HOUR} times in an hour is the most. Say what is still wrong, and let \
                 the person decide how to go on"
            )));
        }
        let repository = self.core.flab_repository()?;
        let known = read(&self.dir);
        if known.len() >= MOST_TOOLS && !known.iter().any(|tool| tool.name == name) {
            return Err(Error::NotAllowed(format!(
                "this conversation has {MOST_TOOLS} tools already. Change one of them, or the \
                 person begins another conversation"
            )));
        }
        let folder = self.dir.join(DRAFTS).join(name);
        let mut all = if folder.is_dir() {
            files_in(&folder)?
        } else {
            repository.now(name)?.files
        };
        for (file, text) in files {
            if !is_inside(&file) {
                return Err(Error::Invalid(format!("{file:?} isn't a path in a tool")));
            }
            match text {
                Some(text) => all.insert(file, plain(text)),
                None => all.remove(&file),
            };
        }
        for Replace { file, old, new } in replace {
            let known = all.get_mut(file);
            let known = known.ok_or_else(|| Error::Invalid(format!("there is no {file:?} yet")))?;
            let text = String::from_utf8_lossy(&known.bytes).into_owned();
            match text.matches(old.as_str()).count() {
                1 if !old.is_empty() => known.bytes = text.replacen(old, new, 1).into_bytes(),
                count => {
                    return Err(Error::Invalid(format!(
                        "nothing was changed, in no file: `old` has to be in {file} once, and \
                         {:?} is there {count} times. `tool_guide` reads the file as it is with \
                         `read: \"tools/{name}/{file}\"`",
                        old.chars().take(80).collect::<String>()
                    )));
                }
            }
        }
        if !all.contains_key(TOOL_FILE) {
            return Err(Error::Invalid(format!("a tool needs an {TOOL_FILE}")));
        }
        let size: usize = all.values().map(|file| file.bytes.len()).sum();
        if all.len() > MOST_FILES || size > LARGEST {
            return Err(Error::Invalid(format!(
                "a tool made here has at most {MOST_FILES} files and {LARGEST} bytes"
            )));
        }
        put_folder(&folder, |new| write_files(new, &all))?;
        Ok(folder)
    }

    /// Shows the person what was written last under this name, if the check has nothing against it.
    pub fn show_tool(&self, name: &str, problems: Option<String>) -> Result<ShownTool> {
        let result = match problems {
            Some(problems) => Err(Error::Invalid(problems)),
            None => self.in_steps(name, || self.try_show_tool(name)),
        };
        self.recorded(SHOW, Some(name), result)
    }

    fn try_show_tool(&self, name: &str) -> Result<ShownTool> {
        check_name(name)?;
        let folder = self.dir.join(DRAFTS).join(name);
        Tool::load(&folder).map_err(|problems| {
            let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
            Error::Invalid(problems.join("\n\n"))
        })?;
        let after = files_in(&folder)?;
        let path = self.dir.join(FILE);
        let mut shown = None;
        lines::add(&path, b"")?;
        lines::change(&path, |bytes| {
            let next = Next {
                name,
                after,
                source: None,
                by: None,
            };
            let (tool, line) = add_revision(self.core, &self.dir, bytes, next)?;
            shown = Some(tool);
            Ok(Some(line))
        })?;
        shown.ok_or_else(|| Error::Failed("the tool wasn't shown".to_owned()))
    }
}

fn plain(text: String) -> File {
    File {
        bytes: text.into_bytes(),
        runs: false,
    }
}

/// All files below a folder, without links. Nothing if there is no folder.
fn files_in(folder: &Path) -> Result<Files> {
    fn add(folder: &Path, before: &str, files: &mut Files) -> std::io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let about = entry.metadata()?;
            let name = format!("{before}{name}");
            if about.is_dir() {
                add(&entry.path(), &format!("{name}/"), files)?;
            } else if about.is_file() {
                use std::os::unix::fs::PermissionsExt;
                let runs = about.permissions().mode() & 0o100 != 0;
                let bytes = fs::read(entry.path())?;
                files.insert(name, File { bytes, runs });
            }
        }
        Ok(())
    }
    let mut files = Files::new();
    if folder.is_dir() {
        add(folder, "", &mut files).map_err(at(folder))?;
    }
    Ok(files)
}

/// Makes a folder complete under another name, and then puts it into its place.
fn put_folder(folder: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parent = folder.parent().unwrap_or(folder);
    fs::create_dir_all(parent).map_err(at(parent))?;
    let new = tempfile::Builder::new().prefix(".new-").tempdir_in(parent);
    let new = new.map_err(at(parent))?;
    let hidden = new.path().join("files");
    write(&hidden)?;
    if folder.exists() {
        fs::rename(folder, new.path().join("old")).map_err(at(folder))?;
    }
    fs::rename(&hidden, folder).map_err(at(folder))
}
