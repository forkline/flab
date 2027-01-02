mod added;
mod check;
mod desktop;
mod eod;
mod mcp;
mod new;
mod notify;
mod open;
mod output;
#[cfg(test)]
#[path = "../tests/program/mod.rs"]
mod program;
mod runner;
mod runs;
mod serve;
mod share;
mod start;
mod talk;
mod text;
mod tools;
mod window;
mod work;

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use anyhow::bail;
use clap::error::ErrorKind;
use clap::{CommandFactory, Parser, Subcommand};
use flab_core::Core;
use flab_core::tools::IN_TOOL;
use flab_runner::harness;
use flab_runner::run::RUN_DIR;

/// To begin, run just `flab`: it starts Flab and opens it in a window
///
/// With a folder, such as `flab .`, the window is about the product in it. Where no window can open, it
/// is your browser. Explore, build and improve software products and the factories that build them.
#[derive(Parser)]
#[command(name = "flab", version, args_conflicts_with_subcommands = true)]
#[command(override_usage = "flab [OPTIONS] [FOLDER]\n       flab <COMMAND>")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    /// What `flab` takes without a command.
    #[command(flatten)]
    start: start::Args,
}

/// The same with a folder. It isn't an argument of [`Cli`], because then every mistyped command would
/// be one.
#[derive(Parser)]
#[command(name = "flab")]
struct OnFolder {
    folder: OsString,
    #[command(flatten)]
    start: start::Args,
}

/// A command always wins. A folder with the name of one is reached with `./name`.
fn parse() -> (Cli, Option<OsString>) {
    let error = match Cli::try_parse() {
        Ok(cli) => return (cli, None),
        Err(error) => error,
    };
    if matches!(
        error.kind(),
        // The last one is `flab --browser ./name`, which clap takes for a command.
        ErrorKind::InvalidSubcommand | ErrorKind::UnknownArgument | ErrorKind::ArgumentConflict
    ) && let Ok(OnFolder { folder, start }) = OnFolder::try_parse()
    {
        let is_path = folder.as_encoded_bytes().contains(&b'/') || Path::new(&folder).exists();
        let is_command = Cli::command().find_subcommand(&folder).is_some();
        if is_path && !is_command {
            let command = None;
            return (Cli { command, start }, Some(folder));
        }
    }
    error.exit()
}

#[derive(Subcommand)]
enum Command {
    Check(check::Args),
    #[command(subcommand)]
    New(new::Command),
    Serve(serve::Args),
    Open(open::Args),
    Desktop(desktop::Args),
    Run(runs::Start),
    List(runs::List),
    Show(runs::Show),
    Answer(runs::Answer),
    Resume(runs::Resume),
    Cancel(runs::Cancel),
    Talk(talk::Talk),
    Conversations(talk::List),
    Allow(talk::Allow),
    Stop(talk::StopIt),
    Eod(eod::Args),
    Add(work::Add),
    Extensions(added::Args),
    Share(share::Args),
    Work(work::List),
    Change(work::Change),
    Close(work::Close),
    Reopen(work::Reopen),
    /// Offer an agent in a run what it may use of Flab. The engine starts this, nobody types it
    #[command(hide = true)]
    Mcp,
    /// Claude Code as an engine: ACP on stdin and stdout, over the installed `claude`
    #[command(hide = true)]
    ClaudeAcp {
        /// The program to run
        #[arg(long, default_value = "claude")]
        claude: OsString,
    },
    /// What Flab's own window asks before it closes
    #[command(hide = true)]
    Leaving,
    #[command(subcommand, hide = true)]
    Runner(runner::Command),
    #[command(hide = true)]
    BuildTool(tools::Args),
}

fn main() -> anyhow::Result<ExitCode> {
    // The process that runs the code of an extension. It locks itself, which has to happen before
    // there are other threads, and before anything else is read.
    if env::args_os().skip(1).eq(["sandbox"]) {
        flab_extension::run_here();
    }
    if env::args_os().skip(1).eq(["sandbox", flab_extension::WASM]) {
        flab_extension::run_wasm_here();
    }
    // The first steps of the shell of a terminal, which takes this process's place. Before there are
    // other threads, and nothing of Flab is read.
    let words: Vec<_> = env::args_os().skip(1).collect();
    if let [word, shell] = &words[..]
        && word == "terminal-shell"
    {
        let error = flab_core::terminals::become_shell(shell);
        eprintln!("flab: can't start {}: {error}", shell.display());
        return Ok(ExitCode::from(127));
    }
    // Before there are other threads, because it starts this program again.
    desktop::with_the_shells_path(&env::args_os().skip(1).collect::<Vec<_>>());
    run()
}

#[tokio::main]
async fn run() -> anyhow::Result<ExitCode> {
    let (cli, folder) = parse();
    let Some(command) = cli.command else {
        // It signs a browser in, so it's for a person, like `flab open`.
        let started = async {
            let core = person()?;
            desktop::repair();
            start::run(&core, &cli.start, folder.as_ref()).await
        };
        return match started.await {
            // There is no terminal that would show it.
            Err(error) if cli.start.started_from_menu() => {
                desktop::tell(&format!("{error:#}"));
                Ok(ExitCode::FAILURE)
            }
            started => started.map(|()| ExitCode::SUCCESS),
        };
    };
    match command {
        Command::Check(args) => return check::run(&args).await,
        Command::New(new::Command::Connector(args)) => {
            // Without `--in`, the one that `settings.json` names.
            let flab = match new::given(&args) {
                Some(flab) => Some(std::path::absolute(flab)?),
                None => core()?.flab_folder()?,
            };
            new::run(&args, flab)?;
        }
        Command::Serve(args) => {
            let core = core()?;
            desktop::repair();
            serve::run(&core, &args, serve::Front::Serve).await?;
        }
        Command::Open(args) => open::run(&person()?, &args)?,
        Command::Desktop(args) => {
            person()?;
            desktop::run(&args)?;
        }
        Command::Run(args) => runs::start(&core()?, args).await?,
        Command::List(args) => runs::list(&core()?, args)?,
        Command::Show(args) => runs::show(&core()?, &args)?,
        Command::Answer(args) => runs::answer(&core()?, args).await?,
        Command::Resume(args) => runs::resume(&core()?, &args).await?,
        Command::Cancel(args) => runs::cancel(&core()?, &args).await?,
        Command::Talk(args) => talk::talk(&person()?, args).await?,
        Command::Conversations(args) => talk::list(&core()?, args).await?,
        Command::Allow(args) => talk::allow(&person()?, args).await?,
        Command::Stop(args) => talk::stop(&person()?, args).await?,
        Command::Eod(args) => eod::run(&person()?, args).await?,
        Command::Add(args) => match args.extension() {
            // Only a person can say yes to one.
            Some(what) => return added::add(&person()?, what, args.json).await,
            None => work::add(&core()?, args)?,
        },
        Command::Extensions(args) => return added::run(&person()?, args).await,
        Command::Share(args) => return share::run(&person()?, args).await,
        Command::Work(args) => work::list(&core()?, args)?,
        Command::Change(args) => work::change(&core()?, args)?,
        Command::Close(args) => work::close(&core()?, &args)?,
        Command::Reopen(args) => work::reopen(&core()?, &args)?,
        Command::Leaving => eod::say_leaving(&person()?)?,
        Command::Mcp => mcp::run(open_core()?).await?,
        // Its stdin is read in a thread that nothing can stop, so the process ends here.
        Command::ClaudeAcp { claude } => {
            let writing = flab_claude::Writing {
                operations: &flab_core::WRITES,
                free: &[flab_core::tools::SHOW, flab_core::tools::SHOW_WORKSPACE],
                may: may_write,
            };
            let ended_well = flab_claude::run(claude, writing).await?;
            std::process::exit(i32::from(!ended_well));
        }
        Command::Runner(command) => return runner::run(command).await,
        // It has its own way to run many things at once, with fewer threads.
        Command::BuildTool(args) => tokio::task::spawn_blocking(|| tools::build(args)).await??,
    }
    Ok(ExitCode::SUCCESS)
}

/// The same core that `flab serve` offers over HTTP. All its state is on disk, so a command works in
/// the same way whether or not that is running.
///
/// Everything that a run or a conversation starts has a variable with its folder. An agent that types a command in its
/// shell is stopped here, because these commands can do more than an agent may. It is a help
/// against mistakes. A program can remove the variable.
fn core() -> anyhow::Result<Core> {
    let core = open_core()?;
    if let Some(work) = env::var_os(RUN_DIR)
        .as_deref()
        .and_then(|dir| core.work_in(dir))
    {
        bail!(
            "this command was started inside {work}, where only `flab check` works. An agent can \
             use the operations of the `flab` MCP server. If you are a person, unset {RUN_DIR} first"
        );
    }
    Ok(core)
}

/// For what only a person may do, which includes signing in as one. A tool must not get around that
/// with one of its commands. This too is a help against mistakes.
fn person() -> anyhow::Result<Core> {
    let core = core()?;
    if env::var_os(IN_TOOL).is_some() {
        bail!("a command of a tool can't do this. Only a person can");
    }
    Ok(core)
}

fn open_core() -> anyhow::Result<Core> {
    let runner = vec![env::current_exe()?.into(), "runner".into()];
    let found = installed_engines();
    Ok(Core::open_with(&flab_core::data_dir()?, runner, found)?)
}

/// Whether the agent of a conversation may write the notes of its goal and add items below it now,
/// given the variables that `flab mcp` gets there.
fn may_write(variables: &serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let given = |name: &str| variables.get(name).and_then(|value| value.as_str());
    let (Some(data), Some(key)) = (
        given(flab_core::DATA_DIR),
        given(flab_runner::run::AGENT_KEY),
    ) else {
        return Err("Flab's server has no key here".to_owned());
    };
    flab_core::may_write(std::path::Path::new(data), key).map_err(|error| error.to_string())
}

/// The engines that Flab offers only while they are installed, as far as they are.
fn installed_engines() -> BTreeMap<String, Vec<String>> {
    let offered = harness::built_in().into_iter();
    let installed = offered.filter(|one| one.only_installed.is_some_and(|it| (it.is_there)()));
    installed
        .map(|one| (one.name.to_owned(), one.words()))
        .collect()
}
