use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, bail};
use flab_core::Core;
use flab_core::http::{self, Listeners};
use flab_core::interface::{BuiltIn, Interface};
use flab_core::terminals::Terminals;
use flab_core::tools::Tools;
use flab_extension::Host;
use serde_json::json;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::oneshot;

use crate::{eod, notify, start, tools};

/// For taking the notifications away at the end.
const TO_CLEAN_UP: Duration = Duration::from_secs(1);

/// The page and the tools, in release builds. See `build.rs`.
const BUILT_IN: &[BuiltIn] = include!(concat!(env!("OUT_DIR"), "/interface.rs"));

/// The folder `ui` that this program was built beside. Only in a build that has nothing of it
/// inside, for what isn't told with `--ui`.
pub fn source() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if BUILT_IN.is_empty() {
        return Some(PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../ui"
        )));
    }
    None
}

/// What this program has inside, or else the library of tools in `ui`.
pub fn interface(ui: Option<&std::path::Path>) -> Interface {
    match ui {
        Some(ui) => Interface::only_library(ui),
        None => Interface::built_in(BUILT_IN),
    }
}

/// Offer Flab to your browser and to other programs on this machine, without opening a browser
///
/// For a service, or a computer that you reach over SSH. At your own computer, run just `flab`.
/// `flab open` opens what this serves. Stopping it doesn't stop any run. If you press Ctrl+C on a day
/// on which your end of the day hasn't run, it asks first. A second Ctrl+C stops it at once.
#[derive(clap::Args)]
pub struct Args {
    /// 0 takes any free port
    #[arg(long, default_value_t = 7373)]
    port: u16,

    /// If another program has the port, take the next free one
    #[arg(long, hide = true)]
    or_next_port: bool,

    /// Take the page and the tools from the `ui` folder of Flab's source instead of this program
    #[arg(long, value_name = "FOLDER")]
    ui: Option<PathBuf>,

    /// Another folder of tools, next to the one in your Flab repository. Can be used several times
    #[arg(long, value_name = "FOLDER")]
    tools: Vec<PathBuf>,

    /// Only Flab's own tools, connectors, themes and workspaces, to get past a broken one
    #[arg(long)]
    safe: bool,

    /// Stop when stdin closes, so that it ends together with the program that started it
    #[arg(long)]
    until_stdin_closes: bool,

    /// Print the address as JSON
    #[arg(long)]
    json: bool,
}

impl Args {
    /// What `flab` without a command serves with.
    pub fn plain(port: u16, until_stdin_closes: bool) -> Self {
        Self {
            port,
            or_next_port: false,
            ui: None,
            tools: Vec::new(),
            safe: false,
            until_stdin_closes,
            json: false,
        }
    }
}

/// Whether this program can show anything without `--ui`.
pub fn has_page() -> bool {
    interface(None).has_page()
}

/// Who asked for the server.
#[derive(Clone, Copy)]
pub enum Front {
    /// `flab serve`: a program, a service, or somebody who opens the page themselves.
    Serve,
    /// `flab` alone: a person, who gets the page as soon as Flab listens.
    Person { browser: bool, from_menu: bool },
}

pub async fn run(core: &Core, args: &Args, front: Front) -> anyhow::Result<()> {
    // The tokens of connections go through here.
    flab_extension::keep_memory_private()?;
    let interface = match &args.ui {
        Some(folder) => Interface::folder(folder)?,
        None => interface(None),
    };
    let (token, token_file) = http::token(core)?;
    let library = args.ui.as_ref().map(|ui| ui.join("tool"));
    let tools = Tools::new(
        core.clone(),
        tools::builder(library.as_deref())?,
        Host::new(vec![std::env::current_exe()?.into(), "sandbox".into()]),
        tools::fingerprint(library.as_deref())?,
        args.tools.clone(),
        token.clone(),
        args.safe,
    )?;
    let listeners = match Listeners::bind(args.port).await {
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            match args.or_next_port && !is_own(core, args.port).await? {
                true => next_free(args.port).await?,
                false => return taken(core, args, front).await,
            }
        }
        listeners => listeners.with_context(|| format!("can't use port {}", args.port))?,
    };
    let port = listeners.port();
    let _serving = core.announce(port)?;
    // Before anything is printed, so that a Ctrl+C from then on is heard.
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    match front {
        Front::Serve => say_where(port, &token_file, args, interface.has_page())?,
        Front::Person { browser, from_menu } => {
            start::welcome(core, port, browser, from_menu, interface.has_page())?;
        }
    }

    // What somebody decided to remove while Flab wasn't running to do all of it.
    let removing = core.clone();
    tokio::spawn(async move {
        if let Err(error) = removing.finish_removals().await {
            eprintln!("flab: something isn't removed yet: {error}");
        }
    });

    // What the person wants started at a time. Each look reads the clock of the computer again, so
    // that a sleep doesn't move it.
    let timed = core.clone();
    tokio::spawn(async move {
        let mut said = None;
        loop {
            let ticked = timed.tick_end_of_day(jiff::Timestamp::now()).await;
            let problem = ticked.err().map(|error| error.to_string());
            if problem != said
                && let Some(problem) = &problem
            {
                eprintln!("flab: your end of the day can't start by itself: {problem}");
            }
            said = problem;
            tokio::time::sleep(Duration::from_secs(15)).await;
        }
    });

    let (end, ended) = oneshot::channel::<()>();
    let telling = tokio::spawn(notify::run(core.clone(), port, ended));

    let terminals = Terminals::new(
        core.clone(),
        vec![std::env::current_exe()?.into(), "terminal-shell".into()],
    );
    let served = http::serve(
        core.clone(),
        listeners,
        token,
        interface,
        tools,
        terminals.clone(),
    );
    let stopped: anyhow::Result<()> = async {
        tokio::pin!(served);
        let asks = !args.json && !args.until_stdin_closes;
        tokio::select! {
            served = &mut served => served?,
            _ = terminate.recv() => {}
            () = stdin_closed(), if args.until_stdin_closes => {}
            _ = interrupt.recv() => {
                if asks && eod::should_ask(core) {
                    // It goes on serving meanwhile, so that what it asks can be answered.
                    tokio::select! {
                        served = &mut served => served?,
                        _ = terminate.recv() => {}
                        _ = interrupt.recv() => {}
                        left = eod::before_leaving(core) => {
                            if let Err(error) = left {
                                eprintln!("flab: {error:#}");
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    .await;
    // The shells that Flab started end with it. What they leave running is named and left alone.
    // Without its arguments, which can hold a secret, because this may go into a log.
    for left in terminals.close_all().await {
        let program = left.command.split(' ').next().unwrap_or_default();
        eprintln!(
            "flab: process {} ({program}) still runs from a terminal that was closed",
            left.pid
        );
    }
    drop(end);
    // A desktop that doesn't answer doesn't hold up the end.
    let _ = tokio::time::timeout(TO_CLEAN_UP, telling).await;
    stopped
}

/// What `flab serve` says once it listens.
fn say_where(port: u16, token_file: &Path, args: &Args, has_page: bool) -> anyhow::Result<()> {
    let url = format!("http://127.0.0.1:{port}");
    let mut out = io::stdout();
    if args.json {
        writeln!(out, "{}", json!({"url": url, "token_file": token_file}))?;
        return Ok(());
    }
    writeln!(out, "Flab is listening on {url}")?;
    if has_page {
        writeln!(out, "Open it in your browser with: flab open")?;
    } else {
        writeln!(
            out,
            "This build has no page for your browser. Choose one with --ui"
        )?;
    }
    writeln!(
        out,
        "If the page doesn't work: http://localhost:{port}/recovery"
    )?;
    if args.safe {
        writeln!(
            out,
            "With --safe: only Flab's own tools, connectors, themes and workspaces"
        )?;
    }
    writeln!(out, "Programs need the token in {}", token_file.display())?;
    Ok(())
}

/// Somebody has the port. If it's a Flab of this data folder, that is the one that was wanted.
/// Otherwise another program has it, and the person gets the command for another port.
async fn taken(core: &Core, args: &Args, front: Front) -> anyhow::Result<()> {
    let port = args.port;
    if is_own(core, port).await? {
        return match front {
            Front::Serve => {
                bail!("Flab is running already at http://localhost:{port}. To open it, run `flab`")
            }
            Front::Person { browser, from_menu } => start::running(core, port, browser, from_menu),
        };
    }
    let free = free_port_after(port).await;
    let command = match front {
        Front::Serve if args.safe => format!("flab serve --safe --port {free}"),
        Front::Serve => format!("flab serve --port {free}"),
        Front::Person { browser: true, .. } => format!("flab --port {free}"),
        Front::Person { browser: false, .. } => format!("flab --no-browser --port {free}"),
    };
    bail!(
        "can't use port {port}: another program has it. Start Flab on another one with `{command}`"
    )
}

/// Whether a Flab of this data folder has the port. One that just took it says so a moment later.
async fn is_own(core: &Core, port: u16) -> anyhow::Result<bool> {
    for _ in 0..10 {
        if core.ports()?.contains(&port) {
            return Ok(true);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(false)
}

async fn next_free(port: u16) -> io::Result<Listeners> {
    for next in (1..=20).filter_map(|step| port.checked_add(step)) {
        if let Ok(listeners) = Listeners::bind(next).await {
            return Ok(listeners);
        }
    }
    Listeners::bind(0).await
}

async fn free_port_after(port: u16) -> u16 {
    for next in (1..=20).filter_map(|step| port.checked_add(step)) {
        if Listeners::bind(next).await.is_ok() {
            return next;
        }
    }
    port.wrapping_sub(1)
}

async fn stdin_closed() {
    let (sender, closed) = oneshot::channel();
    // Not with tokio, which would wait for this when the program ends.
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
        let _ = sender.send(());
    });
    let _ = closed.await;
}
