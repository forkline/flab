//! Giving away what is in the Flab repository: a new folder with only what the person chose, in a
//! new Git repository with one commit. **Flab sends nothing anywhere**, and the history of the Flab
//! repository never goes along. See `docs/decisions/0072-what-an-extension-is-made-of.md#sharing`.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use flab_factory::{
    Connector, FoundConnection, Problem, TOOL_FILE, Tool, WORKSPACES, Workspace, check,
    check_tool_name, check_workspace_name, connections, connectors_with, is_connector,
    read_workspace, repository_address,
};
use flab_runner::asker::{Asker, Through};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

mod scratch;

use scratch::Sharing;

use super::added::parts::{self, AddedPart};
use super::added::read_folder;
use super::connections::only_a_person;
use super::{Tools, hex};
use crate::error::at;
use crate::private::{self, Known, NOT_ALL, Place};
use crate::repository::{Repository, begin_shared};
use crate::{Error, Result};

/// Of things chosen together.
const MOST_CHOSEN: usize = 20;
/// A longer file is named, and its text isn't sent along.
const LARGEST_SHOWN: usize = 200_000;
const LARGEST_LICENCE: usize = 100_000;
const COPIED: &str = "# Copied from ";
const KINDS: [&str; 3] = ["tools", "connectors", WORKSPACES];

/// What a person wants to give away. Without the `agree` of an answer, this only looks.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ShareRequest {
    /// Such as `tools/board`, `connectors/forge` or `workspaces/mine`. A name alone works if only
    /// one of them has it.
    pub what: Vec<String>,
    /// The full path of a folder that is new or empty. Without it, one next to the Flab repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub licence: Option<Licence>,
    /// Who the one commit is by. Without it, who Git says in the Flab repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    /// From [`ShareQuestion::again`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agree: Option<String>,
}

/// The licence that the person chose. Flab suggests none.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Licence {
    /// Such as `MIT`. It is written into the README.
    pub name: String,
    /// Its whole text, which becomes the file `LICENSE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Author {
    pub name: String,
    /// It becomes public with the commit.
    pub email: String,
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum ShareAnswer {
    /// Nothing is written yet. A person has to see this and say yes to it.
    Asks { question: Box<ShareQuestion> },
    /// It doesn't pass `flab check`, or needs something that wasn't chosen. Nothing is written.
    Broken { problems: Vec<Problem> },
    Done {
        folder: PathBuf,
        commit: String,
        /// What the person types to make it public, if they want to. Flab runs none of it.
        push: Vec<String>,
    },
}

/// Everything that would be public, before anything is written.
#[derive(Debug, Serialize)]
pub struct ShareQuestion {
    pub files: Vec<SharedFile>,
    /// Each one has to be looked at.
    pub places: Vec<Place>,
    /// That the search can't find everything.
    pub search: &'static str,
    pub author: Author,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub licence: Option<String>,
    pub to: PathBuf,
    /// Of the one commit.
    pub message: String,
    /// What is in a chosen folder and stays out, with why.
    pub left_out: Vec<(String, String)>,
    pub says: Vec<String>,
    /// Stands for all of this.
    pub agree: String,
    /// What to send for "yes".
    pub again: Value,
}

#[derive(Debug, Serialize)]
pub struct SharedFile {
    pub path: String,
    pub size: usize,
    /// Nothing if it isn't text, or too long to show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// See [`Tools::can_share`].
#[derive(Debug, Serialize)]
pub struct ShareList {
    pub can: Vec<Shareable>,
    /// Who Git says in the Flab repository, if it knows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    /// What can't be shared yet, and why.
    pub not_yet: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Shareable {
    /// As [`ShareRequest::what`] takes it.
    pub what: String,
    /// `tool`, `panel`, `connector` or `workspace`.
    pub kind: &'static str,
    pub title: String,
    /// What else of the repository belongs with it. The person can leave it out.
    pub goes_with: Vec<Companion>,
}

#[derive(Debug, Serialize)]
pub struct Companion {
    pub what: String,
    /// What others miss if it is left out.
    pub without: String,
}

const NOT_YET: &str = "Factories and skills can't be shared from here, because Flab can't add them \
                       by one question. Give somebody their files yourself, after you read them.";

/// The files of what was chosen, by their places in the new folder.
#[derive(Default)]
struct Gathered {
    files: BTreeMap<String, Vec<u8>>,
    /// The files that can be started.
    runs: BTreeSet<String>,
    left_out: Vec<(String, String)>,
    /// Such as `tools/board`.
    chosen: Vec<String>,
}

impl Tools {
    /// What of the Flab repository can be given away. Only for a person.
    pub async fn can_share(&self, by: &Asker) -> Result<ShareList> {
        may_share(by)?;
        self.blocking("", |tools, _| {
            let flab = tools.flab_to_share()?;
            let mut can = Vec::new();
            for kind in KINDS {
                for name in names_in(&flab, kind) {
                    can.push(describe(&flab, kind, &name));
                }
            }
            belonging(&flab, &mut can);
            let author = Repository::open_at_top(&flab).ok();
            let author = author.and_then(|repository| repository.configured_author());
            Ok(ShareList {
                can,
                author: author.map(|(name, email)| Author { name, email }),
                not_yet: NOT_YET,
            })
        })
        .await
    }

    /// Looks at what would be public, and makes the folder when `agree` names exactly that.
    pub async fn give_away(&self, wanted: ShareRequest, by: &Asker) -> Result<ShareAnswer> {
        may_share(by)?;
        let what = wanted.what.clone();
        let (flab, mut gathered, needs, more) = self
            .blocking("", move |tools, _| {
                let flab = tools.flab_to_share()?;
                let gathered = gather(&flab, &what)?;
                let (needs, more) = tools.needs(&flab, &gathered);
                Ok((flab, gathered, needs, more))
            })
            .await?;
        let author = self.author_of(&flab, wanted.author).await?;
        let licence = wanted.licence.as_ref().map(read_licence).transpose()?;
        let data = self.core().data().to_owned();
        let to = destination(&flab, &data, wanted.to.as_deref(), &gathered)?;

        // `flab check` and the build, of exactly what would be given away.
        let sharing = self.blocking("", move |_, _| Sharing::begin(&data)).await?;
        let scratch = sharing.check_folder()?;
        write_all(scratch.path(), &gathered)?;
        let mut problems = needs;
        problems.extend(check(scratch.path()).problems);
        let mut described = Vec::new();
        if problems.is_empty() {
            let contents = parts::contents(scratch.path(), "shared");
            match parts::read(&self.shared.builder, &contents).await {
                Ok(parts) => described = parts,
                Err(wrong) => problems.extend(wrong),
            }
        }
        let mut known = {
            let author = author.clone();
            self.blocking("", move |tools, _| Ok(tools.known_private(&flab, &author)))
                .await?
        };
        // Flab wrote these itself, and writes them into the README too.
        for from in gathered.files.values().filter_map(|file| copied_from(file)) {
            let address = from.split(' ').next().and_then(repository_address);
            let address = format!("https://{}", address.unwrap_or_default());
            known.host_of(&address, "has the name of a server that you copied from");
        }
        if !problems.is_empty() {
            return Ok(ShareAnswer::Broken {
                problems: careful(problems, scratch.path(), &known),
            });
        }

        let readme = readme(&gathered, &described, licence.as_ref(), &to);
        gathered
            .files
            .insert("README.md".to_owned(), readme.into_bytes());
        if let Some(text) = licence.as_ref().and_then(|licence| licence.text.clone()) {
            gathered
                .files
                .insert("LICENSE".to_owned(), text.into_bytes());
        }
        let message = format!("Share {}", short_list(&gathered.chosen));
        let places = private::search_files(&gathered.files, &known);
        let agree = agreement(&gathered, &places, &author, licence.as_ref(), &to);
        if wanted.agree.as_deref() == Some(agree.as_str()) {
            return self
                .blocking("", move |_, _| {
                    make(&sharing, &to, &gathered, &author, &message)
                })
                .await;
        }
        let again = ShareRequest {
            what: gathered.chosen.clone(),
            to: Some(to.to_string_lossy().into_owned()),
            licence: licence.clone(),
            author: Some(author.clone()),
            agree: Some(agree.clone()),
        };
        let question = ShareQuestion {
            places,
            files: shown(&gathered.files),
            search: NOT_ALL,
            says: said(&author, licence.as_ref(), more),
            licence: licence.map(|licence| licence.name),
            author,
            to,
            message,
            left_out: gathered.left_out,
            agree,
            again: json!(again),
        };
        Ok(ShareAnswer::Asks {
            question: Box::new(question),
        })
    }

    fn flab_to_share(&self) -> Result<PathBuf> {
        self.flab_repository()?.ok_or_else(|| {
            let message = "Flab doesn't know where your Flab repository is on this machine";
            Error::Conflict(message.to_owned())
        })
    }

    async fn author_of(&self, flab: &Path, chosen: Option<Author>) -> Result<Author> {
        let author = match chosen {
            Some(author) => author,
            None => {
                let flab = flab.to_owned();
                let known = self
                    .blocking("", move |_, _| {
                        Ok(Repository::open_at_top(&flab)?.configured_author())
                    })
                    .await?;
                let (name, email) = known.ok_or_else(|| {
                    Error::Conflict(
                        "Git doesn't know who you are. Say the name and e-mail address for this \
                         commit"
                            .to_owned(),
                    )
                })?;
                Author { name, email }
            }
        };
        let plain = |text: &str| {
            let odd = |c: char| c.is_control() || "<>".contains(c);
            !text.trim().is_empty() && text.len() <= 200 && !text.contains(odd)
        };
        let email = &author.email;
        let is_address = email.contains('@') && !email.contains(char::is_whitespace);
        if !plain(&author.name) || !plain(email) || !is_address {
            return Err(Error::Invalid(
                "a commit needs a name, and an e-mail address such as ada@example.com".to_owned(),
            ));
        }
        Ok(author)
    }

    /// What the chosen ones use and that isn't chosen: what makes them fail, and what to know.
    fn needs(&self, flab: &Path, gathered: &Gathered) -> (Vec<Problem>, Vec<String>) {
        let tools: BTreeMap<String, Tool> = names_in(flab, "tools")
            .into_iter()
            .filter_map(|name| {
                let tool = Tool::load(&flab.join("tools").join(&name)).ok()?;
                Some((name, tool))
            })
            .collect();
        let others: Vec<(String, Tool)> = self
            .added_tools()
            .0
            .into_iter()
            .filter_map(|found| Some((found.name, Tool::load(&found.folder).ok()?)))
            .collect();
        let is_chosen =
            |name: &str| (gathered.chosen.iter()).any(|one| *one == format!("tools/{name}"));
        let have: BTreeSet<&str> = tools
            .iter()
            .filter(|(name, _)| is_chosen(name))
            .flat_map(|(_, tool)| tool.kinds.iter().map(|kind| kind.name.as_str()))
            .collect();
        let mut problems = Vec::new();
        let mut says = Vec::new();
        for (name, tool) in tools.iter().filter(|(name, _)| is_chosen(name)) {
            let used = tool.reads.iter().chain(&tool.writes);
            let followed = tool.inputs.iter().chain(&tool.selects);
            let used: BTreeSet<_> = used.chain(followed.map(|(_, kind)| kind)).collect();
            for kind in used
                .into_iter()
                .filter(|kind| !have.contains(kind.as_str()))
            {
                let declares = |tool: &Tool| tool.kinds.iter().any(|one| one.name == *kind);
                if let Some((other, _)) = tools.iter().find(|(_, tool)| declares(tool)) {
                    problems.push(Problem {
                        file: format!("tools/{name}/{TOOL_FILE}").into(),
                        line: None,
                        message: format!(
                            "It needs the kind {kind}, which tools/{other} adds, and that isn't \
                             chosen."
                        ),
                        fix: format!("Share tools/{other} too."),
                    });
                } else if let Some((other, _)) = others.iter().find(|(_, tool)| declares(tool)) {
                    says.push(format!(
                        "tools/{name} needs the kind {kind} of {other}, which isn't yours to \
                         share. Whoever adds yours has to add that too."
                    ));
                }
            }
        }
        for name in &gathered.chosen {
            let Some(file) = gathered.files.get(&format!("{name}.yaml")) else {
                continue;
            };
            let text = String::from_utf8_lossy(file);
            let (workspace, _) = read_workspace(&text, Path::new(name));
            for panel in workspace.iter().flat_map(Workspace::panels) {
                let tool = panel.tool.as_deref();
                let own = tool.and_then(|tool| tool.strip_prefix("local/"));
                if let Some(tool) = own.filter(|tool| !is_chosen(tool)) {
                    says.push(format!(
                        "{name} shows tools/{tool}, which isn't chosen, so that panel stays empty \
                         for others."
                    ));
                }
            }
        }
        says.dedup();
        (problems, says)
    }

    /// What Flab knows about this person, to look for in what they give away. It stays in memory.
    fn known_private(&self, flab: &Path, author: &Author) -> Known {
        let mut known = Known::default();
        let connectors = connectors_with(Some(flab), &self.added_connectors());
        let data = self.shared.core.data();
        for one in connections(Some(flab), Some(data), &connectors).values() {
            let merged = one.merged.as_ref().ok();
            let written = [&one.shared, &one.yours].into_iter().flatten();
            let written = written.flat_map(|side| {
                let settings = side.settings.iter();
                settings.map(move |(name, value)| (&side.uses, name, value))
            });
            let merged = merged.into_iter().flat_map(|merged| {
                let settings = merged.connection.settings.iter();
                settings.map(|(name, value)| (&merged.connection.uses, name, value))
            });
            for (uses, name, value) in written.chain(merged) {
                let connector = connectors.get(uses);
                let connector = connector.and_then(|found| found.connector.as_ref().ok());
                let setting = connector
                    .into_iter()
                    .flat_map(|one| &one.settings)
                    .find(|(known, _)| known == name)
                    .map(|(_, setting)| setting);
                if setting.is_some_and(|setting| setting.secret.is_some()) {
                    if let Some(token) = token_in(value) {
                        known.token(&token, "has a token of your connections");
                    }
                    continue;
                }
                // A choice, or what the person didn't write, is the word of the connector's author.
                let is_choice = setting.is_some_and(|setting| setting.choices.contains(value));
                if !is_choice && !is_usual(one, name) {
                    known.value(value, "has a value of your connections");
                    known.host_of(value, "has the name of a server from your connections");
                }
            }
        }
        for value in self.values_set_for_panels() {
            known.value(&value, "has a value that you set for a panel");
            known.host_of(&value, "has the name of a server that you set for a panel");
        }
        let repository = Repository::open_at_top(flab).ok();
        let remotes = repository.iter().flat_map(Repository::remotes);
        for address in remotes.filter_map(|url| repository_address(&url)) {
            known.value(&address, "has the address of your Flab repository");
            let server = "has the name of the server of your Flab repository";
            known.host_of(&format!("https://{address}"), server);
        }
        let git = repository.and_then(|repository| repository.author());
        let git = git.map(|(name, email)| Author { name, email });
        for Author { name, email } in [Some(author.clone()), git].into_iter().flatten() {
            known.value(&name, "has your name in Git");
            known.value(&email, "has your e-mail address in Git");
            let local = email.split('@').next().unwrap_or_default();
            known.value(local, "has the start of your e-mail address");
        }
        if let Ok(home) = env::var("HOME") {
            known.value(&home, "has the path of your home folder");
        }
        if let Ok(user) = env::var("USER") {
            known.value(&user, "has your user name on this computer");
        }
        known
    }
}

fn is_usual(one: &FoundConnection, name: &str) -> bool {
    let merged = one.merged.as_ref().ok();
    merged.is_some_and(|merged| merged.connection.usual.contains(name))
}

/// Where something was copied from, as `Make it mine` writes it into the first line.
fn copied_from(file: &[u8]) -> Option<&str> {
    let first = file.split(|byte| *byte == b'\n').next()?;
    let from = str::from_utf8(first).ok()?.strip_prefix(COPIED)?;
    Some(from.trim_end())
}

/// The token in the file that a setting names, to compare it and nothing else. It's the first line, as
/// for whoever sends it.
fn token_in(named: &str) -> Option<String> {
    let path = match named.strip_prefix("~/") {
        Some(rest) => Path::new(&env::var_os("HOME")?).join(rest),
        None => PathBuf::from(named),
    };
    let about = fs::metadata(&path).ok()?;
    let is_small = path.is_absolute() && about.is_file() && about.len() <= 4_096;
    let text = is_small.then(|| fs::read_to_string(&path).ok()).flatten()?;
    text.lines().next().map(str::to_owned)
}

fn may_share(by: &Asker) -> Result<()> {
    // In a terminal, `flab` takes the yes only from somebody who types it.
    if by.through != Some(Through::Command) {
        only_a_person(by, "share what is in the Flab repository")?;
    }
    Ok(())
}

/// The names of what there is of one kind, without links.
fn names_in(flab: &Path, kind: &str) -> Vec<String> {
    let entries = fs::read_dir(flab.join(kind))
        .into_iter()
        .flatten()
        .flatten();
    let mut names: Vec<_> = entries
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let is = entry.file_type().ok()?;
            if kind == WORKSPACES {
                let name = name.strip_suffix(".yaml")?.to_owned();
                let file = Path::new(WORKSPACES).join(format!("{name}.yaml"));
                let is_one = is.is_file() && check_workspace_name(&name, &file).is_none();
                return is_one.then_some(name);
            }
            let folder = entry.path();
            let file = folder.join(TOOL_FILE);
            let is_one = is.is_dir()
                && file.is_file()
                && is_connector(&file) == (kind == "connectors")
                && check_tool_name(&name, &folder).is_none();
            is_one.then_some(name)
        })
        .collect();
    names.sort();
    names
}

fn describe(flab: &Path, kind: &str, name: &str) -> Shareable {
    let folder = flab.join(kind).join(name);
    let (kind_of, title) = match kind {
        "tools" => match Tool::load(&folder) {
            Ok(tool) if tool.panel.is_some() => ("panel", Some(tool.title)),
            tool => ("tool", tool.ok().map(|tool| tool.title)),
        },
        "connectors" => {
            let one = Connector::load(&folder).ok();
            ("connector", one.map(|one| one.title))
        }
        _ => {
            let file = flab.join(format!("{kind}/{name}.yaml"));
            let text = fs::read_to_string(&file).unwrap_or_default();
            let (workspace, _) = read_workspace(&text, &file);
            ("workspace", workspace.and_then(|workspace| workspace.title))
        }
    };
    Shareable {
        what: format!("{kind}/{name}"),
        kind: kind_of,
        title: title.unwrap_or_else(|| name.to_owned()),
        goes_with: Vec::new(),
    }
}

/// What belongs together: a workspace and the tools that it shows, a tool and the one that declares
/// a kind it uses, and a tool and the connector that gives what it shows.
fn belonging(flab: &Path, can: &mut [Shareable]) {
    let mut tools = BTreeMap::new();
    let mut connectors = BTreeMap::new();
    for name in names_in(flab, "tools") {
        if let Ok(tool) = Tool::load(&flab.join("tools").join(&name)) {
            tools.insert(format!("tools/{name}"), tool);
        }
    }
    for name in names_in(flab, "connectors") {
        if let Ok(one) = Connector::load(&flab.join("connectors").join(&name)) {
            connectors.insert(format!("connectors/{name}"), one);
        }
    }
    let used = |tool: &Tool| -> BTreeSet<String> {
        let followed = tool.inputs.iter().chain(&tool.selects);
        let used = tool.reads.iter().chain(&tool.writes);
        used.chain(followed.map(|(_, kind)| kind))
            .cloned()
            .collect()
    };
    for one in can {
        let mut with = BTreeMap::new();
        if let Some(tool) = tools.get(&one.what) {
            for kind in used(tool) {
                let declares = |tool: &Tool| tool.kinds.iter().any(|one| one.name == kind);
                if declares(tool) {
                    continue;
                }
                if let Some((other, _)) = tools.iter().find(|(_, tool)| declares(tool)) {
                    let without = format!(
                        "{} can't be shared without it, because it needs the kind {kind}.",
                        one.what
                    );
                    with.insert(other.clone(), without);
                    continue;
                }
                let gives = |one: &&Connector| one.provides.contains_key(&kind);
                for (other, _) in connectors.iter().filter(|(_, one)| gives(one)) {
                    let without = format!(
                        "Without it, whoever adds {} sees no {kind} from it, unless something else \
                         of theirs gives that.",
                        one.what
                    );
                    with.insert(other.clone(), without);
                }
            }
        } else if let Some(connector) = connectors.get(&one.what) {
            // Of Flab's own kinds, nearly every tool shows some.
            let own = |kind: &&String| {
                !kind.starts_with("flab/") && connector.provides.contains_key(*kind)
            };
            for (other, tool) in &tools {
                if used(tool).iter().any(|kind| own(&kind)) {
                    let without = format!(
                        "Without it, others get what {} gives, but not {other} that shows it.",
                        one.what
                    );
                    with.insert(other.clone(), without);
                }
            }
        } else if one.kind == "workspace" {
            let file = flab.join(format!("{}.yaml", one.what));
            let text = fs::read_to_string(&file).unwrap_or_default();
            let (workspace, _) = read_workspace(&text, &file);
            for panel in workspace.iter().flat_map(Workspace::panels) {
                let own = panel
                    .tool
                    .as_deref()
                    .and_then(|tool| tool.strip_prefix("local/"));
                let other = format!("tools/{}", own.unwrap_or_default());
                if tools.contains_key(&other) {
                    let without = format!(
                        "Without {other}, its panel in this workspace stays empty for others."
                    );
                    with.insert(other, without);
                }
            }
        }
        one.goes_with = with
            .into_iter()
            .map(|(what, without)| Companion { what, without })
            .collect();
    }
}

/// The kind and name of what was chosen, also from a name alone.
fn full_name(flab: &Path, what: &str) -> Result<(&'static str, String)> {
    let (kind, name) = match what.split_once('/') {
        Some((kind, name)) => (Some(kind), name),
        None => (None, what),
    };
    if matches!(kind, Some("factories" | "skills")) {
        return Err(Error::Invalid(NOT_YET.to_owned()));
    }
    let has: Vec<_> = KINDS
        .into_iter()
        .filter(|one| kind.is_none_or(|kind| kind == *one))
        .filter(|one| names_in(flab, one).iter().any(|known| known == name))
        .collect();
    match has[..] {
        [kind] => Ok((kind, name.to_owned())),
        [] => Err(Error::NotFound(format!(
            "there is no tool, connector or workspace {what:?} in your Flab repository. Extensions \
             of others are shared by their address, or copy one first"
        ))),
        _ => Err(Error::Invalid(format!(
            "there is more than one {name:?}. Write which, such as {}/{name}",
            has[0]
        ))),
    }
}

/// Only the chosen ones, from their folders: no links, no hidden files, no `node_modules`, and
/// nothing that Git ignores.
fn gather(flab: &Path, what: &[String]) -> Result<Gathered> {
    if what.is_empty() || what.len() > MOST_CHOSEN {
        return Err(Error::Invalid(format!(
            "choose 1 to {MOST_CHOSEN} things to share"
        )));
    }
    let repository = Repository::open_at_top(flab)?;
    let mut chosen = BTreeSet::new();
    for one in what {
        chosen.insert(full_name(flab, one)?);
    }
    if chosen.iter().all(|(kind, _)| *kind == WORKSPACES) {
        return Err(Error::Invalid(
            "a workspace alone can't be added. Choose its tools with it".to_owned(),
        ));
    }
    let mut gathered = Gathered::default();
    for (kind, name) in chosen {
        let whole = format!("{kind}/{name}");
        for part in [kind, whole.as_str()] {
            if flab.join(part).is_symlink() {
                return Err(Error::Conflict(format!(
                    "{part} is a link, and Flab doesn't follow it out of your repository"
                )));
            }
            // Git says nothing of what that one ignores.
            if flab.join(part).join(".git").symlink_metadata().is_ok() {
                return Err(Error::Conflict(format!(
                    "{part} is a repository of its own, and Flab can't tell what of it is private. \
                     Give that one away yourself, after you read it"
                )));
            }
        }
        gathered.chosen.push(whole.clone());
        if kind == WORKSPACES {
            let file = format!("{whole}.yaml");
            let path = flab.join(&file);
            let about = fs::symlink_metadata(&path).map_err(at(&path))?;
            if !about.is_file() || about.len() > LARGEST_LICENCE as u64 {
                return Err(Error::Conflict(format!("{file} isn't a small file")));
            }
            let bytes = fs::read(&path).map_err(at(&path))?;
            gathered.files.insert(file, bytes);
            continue;
        }
        let ignored = repository.ignored(&whole)?;
        let folder = flab.join(&whole);
        let read = read_folder(&folder)?;
        for (path, what) in read.left {
            let path = format!("{whole}/{path}");
            gathered.left_out.push((path, format!("is {what}")));
        }
        // A repository of its own inside has a history that nobody looked at.
        let nested = |path: &str| {
            let mut above = Path::new(path).ancestors().skip(1);
            above.any(|one| {
                !one.as_os_str().is_empty()
                    && folder.join(one).join(".git").symlink_metadata().is_ok()
            })
        };
        for (path, bytes) in read.files {
            let full = format!("{whole}/{path}");
            let is_ignored = ignored.iter().any(|one| match one.strip_suffix('/') {
                Some(folder) => full == folder || full.starts_with(one),
                None => full == *one,
            });
            if is_ignored || nested(&path) {
                let why = match is_ignored {
                    true => "is ignored by Git",
                    false => "is in a repository of its own",
                };
                gathered.left_out.push((full, why.to_owned()));
                continue;
            }
            let about = fs::metadata(folder.join(&path));
            if about.is_ok_and(|about| about.permissions().mode() & 0o100 != 0) {
                gathered.runs.insert(full.clone());
            }
            gathered.files.insert(full, bytes);
        }
    }
    Ok(gathered)
}

fn read_licence(licence: &Licence) -> Result<Licence> {
    let name = licence.name.trim();
    let is_line = !name.is_empty() && name.len() <= 100 && !name.contains(char::is_control);
    let text = licence.text.as_ref();
    if !is_line || text.is_some_and(|text| text.len() > LARGEST_LICENCE) {
        return Err(Error::Invalid(
            "a licence has a name in one line, such as MIT, and at most 100 kB of text".to_owned(),
        ));
    }
    Ok(Licence {
        name: name.to_owned(),
        text: licence.text.clone(),
    })
}

/// Where the new folder goes. It has to be new or empty, and outside of what Flab keeps.
fn destination(flab: &Path, data: &Path, to: Option<&str>, gathered: &Gathered) -> Result<PathBuf> {
    let to = match to {
        Some(to) => PathBuf::from(to),
        None => {
            // By a tool, if there is one.
            let mut chosen = gathered.chosen.iter();
            let tool = chosen.find(|one| one.starts_with("tools/"));
            let first = tool.or_else(|| gathered.chosen.first());
            let first = first.and_then(|one| one.rsplit('/').next());
            let around = flab.parent().unwrap_or(flab);
            around.join(format!("{}-shared", first.unwrap_or("flab")))
        }
    };
    let refused = |why: &str| Err(Error::Conflict(format!("{}: {why}", to.display())));
    let (Some(parent), Some(name), true) = (to.parent(), to.file_name(), to.is_absolute()) else {
        return refused("write the full path of a new folder");
    };
    let Ok(parent) = parent.canonicalize() else {
        return refused("the folder around it isn't there");
    };
    let to_be = parent.join(name);
    let inside = |folder: &Path| {
        let folder = folder.canonicalize();
        folder.is_ok_and(|folder| to_be.starts_with(folder))
    };
    if inside(flab) || inside(data) {
        return refused("it can't be inside your Flab repository or Flab's data folder");
    }
    let is_free = match fs::symlink_metadata(&to_be) {
        Ok(about) => {
            about.is_dir() && fs::read_dir(&to_be).is_ok_and(|mut all| all.next().is_none())
        }
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };
    if !is_free {
        return refused(
            "something is there already, and Flab only writes into a new or empty folder",
        );
    }
    Ok(to_be)
}

fn write_all(folder: &Path, gathered: &Gathered) -> Result<()> {
    for (path, bytes) in &gathered.files {
        let file = folder.join(path);
        let around = file.parent().expect("it is in a folder");
        fs::create_dir_all(around).map_err(at(around))?;
        fs::write(&file, bytes).map_err(at(&file))?;
        if gathered.runs.contains(path) {
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).map_err(at(&file))?;
        }
    }
    Ok(())
}

/// Writes the folder under another name first, so that there is never a half of it.
fn make(
    sharing: &Sharing,
    to: &Path,
    gathered: &Gathered,
    author: &Author,
    message: &str,
) -> Result<ShareAnswer> {
    let new = sharing.half(to.parent().expect("it is in a folder"))?;
    write_all(&new.path, gathered)?;
    let commit = begin_shared(&new.path, &author.name, &author.email, message)?;
    let readable = fs::Permissions::from_mode(0o755);
    fs::set_permissions(&new.path, readable).map_err(at(&new.path))?;
    // Only an empty folder gives way.
    fs::rename(&new.path, to).map_err(at(to))?;
    let quoted = format!("'{}'", to.to_string_lossy().replace('\'', "'\\''"));
    Ok(ShareAnswer::Done {
        folder: to.to_owned(),
        commit,
        push: vec![
            format!("cd {quoted}"),
            "git remote add origin <address of a new, empty repository>".to_owned(),
            "git push -u origin main".to_owned(),
        ],
    })
}

/// The problems, with files from the new folder, and without a line that would repeat a secret.
fn careful(mut problems: Vec<Problem>, scratch: &Path, known: &Known) -> Vec<Problem> {
    for problem in &mut problems {
        let file = problem.file.strip_prefix(scratch).unwrap_or(&problem.file);
        // The build names a file behind `shared.`, the made-up name of the whole.
        let file = file.to_string_lossy();
        problem.file = file.strip_prefix("shared.").unwrap_or(&file).into();
        for text in [&mut problem.message, &mut problem.fix] {
            let one = BTreeMap::from([(String::new(), text.clone().into_bytes())]);
            if !private::search_files(&one, known).is_empty() {
                *text = "Look at this place. What is wrong isn't repeated here, because it has \
                         something private in it."
                    .to_owned();
            }
        }
    }
    problems
}

fn short_list(chosen: &[String]) -> String {
    let names = chosen.iter().filter_map(|one| one.rsplit('/').next());
    names.collect::<Vec<_>>().join(", ")
}

/// Another one for every other file, place to look at, author, licence or folder.
fn agreement(
    gathered: &Gathered,
    places: &[Place],
    author: &Author,
    licence: Option<&Licence>,
    to: &Path,
) -> String {
    let mut hash = Sha256::new();
    for (path, bytes) in &gathered.files {
        for part in [path.as_bytes(), bytes] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        hash.update([u8::from(gathered.runs.contains(path))]);
    }
    hash.update(json!([places, author, licence, to]).to_string());
    hex(&hash.finalize())
}

fn shown(files: &BTreeMap<String, Vec<u8>>) -> Vec<SharedFile> {
    let files = files.iter().map(|(path, bytes)| {
        let text = (bytes.len() <= LARGEST_SHOWN && !bytes.contains(&0))
            .then(|| String::from_utf8(bytes.clone()).ok())
            .flatten();
        SharedFile {
            path: path.clone(),
            size: bytes.len(),
            text,
        }
    });
    files.collect()
}

fn said(author: &Author, licence: Option<&Licence>, more: Vec<String>) -> Vec<String> {
    let mut says = vec![format!(
        "The one commit is by {} <{}>. Whoever gets the repository sees this e-mail address. \
         Choose another one for this commit if you don't want that.",
        author.name, author.email
    )];
    if licence.is_none() {
        says.push(
            "No licence is chosen. Without one, others may look, but in general may not copy or \
             change it."
                .to_owned(),
        );
    }
    says.push(
        "Flab only makes the folder. It sends nothing anywhere, and the history of your Flab \
         repository isn't in it."
            .to_owned(),
    );
    says.extend(more);
    says
}

/// What it is, from titles and rights, and where its parts come from.
fn readme(
    gathered: &Gathered,
    parts: &[AddedPart],
    licence: Option<&Licence>,
    to: &Path,
) -> String {
    let folder = to.file_name().unwrap_or_default().to_string_lossy();
    let titles: Vec<_> = parts.iter().map(|part| part.title.as_str()).collect();
    let mut text = format!("# {}\n\n", titles.join(", "));
    let _ = writeln!(
        text,
        "Made to be added to Flab: `flab add <address of this repository>`, or `flab add ./{folder}` \
         from a folder. Flab shows what it can do before it adds it."
    );
    for part in parts {
        let name = part.name.strip_prefix("shared.").unwrap_or(&part.name);
        let _ = writeln!(text, "\n## {}\n\nA {} (`{name}`).\n", part.title, part.kind);
        let lists = [
            ("Reads", &part.reads),
            ("Changes", &part.changes),
            ("Reaches", &part.reaches),
            ("Adds", &part.adds),
        ];
        for (title, list) in lists {
            for one in list {
                let _ = writeln!(text, "- {title}: {one}");
            }
        }
        for command in &part.commands {
            let _ = writeln!(text, "- Starts on your computer: `{}`", command.text);
        }
        for one in &part.says {
            let _ = writeln!(text, "- {one}");
        }
    }
    let workspaces: Vec<_> = gathered
        .chosen
        .iter()
        .filter_map(|one| one.strip_prefix("workspaces/"))
        .collect();
    if !workspaces.is_empty() {
        let _ = writeln!(
            text,
            "\n## Workspaces\n\n{} comes along with “Make it mine” (`flab extensions copy`).",
            workspaces.join(", ")
        );
    }
    let mut origins = Vec::new();
    for one in &gathered.chosen {
        let file = gathered.files.get(&format!("{one}/{TOOL_FILE}"));
        if let Some(from) = file.and_then(|bytes| copied_from(bytes)) {
            origins.push(format!("- {one}: copied from {from}"));
        }
    }
    if !origins.is_empty() {
        let _ = writeln!(text, "\n## Where it comes from\n\n{}", origins.join("\n"));
    }
    let licence = licence.map_or_else(
        || "The author chose none.".to_owned(),
        |licence| match licence.text {
            Some(_) => format!("{}, see `LICENSE`.", licence.name),
            None => format!("{}.", licence.name),
        },
    );
    let _ = writeln!(text, "\n## Licence\n\n{licence}");
    text
}
