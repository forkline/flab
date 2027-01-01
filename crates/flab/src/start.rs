//! `flab` without a command: open Flab in its own window, or in the browser where there is none. See
//! `docs/decisions/0108-the-desktop-app.md`.

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::Child;
use std::time::Instant;

use anyhow::anyhow;
use flab_core::{Core, LINK_LIFE, Link};

use crate::window::{self, About, Shown};
use crate::{desktop, open, serve};

// Not a doc comment: clap would take it for what `flab` says about itself.
#[derive(clap::Args)]
pub struct Args {
    /// The port to start Flab on, or of the running one to open [default: 7373]
    #[arg(long)]
    port: Option<u16>,

    /// Open your browser instead of Flab's own window, and serve Flab in this terminal
    #[arg(long, conflicts_with = "no_browser")]
    browser: bool,

    /// Open nothing, only print the link
    #[arg(long)]
    no_browser: bool,

    /// Stop when stdin closes, as `flab serve` can
    #[arg(long, hide = true)]
    until_stdin_closes: bool,

    /// Started by the entry in the applications menu, where there is no terminal
    #[arg(long, hide = true)]
    from_menu: bool,

    /// `PATH` is that of the login shell already
    #[arg(long, hide = true)]
    path_asked: bool,
}

impl Args {
    pub fn started_from_menu(&self) -> bool {
        self.from_menu
    }
}

pub async fn run(core: &Core, args: &Args, folder: Option<&OsString>) -> anyhow::Result<()> {
    let folder = folder.map(window::folder).transpose()?;
    let ports = core.ports()?;
    let running = match ports.is_empty() {
        true => None,
        false => Some(open::choose(&ports, args.port)?),
    };
    // A build without a page has nothing to show.
    let has_page = running.is_some() || serve::has_page();
    if !args.browser && !args.no_browser && !args.until_stdin_closes && has_page {
        let about = folder.as_deref().map_or(About::Flab, About::Folder);
        match window::show(core, args.port, &about, window::token())? {
            Shown::Not(Some(why)) => {
                let instead = format!("Flab opens in your browser, not in its own window: {why}.");
                match args.from_menu {
                    true => desktop::note(&instead),
                    false => eprintln!("{instead}"),
                }
            }
            Shown::Not(None) => {}
            shown => return say_shown(&shown, args.port),
        }
    }
    let browser = !args.no_browser;
    let running = running.or(running_now(core, args.port)?);
    let port = running.or(args.port).unwrap_or(7373);
    if let Some(folder) = folder.as_deref().filter(|_| port != 0) {
        let address = window::address(core, port, folder)?;
        println!("Once you're signed in, this address is about the folder: {address}");
    }
    match running {
        Some(port) => self::running(core, port, browser, args.from_menu),
        None => {
            let serving = serve::Args::plain(port, args.until_stdin_closes);
            let front = serve::Front::Person {
                browser,
                from_menu: args.from_menu,
            };
            serve::run(core, &serving, front).await
        }
    }
}

/// While the window was tried, somebody else may have started Flab.
fn running_now(core: &Core, port: Option<u16>) -> anyhow::Result<Option<u16>> {
    let ports = core.ports()?;
    match ports.is_empty() {
        true => Ok(None),
        false => Ok(Some(open::choose(&ports, port)?)),
    }
}

fn say_shown(shown: &Shown, wanted: Option<u16>) -> anyhow::Result<()> {
    let mut out = io::stdout();
    let port = match shown {
        Shown::Opened { port } => {
            writeln!(out, "Flab is open in its own window.")?;
            *port
        }
        Shown::Focused { port } => {
            writeln!(
                out,
                "Flab is open already. If its window didn't come to the front, look for it among \
                 your windows."
            )?;
            *port
        }
        Shown::Not(_) => return Ok(()),
    };
    if wanted.is_some_and(|wanted| wanted != port) {
        writeln!(out, "It is the Flab at http://localhost:{port}.")?;
    }
    Ok(())
}

/// Opens the Flab that is served already.
pub fn running(core: &Core, port: u16, browser: bool, from_menu: bool) -> anyhow::Result<()> {
    let link = core.new_link(port)?;
    let mut out = io::stdout();
    let already = format!("Flab is already running at http://localhost:{port}.");
    if browser && open::has_desktop() {
        match open::browser(core.data(), &link, window::token().as_deref()) {
            Ok(_) => return Ok(writeln!(out, "{already} Opening it in your browser.")?),
            Err(error) if from_menu => return Err(nowhere(&error)),
            Err(error) => eprintln!("Couldn't start a browser: {error:#}"),
        }
    }
    writeln!(out, "{already}")?;
    open::say_link(&mut out, &link)?;
    open::say_more(&mut out, port)?;
    Ok(())
}

/// Started from the menu, a link that is only printed reaches nobody.
fn nowhere(error: &anyhow::Error) -> anyhow::Error {
    anyhow!(
        "Flab opened neither a window of its own nor a browser ({error:#}). Run `flab` in a \
         terminal, which prints a link."
    )
}

/// What `flab` says once it listens, and the browser that it opens then. Nothing that goes wrong
/// with the browser stops Flab.
pub fn welcome(
    core: &Core,
    port: u16,
    browser: bool,
    from_menu: bool,
    has_page: bool,
) -> anyhow::Result<()> {
    let mut out = io::stdout();
    writeln!(out, "Flab is running at http://localhost:{port}")?;
    if !has_page {
        writeln!(
            out,
            "This build has no page for your browser. Choose one with `flab serve --ui`"
        )?;
    }
    match core.new_link(port) {
        Ok(link) => sign_in(core, port, link, browser, from_menu)?,
        Err(error) => eprintln!("flab: {error}. Try `flab open` in another terminal"),
    }
    writeln!(out, "Ctrl+C here stops Flab. Runs go on without it.")?;
    Ok(())
}

fn sign_in(
    core: &Core,
    port: u16,
    link: Link,
    browser: bool,
    from_menu: bool,
) -> anyhow::Result<()> {
    let mut out = io::stdout();
    if browser && open::has_desktop() {
        match open::browser(core.data(), &link, window::token().as_deref()) {
            Ok(child) => {
                writeln!(
                    out,
                    "Opening it in your browser. To open it again, run `flab` in another terminal."
                )?;
                watch(child, port, link, from_menu);
                return Ok(());
            }
            Err(error) if from_menu => return Err(nowhere(&error)),
            Err(error) => eprintln!("Couldn't start a browser: {error:#}"),
        }
    }
    open::say_link(&mut out, &link)?;
    Ok(open::say_more(&mut out, port)?)
}

/// A program that opens browsers can start and then find none. It ends with a failure soon, while
/// the link still works.
fn watch(mut browser: Child, port: u16, link: Link, from_menu: bool) {
    let started = Instant::now();
    // Not with tokio, which would wait for this when the program ends.
    std::thread::spawn(move || {
        let failed = browser.wait().is_ok_and(|ended| !ended.success());
        if failed && from_menu && started.elapsed() < LINK_LIFE.unsigned_abs() {
            desktop::tell(
                "Flab opened neither a window of its own nor a browser. Run `flab` in a \
                 terminal, which prints a link.",
            );
        } else if failed && started.elapsed() < LINK_LIFE.unsigned_abs() {
            eprintln!("The browser didn't open.");
            let mut out = io::stdout().lock();
            // Nobody may be reading any more.
            let _ = open::say_link(&mut out, &link).and_then(|()| open::say_more(&mut out, port));
        }
    });
}
