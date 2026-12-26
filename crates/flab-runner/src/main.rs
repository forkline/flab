use std::io;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use flab_runner::{Stage, cancel_on_signal};
use serde::Serialize;

mod cli;

/// Runs one stage of a factory, or a whole one, and records it in a folder.
#[derive(Parser)]
#[command(name = "flab-runner", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Each command prints what is known about the run as JSON. SIGINT and SIGTERM cancel the work.
#[derive(Subcommand)]
enum Command {
    /// Start a single stage. Reads it as JSON from stdin.
    Start { run_dir: PathBuf },
    /// Continue a single stage in the same session
    Resume {
        run_dir: PathBuf,
        /// What to tell the engine, instead of the original prompt
        #[arg(long)]
        message: Option<String>,
    },
    /// Show a single stage without touching it
    Show { run_dir: PathBuf },
    /// Run a whole factory
    #[command(subcommand)]
    Run(cli::Command),
    /// Print what a private copy of the checkout in a folder would have, and could take along
    Checkout {
        /// Any folder in the checkout
        folder: PathBuf,
    },
    /// Work on a conversation until nobody uses it
    Talk(cli::Talk),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    flab_runner::leave_no_core_dumps();
    match Cli::parse().command {
        Command::Start { run_dir } => {
            let stage: Stage = serde_json::from_reader(io::stdin().lock())?;
            print(&flab_runner::start(stage, &run_dir, cancel_on_signal()?).await?)
        }
        Command::Resume { run_dir, message } => {
            print(&flab_runner::resume(&run_dir, message, cancel_on_signal()?).await?)
        }
        Command::Show { run_dir } => print(&flab_runner::inspect(&run_dir)?),
        Command::Run(command) => print(&cli::run(command, cancel_on_signal()?).await?),
        Command::Checkout { folder } => print(&flab_runner::talk::checkout(&folder).await?),
        Command::Talk(talk) => print(&cli::talk(&talk, cancel_on_signal()?).await?),
    }
}

fn print(report: &impl Serialize) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(report)?);
    Ok(())
}
