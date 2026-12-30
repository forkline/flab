//! The factories of the Flab repository: reading them as they are in the files, keeping what a person
//! types, and saving it with a commit. See `docs/decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it`.
//!
//! A draft is in the data folder, in `drafts/factories/<name>.json`, and nothing else is kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use flab_factory::{Plan as FactoryPlan, Problem, check_factory_text, read_plan, workers_of};
use flab_runner::asker::{Asker, Who};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::commands::compare;
use super::edit::{Edited, Plan, Touched, hash_of};
use super::{Tools, lock};
use crate::definitions::is_name;
use crate::error::at;
use crate::model::Ref;
use crate::repository::{Edits, File, Repository};
use crate::{Error, Result, index, may_change};

const KIND: &str = "flab/factory";
const CHANGED: &str = "factory.changed";
const FOLDER: &str = "factories";
const FILE: &str = "factory.yaml";
/// A page takes no longer text from a tool.
const LARGEST: usize = 100_000;

/// A factory in a list.
#[derive(Debug, Serialize)]
pub struct Listed {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub name: String,
    /// The latest commit, if that has it. Only then can a run use it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub stages: usize,
    pub problems: usize,
    /// Something in its folder isn't committed.
    pub changed: bool,
    pub draft: bool,
}

/// A factory with its file, and what somebody is typing.
#[derive(Debug, Serialize)]
pub struct Shown {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Where the file is in the Flab repository.
    pub file: String,
    /// Missing if it can't be shown, and `problems` says why.
    pub text: Option<String>,
    /// Stands for this text.
    pub base: Option<String>,
    /// The file isn't committed like this.
    pub changed: bool,
    pub plan: FactoryPlan,
    pub problems: Vec<Problem>,
    pub workers: BTreeMap<String, Engine>,
    /// Goes up with each change of the draft.
    pub revision: u64,
    pub draft: Option<ShownDraft>,
    /// The file of its draft can't be read. Throwing the draft away repairs that.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub damaged: bool,
}

#[derive(Debug, Serialize)]
pub struct Engine {
    pub engine: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ShownDraft {
    pub text: String,
    /// Stands for the file that it started from.
    pub base: Option<String>,
    pub plan: FactoryPlan,
    pub problems: Vec<Problem>,
}

/// A change of a draft. Without `text` it goes away.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDraft {
    /// The one that was seen.
    pub revision: u64,
    pub text: Option<String>,
    pub base: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SaveFactory {
    /// That of the draft that was seen.
    pub revision: u64,
    /// Instead of the draft's: the person has seen this file, and wants theirs over it. Empty if
    /// there was none.
    pub base: Option<String>,
    /// From the plan that the person saw.
    pub agree: Option<String>,
}

/// The file of a draft. It stays without a text, so that the revision never goes back.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Draft {
    revision: u64,
    text: Option<String>,
    base: Option<String>,
    /// The revision that was saved last, so that asking again after a lost reply isn't refused.
    #[serde(skip_serializing_if = "Option::is_none")]
    saved: Option<u64>,
    #[serde(skip)]
    damaged: bool,
}

/// What Git knows about the factories. Nothing if there is no Git repository.
#[derive(Default)]
struct InGit {
    commit: Option<String>,
    committed: BTreeSet<String>,
    changed: BTreeSet<String>,
}

impl InGit {
    fn read(flab: &Path) -> Self {
        let read = || -> Result<Self> {
            let repository = Repository::open_factories(flab)?;
            let (commit, committed) = repository.in_head()?.unzip();
            Ok(Self {
                commit,
                committed: committed.unwrap_or_default(),
                changed: repository.changed()?,
            })
        };
        read().unwrap_or_default()
    }

    fn commit_of(&self, name: &str) -> Option<String> {
        let commit = self.commit.as_ref();
        commit.filter(|_| self.committed.contains(name)).cloned()
    }
}

/// The file of a factory as it is now.
enum Text {
    Is(String),
    Missing,
    /// It isn't shown, and why.
    Not(&'static str),
}

impl Text {
    fn read(flab: &Path, name: &str) -> Self {
        let folder = flab.join(FOLDER).join(name);
        let file = folder.join(FILE);
        // Whoever reads this may not read what a link leads to.
        if [&flab.join(FOLDER), &folder, &file]
            .iter()
            .any(|path| path.is_symlink())
        {
            return Self::Not("It is a link, and Flab only shows files that are really there.");
        }
        match fs::metadata(&file) {
            Ok(about) if about.len() > LARGEST as u64 => Self::Not("It is too large to show here."),
            Ok(_) => fs::read_to_string(&file).map_or(Self::Not("It isn't UTF-8 text."), Self::Is),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::Missing,
            Err(_) => Self::Not("It can't be read."),
        }
    }
}

impl Tools {
    /// Those in the Flab repository, by name.
    pub async fn factories(&self) -> Result<Vec<Listed>> {
        self.blocking("", |tools, _| {
            let flab = tools.factory_flab()?;
            let git = InGit::read(&flab);
            let mut names = git.committed.clone();
            names.extend(folders(&flab.join(FOLDER))?);
            names.retain(|name| is_name(name));
            names
                .into_iter()
                .map(|name| tools.listed(&flab, &git, name))
                .collect()
        })
        .await
    }

    fn listed(&self, flab: &Path, git: &InGit, name: String) -> Result<Listed> {
        let text = Text::read(flab, &name);
        let (plan, problems) = read_one(flab, &name, &text);
        let draft = self.read_draft(&name)?;
        Ok(Listed {
            reference: reference(&name),
            commit: git.commit_of(&name),
            stages: plan.stages.len(),
            problems: problems.len() + usize::from(draft.damaged),
            changed: git.changed.contains(&name),
            draft: draft.text.is_some(),
            name,
        })
    }

    pub async fn factory(&self, name: &str) -> Result<Shown> {
        self.blocking(name, |tools, name| {
            let (flab, folder) = tools.factory_folder(name)?;
            let git = InGit::read(&flab);
            let text = Text::read(&flab, name);
            let (plan, mut problems) = read_one(&flab, name, &text);
            let draft = tools.read_draft(name)?;
            if draft.damaged {
                problems.push(Problem {
                    file: draft_name(name),
                    line: None,
                    message: "The draft of this factory can't be read.".to_owned(),
                    fix: "Throw the draft away.".to_owned(),
                });
            }
            let workers = workers_of(&folder).into_iter().map(|(name, worker)| {
                let engine = Engine {
                    engine: worker.engine,
                    model: worker.model,
                    mode: worker.mode,
                };
                (name, engine)
            });
            let shown = draft.text.map(|text| {
                let (plan, problems) = read_one(&flab, name, &Text::Is(text.clone()));
                ShownDraft {
                    text,
                    base: draft.base,
                    plan,
                    problems,
                }
            });
            let text = match text {
                Text::Is(text) => Some(text),
                Text::Missing | Text::Not(_) => None,
            };
            Ok(Shown {
                reference: reference(name),
                name: name.to_owned(),
                commit: git.commit_of(name),
                file: format!("{FOLDER}/{name}/{FILE}"),
                base: text.as_deref().map(hash_of),
                text,
                changed: git.changed.contains(name),
                plan,
                problems,
                workers: workers.collect(),
                revision: draft.revision,
                draft: shown,
                damaged: draft.damaged,
            })
        })
        .await
    }

    /// Keeps what somebody types. Nothing in the Flab repository changes.
    pub async fn draft_factory(&self, name: &str, new: NewDraft, by: &Asker) -> Result<u64> {
        may_change(by)?;
        if new.text.as_ref().is_some_and(|text| text.len() > LARGEST) {
            let message = "this text is too long for a factory.yaml";
            return Err(Error::Invalid(message.to_owned()));
        }
        self.blocking(name, move |tools, name| {
            // One that is gone can still have a draft to throw away.
            if new.text.is_some() {
                tools.factory_folder(name)?;
            } else {
                check_name(name)?;
            }
            tools.write_draft(name, new, None)
        })
        .await
    }

    /// Commits the draft, or without one what is in the file and not committed. First answers with a
    /// plan, and does it when `agree` names that plan.
    pub async fn save_factory(&self, name: &str, new: SaveFactory, by: &Asker) -> Result<Edited> {
        if by.who != Who::Person {
            let message = "only a person can change a factory, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let step = self
            .blocking(name, move |tools, name| tools.try_save(name, &new))
            .await?;
        Ok(match step {
            Step::Done(edited) => edited,
            Step::Plan(mut plan, changes) => {
                for (before, after) in changes {
                    plan.diff += &compare(&before, &after).await?;
                }
                Edited::Plan { plan }
            }
            Step::Changed(base, before, after) => {
                let diff = compare(&before, &after).await?;
                Edited::Changed { base, diff }
            }
        })
    }

    fn try_save(&self, name: &str, new: &SaveFactory) -> Result<Step> {
        // Two pages of this process wait for each other. Others meet at Git's own lock.
        let _one = lock(&self.shared.editing);
        let (flab, folder) = self.factory_folder(name)?;
        let repository = Repository::open_factories(&flab)?;
        repository.check()?;
        let held = match new.agree {
            Some(_) => Some(repository.hold()?),
            None => None,
        };
        let mut now = repository.now(name)?;
        let before = match now.files.get(FILE) {
            Some(file) => Some(
                String::from_utf8(file.bytes.clone())
                    .map_err(|_| Error::Conflict(format!("{FILE} isn't text")))?,
            ),
            None => None,
        };
        // Also if Git ignores it.
        let place = folder.join(FILE);
        if before.is_none() && place.exists() {
            let message = format!("{FOLDER}/{name}/{FILE} is there, but not in Git");
            return Err(Error::Conflict(message));
        }
        let draft = self.read_draft(name)?;
        if draft.revision != new.revision {
            // It was saved, and whoever agreed to that never got the reply.
            if new.agree.is_some() && draft.text.is_none() && draft.saved == Some(new.revision) {
                return Ok(Step::Done(Edited::Same {}));
            }
            return Err(changed_draft());
        }
        if draft.damaged {
            let message = "the draft of this factory can't be read, so throw it away first";
            return Err(Error::Conflict(message.to_owned()));
        }
        let has_draft = draft.text.is_some();
        let Some(text) = draft.text.or_else(|| before.clone()) else {
            return Err(Error::NotFound("there is nothing to save".to_owned()));
        };
        let path = format!("{FOLDER}/{name}/{FILE}");
        let sides =
            |text: Option<String>| BTreeMap::from_iter(text.map(|text| (path.clone(), text)));
        let current = before.as_deref().map(hash_of);
        let seen = new.base.clone().or(draft.base);
        let seen = seen.filter(|base| !base.is_empty());
        if has_draft && seen != current && before.as_ref() != Some(&text) {
            return Ok(Step::Changed(current, sides(before), sides(Some(text))));
        }
        let problems = check_factory_text(&folder, Some(name), &text);
        let own = problems.into_iter().filter(|problem| problem.file == place);
        let own: Vec<_> = own
            .map(|problem| {
                let line = problem
                    .line
                    .map_or_else(String::new, |line| format!("{line}: "));
                format!("{line}{} {}", problem.message, problem.fix)
            })
            .collect();
        if !own.is_empty() {
            let message = format!("{path} has mistakes, so it isn't saved. {}", own.join(" "));
            return Err(Error::Invalid(message));
        }
        let is_same = before.as_ref() == Some(&text);
        let is_dirty = now.uncommitted.contains(FILE);
        if is_same && !is_dirty {
            self.forget_draft(name, new.revision);
            return Ok(Step::Done(Edited::Same {}));
        }
        let edits = Edits::from([(
            FILE.to_owned(),
            Some(File {
                bytes: text.clone().into_bytes(),
                runs: now.files.get(FILE).is_some_and(|file| file.runs),
            }),
        )]);
        repository.check_edits(name, &now, &edits)?;
        let committed = repository.committed(name, FILE)?;
        let committed = committed.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        // What was changed by hand and would be written over gets a commit of its own first.
        let keeps = is_dirty && !is_same && before.is_some();
        let what = if committed.is_some() { "Change" } else { "Add" };
        let message = format!("{what} the factory {name}");
        let keep = format!("Keep what was changed by hand in the factory {name}");
        let mut commits = vec![message.clone()];
        let mut first = Vec::new();
        if keeps {
            commits.insert(0, keep.clone());
            first.push(path.clone());
        }
        let seen = json!([flab, name, text, current, committed, commits]);
        let agree = hash_of(&seen.to_string());
        if let Some(held) = held.filter(|_| new.agree.as_deref() == Some(&agree)) {
            // A file that is gone isn't committed as gone first.
            if !keeps && !is_same {
                now.uncommitted.remove(FILE);
            }
            // Without another text, the commit of what is there is the only one.
            let keep = if is_same { &message } else { &keep };
            let commit = repository.change(&held, name, &now, &edits, [keep, &message])?;
            drop(held);
            self.forget_draft(name, new.revision);
            return Ok(Step::Done(Edited::Done { commit }));
        }
        let mut notes = repository.left_out();
        if now.uncommitted.iter().any(|file| file != FILE) {
            notes.push(
                "Other files of this factory aren’t committed, so runs don’t see them. Flab leaves \
                 them as they are.",
            );
        }
        let plan = Plan {
            runs: Vec::new(),
            agree,
            folder: flab,
            files: vec![Touched {
                path: path.clone(),
                what: if committed.is_some() {
                    "changed"
                } else {
                    "new"
                },
            }],
            diff: String::new(),
            first,
            commits,
            lost: Vec::new(),
            stays: Vec::new(),
            notes,
        };
        // One difference for each commit, so that nothing gets into one that wasn't shown.
        let changes = match before {
            Some(by_hand) if keeps => vec![
                (sides(committed), sides(Some(by_hand.clone()))),
                (sides(Some(by_hand)), sides(Some(text))),
            ],
            _ => vec![(sides(committed), sides(Some(text)))],
        };
        Ok(Step::Plan(plan, changes))
    }

    fn factory_flab(&self) -> Result<PathBuf> {
        self.flab_repository()?.ok_or_else(|| {
            let message = "Flab doesn't know where your Flab repository is on this machine. Write its \
                           full path as `flab_repository` in settings.json in the data folder";
            Error::Invalid(message.to_owned())
        })
    }

    /// The Flab repository, and the folder of this factory in it.
    fn factory_folder(&self, name: &str) -> Result<(PathBuf, PathBuf)> {
        check_name(name)?;
        let flab = self.factory_flab()?;
        let folder = flab.join(FOLDER).join(name);
        if !folder.is_dir() {
            let message = format!("there is no factory `{name}`");
            return Err(Error::NotFound(message));
        }
        Ok((flab, folder))
    }

    fn draft_file(&self, name: &str) -> PathBuf {
        self.shared.core.data().join(draft_name(name))
    }

    fn read_draft(&self, name: &str) -> Result<Draft> {
        let path = self.draft_file(name);
        let draft = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).ok(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Draft::default()),
            Err(_) => None,
        };
        // One that can't be read is a problem of this factory alone. Its revision is lost, and the
        // time of the file is later than any that it had.
        Ok(draft.unwrap_or_else(|| Draft {
            revision: modified(&path),
            damaged: true,
            ..Draft::default()
        }))
    }

    /// Returns the new revision. `saved` is the one that was just saved.
    fn write_draft(&self, name: &str, new: NewDraft, saved: Option<u64>) -> Result<u64> {
        // Only one process at a time does this.
        let mut index = self.shared.core.unsynced_index();
        let lock = index::write(&mut index.db)?;
        let old = self.read_draft(name)?;
        if old.revision != new.revision {
            return Err(changed_draft());
        }
        let draft = Draft {
            revision: old.revision + 1,
            base: new
                .base
                .filter(|base| new.text.is_some() && !base.is_empty()),
            text: new.text,
            saved,
            damaged: false,
        };
        let path = self.draft_file(name);
        // Whoever is told may not know where the data is.
        let short = draft_name(name);
        let folder = path.parent().expect("it is in a folder");
        fs::create_dir_all(folder).map_err(at(&short))?;
        let file = tempfile::NamedTempFile::new_in(folder).map_err(at(&short))?;
        serde_json::to_writer(&file, &draft).map_err(|error| Error::Failed(error.to_string()))?;
        // Otherwise it can be empty after a power cut.
        file.as_file().sync_data().map_err(at(&short))?;
        file.persist(&path)
            .map_err(|error| at(&short)(error.error))?;
        index::announce(&lock, CHANGED, &reference(name))?;
        lock.commit()?;
        drop(index);
        self.shared.news.send_replace(());
        Ok(draft.revision)
    }

    /// After it was saved. What somebody typed meanwhile stays. The commit is made by now, so it
    /// says nothing if the draft can't be removed: that would look as if nothing had been saved.
    fn forget_draft(&self, name: &str, revision: u64) {
        let gone = NewDraft {
            revision,
            ..NewDraft::default()
        };
        // At worst it stays, and says the same as the file.
        let _ = self.write_draft(name, gone, Some(revision));
    }
}

enum Step {
    Done(Edited),
    /// With the file as it is and as it would be, for the difference.
    Plan(Plan, Vec<(Sides, Sides)>),
    Changed(Option<String>, Sides, Sides),
}

/// Files by their path, for a difference.
type Sides = BTreeMap<String, String>;

fn modified(path: &Path) -> u64 {
    let time = fs::symlink_metadata(path).and_then(|about| about.modified());
    let since = time
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or_default()
    })
}

/// The plan and the mistakes, with paths from the top of the Flab repository.
fn read_one(flab: &Path, name: &str, text: &Text) -> (FactoryPlan, Vec<Problem>) {
    let folder = flab.join(FOLDER).join(name);
    let (plan, mut problems) = match text {
        Text::Is(text) => (
            read_plan(text),
            check_factory_text(&folder, Some(name), text),
        ),
        Text::Missing => {
            let problem = Problem {
                file: folder.join(FILE),
                line: None,
                message: "There is no factory.yaml here.".to_owned(),
                fix: "Make the file, or remove the folder.".to_owned(),
            };
            (FactoryPlan::default(), vec![problem])
        }
        Text::Not(why) => {
            let problem = Problem {
                file: folder.join(FILE),
                line: None,
                message: (*why).to_owned(),
                fix: "Correct it in your editor.".to_owned(),
            };
            (FactoryPlan::default(), vec![problem])
        }
    };
    for problem in &mut problems {
        if let Ok(file) = problem.file.strip_prefix(flab) {
            // What is said about a file can quote it, and a link can lead anywhere.
            if file
                .ancestors()
                .any(|part| !part.as_os_str().is_empty() && flab.join(part).is_symlink())
            {
                "It is a link".clone_into(&mut problem.message);
                problem.fix.clear();
                problem.line = None;
            }
            problem.file = file.to_owned();
        }
    }
    (plan, problems)
}

/// Where the draft of a factory is, from the data folder.
fn draft_name(name: &str) -> PathBuf {
    Path::new("drafts")
        .join(FOLDER)
        .join(format!("{name}.json"))
}

fn folders(folder: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(at(folder)(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(at(folder))?;
        if entry.path().is_dir() {
            names.extend(entry.file_name().into_string().ok());
        }
    }
    Ok(names)
}

fn reference(name: &str) -> Ref {
    Ref::local(KIND, name.to_owned())
}

fn check_name(name: &str) -> Result<()> {
    if is_name(name) {
        return Ok(());
    }
    Err(Error::NotFound(format!("there is no factory {name:?}")))
}

fn changed_draft() -> Error {
    Error::Conflict("the draft of this factory has changed since you saw it".to_owned())
}

#[cfg(test)]
mod tests {
    use flab_runner::asker::{Turn, Worker};

    use super::*;
    use crate::Core;

    #[tokio::test]
    async fn only_the_person_saves_and_no_agent_writes_a_draft() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        let builder = flab_build::Builder::new(vec!["unused".into()]);
        let tools = Tools::new(
            core,
            builder,
            flab_extension::Host::new(Vec::new()),
            String::new(),
            Vec::new(),
            "token".to_owned(),
            false,
        );
        let tools = tools.unwrap();
        let asker = |who| Asker { who, through: None };
        let tool = Who::Tool {
            claimed_name: "flab/yaml".to_owned(),
        };
        let agent = Who::Agent(Worker::Turn(Turn {
            run: "r".to_owned(),
            stage: "s".to_owned(),
            visit: 1,
            attempt: 1,
        }));
        for who in [Who::Account, Who::Flab, tool.clone(), agent.clone()] {
            let by = asker(who);
            let saved = tools
                .save_factory("feature", SaveFactory::default(), &by)
                .await;
            assert!(matches!(saved, Err(Error::NotAllowed(_))));
        }
        // Without a Flab repository, the person gets as far as that.
        let person = asker(Who::Person);
        let saved = tools.save_factory("feature", SaveFactory::default(), &person);
        assert!(matches!(saved.await, Err(Error::Invalid(_))));
        let agent = asker(agent);
        let refused = tools.draft_factory("feature", NewDraft::default(), &agent);
        assert!(matches!(refused.await, Err(Error::NotAllowed(_))));
        for who in [Who::Person, tool] {
            let revision = tools.read_draft("feature").unwrap().revision;
            let gone = NewDraft {
                revision,
                ..NewDraft::default()
            };
            let by = asker(who);
            let written = tools.draft_factory("feature", gone, &by).await;
            assert_eq!(written.unwrap(), revision + 1);
        }
    }
}
