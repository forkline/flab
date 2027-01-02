use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Context as _;
use flab_runner::asker::Asker;
use flab_runner::cancel_on_signal;
use flab_runner::run::{self, Context, Server};
use flab_runner::talk;

/// Works on a run until it ends or needs a person, or on a conversation until nobody uses it. The
/// core starts this, nobody types it.
#[derive(clap::Subcommand)]
pub enum Command {
    Resume {
        run_dir: PathBuf,
        /// Who asked to go on, as JSON
        #[arg(long, value_parser = asker)]
        by: Option<Asker>,
    },
    /// Reads what to tell the next worker from stdin.
    Answer {
        run_dir: PathBuf,
        question: u32,
        answer: String,
        /// Who answered, as JSON
        #[arg(long, value_parser = asker)]
        by: Asker,
    },
    /// Sends what waits in a conversation.
    Talk {
        dir: PathBuf,
        /// How long an engine stays that nobody uses, in seconds, or `never` to keep it
        #[arg(long, value_parser = idle)]
        idle: Idle,
        /// Leave the engine's list of tasks as the engine has it, as `task_lists` in the settings
        /// says
        #[arg(long)]
        no_task_lists: bool,
    },
}

#[derive(Clone, Copy)]
pub struct Idle(Option<Duration>);

fn idle(text: &str) -> anyhow::Result<Idle> {
    if text == "never" {
        return Ok(Idle(None));
    }
    let time = Duration::try_from_secs_f64(text.parse()?)?;
    Ok(Idle(Some(time)))
}

fn asker(json: &str) -> serde_json::Result<Asker> {
    serde_json::from_str(json)
}

/// On failure, stderr says why in one line.
pub async fn run(command: Command) -> anyhow::Result<ExitCode> {
    flab_runner::leave_no_core_dumps();
    // Stops the runner but doesn't cancel the run, so it can be resumed.
    let shutdown = cancel_on_signal()?;
    let context = |run_dir: &Path| -> anyhow::Result<_> {
        Ok(Context {
            shutdown: shutdown.clone(),
            server: Some(server(run_dir)?),
        })
    };
    let done = match command {
        Command::Resume { run_dir, by } => {
            let context = context(&run_dir)?;
            run::resume(&run_dir, by, &context).await.map(drop)
        }
        Command::Answer {
            run_dir,
            question,
            answer,
            by,
        } => {
            let message = io::read_to_string(io::stdin())?;
            let context = context(&run_dir)?;
            let done = run::answer(&run_dir, question, &answer, Some(message), by, &context).await;
            done.map(drop)
        }
        Command::Talk {
            dir,
            idle: Idle(idle),
            no_task_lists,
        } => {
            let context = talk::Context {
                look: talk::LOOK,
                shutdown,
                idle,
                server: Some(server(&dir)?),
                lists: !no_task_lists,
            };
            talk::work(&dir, &context).await
        }
    };
    Ok(match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", error.to_string().replace('\n', " "));
            ExitCode::FAILURE
        }
    })
}

/// How an engine starts `flab mcp`, which works without `flab serve`.
fn server(run_dir: &Path) -> anyhow::Result<Server> {
    let path = |path: &Path| path.to_str().map(str::to_owned);
    let flab = env::current_exe()?;
    // `runs/<id>` or `conversations/<id>` in the data folder.
    let data = run_dir.ancestors().nth(2).and_then(path);
    let data = data.context("the run isn't in a data folder of Flab")?;
    Ok(Server {
        command: vec![
            path(&flab).with_context(|| format!("{} isn't UTF-8", flab.display()))?,
            "mcp".to_owned(),
        ],
        env: [(flab_core::DATA_DIR.to_owned(), data)]
            .into_iter()
            // An engine doesn't pass on what Flab was started with.
            .chain(
                env::var(flab_core::LOOK_BROWSER)
                    .map(|one| (flab_core::LOOK_BROWSER.to_owned(), one)),
            )
            .collect(),
    })
}
