//! Setup: what Flab still needs from a person before it can work, and the changes that give it.
//! See `docs/decisions/0102-first-start-without-a-tour.md`.
//!
//! Only a person on Flab's page can do any of this. A change of a repository, of Git's settings or
//! of an engine's command is first a plan, which shows each file before and after, and it happens
//! only with the `agree` of exactly that plan. One value of `settings.json` is written in one step:
//! see [`values`]. In that file only the value that is set changes.

mod choose;
mod engines;
mod look;
mod product;
mod settings_file;
mod values;

use std::collections::BTreeMap;
use std::env;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use flab_factory::Factory;
use flab_runner::asker::{Asker, Who};
use flab_runner::git::elsewhere::{is_way_in, key_in};
use flab_runner::git::{Place, REASON, View, ask, in_a_new, in_the_persons_name, outside};
use flab_runner::harness;
use flab_runner::is_one_step;
use flab_runner::run::{RunResult, State};
use flab_runner::talk::{self, BeginsIn, What};
use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use crate::conversations::only_the_person;
use crate::definitions::{Settings, ToolMaker, checked_model, is_name};
use crate::desktop::{self, Menu, MenuState, Removed};
use crate::error::at;
use crate::repository::{Edits, File, Held, Repository, with_ending};
use crate::{Core, Error, Result};

/// How long an engine may take to open a session.
const ENGINE_LIMIT: Duration = Duration::from_secs(30);
const MOST_FOLDERS: usize = 40;
/// As many names of a folder are read to find those.
const MOST_ENTRIES: usize = 20_000;
/// How long reading them may take, and how many can do so at a time.
const LOOK_LIMIT: Duration = Duration::from_secs(3);
const MOST_LOOKS: usize = 4;
/// Where each engine's last try is kept.
const TRIED: &str = "engine-checks.json";
/// Held while that file is read and written.
static TRIES: Mutex<()> = Mutex::new(());
/// Held while `settings.json` is read and written.
static SETTINGS: Mutex<()> = Mutex::new(());
/// Whether the person closed "First steps".
const STEPS: &str = "first-steps-closed";
const README: &str =
    "# Flab\n\nProducts, factories and tools, as files. See Flab's documentation.\n";

pub use choose::FolderDialog;
pub use look::{Found, Suggested};
pub use values::{Name, NewSetting, ReadySettings, SettingChange, SettingValue};

pub use crate::tools::{ReadyConnection, ReadyConnector, ReadyProgram};

/// What Flab has, and what it still needs.
#[derive(Debug, Serialize)]
pub struct Ready {
    /// The Flab repository, if there is one.
    pub flab: Option<PathBuf>,
    /// Why the one in the settings can't be used.
    pub flab_problem: Option<String>,
    /// Where to make one.
    pub suggested_flab: PathBuf,
    pub git: GitName,
    pub engines: Vec<ReadyEngine>,
    pub products: Vec<ReadyProduct>,
    /// Engines that the factories ask for and that aren't here.
    pub missing_engines: Vec<String>,
    /// Each setting that the page has, as it is.
    pub settings: ReadySettings,
    /// The connections that there are.
    pub connections: Vec<ReadyConnection>,
    /// Everything that can be connected, also what has no connection yet.
    pub connectors: Vec<ReadyConnector>,
    /// Flab in the applications menu. Missing where there is no desktop with one.
    pub menu: Option<MenuState>,
    /// A folder dialog can open on this computer: see [`Core::folder_dialog`].
    pub choose_folder: bool,
    pub steps: Steps,
    /// Nothing is left to do.
    pub complete: bool,
}

#[derive(Debug, Serialize)]
pub struct GitName {
    pub name: Option<String>,
    pub email: Option<String>,
    /// The file of Git's settings that says the name. Missing if none does.
    pub name_from: Option<PathBuf>,
    pub email_from: Option<PathBuf>,
    /// Whether Git can make a commit.
    pub ok: bool,
}

#[derive(Debug, Serialize)]
pub struct ReadyEngine {
    pub name: String,
    /// To show in place of the name.
    pub title: String,
    /// Where the settings name no engine, the page begins with the one with the smallest number.
    /// Only those that Flab offers by itself have one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
    /// Where its documentation says how to change what it asks first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks_link: Option<&'static str>,
    pub command: Vec<String>,
    /// The program that it needs, by its name.
    pub program: Option<String>,
    /// Where that program is.
    pub path: Option<PathBuf>,
    /// The program that it needs, if that isn't on this computer.
    pub missing: Option<String>,
    /// How to get the missing one.
    pub install: Option<String>,
    /// `settings.json` says its command. Otherwise Flab found it or has it built in.
    pub in_file: bool,
    /// What it may do on this computer, in words.
    pub may: &'static str,
    /// The one of a new conversation.
    pub default: bool,
    /// What the last try said, if the command is still the same.
    pub tried: Option<Tried>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tried {
    command: Vec<String>,
    pub at: Timestamp,
    pub ok: bool,
    /// What it last said it uses unless somebody chooses another, also before a try that failed.
    pub model: Option<String>,
    /// The session that was opened to find out is deleted again.
    #[serde(default)]
    pub deleted: bool,
    /// Why it didn't answer, in one sentence.
    pub said: Option<String>,
    /// What Flab and the engine said then, without repeated lines.
    #[serde(default)]
    pub details: Option<String>,
    /// Whether somebody was signed in, for an engine that only says that on a press. It is asked
    /// after the try, so it is added later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_in: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ReadyProduct {
    pub name: String,
    /// As its file names it.
    pub repository: Option<String>,
    /// Where it is on this computer, if the settings say it and it's there.
    pub folder: Option<PathBuf>,
    /// The names of its checks.
    pub checks: Vec<String>,
    /// The same checks with their commands.
    pub check_commands: Vec<NewCheck>,
    /// The factory that runs on it unless another one is chosen.
    pub factory: Option<ReadyFactory>,
    /// How many automations Flab starts for it.
    pub automations: usize,
    /// How many that start elsewhere it names.
    pub elsewhere: usize,
    /// Its `product.yaml`.
    pub file: PathBuf,
    pub problem: Option<String>,
}

/// A factory at the commit that a product names.
#[derive(Clone, Debug, Serialize)]
pub struct ReadyFactory {
    pub name: String,
    pub commit: String,
}

/// What happened, for "First steps".
#[derive(Debug, Default, Serialize)]
pub struct Steps {
    /// A product is there, with its folder.
    pub product: bool,
    pub talked: bool,
    /// A run of a factory on a product succeeded.
    pub ran: bool,
    pub closed: bool,
}

/// What the person wants changed.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "what", rename_all = "snake_case", deny_unknown_fields)]
pub enum Wish {
    /// Make a Flab repository in this folder, or use the one that is there.
    Flab {
        folder: String,
    },
    GitName {
        name: String,
        email: String,
    },
    Product {
        folder: String,
        name: String,
        checks: Vec<NewCheck>,
    },
    /// Say where a repository of a product is.
    Locate {
        repository: String,
        folder: String,
    },
    /// Other checks or another default factory for a product that is there.
    ChangeProduct {
        product: String,
        /// All of its checks, as they should be. Left alone if this is missing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        checks: Option<Vec<NewCheck>>,
        /// The name of a factory, or `name@commit`. `null` takes the default away, and it is left
        /// alone if this is missing.
        #[serde(
            default,
            deserialize_with = "given",
            skip_serializing_if = "Option::is_none"
        )]
        factory: Option<Option<String>>,
    },
    /// The engine of new conversations.
    Engine {
        engine: String,
    },
    /// A factory that comes with Flab, for this product.
    FirstRun {
        product: String,
        engine: String,
        /// By default, the usual one of the engine. A factory names a model, so without either,
        /// one has to be said.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NewCheck {
    pub name: String,
    pub command: String,
}

/// Tells `null` from a field that is missing.
fn given<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<String>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Change {
    /// Nothing happened yet. A person has to see this and agree to it.
    Plan { plan: Plan },
    Done {
        /// The factory that a first run can use.
        #[serde(skip_serializing_if = "Option::is_none")]
        factory: Option<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct Plan {
    pub agree: String,
    /// What happens besides the files, in sentences.
    pub says: Vec<String>,
    pub files: Vec<PlanFile>,
}

#[derive(Debug, Serialize)]
pub struct PlanFile {
    /// The full path.
    pub path: PathBuf,
    pub diff: String,
}

/// What a folder is, for a product.
#[derive(Debug, Serialize)]
pub struct FolderLook {
    pub folder: PathBuf,
    /// A name for the product, from the folder's.
    pub name: String,
    /// What its file would name it: the address of its origin, or `local/` and the name.
    pub repository: String,
    /// The product that names this repository already.
    pub product: Option<String>,
    #[serde(flatten)]
    pub found: Found,
}

/// One file that a plan changes.
struct Change1 {
    path: PathBuf,
    before: Option<String>,
    after: String,
    how: How,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// Flab writes it as it was shown.
    Whole,
    /// It is made with the repository or the commit that it's in.
    WithGit,
}

impl Change1 {
    fn is_as_it_was(&self) -> Result<()> {
        if read_or_none(&self.path)? == self.before {
            return Ok(());
        }
        Err(Error::Conflict(format!(
            "{} changed meanwhile. Try again",
            self.path.display()
        )))
    }
}

/// What a wish does.
struct Planned {
    says: Vec<String>,
    files: Vec<Change1>,
    act: Act,
    factory: Option<String>,
}

enum Act {
    Nothing,
    MakeFlab(PathBuf),
    /// Commits in the Flab repository, and then `settings.json`.
    Commit {
        kind: Kind,
        folder: String,
        edits: Edits,
        message: String,
    },
    /// Only the files.
    Files,
    /// Only the files, while no Git command can change this one.
    Git(PathBuf),
}

#[derive(Clone, Copy)]
enum Kind {
    Products,
    Factories,
}

/// In as many conversations is looked for the mode that was chosen last.
const LOOKS_BACK: usize = 50;

/// See [`Core::begins_with`].
pub(crate) struct BeginsWith {
    pub engine: String,
    /// Missing for the usual one.
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// Fails for everybody but a person on Flab's page: this changes the person's own settings and makes
/// repositories.
fn only_a_person(by: &Asker) -> Result<()> {
    if by.who == Who::Person {
        return Ok(());
    }
    Err(Error::NotAllowed(
        "only you can get Flab ready, on Flab's page".to_owned(),
    ))
}

fn home() -> Result<PathBuf> {
    env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .ok_or_else(|| Error::Failed("there is no home folder, as `HOME` isn't set".to_owned()))
}

/// A full path, as typed. `~` is the home folder.
fn full(typed: &str) -> Result<PathBuf> {
    let typed = typed.trim();
    let path = if typed == "~" {
        home()?
    } else if let Some(rest) = typed.strip_prefix("~/") {
        home()?.join(rest)
    } else {
        PathBuf::from(typed)
    };
    if !path.is_absolute() {
        return Err(Error::Invalid(
            "write the full path, such as `/home/you/shop` or `~/shop`".to_owned(),
        ));
    }
    // Without a `/` at the end, so that the same folder is written the same way.
    Ok(path.components().collect())
}

/// A full path without `.` and `..`, worked out from its text alone.
fn as_text(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            // Above `/` there is nothing, and it stays.
            Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    plain
}

/// Says what to do when a write fails because there is no room.
fn no_room(error: io::Error, path: &Path) -> Error {
    use io::ErrorKind::{FileTooLarge, QuotaExceeded, StorageFull};
    if matches!(error.kind(), StorageFull | FileTooLarge | QuotaExceeded) {
        return Error::Failed(format!(
            "there is no room to write {}: {error}. Free some space and try again. The file is as \
             it was",
            path.display()
        ));
    }
    at(path)(error)
}

fn read_or_none(path: &Path) -> Result<Option<String>> {
    match fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes)
            .map(Some)
            .map_err(|_| Error::Invalid(format!("{} isn't text", path.display()))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(at(path)(error)),
    }
}

/// The file that a change of `path` is about: the one that a link leads to. Fails if Flab may not or
/// can't change it, so that nobody agrees to what won't happen.
fn changeable(path: &Path) -> Result<PathBuf> {
    let shown = path.display();
    let real = if path.is_symlink() {
        fs::canonicalize(path).map_err(|error| {
            Error::Invalid(format!(
                "{shown} is a link that leads to nothing, so it wasn't changed: {error}"
            ))
        })?
    } else {
        path.to_owned()
    };
    match fs::metadata(&real) {
        Ok(about) if !about.is_file() => {
            return Err(Error::Invalid(format!("{} isn't a file", real.display())));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(real),
        Err(error) => return Err(at(&real)(error)),
    }
    // Replacing it would work even then, and whoever closed it had a reason.
    OpenOptions::new()
        .append(true)
        .open(&real)
        .map_err(|error| {
            Error::Invalid(format!(
                "{} may not be written ({error}), so Flab leaves it as it is",
                real.display()
            ))
        })?;
    Ok(real)
}

/// Complete or not at all. A link stays a link, and its target changes.
fn write_whole(path: &Path, content: &[u8]) -> Result<()> {
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let folder = path.parent().expect("it is a file in a folder");
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(|e| no_room(e, &path))?;
    file.write_all(content)
        .and_then(|()| file.as_file().sync_data())
        .map_err(|e| no_room(e, &path))?;
    if let Ok(about) = fs::metadata(&path) {
        file.as_file()
            .set_permissions(about.permissions())
            .map_err(at(&path))?;
    }
    file.persist(&path).map_err(|e| no_room(e.error, &path))?;
    Ok(())
}

/// Git outside every repository, so that only the person's own settings count.
fn git(folder: &Path, arguments: &[&str]) -> Command {
    let mut command = outside(folder);
    command.args(arguments);
    command
}

/// What Git printed, or why it didn't, in its own words.
fn said(command: Command) -> std::result::Result<String, String> {
    let answer = ask(command, None).map_err(|error| error.to_string())?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_owned();
    if answer.code == Some(0) {
        return Ok(text(&answer.printed));
    }
    Err(text(&answer.said).trim_start().to_owned())
}

/// The repository around a folder, if there is one. It fails if there is one that Flab doesn't open,
/// such as one of somebody else.
fn repository(folder: &Path) -> Result<Option<View>> {
    let place = Place::of(folder)?;
    Ok(place.map(View::open).transpose()?)
}

fn has_commit(view: &View) -> bool {
    let mut parse = view.git();
    parse.args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
    said(parse).is_ok()
}

/// Whether a setting makes Git run a program while it reads, copies, commits or fetches. Hooks and
/// what watches the files aren't meant: nobody expects them of Flab.
fn names_a_program(name: &str, value: &str) -> bool {
    let (section, rest) = name.split_once('.').unwrap_or((name, ""));
    let key = rest.rsplit_once('.').map_or(rest, |(_, key)| key);
    match section {
        "filter" => matches!(key, "clean" | "smudge" | "process"),
        "diff" => matches!(key, "external" | "command" | "textconv"),
        "merge" => key == "driver",
        "core" => matches!(key, "sshcommand" | "gitproxy"),
        "credential" => key == "helper",
        // The only kind of address that is a program.
        "remote" if key == "url" => value.starts_with("ext::"),
        "remote" => matches!(key, "uploadpack" | "vcs"),
        _ => false,
    }
}

/// The programs that a folder's own settings of Git name, for a plan. A clone never brings any, but a
/// folder that somebody copied can.
fn programs_of(view: &View) -> Vec<String> {
    let all = view.place().settings().iter();
    let programs = all.filter(|(name, value)| names_a_program(name, value));
    let says = programs.map(|(name, value)| {
        let what = if name == "core.sshcommand" && key_in(value).is_some() {
            "Flab uses this key when it fetches from another computer"
        } else if is_way_in(name) {
            "Flab doesn’t run it, and signs in as your own settings say. If you need it, set it there, \
             with `git config --global`"
        } else {
            "Flab doesn’t run it"
        };
        format!("Git’s settings in this folder name a program. {what}: {name} = {value}")
    });
    says.collect()
}

fn identity() -> GitName {
    let root = Path::new("/");
    let get = |name| {
        let asked = ["config", "--show-origin", "-z", "--get", name];
        let Ok(printed) = said(git(root, &asked)) else {
            return (None, None);
        };
        // Where it's from, such as `file:/home/you/.gitconfig`, and then the value.
        let (origin, value) = printed.split_once('\0').unwrap_or_default();
        let value = value.trim_end_matches('\0');
        let file = origin.strip_prefix("file:").map(PathBuf::from);
        let file = file.filter(|_| !value.is_empty());
        ((!value.is_empty()).then(|| value.to_owned()), file)
    };
    let ok = ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"]
        .into_iter()
        .all(|who| {
            let mut ask = git(root, &["-c", "user.useConfigOnly=true", "var", who]);
            in_the_persons_name(&mut ask);
            said(ask).is_ok()
        });
    let ((name, name_from), (email, email_from)) = (get("user.name"), get("user.email"));
    GitName {
        name,
        email,
        name_from,
        email_from,
        ok,
    }
}

fn need_identity() -> Result<()> {
    if identity().ok {
        return Ok(());
    }
    Err(Error::Conflict(
        "Git doesn't know who you are, and a commit needs that. Say it first under “Git’s name \
         for you”"
            .to_owned(),
    ))
}

/// The file that `git config --global` changes.
fn global_config() -> Result<PathBuf> {
    if let Some(file) = env::var_os("GIT_CONFIG_GLOBAL") {
        let file = PathBuf::from(file);
        if !file.is_absolute() {
            return Err(Error::Invalid(
                "`GIT_CONFIG_GLOBAL` isn't a full path, so Flab can't tell which file Git reads"
                    .to_owned(),
            ));
        }
        return Ok(file);
    }
    let home = home()?;
    let own = home.join(".gitconfig");
    let other = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .unwrap_or_else(|| home.join(".config"))
        .join("git/config");
    Ok(if !own.exists() && !own.is_symlink() && other.exists() {
        other
    } else {
        own
    })
}

/// `git@host:path.git` and `https://user:token@host/path.git` are `host/path`.
fn address(url: &str) -> Option<String> {
    let url = url.trim();
    let (host, path) = if let Some((_, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/')?;
        let host = authority.rsplit('@').next()?;
        (host.split(':').next()?, path)
    } else {
        let (host, path) = url.split_once(':')?;
        (host.rsplit('@').next()?, path)
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_./~".contains(c);
    let fine = !host.is_empty()
        && !path.is_empty()
        && host.chars().all(is_plain)
        && path.chars().all(is_plain);
    fine.then(|| format!("{host}/{path}"))
}

fn origin(view: &View) -> Option<String> {
    let url = view.place().settings().get("remote.origin.url");
    url.and_then(address)
}

fn product_name(folder: &Path) -> String {
    let name = folder.file_name().and_then(|name| name.to_str());
    let name: String = name
        .unwrap_or("product")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let name = name.trim_matches('-');
    if name.is_empty() {
        "product".to_owned()
    } else {
        name.to_owned()
    }
}

/// A folder of work: one that Git keeps, with at least one commit.
fn folder_to_open(typed: &str) -> Result<(PathBuf, View)> {
    let folder = full(typed)?;
    let shown = folder.display();
    if !folder.is_dir() {
        return Err(Error::Invalid(format!("there is no folder {shown}")));
    }
    // As a run will find it.
    let Some(place) = Place::of(&folder)? else {
        return Err(Error::Invalid(format!(
            "{shown} isn't kept by Git, and Flab works from commits. In it, run `git init`, `git \
             add -A` and `git commit -m Start`, then choose it again"
        )));
    };
    let view = View::open(place)?;
    if !has_commit(&view) {
        return Err(Error::Invalid(format!(
            "{shown} has no commit yet. In it, run `git add -A` and `git commit -m Start`, then \
             choose it again"
        )));
    }
    Ok((folder, view))
}

/// The starter factory, with the checks of this product.
fn starter(name: &str, checks: &[String], engine: &str, model: &str) -> [(String, String); 2] {
    let next = if checks.is_empty() {
        "next: ship".to_owned()
    } else {
        format!(
            "checks: [{}], next: {{ passed: ship, failed: build }}",
            checks.join(", ")
        )
    };
    let factory = format!(
        "# The first factory, which came with Flab. Change it as you like.\nname: {name}\nlimits: \
         {{ visits: 3 }}\nstart: build\nstages:\n  build: {{ worker: builder, {next} }}\n  ship: \
         {{ ask: Accept this change?, next: {{ accept: done, reject: build }} }}\n"
    );
    let quoted = |text: &str| Value::from(text).to_string();
    let worker = format!(
        "---\nengine: {}\nmodel: {}\n---\nImplement the work item. Keep the change small, and add \
         a test that fails without it if the project has tests.\n",
        quoted(engine),
        quoted(model)
    );
    [
        ("factory.yaml".to_owned(), factory),
        ("workers/builder.md".to_owned(), worker),
    ]
}

fn product_file(name: &str, repository: &str, checks: &[NewCheck]) -> Result<String> {
    let quoted = |text: &str| Value::from(text).to_string();
    let mut file = format!("name: {name}\nrepositories: [{}]\n", quoted(repository));
    if !checks.is_empty() {
        file.push_str("checks:\n");
        for check in checks {
            file.push_str(&format!("  {}: {}\n", check.name, quoted(&check.command)));
        }
    }
    // As Flab will read it.
    product::load(&file)?;
    Ok(file)
}

/// What `read` finds, if it does so in time. A folder on a server that is gone can hold up a thread
/// for as long as it likes, so only a few of them wait, and nobody waits for them.
async fn in_time<T: Send + 'static>(
    gate: &Arc<Semaphore>,
    limit: Duration,
    read: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let found = async {
        let pass = gate.clone().acquire_owned().await.ok()?;
        let read = move || {
            let _pass = pass;
            read()
        };
        tokio::task::spawn_blocking(read).await.ok()
    };
    tokio::time::timeout(limit, found).await.ok().flatten()
}

/// The folders whose paths begin like this, from the first `most` that are in the folder.
fn folders(typed: &str, most: usize) -> Vec<String> {
    let typed = typed.trim();
    let (parent, begins) = match typed.rsplit_once('/') {
        Some((parent, begins)) => (format!("{parent}/"), begins),
        None if typed.is_empty() || typed == "~" => ("~/".to_owned(), ""),
        None => return Vec::new(),
    };
    let Ok(entries) = full(&parent).and_then(|it| fs::read_dir(&it).map_err(at(&it))) else {
        return Vec::new();
    };
    let mut names: Vec<_> = entries
        .take(most)
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().into_string().ok()?;
            let hidden = name.starts_with('.') && !begins.starts_with('.');
            // A field has one line, so such a name would become another one in it.
            let odd = name.chars().any(char::is_control);
            if hidden || odd || !name.starts_with(begins) {
                return None;
            }
            // Only a link has to be followed to know what it is.
            let kind = entry.file_type().ok()?;
            let is_folder = kind.is_dir() || kind.is_symlink() && entry.path().is_dir();
            is_folder.then_some(name)
        })
        .collect();
    names.sort();
    names.truncate(MOST_FOLDERS);
    // As it was typed, so that a browser still offers them.
    names
        .into_iter()
        .map(|name| format!("{parent}{name}"))
        .collect()
}

impl Core {
    fn settings_path(&self) -> PathBuf {
        self.data().join("settings.json")
    }

    /// What Flab has and needs, for the person's page.
    pub fn ready(&self, by: &Asker) -> Result<Ready> {
        only_a_person(by)?;
        let settings = self.settings()?;
        let mut flab_problem = None;
        let flab = settings.flab_folder().filter(|flab| {
            let problem = if !flab.is_dir() {
                Some(format!("there is no folder {}", flab.display()))
            } else {
                match repository(flab) {
                    Err(error) => Some(error.to_string()),
                    Ok(Some(view)) if has_commit(&view) => None,
                    Ok(_) => Some(format!(
                        "{} isn't a Git repository with a commit",
                        flab.display()
                    )),
                }
            };
            let fine = problem.is_none();
            flab_problem = problem;
            fine
        });
        let tried = self.tried()?;
        let default = self.begins_with(&settings)?.engine;
        let own = read_or_none(&self.settings_path())?;
        let own = own.and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let built_in = harness::built_in();
        let engine = |name: &str, command: &[String]| ReadyEngine {
            name: name.to_owned(),
            title: harness::title_of(name),
            rank: built_in
                .iter()
                .find(|one| one.name == name)
                .map(|one| one.rank),
            asks_link: harness::by_command(command).asks_link(),
            command: command.to_vec(),
            program: engines::program(command),
            path: engines::path(command),
            missing: harness::by_command(command).missing(),
            install: engines::install(command),
            in_file: own
                .as_ref()
                .is_some_and(|own| own["engines"].get(name).is_some()),
            may: harness::by_command(command).may_do(),
            default: name == default,
            tried: tried
                .get(name)
                .filter(|tried| tried.command == command)
                .cloned(),
        };
        let mut engines: Vec<_> = settings
            .engines
            .iter()
            .map(|(name, command)| engine(name, command))
            .collect();
        // Those that Flab offers only while they are there.
        for one in &built_in {
            let Some(installed) = one.only_installed else {
                continue;
            };
            if settings.engines.contains_key(one.name) {
                continue;
            }
            let command = one.words();
            // Flab didn't find one, whatever a later look says.
            engines.push(ReadyEngine {
                missing: Some(installed.program.to_owned()),
                install: engines::install(&command)
                    .or_else(|| Some("It was found now: start Flab again to use it.".to_owned())),
                path: None,
                ..engine(one.name, &command)
            });
        }
        let products = if flab.is_some() {
            self.ready_products(&settings)?
        } else {
            Vec::new()
        };
        let missing_engines = flab
            .as_deref()
            .map(|flab| missing_engines(flab, &settings))
            .unwrap_or_default();
        let git = identity();
        // Each of these holds the index until the end of its own statement.
        let talked = !self.index()?.conversations()?.is_empty();
        let runs = self.index()?.runs(None, None)?;
        let steps = Steps {
            product: products.iter().any(|product| product.folder.is_some()),
            talked,
            ran: runs.iter().any(|run| {
                run.tool.is_none()
                    && run.product.is_some()
                    && matches!(
                        run.state,
                        State::Finished {
                            result: RunResult::Succeeded,
                            ..
                        }
                    )
            }),
            closed: self.data().join(STEPS).exists(),
        };
        // The engine of new conversations is the one that has to be there.
        let answers = engines.iter().any(|engine| {
            engine.default
                && engine.missing.is_none()
                && (steps.talked || engine.tried.as_ref().is_some_and(|tried| tried.ok))
        });
        let complete = flab.is_some()
            && git.ok
            && steps.product
            && products.iter().all(|product| product.folder.is_some())
            && missing_engines.is_empty()
            && answers;
        Ok(Ready {
            flab,
            flab_problem,
            suggested_flab: home()?.join("flab"),
            git,
            engines,
            products,
            missing_engines,
            settings: self.ready_settings()?,
            // Those of the tools, which add them.
            connections: Vec::new(),
            connectors: Vec::new(),
            menu: desktop::has_desktop()
                .then(|| Menu::here()?.state())
                .and_then(Result::ok),
            choose_folder: choose::can_choose(),
            steps,
            complete,
        })
    }

    fn ready_products(&self, settings: &Settings) -> Result<Vec<ReadyProduct>> {
        let mut all = Vec::new();
        let flab = settings.flab_folder().unwrap_or_default();
        for name in settings.products()? {
            let file = flab.join("products").join(&name).join("product.yaml");
            let product = match settings.product(&name) {
                Ok(product) => product,
                Err(error) => {
                    all.push(ReadyProduct {
                        name,
                        repository: None,
                        folder: None,
                        checks: Vec::new(),
                        check_commands: Vec::new(),
                        factory: None,
                        automations: 0,
                        elsewhere: 0,
                        file,
                        problem: Some(error.to_string()),
                    });
                    continue;
                }
            };
            let checks: Vec<_> = product.checks.iter().map(|c| c.name.clone()).collect();
            let commands = product.checks.iter().map(|check| NewCheck {
                name: check.name.clone(),
                command: check.command.clone(),
            });
            let commands: Vec<_> = commands.collect();
            let factory = product.factory.as_ref().map(|version| ReadyFactory {
                name: version.factory.clone(),
                commit: version.commit.clone(),
            });
            for repository in &product.repositories {
                let known = settings.folder_of(repository);
                let there = known.filter(|folder| folder.is_dir());
                all.push(ReadyProduct {
                    name: name.clone(),
                    repository: Some(repository.clone()),
                    folder: there.map(Path::to_owned),
                    checks: checks.clone(),
                    check_commands: commands.clone(),
                    factory: factory.clone(),
                    automations: product.automations.len(),
                    elsewhere: product.elsewhere.len(),
                    file: file.clone(),
                    problem: known
                        .filter(|folder| !folder.is_dir())
                        .map(|folder| format!("there is no folder {}", folder.display())),
                });
            }
        }
        Ok(all)
    }

    /// The folders whose paths begin like this, for the field of a path. Only their names are read.
    pub async fn folders(&self, typed: String, by: &Asker) -> Result<Vec<String>> {
        only_a_person(by)?;
        static GATE: LazyLock<Arc<Semaphore>> =
            LazyLock::new(|| Arc::new(Semaphore::new(MOST_LOOKS)));
        let found = in_time(&GATE, LOOK_LIMIT, move || folders(&typed, MOST_ENTRIES)).await;
        Ok(found.unwrap_or_default())
    }

    /// The product that has this folder or one above it, written also with `~`, `.`, `..` or a `/`
    /// at the end. The nearest one counts. Nothing else about the disk is told.
    ///
    /// Without `resolve` the folder is only compared as text, and nothing at it is touched: an
    /// address names it, anybody can write an address, and even to look where a path leads can reach
    /// another computer. With `resolve`, which is for a path that a person typed or sent with a
    /// press, its symbolic links are followed.
    pub async fn product_at(
        &self,
        folder: String,
        resolve: bool,
        by: &Asker,
    ) -> Result<Option<String>> {
        only_a_person(by)?;
        static GATE: LazyLock<Arc<Semaphore>> =
            LazyLock::new(|| Arc::new(Semaphore::new(MOST_LOOKS)));
        let settings = self.settings()?;
        let mut known = Vec::new();
        // Without a Flab repository there is no product.
        for name in settings.products().unwrap_or_default() {
            let Ok(product) = settings.product(&name) else {
                continue;
            };
            let folders = product.repositories.iter();
            let folders = folders.filter_map(|repository| settings.folder_of(repository));
            known.extend(folders.map(|folder| (name.clone(), folder.to_owned())));
        }
        let found = in_time(&GATE, LOOK_LIMIT, move || {
            let given = full(&folder).ok()?;
            let given = if resolve {
                fs::canonicalize(given).ok()?
            } else {
                as_text(&given)
            };
            // The products' folders are the person's own. So where they lead may be looked at, and
            // a text can name them as the settings write them or as that.
            let known = known.into_iter().flat_map(|(name, folder)| {
                let written = (!resolve).then(|| as_text(&folder));
                let folders = [written, fs::canonicalize(folder).ok()]
                    .into_iter()
                    .flatten();
                folders.map(move |folder| (name.clone(), folder))
            });
            let known: Vec<_> = known.collect();
            // The folder itself, or else the nearest one above it.
            given.ancestors().find_map(|above| {
                let found = known.iter().find(|(_, folder)| folder == above);
                found.map(|(name, _)| name.clone())
            })
        });
        Ok(found.await.flatten())
    }

    /// The folder that stands for this one in the desktop app, which has a window for each. All folders
    /// of a product have the same, so the same product never gets two windows. Without a product it is
    /// the repository that the folder is in. `folder` has no links in it.
    pub fn folder_of_window(&self, folder: &Path) -> Result<PathBuf> {
        let settings = self.settings()?;
        let mut best: Option<(usize, PathBuf)> = None;
        for name in settings.products().unwrap_or_default() {
            let Ok(product) = settings.product(&name) else {
                continue;
            };
            let folders = product.repositories.iter();
            let folders = folders.filter_map(|one| fs::canonicalize(settings.folder_of(one)?).ok());
            let folders: Vec<_> = folders.collect();
            let around = folders.iter().filter(|one| folder.starts_with(one));
            let Some(depth) = around.map(|one| one.components().count()).max() else {
                continue;
            };
            if best.as_ref().is_none_or(|(before, _)| depth > *before) {
                best = folders.into_iter().next().map(|first| (depth, first));
            }
        }
        if let Some((_, folder)) = best {
            return Ok(folder);
        }
        // Somebody who keeps their home folder in Git doesn't mean all of it.
        let home = home().and_then(|home| fs::canonicalize(&home).map_err(at(&home)));
        let home = home.ok();
        let around = folder
            .ancestors()
            .take_while(|one| Some(*one) != home.as_deref());
        let repository = around.into_iter().find(|one| one.join(".git").exists());
        Ok(repository.unwrap_or(folder).to_owned())
    }

    /// What a folder that was chosen for a product is. Nothing from it runs.
    pub fn look_into(&self, folder: &str, by: &Asker) -> Result<FolderLook> {
        only_a_person(by)?;
        let (folder, view) = folder_to_open(folder)?;
        let name = product_name(&folder);
        let repository = origin(&view).unwrap_or_else(|| format!("local/{name}"));
        let product = self.product_with(&self.settings()?, &repository)?;
        Ok(FolderLook {
            found: look::look(&folder),
            folder,
            name,
            repository,
            product,
        })
    }

    fn product_with(&self, settings: &Settings, repository: &str) -> Result<Option<String>> {
        if settings.flab_folder().is_none() {
            return Ok(None);
        }
        Ok(settings.products()?.into_iter().find(|name| {
            settings
                .product(name)
                .is_ok_and(|product| product.repositories.iter().any(|one| one == repository))
        }))
    }

    /// Does what a person wishes if `agree` is that of the plan for it. Otherwise answers with the
    /// plan, and nothing changes.
    pub async fn get_ready(&self, wish: Wish, agree: Option<&str>, by: &Asker) -> Result<Change> {
        only_a_person(by)?;
        let core = self.clone();
        let asked = wish.clone();
        let planned = tokio::task::spawn_blocking(move || core.plan(&asked))
            .await
            .map_err(|error| Error::Failed(error.to_string()))??;
        let factory = planned.factory.clone();
        if planned.files.is_empty() && matches!(planned.act, Act::Nothing) {
            return Ok(Change::Done { factory });
        }
        let mut hash = Sha256::new();
        let mut add = |part: &[u8]| {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        };
        add(serde_json::to_string(&wish).expect("it is JSON").as_bytes());
        // As with a folder that became something else meanwhile.
        add(serde_json::to_string(&planned.says)
            .expect("it is JSON")
            .as_bytes());
        for file in &planned.files {
            add(file.path.as_os_str().as_encoded_bytes());
            add(&[u8::from(file.before.is_some())]);
            add(file.before.as_deref().unwrap_or_default().as_bytes());
            add(file.after.as_bytes());
        }
        let wanted: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if agree != Some(wanted.as_str()) {
            let mut files = Vec::new();
            for file in &planned.files {
                files.push(PlanFile {
                    path: file.path.clone(),
                    diff: difference(file).await?,
                });
            }
            let plan = Plan {
                agree: wanted,
                says: planned.says,
                files,
            };
            return Ok(Change::Plan { plan });
        }
        let core = self.clone();
        tokio::task::spawn_blocking(move || core.do_planned(planned))
            .await
            .map_err(|error| Error::Failed(error.to_string()))??;
        Ok(Change::Done { factory })
    }

    fn plan(&self, wish: &Wish) -> Result<Planned> {
        let settings = self.settings()?;
        let mut planned = Planned {
            says: Vec::new(),
            files: Vec::new(),
            act: Act::Files,
            factory: None,
        };
        match wish {
            Wish::Flab { folder } => self.plan_flab(&mut planned, folder)?,
            Wish::GitName { name, email } => plan_git(&mut planned, name, email)?,
            Wish::Product {
                folder,
                name,
                checks,
            } => self.plan_product(&mut planned, &settings, folder, name, checks)?,
            Wish::Locate { repository, folder } => {
                let (folder, view) = folder_to_open(folder)?;
                planned.says.extend(programs_of(&view));
                let found = origin(&view);
                if let Some(found) = found.as_ref().filter(|found| *found != repository) {
                    planned.says.push(format!(
                        "Note: this folder's origin is {found}, and the product names \
                         {repository}."
                    ));
                }
                self.set_setting(
                    &mut planned,
                    &["repositories", repository],
                    &path_value(&folder)?,
                )?;
            }
            Wish::ChangeProduct {
                product,
                checks,
                factory,
            } => {
                let factory = factory.as_ref().map(Option::as_deref);
                let checks = checks.as_deref();
                self.plan_change_product(&mut planned, &settings, product, checks, factory)?;
            }
            Wish::Engine { engine } => {
                let Some(command) = settings.engines.get(engine) else {
                    return Err(Error::Invalid(format!("there is no engine `{engine}`")));
                };
                planned
                    .says
                    .push(harness::by_command(command).may_do().to_owned());
                let before = self.engine_for(&settings, &settings.conversation)?;
                self.set_setting(&mut planned, &["conversation", "engine"], &json!(engine))?;
                // A model in there was written for the engine before.
                if before != *engine && settings.conversation.model.is_some() {
                    self.take_setting(&mut planned, &["conversation", "model"])?;
                }
            }
            Wish::FirstRun {
                product,
                engine,
                model,
            } => {
                let model = model.as_deref();
                self.plan_first_run(&mut planned, &settings, product, engine, model)?;
            }
        }
        planned
            .files
            .retain(|file| file.before.as_deref() != Some(&file.after));
        if planned.files.is_empty() && matches!(planned.act, Act::Files) {
            planned.act = Act::Nothing;
        }
        Ok(planned)
    }

    /// Adds `settings.json` with this value to the plan.
    fn set_setting(&self, planned: &mut Planned, path: &[&str], value: &Value) -> Result<()> {
        self.plan_settings(planned, |text| settings_file::set(text, path, value))
    }

    /// Adds `settings.json` without this value to the plan.
    fn take_setting(&self, planned: &mut Planned, path: &[&str]) -> Result<()> {
        self.plan_settings(planned, |text| settings_file::remove(text, path))
    }

    /// Adds a change of `settings.json` to the plan, after the ones that it has.
    fn plan_settings(
        &self,
        planned: &mut Planned,
        change: impl FnOnce(&str) -> Result<String>,
    ) -> Result<()> {
        let file = changeable(&self.settings_path())?;
        let at_last = planned.files.iter().position(|one| one.path == file);
        let (before, now) = match at_last {
            Some(at) => {
                let change = planned.files.remove(at);
                (change.before, change.after)
            }
            None => {
                let before = read_or_none(&file)?;
                let now = before.clone().unwrap_or_default();
                (before, now)
            }
        };
        planned.files.push(Change1 {
            after: change(&now)?,
            before,
            path: file,
            how: How::Whole,
        });
        Ok(())
    }

    fn plan_flab(&self, planned: &mut Planned, typed: &str) -> Result<()> {
        let folder = full(typed)?;
        let shown = folder.display().to_string();
        if folder.exists() && !folder.is_dir() {
            return Err(Error::Invalid(format!(
                "{shown} is a file. Choose a folder"
            )));
        }
        let is_empty =
            !folder.exists() || fs::read_dir(&folder).map_err(at(&folder))?.next().is_none();
        let view = match folder.is_dir() {
            true => repository(&folder)?,
            false => None,
        };
        if let Some(view) = &view {
            planned.says.extend(programs_of(view));
        }
        if view.as_ref().is_some_and(has_commit) {
            let has_flab = [
                "products",
                "factories",
                "tools",
                "connections",
                "workspaces",
            ]
            .iter()
            .any(|one| folder.join(one).is_dir());
            planned.says.push(if has_flab {
                format!("Flab uses the Flab repository in {shown}. Nothing in it changes.")
            } else {
                format!(
                    "Flab uses {shown} as your Flab repository. It has no products or factories yet."
                )
            });
        } else {
            let unfinished = view.is_some()
                && fs::read_dir(&folder).map_err(at(&folder))?.all(|entry| {
                    entry.is_ok_and(|entry| {
                        let name = entry.file_name();
                        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
                        // What was made before something failed, and nothing of the person's.
                        name == ".git"
                            || name == "README.md"
                                && is_file
                                && fs::read(entry.path()).is_ok_and(|it| it == README.as_bytes())
                    })
                });
            if !is_empty && !unfinished {
                return Err(Error::Invalid(format!(
                    "{shown} has files and isn't a Git repository with a commit. Choose an empty \
                     folder or a new one, or a Flab repository that you have"
                )));
            }
            need_identity()?;
            planned.says.push(format!(
                "Flab makes a Git repository in {shown}, with one commit in your name."
            ));
            planned.files.push(Change1 {
                path: folder.join("README.md"),
                before: read_or_none(&folder.join("README.md"))?,
                after: README.to_owned(),
                how: How::WithGit,
            });
            planned.act = Act::MakeFlab(folder.clone());
        }
        self.set_setting(planned, &["flab_repository"], &path_value(&folder)?)
    }

    fn plan_product(
        &self,
        planned: &mut Planned,
        settings: &Settings,
        folder: &str,
        name: &str,
        checks: &[NewCheck],
    ) -> Result<()> {
        let (folder, view) = folder_to_open(folder)?;
        planned.says.extend(programs_of(&view));
        let flab = settings.flab_folder().ok_or_else(|| {
            Error::Conflict("Flab has no Flab repository yet. Make or choose one first".to_owned())
        })?;
        let repository =
            origin(&view).unwrap_or_else(|| format!("local/{}", product_name(&folder)));
        self.set_setting(
            planned,
            &["repositories", &repository],
            &path_value(&folder)?,
        )?;
        if let Some(known) = self.product_with(settings, &repository)? {
            planned.says.push(format!(
                "Your Flab repository has the product `{known}` with this repository already, so \
                 only where it is on this computer is written down."
            ));
            return Ok(());
        }
        if !is_name(name) {
            return Err(Error::Invalid(
                "a name of a product has letters, digits, `-` and `_`".to_owned(),
            ));
        }
        if flab.join("products").join(name).exists() {
            return Err(Error::Conflict(format!(
                "there is a product `{name}` already. Choose another name"
            )));
        }
        need_identity()?;
        let file = product_file(name, &repository, checks)?;
        let message = format!("Add the product {name}");
        planned.says.push(format!(
            "Flab makes one commit in your Flab repository {}: “{message}”. Nothing from {} runs.",
            flab.display(),
            folder.display()
        ));
        planned.files.insert(
            0,
            Change1 {
                path: flab.join("products").join(name).join("product.yaml"),
                before: None,
                after: file.clone(),
                how: How::WithGit,
            },
        );
        planned.act = Act::Commit {
            kind: Kind::Products,
            folder: name.to_owned(),
            edits: Edits::from([(
                "product.yaml".to_owned(),
                Some(File {
                    bytes: file.into_bytes(),
                    runs: false,
                }),
            )]),
            message,
        };
        Ok(())
    }

    fn plan_first_run(
        &self,
        planned: &mut Planned,
        settings: &Settings,
        product: &str,
        engine: &str,
        model: Option<&str>,
    ) -> Result<()> {
        let product = settings.product(product)?;
        settings.repository_of(&product)?;
        if !settings.engines.contains_key(engine) {
            return Err(Error::Invalid(format!("there is no engine `{engine}`")));
        }
        let given = model.map(str::trim).filter(|model| !model.is_empty());
        let usual = || settings.model_for(engine, &settings.conversation);
        let Some(model) = given.map(str::to_owned).or_else(usual) else {
            return Err(Error::Invalid(
                "say which model the engine should use".to_owned(),
            ));
        };
        let model = &checked_model(&model)?;
        let flab = settings
            .flab_folder()
            .expect("the product was read from it");
        let checks: Vec<_> = product.checks.iter().map(|c| c.name.clone()).collect();
        let commands = product.checks.iter().map(|check| &check.command);
        let commands: Vec<_> = commands.map(|command| format!("`{command}`")).collect();
        // One of this name that does the same is used as it is, whatever its model.
        let same_stages = |name: &str| {
            let folder = flab.join("factories").join(name);
            let wanted = &starter(name, &checks, engine, model)[0].1;
            read_or_none(&folder.join("factory.yaml"))
                .is_ok_and(|text| text.as_ref() == Some(wanted))
        };
        let exists = |name: &str| flab.join("factories").join(name).exists();
        let mut name = "first".to_owned();
        if exists(&name) && !same_stages(&name) {
            name = format!("first-{}", product.name);
        }
        planned.factory = Some(name.clone());
        planned.act = Act::Nothing;
        if exists(&name) && same_stages(&name) {
            return Ok(());
        }
        if exists(&name) {
            return Err(Error::Conflict(format!(
                "there is a factory `{name}` already, which does something else. Start a run with \
                 it under Runs, or rename it"
            )));
        }
        need_identity()?;
        let mut edits = Edits::new();
        for (file, text) in starter(&name, &checks, engine, model) {
            planned.files.push(Change1 {
                path: flab.join("factories").join(&name).join(&file),
                before: None,
                after: text.clone(),
                how: How::WithGit,
            });
            let bytes = text.into_bytes();
            edits.insert(file, Some(File { bytes, runs: false }));
        }
        let message = format!("Add the factory {name}");
        planned.says.push(format!(
            "A factory says how work gets done: an agent makes the change, {}, and you accept it. \
             Flab makes one commit in your Flab repository {}: “{message}”.",
            if checks.is_empty() {
                "there are no checks".to_owned()
            } else {
                format!("the checks {} run", commands.join(" and "))
            },
            flab.display()
        ));
        planned.act = Act::Commit {
            kind: Kind::Factories,
            folder: name,
            edits,
            message,
        };
        Ok(())
    }

    fn do_planned(&self, planned: Planned) -> Result<()> {
        let _one = SETTINGS.lock().unwrap_or_else(PoisonError::into_inner);
        // Before anything happens, so that a commit isn't left without its settings.
        for file in &planned.files {
            file.is_as_it_was()?;
        }
        let mut _held = None;
        match planned.act {
            Act::Nothing | Act::Files => {}
            Act::Git(file) => _held = Some(hold_config(&file)?),
            Act::MakeFlab(folder) => make_flab(&folder)?,
            Act::Commit {
                kind,
                folder,
                edits,
                message,
            } => {
                let flab = self.settings()?.flab_folder().ok_or_else(|| {
                    Error::Conflict("the Flab repository isn't known any more".to_owned())
                })?;
                let repository = match kind {
                    Kind::Products => Repository::open_products(&flab)?,
                    Kind::Factories => Repository::open_factories(&flab)?,
                };
                repository.check()?;
                let held = repository.hold()?;
                let now = repository.now(&folder)?;
                repository.check_edits(&folder, &now, &edits)?;
                let keep = format!("Keep what was changed by hand in {folder}");
                repository.change(&held, &folder, &now, &edits, [&keep, &message])?;
            }
        }
        for file in planned.files.iter().filter(|it| it.how == How::Whole) {
            // What somebody wrote meanwhile isn't written over.
            file.is_as_it_was()?;
            write_whole(&file.path, file.after.as_bytes())?;
        }
        Ok(())
    }

    /// The engine that `chosen` comes to: the one that it names, or else the first one if it names
    /// a model, which was written for it, or else the usual one.
    pub(crate) fn engine_for(&self, settings: &Settings, chosen: &ToolMaker) -> Result<String> {
        match (&chosen.engine, &chosen.model) {
            (Some(engine), _) => Ok(engine.clone()),
            (None, Some(_)) => Ok(harness::first_engine().to_owned()),
            (None, None) => self.usual_engine(settings),
        }
    }

    /// What a new conversation begins with: what the settings name, or else what the one had that
    /// the person began last, or else the usual engine with what it takes by itself. The mode is
    /// one of each engine, see [`Core::chosen_last`].
    pub(crate) fn begins_with(&self, settings: &Settings) -> Result<BeginsWith> {
        let chosen = &settings.conversation;
        let last = self.begun_last(settings)?;
        let engine = match &last {
            Some(last) if chosen.engine.is_none() && chosen.model.is_none() => last.engine.clone(),
            _ => self.engine_for(settings, chosen)?,
        };
        let last = last.filter(|last| last.engine == engine);
        let (model, effort) = last.map_or((None, None), |last| (last.model, last.effort));
        let (model, effort) = match settings.model_for(&engine, chosen) {
            // A level is one of a model.
            Some(usual) => (None, effort.filter(|_| model.is_none_or(|it| it == usual))),
            None => (model, effort),
        };
        Ok(BeginsWith {
            engine,
            model,
            effort,
        })
    }

    /// What the person chose for the conversation that they began last, of those whose engine is
    /// still there. One that makes a tool or a workspace has an engine of its own.
    fn begun_last(&self, settings: &Settings) -> Result<Option<BeginsWith>> {
        let all = self.index()?.conversations()?;
        let last = all.into_iter().find_map(|one| {
            let by_person = one
                .started_by
                .as_ref()
                .is_some_and(|by| by.who == Who::Person);
            let is_usual = one.automation.is_none() && one.makes.is_none();
            let engine = one.engine?;
            let command = settings.engines.get(&engine)?;
            let is_there = harness::by_command(command).missing().is_none();
            // A message that can't go may wait because of its model.
            (by_person && is_usual && one.workspace.is_none() && is_there).then_some((
                one.reference.id,
                engine,
                one.held.is_some(),
            ))
        });
        let Some((id, engine, is_held)) = last else {
            return Ok(None);
        };
        // What can't be read has only said its engine.
        let more = self.conversation(&id).ok().and_then(|one| one.more);
        let more = more.filter(|_| !is_held);
        let (model, effort) = more.map_or((None, None), |it| (it.chosen_model, it.chosen_effort));
        Ok(Some(BeginsWith {
            engine,
            model,
            effort,
        }))
    }

    /// The mode that the person chose last in a conversation with this engine that they began, for
    /// the next one. Only what they chose themselves counts, and never a change of the engine or a
    /// mode that is one step of a task, such as planning. A conversation that began with what was
    /// chosen before hands that on, so that it still counts once the other one is gone.
    pub(crate) fn chosen_last(&self, engine: &str) -> Result<Option<String>> {
        let all = self.index()?.conversations()?;
        let of_person = all.into_iter().filter(|one| {
            let by = one.started_by.as_ref();
            by.is_some_and(|by| by.who == Who::Person)
                && one.automation.is_none()
                && one.makes.is_none()
                && one.workspace.is_none()
                && one.engine.as_deref() == Some(engine)
        });
        let mut last: Option<(Timestamp, String)> = None;
        // The choice that is the latest can be in a conversation that began long before the others.
        for one in of_person.take(LOOKS_BACK) {
            let Ok(dir) = self.conversation_folder(&one.reference.id) else {
                continue;
            };
            let Ok(about) = talk::Conversation::load(&dir) else {
                continue;
            };
            // What it began with, which is the one before it unless the person chose another. One
            // that went on aside got its first mode from the other one.
            let chosen = about.engine.mode.filter(|_| about.from.is_none());
            let before = match about.engine.begins {
                Some(BeginsIn::Last { mode }) => Some(mode),
                Some(BeginsIn::Usual {}) | None => None,
            };
            let first = chosen.filter(|mode| !is_one_step(mode)).or(before);
            let lines = talk::said(&dir).unwrap_or_default().into_iter();
            let later = lines.filter_map(|said| match said.what {
                What::Mode { mode }
                    if said
                        .by
                        .as_ref()
                        .is_some_and(|by| only_the_person(by).is_ok()) =>
                {
                    (!is_one_step(&mode)).then_some((said.at, mode))
                }
                _ => None,
            });
            for (at, mode) in first.map(|mode| (about.at, mode)).into_iter().chain(later) {
                if last.as_ref().is_none_or(|(latest, _)| *latest <= at) {
                    last = Some((at, mode));
                }
            }
        }
        Ok(last.map(|(_, mode)| mode))
    }

    /// The engine where the settings name none: a built-in one that is there and answered its last
    /// check, or else one that is there, or else the first one. Of several, the smaller rank wins.
    pub(crate) fn usual_engine(&self, settings: &Settings) -> Result<String> {
        let tried = self.tried()?;
        let there: Vec<_> = harness::built_in()
            .into_iter()
            .filter_map(|one| Some((one.name, settings.engines.get(one.name)?)))
            .filter(|(_, command)| harness::by_command(command).missing().is_none())
            .collect();
        let answered = there.iter().find(|(name, command)| {
            tried
                .get(*name)
                .is_some_and(|tried| tried.ok && tried.command == **command)
        });
        let usual = answered.or(there.first()).map(|&(name, _)| name);
        Ok(usual.unwrap_or_else(harness::first_engine).to_owned())
    }

    fn tried(&self) -> Result<BTreeMap<String, Tried>> {
        let file = self.data().join(TRIED);
        let text = read_or_none(&file)?;
        // Only Flab writes it, and a broken one is only a try that nobody remembers.
        Ok(text
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    /// An empty folder of Flab's for an engine that is started, and gone when dropped. In Flab's
    /// data: an engine also reads settings in the folders above, and in the one for temporary files,
    /// those can be anybody's.
    pub(crate) fn empty_folder(&self) -> Result<tempfile::TempDir> {
        let folder = tempfile::Builder::new()
            .prefix("engine-check-")
            .tempdir_in(self.data());
        folder.map_err(at(self.data()))
    }

    /// What the last try found about the sign-in of this engine, and when, if it still has this
    /// command.
    pub(crate) fn kept_sign_in(
        &self,
        name: &str,
        command: &[String],
    ) -> Result<Option<(bool, Timestamp)>> {
        let tried = self.tried()?.remove(name);
        let tried = tried.filter(|tried| tried.command == command);
        Ok(tried.and_then(|tried| Some((tried.signed_in?, tried.at))))
    }

    fn keep_tried(&self, all: &BTreeMap<String, Tried>) -> Result<()> {
        let text = serde_json::to_vec(all).expect("it is valid JSON");
        write_whole(&self.data().join(TRIED), &text)
    }

    /// Asks who is signed in, if the engine only says that on a press. The question goes on after
    /// this returns, because it may hang, and the result of the try must not wait for it.
    fn ask_sign_in(&self, name: &str, tried: &Tried) {
        // Without a folder for it, the sign-in stays unknown.
        let Ok(folder) = self.empty_folder() else {
            return;
        };
        let command = &tried.command;
        let Some(asked) = harness::by_command(command).sign_in_on_press(folder.path()) else {
            return;
        };
        let (core, name, at) = (self.clone(), name.to_owned(), tried.at);
        tokio::spawn(async move {
            let signed_in = asked.await;
            drop(folder);
            if let Some(signed_in) = signed_in {
                // One that can't be written stays unknown.
                let _ = core.keep_sign_in(&name, at, signed_in);
            }
        });
    }

    /// Adds what was found about the sign-in to the try of this time, unless a newer one took its
    /// place.
    fn keep_sign_in(&self, name: &str, at: Timestamp, signed_in: bool) -> Result<()> {
        let _one = TRIES.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.tried()?;
        let Some(tried) = all.get_mut(name).filter(|tried| tried.at == at) else {
            return Ok(());
        };
        tried.signed_in = Some(signed_in);
        self.keep_tried(&all)
    }

    /// Starts an engine, has it open a session, and ends it. Nothing is asked of a model. An engine
    /// that only says on a press whether somebody is signed in is asked that afterwards.
    pub async fn try_engine(&self, name: &str, by: &Asker) -> Result<Tried> {
        only_a_person(by)?;
        let command = self.settings()?.engines.remove(name);
        let command =
            command.ok_or_else(|| Error::NotFound(format!("there is no engine `{name}`")))?;
        let _one = self.start_asking(name)?;
        let folder = self.empty_folder()?;
        let keeps = Some(self.data());
        let answer = flab_runner::try_engine(&command, folder.path(), ENGINE_LIMIT, keeps).await?;
        // Several can be tried at the same time.
        let _one = TRIES.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.tried()?;
        let tried = match answer {
            Ok(answered) => Tried {
                command,
                at: Timestamp::now(),
                ok: true,
                model: answered.model,
                deleted: answered.deleted,
                said: None,
                details: None,
                signed_in: None,
            },
            Err(unanswered) => Tried {
                said: Some(engines::reason(&command, &unanswered)),
                details: Some(unanswered.details),
                // What it last said it uses is still the best guess.
                model: all
                    .get(name)
                    .filter(|before| before.command == command)
                    .and_then(|before| before.model.clone()),
                command,
                at: Timestamp::now(),
                ok: false,
                deleted: false,
                signed_in: None,
            },
        };
        all.insert(name.to_owned(), tried.clone());
        self.keep_tried(&all)?;
        // Nothing is asked of one that didn't answer, so nothing is kept about it.
        if tried.ok {
            self.ask_sign_in(name, &tried);
        }
        Ok(tried)
    }

    /// Adds Flab to the applications menu, or takes it out. The two files are Flab's own and say
    /// nothing that a request chose, so this is one step.
    pub fn set_menu(&self, add: bool, by: &Asker) -> Result<Removed> {
        only_a_person(by)?;
        let menu = Menu::here()?;
        if add {
            menu.add()?;
            return Ok(Removed::default());
        }
        menu.remove()
    }

    /// The person doesn't want to see "First steps" again.
    pub fn close_first_steps(&self, by: &Asker) -> Result<()> {
        only_a_person(by)?;
        write_whole(&self.data().join(STEPS), b"")
    }
}

fn path_value(folder: &Path) -> Result<Value> {
    let text = folder.to_str();
    let text = text.ok_or_else(|| Error::Invalid("the path isn't text".to_owned()))?;
    Ok(json!(text))
}

fn plan_git(planned: &mut Planned, name: &str, email: &str) -> Result<()> {
    let (name, email) = (name.trim(), email.trim());
    let is_line = |text: &str| !text.is_empty() && !text.chars().any(char::is_control);
    if !is_line(name) || !is_line(email) {
        return Err(Error::Invalid("write a name and an address".to_owned()));
    }
    let file = changeable(&global_config()?)?;
    let before = read_or_none(&file)?;
    let folder = tempfile::tempdir().map_err(at(&env::temp_dir()))?;
    let copy = folder.path().join("config");
    fs::write(&copy, before.as_deref().unwrap_or_default()).map_err(|e| no_room(e, &copy))?;
    for (key, value) in [("user.name", name), ("user.email", email)] {
        let mut command = git(folder.path(), &["config", "--file"]);
        // A file can have several of one name, and the last one counts.
        command.arg(&copy).args(["--replace-all", key, value]);
        said(command).map_err(|error| Error::Failed(format!("git: {error}")))?;
    }
    planned.says.push(
        "Flab writes this into Git’s own settings, and it counts for every repository on this \
         computer."
            .into(),
    );
    planned.files.push(Change1 {
        path: file.clone(),
        before,
        after: read_or_none(&copy)?.unwrap_or_default(),
        how: How::Whole,
    });
    planned.act = Act::Git(file);
    Ok(())
}

/// Keeps every Git command from changing this file of settings, as they keep each other from it.
fn hold_config(file: &Path) -> Result<Held> {
    Held::at(with_ending(file, ".lock"), |lock| {
        format!(
            "another Git command is changing {}. Try again. If there is none, one that crashed has \
             left {} behind, and you can remove it",
            file.display(),
            lock.display()
        )
    })
}

/// The folder, made if it isn't there, as a Git repository with one commit.
fn make_flab(folder: &Path) -> Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|e| no_room(e, folder))?;
    let run = |mut command: Command, arguments: &[&str]| {
        command.args(arguments);
        said(command).map_err(|error| {
            Error::Failed(format!(
                "Git couldn't make the repository in {}: {error}",
                folder.display()
            ))
        })
    };
    if fs::symlink_metadata(folder.join(".git")).is_err() {
        run(
            in_a_new(folder),
            &["init", "--quiet", "--initial-branch=main"],
        )?;
    }
    write_whole(&folder.join("README.md"), README.as_bytes())?;
    let view = View::of(folder)?;
    view.check_for_writing("HEAD")?;
    run(view.git(), &["update-index", "--add", "--", "README.md"])?;
    let tree = run(view.git(), &["write-tree"])?;
    let mut commit = view.git();
    in_the_persons_name(&mut commit);
    let message = "Start a Flab repository";
    let commit = run(
        commit,
        &["commit-tree", "--no-gpg-sign", "-m", message, &tree],
    )?;
    // Nothing for the old one means that there is none yet.
    run(
        view.git(),
        &["update-ref", "-m", REASON, "HEAD", &commit, ""],
    )?;
    Ok(view.place().still()?)
}

async fn difference(file: &Change1) -> Result<String> {
    let name = file.path.file_name().unwrap_or_default();
    let folder = tempfile::tempdir().map_err(at(&env::temp_dir()))?;
    for (side, text) in [("a", file.before.as_ref()), ("b", Some(&file.after))] {
        let place = folder.path().join(side);
        fs::create_dir(&place).map_err(at(&place))?;
        if let Some(text) = text {
            let path = place.join(name);
            fs::write(&path, text).map_err(|e| no_room(e, &path))?;
        }
    }
    Ok(flab_runner::git::compare(folder.path()).await?)
}

/// The engines that workers of the factories name, and that aren't on this computer.
fn missing_engines(flab: &Path, settings: &Settings) -> Vec<String> {
    let mut names = Vec::new();
    let factories = fs::read_dir(flab.join("factories")).into_iter().flatten();
    for folder in factories.filter_map(|entry| entry.ok()) {
        let Ok(factory) = Factory::load(&folder.path()) else {
            continue;
        };
        for worker in factory.workers.values() {
            let command = settings.engines.get(&worker.engine);
            let is_there =
                command.is_some_and(|command| harness::by_command(command).missing().is_none());
            if !is_there && !names.contains(&worker.engine) {
                names.push(worker.engine.clone());
            }
        }
    }
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_folder_has_an_end_and_odd_names_are_left_out() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["one", "two", "th\nree", ".four"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        fs::write(folder.path().join("file"), "").unwrap();
        std::os::unix::fs::symlink("two", folder.path().join("link")).unwrap();
        std::os::unix::fs::symlink("file", folder.path().join("to-file")).unwrap();
        let typed = format!("{}/", folder.path().display());
        let names = ["link", "one", "two"].map(|name| format!("{typed}{name}"));
        assert_eq!(folders(&typed, 100), names);
        assert!(folders(&typed, 2).len() <= 2);
        assert_eq!(
            folders(&format!("{typed}.f"), 100),
            [format!("{typed}.four")]
        );
    }

    #[tokio::test]
    async fn a_folder_that_never_answers_holds_up_nothing() {
        let gate = Arc::new(Semaphore::new(1));
        let (go, wait) = std::sync::mpsc::channel::<()>();
        let short = Duration::from_millis(50);
        let stuck = in_time(&gate, short, move || wait.recv().is_ok()).await;
        assert_eq!(stuck, None);
        // No other thread waits like that one.
        assert_eq!(in_time(&gate, short, || true).await, None);
        go.send(()).unwrap();
        let limit = Duration::from_secs(20);
        assert_eq!(in_time(&gate, limit, || true).await, Some(true));
    }

    #[test]
    fn an_origin_becomes_an_address_without_secrets() {
        for (url, wanted) in [
            ("git@github.com:acme/shop.git", "github.com/acme/shop"),
            (
                "https://ana:secret@example.com:8443/acme/shop.git",
                "example.com/acme/shop",
            ),
            ("ssh://git@example.com/acme/shop/", "example.com/acme/shop"),
        ] {
            assert_eq!(address(url).as_deref(), Some(wanted), "{url}");
        }
        for odd in ["/srv/git/shop", "../shop", "https://example.com"] {
            assert_eq!(address(odd), None, "{odd}");
        }
    }

    #[test]
    fn a_sign_in_is_added_to_the_try_that_asked_and_to_no_newer_one() {
        let folder = tempfile::tempdir().unwrap();
        let core = Core::open(&folder.path().join("data"), vec!["true".into()]).unwrap();
        let [older, newer] = [1, 2].map(|second| Timestamp::from_second(second).unwrap());
        let tried = Tried {
            command: vec!["opencode".to_owned(), "acp".to_owned()],
            at: newer,
            ok: true,
            model: None,
            deleted: true,
            said: None,
            details: None,
            signed_in: None,
        };
        let all = BTreeMap::from([("mine".to_owned(), tried)]);
        core.keep_tried(&all).unwrap();
        let kept = || core.tried().unwrap()["mine"].signed_in;

        core.keep_sign_in("mine", older, true).unwrap();
        assert_eq!(kept(), None);
        core.keep_sign_in("another", newer, true).unwrap();
        assert_eq!(core.tried().unwrap().len(), 1);
        core.keep_sign_in("mine", newer, true).unwrap();
        assert_eq!(kept(), Some(true));
    }
}
