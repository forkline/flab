//! The commands for whole runs and for conversations.

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, anyhow};
use clap::{Args, Subcommand};
use flab_factory::{Factory, Problem, Product};
use flab_runner::CancellationToken;
use flab_runner::asker::Asker;
use flab_runner::harness;
use flab_runner::run::{self, Context as RunContext, Report, Request};
use flab_runner::talk;

/// Each command prints what is known about the run as JSON.
///
/// SIGINT and SIGTERM stop the runner. That doesn't cancel the run, so it can be resumed.
#[derive(Subcommand)]
pub enum Command {
    /// Start a run and work on it until it ends or needs a person
    Start(Start),
    /// Show a run without touching it
    Show { run_dir: PathBuf },
    /// Answer the question that a run waits for, and work on
    Answer {
        run_dir: PathBuf,
        /// The number of the question
        question: u32,
        /// One of its options
        answer: String,
        /// Something to tell the next worker
        #[arg(long)]
        message: Option<String>,
    },
    /// Work on after the runner stopped
    Resume { run_dir: PathBuf },
    /// Cancel a run and wait until everything stopped
    Cancel { run_dir: PathBuf },
}

#[derive(Args)]
pub struct Start {
    /// Where to keep everything about the run. It must not exist yet
    run_dir: PathBuf,
    /// The folder with factory.yaml
    #[arg(long)]
    factory: PathBuf,
    /// The folder with product.yaml, which defines the checks
    #[arg(long)]
    product: PathBuf,
    /// The repository to work on. It is only read
    #[arg(long, default_value = ".")]
    repository: PathBuf,
    /// Where to start from
    #[arg(long, default_value = "HEAD")]
    commit: String,
    /// What to do. Without it, it is read from stdin
    #[arg(long)]
    work_item: Option<String>,
    /// How to start an engine, such as 'opencode=["opencode","acp"]', which is already known
    #[arg(long = "engine", value_name = "NAME=JSON", value_parser = engine)]
    engines: Vec<(String, Vec<String>)>,
    /// How many seconds an engine may take for one turn
    #[arg(long, default_value_t = 60 * 60)]
    turn_timeout: u64,
    /// How many seconds each command may take
    #[arg(long, default_value_t = 30 * 60)]
    command_timeout: u64,
}

/// Sends what people said, and prints what is known about the conversation in the end. SIGINT and
/// SIGTERM stop the runner and its engine. The next message goes on.
#[derive(Args)]
pub struct Talk {
    /// The folder with conversation.json
    dir: PathBuf,
    /// How long an engine stays that nobody uses, in seconds, or `never` to keep it
    #[arg(long, default_value = "600", value_parser = idle)]
    idle: Idle,
}

#[derive(Clone, Copy)]
struct Idle(Option<Duration>);

fn idle(text: &str) -> anyhow::Result<Idle> {
    if text == "never" {
        return Ok(Idle(None));
    }
    let time = Duration::try_from_secs_f64(text.parse()?)?;
    Ok(Idle(Some(time)))
}

pub async fn talk(talk: &Talk, shutdown: CancellationToken) -> anyhow::Result<talk::Report> {
    let context = talk::Context {
        look: talk::LOOK,
        shutdown,
        idle: talk.idle.0,
        server: None,
        lists: true,
    };
    talk::work(&talk.dir, &context).await?;
    Ok(talk::inspect(&talk.dir)?)
}

fn engine(text: &str) -> anyhow::Result<(String, Vec<String>)> {
    let (name, command) = text.split_once('=').context("write NAME=JSON")?;
    Ok((name.to_owned(), serde_json::from_str(command)?))
}

pub async fn run(command: Command, shutdown: CancellationToken) -> anyhow::Result<Report> {
    // This program has no operations for agents. `flab` does.
    let context = RunContext {
        shutdown,
        server: None,
    };
    let by = Asker::command();
    Ok(match command {
        Command::Start(start) => {
            let run_dir = start.run_dir.clone();
            run::create(start.request()?, &run_dir).await?;
            run::resume(&run_dir, None, &context).await?
        }
        Command::Show { run_dir } => run::inspect(&run_dir)?,
        Command::Answer {
            run_dir,
            question,
            answer,
            message,
        } => run::answer(&run_dir, question, &answer, message, by, &context).await?,
        Command::Resume { run_dir } => run::resume(&run_dir, Some(by), &context).await?,
        Command::Cancel { run_dir } => run::cancel(&run_dir, &by).await?,
    })
}

impl Start {
    fn request(self) -> anyhow::Result<Request> {
        let mut engines: BTreeMap<_, _> = harness::in_every_settings().collect();
        engines.extend(self.engines);
        Ok(Request {
            factory: Factory::load(&self.factory).map_err(all)?,
            checks: Product::load(&self.product).map_err(all)?.checks,
            repository: self.repository,
            commit: self.commit,
            work_item: match self.work_item {
                Some(text) => text,
                None => io::read_to_string(io::stdin())?,
            },
            goal: None,
            notes: None,
            engines,
            turn_timeout_seconds: self.turn_timeout,
            command_timeout_seconds: self.command_timeout,
            allowed_commands: Vec::new(),
            continue_counts_all_stages: true,
            is_fetched: false,
            // The yes of a person is kept by the server, so a run from here prepares nothing.
            prepare: None,
        })
    }
}

fn all(problems: Vec<Problem>) -> anyhow::Error {
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    anyhow!("{}", problems.join("\n\n"))
}
