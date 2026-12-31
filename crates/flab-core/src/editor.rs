//! Opens the folder of a conversation, or a file in it, in the person's own editor, on the computer
//! that runs Flab. See `docs/decisions/0109-open-in-your-editor.md`.
//!
//! An agent wrote in that folder, so only editors that ask before anything of a new folder runs are
//! in [`EDITORS`]. Nothing else can say which program is started: a setting and a request can only
//! name one of these.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use flab_runner::asker::{Asker, Through, Who};
use flab_runner::talk::Place;
use serde::Serialize;

use crate::desktop::{has_desktop, is_program};
use crate::error::at;
use crate::{Core, Error, Result};

/// An editor that ends with an error usually does so at once. One that is still there after this
/// has started.
const PATIENCE: Duration = Duration::from_secs(2);

/// Variables that an editor gets, besides those that begin with `LC_` or `XDG_`, and `PATH`.
const USUAL: [&str; 18] = [
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TMPDIR",
    "TZ",
    "LANG",
    "LANGUAGE",
    // The desktop and how somebody types there.
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XAUTHORITY",
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_SESSION",
    "XMODIFIERS",
    "GTK_IM_MODULE",
    "QT_IM_MODULE",
    // Where the person's agent for SSH listens, for an editor that pushes. There is no key in it.
    "SSH_AUTH_SOCK",
    "SSH_AGENT_PID",
];
/// It was for the window that Flab itself opened.
const NOT_THIS: &str = "XDG_ACTIVATION_TOKEN";

/// An editor that Flab can start with full paths as its only arguments.
struct Editor {
    /// As `settings.json` has it.
    id: &'static str,
    name: &'static str,
    /// What its program is called, the surest name first.
    programs: &'static [&'static str],
}

/// The editors that ask before anything of a new folder runs, as they come, and whose documentation
/// says so. The sources are in the decision. The first one that is there is the usual one.
static EDITORS: [Editor; 4] = [
    Editor {
        id: "vscode",
        name: "VS Code",
        programs: &["code"],
    },
    Editor {
        id: "vscode-insiders",
        name: "VS Code Insiders",
        programs: &["code-insiders"],
    },
    Editor {
        id: "vscodium",
        name: "VSCodium",
        programs: &["codium"],
    },
    Editor {
        id: "zed",
        name: "Zed",
        programs: &["zeditor", ZED],
    },
];
/// ZFS has a service of this name.
const ZED: &str = "zed";
/// Where Zed's own program is, from the folder of its command.
const BESIDE_ZED: [&str; 2] = ["../libexec/zed-editor", "../lib/zed/zed-editor"];

/// The names of the editors in `settings.json`.
pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    EDITORS.iter().map(|editor| editor.id)
}

/// An editor that is on this computer.
#[derive(Debug, Serialize)]
pub struct EditorHere {
    pub id: &'static str,
    pub name: &'static str,
}

/// What the page needs to know before it offers to open something.
#[derive(Debug, Serialize)]
pub struct Editors {
    /// Those that are here.
    pub editors: Vec<EditorHere>,
    /// The one that opens: the chosen one, or else the first.
    pub usual: Option<&'static str>,
    /// Why nothing can open.
    pub problem: Option<String>,
}

/// What was opened.
#[derive(Debug, Serialize)]
pub struct Opened {
    /// The name of the editor, for a person.
    pub editor: &'static str,
    /// The file, as it was asked for. Missing for the folder.
    pub file: Option<String>,
}

/// Only with a press in Flab's own page. Not a tool there, and not the token, which a script or an
/// agent could have.
fn only_a_press(by: &Asker) -> Result<()> {
    if by.who == Who::Person && by.through == Some(Through::Page) {
        return Ok(());
    }
    Err(Error::NotAllowed(
        "only you can open your editor, with a press in Flab's page".to_owned(),
    ))
}

impl Core {
    /// The editors that are here. Starts none.
    pub fn editors(&self, by: &Asker) -> Result<Editors> {
        only_a_press(by)?;
        let path = env::var_os("PATH").unwrap_or_default();
        let kept_out = [self.data()];
        let here = EDITORS
            .iter()
            .filter(|editor| editor.find(&path, &kept_out).is_some())
            .map(|editor| EditorHere {
                id: editor.id,
                name: editor.name,
            });
        let editors = here.collect();
        let chosen = self.settings()?.editor;
        let (usual, problem) = match which(chosen.as_deref(), &path, &kept_out) {
            Ok((editor, _)) => (Some(editor.id), None),
            Err(error) => (None, Some(error.to_string())),
        };
        Ok(Editors {
            editors,
            usual,
            problem: problem.or_else(|| no_desktop().err().map(|error| error.to_string())),
        })
    }

    /// Opens the folder of a conversation, and a file in it if one is named, with its path from there.
    pub fn open_in_editor(&self, id: &str, file: Option<String>, by: &Asker) -> Result<Opened> {
        only_a_press(by)?;
        let folder = self.folder_to_open(id)?;
        let opens = file.as_deref().map(|file| file_in(&folder, file));
        let opens = opens.transpose()?;
        no_desktop()?;
        let path = env::var_os("PATH").unwrap_or_default();
        let kept_out = [folder.as_path(), self.data()];
        let chosen = self.settings()?.editor;
        let (editor, program) = which(chosen.as_deref(), &path, &kept_out)?;
        let mut command = Command::new(program);
        command
            .arg(&folder)
            .args(&opens)
            .env_clear()
            .envs(environment(env::vars_os(), &folder, self.data()));
        start(command, editor.name)?;
        Ok(Opened {
            editor: editor.name,
            file,
        })
    }

    /// The full path of the folder in which a conversation works, without links.
    fn folder_to_open(&self, id: &str) -> Result<PathBuf> {
        let conversation = self.conversation(id)?;
        if conversation.summary.closing.is_some() {
            return Err(Error::Conflict(
                "this conversation or its private copy is being removed".to_owned(),
            ));
        }
        let more = conversation.more.ok_or_else(|| {
            Error::Failed("the folder of this conversation can't be read".to_owned())
        })?;
        if let Some(removed) = more.copy_removed {
            return Err(Error::Conflict(format!(
                "the private copy of this conversation was removed on {}",
                removed.at.strftime("%-d %B %Y")
            )));
        }
        let all = self.conversations_dir();
        let folder = match more.place {
            Place::Folder { path, .. } => full_folder(&path)?,
            Place::Copy { .. } => own_folder(&all, id, "worktree")?,
            Place::Empty => own_folder(&all, id, "files")?,
        };
        written(&folder)?;
        Ok(folder)
    }
}

fn no_desktop() -> Result<()> {
    if has_desktop() {
        return Ok(());
    }
    Err(Error::Conflict(
        "an editor opens on the computer where Flab runs, and Flab finds no desktop there"
            .to_owned(),
    ))
}

/// A folder that Flab made for a conversation. An agent works in there, so nothing else may have
/// taken its place.
fn own_folder(conversations: &Path, id: &str, name: &str) -> Result<PathBuf> {
    let conversations = conversations.canonicalize().map_err(at(conversations))?;
    let expected = conversations.join(id).join(name);
    if full_folder(&expected)? != expected {
        return Err(Error::Conflict(format!(
            "in place of {} there is a link, so Flab doesn't open it",
            expected.display()
        )));
    }
    Ok(expected)
}

/// The path without links of a folder that is there.
fn full_folder(folder: &Path) -> Result<PathBuf> {
    let gone = || Error::NotFound(format!("there is no folder {} here", folder.display()));
    let full = match folder.canonicalize() {
        Ok(full) => full,
        Err(error) if is_gone(&error) => return Err(gone()),
        Err(error) => return Err(at(folder)(error)),
    };
    if fs::metadata(&full).map_err(at(&full))?.is_dir() {
        Ok(full)
    } else {
        Err(gone())
    }
}

fn is_gone(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

/// The editors read their arguments as UTF-8, and would look for another path.
fn written(path: &Path) -> Result<()> {
    if path.to_str().is_some() {
        return Ok(());
    }
    Err(Error::Invalid(format!(
        "the path {} isn't written in UTF-8, so an editor wouldn't find it",
        path.display()
    )))
}

/// The full path of a file in `folder`, which has no links itself.
fn file_in(folder: &Path, name: &str) -> Result<PathBuf> {
    let invalid = |words: &str| Error::Invalid(words.to_owned());
    let steps = name.split('/').any(|part| matches!(part, "." | ".."));
    if name.is_empty() || name.contains('\0') || name.starts_with('/') || steps {
        return Err(invalid(
            "name the file with its path inside the folder, without `.` and `..`",
        ));
    }
    let file = match folder.join(name).canonicalize() {
        Ok(file) => file,
        // What a name that isn't UTF-8 becomes on its way to the page.
        Err(error) if is_gone(&error) && name.contains('\u{fffd}') => {
            return Err(invalid(
                "the name of this file isn't written in UTF-8, so Flab can't name it to an editor. \
                 Open the folder instead",
            ));
        }
        Err(error) if is_gone(&error) => {
            return Err(Error::NotFound(format!(
                "there is no file {name:?} in this folder any more"
            )));
        }
        Err(error) => return Err(at(&folder.join(name))(error)),
    };
    if !file.starts_with(folder) {
        return Err(invalid(
            "this is a link that leads out of the folder, so Flab doesn't open it",
        ));
    }
    if !fs::metadata(&file).map_err(at(&file))?.is_file() {
        return Err(invalid("this isn't a file"));
    }
    written(&file)?;
    Ok(file)
}

/// The editor that opens, and its program.
fn which(
    chosen: Option<&str>,
    path: &OsStr,
    kept_out: &[&Path],
) -> Result<(&'static Editor, PathBuf)> {
    if let Some(chosen) = chosen {
        let editor = EDITORS.iter().find(|editor| editor.id == chosen);
        let editor = editor.ok_or_else(|| Error::Conflict(unknown(chosen)))?;
        let program = editor.find(path, kept_out).ok_or_else(|| {
            Error::Conflict(format!(
                "{} is your editor, and Flab doesn't find it in `PATH`. A program inside the \
                 folder that would open doesn't count",
                editor.name
            ))
        })?;
        return Ok((editor, program));
    }
    let mut here = EDITORS
        .iter()
        .filter_map(|editor| Some((editor, editor.find(path, kept_out)?)));
    here.next().ok_or_else(|| {
        let names: Vec<_> = EDITORS.iter().map(|editor| editor.name).collect();
        Error::Conflict(format!(
            "Flab finds no editor in `PATH` that asks before a folder runs something. It knows {}. \
             A program inside the folder that would open doesn't count",
            names.join(", ")
        ))
    })
}

/// What to say about a name that isn't in the list.
pub(crate) fn unknown(editor: &str) -> String {
    let ids: Vec<_> = ids().collect();
    format!(
        "there is no editor {editor:?}. Flab knows {}",
        ids.join(", ")
    )
}

impl Editor {
    /// Its program in the folders of `PATH` that are written in full, but nothing in one of the
    /// folders that are `kept_out`, which have no links themselves.
    fn find(&self, path: &OsStr, kept_out: &[&Path]) -> Option<PathBuf> {
        self.programs.iter().find_map(|name| {
            trusted(path, kept_out)
                .map(|folder| folder.join(name))
                .find(|program| {
                    is_program(program)
                        && program
                            .canonicalize()
                            .is_ok_and(|real| !within(&real, kept_out) && is_really(name, &real))
                })
        })
    }
}

/// Whether what a command leads to is that editor, and not another one that is linked in its place.
fn is_really(name: &str, real: &Path) -> bool {
    if name == ZED {
        let beside = |other| {
            let folder = real.parent();
            folder.is_some_and(|folder| is_program(&folder.join(other)))
        };
        return BESIDE_ZED.into_iter().any(beside);
    }
    // Every command of a snap is a link to `snap`, which goes by the name that it was started with.
    real.file_name()
        .is_some_and(|found| found == name || found == "snap")
}

/// The folders of `PATH` in which Flab looks for an editor.
fn trusted(path: &OsStr, kept_out: &[&Path]) -> impl Iterator<Item = PathBuf> {
    env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .filter(move |folder| {
            let real = folder.canonicalize();
            real.is_ok_and(|real| !within(&real, kept_out))
        })
}

fn within(path: &Path, folders: &[&Path]) -> bool {
    folders.iter().any(|folder| path.starts_with(folder))
}

/// What the editor gets of Flab's variables.
fn environment(
    all: impl IntoIterator<Item = (OsString, OsString)>,
    folder: &Path,
    data: &Path,
) -> Vec<(OsString, OsString)> {
    let all: Vec<_> = all.into_iter().collect();
    let home = all.iter().find(|(name, _)| name == "HOME");
    let home = home.and_then(|(_, home)| Path::new(home).canonicalize().ok());
    // If the home folder itself is opened, the person's own settings are in there too.
    let has_home = home.is_some_and(|home| home.starts_with(folder));
    let from_folder = |value: &OsStr| {
        !has_home
            && env::split_paths(value)
                .filter(|path| path.is_absolute())
                .any(|path| {
                    let real = path.canonicalize();
                    path.starts_with(folder) || real.is_ok_and(|real| real.starts_with(folder))
                })
    };
    let mut kept = Vec::new();
    for (name, value) in all {
        let Some(known) = name.to_str() else {
            continue;
        };
        if known == "PATH" {
            // It was made of such folders, so it can be put together again.
            let path = env::join_paths(trusted(&value, &[folder, data])).unwrap_or_default();
            kept.push((name, path));
        } else if (USUAL.contains(&known) || known.starts_with("LC_") || known.starts_with("XDG_"))
            && known != NOT_THIS
            && !from_folder(&value)
        {
            kept.push((name, value));
        }
    }
    kept
}

/// Starts an editor, and returns once it is there or has handed over to one that is open.
///
/// Nothing ties it to this process: it has no pipe to it, and it leads a process group of its own,
/// so closing the terminal of Flab doesn't reach it. Flab never signals it.
fn start(mut command: Command, name: &str) -> Result<()> {
    let failed = |why: String| Error::Failed(format!("{name} didn't open: {why}"));
    let mut child = command
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map_err(|error| failed(error.to_string()))?;
    let (sender, ended) = mpsc::channel::<io::Result<ExitStatus>>();
    // Waits for the editor as long as this process lives, so that it doesn't stay as a zombie.
    thread::spawn(move || sender.send(child.wait()));
    match ended.recv_timeout(PATIENCE) {
        Ok(Ok(status)) if !status.success() => Err(failed(format!(
            "its program ended with {status}. Start it in a terminal to see why"
        ))),
        Ok(Err(error)) => Err(failed(error.to_string())),
        Ok(Ok(_)) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::symlink;
    use std::os::unix::net::UnixListener;

    use tempfile::TempDir;

    use super::*;
    use crate::program;

    const FINE: &str = "#!/bin/sh\nexit 0\n";

    /// A folder without links in its path, to make programs and files in. None of them is started
    /// but by the tests of [`start`].
    struct Place {
        dir: TempDir,
    }

    impl Place {
        fn new() -> Self {
            Self {
                dir: tempfile::tempdir().unwrap(),
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.dir.path().canonicalize().unwrap().join(name)
        }

        fn program(&self, name: &str) -> PathBuf {
            program::write(&self.path(name), FINE);
            self.path(name)
        }

        fn write(&self, name: impl AsRef<Path>) {
            let file = self.dir.path().canonicalize().unwrap().join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }

        /// `PATH` with these folders of it.
        fn search(&self, folders: &[&str]) -> OsString {
            env::join_paths(folders.iter().map(|folder| self.path(folder))).unwrap()
        }
    }

    fn editor(id: &str) -> &'static Editor {
        EDITORS.iter().find(|editor| editor.id == id).unwrap()
    }

    /// There is no such conversation. So if somebody were let in here, it would still open nothing.
    #[test]
    fn nobody_but_a_person_with_a_press_gets_past_the_first_line() {
        let place = Place::new();
        let core = Core::open(&place.path("data"), Vec::new()).unwrap();
        let person_with = |through| Asker {
            who: Who::Person,
            through,
        };
        for by in [
            Asker::page(Some("flab/conversation".to_owned())),
            Asker::page(Some(String::new())),
            Asker::api(),
            Asker::command(),
            Asker::conversation("c1"),
            Asker {
                who: Who::Flab,
                through: None,
            },
            person_with(None),
            person_with(Some(Through::Command)),
            person_with(Some(Through::Api)),
            person_with(Some(Through::Mcp)),
        ] {
            let opened = core.open_in_editor("none", None, &by);
            assert!(matches!(opened, Err(Error::NotAllowed(_))), "{by:?}");
            let listed = core.editors(&by);
            assert!(matches!(listed, Err(Error::NotAllowed(_))), "{by:?}");
        }
        let opened = core.open_in_editor("none", None, &Asker::page(None));
        assert!(matches!(opened, Err(Error::NotFound(_))), "{opened:?}");
    }

    #[test]
    fn a_program_is_found_only_where_no_agent_works() {
        let place = Place::new();
        let good = place.program("bin/code");
        place.program("opened/bin/code");
        place.program("data/conversations/c1/files/code");
        fs::create_dir(place.path("linked")).unwrap();
        symlink(place.path("opened/bin/code"), place.path("linked/code")).unwrap();
        symlink(place.path("opened/bin"), place.path("all-linked")).unwrap();
        // Neither of these is a program.
        fs::create_dir_all(place.path("folder/code")).unwrap();
        place.write("text/code");
        let (opened, data) = (place.path("opened"), place.path("data"));
        let kept_out = [opened.as_path(), data.as_path()];

        let bad = [
            "opened/bin",
            "data/conversations/c1/files",
            "linked",
            "all-linked",
            "folder",
            "text",
            "not-there",
        ];
        assert_eq!(editor("vscode").find(&place.search(&bad), &kept_out), None);
        let mut path = place.search(&bad);
        path.push(":.:bin::");
        assert_eq!(editor("vscode").find(&path, &kept_out), None);
        path.push(":");
        path.push(place.path("bin"));
        assert_eq!(editor("vscode").find(&path, &kept_out), Some(good));
        assert!(which(None, OsStr::new(""), &kept_out).is_err());
    }

    #[test]
    fn a_command_that_leads_to_another_program_is_not_that_editor() {
        let place = Place::new();
        let find = |id, folder| editor(id).find(&place.search(&[folder]), &[]);
        place.program("other/bin/another");
        fs::create_dir(place.path("bin")).unwrap();
        symlink(place.path("other/bin/another"), place.path("bin/code")).unwrap();
        assert_eq!(find("vscode", "bin"), None);
        // As packages and snaps have it.
        for (real, command) in [("share/bin/codium", "a/codium"), ("snapd/snap", "b/codium")] {
            place.program(real);
            fs::create_dir(place.path(command).parent().unwrap()).unwrap();
            symlink(place.path(real), place.path(command)).unwrap();
        }
        assert_eq!(find("vscodium", "a"), Some(place.path("a/codium")));
        assert_eq!(find("vscodium", "b"), Some(place.path("b/codium")));

        // The service of ZFS, and then Zed as it comes from its own site and in packages.
        place.program("zfs/zed");
        assert_eq!(find("zed", "zfs"), None);
        let own = place.program("zed.app/bin/zed");
        assert_eq!(find("zed", "zed.app/bin"), None);
        place.program("zed.app/libexec/zed-editor");
        let path = place.search(&["zfs", "zed.app/bin"]);
        assert_eq!(editor("zed").find(&path, &[]), Some(own));
        let packaged = place.program("usr/bin/zeditor");
        assert_eq!(find("zed", "usr/bin"), Some(packaged));
    }

    #[test]
    fn the_chosen_editor_opens_or_none() {
        let place = Place::new();
        place.program("bin/codium");
        place.program("bin/zeditor");
        let path = place.search(&["bin"]);
        let name = |chosen| which(chosen, &path, &[]).map(|(editor, _)| editor.id);
        assert_eq!(name(None).unwrap(), "vscodium");
        assert_eq!(name(Some("zed")).unwrap(), "zed");
        for (chosen, words) in [
            ("vscode", "VS Code is your editor, and Flab doesn't find it"),
            (
                "cursor",
                "Flab knows vscode, vscode-insiders, vscodium, zed",
            ),
            ("/bin/sh", "there is no editor"),
            ("codium", "there is no editor"),
            ("", "there is no editor"),
        ] {
            let refused = name(Some(chosen)).unwrap_err().to_string();
            assert!(refused.contains(words), "{chosen}: {refused}");
        }
    }

    #[test]
    fn a_file_is_named_from_its_folder_and_stays_in_it() {
        let place = Place::new();
        let folder = place.path("opened");
        for name in ["src/a.rs", "-x", "--goto", "a.rs:12", "a\nb", " é "] {
            place.write(format!("opened/{name}"));
            assert_eq!(file_in(&folder, name).unwrap(), folder.join(name));
        }
        place.write("secret");
        place.write("opened-too/file");
        symlink("src/a.rs", folder.join("inside")).unwrap();
        symlink(place.path("secret"), folder.join("outside")).unwrap();
        symlink("../opened-too", folder.join("beside")).unwrap();
        symlink("nowhere", folder.join("dangling")).unwrap();
        symlink("loop", folder.join("loop")).unwrap();
        // Dropped at the end, so nobody waits for it.
        let _socket = UnixListener::bind(folder.join("socket")).unwrap();
        let inside = file_in(&folder, "inside").unwrap();
        assert_eq!(inside, folder.join("src/a.rs"));

        let full = place.path("opened/src/a.rs");
        for (name, words) in [
            ("", "inside the folder"),
            ("..", "inside the folder"),
            ("../secret", "inside the folder"),
            ("src/../src/a.rs", "inside the folder"),
            ("./src/a.rs", "inside the folder"),
            ("src/./a.rs", "inside the folder"),
            ("src/a.rs\0", "inside the folder"),
            (full.to_str().unwrap(), "inside the folder"),
            ("outside", "leads out"),
            ("beside/file", "leads out"),
            ("dangling", "there is no file"),
            ("gone.rs", "there is no file \"gone.rs\""),
            ("src/a.rs/more", "there is no file"),
            ("src", "isn't a file"),
            ("socket", "isn't a file"),
            ("loop", "loop"),
        ] {
            let refused = file_in(&folder, name).unwrap_err().to_string();
            assert!(refused.contains(words), "{name:?}: {refused}");
        }

        // As the page would get and send its name.
        let odd = OsStr::from_bytes(b"opened/odd\xff");
        place.write(odd);
        let refused = file_in(&folder, "odd\u{fffd}").unwrap_err().to_string();
        assert!(refused.contains("UTF-8"), "{refused}");
        symlink(place.path("").join(odd), folder.join("to-odd")).unwrap();
        let refused = file_in(&folder, "to-odd").unwrap_err().to_string();
        assert!(refused.contains("UTF-8"), "{refused}");
        assert!(written(&place.path("").join(odd)).is_err());
    }

    #[test]
    fn a_folder_that_is_gone_or_replaced_is_not_opened() {
        let place = Place::new();
        place.write("all/c1/files/a");
        place.write("elsewhere/files/a");
        let all = place.path("all");
        let own = |id| own_folder(&all, id, "files");
        assert_eq!(own("c1").unwrap(), place.path("all/c1/files"));
        fs::create_dir(place.path("all/c2")).unwrap();
        assert!(matches!(own("c2"), Err(Error::NotFound(_))));
        symlink(place.path("elsewhere/files"), place.path("all/c2/files")).unwrap();
        assert!(matches!(own("c2"), Err(Error::Conflict(_))));
        symlink(place.path("elsewhere"), place.path("all/c3")).unwrap();
        assert!(matches!(own("c3"), Err(Error::Conflict(_))));

        // The person's own folder may be a link.
        let linked = full_folder(&place.path("all/c2/files")).unwrap();
        assert_eq!(linked, place.path("elsewhere/files"));
        let file = full_folder(&place.path("elsewhere/files/a"));
        assert!(matches!(file, Err(Error::NotFound(_))));
    }

    #[test]
    fn an_editor_gets_the_desktop_and_nothing_of_flab_or_the_folder() {
        let place = Place::new();
        for folder in ["home/.config", "opened/bin", "data", "bin"] {
            fs::create_dir_all(place.path(folder)).unwrap();
        }
        let (opened, data) = (place.path("opened"), place.path("data"));
        let set = |name: &str, value: &OsStr| (OsString::from(name), value.to_owned());
        let mut path = place.search(&["opened/bin", "bin", "data"]);
        path.push(":relative");
        let all = [
            set("HOME", place.path("home").as_os_str()),
            set("DISPLAY", OsStr::new(":0")),
            set("LC_TIME", OsStr::new("de_DE.UTF-8")),
            set("XDG_RUNTIME_DIR", OsStr::new("/run/user/1")),
            set("SSH_AUTH_SOCK", OsStr::new("/run/user/1/ssh")),
            set("PATH", &path),
            // All of these stay behind.
            set("XDG_CONFIG_HOME", place.path("opened/config").as_os_str()),
            set("XDG_ACTIVATION_TOKEN", OsStr::new("t")),
            set("FLAB_AGENT_KEY", OsStr::new("k")),
            set("OPENCODE_CONFIG", OsStr::new("/c")),
            set("ANTHROPIC_API_KEY", OsStr::new("k")),
            set("GIT_DIR", OsStr::new("/g")),
            set("GITHUB_TOKEN", OsStr::new("k")),
            set("LD_PRELOAD", OsStr::new("/l")),
            set("NODE_OPTIONS", OsStr::new("--require=/x")),
            set("PWD", opened.as_os_str()),
        ];
        let kept = environment(all.clone(), &opened, &data);
        let names: Vec<_> = kept
            .iter()
            .map(|(name, _)| name.to_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "HOME",
                "DISPLAY",
                "LC_TIME",
                "XDG_RUNTIME_DIR",
                "SSH_AUTH_SOCK",
                "PATH"
            ]
        );
        assert_eq!(kept[5].1, place.path("bin"));

        // With the home folder opened, the editor still finds the person's own settings.
        let home = place.path("home");
        let mut all = all.to_vec();
        all.push(set("XDG_CONFIG_HOME", home.join(".config").as_os_str()));
        let kept = environment(all, &home, &data);
        let config = home.join(".config").into_os_string();
        assert!(kept.contains(&("HOME".into(), home.into_os_string())));
        assert!(kept.contains(&("XDG_CONFIG_HOME".into(), config)));
    }

    #[test]
    fn a_start_that_fails_says_why() {
        let place = Place::new();
        let started = |name: &str, text: &str| {
            program::write(&place.path(name), text);
            start(Command::new(place.path(name)), "Zed")
        };
        started("fine", FINE).unwrap();
        for (name, text, words) in [
            (
                "fails",
                "#!/bin/sh\nexit 3\n",
                "Zed didn't open: its program ended with exit status: 3",
            ),
            ("broken", "#!/nowhere/sh\n", "Zed didn't open: No such file"),
        ] {
            let refused = started(name, text).unwrap_err().to_string();
            assert!(refused.contains(words), "{refused}");
        }
    }
}
