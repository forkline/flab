//! The commands of tools: what a person allows, and running that. See
//! `docs/decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands`.
//!
//! What was allowed is in the data folder: in `approvals/<tool>.json`, and for the tools that a
//! conversation or a run makes, in `approvals/made-in/<id>.json`.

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
use crate::{Core, Error, Result, index, may_change};

/// The files of the commands, in the folder of a version.
const FILES: &str = "commands";
/// In the folder of a preview: the id of the conversation or the run that made it.
const MADE_IN: &str = "made-in";
const TYPED: &str = "typed";
/// The entry that stands for all commands. No command can be called like that.
const ALL: &str = "*";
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
        question: Box<Question>,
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
    /// The other commands of the tool, on one line each. The yes is for them too.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    /// What the yes is for. Missing for a connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub counts_for: Option<CountsFor>,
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
    /// Stands for all of this. Allowing it names it, so nobody allows something they didn't see.
    pub content: String,
    /// The difference to what was allowed before, as `git diff` shows it.
    pub changes: Option<String>,
}

/// How far a yes to a command of a tool goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CountsFor {
    /// All commands of the tool, also after a change.
    Tool,
    /// All commands of the tools that this conversation makes, or this run, until they are kept.
    Making,
}

/// What a person allowed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Approval {
    /// See [`Current::content`].
    pub(crate) content: String,
    /// For a connection, what it can get at. The yes holds as long as this is the same. See
    /// `reach` in `connections.rs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) reach: Option<String>,
    /// Where the tool was.
    pub(super) folder: PathBuf,
    /// What it was, to show what changes later.
    shown: Shown,
    at: Timestamp,
    by: Asker,
}

/// A command as a person sees it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Shown {
    entry: String,
    files: BTreeMap<String, String>,
}

/// A command of the version of a tool that people see now.
pub(super) struct Current {
    folder: PathBuf,
    command: Command,
    files: BTreeMap<String, Vec<u8>>,
    /// See [`Question::says`].
    pub(super) says: Vec<String>,
    /// See [`Question::also`].
    pub(super) also: Vec<String>,
    /// See [`Question::code`].
    pub(super) code: bool,
    /// Another text for everything that has to be allowed again.
    pub(super) content: String,
    /// See [`Question::others`].
    others: Vec<String>,
    /// The conversation or the run that made this, for a preview of what an agent made.
    made_in: Option<String>,
}

impl Approval {
    /// For what isn't a command of a tool, such as what prepares a copy: a yes to this text, in
    /// this folder.
    pub(crate) fn of_text(folder: PathBuf, content: String, by: Asker) -> Self {
        Self {
            content,
            ..Self::of_all(folder, by)
        }
    }

    /// For all commands of the tool in this folder, now and later, or for its links to a server.
    pub(super) fn of_all(folder: PathBuf, by: Asker) -> Self {
        Self {
            content: String::new(),
            reach: None,
            folder,
            shown: Shown::default(),
            at: Timestamp::now(),
            by,
        }
    }

    pub(super) fn new(current: Current, by: Asker) -> Self {
        Self {
            shown: current.shown(),
            content: current.content,
            reach: None,
            folder: current.folder,
            at: Timestamp::now(),
            by,
        }
    }
}

impl Current {
    /// Stands for all that the question of a tool shows: this command, and the others that the yes is
    /// for too.
    fn asked(&self) -> String {
        let seen = serde_json::json!([self.content, self.others]);
        hex(&Sha256::digest(seen.to_string()))
    }

    fn counts_for(&self) -> CountsFor {
        match self.made_in {
            Some(_) => CountsFor::Making,
            None => CountsFor::Tool,
        }
    }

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
            Prepared::Asks(question) => Ok(Ran::Asks { question }),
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
        let (current, may_run) = self.current_and_yes(tool, name, preview).await?;
        let words = current.command.fill(values);
        let words = words
            .map_err(|why| Error::Invalid(format!("the command `{name}` didn't run: {why}")))?;
        if !may_run {
            let question = self.question_of_tool(name, &current).await?;
            return Ok(Prepared::Asks(Box::new(question)));
        }

        let ready = self.ready(name, current, words).await?;
        Ok(Prepared::Ready(ready))
    }

    /// Only for a command that may run.
    pub(super) async fn ready(
        &self,
        name: &str,
        current: Current,
        words: Vec<String>,
    ) -> Result<Ready> {
        let Current { command, files, .. } = current;
        // From the content that was just read, so a change of any file can't reach it any more.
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

    /// What a person has to see before this command can run. Nothing if they allowed it.
    pub(crate) async fn asks(&self, tool: &str, name: &str) -> Result<Option<Question>> {
        let (current, may_run) = self.current_and_yes(tool, name, None).await?;
        if may_run {
            return Ok(None);
        }
        self.question_of_tool(name, &current).await.map(Some)
    }

    async fn question_of_tool(&self, name: &str, current: &Current) -> Result<Question> {
        let question = self.question(name, current, None).await?;
        Ok(Question {
            others: current.others.clone(),
            content: current.asked(),
            counts_for: Some(current.counts_for()),
            ..question
        })
    }

    /// The command, and whether a person said yes to it.
    async fn current_and_yes(
        &self,
        tool: &str,
        name: &str,
        preview: Option<&str>,
    ) -> Result<(Current, bool)> {
        let (name, preview) = (name.to_owned(), preview.map(str::to_owned));
        self.blocking(tool, move |tools, tool| {
            let current = tools.current(tool, &name, preview.as_deref())?;
            let may_run = match &current.made_in {
                // Not with the yes to the tool itself. An agent shows a tool without asking anybody,
                // so it could change what the person allowed.
                Some(id) => tools.approvals(&made_in(id)).contains_key(ALL),
                // One yes was for all of the extension, and `current` gives nothing else. See 0072.
                None if is_added(tool) => true,
                None if preview.is_some() => tools.may_run_typed(tool, &name, &current),
                None => is_allowed(&tools.approvals(tool), &name, &current.folder),
            };
            Ok((current, may_run))
        })
        .await
    }

    /// Allows a tool to run its commands, or a conversation or a run those of the tools that it makes.
    /// `content` is from the [`Question`] that the person saw.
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
            if current.asked() != content {
                return Err(Error::Conflict(format!(
                    "the commands of {tool} have changed since you saw them, so `{name}` isn't \
                     allowed"
                )));
            }
            if let Some(id) = &current.made_in {
                return tools.allow_all(&made_in(id), tool, current.folder, by);
            }
            let folder = current.folder.clone();
            if preview.is_some() {
                let event = ("tool.changed", &reference(tool));
                tools.change_approvals(&typed(tool), event, |approvals| {
                    approvals.insert(name, Approval::new(current, by.clone()));
                })?;
            }
            tools.allow_all(tool, tool, folder, by)
        })
        .await
    }

    /// Whether a command in the preview of a form may run. The page makes a new preview with every
    /// few letters, so the yes to the tool isn't one to what is half written: it has to be what the
    /// tool has already, or what the person allowed last in the form.
    fn may_run_typed(&self, tool: &str, name: &str, current: &Current) -> bool {
        let same = |content: &str| content == current.content;
        is_allowed(&self.approvals(tool), name, &current.folder)
            && (self
                .approvals(&typed(tool))
                .get(name)
                .is_some_and(|yes| same(&yes.content))
                || self
                    .current(tool, name, None)
                    .is_ok_and(|saved| same(&saved.content)))
    }

    /// `place` is where the yes is kept.
    fn allow_all(&self, place: &str, tool: &str, folder: PathBuf, by: Asker) -> Result<()> {
        self.change_approvals(place, ("tool.changed", &reference(tool)), |approvals| {
            // It stays as it is if it's there, and takes the place of those to single commands.
            let known = approvals.remove(ALL).filter(|yes| yes.folder == folder);
            let yes = known.unwrap_or_else(|| Approval::of_all(folder, by));
            *approvals = BTreeMap::from([(ALL.to_owned(), yes)]);
        })
    }

    /// The person kept this tool with its commands, so that was the yes to them.
    pub(super) fn yes_by_keeping(&self, tool: &str, folder: &Path, by: &Asker) -> Result<()> {
        // One with a mistake that somebody else made meanwhile asks later.
        if Tool::load(folder).is_ok_and(|about| !about.commands.is_empty()) {
            self.allow_all(tool, tool, folder.to_owned(), by.clone())?;
        }
        Ok(())
    }

    /// Another tool of this name asks for itself.
    pub(super) fn forget_yes(&self, tool: &str) -> Result<()> {
        let of = reference(tool);
        for place in [tool.to_owned(), typed(tool)] {
            self.change_approvals(&place, ("tool.changed", &of), BTreeMap::clear)?;
        }
        self.forget_links(tool)
    }

    /// Takes back what a person allowed, for all commands of the tool, or with `preview` for all that
    /// its conversation or run makes. A command that is running goes on.
    pub async fn withdraw(&self, tool: &str, preview: Option<&str>, by: &Asker) -> Result<()> {
        may_change(by)?;
        not_one_by_one(tool)?;
        if check_tool_name(tool, Path::new("")).is_some() {
            return Err(Error::NotFound(format!("there is no tool {tool:?}")));
        }
        let preview = preview.map(str::to_owned);
        self.blocking(tool, move |tools, tool| {
            // Without it, nobody knows whose yes is meant.
            if preview
                .as_ref()
                .is_some_and(|version| tools.version(tool, version).is_none())
            {
                return Err(Error::NotFound(
                    "this preview isn't there any more".to_owned(),
                ));
            }
            let made = preview.and_then(|version| tools.made_in(tool, &version));
            let places = made.map_or_else(
                || vec![tool.to_owned(), typed(tool)],
                |id| vec![made_in(&id)],
            );
            let of = reference(tool);
            places.iter().try_for_each(|place| {
                tools.change_approvals(place, ("tool.changed", &of), BTreeMap::clear)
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
            let mut current = self.named(tool, &place, folder, name, about)?;
            current.made_in = self.made_in(tool, version);
            return Ok(current);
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
        let (command, others): (Vec<_>, Vec<_>) = about
            .commands
            .into_iter()
            .partition(|(known, _)| known == name);
        let command = command.into_iter().next();
        let (_, command) = command.ok_or_else(|| {
            Error::NotFound(format!(
                "the extension.yaml of {tool:?} names no command {name:?}"
            ))
        })?;
        let mut current = read(place, folder, name, command)?;
        let others = others.iter().map(|(_, command)| command.to_string());
        current.others = others.collect();
        Ok(current)
    }

    /// Writes down which conversation or run made this preview.
    pub(super) fn note_maker(&self, tool: &str, version: &str, id: &str) -> Result<()> {
        let place = self.previews().join(tool).join(version).join(MADE_IN);
        fs::write(&place, id).map_err(at(&place))
    }

    fn made_in(&self, tool: &str, version: &str) -> Option<String> {
        let bytes = read_inside(&self.version(tool, version)?, MADE_IN)?;
        String::from_utf8(bytes).ok()
    }

    /// The names of the commands that may run without a question.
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
        let made = version.and_then(|version| self.made_in(&found.name, version));
        let of_form = version
            .filter(|version| made.is_none() && !self.place_of(&found.name).join(version).is_dir());
        if of_form.is_some() {
            let may_run = |name: &&String| {
                let current = self.current(&found.name, name, of_form);
                current.is_ok_and(|current| self.may_run_typed(&found.name, name, &current))
            };
            let names = about.commands.iter().map(|(name, _)| name);
            return names.filter(may_run).cloned().collect();
        }
        let approvals = self.approvals(&made.as_deref().map_or(found.name.clone(), made_in));
        let commands = about.commands.iter().map(|(name, _)| name);
        let allowed = commands.filter(|name| match made {
            Some(_) => approvals.contains_key(ALL),
            None => is_allowed(&approvals, name, &found.folder),
        });
        allowed.cloned().collect()
    }

    /// Without a file that can be read, nothing is allowed.
    pub(super) fn approvals(&self, tool: &str) -> BTreeMap<String, Approval> {
        approvals_in(self.shared.core.data(), tool)
    }

    /// `event` is what everybody hears if this changes something.
    pub(super) fn change_approvals(
        &self,
        tool: &str,
        event: (&str, &Ref),
        change: impl FnOnce(&mut BTreeMap<String, Approval>),
    ) -> Result<()> {
        if change_approvals_in(&self.shared.core, tool, event, change)? {
            self.shared.news.send_replace(());
        }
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
            others: Vec::new(),
            counts_for: None,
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

/// Whether a person said yes to this command, wherever its text and its files are by now. A tool in
/// another folder is another tool. The entries under a name are from before one yes was for all.
fn is_allowed(approvals: &BTreeMap<String, Approval>, name: &str, folder: &Path) -> bool {
    let mut yes = [ALL, name].into_iter().filter_map(|key| approvals.get(key));
    yes.any(|yes| yes.folder == folder)
}

/// Where the yes to what a conversation or a run makes is kept.
fn made_in(id: &str) -> String {
    format!("{MADE_IN}/{id}")
}

/// Where the commands are kept that a person allowed in a form, each as it was.
fn typed(tool: &str) -> String {
    format!("{TYPED}/{tool}")
}

fn file_of(data: &Path, name: &str) -> PathBuf {
    data.join("approvals").join(format!("{name}.json"))
}

pub(crate) fn approvals_in(data: &Path, tool: &str) -> BTreeMap<String, Approval> {
    let file = fs::read(file_of(data, tool)).ok();
    let approvals = file.and_then(|json| serde_json::from_slice(&json).ok());
    approvals.unwrap_or_default()
}

/// Whether it changed something. Without a change, the file stays as it is.
pub(crate) fn change_approvals_in(
    core: &Core,
    tool: &str,
    event: (&str, &Ref),
    change: impl FnOnce(&mut BTreeMap<String, Approval>),
) -> Result<bool> {
    // Only one process at a time does this.
    let mut index = core.unsynced_index();
    let lock = index::write(&mut index.db)?;
    let mut approvals = approvals_in(core.data(), tool);
    let before = approvals.clone();
    change(&mut approvals);
    if approvals == before {
        return Ok(false);
    }
    let path = file_of(core.data(), tool);
    let folder = path.parent().expect("it is in a folder");
    fs::create_dir_all(folder).map_err(at(folder))?;
    let new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    serde_json::to_writer_pretty(&new, &approvals)
        .map_err(|error| Error::Failed(error.to_string()))?;
    new.persist(&path).map_err(|error| at(&path)(error.error))?;
    index::announce(&lock, event.0, event.1)?;
    lock.commit()?;
    Ok(true)
}

/// The conversation is deleted, and what it may run goes with it.
pub(crate) fn forget_maker(data: &Path, id: &str) {
    let _ = fs::remove_file(file_of(data, &made_in(id)));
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
        others: Vec::new(),
        made_in: None,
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
