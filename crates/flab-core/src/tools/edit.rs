//! Making, changing and removing a tool from the page. See
//! `docs/decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first` and the two after it.
//!
//! Every edit goes through [`Tools::edit`]. It answers with a plan, and does exactly that plan when
//! the page agrees to it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flab_factory::{Mistake, Problem, TOOL_FILE, Tool, Written, check_tool_name};
use flab_factory::{check_draft, lost_comments, read_draft, write_draft};
use flab_runner::asker::{Asker, Who};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::asks::{Made, MadeIn};
use super::shown::{self as made_there, InTalk};
use super::{Tools, hex, lock, panel_page, shown};
use crate::error::at;
use crate::interface::{Interface, read_inside};
use crate::repository::{Change, Edits, File, Files, Now, Repository};
use crate::{Error, Result};

/// The difference of a larger file isn't shown.
const LARGEST_SHOWN: usize = 200_000;
const CODE: &str = "main.ts";
/// Of what a person asked for, in the words of a commit.
const LONGEST_TITLE: usize = 60;

/// What somebody wants to do with a tool.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// Make a panel, or change one. `base` stands for the file that the form started from.
    Save { draft: Value, base: Option<String> },
    /// Take what an agent made in a `run`, or else in a `conversation`. If somebody changed the same
    /// files meanwhile, this answers with [`Edited::Changed`]. `base` says that the person has seen those files, and wants the ones
    /// of the agent.
    Take {
        run: Option<String>,
        conversation: Option<InTalk>,
        base: Option<String>,
    },
    /// Write code that shows the same as the panel.
    ToCode { base: Option<String> },
    /// Bring back the files of the tool as they were after a commit.
    GoBack { commit: String },
    /// Undo the commit with which the person kept what an agent made in a conversation. They can keep
    /// it again after it.
    TakeBack { conversation: InTalk },
    /// Make a copy of the tool with this name that came with Flab.
    Copy {},
    /// Remove the tool.
    Remove {},
}

/// What came of asking for an edit.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Edited {
    /// Nothing happened yet. A person has to see this and agree to it.
    Plan {
        plan: Plan,
    },
    /// Somebody else changed the file since the form or the agent read it. Nothing happened.
    Changed {
        /// Stands for the file, or for all files, as they are now.
        base: Option<String>,
        /// From how it is now to what the form or the agent would make of it.
        diff: String,
    },
    /// The tool already is like that.
    Same {},
    Done {
        commit: String,
    },
}

#[derive(Debug, Serialize)]
pub struct Plan {
    /// Stands for all of this.
    pub agree: String,
    /// The Flab repository.
    pub folder: PathBuf,
    pub files: Vec<Touched>,
    /// The difference in files that people read.
    pub diff: String,
    /// Files with changes that nobody committed. They get a commit of their own first.
    pub first: Vec<String>,
    /// The words of the commits.
    pub commits: Vec<String>,
    /// Comments that won't be in the file any more.
    pub lost: Vec<String>,
    /// The commands that it may run from then on, on one line each. Only when somebody keeps what an
    /// agent made.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<String>,
    /// What stays in the folder, because Git doesn't have it.
    pub stays: Vec<String>,
    /// What else is good to know.
    pub notes: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Touched {
    pub path: String,
    /// `new`, `changed` or `removed`.
    pub what: &'static str,
}

/// The file of a panel, for the form.
#[derive(Debug, Serialize)]
pub struct Draft {
    /// Whether there is a tool with this name.
    pub there: bool,
    pub text: Option<String>,
    /// Stands for this text.
    pub base: Option<String>,
    /// The parts of the file. Missing if the form can't change it.
    pub draft: Option<Value>,
    /// Why not.
    pub problems: Vec<Problem>,
    /// It has code, so there is more to it than this file.
    pub code: bool,
    /// Why nothing can be saved right now.
    pub blocked: Option<String>,
}

/// What a tool would be.
#[derive(Debug, Default, Serialize)]
pub struct Preview {
    /// The text of the file of a panel. Missing if YAML can't say it.
    pub text: Option<String>,
    pub lost: Vec<String>,
    pub mistakes: Vec<Mistake>,
    /// Like in the list of tools, with the version to show. Only without mistakes.
    pub tool: Option<Value>,
}

impl Preview {
    /// With what is wrong in the files of a folder.
    pub(super) fn with(mut self, folder: &Path, problems: Vec<Problem>) -> Self {
        let problems = problems.into_iter().map(|problem| {
            let file = problem.file.strip_prefix(folder).unwrap_or(&problem.file);
            let place = match problem.line {
                Some(line) => format!("{}:{line}", file.display()),
                None => file.display().to_string(),
            };
            Mistake {
                path: Vec::new(),
                message: format!("{place}: {}", problem.message),
                fix: problem.fix,
                reads: None,
            }
        });
        self.mistakes = problems.collect();
        self
    }
}

/// Says that the tool of the person with this name takes the place of one of Flab's. It is in
/// `copies/<name>.json` in the data folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Copied {
    /// Where the copy is.
    pub folder: PathBuf,
    /// Stands for the original that was copied.
    pub original: String,
    /// False after going back to the original.
    pub used: bool,
    at: Timestamp,
    by: Asker,
}

pub(super) struct Planned {
    pub(super) plan: Plan,
    pub(super) edits: Edits,
    pub(super) now: Now,
}

/// What an edit comes to.
pub(super) enum Wanted {
    Edits {
        /// All files that the tool should have.
        files: Files,
        message: String,
        lost: Vec<String>,
    },
    Changed {
        base: Option<String>,
        before: Texts,
        after: Texts,
    },
}

/// Files that people read, by name.
type Texts = BTreeMap<String, String>;

impl Tools {
    /// Does an edit if `agreed` is what the plan for it says. Otherwise answers with the plan.
    pub async fn edit(
        &self,
        tool: &str,
        edit: Edit,
        agreed: Option<String>,
        flab: Interface,
        by: &Asker,
    ) -> Result<Edited> {
        may_edit(by)?;
        check_name(tool)?;
        let by = by.clone();
        let made = match &edit {
            Edit::Take {
                run, conversation, ..
            } => {
                let from = MadeIn::of(run.clone(), conversation.clone())?;
                Some(self.made(tool, &from).await?)
            }
            _ => None,
        };
        let step = self
            .blocking(tool, move |tools, tool| {
                tools.try_edit(tool, &edit, made.as_ref(), agreed.as_deref(), &flab, &by)
            })
            .await?;
        Ok(match step {
            Step::Done(edited) => edited,
            Step::Plan(mut plan, before, after) => {
                plan.diff = super::commands::compare(&before, &after).await?;
                Edited::Plan { plan }
            }
            Step::Changed(base, before, after) => {
                let diff = super::commands::compare(&before, &after).await?;
                Edited::Changed { base, diff }
            }
        })
    }

    fn try_edit(
        &self,
        tool: &str,
        edit: &Edit,
        made: Option<&Made>,
        agreed: Option<&str>,
        flab: &Interface,
        by: &Asker,
    ) -> Result<Step> {
        // Two pages of this process wait for each other. Others meet at Git's own lock.
        let _one = lock(&self.shared.editing);
        let repository = self.repository()?;
        repository.check()?;
        let held = match agreed {
            Some(_) => Some(repository.hold()?),
            None => None,
        };
        let now = repository.now(tool)?;
        let (files, message, lost) =
            match self.wanted(&repository, tool, (edit, made), &now, flab)? {
                Wanted::Edits {
                    files,
                    message,
                    lost,
                } => (files, message, lost),
                Wanted::Changed {
                    base,
                    before,
                    after,
                } => return Ok(Step::Changed(base, before, after)),
            };
        let runs = match edit {
            Edit::Take { .. } => commands_in(&files),
            _ => Vec::new(),
        };
        let Some(planned) = plan(&repository, tool, now, files, message, lost, runs)? else {
            // No plan named its commands, so they ask for themselves.
            self.note_yes(tool, edit, &[], by)?;
            self.note(tool, (edit, made), flab, by)?;
            self.note_talk(tool, edit, None, by)?;
            return Ok(Step::Done(Edited::Same {}));
        };
        let Planned { plan, edits, now } = planned;
        if let Some(held) = held.filter(|_| agreed == Some(plan.agree.as_str())) {
            let last = plan.commits.last().map_or("", String::as_str);
            let first = plan.commits.first().map_or("", String::as_str);
            let commit = repository.change(&held, tool, &now, &edits, [first, last])?;
            drop(held);
            self.note_yes(tool, edit, &plan.runs, by)?;
            self.note(tool, (edit, made), flab, by)?;
            self.note_talk(tool, edit, Some(&commit), by)?;
            self.want();
            return Ok(Step::Done(Edited::Done { commit }));
        }
        let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
        // Of a whole copy, the names say more.
        let shows = |name: &str| !is_made(name) && !matches!(edit, Edit::Copy {});
        for (name, file) in edits.iter().filter(|(name, _)| shows(name)) {
            let old = now.files.get(name);
            let sides = (readable(old), readable(file.as_ref()));
            if (old.is_some() && sides.0.is_none()) || (file.is_some() && sides.1.is_none()) {
                continue;
            }
            before.extend(sides.0.map(|text| (name.clone(), text)));
            after.extend(sides.1.map(|text| (name.clone(), text)));
        }
        Ok(Step::Plan(plan, before, after))
    }

    /// The files that the tool should have after an edit.
    pub(super) fn wanted(
        &self,
        repository: &Repository,
        tool: &str,
        (edit, made): (&Edit, Option<&Made>),
        now: &Now,
        flab: &Interface,
    ) -> Result<Wanted> {
        let mut files = now.files.clone();
        let mut lost = Vec::new();
        let is_new = files.is_empty();
        let message = match edit {
            Edit::Save { draft, base } => {
                let before = text_of(now)?;
                let written = write_draft(before.as_deref(), draft).ok_or_else(unwritable)?;
                if *base != before.as_deref().map(hash_of) {
                    let texts = |text| Texts::from([(TOOL_FILE.to_owned(), text)]);
                    return Ok(Wanted::Changed {
                        base: before.as_deref().map(hash_of),
                        before: texts(before.unwrap_or_default()),
                        after: texts(written.text),
                    });
                }
                let folder = self.folder_of(tool)?;
                let checked = check_draft(draft, &folder);
                if let Err(mistakes) = checked {
                    let said = mistakes.first().map(|one| one.message.clone());
                    return Err(Error::Invalid(said.unwrap_or_default()));
                }
                lost = written.lost;
                files.insert(TOOL_FILE.to_owned(), file(written.text));
                let what = if is_new { "Add" } else { "Change" };
                format!("{what} the panel {tool}")
            }
            Edit::Take { base, .. } => {
                let made = made.ok_or_else(|| Error::Failed("there is no result".to_owned()))?;
                let after = with_the_form(made, text_of(now)?.as_deref(), &mut lost);
                let seen = hash_of_all(&now.files);
                let (merged, clashes) = merge(&made.before, &after, &now.files);
                // A new tool can't be mixed with another one that has its name by now, and the changes
                // to one that is gone are no tool.
                let is_other = made.is_new != is_new && after != now.files;
                if (is_other || !clashes.is_empty()) && base.as_ref() != Some(&seen) {
                    let readable = |files: &Files| -> Texts {
                        let shown = files.iter().filter(|(name, _)| {
                            !is_made(name) && (is_other || clashes.contains(*name))
                        });
                        let texts = shown
                            .filter_map(|(name, file)| Some((name.clone(), readable(Some(file))?)));
                        texts.collect()
                    };
                    return Ok(Wanted::Changed {
                        base: Some(seen),
                        before: readable(&now.files),
                        after: readable(&after),
                    });
                }
                files = if is_other { after } else { merged };
                let what = if is_new { "Add" } else { "Change" };
                let title: String = made.title.chars().take(LONGEST_TITLE).collect();
                format!("{what} the tool {tool}: {title}")
            }
            Edit::ToCode { base } => {
                let before = text_of(now)?.unwrap_or_default();
                if *base != Some(hash_of(&before)) {
                    return Err(Error::Conflict(
                        "the file changed since you opened it. Open the form again".to_owned(),
                    ));
                }
                if files.contains_key(CODE) {
                    let message = format!("there is already a {CODE} in this tool");
                    return Err(Error::Conflict(message));
                }
                let (written, code) = to_code(&before, &self.folder_of(tool)?)?;
                lost = written.lost;
                files.insert(TOOL_FILE.to_owned(), file(written.text));
                files.insert(CODE.to_owned(), file(code));
                format!("Turn the panel {tool} into code")
            }
            Edit::GoBack { commit } => {
                files = repository.then(tool, commit)?;
                if files.is_empty() {
                    let message = format!("the tool {tool} wasn't there after {commit}");
                    return Err(Error::NotFound(message));
                }
                format!("Bring back the tool {tool} from {}", short(commit))
            }
            Edit::TakeBack { conversation } => {
                let commit = made_there::kept_with(&self.shared.core, tool, conversation)?;
                files = repository.before(tool, &commit)?;
                // It is like that already if Flab ended before it could say so.
                let changes = repository.changes(tool)?;
                let is_last = changes.first().is_some_and(|last| last.commit == commit);
                if !is_last && files != now.files {
                    let message = "the tool was changed since you kept it. Its history has every \
                                   version, and brings one back";
                    return Err(Error::Conflict(message.to_owned()));
                }
                format!("Take back the tool {tool}")
            }
            Edit::Copy {} => {
                if !is_new {
                    return Err(Error::Conflict(format!(
                        "you already have a tool in {}",
                        shown(&self.folder_of(tool)?).display()
                    )));
                }
                files = flab.copy_of(tool).ok_or_else(|| {
                    Error::NotFound(format!("Flab has no tool {tool:?} that can be copied"))
                })?;
                format!("Copy Flab's tool {tool}")
            }
            Edit::Remove {} => {
                if is_new {
                    return Err(Error::NotFound(format!("there is no tool {tool:?}")));
                }
                files.clear();
                format!("Remove the tool {tool}")
            }
        };
        Ok(Wanted::Edits {
            files,
            message,
            lost,
        })
    }

    /// The plan names the commands of the tool beside the button that keeps it, so that press is the
    /// yes to them. "Keep" of a workspace names none, and is no yes. `named` are those of the plan.
    fn note_yes(&self, tool: &str, edit: &Edit, named: &[String], by: &Asker) -> Result<()> {
        match edit {
            Edit::Take { .. } if named.is_empty() => Ok(()),
            Edit::Take { .. } => self.yes_by_keeping(tool, &self.folder_of(tool)?, by),
            Edit::Remove {} => self.forget_yes(tool),
            Edit::TakeBack { .. } if self.repository()?.now(tool)?.files.is_empty() => {
                self.forget_yes(tool)
            }
            _ => Ok(()),
        }
    }

    /// Writes into the conversation what the person did with its tool. `commit` did it.
    pub(super) fn note_talk(
        &self,
        tool: &str,
        edit: &Edit,
        commit: Option<&str>,
        by: &Asker,
    ) -> Result<()> {
        let core = &self.shared.core;
        match edit {
            Edit::Take {
                conversation: Some(of),
                ..
            } => {
                let kept = self.repository()?.now(tool)?.files;
                made_there::keep(core, tool, of, (&kept, commit), by)
            }
            Edit::TakeBack { conversation } => made_there::take_back(core, tool, conversation, by),
            _ => Ok(()),
        }
    }

    /// Remembers which tool takes the place of one of Flab's.
    pub(super) fn note(
        &self,
        tool: &str,
        (edit, made): (&Edit, Option<&Made>),
        flab: &Interface,
        by: &Asker,
    ) -> Result<()> {
        let copied = self.copied(tool);
        let folder = self.folder_of(tool)?;
        let known = copied.filter(|copied| copied.folder == folder);
        // A new tool with the name of an old copy is something else.
        let is_new = match edit {
            Edit::Save { base, .. } => base.is_none(),
            Edit::Take { .. } => made.is_some_and(|made| made.is_new),
            _ => false,
        };
        let new = match edit {
            Edit::Copy {} => flab.original(tool).map(|original| Copied {
                folder,
                original,
                used: true,
                at: Timestamp::now(),
                by: by.clone(),
            }),
            Edit::Remove {} => known.map(|known| Copied {
                used: false,
                ..known
            }),
            Edit::GoBack { .. } => known.map(|known| Copied {
                used: true,
                ..known
            }),
            Edit::Save { .. } | Edit::Take { .. } | Edit::TakeBack { .. } | Edit::ToCode { .. } => {
                if is_new {
                    let _ = fs::remove_file(self.copied_file(tool));
                }
                return Ok(());
            }
        };
        let Some(new) = new else {
            return Ok(());
        };
        let path = self.copied_file(tool);
        let place = path.parent().expect("it is in a folder");
        fs::create_dir_all(place).map_err(at(place))?;
        let mut file = tempfile::NamedTempFile::new_in(place).map_err(at(place))?;
        let json = serde_json::to_vec(&new).map_err(|error| Error::Failed(error.to_string()))?;
        file.write_all(&json).map_err(at(&path))?;
        file.persist(&path)
            .map_err(|error| at(&path)(error.error))?;
        Ok(())
    }

    pub(super) fn copied(&self, tool: &str) -> Option<Copied> {
        serde_json::from_slice(&fs::read(self.copied_file(tool)).ok()?).ok()
    }

    fn copied_file(&self, tool: &str) -> PathBuf {
        let place = self.shared.core.data().join("copies");
        place.join(format!("{tool}.json"))
    }

    pub(super) fn repository(&self) -> Result<Repository> {
        let (tools, problems) = self.own_folder();
        let flab = tools.as_deref().and_then(Path::parent).ok_or_else(|| {
            let why = problems.first().map(|problem| problem.message.clone());
            Error::Conflict(why.unwrap_or_else(|| {
                "Flab doesn't know where your Flab repository is on this machine. Write its full \
                 path as `flab_repository` in settings.json in the data folder"
                    .to_owned()
            }))
        })?;
        Repository::open(flab)
    }

    pub(super) fn folder_of(&self, tool: &str) -> Result<PathBuf> {
        let folder = self.own_folder().0.map(|tools| tools.join(tool));
        folder.ok_or_else(|| Error::Conflict("there is no Flab repository".to_owned()))
    }

    /// The commits that changed a tool, the newest first, and whether there is something newer that
    /// nobody committed.
    pub async fn changes(&self, tool: &str) -> Result<(Vec<Change>, bool)> {
        check_name(tool)?;
        self.blocking(tool, |tools, tool| {
            let repository = tools.repository()?;
            let is_newer = !repository.now(tool)?.uncommitted.is_empty();
            Ok((repository.changes(tool)?, is_newer))
        })
        .await
    }

    /// The tools that were removed, by name, and what keeps Flab from changing any.
    pub async fn removed(&self) -> Result<(BTreeSet<String>, Option<String>)> {
        self.blocking("", |tools, _| {
            Ok(match tools.repository() {
                Ok(repository) => {
                    let blocked = repository.check().err().map(|error| error.to_string());
                    (repository.removed()?, blocked)
                }
                Err(error) => (BTreeSet::new(), Some(error.to_string())),
            })
        })
        .await
    }

    /// The file of a panel, as the form needs it.
    pub async fn draft(&self, tool: &str) -> Result<Draft> {
        check_name(tool)?;
        self.blocking(tool, |tools, tool| {
            let folder = tools.folder_of(tool)?;
            let bytes = read_inside(&folder, TOOL_FILE);
            let text = bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
            let (draft, problems) = match text.as_deref().map(read_draft) {
                Some(Ok(draft)) => (Some(draft), Vec::new()),
                Some(Err(problems)) => (None, problems),
                None => (None, Vec::new()),
            };
            let blocked = tools.repository().and_then(|repository| repository.check());
            Ok(Draft {
                there: folder.is_dir() && !super::is_empty(&folder),
                base: text.as_deref().map(hash_of),
                text,
                draft,
                problems,
                code: folder.join(CODE).exists() || folder.join("dist/index.html").exists(),
                blocked: blocked.err().map(|error| error.to_string()),
            })
        })
        .await
    }

    /// Builds what a draft would be, in a place of its own.
    pub async fn preview(&self, tool: &str, draft: Value, by: &Asker) -> Result<Preview> {
        may_edit(by)?;
        check_name(tool)?;
        let (written, checked, folder) = self
            .blocking(tool, move |tools, tool| {
                // Without a Flab repository, a panel of a workspace can still be tried.
                let folder = tools.folder_of(tool);
                let folder = folder.unwrap_or_else(|_| tools.shared.core.data().join("no-folder"));
                let before = read_inside(&folder, TOOL_FILE);
                let before = before.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
                let written = write_draft(before.as_deref(), &draft);
                Ok((written, check_draft(&draft, &folder), folder))
            })
            .await?;
        let mut preview = Preview {
            text: written.as_ref().map(|written| written.text.clone()),
            lost: written.map(|written| written.lost).unwrap_or_default(),
            mistakes: Vec::new(),
            tool: None,
        };
        if preview.text.is_none() {
            return Err(unwritable());
        }
        let about = match checked {
            Ok(about) => about,
            Err(mistakes) => {
                preview.mistakes = mistakes;
                return Ok(preview);
            }
        };
        let whole = |message: String, fix: &str| Mistake {
            path: Vec::new(),
            message,
            fix: fix.to_owned(),
            reads: None,
        };
        let Some(panel) = panel_page(&about) else {
            let message = "A panel needs a `query` and a `show`.".to_owned();
            preview.mistakes = vec![whole(message, "Choose what it shows.")];
            return Ok(preview);
        };
        let new = self.new_preview(tool)?;
        let files = new.path().join("files");
        let _room = self.shared.room.acquire().await;
        // Nothing of the folder gets into a panel, and it may not be there yet.
        let nothing = tempfile::tempdir().map_err(|error| Error::Failed(error.to_string()))?;
        let builder = &self.shared.builder;
        let built = builder.build_panel(nothing.path(), &about.title, panel, &files);
        if let Err(problems) = built.await {
            let problems = problems.into_iter();
            preview.mistakes = problems
                .map(|problem| whole(problem.message, &problem.fix))
                .collect();
            return Ok(preview);
        }
        preview.tool = Some(self.keep_preview(tool, about, new, folder, None).await?);
        Ok(preview)
    }
}

enum Step {
    Done(Edited),
    /// With the files whose difference is shown, before and after.
    Plan(Plan, Texts, Texts),
    Changed(Option<String>, Texts, Texts),
}

/// The files that an agent made. A panel gets the text that the form would write, so it doesn't matter
/// who made it: `now` is the text that the file has now.
fn with_the_form(made: &Made, now: Option<&str>, lost: &mut Vec<String>) -> Files {
    let mut files = made.after.clone();
    let is_same = made.before.get(TOOL_FILE) == made.after.get(TOOL_FILE);
    let text = made.after.get(TOOL_FILE);
    let text = text.and_then(|file| str::from_utf8(&file.bytes).ok());
    let draft = text.and_then(|text| read_draft(text).ok());
    let draft = draft.filter(|draft| !is_same && draft.get("query").is_some());
    let (Some(text), Some(draft)) = (text, draft) else {
        return files;
    };
    // If somebody changed the file, its comments are compared with the one that the agent had.
    let before = made.before.get(TOOL_FILE);
    let before = before.and_then(|file| str::from_utf8(&file.bytes).ok());
    if let Some(written) = write_draft(before.or(now), &draft) {
        *lost = written.lost;
        // The agent's own comments too, except those that are in the list already.
        for comment in lost_comments(text, &written.text) {
            if !lost.contains(&comment) {
                lost.push(comment);
            }
        }
        files.insert(TOOL_FILE.to_owned(), file(written.text));
    }
    files
}

/// What both changed since `start`, together. A file that both changed in another way is the one of
/// `theirs`, and its name is in the second answer.
fn merge(start: &Files, theirs: &Files, now: &Files) -> (Files, BTreeSet<String>) {
    let mut merged = Files::new();
    let mut clashes = BTreeSet::new();
    let names: BTreeSet<_> = theirs.keys().chain(now.keys()).collect();
    for name in names {
        let [first, their, mine] = [start, theirs, now].map(|files| files.get(name));
        let file = if their == first {
            mine
        } else {
            if mine != first && mine != their {
                clashes.insert(name.clone());
            }
            their
        };
        merged.extend(file.map(|file| (name.clone(), file.clone())));
    }
    (merged, clashes)
}

/// The text of a file that people can read.
fn readable(file: Option<&File>) -> Option<String> {
    let text = str::from_utf8(&file?.bytes).ok()?;
    (text.len() <= LARGEST_SHOWN && !text.contains('\0')).then(|| text.to_owned())
}

/// Whether a build or a copy made this file, and nobody reads it.
fn is_made(name: &str) -> bool {
    name.starts_with("dist/") || name.starts_with("flab-tool/")
}

fn commands_in(files: &Files) -> Vec<String> {
    let text = files.get(TOOL_FILE).map(|file| str::from_utf8(&file.bytes));
    let about = text.and_then(|text| Tool::parse(text.ok()?, Path::new(TOOL_FILE)).ok());
    let commands = about.into_iter().flat_map(|about| about.commands);
    commands.map(|(_, command)| command.to_string()).collect()
}

/// Nothing if the tool already has exactly these files. `runs` are the commands that the person says
/// yes to with it.
pub(super) fn plan(
    repository: &Repository,
    tool: &str,
    now: Now,
    wanted: Files,
    message: String,
    lost: Vec<String>,
    runs: Vec<String>,
) -> Result<Option<Planned>> {
    let mut edits = Edits::new();
    for name in now.files.keys().filter(|name| !wanted.contains_key(*name)) {
        edits.insert(name.clone(), None);
    }
    let is_removed = wanted.is_empty();
    for (name, file) in wanted {
        if now.files.get(&name) != Some(&file) {
            edits.insert(name, Some(file));
        }
    }
    if edits.is_empty() {
        return Ok(None);
    }
    repository.check_edits(tool, &now, &edits)?;
    let path = |name: &String| format!("tools/{tool}/{name}");
    let files = edits.iter().map(|(name, file)| Touched {
        path: path(name),
        what: match file {
            None => "removed",
            Some(_) if now.files.contains_key(name) => "changed",
            Some(_) => "new",
        },
    });
    let files = files.collect();
    let first: Vec<_> = edits
        .keys()
        .filter(|name| now.uncommitted.contains(*name))
        .collect();
    let mut commits = Vec::new();
    if !first.is_empty() {
        commits.push(format!("Keep what was changed by hand in {tool}"));
    }
    commits.push(message);
    let first: Vec<_> = first.into_iter().map(path).collect();
    let stays = if is_removed {
        repository.ignored(tool)?
    } else {
        Vec::new()
    };
    let notes = repository.left_out();

    let mut hash = Sha256::new();
    let mut add = |part: &[u8]| {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    // All that the person reads. The files are below, and the commands can be in one that stays as it
    // is.
    let read = json!([repository.flab(), commits, lost, first, runs, stays, notes]);
    add(read.to_string().as_bytes());
    for (name, file) in &edits {
        add(name.as_bytes());
        for side in [now.files.get(name), file.as_ref()] {
            add(&[side.map_or(0, |side| 1 + u8::from(side.runs))]);
            add(side.map_or(&[], |side| &side.bytes));
        }
    }
    let plan = Plan {
        agree: hex(&hash.finalize()),
        folder: repository.flab().to_owned(),
        files,
        diff: String::new(),
        first,
        commits,
        lost,
        runs,
        stays,
        notes,
    };
    Ok(Some(Planned { plan, edits, now }))
}

/// The panel as code, and the `extension.yaml` that goes with it.
fn to_code(text: &str, folder: &Path) -> Result<(Written, String)> {
    let wrong = |message: String| Error::Conflict(message);
    let mut draft = read_draft(text)
        .map_err(|_| wrong("this file has mistakes. Correct them first".to_owned()))?;
    let tool = check_draft(&draft, folder).map_err(|mistakes| {
        let said = mistakes.first().map(|one| one.message.clone());
        wrong(said.unwrap_or_default())
    })?;
    let page = panel_page(&tool).ok_or_else(|| wrong("this tool has no panel".to_owned()))?;
    if let Value::Object(fields) = &mut draft {
        fields.shift_remove("query");
        fields.shift_remove("show");
        // Code has to say what a panel's query says by itself.
        if !tool.reads.is_empty() {
            fields.insert("reads".to_owned(), json!(tool.reads));
        }
        if !tool.requests.is_empty() {
            fields.insert("requests".to_owned(), json!(tool.requests));
        }
        if tool.wide {
            fields.insert("wide".to_owned(), json!("true"));
        }
    }
    let written = write_draft(Some(text), &draft).ok_or_else(unwritable)?;
    Ok((written, code_of(&page)))
}

fn code_of(page: &Value) -> String {
    let mut code =
        String::from("import { panel } from '@forkline/flab-tool/panel'\n\nawait panel(");
    // People expect the title first, and no fields that say nothing.
    let mut fields = page.as_object().cloned().unwrap_or_default();
    let mut sorted = serde_json::Map::new();
    for name in [
        "title", "inputs", "selects", "settings", "values", "query", "show",
    ] {
        if let Some(value) = fields.shift_remove(name)
            && !value.as_object().is_some_and(serde_json::Map::is_empty)
        {
            sorted.insert(name.to_owned(), value);
        }
    }
    sorted.extend(fields);
    write_code(&mut code, &Value::Object(sorted), 0, true);
    code += ")\n";
    code
}

/// A value the way that people write it in TypeScript.
fn write_code(code: &mut String, value: &Value, depth: usize, is_open: bool) {
    let one_line = |value: &Value| {
        let mut line = String::new();
        write_code(&mut line, value, 0, false);
        line
    };
    let fields: Vec<(Option<String>, &Value)> = match value {
        Value::Object(fields) => {
            let fields = fields.iter();
            fields
                .map(|(name, value)| (Some(name_in_code(name)), value))
                .collect()
        }
        Value::Array(items) => items.iter().map(|item| (None, item)).collect(),
        Value::String(text) => return *code += &quoted(text),
        other => return *code += &other.to_string(),
    };
    let [open, close] = if value.is_array() {
        ["[", "]"]
    } else {
        ["{", "}"]
    };
    let written = |(name, _): &(Option<String>, &Value), text: String| match name {
        Some(name) => format!("{name}: {text}"),
        None => text,
    };
    if !is_open {
        let parts: Vec<_> = fields
            .iter()
            .map(|field| written(field, one_line(field.1)))
            .collect();
        let space = if value.is_array() || parts.is_empty() {
            ""
        } else {
            " "
        };
        *code += &format!("{open}{space}{}{space}{close}", parts.join(", "));
        return;
    }
    let inner = "  ".repeat(depth + 1);
    *code += open;
    for field in &fields {
        let short = one_line(field.1);
        let is_long = inner.len() + short.len() + field.0.as_ref().map_or(0, String::len) > 90;
        let mut text = String::new();
        write_code(
            &mut text,
            field.1,
            depth + 1,
            is_long && !field.1.is_string(),
        );
        let _ = write!(code, "\n{inner}{},", written(field, text));
    }
    let _ = write!(code, "\n{}{close}", "  ".repeat(depth));
}

fn name_in_code(name: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let is_plain = name.starts_with(|c: char| plain(c) && !c.is_ascii_digit());
    if is_plain && name.chars().all(plain) {
        name.to_owned()
    } else {
        quoted(name)
    }
}

fn quoted(text: &str) -> String {
    // JSON knows what has to be escaped. Only the quotes are other ones.
    let json = Value::from(text).to_string();
    let inside = &json[1..json.len() - 1];
    let mut quoted = String::from("'");
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => quoted += "\\'",
            '\\' => match chars.next() {
                Some('"') => quoted.push('"'),
                Some(next) => quoted.extend(['\\', next]),
                None => {}
            },
            c if c.is_ascii() || c.is_alphanumeric() => quoted.push(c),
            // So that nothing in the code is invisible.
            c => {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(quoted, "\\u{unit:04x}");
                }
            }
        }
    }
    quoted + "'"
}

/// Only the person, on the page: no tool, no agent and no program.
pub(crate) fn may_edit(by: &Asker) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    let message = "only a person can change tools like this, on Flab's page";
    Err(Error::NotAllowed(message.to_owned()))
}

pub(crate) fn check_name(tool: &str) -> Result<()> {
    match check_tool_name(tool, Path::new("")) {
        None => Ok(()),
        Some(problem) => {
            let message = format!("{} {}", problem.message, problem.fix);
            Err(Error::Invalid(message))
        }
    }
}

fn file(text: String) -> File {
    File {
        bytes: text.into_bytes(),
        runs: false,
    }
}

fn text_of(now: &Now) -> Result<Option<String>> {
    let Some(file) = now.files.get(TOOL_FILE) else {
        return Ok(None);
    };
    let text = String::from_utf8(file.bytes.clone());
    text.map(Some)
        .map_err(|_| Error::Conflict(format!("{TOOL_FILE} isn't text")))
}

pub(super) fn hash_of(text: &str) -> String {
    hex(&Sha256::digest(text))
}

fn hash_of_all(files: &Files) -> String {
    let mut hash = Sha256::new();
    for (name, file) in files {
        for part in [name.as_bytes(), &[u8::from(file.runs)], &file.bytes] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    hex(&hash.finalize())
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

fn unwritable() -> Error {
    Error::Invalid("this can't be written as YAML".to_owned())
}
