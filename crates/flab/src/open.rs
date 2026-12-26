use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use anyhow::{Context, bail};
use flab_core::{Core, LINK_LIFE, Link};

/// Open Flab in your browser
///
/// Flab has to be running, with `flab serve`. The browser gets a link that signs in one page and
/// works once. The environment variable `FLAB_BROWSER` can name another program to open it with.
#[derive(clap::Args)]
pub struct Args {
    /// Which Flab to open, if several are running
    #[arg(long)]
    port: Option<u16>,

    /// Only print the link
    #[arg(long)]
    no_browser: bool,

    /// Print the link as JSON
    #[arg(long)]
    json: bool,
}

pub fn run(core: &Core, args: &Args) -> anyhow::Result<()> {
    let link = core.new_link(choose(&core.ports()?, args.port)?)?;
    if !args.no_browser
        && let Err(error) = open(core.data(), &link)
    {
        eprintln!("Couldn't start a browser: {error:#}");
    }
    let mut out = io::stdout();
    if args.json {
        writeln!(out, "{}", serde_json::to_string(&link)?)?;
    } else {
        let minutes = LINK_LIFE.as_mins();
        writeln!(
            out,
            "This link opens Flab. It works once, within {minutes} minutes:"
        )?;
        writeln!(out, "{}", link.url)?;
    }
    Ok(())
}

/// Only a port that Flab really is on. Whoever else listens there would get the code.
fn choose(ports: &[u16], wanted: Option<u16>) -> anyhow::Result<u16> {
    match (wanted, ports) {
        (_, []) => bail!("Flab isn't running. Start it with `flab serve`"),
        (None, [port]) => Ok(*port),
        (Some(wanted), ports) if ports.contains(&wanted) => Ok(wanted),
        (_, ports) => {
            let ports: Vec<_> = ports.iter().map(u16::to_string).collect();
            let ports = ports.join(", ");
            bail!("Flab is running on: {ports}. Choose one of these with `--port`")
        }
    }
}

/// Starts the browser and doesn't wait for it.
///
/// Every user of this computer can see the arguments of a program. So the browser gets a file that
/// only this user can read, and the file leads to the link.
fn open(data: &Path, link: &Link) -> anyhow::Result<()> {
    let page = write_page(&data.join("opening"), &link.url)?;
    let browser = env::var_os("FLAB_BROWSER").filter(|browser| !browser.is_empty());
    let browser = browser.unwrap_or_else(|| OsString::from("xdg-open"));
    // Ctrl-C in this terminal doesn't reach a process group of its own.
    Command::new(&browser)
        .arg(page)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| browser.display().to_string())?;
    Ok(())
}

fn write_page(folder: &Path, url: &str) -> anyhow::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    for old in fs::read_dir(folder)? {
        let old = old?;
        let age = old.metadata().and_then(|file| file.modified());
        let age = age.ok().and_then(|written| written.elapsed().ok());
        if age.is_some_and(|age| age > LINK_LIFE.unsigned_abs()) {
            // Someone else may have been faster.
            let _ = fs::remove_file(old.path());
        }
    }
    // Only this user can read it.
    let mut page = tempfile::Builder::new()
        .suffix(".html")
        .tempfile_in(folder)?;
    write!(
        page,
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Flab</title>\n\
         <meta http-equiv=\"refresh\" content=\"0; url={url}\">\n<a href=\"{url}\">Open Flab</a>\n"
    )?;
    Ok(page.into_temp_path().keep()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_is_only_chosen_if_flab_is_there() {
        assert_eq!(choose(&[7373], None).unwrap(), 7373);
        assert_eq!(choose(&[7373, 8000], Some(8000)).unwrap(), 8000);
        for (ports, wanted, reason) in [
            (&[][..], None, "isn't running"),
            (&[], Some(7373), "isn't running"),
            (&[7373], Some(8000), "running on: 7373"),
            (&[7373, 8000], None, "running on: 7373, 8000"),
        ] {
            let refusal = choose(ports, wanted).unwrap_err().to_string();
            assert!(refusal.contains(reason), "{refusal}");
        }
    }
}
