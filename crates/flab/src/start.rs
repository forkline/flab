//! `flab` without a command: start Flab if it isn't running, and open it in the browser. See
//! `docs/decisions/0027-signing-in-a-page.md#one-command`.

use std::io::{self, Write};
use std::process::Child;
use std::time::Instant;

use flab_core::{Core, LINK_LIFE, Link};

use crate::{open, serve};

// Not a doc comment: clap would take it for what `flab` says about itself.
#[derive(clap::Args)]
pub struct Args {
    /// The port to start Flab on, or of the running one to open [default: 7373]
    #[arg(long)]
    port: Option<u16>,

    /// Don't open a browser, only print the link
    #[arg(long)]
    no_browser: bool,

    /// Stop when stdin closes, as `flab serve` can
    #[arg(long, hide = true)]
    until_stdin_closes: bool,
}

pub async fn run(core: &Core, args: &Args) -> anyhow::Result<()> {
    let browser = !args.no_browser;
    let ports = core.ports()?;
    if !ports.is_empty() {
        return running(core, open::choose(&ports, args.port)?, browser);
    }
    let serving = serve::Args::plain(args.port.unwrap_or(7373), args.until_stdin_closes);
    serve::run(core, &serving, serve::Front::Person { browser }).await
}

/// Opens the Flab that is served already.
pub fn running(core: &Core, port: u16, browser: bool) -> anyhow::Result<()> {
    let link = core.new_link(port)?;
    let mut out = io::stdout();
    let already = format!("Flab is already running at http://localhost:{port}.");
    if browser && open::has_desktop() {
        match open::browser(core.data(), &link) {
            Ok(_) => return Ok(writeln!(out, "{already} Opening it in your browser.")?),
            Err(error) => eprintln!("Couldn't start a browser: {error:#}"),
        }
    }
    writeln!(out, "{already}")?;
    open::say_link(&mut out, &link)?;
    open::say_more(&mut out, port)?;
    Ok(())
}

/// What `flab` says once it listens, and the browser that it opens then. Nothing that goes wrong
/// with the browser stops Flab.
pub fn welcome(core: &Core, port: u16, browser: bool, has_page: bool) -> anyhow::Result<()> {
    let mut out = io::stdout();
    writeln!(out, "Flab is running at http://localhost:{port}")?;
    if !has_page {
        writeln!(
            out,
            "This build has no page for your browser. Choose one with `flab serve --ui`"
        )?;
    }
    match core.new_link(port) {
        Ok(link) => sign_in(core, port, link, browser)?,
        Err(error) => eprintln!("flab: {error}. Try `flab open` in another terminal"),
    }
    writeln!(out, "Ctrl+C here stops Flab. Runs go on without it.")?;
    Ok(())
}

fn sign_in(core: &Core, port: u16, link: Link, browser: bool) -> io::Result<()> {
    let mut out = io::stdout();
    if browser && open::has_desktop() {
        match open::browser(core.data(), &link) {
            Ok(child) => {
                writeln!(
                    out,
                    "Opening it in your browser. To open it again, run `flab` in another terminal."
                )?;
                watch(child, port, link);
                return Ok(());
            }
            Err(error) => eprintln!("Couldn't start a browser: {error:#}"),
        }
    }
    open::say_link(&mut out, &link)?;
    open::say_more(&mut out, port)
}

/// A program that opens browsers can start and then find none. It ends with a failure soon, while
/// the link still works.
fn watch(mut browser: Child, port: u16, link: Link) {
    let started = Instant::now();
    // Not with tokio, which would wait for this when the program ends.
    std::thread::spawn(move || {
        let failed = browser.wait().is_ok_and(|ended| !ended.success());
        if failed && started.elapsed() < LINK_LIFE.unsigned_abs() {
            eprintln!("The browser didn't open.");
            let mut out = io::stdout().lock();
            // Nobody may be reading any more.
            let _ = open::say_link(&mut out, &link).and_then(|()| open::say_more(&mut out, port));
        }
    });
}
