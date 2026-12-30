//! The two files of a connection, and what a person does with them on Flab's page: their own one in
//! the data folder, and the shared one in the Flab repository. See
//! `docs/decisions/0101-shared-and-yours.md`.

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, DirBuilder};
use std::io::Write as _;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use flab_factory::{
    Connection, Connector, FoundConnection, FoundConnector, Merged, Side, connection_file, merge,
};
use flab_runner::asker::Asker;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Asked, Everything, FOLDER, How, approvals_of, check_name, describe, made_plain, said, titles_of,
};
use crate::error::at;
use crate::repository::{Edits, File, Repository};
use crate::tools::commands::{Question, compare};
use crate::tools::edit::{Plan, Touched, hash_of};
use crate::tools::{Tools, lock};
use crate::{Error, Result};

/// What a person can set up, and what is there already.
#[derive(Debug, Serialize)]
pub struct SetUp {
    pub connections: Vec<Value>,
    pub connectors: Vec<Value>,
    /// Whether there is a Flab repository, so that there is a shared file.
    pub has_file: bool,
    /// What keeps Flab from writing into it.
    pub blocked: Option<String>,
}

/// What a connection should be, from the form.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewConnection {
    /// Nothing removes it.
    pub connection: Option<Wanted>,
    /// Stands for the files that the person saw. Nothing if there were none.
    pub base: Option<String>,
    /// From the plan that the person saw, to remove a shared file.
    pub agree: Option<String>,
    /// The `content` of the question that the form showed. Without it, saving allows nothing.
    pub saw: Option<String>,
}

/// What saving a connection would allow.
#[derive(Debug, Serialize)]
pub struct WouldAllow {
    /// Nothing if it needs no yes, or if Flab asks after saving.
    question: Option<Question>,
    /// Somebody else changed what the person had allowed, so Flab asks about that by itself.
    asks_after: bool,
}

/// What a person set, checked and not written yet.
struct Checked {
    side: Side,
    yours: Option<String>,
    asked: Asked,
    /// Nobody else changed what they had allowed.
    is_theirs: bool,
}

/// The values that a person set in the form. Those that it doesn't name stay as they are.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wanted {
    pub uses: String,
    /// Only for one that is the person's own.
    pub title: Option<String>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    /// These go back to what the shared file says.
    #[serde(default)]
    pub reset: Vec<String>,
}

/// What a person does with a connection, besides its values.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Mine {
    /// The shared one isn't for them.
    Off {
        base: Option<String>,
    },
    On {
        base: Option<String>,
    },
    /// The shared one is gone, and theirs stands alone from now on.
    Keep {
        base: Option<String>,
    },
}

/// "Save to the file": which of the person's values go into the shared file too.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Share {
    pub ticks: Vec<String>,
    pub base: Option<String>,
    pub agree: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Saved {
    /// Nothing happened yet.
    Plan {
        plan: Box<Plan>,
        /// What the person should look at twice.
        warnings: Vec<String>,
    },
    /// It's in the shared file.
    Done { commit: String },
    /// Only the person's own file changed.
    Kept {},
}

/// What a file of a connection says, or nothing if there is none.
type Text = Result<Option<String>>;

/// Files that people read, by name.
type Texts = BTreeMap<String, String>;

/// Both files of one connection, as they are now.
struct Files {
    flab: Option<PathBuf>,
    connectors: BTreeMap<String, FoundConnector>,
    shared: Option<String>,
    yours: Option<String>,
    found: Option<FoundConnection>,
}

impl Files {
    fn base(&self) -> Option<String> {
        base_of(self.shared.as_deref(), self.yours.as_deref())
    }

    /// A file of the person's that can't be read is never written over.
    fn check_yours(&self, name: &str) -> Result<()> {
        if self.yours.is_none() || self.your_side().is_some() {
            return Ok(());
        }
        let found = self.found.as_ref();
        let problems = found.and_then(|found| found.merged.as_ref().err());
        let why = problems.map(|problems| said(problems).to_string());
        Err(Error::Invalid(format!(
            "your own file of `{name}` has mistakes, so Flab doesn't write over it. Correct or \
             remove it first. {}",
            why.unwrap_or_default()
        )))
    }

    fn check(&self, name: &str, base: Option<&str>) -> Result<()> {
        if self.base().as_deref() == base {
            return Ok(());
        }
        Err(Error::Conflict(match base {
            None => format!("there is a connection `{name}` already"),
            Some(_) => {
                format!("the file of `{name}` has changed since you saw it. Look at it again")
            }
        }))
    }

    fn shared_side(&self) -> Option<&Side> {
        self.found.as_ref()?.shared.as_ref()
    }

    fn your_side(&self) -> Option<&Side> {
        self.found.as_ref()?.yours.as_ref()
    }

    fn connector(&self, uses: &str) -> Option<&Connector> {
        self.connectors.get(uses)?.connector.as_ref().ok()
    }
}

/// Stands for both files, so that nobody changes what they haven't seen.
fn base_of(shared: Option<&str>, yours: Option<&str>) -> Option<String> {
    let any = shared.is_some() || yours.is_some();
    any.then(|| hash_of(&json!([shared, yours]).to_string()))
}

impl Tools {
    /// Where a problem of this connection is: the shared file, or else the person's.
    pub(super) fn file_of(&self, flab: Option<&Path>, name: &str) -> PathBuf {
        let shared = flab.map(|flab| connection_file(flab, name));
        shared
            .filter(|file| file.exists())
            .unwrap_or_else(|| self.your_file(name))
    }

    pub(super) fn your_file(&self, name: &str) -> PathBuf {
        connection_file(self.shared.core.data(), name)
    }

    /// The text of the shared file and of the person's own. A file that is there and can't be
    /// read is not the same as none: what Flab would write in its place would take it away.
    fn texts(&self, flab: Option<&Path>, name: &str) -> (Text, Text) {
        let read = |file: PathBuf| match fs::read_to_string(&file) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(Error::Invalid(format!(
                "Flab can't read {}, so it doesn't write over it or remove it: {error}. Correct or \
                 move it first",
                file.display()
            ))),
        };
        let shared = flab.map_or(Ok(None), |flab| read(connection_file(flab, name)));
        (shared, read(self.your_file(name)))
    }

    fn files(&self, name: &str) -> Result<Files> {
        let Everything {
            flab,
            connectors,
            mut all,
        } = self.found()?;
        let (shared, yours) = self.texts(flab.as_deref(), name);
        Ok(Files {
            shared: shared?,
            yours: yours?,
            found: all.remove(name),
            flab,
            connectors,
        })
    }

    /// Writes the person's own file, which only they can read, or removes it if it says nothing.
    fn keep_yours(&self, name: &str, side: &Side, before: Option<&str>) -> Result<()> {
        let file = self.your_file(name);
        let says_nothing = side.title.is_none() && !side.off && side.settings.is_empty();
        if says_nothing {
            return remove(&file);
        }
        self.write_yours(&file, &side.write(before))
    }

    fn write_yours(&self, file: &Path, text: &str) -> Result<()> {
        let folder = file.parent().expect("it is in a folder");
        let mut private = DirBuilder::new();
        private.recursive(true).mode(0o700);
        private.create(folder).map_err(at(folder))?;
        // It can be opened by nobody else from the start.
        let mut new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        new.write_all(text.as_bytes()).map_err(at(file))?;
        new.persist(file).map_err(|error| at(file)(error.error))?;
        Ok(())
    }

    /// Writes the connection that an example asks as the person's own, if there is none of its
    /// name. It lacks what is theirs, so the page offers to set it up, and nothing is asked before.
    pub(crate) fn add_example_connection(&self, name: &str, text: &str) -> Result<()> {
        let _one = lock(&self.shared.editing);
        let flab = self.shared.core.flab_folder()?;
        let (shared, yours) = self.texts(flab.as_deref(), name);
        if shared?.is_some() || yours?.is_some() {
            return Ok(());
        }
        self.write_yours(&self.your_file(name), text)?;
        self.shared.connections.news.send_replace(());
        Ok(())
    }

    /// The connections and connectors, for the form.
    pub async fn set_up(&self, by: &Asker) -> Result<SetUp> {
        super::no_tool(by)?;
        self.blocking("", |tools, _| {
            let Everything {
                flab,
                connectors,
                all,
            } = tools.found()?;
            let blocked = match &flab {
                None => None,
                Some(flab) => Repository::open_at_top(flab)
                    .and_then(|repository| repository.check())
                    .err()
                    .map(|error| error.to_string()),
            };
            let mut known = Vec::new();
            for (name, found) in all {
                known.push(tools.described(&name, found, flab.as_deref(), &connectors)?);
            }
            Ok(SetUp {
                connections: known,
                connectors: connectors
                    .iter()
                    .map(|(name, found)| describe(name, found))
                    .collect(),
                has_file: flab.is_some(),
                blocked,
            })
        })
        .await
    }

    fn described(
        &self,
        name: &str,
        found: FoundConnection,
        flab: Option<&Path>,
        connectors: &BTreeMap<String, FoundConnector>,
    ) -> Result<Value> {
        // Its mistakes say already which one can't be read.
        let (shared_text, your_text) = self.texts(flab, name);
        let [shared_text, your_text] = [shared_text, your_text].map(|text| text.ok().flatten());
        let FoundConnection {
            shared,
            yours,
            merged,
        } = found;
        let file = self.file_of(flab, name);
        let mut about = json!({
            "name": name,
            "file": file,
            "base": base_of(shared_text.as_deref(), your_text.as_deref()),
            // Also if it has mistakes: removing it is then a commit too.
            "in_file": shared_text.is_some(),
            "title": name,
            "allowed": false,
            "problems": [],
        });
        about["shared"] = json!(shared);
        about["mine"] = json!(yours);
        let merged = match merged {
            Ok(merged) => merged,
            Err(problems) => {
                about["problems"] = json!(problems);
                return Ok(about);
            }
        };
        let one = &merged.connection;
        about["title"] = json!(one.title);
        about["uses"] = json!(one.uses);
        about["settings"] = json!(one.settings);
        about["lacks"] = json!(one.lacks);
        about["off"] = json!(merged.off);
        about["gone"] = json!(merged.gone);
        about["other"] = json!(merged.other);
        if !merged.made_plain.is_empty() {
            about["problems"] = json!([made_plain(self.your_file(name), &merged)]);
            return Ok(about);
        }
        if merged.off || merged.gone {
            return Ok(about);
        }
        about["can_share"] = json!(flab.is_some() && can_share(&about, &merged, connectors));
        // Said also while something of the person's is lacking.
        let connector = connectors.get(&one.uses);
        let connector = connector.and_then(|found| found.connector.as_ref().ok());
        let program = connector.and_then(|one| super::ready::missing_programs(&one.runs));
        about["warnings"] = json!(program.iter().collect::<Vec<_>>());
        if !one.lacks.is_empty() {
            return Ok(about);
        }
        let current = self.current_connection(name, &merged, connectors);
        let problem = current.as_ref().err().cloned();
        // One that needs no yes is neither allowed nor waiting for it.
        about["asks"] = json!(current.as_ref().is_ok_and(|asked| asked.needs_yes));
        // Its file is only read for one that Flab may ask.
        let mut warnings = match &current {
            Ok(
                asked @ Asked {
                    how: How::Talk(talk),
                    ..
                },
            ) if self.may(name, asked) => talk.warnings(),
            _ => Vec::new(),
        };
        warnings.extend(program);
        about["warnings"] = json!(warnings);
        if let Ok(asked) = &current
            && let Some(ids) = self.ids_of(name, asked).said()
        {
            about["ids"] = ids;
        }
        about["allowed"] = json!(current.is_ok_and(|asked| self.may(name, &asked)));
        about["problems"] = json!(problem.into_iter().collect::<Vec<_>>());
        Ok(about)
    }

    /// What a person says yes to when they save this. Nothing is written.
    pub async fn save_would_allow(
        &self,
        name: &str,
        wanted: Wanted,
        base: Option<String>,
        by: &Asker,
    ) -> Result<WouldAllow> {
        super::only_a_person(by, "add or change a connection")?;
        check_name(name)?;
        let checked = self.blocking(name, move |tools, name| {
            tools.checked(name, &wanted, base.as_deref())
        });
        let Checked {
            asked, is_theirs, ..
        } = checked.await?;
        if !asked.needs_yes || !is_theirs {
            return Ok(WouldAllow {
                question: None,
                asks_after: asked.needs_yes,
            });
        }
        // What is different is what they are setting now, so there is no difference to show.
        let mut question = self.question(name, &asked.current, None).await?;
        question.values = Vec::new();
        Ok(WouldAllow {
            question: Some(question),
            asks_after: false,
        })
    }

    /// Keeps what a person set in their own file, or removes a connection. That is their yes to what
    /// the form showed them, unless somebody else changed what they had allowed. Removing a shared one first answers with a plan, and does it when `agree` names
    /// that plan.
    pub async fn save_connection(
        &self,
        name: &str,
        new: NewConnection,
        by: &Asker,
    ) -> Result<Saved> {
        super::only_a_person(by, "add or change a connection")?;
        check_name(name)?;
        let Some(wanted) = new.connection else {
            return self.remove_connection(name, new.base, new.agree).await;
        };
        let by = by.clone();
        self.blocking(name, move |tools, name| {
            match tools.save(name, &wanted, new.base.as_deref(), new.saw.as_deref())? {
                Some(asked) => {
                    let kind = asked.kind;
                    tools.change_allowed(name, Some((kind, asked.yes(by))))
                }
                None => Ok(()),
            }
        })
        .await?;
        self.shared.connections.news.send_replace(());
        Ok(Saved::Kept {})
    }

    /// Returns what the person said yes to by this, if it needs one.
    fn save(
        &self,
        name: &str,
        wanted: &Wanted,
        base: Option<&str>,
        saw: Option<&str>,
    ) -> Result<Option<Asked>> {
        // Two pages of this process wait for each other.
        let _one = lock(&self.shared.editing);
        let checked = self.checked(name, wanted, base)?;
        self.keep_yours(name, &checked.side, checked.yours.as_deref())?;
        let asked = checked.asked;
        let is_yes = checked.is_theirs && saw == Some(asked.current.content.as_str());
        Ok((asked.needs_yes && is_yes).then_some(asked))
    }

    /// Their own file as it would be, and what a connection could do with it.
    fn checked(&self, name: &str, wanted: &Wanted, base: Option<&str>) -> Result<Checked> {
        let files = self.files(name)?;
        files.check(name, base)?;
        files.check_yours(name)?;
        let shared = files.shared_side();
        if files.shared.is_some() && shared.is_none() {
            return Err(Error::Invalid(format!(
                "the shared file of `{name}` has mistakes. Correct it first"
            )));
        }
        if shared.is_some_and(|shared| shared.uses != wanted.uses) {
            return Err(Error::Invalid(format!(
                "the shared file of `{name}` uses another connector"
            )));
        }
        let connector = files
            .connector(&wanted.uses)
            .ok_or_else(|| Error::Invalid(format!("there is no connector `{}`", wanted.uses)))?;
        // What was made for another connector is replaced as a whole.
        let mut yours = files.your_side().filter(|yours| yours.uses == wanted.uses);
        let mut side = yours.take().cloned().unwrap_or_default();
        side.uses.clone_from(&wanted.uses);
        side.off = files.your_side().is_some_and(|yours| yours.off);
        if shared.is_none() {
            let title = wanted.title.clone().or(side.title.take());
            side.title = Some(title.unwrap_or_else(|| name.to_owned()));
        }
        for name in &wanted.reset {
            side.settings.remove(name);
        }
        for (name, value) in &wanted.settings {
            let Some((_, setting)) = connector.settings.iter().find(|(known, _)| known == name)
            else {
                return Err(Error::Invalid(format!(
                    "`{}` has no setting `{name}`",
                    wanted.uses
                )));
            };
            let value = value.trim();
            let file = shared.and_then(|shared| shared.settings.get(name));
            let file = file.map(String::as_str).filter(|value| !value.is_empty());
            let file = file.or_else(|| setting.choices.first().map(String::as_str));
            // What they set before stays theirs, also if the file says the same by now.
            let is_theirs = side.settings.get(name).is_some_and(|own| own == value);
            if is_theirs && !value.is_empty() {
                continue;
            }
            if value == file.unwrap_or_default() {
                side.settings.remove(name);
            } else {
                side.settings.insert(name.clone(), value.to_owned());
            }
        }
        // Checked as it will be read, before anything is written.
        let text = side.write(files.yours.as_deref());
        let file = self.your_file(name);
        let known: Vec<_> = files.connectors.keys().map(String::as_str).collect();
        let (read, _) = Side::parse(&text, &file, true, &known, |_| Some(connector.clone()))
            .map_err(|problems| said(&problems))?;
        let merged = merge(name, shared, Some(&read), &files.connectors);
        let merged = merged.ok_or_else(|| Error::Invalid("it can't be read".to_owned()))?;
        lacks_nothing(connector, &merged.connection)?;
        if !merged.made_plain.is_empty() {
            return Err(said(&[made_plain(file, &merged)]));
        }
        let asked = self
            .current_connection(name, &merged, &files.connectors)
            .map_err(|problem| said(&[*problem]))?;
        // The form doesn't show what somebody else changed since the yes, so that is asked for.
        let had_yes = self.approvals(&approvals_of(name)).contains_key(asked.kind);
        let before = merge(name, shared, files.your_side(), &files.connectors);
        let before = before.filter(|before| before.connection.lacks.is_empty());
        let before = before.and_then(|before| {
            let before = self.current_connection(name, &before, &files.connectors);
            before.ok()
        });
        let is_theirs = !had_yes || before.is_some_and(|before| self.may(name, &before));
        Ok(Checked {
            side,
            yours: files.yours,
            asked,
            is_theirs,
        })
    }

    /// Turns a shared one off or on for this person, or keeps theirs when the shared one is gone.
    pub async fn change_your_connection(&self, name: &str, what: Mine, by: &Asker) -> Result<()> {
        super::only_a_person(by, "change a connection")?;
        check_name(name)?;
        let off = matches!(what, Mine::Off { .. });
        self.blocking(name, move |tools, name| {
            let _one = lock(&tools.shared.editing);
            let files = tools.files(name)?;
            let (Mine::Off { base } | Mine::On { base } | Mine::Keep { base }) = &what;
            files.check(name, base.as_deref())?;
            files.check_yours(name)?;
            let shared = files.shared_side();
            let missing = || Error::NotFound(format!("there is no connection {name:?} like that"));
            let mut side = files.your_side().cloned().unwrap_or_default();
            if let Mine::Keep { .. } = what {
                if shared.is_some() || files.your_side().is_none() {
                    return Err(missing());
                }
                side.title = Some(name.to_owned());
            } else {
                // Only whether it's off changes, also if the file uses another connector by now.
                let shared = shared.ok_or_else(missing)?;
                if files.your_side().is_none() {
                    side.uses.clone_from(&shared.uses);
                }
                side.off = off;
            }
            tools.keep_yours(name, &side, files.yours.as_deref())
        })
        .await?;
        if off {
            self.let_go(name);
        }
        self.shared.connections.news.send_replace(());
        Ok(())
    }

    /// Removes both files of a connection, and what was allowed.
    async fn remove_connection(
        &self,
        name: &str,
        base: Option<String>,
        agree: Option<String>,
    ) -> Result<Saved> {
        let (saved, before, after) = self
            .blocking(name, move |tools, name| {
                let _one = lock(&tools.shared.editing);
                let files = tools.files(name)?;
                files.check(name, base.as_deref())?;
                if files.shared.is_none() {
                    if files.yours.is_none() {
                        return Err(Error::NotFound(format!("there is no connection {name:?}")));
                    }
                    remove(&tools.your_file(name))?;
                    return Ok((Saved::Kept {}, Texts::new(), Texts::new()));
                }
                let message = format!("Remove the connection {name}");
                let done = tools.write_shared(name, &files, None, &message, agree.as_deref())?;
                if matches!(done.0, Saved::Done { .. }) {
                    remove(&tools.your_file(name))?;
                }
                Ok(done)
            })
            .await?;
        let saved = with_diff(saved, &before, &after).await?;
        if !matches!(saved, Saved::Plan { .. }) {
            // One with the same name later is another one.
            self.blocking(name, |tools, name| tools.change_allowed(name, None))
                .await?;
            self.let_go(name);
        }
        self.shared.connections.news.send_replace(());
        Ok(saved)
    }

    /// Writes some of the person's values into the shared file, with a commit. First answers with a
    /// plan, and does it when `agree` names that plan. A value that is about them never goes along.
    pub async fn share_connection(&self, name: &str, share: Share, by: &Asker) -> Result<Saved> {
        super::only_a_person(by, "save a connection to the file")?;
        check_name(name)?;
        let (saved, before, after) = self
            .blocking(name, move |tools, name| tools.share(name, &share))
            .await?;
        let saved = with_diff(saved, &before, &after).await?;
        self.shared.connections.news.send_replace(());
        Ok(saved)
    }

    fn share(&self, name: &str, share: &Share) -> Result<(Saved, Texts, Texts)> {
        let _one = lock(&self.shared.editing);
        let files = self.files(name)?;
        files.check(name, share.base.as_deref())?;
        files.check_yours(name)?;
        let shared = files.shared_side();
        let yours = files.your_side();
        let yours = yours.ok_or_else(|| Error::Conflict("nothing is only here".to_owned()))?;
        if files.shared.is_some() && shared.is_none_or(|shared| shared.uses != yours.uses) {
            return Err(Error::Invalid(format!(
                "the shared file of `{name}` has mistakes, or uses another connector"
            )));
        }
        let connector = files
            .connector(&yours.uses)
            .ok_or_else(|| Error::Invalid(format!("there is no connector `{}`", yours.uses)))?;
        let mut side = shared.cloned().unwrap_or_else(|| Side {
            uses: yours.uses.clone(),
            title: Some(yours.title.clone().unwrap_or_else(|| name.to_owned())),
            ..Side::default()
        });
        for tick in &share.ticks {
            let mut settings = connector.settings.iter();
            let setting = settings.find(|(known, _)| known == tick);
            if setting.is_none_or(|(_, one)| one.is_yours(tick)) {
                return Err(Error::NotAllowed(format!(
                    "`{tick}` is about you or your computer, and never goes into the file"
                )));
            }
            let value = yours.settings.get(tick);
            let value = value.ok_or_else(|| {
                Error::Conflict(format!("`{tick}` isn't a value of yours any more"))
            })?;
            if value.is_empty() {
                side.settings.remove(tick);
            } else {
                side.settings.insert(tick.clone(), value.clone());
            }
        }
        let text = side.write(files.shared.as_deref());
        let what = if files.shared.is_some() {
            "Change"
        } else {
            "Add"
        };
        let message = format!("{what} the connection {name}");
        let agree = share.agree.as_deref();
        let (mut saved, before, after) =
            self.write_shared(name, &files, Some(&text), &message, agree)?;
        match &mut saved {
            Saved::Plan { warnings, .. } => *warnings = warnings_of(&text, connector, &files),
            Saved::Done { .. } => {
                let mut left = yours.clone();
                left.settings.retain(|name, _| !share.ticks.contains(name));
                // It has a shared one now, with a title.
                if files.shared.is_none() {
                    left.title = None;
                }
                self.keep_yours(name, &left, files.yours.as_deref())?;
            }
            Saved::Kept {} => {}
        }
        Ok((saved, before, after))
    }

    /// A commit with the shared file of a connection as `text`, or without it. Answers with the
    /// plan unless `agree` names it, and with both sides for the difference.
    fn write_shared(
        &self,
        name: &str,
        files: &Files,
        text: Option<&str>,
        message: &str,
        agree: Option<&str>,
    ) -> Result<(Saved, Texts, Texts)> {
        // Says what is missing if there is none.
        let flab = match &files.flab {
            Some(flab) => flab.clone(),
            None => self.repository()?.flab().to_owned(),
        };
        let repository = Repository::open_at_top(&flab)?;
        repository.check()?;
        let held = match agree {
            Some(_) => Some(repository.hold()?),
            None => None,
        };
        let now = repository.now(FOLDER)?;
        let file = format!("{name}.yaml");
        let place = connection_file(&flab, name);
        let before = now.files.get(&file);
        // Also if Git ignores it.
        if before.is_none() && place.exists() {
            let message = format!("{} is there, but not in Git", place.display());
            return Err(Error::Conflict(message));
        }
        let before = before.map(|file| String::from_utf8_lossy(&file.bytes).into_owned());
        if before.as_deref() != files.shared.as_deref() {
            return Err(Error::Conflict(format!(
                "the file of `{name}` has changed since you saw it. Look at it again"
            )));
        }
        if before.as_deref() == text {
            return Err(Error::Conflict("nothing is different".to_owned()));
        }
        let edits = Edits::from([(
            file.clone(),
            text.map(|text| File {
                bytes: text.as_bytes().to_vec(),
                runs: false,
            }),
        )]);
        repository.check_edits(FOLDER, &now, &edits)?;
        let keep = format!("Keep what was changed by hand in the connection {name}");
        let path = format!("{FOLDER}/{file}");
        let mut commits = Vec::new();
        let is_changed_by_hand = now.uncommitted.contains(&file);
        if is_changed_by_hand {
            commits.push(keep.clone());
        }
        commits.push(message.to_owned());
        let agreed = hash_of(&json!([place, text, files.base(), commits]).to_string());
        if let Some(held) = held.filter(|_| agree == Some(&agreed)) {
            let commit = repository.change(&held, FOLDER, &now, &edits, [&keep, message])?;
            return Ok((Saved::Done { commit }, Texts::new(), Texts::new()));
        }
        let what = match (&before, text) {
            (None, _) => "new",
            (_, None) => "removed",
            _ => "changed",
        };
        let plan = Plan {
            runs: Vec::new(),
            agree: agreed,
            folder: flab,
            files: vec![Touched {
                path: path.clone(),
                what,
            }],
            diff: String::new(),
            first: Vec::from_iter(is_changed_by_hand.then(|| path.clone())),
            commits,
            lost: Vec::new(),
            stays: Vec::new(),
            notes: repository.left_out(),
        };
        let side =
            |text: Option<&str>| Texts::from_iter(text.map(|text| (path.clone(), text.to_owned())));
        let (before, after) = (side(before.as_deref()), side(text));
        let plan = Box::new(plan);
        let warnings = Vec::new();
        Ok((Saved::Plan { plan, warnings }, before, after))
    }
}

async fn with_diff(mut saved: Saved, before: &Texts, after: &Texts) -> Result<Saved> {
    if let Saved::Plan { plan, .. } = &mut saved {
        plan.diff = compare(before, after).await?;
    }
    Ok(saved)
}

/// Whether something of the person's could go into the shared file: a new one gets at least the
/// title and the connector, and an old one needs a value that isn't about them and that it
/// doesn't say yet.
fn can_share(
    about: &Value,
    merged: &Merged,
    connectors: &BTreeMap<String, FoundConnector>,
) -> bool {
    let Some(mine) = about["mine"].as_object().filter(|_| !merged.other) else {
        return false;
    };
    if !merged.shared {
        return true;
    }
    let found = connectors.get(&merged.connection.uses);
    let connector = found.and_then(|found| found.connector.as_ref().ok());
    let settings = connector.into_iter().flat_map(|one| &one.settings);
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    settings
        .filter(|(name, one)| !one.is_yours(name))
        .any(|(name, _)| {
            let own = mine["settings"].get(name);
            own.is_some_and(|own| text(own) != text(&about["shared"]["settings"][name]))
        })
}

fn remove(file: &Path) -> Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(at(file)(error)),
        _ => Ok(()),
    }
}

fn lacks_nothing(connector: &Connector, connection: &Connection) -> Result<()> {
    if connection.lacks.is_empty() {
        return Ok(());
    }
    let what = titles_of(Some(connector), &connection.lacks);
    Err(Error::Invalid(format!(
        "Still missing: {}.",
        what.join(", ")
    )))
}

/// What is in a file for everybody although it may be about this person.
fn warnings_of(text: &str, connector: &Connector, files: &Files) -> Vec<String> {
    let mut warnings = Vec::new();
    let home = env::var("HOME").ok().filter(|home| home.len() > 1);
    if home.is_some_and(|home| text.contains(&home)) {
        warnings.push("The path of your home folder is in this text.".to_owned());
    }
    let own = files
        .your_side()
        .into_iter()
        .flat_map(|side| &side.settings);
    for (name, value) in own {
        let found = connector.settings.iter().find(|(known, _)| known == name);
        let about = found.filter(|(name, one)| one.is_yours(name));
        if let Some((_, setting)) = about
            && value.len() > 2
            && text.contains(value.as_str())
        {
            warnings.push(format!(
                "What you have for “{}” is in this text.",
                setting.title
            ));
        }
    }
    warnings
}
