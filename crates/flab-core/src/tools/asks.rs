//! Asking an agent for a tool. That is a run of a small factory that comes with Flab. See
//! `docs/decisions/0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run`.
//!
//! The run doesn't work in the Flab repository but in a small repository of its own, which is in
//! `asked/` in the data folder:
//!
//! ```text
//! GUIDE.md            how to write a tool
//! library/            the source of `@forkline/flab-tool`, to look things up
//! others/<name>/      what the person's other tools say about themselves
//! tools/<name>/       the tool. Only this comes back.
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use flab_factory::{Check, Factory, Limits, Route, Stage, TOOL_FILE, Target, Tool, Work, Worker};
use flab_runner::asker::Asker;
use flab_runner::git::Blob;
use flab_runner::run::{self, Request};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tempfile::TempDir;

use super::edit::{check_name, may_edit};
use super::shown::{self, InTalk};
use super::{Found, NEW, Preview, State, Tools, keep, panel_page};
use crate::definitions::checked_model;
use crate::error::at;
use crate::folder::{Origin, WorkThen};
use crate::interface::Interface;
use crate::model::{AskedTool, Ref, Run};
use crate::repository::{File, Files, begin, is_inside};
use crate::{Begun, COMMAND_TIMEOUT, Core, Error, Result, TURN_TIMEOUT, new_id, work};

macro_rules! example {
    ($file:literal) => {
        (
            $file,
            include_str!(concat!("../../../../examples/tools/", $file)),
        )
    };
}

const GUIDE: &str = include_str!("guide.md");
const PROMPT: &str = include_str!("maker.md");
/// Where the guide gets the lists that come from the code.
const LISTS: &str = "<!-- lists -->";
/// Where it gets the tools below.
const TOOLS: &str = "<!-- tools -->";
const EXAMPLES: &[(&str, &str)] = &[
    example!("pods/extension.yaml"),
    example!("pods/main.ts"),
    example!("logs/extension.yaml"),
    example!("logs/main.ts"),
    example!("logs/style.css"),
    example!("incident/extension.yaml"),
    example!("incident/main.ts"),
];
/// The folder of a tool that has no name yet.
const NEW_TOOL: &str = "new-tool";
/// So many times the agent may work before Flab asks whether to go on. Each time a person wants a
/// change counts too, so this is only for an agent that never gets its tool to work.
const ROUNDS: u64 = 20;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewAsk {
    /// What the person wants, in their words.
    pub text: String,
    /// The tool that should change. Without it, a new one.
    pub tool: Option<String>,
    /// As in [`crate::NewRun`].
    pub key: Option<String>,
    /// Who makes it, if not the one of the settings.
    pub engine: Option<String>,
    /// The model of that engine, as it calls it. By default, its usual one.
    pub model: Option<String>,
}

/// Who would make a tool now.
#[derive(Debug, Serialize)]
pub struct Maker {
    pub engine: String,
    /// Missing if the engine uses the one that it always does.
    pub model: Option<String>,
}

/// Where an agent made a tool.
#[derive(Clone, Debug)]
pub enum MadeIn {
    /// The id of a run of [`Tools::ask`].
    Run(String),
    Conversation(InTalk),
}

impl MadeIn {
    pub fn of(run: Option<String>, conversation: Option<InTalk>) -> Result<Self> {
        match (run, conversation) {
            (Some(run), None) => Ok(Self::Run(run)),
            (None, Some(of)) => Ok(Self::Conversation(of)),
            _ => {
                let message = "give either `run` or `conversation`";
                Err(Error::Invalid(message.to_owned()))
            }
        }
    }
}

/// What an agent made of a tool.
pub(super) struct Made {
    /// The agent began with nothing, so the person chooses the name.
    pub is_new: bool,
    /// The tool as the agent got it.
    pub before: Files,
    pub after: Files,
    /// The first line of what the person asked for.
    pub title: String,
}

impl Tools {
    pub fn maker(&self) -> Result<Maker> {
        let settings = self.shared.core.settings()?;
        let engine = self
            .shared
            .core
            .engine_for(&settings, &settings.tool_maker)?;
        let model = settings.model_for(&engine, &settings.tool_maker);
        Ok(Maker { engine, model })
    }

    /// Has an agent make or change a tool, and returns once it works. Only for a person on the page,
    /// like everything that can end up in the Flab repository.
    pub async fn ask(&self, new: NewAsk, flab: &Interface, by: Asker) -> Result<Run> {
        may_edit(&by)?;
        let title = work::title(&new.text)?.to_owned();
        if let Some(tool) = &new.tool {
            check_name(tool)?;
        }
        let core = &self.shared.core;
        let asked = AskedTool {
            name: new.tool.clone().unwrap_or_else(|| NEW_TOOL.to_owned()),
            new: new.tool.is_none(),
        };
        let mut maker = self.maker()?;
        let settings = core.settings()?;
        // Each engine has its own model.
        if let Some(engine) = new.engine.clone().filter(|one| *one != maker.engine) {
            maker.model = settings.model_for(&engine, &settings.tool_maker);
            maker.engine = engine;
        }
        if let Some(model) = &new.model {
            maker.model = Some(checked_model(model)?);
        }
        let engines = settings.engines;
        if !engines.contains_key(&maker.engine) {
            return Err(Error::Invalid(format!(
                "`tool_maker` in settings.json names the engine {:?}, and `engines` has no command \
                 for it",
                maker.engine
            )));
        }
        let folder = format!("tools/{}", asked.name);
        let check = check_of(core, &folder)?;
        let id = new_id()?;
        let asks = core.data().join("asked");
        let source = asks.join(&id);
        let (place, flab, wanted) = (source.clone(), flab.clone(), asked.clone());
        // Under another name until it's complete, so that a failure leaves nothing.
        self.blocking(&asked.name, move |tools, _| {
            fs::create_dir_all(&asks).map_err(at(&asks))?;
            let new = tempfile::Builder::new().prefix(NEW).tempdir_in(&asks);
            let new = new.map_err(at(&asks))?;
            let hidden = new.path().join("source");
            tools.prepare_source(&hidden, &flab, &wanted)?;
            fs::rename(&hidden, &place).map_err(at(&place))
        })
        .await?;

        let factory = factory(maker, &folder, &check, asked.new);
        // The prompt tells the agent to make its tool pass this, so it may run it itself.
        let allowed_commands = vec![check.command.clone()];
        let request = Request {
            prepare: None,
            factory,
            checks: vec![check],
            repository: source.clone(),
            commit: "HEAD".to_owned(),
            work_item: new.text.clone(),
            goal: None,
            notes: None,
            engines,
            turn_timeout_seconds: TURN_TIMEOUT,
            command_timeout_seconds: COMMAND_TIMEOUT,
            allowed_commands,
            continue_counts_all_stages: true,
            is_fetched: false,
        };
        let now = Timestamp::now();
        let origin = Origin {
            goal: None,
            notes: None,
            work: Some(WorkThen {
                reference: Ref::work(&id),
                title,
                text: new.text.clone(),
                product: None,
                created: now,
                created_by: Some(by.clone()),
                source: None,
            }),
            product: None,
            tool: Some(asked.clone()),
            of: None,
            stranger: None,
            factory_commit: env!("CARGO_PKG_VERSION").to_owned(),
            created: now,
            started_by: Some(by),
            key: new.key,
        };
        // If this fails, there can still be a run that needs the repository. So it stays.
        match core.begin(request, &origin, None).await? {
            Begun::New(run) => Ok(*run),
            Begun::Before(id) => {
                // That run has its own.
                let _ = fs::remove_dir_all(&source);
                let run = core.run(&id)?;
                let before = Origin::load(&core.folder(&id)?)?;
                let words = before.work.map(|work| work.text);
                if before.tool != Some(asked) || words != Some(new.text) {
                    let message =
                        format!("the key was already used for run {id}, which is a different one");
                    return Err(Error::Conflict(message));
                }
                Ok(run)
            }
        }
    }

    /// Writes everything that the agent gets into a new repository.
    fn prepare_source(&self, place: &Path, flab: &Interface, asked: &AskedTool) -> Result<()> {
        // Better now than after an agent has worked for the result.
        let repository = self.repository()?;
        repository.check()?;
        let mut files = Files::new();
        let mut add = |name: String, bytes: Vec<u8>| {
            files.insert(name, File { bytes, runs: false });
        };
        add("GUIDE.md".to_owned(), guide().into_bytes());
        for (name, bytes) in flab.library() {
            add(format!("library/{name}"), bytes.into_owned());
        }
        for found in self.find()?.0 {
            if found.name != asked.name || asked.new {
                let text = crate::interface::read_inside(&found.folder, TOOL_FILE);
                let name = format!("others/{}/{TOOL_FILE}", found.name);
                text.into_iter().for_each(|text| add(name.clone(), text));
            }
        }
        if !asked.new {
            let now = repository.now(&asked.name)?;
            if now.files.is_empty() {
                let message = format!("there is no tool {:?} in your Flab repository", asked.name);
                return Err(Error::NotFound(message));
            }
            for (name, file) in now.files {
                files.insert(format!("tools/{}/{name}", asked.name), file);
            }
        }
        write_files(place, &files)?;
        begin(place)
    }

    /// What an agent made for this tool. Fails if that isn't there yet, or isn't a tool at all.
    pub(super) async fn made(&self, tool: &str, from: &MadeIn) -> Result<Made> {
        let core = self.shared.core.clone();
        let run = match from {
            MadeIn::Run(run) => run,
            MadeIn::Conversation(of) => return shown::made(&core, tool, of),
        };
        let folder = core.folder(run)?;
        let origin = Origin::load(&folder)?;
        let asked = origin.tool.ok_or_else(|| {
            Error::Invalid(format!("run {run} is about a product and not about a tool"))
        })?;
        if !asked.new && asked.name != tool {
            let message = format!("run {run} is about the tool {} and not {tool}", asked.name);
            return Err(Error::Invalid(message));
        }
        let name = format!("tools/{}", asked.name);
        let nothing = || Error::Conflict("the agent hasn't written anything yet".to_owned());
        let [before, after] = run::files(&folder, &name).await?.ok_or_else(nothing)?;
        // Git doesn't write such paths, but the agent could reach the run's own repository.
        if let Some(blob) = after.iter().find(|blob| !is_inside(&blob.path)) {
            let message = format!("{:?} isn't a path in a tool", blob.path);
            return Err(Error::Invalid(message));
        }
        let files = |blobs: Vec<Blob>| -> Files {
            let blobs = blobs.into_iter();
            let files = blobs.map(|Blob { path, bytes, runs }| (path, File { bytes, runs }));
            files.collect()
        };
        let (before, after) = (files(before), files(after));
        if !after.contains_key(TOOL_FILE) {
            return Err(nothing());
        }
        Ok(Made {
            is_new: asked.new,
            before,
            after,
            title: origin.work.map(|work| work.title).unwrap_or_default(),
        })
    }

    /// Builds what an agent made, in a place of its own, like a draft of the form.
    pub async fn preview_made(&self, tool: &str, from: &MadeIn, by: &Asker) -> Result<Preview> {
        may_edit(by)?;
        check_name(tool)?;
        let made = self.made(tool, from).await?;
        let failed = |error: std::io::Error| Error::Failed(error.to_string());
        let place = tempfile::tempdir().map_err(failed)?;
        // The folder is called like the tool, because a message can name it.
        let folder = place.path().join("tools").join(tool);
        write_files(&folder, &made.after)?;
        let mut preview = Preview::default();
        let about = match Tool::load(&folder) {
            Ok(about) => about,
            Err(problems) => return Ok(preview.with(&folder, problems)),
        };
        let new = self.new_preview(tool)?;
        let files = new.path().join("files");
        let room = self.shared.room.acquire().await;
        let builder = &self.shared.builder;
        let built = match panel_page(&about) {
            Some(panel) => {
                builder
                    .build_panel(&folder, &about.title, panel, &files)
                    .await
            }
            None => builder.build(&folder, &about.title, Some(&files)).await,
        };
        drop(room);
        if let Err(problems) = built {
            return Ok(preview.with(&folder, problems));
        }
        let (MadeIn::Run(id) | MadeIn::Conversation(InTalk { id, .. })) = from;
        let kept = self.keep_preview(tool, about, new, folder, Some(id.clone()));
        preview.tool = Some(kept.await?);
        Ok(preview)
    }

    /// Where a preview is built. It has an empty folder `files`.
    pub(super) fn new_preview(&self, tool: &str) -> Result<TempDir> {
        let dir = self.previews().join(tool);
        fs::create_dir_all(&dir).map_err(at(&dir))?;
        let new = tempfile::Builder::new().prefix(NEW).tempdir_in(&dir);
        let new = new.map_err(at(&dir))?;
        let files = new.path().join("files");
        fs::create_dir(&files).map_err(at(&files))?;
        Ok(new)
    }

    /// Gives a built preview its place, and describes it like a tool in the list. The files of its
    /// commands come from `source`, and `made_in` is the conversation or the run of an agent's.
    pub(super) async fn keep_preview(
        &self,
        tool: &str,
        about: Tool,
        new: TempDir,
        source: std::path::PathBuf,
        made_in: Option<String>,
    ) -> Result<Value> {
        self.blocking(tool, move |tools, tool| {
            super::commands::copy_files(&about, &source, new.path())?;
            let dir = tools.previews().join(tool);
            let version = keep(new, &dir, &about)?;
            if let Some(id) = made_in {
                tools.note_maker(tool, &version, &id)?;
            }
            super::forget_previews(&dir, &version);
            let folder = tools.folder_of(tool);
            let folder = folder.unwrap_or_else(|_| tools.shared.core.data().join("no-folder"));
            let found = Found {
                name: tool.to_owned(),
                folder: folder.clone(),
                own: None,
            };
            let state = State {
                folder,
                version: Some(version),
                ..State::default()
            };
            Ok(tools.describe_as(&found, state, Some(about)))
        })
        .await
    }
}

/// `write` and `finished`: an agent writes until the check passes, and then the person looks.
fn factory(maker: Maker, folder: &str, check: &Check, is_new: bool) -> Factory {
    let route = |outcome: &str, to: Target| Route {
        outcome: outcome.to_owned(),
        to,
    };
    let stage = |name: &str| Target::Stage(name.to_owned());
    let what = if is_new {
        format!("The tool is new. Write it into `{folder}/`.")
    } else {
        format!("The tool is in `{folder}/`. Change only what the person asks for.")
    };
    let prompt = PROMPT
        .trim()
        .replace("{what}", &what)
        .replace("{folder}", folder)
        .replace("{check}", &check.command);
    let worker = Worker {
        engine: maker.engine,
        model: maker.model,
        mode: None,
        prompt,
    };
    Factory {
        name: "make-tool".to_owned(),
        limits: Limits {
            visits: Some(ROUNDS),
            ..Limits::default()
        },
        start: "write".to_owned(),
        stages: vec![
            Stage {
                name: "write".to_owned(),
                work: Work::Worker {
                    worker: "maker".to_owned(),
                    checks: vec![check.name.clone()],
                },
                next: vec![
                    route(flab_factory::PASSED, stage("look")),
                    route(flab_factory::FAILED, stage("write")),
                ],
            },
            Stage {
                name: "look".to_owned(),
                work: Work::Ask {
                    question: "Is this tool as you want it? You see it in the Tools workspace, \
                               where you can also put it into your Flab repository."
                        .to_owned(),
                },
                next: vec![
                    route("finished", Target::Done),
                    route("change", stage("write")),
                ],
            },
        ],
        workers: BTreeMap::from([("maker".to_owned(), worker)]),
    }
}

/// `flab check` for the folder of the tool, with this same program.
fn check_of(core: &Core, folder: &str) -> Result<Check> {
    let program = core.program().and_then(Path::to_str).ok_or_else(|| {
        Error::Failed("Flab doesn't know how its own program is called".to_owned())
    })?;
    let program = program.replace('\'', r"'\''");
    Ok(Check {
        name: "flab-check".to_owned(),
        command: format!("'{program}' check {folder}"),
    })
}

/// The guide for agents, with the lists that come from the code.
pub fn guide() -> String {
    let mut tools = String::new();
    for (name, text) in EXAMPLES {
        let ending = name.rsplit('.').next().unwrap_or_default();
        let _ = writeln!(tools, "`{name}`\n\n```{ending}\n{}\n```\n", text.trim_end());
    }
    GUIDE
        .replacen(LISTS, lists().trim_end(), 1)
        .replacen(TOOLS, tools.trim_end(), 1)
}

fn lists() -> String {
    let choices = flab_factory::choices();
    let mut text = String::from("**What `from` can be, with its fields:**\n\n");
    for kind in &choices.kinds {
        let fields = kind.fields.iter().map(|field| {
            let words = field.words.join("`, `");
            match field.words.is_empty() {
                true => format!("`{}`", field.name),
                false => format!("`{}` (`{words}`)", field.name),
            }
        });
        let fields: Vec<_> = fields.collect();
        let _ = writeln!(text, "- `{}`: {}", kind.name, fields.join(", "));
    }
    text += "- The name of one of the tool's own commands that prints JSON or lines. Its fields are \
             those in the output, such as `metadata.name`.\n";
    let _ = writeln!(
        text,
        "\n**What `measure` can be:** `count`, or one of these with a field, such as \
         `{{ sum: cost }}`: `{}`",
        choices.measures.join("`, `")
    );
    text += "\n**What `show` can be, with its options:**\n\n";
    for block in &choices.blocks {
        let _ = writeln!(text, "- `{}`: `{}`", block.name, block.options.join("`, `"));
    }
    let _ = writeln!(text, "\n**Formats:** `{}`", choices.formats.join("`, `"));
    let _ = writeln!(text, "\n**Tones:** `{}`", choices.tones.join("`, `"));
    text + "\n**Flab's own actions for `requests`:** `"
        + &flab_factory::REQUESTS.join("`, `")
        + "`\n"
}

pub(super) fn write_files(folder: &Path, files: &Files) -> Result<()> {
    fs::create_dir_all(folder).map_err(at(folder))?;
    for (name, file) in files {
        let mode = if file.runs { 0o755 } else { 0o644 };
        super::commands::write_file(&folder.join(name), &file.bytes, mode)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY: &str = include_str!("../../../../ui/tool/src/index.ts");

    /// The names at the start of the lines of an interface, which are indented once.
    fn calls_of(interface: &str) -> Vec<String> {
        let (_, text) = LIBRARY
            .split_once(&format!("export interface {interface}"))
            .unwrap();
        let (text, _) = text.split_once("\n}").unwrap();
        let lines = text.lines().filter_map(|line| line.strip_prefix("  "));
        let name = |line: &str| {
            let line = line.strip_prefix("readonly ").unwrap_or(line);
            let end = line.find(|letter: char| !letter.is_ascii_alphanumeric())?;
            Some(line[..end].to_owned()).filter(|name| !name.is_empty())
        };
        lines.filter_map(name).collect()
    }

    #[test]
    fn the_guide_has_every_call_of_the_library() {
        let guide = guide();
        for name in calls_of("Flab<") {
            assert!(guide.contains(&format!("`flab.{name}")), "flab.{name}");
        }
        for name in calls_of("View ") {
            assert!(guide.contains(&format!("view.{name}")), "view.{name}");
        }
        for name in calls_of("RunOptions ") {
            assert!(guide.contains(&name) || name == "signal", "{name}");
        }
        assert!(calls_of("Flab<").len() > 10 && calls_of("View ").len() > 4);
    }

    #[test]
    fn the_guide_has_every_block_of_the_library() {
        let guide = guide();
        let (_, after) = guide.split_once("| Block | Shows |").unwrap();
        let (table, _) = after.split_once("\n\n").unwrap();
        let mut count = 0;
        for line in LIBRARY.lines().filter(|line| line.contains("'./blocks/")) {
            let (_, file) = line.split_once("'./blocks/").unwrap();
            let name = file.trim_end_matches(".ts'");
            if !["block", "format", "tone"].contains(&name) {
                assert!(table.contains(&format!("`{name}`")), "{name} in {table}");
                count += 1;
            }
        }
        assert!(count > 8);
    }

    #[test]
    fn the_guide_has_the_lists_and_three_tools_that_are_right() {
        let guide = guide();
        assert!(!guide.contains("<!--"));
        let choices = flab_factory::choices();
        for kind in &choices.kinds {
            assert!(guide.contains(&format!("- `{}`: ", kind.name)));
        }
        for action in flab_factory::REQUESTS {
            assert!(guide.contains(&format!("`{action}`")));
        }
        let place = tempfile::tempdir().unwrap();
        for (name, text) in EXAMPLES {
            assert!(guide.contains(text.trim_end()), "{name}");
            let path = place.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        for tool in ["pods", "logs", "incident"] {
            Tool::load(&place.path().join(tool)).unwrap();
        }
    }

    #[test]
    fn the_prompt_has_no_open_places() {
        let maker = || Maker {
            engine: "one".to_owned(),
            model: None,
        };
        let check = Check {
            name: "flab-check".to_owned(),
            command: "'/bin/flab' check tools/x".to_owned(),
        };
        for is_new in [true, false] {
            let factory = factory(maker(), "tools/x", &check, is_new);
            let prompt = &factory.workers["maker"].prompt;
            assert!(!prompt.contains('{'), "{prompt}");
            assert!(prompt.contains("run `'/bin/flab' check tools/x`"));
        }
    }
}
