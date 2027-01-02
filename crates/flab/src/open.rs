use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::{env, fs};

use anyhow::{Context, bail};
use flab_core::{Core, LINK_LIFE, Link};

/// Open Flab in your browser
///
/// Flab has to be running: `flab` starts it and opens it in one step. The browser gets a link that
/// signs in one page and works once. The environment variable `FLAB_BROWSER` can name another program
/// to open it with.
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
    let port = choose(&core.ports()?, args.port)?;
    let link = core.new_link(port)?;
    let desktop = has_desktop();
    if !args.no_browser
        && desktop
        && let Err(error) = browser(core.data(), &link)
    {
        eprintln!("Couldn't start a browser: {error:#}");
    }
    let mut out = io::stdout();
    if args.json {
        writeln!(out, "{}", serde_json::to_string(&link)?)?;
    } else {
        say_link(&mut out, &link)?;
        if !desktop {
            say_more(&mut out, port)?;
        }
    }
    Ok(())
}

/// The link, for somebody to open.
pub fn say_link(out: &mut impl Write, link: &Link) -> io::Result<()> {
    let minutes = LINK_LIFE.as_mins();
    writeln!(
        out,
        "This link opens Flab. It works once, within {minutes} minutes:"
    )?;
    writeln!(out, "{}", link.url)
}

/// Where to get the next link, and how to use one from another computer.
pub fn say_more(out: &mut impl Write, port: u16) -> io::Result<()> {
    writeln!(out, "`flab open` makes another one.")?;
    if !has_desktop() && set("SSH_CONNECTION") {
        // The page only works with the same port on both sides.
        writeln!(
            out,
            "You're connected over SSH. Run this on your own computer, with the name that you \
             reach this one by, and then open the link there:"
        )?;
        writeln!(out, "ssh -L {port}:localhost:{port} <host>")?;
    }
    Ok(())
}

fn set(variable: &str) -> bool {
    env::var_os(variable).is_some_and(|value| !value.is_empty())
}

/// Whether there is something to open a browser on. A browser that `FLAB_BROWSER` names is tried in
/// any case, and on Windows with WSL there is the one of Windows.
pub fn has_desktop() -> bool {
    !cfg!(target_os = "linux")
        || [
            "FLAB_BROWSER",
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "WSL_DISTRO_NAME",
            "WSL_INTEROP",
        ]
        .into_iter()
        .any(set)
}

/// Only a port that Flab really is on. Whoever else listens there would get the code.
pub fn choose(ports: &[u16], wanted: Option<u16>) -> anyhow::Result<u16> {
    match (wanted, ports) {
        (_, []) => bail!("Flab isn't running. Run `flab`, which starts it and opens it"),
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
pub fn browser(data: &Path, link: &Link) -> anyhow::Result<Child> {
    let page = write_page(&data.join("opening"), &link.url)?;
    let browser = env::var_os("FLAB_BROWSER").filter(|browser| !browser.is_empty());
    let browser = browser.unwrap_or_else(|| OsString::from("xdg-open"));
    // Ctrl-C in this terminal doesn't reach a process group of its own.
    let child = Command::new(&browser)
        .arg(page)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| browser.display().to_string())?;
    Ok(child)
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
    let url = escaped(url);
    write!(
        page,
        "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Flab</title>\n\
         <meta http-equiv=\"refresh\" content=\"0; url={url}\">\n<a href=\"{url}\">Open Flab</a>\n"
    )?;
    Ok(page.into_temp_path().keep()?)
}

/// For a text or a quoted attribute of HTML. The link has the code that signs a page in, so nothing
/// in it may become markup of that page.
fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    let text = text.replace('>', "&gt;").replace('"', "&quot;");
    text.replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_in_a_link_becomes_markup_of_the_page_that_leads_to_it() {
        let folder = tempfile::tempdir().unwrap();
        let url = r#"http://localhost:1/#code/x"><img src=y onerror='z'>&amp"#;
        let page = fs::read_to_string(write_page(folder.path(), url).unwrap()).unwrap();
        assert!(!page.contains("<img"), "{page}");
        let escaped =
            "http://localhost:1/#code/x&quot;&gt;&lt;img src=y onerror=&#39;z&#39;&gt;&amp;amp";
        assert!(
            page.contains(&format!("content=\"0; url={escaped}\"")),
            "{page}"
        );
        assert!(page.contains(&format!("href=\"{escaped}\"")), "{page}");
    }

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
