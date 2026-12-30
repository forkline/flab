//! Writing a note of a product: the plan with the difference, and then one commit of that file. See
//! `docs/decisions/0106-notes-of-a-product.md#who-writes-one`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use flab_factory::{WrittenProductNote, is_note_name, read_note, set_confirmed, write_note};
use flab_runner::asker::Asker;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::commands::compare;
use super::connections::only_a_person;
use super::edit::{Edited, Plan, Touched, hash_of};
use super::{Tools, lock};
use crate::definitions::is_name;
use crate::outdated::Checkouts;
use crate::repository::{Edits, File, Repository};
use crate::{Error, Result};

/// What the form says, and what the person saw.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SaveNote {
    pub title: String,
    pub about: Vec<String>,
    pub from: Vec<String>,
    pub question: String,
    pub options: Vec<String>,
    pub answer: String,
    pub text: String,
    /// Stands for the file that the form started from. None for a new note.
    pub base: Option<String>,
    /// From the plan that the person saw.
    pub agree: Option<String>,
}

/// "Still right", of the file as the person saw it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmNote {
    pub base: String,
}

#[derive(Debug, Serialize)]
pub struct SavedNote {
    #[serde(flatten)]
    pub edited: Edited,
    /// What looks wrong in what would be saved, and doesn't stop it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

enum Step {
    Done(Edited),
    /// With the difference still to make, from the first to the second.
    Plan(Plan, Sides, Sides, Vec<String>),
    Changed(Option<String>, Sides, Sides),
}

type Sides = BTreeMap<String, String>;

impl Tools {
    /// Writes the note `name` of a product. First answers with a plan, and does it when `agree`
    /// names that plan. Only the person, on Flab's page.
    pub async fn save_note(
        &self,
        product: &str,
        name: &str,
        new: SaveNote,
        by: &Asker,
    ) -> Result<SavedNote> {
        only_a_person(by, "write a note of a product")?;
        let name = name.to_owned();
        let step = self
            .blocking(product, move |tools, product| {
                tools.try_save_note(product, &name, &new)
            })
            .await?;
        let (edited, warnings) = match step {
            Step::Done(edited) => (edited, Vec::new()),
            Step::Plan(mut plan, before, after, warnings) => {
                plan.diff = compare(&before, &after).await?;
                (Edited::Plan { plan }, warnings)
            }
            Step::Changed(base, before, after) => {
                let diff = compare(&before, &after).await?;
                (Edited::Changed { base, diff }, Vec::new())
            }
        };
        Ok(SavedNote { edited, warnings })
    }

    /// "Still right": changes only `confirmed` of a note, in one commit. Only the person, on Flab's
    /// page. Not for a file that has other changes, which would go along unseen.
    pub async fn confirm_note(
        &self,
        product: &str,
        name: &str,
        seen: ConfirmNote,
        by: &Asker,
    ) -> Result<Edited> {
        only_a_person(by, "say that a note is still right")?;
        let name = name.to_owned();
        self.blocking(product, move |tools, product| {
            tools.try_confirm_note(product, &name, &seen)
        })
        .await
    }

    /// What `confirmed` of a note of this product gets now.
    fn to_confirm(&self, product: &str) -> Result<Vec<(String, String)>> {
        let settings = self.shared.core.settings()?;
        let definition = settings.product(product)?;
        Ok(Checkouts::new(&settings).commits_now(&definition))
    }

    fn try_confirm_note(&self, product: &str, name: &str, seen: &ConfirmNote) -> Result<Edited> {
        let _one = lock(&self.shared.editing);
        let (flab, file, path) = self.note_place(product, name)?;
        let repository = Repository::open_products(&flab)?;
        repository.check()?;
        let held = repository.hold()?;
        let now = repository.now(product)?;
        let before = now.files.get(&file);
        let before = before.ok_or_else(|| Error::NotFound(format!("there is no {path}")))?;
        let runs = before.runs;
        let before = String::from_utf8(before.bytes.clone())
            .map_err(|_| Error::Conflict(format!("{path} isn't text")))?;
        if now.uncommitted.contains(&file) {
            let message = format!("{path} has changes that aren't committed. Commit them first");
            return Err(Error::Conflict(message));
        }
        if hash_of(&before) != seen.base {
            let message = format!("{path} changed since you saw it. Look again");
            return Err(Error::Conflict(message));
        }
        let commits = self.to_confirm(product)?;
        if commits.is_empty() {
            let message = "No repository of the product is on this computer, so there is nothing \
                           to confirm it against";
            return Err(Error::Conflict(message.to_owned()));
        }
        let content = set_confirmed(&before, &commits).map_err(Error::Conflict)?;
        if content == before {
            return Ok(Edited::Same {});
        }
        let edits = Edits::from([(
            file,
            Some(File {
                bytes: content.into_bytes(),
                runs,
            }),
        )]);
        repository.check_edits(product, &now, &edits)?;
        let message = format!("Confirm the note {name} of {product}");
        let commit = repository.change(&held, product, &now, &edits, [&message, &message])?;
        Ok(Edited::Done { commit })
    }

    /// The Flab repository, the file in the folder of its product, and its path from the top.
    fn note_place(&self, product: &str, name: &str) -> Result<(PathBuf, String, String)> {
        let flab = self.flab_repository()?.ok_or_else(|| {
            let message = "Flab doesn't know where your Flab repository is on this machine";
            Error::Invalid(message.to_owned())
        })?;
        let folder = flab.join("products").join(product);
        if !is_name(product) || !folder.join("product.yaml").is_file() {
            return Err(Error::NotFound(format!("there is no product `{product}`")));
        }
        if !is_note_name(name) {
            let message = "the name of a note is 1 to 64 letters, digits, `-` and `_`, and begins \
                           with a letter or a digit";
            return Err(Error::Invalid(message.to_owned()));
        }
        let file = format!("notes/{name}.md");
        let path = format!("products/{product}/{file}");
        let place = folder.join(&file);
        check_no_link(&folder.join("notes"), &path)?;
        check_no_link(&place, &path)?;
        Ok((flab, file, path))
    }

    fn try_save_note(&self, product: &str, name: &str, new: &SaveNote) -> Result<Step> {
        let _one = lock(&self.shared.editing);
        let (flab, file, path) = self.note_place(product, name)?;
        let place = flab.join(&path);

        let repository = Repository::open_products(&flab)?;
        repository.check()?;
        let held = match new.agree {
            Some(_) => Some(repository.hold()?),
            None => None,
        };
        let mut now = repository.now(product)?;
        let before = match now.files.get(&file) {
            Some(file) => Some(
                String::from_utf8(file.bytes.clone())
                    .map_err(|_| Error::Conflict(format!("{path} isn't text")))?,
            ),
            None => None,
        };
        // Also if Git ignores it.
        if before.is_none() && place.exists() {
            return Err(Error::Conflict(format!("{path} is there, but not in Git")));
        }

        let was = before.as_deref().map(|text| read_note(text, &place).note);
        let mut title = new.title.clone();
        // The form shows a title that is the name as none.
        if title.is_empty() && was.is_some_and(|was| was.title.as_deref() == Some(name)) {
            name.clone_into(&mut title);
        }
        let wanted = WrittenProductNote {
            title,
            about: new.about.clone(),
            from: new.from.clone(),
            question: new.question.clone(),
            options: new.options.clone(),
            answer: new.answer.clone(),
            text: new.text.clone(),
        };
        let mut content = write_note(before.as_deref(), &wanted).map_err(Error::Invalid)?;
        let is_same = before.as_ref() == Some(&content);
        let is_dirty = now.uncommitted.contains(&file);
        // Also whoever agreed to this and never got the reply.
        if is_same && !is_dirty {
            return Ok(Step::Done(Edited::Same {}));
        }
        let sides = |text: Option<String>| Sides::from_iter(text.map(|text| (path.clone(), text)));
        let current = before.as_deref().map(hash_of);
        if new.base != current {
            if new.base.is_none() {
                let message = format!("{product} has a note `{name}` already. Take another name");
                return Err(Error::Conflict(message));
            }
            return Ok(Step::Changed(current, sides(before), sides(Some(content))));
        }

        // Who saves it says with that that it is right now.
        if !read_note(&content, &place).note.about.is_empty() {
            let commits = self.to_confirm(product)?;
            if !commits.is_empty() {
                content = set_confirmed(&content, &commits).map_err(Error::Invalid)?;
            }
        }

        let read = read_note(&content, &place);
        let said = |problem: &flab_factory::Problem| {
            let line = problem
                .line
                .map_or_else(String::new, |line| format!("Line {line}: "));
            format!("{line}{} {}", problem.message, problem.fix)
        };
        if !read.mistakes.is_empty() {
            let mistakes: Vec<_> = read.mistakes.iter().map(said).collect();
            let message = format!("This note isn't saved. {}", mistakes.join(" "));
            return Err(Error::Invalid(message));
        }
        let edits = Edits::from([(
            file.clone(),
            Some(File {
                bytes: content.clone().into_bytes(),
                runs: now.files.get(&file).is_some_and(|file| file.runs),
            }),
        )]);
        repository.check_edits(product, &now, &edits)?;
        let committed = repository.committed(product, &file)?;
        let committed = committed.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let what = if committed.is_some() { "Change" } else { "Add" };
        let message = format!("{what} the note {name} of {product}");
        let seen = json!([flab, path, content, current, committed]);
        let agree = hash_of(&seen.to_string());
        if let Some(held) = held.filter(|_| new.agree.as_deref() == Some(&agree)) {
            // What was changed by hand is in the difference, and goes into the one commit.
            now.uncommitted.remove(&file);
            let commit = repository.change(&held, product, &now, &edits, [&message, &message])?;
            return Ok(Step::Done(Edited::Done { commit }));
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
            first: Vec::new(),
            commits: vec![message],
            lost: Vec::new(),
            stays: Vec::new(),
            notes: repository.left_out(),
        };
        let warnings = read.warnings.iter().map(said).collect();
        Ok(Step::Plan(
            plan,
            sides(committed),
            sides(Some(content)),
            warnings,
        ))
    }
}

/// A link could lead anywhere, out of the repository too.
fn check_no_link(path: &Path, shown: &str) -> Result<()> {
    if path.is_symlink() {
        let message = format!("{shown} goes through a link, and Flab doesn't write through those");
        return Err(Error::Conflict(message));
    }
    Ok(())
}
