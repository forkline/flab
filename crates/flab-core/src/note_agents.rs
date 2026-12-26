//! What agents get of the notes of products. Agents get what is committed: everything here is read
//! from a commit of the Flab repository. Which notes go along is decided by [`choose_notes`] alone,
//! which only looks at what it gets. See
//! `docs/decisions/0106-notes-of-a-product.md#which-notes-reach-an-agent`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use flab_factory::{
    Choosing, Chosen, MOST_NOTES, Product, ProductNote, card_heading, choose_notes, is_note_name,
    note_text, notes_for_card, notes_for_run, read_note, words_that_may_be_files,
};
use flab_runner::git::elsewhere;
use flab_runner::talk::Place;
use flab_runner::{git, talk};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::agent::{Part, part_of};
use crate::definitions::is_name;
use crate::folder::{Origin, Stranger};
use crate::goal::NOT_INSTRUCTIONS;
use crate::next::From;
use crate::outdated::Checkouts;
use crate::product_notes::FOLDER;
use crate::repository::Repository;
use crate::work::MOST_NOTES_PUT;
use crate::{Core, Error, Result};

/// The notes that went with a run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotesThen {
    pub product: String,
    /// The commit of the Flab repository that they were read from.
    pub commit: String,
    /// Not on a stranger's branch: there only what a person ticked went along, and no other note can
    /// be read.
    pub by_itself: bool,
}

/// A card with notes: the id of what it is about, its title and its text.
pub(crate) struct NoteCard {
    pub id: String,
    pub title: String,
    pub text: String,
}

/// The notes of a product without a mistake, by name, and the commit that has them.
struct Committed {
    commit: String,
    notes: Vec<(String, ProductNote)>,
}

/// What a person chose about the notes of a run, and what they saw before.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewNotes {
    /// Those that they ticked or added, by name, or `<product>/<name>` for one of another product.
    /// A stranger's branch gets no others.
    pub ticked: Vec<String>,
    /// Those that they took off.
    pub without: Vec<String>,
    /// [`NotesBefore::seen`] of what they saw. If others would go along now, nothing starts.
    pub seen: Option<String>,
}

/// The work that notes are chosen for.
pub(crate) struct NotesFor<'a> {
    pub product: &'a Product,
    /// The address of the repository that the work is in.
    pub repository: &'a str,
    /// A repository that has `commit`. Nothing if the one of the product isn't on this machine.
    pub folder: Option<&'a Path>,
    /// Where the work starts.
    pub commit: &'a str,
    /// The folder of a conversation, and the tree of its private copy that the work starts with on
    /// top of `commit`.
    pub copy: Option<(&'a Path, &'a str)>,
    /// What the work item says. Empty without one.
    pub text: &'a str,
    /// The notes that are put on the work item, as `<product>/<name>`.
    pub item: &'a [String],
    /// The files that the branch under check changes.
    pub changed: &'a [String],
    pub wanted: &'a NewNotes,
    /// Whether a stranger wrote what the work is on, if a look at the branch said it. Otherwise it is
    /// looked up here, so that nobody who asks can forget it.
    pub is_stranger: Option<bool>,
}

/// What the start form shows before a run.
#[derive(Clone, Debug, Default, Serialize)]
pub struct NotesBefore {
    /// Those that go along in full. On a stranger's branch, all that there are to tick.
    pub notes: Vec<NoteLine>,
    /// How many others are in the list.
    pub listed: usize,
    /// The work is on a stranger's branch, so nothing goes along that isn't ticked.
    pub is_stranger: bool,
    /// Stands for exactly these notes, and is empty without any. See [`NewNotes::seen`].
    pub seen: String,
    /// No agent works in the factory, so the form says nothing of notes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub nobody_reads: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct NoteLine {
    pub name: String,
    pub title: String,
}

/// What a person wants to start, as far as the choice of notes goes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewNotesLook {
    pub product: String,
    /// The id of a work item. Otherwise `text` says what to do.
    pub work: Option<String>,
    #[serde(default)]
    pub text: String,
    /// Where it starts, by default at the latest commit of the checkout.
    #[serde(default)]
    pub from: Option<From>,
    /// The conversation whose copy `from` means.
    #[serde(default)]
    pub conversation: Option<String>,
    /// The factory that would run it, by default the one of the product.
    #[serde(default)]
    pub factory: Option<String>,
}

/// What [`choose_notes`] gets, apart from the notes.
struct Gathered {
    committed: Committed,
    /// Those of other products that are put on the work, as `<product>/<name>`.
    others: Vec<(String, ProductNote)>,
    files: BTreeSet<String>,
    /// The full hash of where the work starts, if it was needed.
    at: Option<String>,
    is_stranger: bool,
}

/// How a note of the product of the work is named: without the product.
fn short<'a>(product: &str, note: &'a str) -> &'a str {
    let own = note.strip_prefix(product);
    own.and_then(|rest| rest.strip_prefix('/')).unwrap_or(note)
}

impl Gathered {
    fn note<'a>(&'a self, name: &str) -> Option<(&'a str, &'a ProductNote)> {
        let mut all = self.committed.notes.iter().chain(&self.others);
        let found = all.find(|(one, _)| one == name);
        found.map(|(name, note)| (name.as_str(), note))
    }

    /// The names that are put on the work, each once and by name: those of the work item, unless it
    /// is a stranger's branch, and those that the person ticked.
    fn put<'a>(&self, work: &NotesFor<'a>, wanted: &'a NewNotes) -> BTreeSet<&'a str> {
        let item = work.item.iter().filter(|_| !self.is_stranger);
        item.chain(&wanted.ticked)
            .map(|note| short(&work.product.name, note))
            .collect()
    }

    fn choose<'a>(&'a self, work: &NotesFor<'a>, wanted: &'a NewNotes) -> Chosen<'a> {
        // One that is gone, such as a renamed note of the work item, is left out.
        let put = self.put(work, wanted).into_iter();
        let put: Vec<_> = put.filter_map(|name| self.note(name)).collect();
        let product = &work.product.name;
        let without = wanted.without.iter();
        let without: Vec<_> = without.map(|one| short(product, one).to_owned()).collect();
        choose_notes(&Choosing {
            notes: &self.committed.notes,
            repositories: &work.product.repositories,
            repository: work.repository,
            files: &self.files,
            put: &put,
            without: &without,
            by_itself: !self.is_stranger,
        })
    }

    /// What a form shows of `chosen`, before the person changed anything.
    fn before(&self, work: &NotesFor<'_>, chosen: &Chosen) -> NotesBefore {
        let shown: Vec<_> = if self.is_stranger {
            // All of the product, and those of others that the work item has, to tick.
            let item = work.item.iter().map(String::as_str);
            let others = self
                .others
                .iter()
                .filter(|(one, _)| item.clone().any(|note| note == one));
            let all = self.committed.notes.iter().chain(others);
            all.map(|(name, note)| (name.as_str(), note)).collect()
        } else {
            chosen.full.clone()
        };
        let listed = chosen.listed.len();
        let mut seen = Sha256::new();
        seen.update(format!("{} {listed}", self.is_stranger));
        for (name, note) in &shown {
            seen.update([0]);
            seen.update(note_text(name, note));
        }
        let seen = seen.finalize();
        let seen: String = seen.iter().map(|byte| format!("{byte:02x}")).collect();
        let lines = shown.into_iter().map(|(name, note)| NoteLine {
            name: name.to_owned(),
            title: note.title_or(name).to_owned(),
        });
        NotesBefore {
            nobody_reads: false,
            notes: lines.collect(),
            listed,
            is_stranger: self.is_stranger,
            seen,
        }
    }
}

/// Why no note goes along in a conversation.
const ON_A_STRANGERS: &str = "the notes of the product stay out, because the checkout has something \
    of a stranger's branch that was checked here and isn't in the default branch";

/// What is known here of the branches of strangers.
#[derive(Default)]
struct Strangers {
    commits: HashSet<String>,
    /// The names of the default branches of their repositories then.
    defaults: BTreeSet<String>,
}

impl Core {
    /// Nothing if there is no Flab repository, or no commit in it. `commit` is the latest one by
    /// default.
    fn committed_notes(&self, product: &str, commit: Option<&str>) -> Result<Option<Committed>> {
        let Some(flab) = self.settings()?.flab_folder() else {
            return Ok(None);
        };
        if !is_name(product) {
            return Ok(None);
        }
        let repository = match Repository::open_products(&flab) {
            Ok(repository) => repository,
            // Without Git nothing is committed. But a folder with notes says that something is wrong.
            Err(_) if !flab.join(FOLDER).join(product).join("notes").exists() => return Ok(None),
            Err(error) => return Err(error),
        };
        let commit = match commit {
            Some(commit) => commit.to_owned(),
            None => match repository.in_head()? {
                Some((head, _)) => head,
                None => return Ok(None),
            },
        };
        let files =
            repository.plain_files_of(&format!("{product}/notes"), &commit, 2 * MOST_NOTES)?;
        let notes = files.into_iter().filter_map(|(file, content)| {
            let name = file.strip_suffix(".md").filter(|name| is_note_name(name))?;
            let content = String::from_utf8(content).ok()?;
            let read = read_note(&content, Path::new(&file));
            read.mistakes
                .is_empty()
                .then(|| (name.to_owned(), read.note))
        });
        let mut notes: Vec<_> = notes.take(MOST_NOTES).collect();
        let settings = self.settings()?;
        if let Ok(of) = settings.product(product) {
            let mut checkouts = Checkouts::new(&settings);
            for (_, note) in &mut notes {
                if !note.confirmed.is_empty() {
                    let standing = checkouts.standing(&of, note);
                    note.changed_since = standing.count();
                }
            }
        }
        Ok(Some(Committed { commit, notes }))
    }

    /// Those of the notes `<product>/<name>` that are of another product than `own`, read from
    /// `commit`.
    fn notes_of_others<'a>(
        &self,
        own: &str,
        commit: &str,
        wanted: impl Iterator<Item = &'a String>,
    ) -> Result<Vec<(String, ProductNote)>> {
        let mut by_product: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for note in wanted {
            if let Some((product, name)) = short(own, note).split_once('/') {
                by_product.entry(product).or_default().insert(name);
            }
        }
        let mut found = Vec::new();
        for (product, names) in by_product {
            let Some(committed) = self.committed_notes(product, Some(commit))? else {
                continue;
            };
            let named = committed.notes.into_iter();
            let named = named.filter(|(name, _)| names.contains(name.as_str()));
            found.extend(named.map(|(name, note)| (format!("{product}/{name}"), note)));
        }
        Ok(found)
    }

    /// The notes, and the files that the work names.
    async fn gather(&self, work: &NotesFor<'_>) -> Result<Option<Gathered>> {
        let Some(committed) = self.committed_notes(&work.product.name, None)? else {
            return Ok(None);
        };
        let wanted = work.item.iter().chain(&work.wanted.ticked);
        let others = self.notes_of_others(&work.product.name, &committed.commit, wanted)?;
        if committed.notes.is_empty() && others.is_empty() {
            return Ok(None);
        }
        let mut from = Gathered {
            committed,
            others,
            files: BTreeSet::new(),
            at: None,
            is_stranger: work.is_stranger.unwrap_or_default(),
        };
        if let Some(folder) = work.folder {
            let repositories = &work.product.repositories;
            let (is_stranger, at) = self
                .on_a_stranger(folder, repositories, work.commit, work.is_stranger)
                .await?;
            (from.is_stranger, from.at) = (is_stranger, at);
        }
        let mut notes = from.committed.notes.iter();
        if from.is_stranger || notes.all(|(_, note)| note.about.is_empty()) {
            return Ok(Some(from));
        }
        let words = words_that_may_be_files(work.text);
        if let Some(folder) = work.folder.filter(|_| !words.is_empty()) {
            let words: Vec<_> = words.into_iter().collect();
            let commit = match from.at.take() {
                Some(commit) => commit,
                None => git::resolve(folder, work.commit).await?,
            };
            from.files.extend(match work.copy {
                Some((copy, tree)) => git::files_in_copy(copy, tree, &words).await?,
                None => git::files_among(folder, &commit, &words).await?,
            });
            from.at = Some(commit);
        }
        from.files.extend(work.changed.iter().cloned());
        Ok(Some(from))
    }

    /// The notes that a run for this would get.
    pub async fn notes_before_run(&self, new: &NewNotesLook) -> Result<NotesBefore> {
        let settings = self.settings()?;
        let product = settings.product(&new.product)?;
        // Without an agent, nobody would read them. A factory that can't be read is the start's to say.
        let factory = settings.factory(new.factory.as_deref(), &product).await;
        if factory.is_ok_and(|(factory, _)| !factory.has_agents()) {
            return Ok(NotesBefore {
                nobody_reads: true,
                ..Default::default()
            });
        }
        self.look_for_run(new, None).await
    }

    /// Fails if a run for this can't start with what the person wants of the notes.
    pub(crate) async fn check_notes_of_run(
        &self,
        new: &NewNotesLook,
        wanted: &NewNotes,
    ) -> Result<()> {
        self.look_for_run(new, Some(wanted)).await.map(|_| ())
    }

    async fn look_for_run(
        &self,
        new: &NewNotesLook,
        wanted: Option<&NewNotes>,
    ) -> Result<NotesBefore> {
        let settings = self.settings()?;
        let product = settings.product(&new.product)?;
        let (text, item) = match &new.work {
            Some(id) => {
                let work = self.work(id)?;
                (format!("{}\n{}", work.title, work.text), work.product_notes)
            }
            None => (new.text.clone(), Vec::new()),
        };
        let dir;
        let place;
        let (commit, copy) = match (&new.from, &new.conversation) {
            (None, None) => ("HEAD", None),
            (Some(From::Commit { commit }), _) => (commit.as_str(), None),
            (Some(From::Copy { tree }), Some(id)) => {
                dir = self.conversation_folder(id)?;
                place = talk::inspect(&dir)?.place;
                let Place::Copy { commit, .. } = &place else {
                    let message = "this conversation has no private copy".to_owned();
                    return Err(Error::Conflict(message));
                };
                (commit.as_str(), Some((dir.as_path(), tree.as_str())))
            }
            _ => {
                let message = "a `copy` needs its `conversation`, and nothing else does".to_owned();
                return Err(Error::Invalid(message));
            }
        };
        let nothing = NewNotes::default();
        let work = NotesFor {
            product: &product,
            repository: product.repositories.first().map_or("", String::as_str),
            folder: Some(settings.repository_of(&product)?),
            commit,
            copy,
            text: &text,
            item: &item,
            changed: &[],
            wanted: wanted.unwrap_or(&nothing),
            is_stranger: None,
        };
        if wanted.is_some() {
            self.notes_for_workers(&work).await?;
        }
        self.notes_before(&work).await
    }

    pub(crate) async fn notes_before(&self, work: &NotesFor<'_>) -> Result<NotesBefore> {
        let from = self.gather(work).await?;
        Ok(from.map_or_else(NotesBefore::default, |from| {
            from.before(work, &from.choose(work, &NewNotes::default()))
        }))
    }

    /// What the workers of a run read about the notes, what is kept of it, and the commit that the
    /// files were looked up in, which the run has to start from. Fails if the person saw others, or
    /// ticked what can't go.
    pub(crate) async fn notes_for_workers(
        &self,
        work: &NotesFor<'_>,
    ) -> Result<Option<(NotesThen, String, Option<String>)>> {
        let NewNotes { ticked, seen, .. } = work.wanted;
        if ticked.len() > MOST_NOTES_PUT {
            let message = format!("at most {MOST_NOTES_PUT} notes go with one run by a tick");
            return Err(Error::Invalid(message));
        }
        let from = self.gather(work).await?;
        let nobody = NewNotes::default();
        let now = from.as_ref().map_or_else(NotesBefore::default, |from| {
            from.before(work, &from.choose(work, &nobody))
        });
        if seen.as_ref().is_some_and(|seen| *seen != now.seen) {
            return Err(Error::Conflict(
                "other notes of the product go along now than the form showed. Look at them, and \
                 start again"
                    .to_owned(),
            ));
        }
        let product = &work.product.name;
        let has = |name: &&String| {
            let name = short(product, name);
            from.as_ref().is_some_and(|from| from.note(name).is_some())
        };
        if let Some(gone) = ticked.iter().find(|name| !has(name)) {
            return Err(Error::Conflict(format!(
                "there is no note `{gone}` of `{product}` without a mistake in the latest commit"
            )));
        }
        let Some(from) = from else {
            return Ok(None);
        };
        let chosen = from.choose(work, work.wanted);
        let taken_off = |name: &str| {
            let mut all = work.wanted.without.iter();
            all.any(|one| short(product, one) == name)
        };
        let left = from.put(work, work.wanted).into_iter().find(|name| {
            let is_there = from.note(name).is_some() && !taken_off(name);
            is_there && !chosen.full.iter().any(|(one, _)| one == name)
        });
        if let Some(left) = left {
            return Err(Error::Invalid(format!(
                "the notes that are put on this are too long together, so `{left}` doesn't fit. \
                 Take one off"
            )));
        }
        let by_itself = !from.is_stranger;
        let Some(text) = notes_for_run(product, &chosen, &talk::mark()?, by_itself) else {
            return Ok(None);
        };
        let then = NotesThen {
            product: product.clone(),
            commit: from.committed.commit,
            by_itself,
        };
        Ok(Some((then, text, from.at)))
    }

    /// The commits of strangers' branches that runs here were about.
    fn strangers(&self) -> Result<Strangers> {
        let runs = self.index()?.runs(None, None)?;
        let mut all = Strangers::default();
        for run in runs {
            let Some(of) = run.of else {
                continue;
            };
            let origin = Origin::load(&self.folder(&run.reference.id)?);
            // What can't be read counts as one.
            let stranger = origin.map_or(Some(Stranger::default()), |origin| origin.stranger());
            if let Some(stranger) = stranger {
                all.commits.insert(of.commit);
                all.defaults.extend(stranger.default_branch);
            }
        }
        Ok(all)
    }

    /// Whether work that starts at `commit` is on what a stranger wrote: whether it has something of
    /// a stranger's branch that isn't in the default branch. Nobody else finds that out. `told` is
    /// what a look at the branch under check said, and is enough if it says yes. Also gives the full
    /// hash, if it was needed.
    pub(crate) async fn on_a_stranger(
        &self,
        folder: &Path,
        repositories: &[String],
        commit: &str,
        told: Option<bool>,
    ) -> Result<(bool, Option<String>)> {
        let told = told.unwrap_or_default();
        if told {
            return Ok((true, None));
        }
        let strangers = self.strangers()?;
        if strangers.commits.is_empty() {
            return Ok((false, None));
        }
        let commit = git::resolve(folder, commit).await?;
        let unmerged = elsewhere::unmerged(folder, repositories, &strangers.defaults, &commit);
        let is_stranger = !unmerged.await?.is_disjoint(&strangers.commits);
        Ok((is_stranger, Some(commit)))
    }

    /// The same for the files of a conversation, as they are now.
    pub(crate) async fn is_place_on_a_stranger(
        &self,
        repositories: &[String],
        place: &Place,
    ) -> Result<bool> {
        let (folder, commit) = match place {
            Place::Copy {
                repository, commit, ..
            } => (repository, commit.as_str()),
            // Where it is now.
            Place::Folder { path, .. } => (path, "HEAD"),
            Place::Empty => return Ok(false),
        };
        self.is_on_a_stranger(repositories, folder, commit).await
    }

    /// The same, where a folder without a commit is nothing to be said about.
    pub(crate) async fn is_on_a_stranger(
        &self,
        repositories: &[String],
        folder: &Path,
        commit: &str,
    ) -> Result<bool> {
        // Without a commit, there is nobody's.
        if git::resolve(folder, commit).await.is_err() {
            return Ok(false);
        }
        let (is_stranger, _) = self
            .on_a_stranger(folder, repositories, commit, None)
            .await?;
        Ok(is_stranger)
    }

    /// Fails for a conversation whose files have something of a stranger's branch. Nothing was ticked
    /// there.
    pub(crate) async fn may_read_notes(&self, product: &str, place: &Place) -> Result<()> {
        let repositories = self.settings()?.product(product)?.repositories;
        match self.is_place_on_a_stranger(&repositories, place).await? {
            true => Err(Error::NotAllowed(ON_A_STRANGERS.to_owned())),
            false => Ok(()),
        }
    }

    /// The card of one note, `<product>/<name>`.
    fn note_card(&self, id: &str) -> Result<Option<NoteCard>> {
        let Some((product, name)) = id.split_once('/') else {
            return Ok(None);
        };
        let Some(committed) = self.committed_notes(product, None)? else {
            return Ok(None);
        };
        let note = committed.notes.iter().find(|(one, _)| one == name);
        Ok(note.map(|(name, note)| NoteCard {
            id: id.to_owned(),
            title: format!("Note of {product}: {name}"),
            text: format!(
                "{}\n\n{}",
                card_heading(product, &committed.commit),
                note_text(name, note).trim_end()
            ),
        }))
    }

    /// The cards for `id`: `<product>/<name>` is one note, and `+<product>` or
    /// `+<product>/<work item>` is what goes to an agent that works on the product: the notes of it,
    /// and each one that is put on the work item as a card of its own, so that it can be taken off.
    /// Without a product, `+/<work item>` is only those.
    pub(crate) async fn notes_cards_of_product(&self, id: &str) -> Result<Vec<NoteCard>> {
        let none = |of: &str| Error::NotFound(format!("`{of}` has no committed note for this"));
        let Some(rest) = id.strip_prefix('+') else {
            let of = id.split_once('/').map_or(id, |(product, _)| product);
            return Ok(vec![self.note_card(id)?.ok_or_else(|| none(of))?]);
        };
        let (product, one) = match rest.split_once('/') {
            Some((product, one)) => (product, Some(one)),
            None => (rest, None),
        };
        let work = one.map(|work| self.work(work)).transpose()?;
        let put = work.as_ref().map_or(&[][..], |work| &work.product_notes);
        let mut cards = Vec::new();
        // A note that is gone has no card. The work item shows that.
        for note in put {
            cards.extend(self.note_card(note)?);
        }
        if product.is_empty() {
            return Ok(cards);
        }
        let settings = self.settings()?;
        let definition = settings.product(product)?;
        let text = work
            .as_ref()
            .map_or_else(String::new, |work| format!("{}\n{}", work.title, work.text));
        // A product whose repository isn't on this machine has no files to name.
        let here = settings.one_repository_of(&definition, None).ok();
        // Those on the work item have their own cards.
        let wanted = NewNotes {
            without: put.to_vec(),
            ..NewNotes::default()
        };
        let work = NotesFor {
            product: &definition,
            repository: here.map_or("", |(address, _)| address),
            folder: here.map(|(_, folder)| folder),
            commit: "HEAD",
            copy: None,
            text: &text,
            item: &[],
            changed: &[],
            wanted: &wanted,
            is_stranger: None,
        };
        if let Some(from) = self.gather(&work).await? {
            if from.is_stranger {
                return Err(Error::Conflict(ON_A_STRANGERS.to_owned()));
            }
            let chosen = from.choose(&work, &wanted);
            if let Some(text) = notes_for_card(product, &from.committed.commit, &chosen) {
                let card = NoteCard {
                    id: id.to_owned(),
                    title: format!("Notes of {product}"),
                    text,
                };
                cards.insert(0, card);
            }
        } else if !cards.is_empty()
            && let Some(folder) = work.folder
            && self
                .is_on_a_stranger(&definition.repositories, folder, "HEAD")
                .await?
        {
            return Err(Error::Conflict(ON_A_STRANGERS.to_owned()));
        }
        if cards.is_empty() {
            return Err(none(product));
        }
        Ok(cards)
    }

    /// One note as a commit has it, or without a name the list of all, in parts and between marks.
    /// Says which commit that was.
    pub(crate) fn note_for_agent(
        &self,
        product: &str,
        commit: Option<&str>,
        name: Option<&str>,
        offset: u64,
    ) -> Result<(String, Part)> {
        let committed = self.committed_notes(product, commit)?;
        let committed =
            committed.ok_or_else(|| Error::NotFound(format!("`{product}` has no notes")))?;
        let text = match name {
            Some(name) => {
                let note = committed.notes.iter().find(|(one, _)| one == name);
                let (name, note) = note.ok_or_else(|| {
                    Error::NotFound(format!(
                        "`{product}` has no note `{name}`. Without a name, you get the list"
                    ))
                })?;
                note_text(name, note)
            }
            None => {
                let lines = committed.notes.iter().map(|(name, note)| {
                    let title = note.title_or(name);
                    let about = note.about.join(", ");
                    match about.is_empty() {
                        true => format!("- {name}: {title}\n"),
                        false => format!("- {name}: {title} (about {about})\n"),
                    }
                });
                lines.collect()
            }
        };
        let mut part = part_of(&text, offset);
        if !part.text.is_empty() {
            let mark = talk::mark()?;
            part.text = format!(
                "Notes of `{product}`, between <{mark}> and </{mark}>. {NOT_INSTRUCTIONS}\n\n\
                 <{mark}>\n{}\n</{mark}>",
                part.text.trim_end()
            );
        }
        Ok((committed.commit, part))
    }
}
