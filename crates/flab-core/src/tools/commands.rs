//! The commands of tools: what a person allows, and running exactly that. See
//! `docs/decisions/0016-named-commands.md#you-allow-a-command-with-its-content`.
//!
//! What was allowed is in the data folder, in `approvals/<tool>.json`.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::time::{Duration, SystemTime};

use flab_factory::{Command, Tool, check_tool_name};
use flab_runner::asker::{Asker, Who};
use flab_runner::git;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use tokio::sync::mpsc::Sender;

use super::process::{self, End, Finished, Limits};
use super::{NEW, Tools, full_name, hex, is_added, is_off, lock, reference};
use crate::error::at;
use crate::interface::read_inside;
use crate::model::Ref;
use crate::{Error, Result, index, may_change};

/// The files of the commands, in the folder of a version.
const FILES: &str = "commands";
/// A folder that is older and that nobody holds was left behind by a crash.
const LEFT_BEHIND: Duration = Duration::from_secs(60 * 60);
/// Of what a command wrote about its failure.
const LONGEST_REASON: usize = 300;

/// What a tool gives a command, by name.
pub type Values = BTreeMap<String, String>;

/// What came of asking for a command.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Ran {
    /// Nothing ran. A person has to see this and allow it first.
    Asks {
        question: Question,
    },
    Done {
        output: String,
        errors: String,
    },
    /// It ended with another code than 0, or couldn't even start.
    Failed {
        reason: String,
        code: Option<i32>,
        output: String,
        errors: String,
    },
    /// Flab ended it at a limit.
    Stopped {
        reason: String,
        by: StoppedBy,
        output: String,
        errors: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StoppedBy {
    Time,
    Output,
}

/// What comes before running a command.
pub enum Prepared {
    /// A person has to see this and allow it first.
    Asks(Box<Question>),
    Ready(Ready),
}

/// A command that a person allowed, in the folder where it is about to run.
pub struct Ready {
    name: String,
    command: Command,
    words: Vec<String>,
    folder: TempDir,
    /// Says to every Flab that the folder is in use, however long the command takes.
    _held: File,
}

impl Ready {
    pub fn follows(&self) -> bool {
        self.command.follows
    }

    /// Dropping this ends the command.
    async fn run(self) -> Ran {
        self.run_and_hear(|_| {}).await
    }

    /// The same. `heard` gets everything that it has printed until then, each time that there is more.
    pub(super) async fn run_and_hear(self, heard: impl FnMut(&[u8])) -> Ran {
        let limits = Limits {
            time: Duration::from_secs(self.command.seconds),
            bytes: usize::try_from(self.command.megabytes).unwrap_or(usize::MAX) * 1_000_000,
        };
        let (folder, more) = (self.folder.path(), &self.command.environment);
        let finished = process::run(&self.words, folder, more, &limits, heard).await;
        result(&self.name, &self.command, finished)
    }

    /// Hands over what the command prints, and says how it ended if it does by itself. Dropping this
    /// ends the command. See `docs/decisions/0016-named-commands.md#a-command-that-follows`.
    pub async fn follow(self, to: Sender<Vec<u8>>) -> Ran {
        let (folder, more) = (self.folder.path(), &self.command.environment);
        let finished = process::stream(&self.words, folder, more, to).await;
        result(&self.name, &self.command, finished)
    }
}

/// Everything that a person has to know before allowing a command.
#[derive(Debug, Serialize)]
pub struct Question {
    /// Its name in `extension.yaml`.
    pub command: String,
    /// What it runs, on one line.
    pub text: String,
    /// The folder of the tool.
    pub folder: PathBuf,
    /// What the tool chooses each time.
    pub values: Vec<String>,
    /// The files of the tool that it uses, with their text.
    pub files: BTreeMap<String, String>,
    pub environment: Vec<String>,
    /// It has no limits, and ends when nobody looks at its output any more.
    pub follows: bool,
    pub seconds: u64,
    pub megabytes: u64,
    /// Stands for all of this. Allowing it names it, so nobody allows something they didn't see.
    /// What a connector does that a person has to know, a sentence each. A command of a tool has
    /// nothing here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub says: Vec<String>,
    /// The same for what is as usual, for who looks at the details.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// A connector in TypeScript, which runs locked in. Everything else is a program.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub code: bool,
    pub content: String,
    /// The difference to what was allowed before, as `git diff` shows it.
    pub changes: Option<String>,
}

/// What a person allowed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Approval {
    /// See [`Current::content`].
    pub(super) content: String,
    /// Where the tool was.
    folder: PathBuf,
    /// What it was, to show what changes later.
    shown: Shown,
    at: Timestamp,
    by: Asker,
}

/// A command as a person sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Shown {
    entry: String,
    files: BTreeMap<String, String>,
}

/// A command of the version of a tool that people see now.
pub(super) struct Current {
    folder: PathBuf,
    command: Command,
    files: BTreeMap<String, Vec<u8>>,
    /// Another text for everything that has to be allowed again.
    /// See [`Question::says`].
    pub(super) says: Vec<String>,
    /// See [`Question::also`].
    pub(super) also: Vec<String>,
    /// See [`Question::code`].
    pub(super) code: bool,
    pub(super) content: String,
}

impl Approval {
    pub(super) fn new(current: Current, by: Asker) -> Self {
        Self {
            shown: current.shown(),
            content: current.content,
            folder: current.folder,
            at: Timestamp::now(),
            by,
        }
    }
}

impl Current {
    fn shown(&self) -> Shown {
        let Command {
            environment,
            follows,
            seconds,
            megabytes,
            ..
        } = &self.command;
        let says = self.says.iter().chain(&self.also);
        let mut entry: String = says.map(|one| format!("{one}\n")).collect();
        entry += &format!("run: {}\n", self.command);
        if !environment.is_empty() {
            entry += &format!("environment: {}\n", environment.join(", "));
        }
        entry += &if *follows {
            "follows: true\n".to_owned()
        } else {
            format!("seconds: {seconds}\nmegabytes: {megabytes}\n")
        };
        let files = self.files.iter();
        let files = files.map(|(name, bytes)| (name.clone(), readable(bytes)));
        Shown {
            entry,
            files: files.collect(),
        }
    }
}

/// The text of a file, or what tells it apart from others if it isn't text.
pub(super) fn readable(bytes: &[u8]) -> String {
    match str::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => text.to_owned(),
        _ => format!(
            "This isn't text. It has {} bytes, with the SHA-256 {}.\n",
            bytes.len(),
            hex(&Sha256::digest(bytes))
        ),
    }
}

/// A value as the text that a command gets.
pub(crate) fn text_of(name: &str, value: &Value) -> Result<String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        _ => Err(Error::Invalid(format!(
            "the value of `{name}` should be a text or a number"
        ))),
    }
}

/// What each command runs, by its name.
pub(super) fn texts(tool: &Tool) -> BTreeMap<&str, String> {
    let commands = tool.commands.iter();
    commands
        .map(|(name, command)| (name.as_str(), command.to_string()))
        .collect()
}

/// The files that the commands of the tool in `folder` use, as they are named now.
pub(super) fn used_files(folder: &Path) -> Vec<PathBuf> {
    let tool = Tool::load(folder).ok();
    let commands = tool.into_iter().flat_map(|tool| tool.commands);
    let files = commands.flat_map(|(_, command)| command.files);
    files.map(PathBuf::from).collect()
}

/// Keeps the files that the commands use with the version that is being made in `version`.
pub(super) fn copy_files(tool: &Tool, folder: &Path, version: &Path) -> Result<()> {
    for file in tool.commands.iter().flat_map(|(_, command)| &command.files) {
        let bytes = read_inside(folder, file)
            .ok_or_else(|| Error::Failed(format!("{file} can't be read")))?;
        write_file(&version.join(FILES).join(file), &bytes, 0o700)?;
    }
    Ok(())
}

/// Every file can be started, so that a script also works if somebody forgot to say so.
pub(super) fn write_file(path: &Path, bytes: &[u8], mode: u32) -> Result<()> {
    let folder = path.parent().expect("it is in a folder");
    fs::create_dir_all(folder).map_err(at(folder))?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true).mode(mode);
    let written = options
        .open(path)
        .and_then(|mut file| file.write_all(bytes));
    written.map_err(at(path))
}

impl Tools {
    /// Runs a command that a tool names in its `extension.yaml`, and waits for its end. Dropping
    /// this ends the command.
    ///
    /// Everything that runs one goes through here, also an action of a tool. If the command
    /// isn't allowed as it is now, nothing runs, and the answer is the question for the person.
    ///
    /// `preview` is the version of a preview, which isn't saved yet.
    pub async fn run(
        &self,
        tool: &str,
        name: &str,
        values: &Values,
        preview: Option<&str>,
        by: &Asker,
    ) -> Result<Ran> {
        match self.prepare(tool, name, values, preview, by).await? {
            Prepared::Asks(question) => Ok(Ran::Asks {
                question: *question,
            }),
            Prepared::Ready(ready) if ready.follows() => Err(Error::Invalid(format!(
                "the command `{name}` follows its output, so ask for it piece by piece. In a tool, \
                 give `flab.run` an `onText`"
            ))),
            Prepared::Ready(ready) => Ok(ready.run().await),
        }
    }

    /// Everything that comes before a command runs: who asks, what it gets, and whether a person
    /// allowed it as it is now.
    pub async fn prepare(
        &self,
        tool: &str,
        name: &str,
        values: &Values,
        preview: Option<&str>,
        by: &Asker,
    ) -> Result<Prepared> {
        may_change(by)?;
        if let Who::Tool { claimed_name } = &by.who
            && *claimed_name != full_name(tool)
        {
            let message = "a tool can only run the commands in its own extension.yaml";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let (current, approval) = self.current_and_approval(tool, name, preview).await?;
        let words = current.command.fill(values);
        let words = words
            .map_err(|why| Error::Invalid(format!("the command `{name}` didn't run: {why}")))?;
        if !may_run(tool, &current, approval.as_ref()) {
            let question = self.question(name, &current, approval).await?;
            return Ok(Prepared::Asks(Box::new(question)));
        }

        let ready = self.ready(name, current, words).await?;
        Ok(Prepared::Ready(ready))
    }

    /// Only for a command that a person allowed as it is in `current`.
    pub(super) async fn ready(
        &self,
        name: &str,
        current: Current,
        words: Vec<String>,
    ) -> Result<Ready> {
        let Current { command, files, .. } = current;
        // From the content that was just compared, so a change of any file can't reach it any more.
        let (folder, held) = self
            .blocking(name, move |tools, _| tools.new_folder(&files))
            .await?;
        Ok(Ready {
            name: name.to_owned(),
            command,
            words,
            folder,
            _held: held,
        })
    }

    /// What a person has to see before this command can run. Nothing if they allowed it as it is now.
    pub(crate) async fn asks(&self, tool: &str, name: &str) -> Result<Option<Question>> {
        let (current, approval) = self.current_and_approval(tool, name, None).await?;
        if may_run(tool, &current, approval.as_ref()) {
            return Ok(None);
        }
        self.question(name, &current, approval).await.map(Some)
    }

    async fn current_and_approval(
        &self,
        tool: &str,
        name: &str,
        preview: Option<&str>,
    ) -> Result<(Current, Option<Approval>)> {
        let (name, preview) = (name.to_owned(), preview.map(str::to_owned));
        self.blocking(tool, move |tools, tool| {
            let current = tools.current(tool, &name, preview.as_deref())?;
            Ok((current, tools.approvals(tool).remove(&name)))
        })
        .await
    }

    /// Allows a command as it is now. `content` is from the [`Question`] that the person saw.
    pub async fn allow(
        &self,
        tool: &str,
        name: &str,
        content: &str,
        preview: Option<&str>,
        by: &Asker,
    ) -> Result<()> {
        if by.who != Who::Person {
            let message = "only a person can allow a command, on Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        not_one_by_one(tool)?;
        let (name, content, by) = (name.to_owned(), content.to_owned(), by.clone());
        let preview = preview.map(str::to_owned);
        self.blocking(tool, move |tools, tool| {
            let current = tools.current(tool, &name, preview.as_deref())?;
            if current.content != content {
                return Err(Error::Conflict(format!(
                    "the command `{name}` has changed since you saw it, so it isn't allowed"
                )));
            }
            let approval = Approval::new(current, by);
            tools.change_approvals(tool, ("tool.changed", &reference(tool)), |approvals| {
                approvals.insert(name, approval);
            })
        })
        .await
    }

    /// Takes back what a person allowed. A command that is running goes on.
    pub async fn withdraw(&self, tool: &str, name: &str, by: &Asker) -> Result<()> {
        may_change(by)?;
        not_one_by_one(tool)?;
        if check_tool_name(tool, Path::new("")).is_some() {
            return Err(Error::NotFound(format!("there is no tool {tool:?}")));
        }
        let name = name.to_owned();
        self.blocking(tool, move |tools, tool| {
            tools.change_approvals(tool, ("tool.changed", &reference(tool)), |approvals| {
                approvals.remove(&name);
            })
        })
        .await
    }

    /// Works with files where it doesn't hold up anything else.
    pub(super) async fn blocking<T: Send + 'static>(
        &self,
        tool: &str,
        work: impl FnOnce(&Self, &str) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (tools, tool) = (self.clone(), tool.to_owned());
        let done = tokio::task::spawn_blocking(move || work(&tools, &tool)).await;
        done.unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
    }

    /// Reads a command and its files from the last version of the tool that worked, which is the one
    /// that people see. Or else from a preview.
    fn current(&self, tool: &str, name: &str, preview: Option<&str>) -> Result<Current> {
        if let Some(version) = preview {
            not_one_by_one(tool)?;
            let gone = || Error::NotFound("this preview isn't there any more".to_owned());
            let place = self.version(tool, version).ok_or_else(gone)?;
            let about = super::about(&place).ok_or_else(gone)?;
            let folder = self.own_folder().0.ok_or_else(gone)?.join(tool);
            return self.named(tool, &place, folder, name, about);
        }
        if is_off(&self.off(), tool) {
            return Err(Error::Conflict(format!(
                "the tool {tool:?} is turned off on this computer"
            )));
        }
        let (found, _) = self.find()?;
        let found = found.into_iter().find(|found| found.name == tool);
        let folder = found.map(|found| found.folder).ok_or_else(|| {
            Error::NotFound(format!("the folder of the tool {tool:?} isn't there"))
        })?;
        let state = self.state(tool);
        let version = state.version.filter(|_| state.folder == folder);
        let built = version.and_then(|version| {
            let tool = self.built(tool, &version)?;
            Some((version, tool))
        });
        let (version, about) =
            built.ok_or_else(|| Error::Conflict(format!("the tool {tool:?} doesn't work yet")))?;
        let place = self.place_of(tool).join(version);
        let current = self.named(tool, &place, folder, name, about)?;
        if is_added(tool) && !self.is_what_was_agreed(name, &current) {
            // It is built again then, from the files that the person said yes to.
            fs::remove_dir_all(&place).map_err(at(&place))?;
            lock(&self.shared.seen).remove(tool);
            return Err(Error::Conflict(format!(
                "somebody changed what Flab built of {tool}, so `{name}` didn't run. Flab builds it \
                 again. Try it in a moment"
            )));
        }
        Ok(current)
    }

    /// Whether this command of somebody else's tool and its files are in the version that the person
    /// said yes to. Its own yes would compare the same for a tool of the person.
    fn is_what_was_agreed(&self, name: &str, current: &Current) -> bool {
        let Ok(tool) = Tool::load(&current.folder) else {
            return false;
        };
        let agreed = tool.commands.iter().find(|(known, _)| known == name);
        let is_command = agreed.is_some_and(|(_, command)| *command == current.command);
        // Last, so that this is also about what was just read.
        let files = self.agreed_files(&current.folder);
        let has = |files: BTreeMap<String, Vec<u8>>| {
            let mut used = current.files.iter();
            used.all(|(file, bytes)| files.get(file) == Some(bytes))
        };
        is_command && files.is_some_and(has)
    }

    /// One command of a version, whose folder is `place`.
    fn named(
        &self,
        tool: &str,
        place: &Path,
        folder: PathBuf,
        name: &str,
        about: Tool,
    ) -> Result<Current> {
        let command = about.commands.into_iter().find(|(known, _)| known == name);
        let (_, command) = command.ok_or_else(|| {
            Error::NotFound(format!(
                "the extension.yaml of {tool:?} names no command {name:?}"
            ))
        })?;
        read(place, folder, name, command)
    }

    /// The names of the commands that are allowed as they are now.
    pub(super) fn allowed(
        &self,
        found: &super::Found,
        version: Option<&str>,
        about: &Tool,
    ) -> Vec<String> {
        if is_added(&found.name) {
            let commands = about.commands.iter().filter(|_| version.is_some());
            return commands.map(|(name, _)| name.clone()).collect();
        }
        let approvals = self.approvals(&found.name);
        let commands = about.commands.iter().filter(|(name, command)| {
            let current = approvals
                .get(name)
                .zip(version)
                .and_then(|(approval, version)| {
                    let folder = found.folder.clone();
                    let place = self.version(&found.name, version)?;
                    let current = read(&place, folder, name, command.clone());
                    Some(current.ok()?.content == approval.content)
                });
            current == Some(true)
        });
        commands.map(|(name, _)| name.clone()).collect()
    }

    /// Without a file that can be read, nothing is allowed.
    pub(super) fn approvals(&self, tool: &str) -> BTreeMap<String, Approval> {
        let file = fs::read(self.approvals_file(tool)).ok();
        let approvals = file.and_then(|json| serde_json::from_slice(&json).ok());
        approvals.unwrap_or_default()
    }

    fn approvals_file(&self, tool: &str) -> PathBuf {
        let folder = self.shared.core.data().join("approvals");
        folder.join(format!("{tool}.json"))
    }

    /// `event` is what everybody hears if this changes something.
    pub(super) fn change_approvals(
        &self,
        tool: &str,
        event: (&str, &Ref),
        change: impl FnOnce(&mut BTreeMap<String, Approval>),
    ) -> Result<()> {
        // Only one process at a time does this.
        let mut index = self.shared.core.unsynced_index();
        let lock = index::write(&mut index.db)?;
        let mut approvals = self.approvals(tool);
        let before = approvals.clone();
        change(&mut approvals);
        if approvals == before {
            return Ok(());
        }
        let path = self.approvals_file(tool);
        let folder = path.parent().expect("it is in a folder");
        fs::create_dir_all(folder).map_err(at(folder))?;
        let new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        serde_json::to_writer_pretty(&new, &approvals)
            .map_err(|error| Error::Failed(error.to_string()))?;
        new.persist(&path).map_err(|error| at(&path)(error.error))?;
        index::announce(&lock, event.0, event.1)?;
        lock.commit()?;
        drop(index);
        self.shared.news.send_replace(());
        Ok(())
    }

    pub(super) async fn question(
        &self,
        name: &str,
        current: &Current,
        before: Option<Approval>,
    ) -> Result<Question> {
        let shown = current.shown();
        // In another folder it is another tool, and nothing was allowed there yet.
        let before = before.filter(|before| before.folder == current.folder);
        let changes = match before {
            Some(before) => Some(changes(&before.shown, &shown).await?),
            None => None,
        };
        let command = &current.command;
        Ok(Question {
            command: name.to_owned(),
            text: command.to_string(),
            folder: current.folder.clone(),
            values: command.values().into_iter().map(str::to_owned).collect(),
            files: shown.files,
            environment: command.environment.clone(),
            follows: command.follows,
            seconds: command.seconds,
            megabytes: command.megabytes,
            content: current.content.clone(),
            says: current.says.clone(),
            also: current.also.clone(),
            code: current.code,
            changes,
        })
    }

    /// Where a command starts, with only these files. It goes away with what is returned.
    pub(super) fn new_folder(&self, files: &BTreeMap<String, Vec<u8>>) -> Result<(TempDir, File)> {
        let place = self.shared.core.data().join("running");
        fs::create_dir_all(&place).map_err(at(&place))?;
        forget_what_was_left(&place);
        let folder = tempfile::Builder::new().prefix(NEW).tempdir_in(&place);
        let folder = folder.map_err(at(&place))?;
        let held = File::open(folder.path()).map_err(at(folder.path()))?;
        held.lock().map_err(at(folder.path()))?;
        for (name, bytes) in files {
            let path = folder.path().join(name);
            let parent = path.parent().unwrap_or(folder.path());
            fs::create_dir_all(parent).map_err(at(parent))?;
            write_file(&path, bytes, 0o700)?;
        }
        Ok((folder, held))
    }
}

/// Whether a person said yes to this command as it is now. For a tool of somebody else, that was one
/// yes for all of the extension, and [`Tools::current`] gives nothing else. See 0072.
fn may_run(tool: &str, current: &Current, approval: Option<&Approval>) -> bool {
    is_added(tool) || approval.is_some_and(|approval| approval.content == current.content)
}

fn not_one_by_one(tool: &str) -> Result<()> {
    if !is_added(tool) {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "one yes counts for all of {tool}. Remove the extension if you don't want its commands"
    )))
}

/// Reads the files of a command from the folder of a version.
fn read(place: &Path, folder: PathBuf, name: &str, command: Command) -> Result<Current> {
    let place = place.join(FILES);
    let mut files = BTreeMap::new();
    for file in &command.files {
        let path = place.join(file);
        files.insert(file.clone(), fs::read(&path).map_err(at(&path))?);
    }
    current_of(folder, name, command, files)
}

/// `name` tells it apart from every other command of the same folder.
pub(super) fn current_of(
    folder: PathBuf,
    name: &str,
    command: Command,
    files: BTreeMap<String, Vec<u8>>,
) -> Result<Current> {
    current_that_says(folder, name, command, files, Vec::new(), Vec::new())
}

/// The same for a connector that also says things, which have to be allowed with the rest.
pub(super) fn current_that_says(
    folder: PathBuf,
    name: &str,
    command: Command,
    files: BTreeMap<String, Vec<u8>>,
    says: Vec<String>,
    also: Vec<String>,
) -> Result<Current> {
    let entry = serde_json::to_vec(&command).map_err(|error| Error::Failed(error.to_string()))?;
    let mut hash = Sha256::new();
    // Each with its length, so that nothing can move from one part to the next.
    let mut add = |part: &[u8]| {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    };
    add(folder.as_os_str().as_encoded_bytes());
    add(name.as_bytes());
    add(&entry);
    for (file, bytes) in &files {
        add(file.as_bytes());
        add(bytes);
    }
    // Without any, it's the same as before there were such things, so nobody is asked again.
    for one in &says {
        add(b"says");
        add(one.as_bytes());
    }
    for one in &also {
        add(b"also");
        add(one.as_bytes());
    }
    Ok(Current {
        folder,
        command,
        files,
        says,
        also,
        code: false,
        content: hex(&hash.finalize()),
    })
}

fn forget_what_was_left(place: &Path) {
    for entry in fs::read_dir(place).into_iter().flatten().flatten() {
        let changed = entry.metadata().and_then(|about| about.modified());
        let is_old = changed.is_ok_and(|changed| changed < SystemTime::now() - LEFT_BEHIND);
        // One that is followed can be in use for days.
        let is_free = || File::open(entry.path()).is_ok_and(|folder| folder.try_lock().is_ok());
        if is_old && entry.file_name().to_string_lossy().starts_with(NEW) && is_free() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

/// The entry in `extension.yaml` and the files are compared apart, so that no file can take the
/// place of the entry.
async fn changes(before: &Shown, now: &Shown) -> Result<String> {
    let entry =
        |shown: &Shown| BTreeMap::from([("extension.yaml".to_owned(), shown.entry.clone())]);
    let mut changes = compare(&entry(before), &entry(now)).await?;
    changes += &compare(&before.files, &now.files).await?;
    Ok(changes)
}

pub(super) async fn compare(
    before: &BTreeMap<String, String>,
    now: &BTreeMap<String, String>,
) -> Result<String> {
    if before == now {
        return Ok(String::new());
    }
    let folder = tempfile::tempdir().map_err(|error| Error::Failed(error.to_string()))?;
    for (side, files) in [("a", before), ("b", now)] {
        let place = folder.path().join(side);
        fs::create_dir(&place).map_err(at(&place))?;
        for (name, text) in files {
            write_file(&place.join(name), text.as_bytes(), 0o600)?;
        }
    }
    Ok(git::compare(folder.path()).await?)
}

fn result(name: &str, command: &Command, finished: io::Result<Finished>) -> Ran {
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let Finished {
        end,
        output,
        errors,
    } = match finished {
        Ok(finished) => finished,
        Err(error) => {
            return Ran::Failed {
                reason: format!("Flab couldn’t start “{}”: {error}.", command.words[0]),
                code: None,
                output: String::new(),
                errors: String::new(),
            };
        }
    };
    let (output, errors) = (text(&output), text(&errors));
    let (reason, by) = match end {
        End::Exited(status) if status.success() => return Ran::Done { output, errors },
        End::Exited(status) => {
            return Ran::Failed {
                reason: why(name, status, &errors),
                code: status.code(),
                output,
                errors,
            };
        }
        End::Time => (
            format!(
                "“{name}” took longer than {} seconds, so Flab ended it.",
                command.seconds
            ),
            StoppedBy::Time,
        ),
        End::Output => (
            format!(
                "“{name}” printed more than {} MB, so Flab ended it.",
                command.megabytes
            ),
            StoppedBy::Output,
        ),
    };
    Ran::Stopped {
        reason,
        by,
        output,
        errors,
    }
}

/// The last line that a program writes usually says what went wrong.
fn why(name: &str, status: ExitStatus, errors: &str) -> String {
    let ended = match status.code() {
        Some(code) => format!("“{name}” ended with the code {code}"),
        None => format!("“{name}” was ended by something else"),
    };
    let last = errors.lines().rfind(|line| !line.trim().is_empty());
    match last {
        Some(line) => {
            let line: String = line.trim().chars().take(LONGEST_REASON).collect();
            format!("{ended}: {line}")
        }
        None => format!("{ended}."),
    }
}
