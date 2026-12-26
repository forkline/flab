//! The notes of products, as they are in the files of the Flab repository. See
//! `docs/decisions/0106-notes-of-a-product.md`.
//!
//! This only reads. A person on Flab's page writes one, through [`crate::tools::Tools`].

use std::collections::BTreeSet;
use std::path::Path;

use flab_factory::{
    MOST_NOTES, NOTES, Problem, ReadProductNote, is_note_name, note_content, note_names, read_note,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::definitions::Settings;
use crate::model::Ref;
use crate::outdated::{Checkouts, Standing};
use crate::repository::{Change, Repository};
use crate::{Core, Error, Result};

pub const KIND: &str = "flab/note";
pub(crate) const FOLDER: &str = "products";

#[derive(Debug, Default, Serialize)]
pub struct NoteList {
    pub notes: Vec<NoteSummary>,
    /// What keeps some from being listed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

/// A note in a list.
#[derive(Debug, Serialize)]
pub struct NoteSummary {
    /// Its id is `<product>/<name>`.
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub name: String,
    pub product: String,
    /// Those of its product.
    pub repository: Vec<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// The file isn't committed like this.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub uncommitted: bool,
    /// How many mistakes it has. With one, no agent gets it.
    pub mistakes: usize,
    /// How many files that it is about changed since somebody confirmed it. Missing if Flab can't
    /// tell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_changed: Option<usize>,
}

/// A note with everything about it.
#[derive(Debug, Serialize)]
pub struct NoteShown {
    #[serde(flatten)]
    pub summary: NoteSummary,
    /// Where the file is in the Flab repository.
    pub file: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// The Markdown below the fields.
    pub text: String,
    /// Whether what it is about changed, as the checkouts here have it.
    #[serde(flatten)]
    pub standing: Standing,
    /// "Still right" would change the file.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub may_confirm: bool,
    /// Stands for the file as it is. Missing if it can't be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<Problem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Problem>,
    /// The commits that changed it, the newest first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<Change>,
}

/// What a search has in common with each thing that it finds.
struct Words(Vec<String>);

impl Words {
    fn new(words: &str) -> Self {
        Self(words.split_whitespace().map(str::to_lowercase).collect())
    }

    fn are_in(&self, texts: &[&str]) -> bool {
        let all = texts.join("\n").to_lowercase();
        self.0.iter().all(|word| all.contains(word.as_str()))
    }
}

/// The base of a text, which says whether a file is still the one that somebody saw.
pub(crate) fn base_of(content: &str) -> String {
    let hash = Sha256::digest(content.as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The repositories of a product, or none while its file has mistakes.
fn repositories_of(settings: &Settings, product: &str) -> Vec<String> {
    settings
        .product(product)
        .map(|product| product.repositories)
        .unwrap_or_default()
}

/// The paths of the Flab repository, from its top, that aren't committed. Nothing without Git.
fn uncommitted(flab: &Path) -> (String, BTreeSet<String>) {
    let changed = Repository::open_at_top(flab).and_then(|git| git.last_change_of(FOLDER));
    changed.map_or_else(
        |_| (FOLDER.to_owned(), BTreeSet::new()),
        |changed| (changed.place, changed.not_committed.into_iter().collect()),
    )
}

/// What is read of one, or why it can't be.
fn load(folder: &Path, name: &str) -> (Option<String>, ReadProductNote) {
    let file = folder.join(format!("{name}.md"));
    let shown = Path::new(FOLDER).join(name);
    match note_content(&file) {
        Ok(content) => {
            let read = read_note(&content, &shown);
            (Some(content), read)
        }
        Err(message) => {
            let mistake = Problem {
                file: shown,
                line: None,
                message,
                fix: "Make it a text file in UTF-8.".to_owned(),
            };
            let read = ReadProductNote {
                mistakes: vec![mistake],
                ..ReadProductNote::default()
            };
            (None, read)
        }
    }
}

fn summary(
    product: &str,
    name: &str,
    repository: &[String],
    read: &ReadProductNote,
    uncommitted: bool,
) -> NoteSummary {
    let note = &read.note;
    NoteSummary {
        reference: Ref::local(KIND, format!("{product}/{name}")),
        name: name.to_owned(),
        product: product.to_owned(),
        repository: repository.to_vec(),
        title: note.title_or(name).to_owned(),
        about: note.about.clone(),
        question: note.question.clone(),
        answer: note.answer.clone(),
        uncommitted,
        mistakes: read.mistakes.len(),
        files_changed: None,
    }
}

impl Core {
    /// The notes of every product, by product and name. With `words`, those that have all of them
    /// somewhere. Without a Flab repository there are none.
    pub fn product_notes(&self, words: Option<&str>) -> Result<NoteList> {
        let mut list = NoteList::default();
        let settings = self.settings()?;
        let Some(flab) = settings.flab_folder() else {
            return Ok(list);
        };
        let words = Words::new(words.unwrap_or_default());
        let (place, changed) = uncommitted(&flab);
        let mut checkouts = Checkouts::new(&settings);
        for product in settings.products()? {
            let folder = flab.join(FOLDER).join(&product).join(NOTES);
            let mut names = match note_names(&folder) {
                Ok(names) => names,
                Err(error) => {
                    list.problems
                        .push(format!("The notes of {product} can’t be read: {error}."));
                    continue;
                }
            };
            names.retain(|name| is_note_name(name));
            if names.len() > MOST_NOTES {
                list.problems.push(format!(
                    "{product} has {} notes, and Flab reads the first {MOST_NOTES} by name.",
                    names.len()
                ));
                names.truncate(MOST_NOTES);
            }
            if names.is_empty() {
                continue;
            }
            let repository = repositories_of(&settings, &product);
            let definition = settings.product(&product).ok();
            for name in names {
                let (_, read) = load(&folder, &name);
                let note = &read.note;
                let found = words.are_in(&[
                    &name,
                    note.title_or(&name),
                    &note.about.join("\n"),
                    note.question.as_deref().unwrap_or_default(),
                    &note.options.join("\n"),
                    note.answer.as_deref().unwrap_or_default(),
                    &note.text,
                ]);
                if found {
                    let is_changed =
                        changed.contains(&format!("{place}/{product}/{NOTES}/{name}.md"));
                    let mut one = summary(&product, &name, &repository, &read, is_changed);
                    if let Some(of) = definition.as_ref().filter(|_| !note.confirmed.is_empty()) {
                        one.files_changed = checkouts.standing(of, note).count();
                    }
                    list.notes.push(one);
                }
            }
        }
        Ok(list)
    }

    /// One note, with its text and its history.
    pub fn product_note(&self, product: &str, name: &str) -> Result<NoteShown> {
        let missing = || Error::NotFound(format!("there is no note `{product}/{name}`"));
        let settings = self.settings()?;
        let flab = settings.flab_folder().ok_or_else(missing)?;
        if !is_note_name(name) || !settings.products()?.iter().any(|one| one == product) {
            return Err(missing());
        }
        let folder = flab.join(FOLDER).join(product).join(NOTES);
        if folder
            .join(format!("{name}.md"))
            .symlink_metadata()
            .is_err()
        {
            return Err(missing());
        }
        let (content, read) = load(&folder, name);
        let (place, changed) = uncommitted(&flab);
        let file = format!("{FOLDER}/{product}/{NOTES}/{name}.md");
        let is_changed = changed.contains(&format!("{place}/{product}/{NOTES}/{name}.md"));
        let history = Repository::open_at_top(&flab)
            .and_then(|git| git.changes(&file))
            .unwrap_or_default();
        let repository = repositories_of(&settings, product);
        let mut summary = summary(product, name, &repository, &read, is_changed);
        let mut standing = Standing::default();
        let mut may_confirm = false;
        if let (Ok(of), true) = (settings.product(product), read.mistakes.is_empty()) {
            let mut checkouts = Checkouts::new(&settings);
            standing = checkouts.standing(&of, &read.note);
            summary.files_changed = standing.count();
            let now = checkouts.commits_now(&of);
            may_confirm = !is_changed
                && !read.note.about.is_empty()
                && now.iter().any(|one| !read.note.confirmed.contains(one));
        }
        Ok(NoteShown {
            standing,
            may_confirm,
            summary,
            file,
            from: read.note.from,
            options: read.note.options,
            text: read.note.text,
            base: content.as_deref().map(base_of),
            problems: read.mistakes,
            warnings: read.warnings,
            history,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Command;

    use super::*;

    fn git(folder: &Path, arguments: &[&str]) {
        let done = Command::new("git")
            .args(["-c", "user.name=Ana", "-c", "user.email=ana@example.com"])
            .args(arguments)
            .current_dir(folder)
            .output()
            .unwrap();
        assert!(done.status.success(), "{done:?}");
    }

    fn note(flab: &Path, path: &str, content: &str) {
        let file = flab.join("products").join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    #[test]
    fn lists_searches_and_shows_the_notes() {
        let dir = tempfile::tempdir().unwrap();
        let (data, flab) = (dir.path().join("data"), dir.path().join("flab"));
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        // Without a Flab repository there are none, and that is no mistake.
        assert!(core.product_notes(None).unwrap().notes.is_empty());
        let settings = serde_json::json!({"flab_repository": flab});
        fs::write(data.join("settings.json"), settings.to_string()).unwrap();
        for product in ["shop", "web"] {
            let text = format!("name: {product}\nrepositories: [github.com/acme/mono]\n");
            note(&flab, &format!("{product}/product.yaml"), &text);
        }
        assert!(core.product_notes(None).unwrap().notes.is_empty());
        let round = "---\ntitle: <b>Round</b> once\nabout: [src/tax.rs]\n---\nAlways in Cents.\n";
        note(&flab, "shop/notes/round.md", round);
        note(&flab, "web/notes/broken.md", "---\nabout: x\n---\n");
        git(&flab, &["init", "-q"]);
        git(&flab, &["add", "-A"]);
        git(&flab, &["commit", "-qm", "Add them"]);
        note(&flab, "web/notes/new.md", "In cents too.\n");

        let all = core.product_notes(None).unwrap();
        let ids: Vec<_> = all.notes.iter().map(|one| &one.reference.id).collect();
        assert_eq!(ids, ["shop/round", "web/broken", "web/new"]);
        assert_eq!(all.notes[0].repository, ["github.com/acme/mono"]);
        assert_eq!(all.notes[0].title, "<b>Round</b> once");
        let state: Vec<_> = all
            .notes
            .iter()
            .map(|one| (one.mistakes, one.uncommitted))
            .collect();
        assert_eq!(state, [(0, false), (1, false), (0, true)]);

        let found = |words| {
            let found = core.product_notes(Some(words)).unwrap().notes;
            found.into_iter().map(|one| one.name).collect::<Vec<_>>()
        };
        assert_eq!(found("cents"), ["round", "new"]);
        assert_eq!(found("cents ROUND tax.rs"), ["round"]);
        assert!(found("cents euros").is_empty());

        let shown = core.product_note("shop", "round").unwrap();
        assert_eq!(shown.text, "Always in Cents.\n");
        assert_eq!(shown.base.as_deref(), Some(base_of(round).as_str()));
        assert_eq!(shown.file, "products/shop/notes/round.md");
        assert_eq!(shown.history.len(), 1);
        assert_eq!(shown.history[0].message, "Add them");
        assert!(core.product_note("web", "new").unwrap().history.is_empty());
        for (product, name) in [("shop", "nope"), ("nope", "round"), ("shop", "../product")] {
            assert!(matches!(
                core.product_note(product, name),
                Err(Error::NotFound(_))
            ));
        }
    }

    #[test]
    fn reads_no_more_than_500_of_a_product() {
        let dir = tempfile::tempdir().unwrap();
        let (data, flab) = (dir.path().join("data"), dir.path().join("flab"));
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let settings = serde_json::json!({"flab_repository": flab});
        fs::write(data.join("settings.json"), settings.to_string()).unwrap();
        for at in 0..=MOST_NOTES {
            note(&flab, &format!("shop/notes/n{at:04}.md"), "x");
        }
        let list = core.product_notes(None).unwrap();
        assert_eq!(list.notes.len(), MOST_NOTES);
        assert_eq!(list.problems.len(), 1);
    }
}
