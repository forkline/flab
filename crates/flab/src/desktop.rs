//! Flab in the applications menu: `flab desktop`, and what is different when Flab is started from
//! there. Then there is no terminal that would show anything, and `PATH` is that of the desktop
//! session, which often lacks what the shell adds. See `docs/decisions/0108-the-desktop-app.md`.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder, File};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use flab_core::desktop::{FROM_MENU, Menu};
use flab_core::tools::IN_TOOL;
use flab_local::app::Place;

use crate::window;

/// The switch of the second start, which has the `PATH` of the shell.
const PATH_ASKED: &str = "--path-asked";
/// How long the login shell may take. A person waits for their window meanwhile.
const SHELL_LIMIT: Duration = Duration::from_secs(5);
/// More than any environment is.
const MOST_SAID: usize = 4 * 1024 * 1024;
/// What happened at the last start from the menu, in the folder of the window.
const LOG: &str = "menu.log";

/// Add Flab to your applications menu
///
/// Writes an entry and an icon in ~/.local/share, or in $XDG_DATA_HOME. Started from there, Flab asks
/// your login shell for PATH, so that it finds the programs that you find in a terminal.
#[derive(clap::Args)]
pub struct Args {
    /// Take it out again
    #[arg(long)]
    remove: bool,
}

pub fn run(args: &Args) -> anyhow::Result<()> {
    let menu = Menu::here()?;
    let mut out = io::stdout();
    if args.remove {
        let done = menu.remove()?;
        for why in &done.left {
            eprintln!("Left as it is: {why}.");
        }
        let after = if done.removed { " any more" } else { "" };
        writeln!(out, "Flab isn't in your applications menu{after}.")?;
    } else {
        menu.add()?;
        let program = menu.program().display();
        writeln!(
            out,
            "Flab is in your applications menu. It starts {program}."
        )?;
        writeln!(out, "`flab desktop --remove` takes it out again.")?;
    }
    Ok(())
}

/// When Flab starts: its entry gets this program if the one that it names is gone.
pub fn repair() {
    if env::var_os(IN_TOOL).is_some() {
        return;
    }
    match Menu::here().and_then(|menu| menu.repair()) {
        Ok(Some(old)) => eprintln!(
            "Flab's entry in your applications menu starts this program now, not {}.",
            old.display()
        ),
        Ok(None) => {}
        Err(error) => {
            eprintln!("flab: its entry in your applications menu stays as it is: {error}");
        }
    }
}

/// The first thing that a start from the menu does: it starts this program again, with the `PATH` of
/// the person's login shell. Where that fails, it goes on with the `PATH` that it has.
pub fn with_the_shells_path(args: &[OsString]) {
    if args.first().is_none_or(|first| first != FROM_MENU)
        || args.iter().any(|arg| arg == PATH_ASKED)
    {
        return;
    }
    if let Some(log) = log_file() {
        let _ = fs::remove_file(log);
    }
    let path = login_shell().and_then(|shell| path_of(&shell, SHELL_LIMIT));
    let program = match env::current_exe() {
        Ok(program) => program,
        Err(error) => return note(&format!("PATH stays as the desktop gave it: {error}.")),
    };
    let mut again = Command::new(program);
    again.args(args).arg(PATH_ASKED);
    match path {
        Ok(path) => {
            again.env("PATH", path);
        }
        Err(why) => note(&format!("PATH stays as the desktop gave it: {why}.")),
    }
    // It only comes back if it failed.
    let error = again.exec();
    note(&format!("PATH stays as the desktop gave it: {error}."));
}

/// The shell that the desktop names, or else the one of the person's account.
fn login_shell() -> Result<PathBuf, String> {
    let named = env::var_os("SHELL").map(PathBuf::from);
    if let Some(shell) = named.filter(|shell| shell.is_absolute()) {
        return Ok(shell);
    }
    let own = fs::metadata("/proc/self").map(|about| about.uid());
    let accounts = fs::read_to_string("/etc/passwd").unwrap_or_default();
    let shell = own.ok().and_then(|own| {
        accounts.lines().find_map(|line| {
            let fields: Vec<_> = line.split(':').collect();
            let [_, _, uid, _, _, _, shell] = fields[..] else {
                return None;
            };
            (uid.parse() == Ok(own) && shell.starts_with('/')).then(|| PathBuf::from(shell))
        })
    });
    shell.ok_or_else(|| "nothing says which your login shell is".to_owned())
}

/// `PATH` as a login shell that somebody types in has it, which is where version managers add to it.
/// Shells print greetings, so what counts is between two marks. It is read from the environment of a
/// program that the shell starts, which is the same for bash, zsh and fish.
fn path_of(shell: &Path, limit: Duration) -> Result<OsString, String> {
    let until = Instant::now() + limit;
    let shown = shell.display();
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.map_or(0, |since| since.as_nanos());
    let mark = format!("flab-{}-{now}", std::process::id());
    let print = format!("command printf %s {mark}");
    let script = format!("{print}; command cat /proc/self/environ; {print}");
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("your shell {shown} doesn't start: {error}"))?;
    let mut stdout = child.stdout.take().expect("it is piped");
    let (sender, said) = mpsc::channel();
    // What the shell started can keep the pipe open, so this doesn't wait for its end.
    thread::spawn(move || {
        let mut all = Vec::new();
        let mut some = [0; 4096];
        let found = loop {
            match stdout.read(&mut some) {
                Ok(0) | Err(_) => break None,
                Ok(read) => all.extend_from_slice(&some[..read]),
            }
            if let Some(found) = between(&all, mark.as_bytes()) {
                break Some(found.to_vec());
            }
            if all.len() > MOST_SAID {
                break None;
            }
        };
        let _ = sender.send(found);
    });
    let said = said.recv_timeout(until.saturating_duration_since(Instant::now()));
    while matches!(child.try_wait(), Ok(None)) && Instant::now() < until {
        thread::sleep(Duration::from_millis(10));
    }
    // It is the child of this process.
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
    let variables = match said {
        Ok(Some(variables)) => variables,
        Ok(None) => return Err(format!("your shell {shown} didn't say it")),
        Err(_) => {
            let seconds = limit.as_secs();
            return Err(format!(
                "your shell {shown} didn't say it within {seconds} seconds"
            ));
        }
    };
    let path = variables
        .split(|byte| *byte == 0)
        .find_map(|variable| variable.strip_prefix(b"PATH="))
        .filter(|path| !path.is_empty());
    let path = path.ok_or_else(|| format!("your shell {shown} has none"))?;
    Ok(OsString::from_vec(path.to_vec()))
}

/// What is between the first mark and the next one.
fn between<'a>(all: &'a [u8], mark: &[u8]) -> Option<&'a [u8]> {
    let find = |from: usize| {
        let at = all[from..].windows(mark.len()).position(|one| one == mark);
        at.map(|at| from + at)
    };
    let start = find(0)? + mark.len();
    let end = find(start)?;
    Some(&all[start..end])
}

/// Started from the menu, what is wrong comes up on the screen: in a question of the window's
/// program, or else as a notification. It is in the log in any case.
pub fn tell(why: &str) {
    note(why);
    // Errors are written to follow a colon, and here each stands alone.
    let why = sentence(why);
    if window::say(&why) {
        return;
    }
    // Some notification servers read the text as markup.
    let text = why.replace('&', "&amp;").replace('<', "&lt;");
    let sent = Command::new("notify-send")
        .args(["--app-name=Flab", "--icon=flab", "--urgency=critical"])
        .args([OsStr::new("Flab couldn’t start"), OsStr::new(&text)])
        .stdin(Stdio::null())
        .status();
    if !sent.is_ok_and(|sent| sent.success()) {
        note("Neither a window nor a notification could say so.");
    }
}

/// With a capital letter and a full stop, as the question and the notification say it.
fn sentence(words: &str) -> String {
    let mut rest = words.chars();
    let first = rest.next().map(char::to_uppercase);
    let mut sentence: String = first.into_iter().flatten().chain(rest).collect();
    if !sentence.ends_with(['.', '!', '?']) {
        sentence.push('.');
    }
    sentence
}

/// Says it where a terminal or the desktop's journal would have it, and in Flab's own log.
pub fn note(text: &str) {
    eprintln!("flab: {text}");
    let Some(log) = log_file() else { return };
    let mut private = File::options();
    let file = private.create(true).append(true).mode(0o600).open(log);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{text}");
    }
}

fn log_file() -> Option<PathBuf> {
    let data = flab_core::data_dir().ok()?;
    let mut private = DirBuilder::new();
    private.recursive(true).mode(0o700).create(&data).ok()?;
    let app = Place::new(&data).ok()?.log();
    Some(app.with_file_name(LOG))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program;

    /// A shell that does this, and runs what it is asked to with `$4`.
    fn shell(dir: &Path, name: &str, does: &str) -> PathBuf {
        let path = dir.join(name);
        program::write(&path, &format!("#!/bin/sh\n{does}\n"));
        path
    }

    const LIMIT: Duration = Duration::from_secs(20);

    #[test]
    fn path_is_taken_from_between_the_greetings_of_the_shell() {
        let dir = tempfile::tempdir().unwrap();
        let greets = shell(
            dir.path(),
            "bash",
            "echo \"Welcome! PATH=/greeting\"; export PATH=\"/from/the/shell:$PATH\"\n\
             [ \"$1 $2 $3\" = \"-i -l -c\" ] && eval \"$4\"; echo Goodbye",
        );
        let path = path_of(&greets, LIMIT).unwrap();
        let first = env::split_paths(&path).next();
        assert_eq!(first, Some(PathBuf::from("/from/the/shell")));
    }

    #[test]
    fn a_shell_that_takes_too_long_is_ended() {
        let dir = tempfile::tempdir().unwrap();
        // `exec`, so that the one that sleeps is the child that is ended.
        let hangs = shell(dir.path(), "zsh", "exec sleep 600");
        let started = Instant::now();
        let why = path_of(&hangs, Duration::from_secs(1)).unwrap_err();
        assert!(why.contains("within 1 seconds"), "{why}");
        assert!(started.elapsed() < Duration::from_secs(60));
    }

    #[test]
    fn what_a_shell_leaves_running_holds_nothing_up() {
        let dir = tempfile::tempdir().unwrap();
        // It keeps the pipe open for longer than the limit, and ends by itself.
        let leaves = shell(dir.path(), "bash", "sleep 30 &\neval \"$4\"");
        let started = Instant::now();
        assert!(path_of(&leaves, LIMIT).is_ok());
        assert!(started.elapsed() < LIMIT);
    }

    #[test]
    fn a_shell_that_cannot_say_it_is_named() {
        let dir = tempfile::tempdir().unwrap();
        for (does, why) in [
            ("exit 1", "didn't say it"),
            ("echo hello", "didn't say it"),
            (
                "unset PATH; export PATH=; printf %s \"${4##* }\"; printf 'A=1\\0'; printf %s \"${4##* }\"",
                "has none",
            ),
        ] {
            let broken = shell(dir.path(), "fish", does);
            let said = path_of(&broken, LIMIT).unwrap_err();
            assert!(
                said.contains(why) && said.contains("fish"),
                "{does}: {said}"
            );
        }
        let missing = path_of(&dir.path().join("none"), LIMIT).unwrap_err();
        assert!(missing.contains("doesn't start"), "{missing}");
    }

    /// The real shells, with a home folder of their own in which they add to `PATH` as version
    /// managers do, and greet.
    #[test]
    fn real_shells_say_what_their_files_add() {
        let dir = tempfile::tempdir().unwrap();
        for (name, file, adds) in [
            (
                "bash",
                ".bash_profile",
                "echo hello\nexport PATH=\"/added:$PATH\"",
            ),
            ("zsh", ".zshrc", "echo hello\nexport PATH=\"/added:$PATH\""),
            (
                "fish",
                ".config/fish/config.fish",
                "echo hello\nset -gx PATH /added $PATH",
            ),
        ] {
            let found = env::split_paths(&env::var_os("PATH").unwrap())
                .map(|folder| folder.join(name))
                .find(|shell| shell.is_file());
            let Some(found) = found else {
                eprintln!("skipped: {name} isn't installed");
                continue;
            };
            let home = dir.path().join(name);
            let file = home.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, adds).unwrap();
            // The variables of this process stay as they are, so another shell sets them. What
            // installed packages put into /etc/bash_completion.d is left out: bash runs all of it,
            // and one that asks which processes run takes long when the computer is short of memory.
            let wrapped = shell(
                &home,
                "wrapped",
                &format!(
                    "unset ZDOTDIR XDG_CONFIG_HOME\nexport BASH_COMPLETION_COMPAT_DIR=/dev/null\n\
                     HOME='{}' exec '{}' \"$@\"",
                    home.display(),
                    found.display()
                ),
            );
            let path = path_of(&wrapped, LIMIT).unwrap_or_else(|why| panic!("{name}: {why}"));
            assert!(
                env::split_paths(&path).any(|folder| folder == Path::new("/added")),
                "{name}: {path:?}"
            );
        }
    }
}
