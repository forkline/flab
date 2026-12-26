use std::io::{self, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Context;
use flab_core::Core;
use flab_core::http::{self, Listeners};
use flab_core::interface::{BuiltIn, Interface};
use flab_core::tools::Tools;
use flab_extension::Host;
use serde_json::json;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::oneshot;

use crate::{eod, tools};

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

/// Offer Flab to your browser and to other programs on this machine
///
/// Open it with `flab open`. Stopping it doesn't stop any run. If you press Ctrl+C on a day on which
/// your end of the day hasn't run, it asks first. A second Ctrl+C stops it at once.
#[derive(clap::Args)]
pub struct Args {
    /// 0 takes any free port
    #[arg(long, default_value_t = 7373)]
    port: u16,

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

pub async fn run(core: &Core, args: &Args) -> anyhow::Result<()> {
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
    let listeners = Listeners::bind(args.port).await;
    let listeners = listeners.with_context(|| format!("can't use port {}", args.port))?;
    let port = listeners.port();
    let _serving = core.announce(port)?;
    let url = format!("http://127.0.0.1:{port}");
    // Before anything is printed, so that a Ctrl+C from then on is heard.
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut out = io::stdout();
    if args.json {
        writeln!(out, "{}", json!({"url": url, "token_file": token_file}))?;
    } else {
        writeln!(out, "Flab is listening on {url}")?;
        if interface.has_page() {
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

    let served = http::serve(core.clone(), listeners, token, interface, tools);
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

async fn stdin_closed() {
    let (sender, closed) = oneshot::channel();
    // Not with tokio, which would wait for this when the program ends.
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut io::sink());
        let _ = sender.send(());
    });
    let _ = closed.await;
}
