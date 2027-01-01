//! Adding, updating, removing and copying an extension of somebody else. Each first answers with one
//! question, and does it when `agree` names what the person saw.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use flab_factory::{
    ADDED_FILE, AddedLine, Origin, Problem, TOOL_FILE, Version, WORKSPACES, check_workspace_name,
    connectors, remove_added, write_added,
};
use flab_runner::asker::{Asker, Through, Who};
use flab_runner::git::strange::{self, Which};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::commands::{compare, readable};
use super::super::connections::only_a_person;
use super::super::edit::hash_of;
use super::super::{Tools, is_off, lock, on_disk, reference};
use super::parts::{self, AddedPart, SomeoneElses, gained, runs_other};
use super::{Line, Now, Seen, Yes, read_folder, read_list, write_whole};
use crate::error::at;
use crate::repository::{Edits, File, Files, Repository};
use crate::{Error, Result, index};

/// A longer file isn't in the difference between two versions.
const LARGEST_SHOWN: usize = 200_000;
/// Of a whole difference.
const LONGEST_DIFF: usize = 500_000;

const NO_NAME: &str = "This commit isn’t what a branch or a tag there has now. It can be an older one, \
                       or one that a stranger put into a copy: some hosts, such as GitHub, give out \
                       both under this address. Take a tag or the newest one if you aren’t sure.";

/// What a person wants to do.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChangeAdded {
    /// An address, with `@` and a tag or a commit after it if it has to be that one. Or the full path
    /// of a folder on this computer.
    Add {
        what: String,
        /// From [`AddedQuestion::again`].
        tag: Option<String>,
        agree: Option<String>,
    },
    /// Everything that a colleague added or updated.
    New {
        agree: Option<String>,
    },
    /// The newest version, or the commit in `to`, which is from [`AddedQuestion::again`].
    Update {
        name: String,
        to: Option<String>,
        tag: Option<String>,
        agree: Option<String>,
    },
    Remove {
        name: String,
        agree: Option<String>,
    },
    /// Copies its tools, connectors and workspaces into the Flab repository.
    Mine {
        name: String,
        agree: Option<String>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum AddedAnswer {
    /// Nothing counts yet. A person has to see this and say yes to it.
    Asks { question: Box<AddedQuestion> },
    /// It can't be added as it is, and nothing changed.
    Broken { broken: Vec<Broken> },
    /// There is nothing to do.
    Same {},
    Done {
        names: Vec<String>,
        /// Of the Flab repository, if it changed.
        commit: Option<String>,
        /// The new versions among them, also those that nobody was asked about.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        updated: Vec<Updated>,
    },
}

/// What the person hears after an update, with the way back.
#[derive(Debug, Serialize)]
pub struct Updated {
    pub name: String,
    pub before: Before,
    pub commit: String,
    pub tag: Option<String>,
    /// What to send to have the version from before again. A folder has only one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back: Option<Value>,
}

/// The one question, about one extension or about everything that is new.
#[derive(Debug, Serialize)]
pub struct AddedQuestion {
    pub of: Vec<AddedOne>,
    /// New ones that can't be used, and stay as they are.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub broken: Vec<Broken>,
    /// What changes in the Flab repository, or in the list of this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<AddedPlan>,
    /// Stands for all of this.
    pub agree: String,
    /// What to send for "yes".
    pub again: Value,
}

#[derive(Debug, Serialize)]
pub struct AddedOne {
    pub name: String,
    /// The address, or the folder.
    pub from: String,
    /// It is from a folder of this computer.
    pub here: bool,
    /// The exact commit. For a folder, what stands for its content.
    pub commit: String,
    pub tag: Option<String>,
    /// Stands for the content of all its files.
    pub content: String,
    /// The folder where Flab keeps these files, to read them.
    pub folder: PathBuf,
    pub parts: Vec<AddedPart>,
    /// After the yes, it can do whatever the person can.
    pub runs_programs: bool,
    pub not_added: Vec<SomeoneElses>,
    /// Files that Flab didn't take: each path, and what it is.
    pub left_out: Vec<(String, String)>,
    /// The sentences that everyone has to see.
    pub says: Vec<String>,
    /// What the person said yes to until now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<Before>,
}

/// An update.
#[derive(Debug, Serialize)]
pub struct Before {
    pub commit: String,
    pub tag: Option<String>,
    /// What the files of the new version have that is different.
    pub diff: String,
    /// What it can do now and couldn't. With none of these, pressing "Update" is enough.
    pub asks_again: Vec<String>,
    /// The commands that are the same and start other content, such as a changed script.
    pub runs_other: Vec<String>,
}

/// One commit in the Flab repository, or the list of this computer.
#[derive(Debug, Serialize)]
pub struct AddedPlan {
    /// The folder that the files are in.
    pub folder: PathBuf,
    pub files: Vec<String>,
    pub diff: String,
    /// The words of the commit. Nothing for the list of this computer, which isn't in Git.
    pub commit: Option<String>,
    /// What else is good to know.
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Broken {
    pub name: String,
    pub from: String,
    pub commit: Option<String>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Serialize)]
pub struct AddedList {
    pub list: Vec<Listed>,
    pub problems: Vec<Problem>,
    /// Flab runs with `--safe`, so nothing of them is loaded.
    pub safe: bool,
}

#[derive(Debug, Serialize)]
pub struct Listed {
    pub name: String,
    pub from: String,
    pub here: bool,
    /// As the line has it.
    pub commit: String,
    pub tag: Option<String>,
    pub state: AddedState,
    /// The commit that is in use, if there is one.
    pub used: Option<String>,
    /// Its tools and connectors by their full names, as far as they are in use.
    pub has: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AddedState {
    On,
    /// On the recovery screen.
    Off,
    /// Nothing of it is loaded until the person says yes.
    New,
    /// The line has another version than the person said yes to, and that one goes on.
    Changed,
    /// Another address with the same name is in use.
    Other,
}

/// What was got and looked at.
struct Looked {
    line: AddedLine,
    here: bool,
    /// More to say about how it was found.
    says: Vec<String>,
    seen: Seen,
    contents: parts::Contents,
    parts: Vec<AddedPart>,
}

/// The change in the Flab repository or in the list of this computer.
enum Lines {
    Stay,
    Write(AddedLine),
    Remove(String),
    Copy {
        name: String,
        from: String,
        commit: String,
    },
}

impl Tools {
    /// The extensions of others, whether or not this person said yes to them.
    pub fn added(&self) -> AddedList {
        let (now, off) = (self.added_now(), self.off());
        let list = now.lines.iter().map(|one| {
            let AddedLine {
                name,
                origin,
                commit,
                tag,
                ..
            } = &one.line;
            let used = one.yes.as_ref().filter(|_| one.whole && !one.other);
            let loaded = now
                .loaded
                .iter()
                .find(|it| used.is_some() && it.name == *name);
            let has = loaded
                .into_iter()
                .flat_map(|one| one.tools.iter().chain(&one.connectors));
            let mut has: Vec<_> = has.map(|(name, _)| name.clone()).collect();
            has.dedup();
            Listed {
                name: name.clone(),
                from: origin.text(),
                here: one.here,
                commit: commit.clone(),
                tag: tag.clone(),
                state: match used {
                    _ if one.other => AddedState::Other,
                    None => AddedState::New,
                    Some(_) if is_off(&off, name) => AddedState::Off,
                    Some(yes) if yes.commit != *commit => AddedState::Changed,
                    Some(_) => AddedState::On,
                },
                used: used.map(|yes| yes.commit.clone()),
                has,
            }
        });
        AddedList {
            list: list.collect(),
            problems: now.problems.clone(),
            safe: self.is_safe(),
        }
    }

    /// Only a person, on Flab's page or in a terminal. Without `agree`, this only looks.
    pub async fn change_added(&self, change: ChangeAdded, by: &Asker) -> Result<AddedAnswer> {
        // In a terminal, `flab` takes the yes only from somebody who types it.
        if by.through != Some(Through::Command) {
            only_a_person(by, "add, update or remove an extension")?;
        }
        if self.is_safe() {
            let message = "Flab runs with --safe, so extensions of others stay as they are";
            return Err(Error::Conflict(message.to_owned()));
        }
        let now = self.blocking("", |tools, _| Ok(tools.added_now())).await?;
        match change {
            ChangeAdded::Add { what, tag, agree } => self.add(&now, &what, tag, agree, by).await,
            ChangeAdded::New { agree } => self.take_new(&now, agree, by).await,
            ChangeAdded::Update {
                name,
                to,
                tag,
                agree,
            } => self.update(&now, &name, to, tag, agree, by).await,
            ChangeAdded::Remove { name, agree } => {
                known(&now, &name)?;
                let again = json!({"do": "remove", "name": name});
                let lines = Lines::Remove(name);
                self.finish(Vec::new(), Vec::new(), lines, agree.into(), again, by)
                    .await
            }
            ChangeAdded::Mine { name, agree } => {
                let line = known(&now, &name)?;
                let yes = line.yes.as_ref().filter(|_| line.whole && !line.other);
                let yes = yes.ok_or_else(|| {
                    Error::Conflict(format!("add {name} first, so that you have seen it"))
                })?;
                // The Flab repository can be shared, and nobody else should read where your folders
                // are.
                let from = match &line.line.origin {
                    Origin::Folder(_) => name.clone(),
                    origin @ Origin::Git { .. } => origin.text(),
                };
                let commit = yes.commit.clone();
                let again = json!({"do": "mine", "name": name});
                let lines = Lines::Copy { name, from, commit };
                self.finish(Vec::new(), Vec::new(), lines, agree.into(), again, by)
                    .await
            }
        }
    }

    async fn add(
        &self,
        now: &Now,
        what: &str,
        tag: Option<String>,
        agree: Option<String>,
        by: &Asker,
    ) -> Result<AddedAnswer> {
        let (origin, version) = if what.starts_with('/') {
            let folder = Path::new(what).canonicalize().map_err(|error| {
                Error::Invalid(format!("the folder {what} can't be read: {error}"))
            })?;
            let is_plain = folder.to_str().is_some_and(|path| !path.contains('\n'));
            if !folder.is_dir() || !is_plain {
                return Err(Error::Invalid(format!(
                    "{what} isn't a folder with a plain name"
                )));
            }
            (Origin::Folder(folder), Version::Newest)
        } else {
            Origin::parse(what).map_err(Error::Invalid)?
        };
        let name = origin.name().map_err(Error::Invalid)?;
        let mut same = now.lines.iter().filter(|one| one.line.name == name);
        if let Some(other) = same.find(|one| !one.line.origin.is_same(&origin)) {
            let message = format!(
                "you have another {name}, from {}. Remove that one first",
                other.line.origin.text()
            );
            return Err(Error::Conflict(message));
        }
        if matches!(origin, Origin::Git { .. }) {
            // Before anything is fetched for nothing.
            self.blocking("", |tools, _| tools.repository()?.check())
                .await?;
        }
        let (which, tag) = match version {
            Version::Newest => (Which::Newest, None),
            Version::Tag(tag) => (Which::Tag(tag.clone()), Some(tag)),
            // Only with a yes, whose hash has the tag in it.
            Version::Commit(commit) => (Which::Commit(commit), tag.filter(|_| agree.is_some())),
        };
        let seen = self.get(&origin, &which).await?;
        let again = json!({
            "do": "add",
            "what": match &origin {
                Origin::Git { url, .. } => format!("{url}@{}", seen.commit),
                Origin::Folder(_) => origin.text(),
            },
            "tag": tag,
        });
        let line = AddedLine {
            commit: seen.commit.clone(),
            origin,
            name,
            tag,
            line: 0,
        };
        self.offer(now, line, seen, Vec::new(), agree.into(), again, by)
            .await
    }

    async fn update(
        &self,
        now: &Now,
        name: &str,
        to: Option<String>,
        tag: Option<String>,
        agree: Option<String>,
        by: &Asker,
    ) -> Result<AddedAnswer> {
        let AddedLine {
            origin, tag: had, ..
        } = known(now, name)?.line.clone();
        let mut says = Vec::new();
        let (which, tag) = match (&origin, to, &had) {
            (Origin::Folder(_), ..) => (Which::Newest, None),
            (_, Some(to), _) if flab_factory::is_whole_hash(&to) => {
                (Which::Commit(to), tag.filter(|_| agree.is_some()))
            }
            (_, Some(_), _) => {
                let message = "an update goes to a whole commit".to_owned();
                return Err(Error::Invalid(message));
            }
            (Origin::Git { url, .. }, None, Some(had)) => {
                let tags = strange::tags(url, &self.place_to_get()?).await?;
                let newest = newest(had, &tags);
                (Which::Tag(newest.clone()), Some(newest))
            }
            (_, None, None) => (Which::Newest, None),
        };
        let seen = self.get(&origin, &which).await?;
        let line = known(now, name)?;
        if tag.is_some() && tag == had && seen.commit != line.line.commit {
            says.push(moved(
                had.as_deref().unwrap_or_default(),
                &line.line.commit,
                &seen.commit,
            ));
        }
        let again = json!({"do": "update", "name": name, "to": seen.commit, "tag": tag});
        let line = AddedLine {
            commit: seen.commit.clone(),
            origin,
            name: name.to_owned(),
            tag,
            line: 0,
        };
        let agreed = match agree {
            None if goes_without_a_question(by) => Agreed::ByUpdate,
            agree => agree.into(),
        };
        self.offer(now, line, seen, says, agreed, again, by).await
    }

    /// Asks about one version, unless it is the one that counts already.
    #[expect(
        clippy::too_many_arguments,
        reason = "each is one thing that the two ways have found"
    )]
    async fn offer(
        &self,
        now: &Now,
        line: AddedLine,
        seen: Seen,
        says: Vec<String>,
        agreed: Agreed,
        again: Value,
        by: &Asker,
    ) -> Result<AddedAnswer> {
        let has = now.lines.iter().find(|one| one.line.name == line.name);
        let is_same = has.is_some_and(|one| {
            let yes = one.yes.as_ref().filter(|_| one.whole && !one.other);
            one.line.commit == line.commit
                && one.line.tag == line.tag
                && yes.is_some_and(|yes| yes.content == seen.content)
        });
        if is_same {
            return Ok(AddedAnswer::Same {});
        }
        let here = matches!(line.origin, Origin::Folder(_));
        match self.look_into(line.clone(), here, says, seen).await? {
            Ok(looked) => {
                let lines = Lines::Write(line);
                self.finish(vec![looked], Vec::new(), lines, agreed, again, by)
                    .await
            }
            Err(broken) => Ok(AddedAnswer::Broken {
                broken: vec![broken],
            }),
        }
    }

    async fn take_new(&self, now: &Now, agree: Option<String>, by: &Asker) -> Result<AddedAnswer> {
        let is_new = |one: &&Line| {
            let used = one.yes.as_ref().filter(|_| one.whole);
            !one.other && used.is_none_or(|yes| yes.commit != one.line.commit)
        };
        let (mut of, mut broken) = (Vec::new(), Vec::new());
        for one in now.lines.iter().filter(is_new) {
            let line = one.line.clone();
            let which = Which::Commit(line.commit.clone());
            let mut says = Vec::new();
            let got = self.get(&line.origin, &which).await;
            let got = got.and_then(|seen| {
                let is_it = seen.commit == line.commit;
                let changed = || Error::Conflict("the folder has changed. Update it".to_owned());
                is_it.then_some(seen).ok_or_else(changed)
            });
            let seen = match got {
                Ok(seen) => seen,
                Err(error) => {
                    broken.push(Broken {
                        name: line.name,
                        from: line.origin.text(),
                        commit: Some(line.commit),
                        problems: vec![Problem {
                            file: ADDED_FILE.into(),
                            line: Some(line.line),
                            message: format!("Flab couldn't get it: {error}."),
                            fix: "Try again, or ask whoever added it.".to_owned(),
                        }],
                    });
                    continue;
                }
            };
            // Somebody else wrote the line, and it could name one version and be another.
            if let (Origin::Git { url, .. }, Some(tag)) = (&line.origin, &line.tag) {
                let place = self.place_to_get()?;
                match strange::commit_of_tag(url, tag, &place).await {
                    Ok(Some(commit)) if commit == line.commit => {}
                    Ok(Some(commit)) => says.push(moved(tag, &line.commit, &commit)),
                    Ok(None) => says.push(format!("There is no tag {tag} there any more.")),
                    Err(_) => says.push(format!("Flab couldn’t check that this is {tag}.")),
                }
            }
            match self.look_into(line, one.here, says, seen).await? {
                Ok(looked) => of.push(looked),
                Err(one) => broken.push(one),
            }
        }
        if of.is_empty() {
            return Ok(if broken.is_empty() {
                AddedAnswer::Same {}
            } else {
                AddedAnswer::Broken { broken }
            });
        }
        let again = json!({"do": "new"});
        self.finish(of, broken, Lines::Stay, agree.into(), again, by)
            .await
    }

    fn place_to_get(&self) -> Result<PathBuf> {
        let place = self.added_folder();
        std::fs::create_dir_all(&place).map_err(at(&place))?;
        Ok(place)
    }

    /// Gets one version into the data folder, if it isn't there already.
    async fn get(&self, origin: &Origin, which: &Which) -> Result<Seen> {
        let from = origin.text();
        let url = match origin {
            Origin::Folder(folder) => {
                let folder = folder.clone();
                return self
                    .blocking("", move |tools, _| {
                        tools.keep_files(&from, None, true, &read_folder(&folder)?)
                    })
                    .await;
            }
            Origin::Git { url, .. } => url,
        };
        if let Which::Commit(commit) = which {
            let (from, commit) = (from.clone(), commit.clone());
            let seen = self.blocking("", move |tools, _| Ok(tools.got(&from, &commit)));
            if let Some(seen) = seen.await? {
                return Ok(seen);
            }
        }
        let place = self.place_to_get()?;
        let (commit, files) = strange::get(url, which, &place).await?;
        let named = match which {
            Which::Newest | Which::Tag(_) => true,
            Which::Commit(_) => strange::is_named(url, &commit, &place).await?,
        };
        self.blocking("", move |tools, _| {
            tools.keep_files(&from, Some(commit), named, &files)
        })
        .await
    }

    /// Reads and builds what was got, as `flab check` does.
    async fn look_into(
        &self,
        line: AddedLine,
        here: bool,
        says: Vec<String>,
        seen: Seen,
    ) -> Result<std::result::Result<Looked, Broken>> {
        let (folder, name) = (self.files_folder(&seen.content), line.name.clone());
        let contents = self
            .blocking("", move |_, _| Ok(parts::contents(&folder, &name)))
            .await?;
        let mut read = parts::read(&self.shared.builder, &contents).await;
        if read.as_ref().is_ok_and(Vec::is_empty) {
            let others = contents.others.iter();
            let others: Vec<_> = others
                .map(|it| format!("{}: {}.", it.path, it.why))
                .collect();
            read = Err(vec![Problem {
                file: line.name.clone().into(),
                line: None,
                message: "There is no tool, panel or connector in it that can be added.".to_owned(),
                fix: if others.is_empty() {
                    "An extension has an extension.yaml, or folders with one in tools/ or \
                     connectors/."
                        .to_owned()
                } else {
                    others.join(" ")
                },
            }]);
        }
        Ok(match read {
            Ok(parts) => Ok(Looked {
                line,
                here,
                says,
                seen,
                contents,
                parts,
            }),
            Err(problems) => Err(Broken {
                name: line.name,
                from: line.origin.text(),
                commit: Some(seen.commit),
                problems,
            }),
        })
    }

    /// Asks, or does it if the person saw exactly this.
    async fn finish(
        &self,
        of: Vec<Looked>,
        broken: Vec<Broken>,
        lines: Lines,
        agreed: Agreed,
        mut again: Value,
        by: &Asker,
    ) -> Result<AddedAnswer> {
        let mut ones = Vec::new();
        for looked in &of {
            ones.push(self.describe_added(looked).await?);
        }
        let by = by.clone();
        let step = self
            .blocking("", move |tools, _| {
                tools.try_change(&of, ones, &lines, &agreed, by)
            })
            .await?;
        let (of, plan, agree) = match step {
            Step::Done(answer) => return Ok(answer),
            Step::Ask { of, plan, agree } => (of, plan, agree),
        };
        again["agree"] = json!(agree);
        let plan = match plan {
            Some(Planned { mut plan, sides }) => {
                plan.diff = short(compare(&sides[0], &sides[1]).await?);
                Some(plan)
            }
            None => None,
        };
        let question = AddedQuestion {
            of,
            broken,
            plan,
            agree,
            again,
        };
        Ok(AddedAnswer::Asks {
            question: Box::new(question),
        })
    }

    async fn describe_added(&self, looked: &Looked) -> Result<AddedOne> {
        let Looked {
            line,
            here,
            seen,
            parts,
            contents,
            ..
        } = looked;
        let yes = {
            let (name, origin) = (line.name.clone(), line.origin.clone());
            let find = move |tools: &Self, _: &str| {
                let yes = tools.yes(&name);
                let place = yes.as_ref().filter(|yes| yes.is_for(&origin));
                let files = place.filter(|yes| tools.has_files(&yes.content));
                let files = files.map(|yes| read_folder(&tools.files_folder(&yes.content)));
                Ok((yes, files.transpose()?))
            };
            self.blocking("", find).await?
        };
        let starts = parts.iter().any(|part| !part.commands.is_empty());
        let mut says = Vec::new();
        says.push(if *here {
            "Nobody checked this. It is a copy of a folder on your computer.".to_owned()
        } else {
            format!(
                "Nobody checked this. It is from {}, and whoever can write there decides what is \
                 in it.",
                line.origin.text()
            )
        });
        says.push(if starts {
            "It starts programs on your computer, and there is no sandbox around them. With them it \
             can do whatever you can: read and change your files, use your sign-ins, and send \
             anything anywhere."
                .to_owned()
        } else {
            "It starts no programs on your computer. Its tools have no network and no files, and a \
             connector reaches only the servers that it names."
                .to_owned()
        });
        if let Some(was) = yes.0.as_ref().filter(|yes| !yes.is_for(&line.origin)) {
            says.push(format!(
                "This is from another place than the {} that you had, which was from {}. What the \
                 tools of that one stored is removed.",
                line.name, was.from
            ));
        }
        if !seen.named {
            says.push(NO_NAME.to_owned());
        }
        says.extend(looked.says.iter().cloned());
        let before = match yes {
            (Some(yes), Some(files)) if yes.is_for(&line.origin) => {
                Some(self.before(line, seen, parts, yes, files.files).await?)
            }
            _ => None,
        };
        Ok(AddedOne {
            name: line.name.clone(),
            from: line.origin.text(),
            here: *here,
            commit: seen.commit.clone(),
            tag: line.tag.clone(),
            content: seen.content.clone(),
            folder: self.files_folder(&seen.content),
            parts: parts.clone(),
            runs_programs: starts,
            not_added: contents.others.clone(),
            left_out: seen.left.clone(),
            says,
            before,
        })
    }

    async fn before(
        &self,
        line: &AddedLine,
        seen: &Seen,
        parts: &[AddedPart],
        yes: Yes,
        was: BTreeMap<String, Vec<u8>>,
    ) -> Result<Before> {
        let old = self.files_folder(&yes.content);
        let name = line.name.clone();
        let old = self
            .blocking("", move |_, _| Ok(parts::contents(&old, &name)))
            .await?;
        // It worked when the person said yes. If this Flab reads it in another way, all of it is new.
        let old = parts::read(&self.shared.builder, &old)
            .await
            .unwrap_or_default();
        let now = self.files_folder(&seen.content);
        let now = self
            .blocking("", move |_, _| read_folder(&now))
            .await?
            .files;
        let side = |files: &BTreeMap<String, Vec<u8>>, others: &BTreeMap<String, Vec<u8>>| {
            let changed = files
                .iter()
                .filter(|(path, bytes)| others.get(*path) != Some(*bytes));
            let texts = changed.map(|(path, bytes)| (path.clone(), shown_text(bytes)));
            texts.collect::<BTreeMap<_, _>>()
        };
        let diff = compare(&side(&was, &now), &side(&now, &was)).await?;
        Ok(Before {
            commit: yes.commit,
            tag: yes.tag,
            diff: short(diff),
            asks_again: gained(&old, parts),
            runs_other: runs_other(&old, parts),
        })
    }

    /// Everything from here on happens at once, for one Flab at a time.
    fn try_change(
        &self,
        of: &[Looked],
        ones: Vec<AddedOne>,
        lines: &Lines,
        agreed: &Agreed,
        by: Asker,
    ) -> Result<Step> {
        let _one = lock(&self.shared.editing);
        let _held = self.hold_added()?;
        let planned = self.plan(lines)?;
        let seen = json!([
            planned
                .as_ref()
                .map(|(it, _)| (&it.plan.folder, &it.plan.commit, &it.sides)),
            ones.iter()
                .map(|one| json!([
                    one.name,
                    one.from,
                    one.commit,
                    one.tag,
                    one.content,
                    one.parts,
                    one.says,
                ]))
                .collect::<Vec<_>>(),
        ]);
        let hash = hash_of(&seen.to_string());
        let at_once = matches!(agreed, Agreed::ByUpdate)
            && !of.is_empty()
            && of.iter().zip(&ones).all(|(looked, one)| {
                let before = one.before.as_ref();
                let can_the_same = before.is_some_and(|before| before.asks_again.is_empty());
                can_the_same && looked.says.is_empty() && looked.seen.named
            })
            && planned.as_ref().is_none_or(|(_, how)| match how {
                // What somebody changed there by hand would go into the commit.
                How::Commit(_, now, _) => !now.uncommitted.contains(ADDED_FILE),
                How::Write(..) => true,
            });
        if !at_once && !matches!(agreed, Agreed::To(agree) if *agree == hash) {
            return Ok(Step::Ask {
                of: ones,
                plan: planned.map(|(planned, _)| planned),
                agree: hash,
            });
        }
        // The files could be others than those that were read a moment ago.
        if let Some(one) = of.iter().find(|one| !self.has_files(&one.seen.content)) {
            let message = format!(
                "the files of {} changed while Flab looked. Try again",
                one.line.name
            );
            return Err(Error::Conflict(message));
        }
        let commit = match planned {
            Some((planned, How::Commit(repository, now, edits))) => {
                repository.check()?;
                let held = repository.hold()?;
                let message = planned.plan.commit.unwrap_or_default();
                let mut now = *now;
                now.uncommitted.remove(ADDED_FILE);
                Some(repository.change(&held, "", &now, &edits, [&message, &message])?)
            }
            Some((_, How::Write(file, text))) => {
                write_whole(&file, text.as_bytes())?;
                None
            }
            None => None,
        };
        let mut names = Vec::new();
        for Looked { line, seen, .. } in of {
            let yes = Yes {
                from: line.origin.text(),
                commit: seen.commit.clone(),
                tag: line.tag.clone(),
                content: seen.content.clone(),
                at: Timestamp::now(),
                by: by.clone(),
            };
            // What another one of this name stored isn't for this one.
            if self
                .yes(&line.name)
                .is_some_and(|was| !was.is_for(&line.origin))
            {
                self.shared.core.forget_stored(&line.name)?;
                self.forget_links_of(&line.name)?;
            }
            self.say_yes(&line.name, &yes)?;
            names.push(line.name.clone());
        }
        match lines {
            Lines::Remove(name) => {
                self.take_yes_back(name)?;
                self.forget_links_of(name)?;
                self.shared.core.forget_stored(name)?;
                self.forget_built(name)?;
                names.push(name.clone());
            }
            Lines::Copy { name, .. } => names.push(name.clone()),
            Lines::Stay | Lines::Write(_) => {}
        }
        self.forget_what_counts();
        let mut index = self.shared.core.unsynced_index();
        let change = index::write(&mut index.db)?;
        for name in &names {
            index::announce(&change, "tool.changed", &reference(name))?;
        }
        change.commit()?;
        drop(index);
        self.shared.news.send_replace(());
        let updated = of.iter().zip(ones).filter_map(|(looked, one)| {
            let before = one.before?;
            let back = json!({"do": "update", "name": one.name, "to": before.commit});
            Some(Updated {
                name: one.name,
                back: (!looked.here).then_some(back),
                before,
                commit: one.commit,
                tag: one.tag,
            })
        });
        Ok(Step::Done(AddedAnswer::Done {
            names,
            commit,
            updated: updated.collect(),
        }))
    }

    /// Removes what Flab built of the tools of an extension.
    fn forget_built(&self, name: &str) -> Result<()> {
        let folder = self.dir();
        let place = on_disk(name);
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let found = entry.file_name().to_string_lossy().into_owned();
            if found.split('.').next() == Some(&place) {
                std::fs::remove_dir_all(entry.path()).map_err(at(&entry.path()))?;
            }
        }
        let is_one = |tool: &String| super::extension_of(tool) == Some(name);
        lock(&self.shared.seen).retain(|tool, _| !is_one(tool));
        Ok(())
    }

    /// What changes in the two lists, or in the Flab repository.
    fn plan(&self, lines: &Lines) -> Result<Option<(Planned, How)>> {
        match lines {
            Lines::Stay => Ok(None),
            Lines::Copy { name, from, commit } => self.plan_copy(name, from, commit).map(Some),
            Lines::Write(line) if matches!(line.origin, Origin::Folder(_)) => self.plan_here(
                |before| write_added(before, line, true).map_err(Error::Conflict),
                Vec::new(),
            ),
            Lines::Write(line) => {
                let flab = self.flab_of_added()?;
                let version = line
                    .tag
                    .clone()
                    .unwrap_or_else(|| line.commit[..12].to_owned());
                let write = |before: Option<&str>| write_added(before, line, false);
                let what = |is_there: bool| {
                    let verb = if is_there { "Update" } else { "Add" };
                    format!("{verb} the extension {} ({version})", line.name)
                };
                self.plan_line(&flab, &line.name, write, what, Vec::new())
            }
            Lines::Remove(name) => {
                let mut notes = self.uses_of(name)?;
                notes.push("What its tools stored for themselves is removed too.".to_owned());
                let now = self.added_now();
                let line = known(&now, name)?;
                let remove = |before: Option<&str>| {
                    remove_added(before.unwrap_or_default(), name, line.here)
                };
                if line.here {
                    return self.plan_here(|before| remove(before).map_err(Error::Conflict), notes);
                }
                let flab = self.flab_of_added()?;
                let what = |_| format!("Remove the extension {name}");
                self.plan_line(&flab, name, remove, what, notes)
            }
        }
    }

    /// The list of this computer, which has no history.
    fn plan_here(
        &self,
        write: impl FnOnce(Option<&str>) -> Result<String>,
        notes: Vec<String>,
    ) -> Result<Option<(Planned, How)>> {
        let folder = self.shared.core.data().to_owned();
        let before = read_list(&folder)?;
        let after = write(before.as_deref())?;
        if before.as_ref() == Some(&after) {
            return Ok(None);
        }
        let side = |text: Option<String>| {
            BTreeMap::from_iter(text.map(|text| (ADDED_FILE.to_owned(), text)))
        };
        let file = folder.join(ADDED_FILE);
        let planned = Planned {
            plan: AddedPlan {
                folder,
                files: vec![ADDED_FILE.to_owned()],
                diff: String::new(),
                commit: None,
                notes,
            },
            sides: [side(before), side(Some(after.clone()))],
        };
        Ok(Some((planned, How::Write(file, after))))
    }

    /// One commit of `extensions.yaml`.
    fn plan_line(
        &self,
        flab: &Path,
        name: &str,
        write: impl FnOnce(Option<&str>) -> std::result::Result<String, String>,
        what: impl FnOnce(bool) -> String,
        mut notes: Vec<String>,
    ) -> Result<Option<(Planned, How)>> {
        let repository = Repository::open_at_top(flab)?;
        repository.check()?;
        let before = read_list(flab)?;
        let after = write(before.as_deref()).map_err(Error::Conflict)?;
        let now = repository.now_of(&[ADDED_FILE])?;
        if before.as_ref() == Some(&after) && !now.uncommitted.contains(ADDED_FILE) {
            return Ok(None);
        }
        let edits = Edits::from([(
            ADDED_FILE.to_owned(),
            Some(File {
                bytes: after.clone().into_bytes(),
                runs: false,
            }),
        )]);
        repository.check_edits("", &now, &edits)?;
        let committed = repository.committed("", ADDED_FILE)?;
        let committed = committed.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        // What was changed by hand is in the difference, and goes into the one commit.
        if now.uncommitted.contains(ADDED_FILE) {
            notes.push(format!(
                "{ADDED_FILE} has changes that nobody committed. They go into this commit."
            ));
        }
        notes.extend(repository.left_out().into_iter().map(str::to_owned));
        let is_there = committed.as_deref().is_some_and(|text| {
            let (lines, _) = flab_factory::read_added(text, Path::new(ADDED_FILE), false);
            lines.iter().any(|line| line.name == name)
        });
        let side = |text: Option<String>| {
            BTreeMap::from_iter(text.map(|text| (ADDED_FILE.to_owned(), text)))
        };
        let planned = Planned {
            plan: AddedPlan {
                folder: flab.to_owned(),
                files: vec![ADDED_FILE.to_owned()],
                diff: String::new(),
                commit: Some(what(is_there)),
                notes,
            },
            sides: [side(committed), side(Some(after))],
        };
        Ok(Some((
            planned,
            How::Commit(Box::new(repository), Box::new(now), edits),
        )))
    }

    /// The files of an extension as those of the person, in one commit.
    fn plan_copy(&self, name: &str, from: &str, commit: &str) -> Result<(Planned, How)> {
        let flab = self.flab_of_added()?;
        let now = self.added_now();
        let loaded = now.loaded.iter().find(|one| one.name == name);
        let loaded = loaded.ok_or_else(|| Error::NotFound(format!("there is no {name}")))?;
        let contents = parts::contents(&loaded.folder, name);
        let own = |full: &str| {
            let rest = full.split_once('/').map_or(full, |(_, rest)| rest);
            rest.split_once('.')
                .map_or(rest, |(_, part)| part)
                .to_owned()
        };
        let mut places: Vec<(String, PathBuf)> = Vec::new();
        for (full, folder) in &loaded.tools {
            places.push((format!("tools/{}", own(full)), folder.clone()));
        }
        let inside = connectors(None);
        for (full, folder) in &loaded.connectors {
            let name = own(full);
            // It would take the place of Flab's own in every connection.
            if inside.contains_key(&name) {
                return Err(Error::Conflict(format!(
                    "Flab has a connector `{name}` of its own, and this one would take its place. \
                     Copy the folder yourself, with another name: {}",
                    folder.display()
                )));
            }
            places.push((format!("connectors/{name}"), folder.clone()));
        }
        let mut files: Files = Files::new();
        for (place, folder) in &places {
            if flab.join(place).symlink_metadata().is_ok() {
                return Err(taken(place));
            }
            for (path, mut bytes) in read_folder(folder)?.files {
                if path == TOOL_FILE {
                    let mut text = format!("# Copied from {from} {commit}\n").into_bytes();
                    let start = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
                    text.extend(start);
                    bytes = text;
                }
                files.insert(format!("{place}/{path}"), File { bytes, runs: false });
            }
        }
        for one in &contents.workspaces {
            let path = format!("{WORKSPACES}/{one}.yaml");
            if let Some(problem) = check_workspace_name(one, Path::new(&path)) {
                return Err(Error::Conflict(problem.to_string()));
            }
            if flab.join(&path).symlink_metadata().is_ok() {
                return Err(taken(&path));
            }
            let file = loaded.folder.join(&path);
            let bytes = std::fs::read(&file).map_err(at(&file))?;
            files.insert(path, File { bytes, runs: false });
        }
        let repository = Repository::open_at_top(&flab)?;
        repository.check()?;
        let names: Vec<_> = files.keys().map(String::as_str).collect();
        let now = repository.now_of(&names)?;
        let side = files.iter();
        let side = side.map(|(path, file)| (path.clone(), shown_text(&file.bytes)));
        let side = BTreeMap::from_iter(side);
        let touched: BTreeSet<_> = places.iter().map(|(place, _)| place.clone()).collect();
        let workspaces = contents.workspaces.iter();
        let touched = touched
            .into_iter()
            .chain(workspaces.map(|one| format!("{WORKSPACES}/{one}.yaml")));
        let mut notes = vec![
            "The copy counts as yours. Flab doesn’t show whose it was behind its title any more, and \
             asks you before each of its commands first runs. Whoever can write into your Flab \
             repository can change it."
                .to_owned(),
            format!("{name} stays as it is, next to your copy. Remove it if you don’t need both."),
        ];
        notes.extend(repository.left_out().into_iter().map(str::to_owned));
        let planned = Planned {
            plan: AddedPlan {
                folder: flab,
                files: touched.collect(),
                diff: String::new(),
                commit: Some(if from == name {
                    format!("Copy {name} at {}", &commit[..12])
                } else {
                    format!("Copy {name} from {from} at {}", &commit[..12])
                }),
                notes,
            },
            sides: [BTreeMap::new(), side],
        };
        let edits: Edits = files
            .into_iter()
            .map(|(path, file)| (path, Some(file)))
            .collect();
        repository.check_edits("", &now, &edits)?;
        Ok((
            planned,
            How::Commit(Box::new(repository), Box::new(now), edits),
        ))
    }

    /// The connections that stop working without an extension.
    fn uses_of(&self, name: &str) -> Result<Vec<String>> {
        let all = self.found()?.all;
        let uses = all.iter().filter_map(|(connection, found)| {
            let uses = found.shared.as_ref().map(|side| side.uses.as_str());
            let yours = found.yours.as_ref().map(|side| side.uses.as_str());
            let is_it = |uses: &str| super::extension_of(uses) == Some(name);
            let used = uses.is_some_and(is_it) || yours.is_some_and(is_it);
            used.then(|| format!("The connection `{connection}` uses it, and won’t work any more."))
        });
        Ok(uses.collect())
    }

    fn flab_of_added(&self) -> Result<PathBuf> {
        Ok(self.repository()?.flab().to_owned())
    }
}

/// The plan, with the files before and after it, whose difference is still to make.
struct Planned {
    plan: AddedPlan,
    sides: [BTreeMap<String, String>; 2],
}

enum How {
    Commit(Box<Repository>, Box<crate::repository::Now>, Edits),
    Write(PathBuf, String),
}

enum Step {
    Done(AddedAnswer),
    Ask {
        of: Vec<AddedOne>,
        plan: Option<Planned>,
        agree: String,
    },
}

/// What the person agreed to before Flab looked.
enum Agreed {
    Nothing,
    /// They pressed "Update", which is the yes to a version that can do no more than the one before.
    /// Every other button only says that Flab looks at something.
    ByUpdate,
    /// To the question with this hash.
    To(String),
}

impl From<Option<String>> for Agreed {
    fn from(agree: Option<String>) -> Self {
        agree.map_or(Self::Nothing, Self::To)
    }
}

/// Whoever presses "Update" on Flab's page has asked for the new version. A command in a terminal
/// shows it first, because an agent can start one too.
fn goes_without_a_question(by: &Asker) -> bool {
    by.who == Who::Person && by.through != Some(Through::Command)
}

fn known<'a>(now: &'a Now, name: &str) -> Result<&'a Line> {
    let mut lines: Vec<_> = now
        .lines
        .iter()
        .filter(|one| one.line.name == name)
        .collect();
    // Of two with the same name, the one that counts.
    lines.sort_by_key(|one| one.other);
    let line = lines.first().copied();
    line.ok_or_else(|| Error::NotFound(format!("there is no extension {name:?} of somebody else")))
}

fn taken(place: &str) -> Error {
    Error::Conflict(format!(
        "there is already something at {place} in your Flab repository, and a copy overwrites \
         nothing. Rename yours first"
    ))
}

fn moved(tag: &str, before: &str, now: &str) -> String {
    format!(
        "The tag {tag} was moved: it was {before}, and is {now} now. Authors rarely do that, so ask \
         why."
    )
}

/// The highest version among the tags that are written like this one. The same one if there is none.
fn newest(tag: &str, tags: &[String]) -> String {
    fn read(tag: &str) -> Option<(&str, Vec<u64>)> {
        let start = tag.find(|c: char| c.is_ascii_digit())?;
        let (word, numbers) = tag.split_at(start);
        let numbers = numbers.split('.').map(|number| number.parse().ok());
        Some((word, numbers.collect::<Option<Vec<_>>>()?))
    }
    let Some((word, had)) = read(tag) else {
        return tag.to_owned();
    };
    let versions = tags.iter().filter_map(|tag| {
        let (other, numbers) = read(tag)?;
        (other == word && numbers > had).then_some((numbers, tag))
    });
    let highest = versions.max();
    highest.map_or_else(|| tag.to_owned(), |(_, tag)| tag.clone())
}

fn shown_text(bytes: &[u8]) -> String {
    if bytes.len() > LARGEST_SHOWN {
        return format!(
            "This file is too long to show. It has {} bytes, and stands for {}.\n",
            bytes.len(),
            super::content_of(&BTreeMap::from([(String::new(), bytes.to_vec())]))
        );
    }
    readable(bytes)
}

/// The first part of a difference that nobody reads to its end.
fn short(diff: String) -> String {
    if diff.len() <= LONGEST_DIFF {
        return diff;
    }
    let mut end = LONGEST_DIFF;
    while !diff.is_char_boundary(end) {
        end -= 1;
    }
    let end = diff[..end].rfind('\n').unwrap_or(end);
    format!(
        "{}\n\nThe rest is too long to show. Look at the files.\n",
        &diff[..end]
    )
}
