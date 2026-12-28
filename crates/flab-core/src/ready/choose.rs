//! A folder dialog on the computer that runs Flab. A page can't open one, but Flab can: it has a
//! program of its own show it, `flab-app --choose-folder`, and where that one can't, `zenity` or
//! `kdialog`. See `docs/decisions/0102-first-start-without-a-tour.md`.
//!
//! The program is Flab's own child and gets only arguments, never a shell. What it prints is checked
//! like a path that somebody typed, and whoever stops waiting ends it.

use std::env;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use flab_local::app::{CHOOSE_FOLDER, CHOOSER_OPEN};
use flab_runner::asker::Asker;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::{OwnedMutexGuard, Semaphore};

use super::{LOOK_LIMIT, MOST_LOOKS, full, home, in_time, only_a_person};
use crate::desktop::{self, app_program, on_path};
use crate::{Core, Error, Result};

/// What a program says is one path, and no path is longer.
const MOST_SAID: u64 = 64 * 1024;
/// For the rest of what a program said, once it has ended. Only a program that it left behind could
/// still hold its output.
const REST: Duration = Duration::from_secs(1);
const TITLE: &str = "Choose a folder for Flab";

/// A program that can show the dialog.
#[derive(Clone, Debug)]
enum Dialog {
    /// `flab-app`, which asks GTK, and with it the desktop's own dialog where there is a portal.
    Own(PathBuf),
    Zenity(PathBuf),
    Kdialog(PathBuf),
}

/// The programs that could show a dialog here, the best first. None where there is no desktop.
fn dialogs() -> Vec<Dialog> {
    if !desktop::has_desktop() {
        return Vec::new();
    }
    let own = app_program().ok().map(Dialog::Own);
    let mut others = [
        on_path("zenity").map(Dialog::Zenity),
        on_path("kdialog").map(Dialog::Kdialog),
    ];
    let kde = env::var("XDG_CURRENT_DESKTOP")
        .is_ok_and(|desktops| desktops.split(':').any(|desktop| desktop == "KDE"));
    if kde {
        others.reverse();
    }
    own.into_iter()
        .chain(others.into_iter().flatten())
        .collect()
}

pub(super) fn can_choose() -> bool {
    !dialogs().is_empty()
}

/// The one folder dialog of a Flab, not yet shown.
pub struct FolderDialog {
    typed: String,
    dialogs: Vec<Dialog>,
    _one: OwnedMutexGuard<()>,
}

impl Core {
    /// Takes the one place for a folder dialog, which begins at what is typed in the field. Only for
    /// a person on Flab's page.
    pub fn folder_dialog(&self, typed: String, by: &Asker) -> Result<FolderDialog> {
        only_a_person(by)?;
        let dialogs = dialogs();
        if dialogs.is_empty() {
            return Err(Error::Conflict(
                "no folder dialog can open here. Type the path instead".to_owned(),
            ));
        }
        let one = self.shared.choosing.clone().try_lock_owned().map_err(|_| {
            Error::Conflict(
                "a folder dialog is open already, maybe behind a window. Choose a folder in it, or \
                 close it"
                    .to_owned(),
            )
        })?;
        Ok(FolderDialog {
            typed,
            dialogs,
            _one: one,
        })
    }
}

impl FolderDialog {
    /// Shows it and waits for the person: the full path of the folder, or nothing. Dropping this ends
    /// the dialog.
    pub async fn chosen(self) -> Result<Option<String>> {
        static GATE: LazyLock<Arc<Semaphore>> =
            LazyLock::new(|| Arc::new(Semaphore::new(MOST_LOOKS)));
        let typed = self.typed;
        // A folder on a server that is gone holds up nothing.
        let start = in_time(&GATE, LOOK_LIMIT, move || start_at(&typed, home().ok())).await;
        let start = start.unwrap_or_else(|| home().unwrap_or_else(|_| PathBuf::from("/")));
        let mut failed = Vec::new();
        for dialog in &self.dialogs {
            match dialog.show(&start).await {
                Ok(chosen) => return chosen.map(writable).transpose(),
                Err(Failed::Ended) => {
                    return Err(Error::Failed(
                        "the folder dialog ended unexpectedly. Try again, or type the path"
                            .to_owned(),
                    ));
                }
                Err(Failed::NotShown) => failed.push(dialog.name()),
            }
        }
        Err(Error::Failed(format!(
            "no folder dialog opened here: {} couldn't show one. Type the path instead",
            failed.join(" and ")
        )))
    }
}

/// The folder that was typed, or the nearest one above it that is there, or else the home folder. It
/// is a full path, so no program takes it for a switch.
fn start_at(typed: &str, home: Option<PathBuf>) -> PathBuf {
    let typed = full(typed).ok();
    let mut above = typed.iter().flat_map(|path| path.ancestors());
    let there = above.find(|folder| folder.is_dir()).map(Path::to_owned);
    there.or(home).unwrap_or_else(|| PathBuf::from("/"))
}

/// As the field of a path can hold it: a line of UTF-8 that means this folder when it is sent.
fn writable(folder: OsString) -> Result<String> {
    let refused = |why: &str| {
        Error::Invalid(format!(
            "the path of that folder can't be written in the field, because {why}. Rename the \
             folder, or choose another one"
        ))
    };
    let folder = folder
        .into_string()
        .map_err(|_| refused("its name isn't written in UTF-8"))?;
    if folder.chars().any(char::is_control) {
        return Err(refused("it has a line break or another control character"));
    }
    if !Path::new(&folder).is_absolute() {
        return Err(Error::Failed(
            "the folder dialog gave no full path. Type the path instead".to_owned(),
        ));
    }
    // A typed path loses what is around it.
    if folder.trim() != folder {
        return Err(refused("it ends with a space"));
    }
    Ok(folder)
}

enum Failed {
    /// The program couldn't show a dialog, so another one may.
    NotShown,
    /// It ended without saying what was chosen, after it had shown its dialog.
    Ended,
}

impl Dialog {
    fn name(&self) -> &'static str {
        match self {
            Self::Own(_) => "`flab-app`",
            Self::Zenity(_) => "`zenity`",
            Self::Kdialog(_) => "`kdialog`",
        }
    }

    fn command(&self, start: &Path) -> Command {
        let mut command;
        match self {
            Self::Own(program) => {
                command = Command::new(program);
                command.arg(CHOOSE_FOLDER).arg(start);
                // GTK 3 asks the desktop for its own dialog only with this. Without a portal it
                // shows GTK's.
                if env::var_os("GTK_USE_PORTAL").is_none() {
                    command.env("GTK_USE_PORTAL", "1");
                }
                // It ends when this closes, also if Flab is killed.
                command.stdin(Stdio::piped());
            }
            Self::Zenity(program) => {
                command = Command::new(program);
                // With a `/` at the end, it begins inside the folder.
                let mut inside = OsString::from("--filename=");
                inside.push(start.join(""));
                command.args(["--file-selection", "--directory"]);
                command.arg(format!("--title={TITLE}")).arg(inside);
                command.stdin(Stdio::null());
            }
            Self::Kdialog(program) => {
                command = Command::new(program);
                command.args(["--title", TITLE, "--getexistingdirectory"]);
                command.arg(start);
                command.stdin(Stdio::null());
            }
        }
        // A dialog lists the folder that it was started in as a place of its own, unless that is home.
        command.current_dir(home().unwrap_or_else(|_| PathBuf::from("/")));
        command.stdout(Stdio::piped()).kill_on_drop(true);
        command
    }

    async fn show(&self, start: &Path) -> std::result::Result<Option<OsString>, Failed> {
        let child = self.command(start).spawn();
        let mut child = child.map_err(|_| Failed::NotShown)?;
        // `wait` would close it, and `flab-app` would take that for the end of Flab.
        let _open = child.stdin.take();
        let (said, ended) = heard(&mut child).await.ok_or(Failed::NotShown)?;
        match self {
            Self::Own(_) => {
                let Some(said) = said.strip_prefix(CHOOSER_OPEN.as_bytes()) else {
                    return Err(Failed::NotShown);
                };
                match said.strip_suffix(b"\0") {
                    Some(folder) => Ok(Some(OsString::from_vec(folder.to_vec()))),
                    None if said.is_empty() && ended.success() => Ok(None),
                    None => Err(Failed::Ended),
                }
            }
            // Both print the path and a line break, and end with 1 if nothing was chosen.
            Self::Zenity(_) | Self::Kdialog(_) => match ended.code() {
                Some(0) => {
                    let folder = said.strip_suffix(b"\n").unwrap_or(&said);
                    Ok(Some(OsStr::from_bytes(folder).to_owned()))
                }
                Some(1) => Ok(None),
                _ => Err(Failed::NotShown),
            },
        }
    }
}

/// All that a child prints, and how it ends.
async fn heard(child: &mut Child) -> Option<(Vec<u8>, ExitStatus)> {
    let mut said = Vec::new();
    let stdout = child.stdout.take()?;
    let ended = {
        let reading = read(stdout, &mut said);
        tokio::pin!(reading);
        tokio::select! {
            () = &mut reading => child.wait().await.ok()?,
            ended = child.wait() => {
                let _ = tokio::time::timeout(REST, reading).await;
                ended.ok()?
            }
        }
    };
    Some((said, ended))
}

async fn read(from: impl AsyncRead + Unpin, into: &mut Vec<u8>) {
    let _ = from.take(MOST_SAID).read_to_end(into).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_at_a_folder_that_is_there() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().canonicalize().unwrap();
        std::fs::create_dir(top.join("-x y")).unwrap();
        std::fs::write(top.join("file"), "").unwrap();
        let home = Some(PathBuf::from("/home/someone"));
        let start = |typed: String| start_at(&typed, home.clone());
        let top_text = top.to_str().unwrap();
        for (typed, begins) in [
            ("-x y", top.join("-x y")),
            ("-x y/gone/further", top.join("-x y")),
            ("file", top.clone()),
            ("gone\nfurther", top.clone()),
            ("nul\0", top.clone()),
        ] {
            assert_eq!(start(format!("{top_text}/{typed}")), begins, "{typed:?}");
        }
        for typed in ["", "shop", "-x", "--help", "../.."] {
            assert_eq!(start(typed.to_owned()), Path::new("/home/someone"));
        }
    }

    #[test]
    fn a_path_that_no_field_can_hold_is_refused() {
        let fine = OsString::from("/home/you/a b/-x é");
        assert_eq!(writable(fine).unwrap(), "/home/you/a b/-x é");
        for (name, why) in [
            (b"/a\nb".to_vec(), "line break"),
            (b"/a\tb".to_vec(), "control character"),
            (b"/a\xffb".to_vec(), "UTF-8"),
            (b"/a ".to_vec(), "ends with a space"),
            (b"a".to_vec(), "no full path"),
        ] {
            let refused = writable(OsString::from_vec(name)).unwrap_err();
            assert!(refused.to_string().contains(why), "{refused}");
        }
    }
}
