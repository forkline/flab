//! Opens Flab's own window, which is another program, `flab-app`. See
//! `docs/decisions/0108-the-desktop-app.md`.
//!
//! `flab` has nothing of it inside, because a server without a desktop has no WebKit. Wherever the
//! window can't open, the browser does.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail};
use flab_core::desktop::{APP, app_program};
use flab_core::{Core, DATA_DIR};
use flab_local::app::{CACHE, ConversationId, Place, Reply, TO_START, Wish, place_of};

/// How long the app gives the Flab that it started to end.
const TO_END_ITS_FLAB: Duration = Duration::from_secs(10);

/// Where a program finds the token for its window: on Wayland, and on X11 or for older programs.
const TOKENS: [&str; 2] = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

/// What became of it.
pub enum Shown {
    Opened {
        port: u16,
    },
    /// It was open already.
    Focused {
        port: u16,
    },
    /// There is no window, and why, if that is worth a sentence.
    Not(Option<String>),
}

/// Opens the window of this folder, or the one without a folder. If it is open already, it comes to
/// the front as far as the desktop allows that.
pub fn show(core: &Core, port: Option<u16>, folder: Option<&Path>) -> anyhow::Result<Shown> {
    show_wish(core, port, || {
        Ok(Wish {
            folder: folder.map(|folder| named(core, folder)).transpose()?,
            token: token(),
            conversation: None,
        })
    })
}

/// Shows a conversation in the window where it is open already, or else in the one without a folder.
/// With the token, it can come to the front.
pub fn show_conversation(
    core: &Core,
    port: u16,
    conversation: ConversationId,
    token: Option<String>,
) -> anyhow::Result<Shown> {
    show_wish(core, Some(port), || {
        Ok(Wish {
            folder: None,
            token,
            conversation: Some(conversation),
        })
    })
}

fn show_wish(
    core: &Core,
    port: Option<u16>,
    wish: impl FnOnce() -> anyhow::Result<Wish>,
) -> anyhow::Result<Shown> {
    let program = match program() {
        Ok(program) => program,
        Err(why) => return Ok(Shown::Not(why)),
    };
    let wish = wish()?;
    let place = Place::new(core.data())?;
    // Two that start at the same moment take turns, and the second one finds the app of the first.
    let Some(_alone) = place.start_alone(TO_START * 2)? else {
        let why = "another `flab` is still opening the window";
        return Ok(Shown::Not(Some(why.to_owned())));
    };
    let reply = match place.ask(&wish) {
        Ok(Some(reply)) => reply,
        Ok(None) => {
            let none_ran = core.ports()?.is_empty();
            let reply = start(core, &program, &place, port, &wish)?;
            // An app that fails can say so before the Flab that it started has ended. That one
            // would be taken for a running one, and would end under the browser.
            if none_ran && matches!(reply, Reply::Problem(_)) {
                until_none_runs(core)?;
            }
            reply
        }
        Err(error) => return Ok(Shown::Not(Some(why_no_answer(&error)))),
    };
    Ok(match reply {
        Reply::Opened { port } => Shown::Opened { port },
        Reply::Focused { port } => Shown::Focused { port },
        Reply::Problem(why) => Shown::Not(Some(why)),
    })
}

/// Has the window's program ask a question that only says this, and waits until it is closed. For
/// what nothing else would show. Whether it could.
pub fn say(text: &str) -> bool {
    let Ok(program) = program() else {
        return false;
    };
    let said = Command::new(program)
        .args(["--say", text])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    said.is_ok_and(|said| said.success())
}

/// Waits until no Flab serves the data folder, but not for long: one that stays is somebody else's.
fn until_none_runs(core: &Core) -> anyhow::Result<()> {
    let since = Instant::now();
    while !core.ports()?.is_empty() && since.elapsed() < TO_END_ITS_FLAB {
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// The app runs, so this doesn't start another one.
fn why_no_answer(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::TimedOut => "the window that is open doesn't answer".to_owned(),
        _ => format!("the app of the window can't be asked: {error}"),
    }
}

/// The folder that stands for this one, as an address can name it.
fn named(core: &Core, folder: &Path) -> anyhow::Result<String> {
    let folder = core.folder_of_window(folder)?.into_os_string();
    folder.into_string().map_err(|folder| {
        let folder = folder.display();
        anyhow!("{folder} isn't written in UTF-8, so no address can name it")
    })
}

/// Where a browser finds what the window of this folder would show. The link that signs in has no
/// room for it.
pub fn address(core: &Core, port: u16, folder: &Path) -> anyhow::Result<String> {
    let place = place_of(&named(core, folder)?);
    Ok(format!("http://localhost:{port}/#{place}"))
}

/// The program of the window, or why there can't be one.
fn program() -> Result<PathBuf, Option<String>> {
    let set = |name: &str| env::var_os(name).is_some_and(|value| !value.is_empty());
    if env::var_os(APP).is_some_and(|chosen| chosen.is_empty()) {
        return Err(None);
    }
    // What `flab` prints then says enough.
    if !set("DISPLAY") && !set("WAYLAND_DISPLAY") {
        return Err(None);
    }
    if set("SSH_CONNECTION") {
        let why = "you're connected over SSH, where Flab opens no window of its own";
        return Err(Some(why.to_owned()));
    }
    app_program()
}

/// What the desktop gave to whoever pressed something, if that was how this started. A terminal
/// usually has none.
fn token() -> Option<String> {
    TOKENS
        .into_iter()
        .find_map(|name| env::var(name).ok().filter(|token| !token.is_empty()))
}

/// Starts the app and waits until its window is there. The app makes a session of its own, so it goes
/// on when the terminal is closed.
fn start(
    core: &Core,
    program: &Path,
    place: &Place,
    port: Option<u16>,
    wish: &Wish,
) -> anyhow::Result<Reply> {
    // One log for each start, and the one before it.
    let log = place.log();
    let _ = fs::rename(&log, log.with_extension("before"));
    let mut private = File::options();
    let file = private.create(true).append(true).mode(0o600).open(&log)?;

    let mut command = Command::new(program);
    command.arg("--flab").arg(env::current_exe()?);
    command.arg("--data").arg(core.data());
    if let Some(port) = port {
        command.arg("--port").arg(port.to_string());
    }
    if let Some(folder) = &wish.folder {
        command.arg("--folder").arg(folder);
    }
    if let Some(conversation) = &wish.conversation {
        command.arg("--conversation");
        command.arg(String::from(conversation.clone()));
    }
    if let Some(cache) = env::var_os(CACHE) {
        command.arg("--cache").arg(cache);
    }
    command.env(DATA_DIR, core.data());
    command.env(CACHE, place.cache()?);
    for (name, _) in env::vars_os() {
        if is_switch(&name) {
            command.env_remove(name);
        }
    }
    // Each is for one press, so never the one that this program was started with for another.
    for name in TOKENS {
        match &wish.token {
            Some(token) => command.env(name, token),
            None => command.env_remove(name),
        };
    }
    // It would keep the folder of the terminal in use.
    command.current_dir("/");
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(file)
        .spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) => return Ok(Reply::Problem(format!("{}: {error}", program.display()))),
    };
    if let Some(reply) = first_word(&mut child) {
        // Whoever serves Flab goes on for long, and would keep an app that ended as a zombie.
        thread::spawn(move || child.wait());
        return Ok(reply);
    }
    // It ended without a word, or it hangs. It is the child of this process.
    if matches!(child.try_wait(), Ok(None)) {
        child.kill()?;
        child.wait()?;
        return Ok(Reply::Problem("it didn't open in time".to_owned()));
    }
    let said = fs::read(&log).unwrap_or_default();
    Ok(Reply::Problem(why_it_ended(&String::from_utf8_lossy(
        &said,
    ))))
}

/// Switches of WebKit and Tauri that are for their developers. They take the sandbox away, or let
/// another program steer the window.
fn is_switch(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    ["WEBKIT_DISABLE_SANDBOX", "WEBKIT_INSPECTOR", "TAURI_"]
        .iter()
        .any(|switch| name.starts_with(switch))
}

/// The one line that the app says to this program.
fn first_word(child: &mut Child) -> Option<Reply> {
    let stdout = child.stdout.take()?;
    let (sender, said) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(stdout.take(64 * 1024)).read_line(&mut line);
        let _ = sender.send(read.ok().and_then(|_| serde_json::from_str(&line).ok()));
    });
    match said.recv_timeout(TO_START) {
        Ok(Some(reply)) => Some(reply),
        Ok(None) => {
            // Its end is a moment away.
            for _ in 0..100 {
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            None
        }
        Err(_) => None,
    }
}

/// In words for a person, from what the system's loader or WebKit printed.
fn why_it_ended(said: &str) -> String {
    let has = |words: &[&str]| words.iter().any(|word| said.contains(word));
    if has(&[
        "error while loading shared libraries",
        "cannot open shared object",
    ]) {
        let missing = said
            .split_whitespace()
            .find(|word| word.contains(".so"))
            .map(|word| word.trim_end_matches(':'));
        let missing = missing
            .map(|missing| format!(", {missing}"))
            .unwrap_or_default();
        // It brings GTK and the sandbox with it, so this is enough for any of them.
        return format!(
            "a library of the system is missing{missing}, which comes with libwebkit2gtk-4.1-0 on \
             Debian and Ubuntu, webkit2gtk4.1 on Fedora and webkit2gtk-4.1 on Arch"
        );
    }
    if has(&["undefined symbol", "symbol lookup error", "version `GLIBC"]) {
        return "the WebKitGTK or the C library of this system is too old for it".to_owned();
    }
    if has(&["bwrap", "xdg-dbus-proxy", "Sandbox", "sandbox"]) {
        return "WebKit's sandbox doesn't start on this system, and Flab opens no window without it"
            .to_owned();
    }
    let last = said.lines().map(str::trim).rfind(|line| !line.is_empty());
    match last {
        Some(last) => format!("its program ended: {last}"),
        None => "its program ended without a word".to_owned(),
    }
}

/// A folder that somebody typed after `flab`. Relative ones and links lead to the real one.
pub fn folder(typed: &OsString) -> anyhow::Result<PathBuf> {
    let path = Path::new(typed);
    let shown = path.display();
    let full = match fs::canonicalize(path) {
        Ok(full) => full,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            bail!("there is no folder {shown}")
        }
        Err(error) => bail!("{shown}: {error}"),
    };
    if !full.is_dir() {
        bail!("{shown} is a file. `flab` opens folders");
    }
    Ok(full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn why_the_window_is_missing_is_one_sentence() {
        for (said, why) in [
            (
                "flab-app: error while loading shared libraries: libwebkit2gtk-4.1.so.0: cannot \
                 open shared object file: No such file or directory\n",
                "a library of the system is missing, libwebkit2gtk-4.1.so.0, which comes with \
                 libwebkit2gtk-4.1-0 on Debian and Ubuntu, webkit2gtk4.1 on Fedora and \
                 webkit2gtk-4.1 on Arch",
            ),
            (
                "flab-app: symbol lookup error: undefined symbol: webkit_settings_get_all_features",
                "the WebKitGTK or the C library of this system is too old for it",
            ),
            (
                "bwrap: setting up uid map: Permission denied\n",
                "WebKit's sandbox doesn't start on this system, and Flab opens no window without it",
            ),
            ("one\n\nlast\n\n", "its program ended: last"),
            ("", "its program ended without a word"),
        ] {
            assert_eq!(why_it_ended(said), why);
        }
    }
}
