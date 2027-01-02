//! Opens the folder of a conversation, or a file in it, in the person's own editor, on the computer
//! that runs Flab. See `docs/decisions/0109-open-in-your-editor.md`.
//!
//! An agent wrote in that folder, so only editors that run nothing from it before the person trusts it
//! are in [`EDITORS`]. Nothing else can say which program is started: a setting and a request can only
//! name one of these.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, ErrorKind};
use std::iter;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use flab_runner::asker::{Asker, Through, Who};
use flab_runner::talk::Place;
use serde::Serialize;

use crate::definitions::Settings;
use crate::desktop::{has_desktop, is_program};
use crate::error::at;
use crate::{Core, Error, Result};

/// An editor that ends with an error usually does so at once. One that is still there after this
/// has started.
const PATIENCE: Duration = Duration::from_secs(2);

/// Variables that an editor gets, besides those that begin with `LC_` or `XDG_`, and `PATH`.
const USUAL: [&str; 19] = [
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
    // Without it, an editor looks for its stored sign-ins in the wallet of an old KDE.
    "KDE_SESSION_VERSION",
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
#[derive(Debug, Serialize)]
pub struct Editor {
    /// As `settings.json` has it.
    id: &'static str,
    name: &'static str,
    /// What its program is called.
    #[serde(skip)]
    program: &'static str,
}

/// The editors that run nothing from a new folder before the person trusts it, as they come. Their
/// documentation says so, or that of the editor that they are built from. The sources are in the
/// decision. The first one that is there is the usual one.
static EDITORS: [Editor; 3] = [
    Editor {
        id: "vscode",
        name: "VS Code",
        program: "code",
    },
    Editor {
        id: "vscode-insiders",
        name: "VS Code Insiders",
        program: "code-insiders",
    },
    Editor {
        id: "vscodium",
        name: "VSCodium",
        program: "codium",
    },
];

/// The names of the editors in `settings.json`.
pub(crate) fn ids() -> impl Iterator<Item = &'static str> {
    EDITORS.iter().map(|editor| editor.id)
}

/// The editors on this computer.
struct Here {
    /// Those that can open, with their programs.
    found: Vec<(&'static Editor, PathBuf)>,
    /// Those that are only where no program counts, with a sentence that says where.
    skipped: Vec<(&'static Editor, String)>,
}

/// What the page needs to know before it offers to open something.
#[derive(Debug, Serialize)]
pub struct Editors {
    /// Those that are here.
    pub editors: Vec<&'static Editor>,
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
        let settings = self.settings()?;
        let here = look(&search_path(), &self.without_programs(&settings));
        let (usual, problem) = match choose(settings.editor.as_deref(), &here) {
            Ok((editor, _)) => (Some(editor.id), no_desktop().err()),
            Err(error) => (None, Some(error)),
        };
        Ok(Editors {
            editors: here.found.iter().map(|(editor, _)| *editor).collect(),
            usual,
            problem: problem.map(|error| error.to_string()),
        })
    }

    /// Opens the folder of a conversation, and a file in it if one is named, with its path from there.
    /// `editor` is the id of the one that the person pressed for, as the button named it. Without one,
    /// it is the one of the settings.
    pub fn open_in_editor(
        &self,
        id: &str,
        editor: Option<&str>,
        file: Option<String>,
        by: &Asker,
    ) -> Result<Opened> {
        only_a_press(by)?;
        if let Some(named) = editor.filter(|named| ids().all(|id| id != *named)) {
            return Err(Error::Invalid(unknown(named)));
        }
        let opens = self.to_open(id, file.as_deref())?;
        no_desktop()?;
        let settings = self.settings()?;
        let mut kept_out = self.without_programs(&settings);
        kept_out.push(opens[0].clone());
        let here = look(&search_path(), &kept_out);
        let chosen = editor.or(settings.editor.as_deref());
        let (editor, program) = choose(chosen, &here)?;
        let mut command = Command::new(program);
        command
            .args(&opens)
            .env_clear()
            .envs(environment(env::vars_os(), &opens[0], &kept_out));
        // An agent may have put a link in place of one of them in the meantime.
        if self.to_open(id, file.as_deref())? != opens {
            return Err(conflict(
                "the folder or the file was replaced just now, so Flab didn't open it",
            ));
        }
        start(command, editor.name)?;
        Ok(Opened {
            editor: editor.name,
            file,
        })
    }

    /// The folders in which no editor is looked for, because agents work there. Without links.
    fn without_programs(&self, settings: &Settings) -> Vec<PathBuf> {
        let known = settings.folders().filter_map(|one| one.canonicalize().ok());
        known.chain([self.data().to_owned()]).collect()
    }

    /// The full paths of the folder of a conversation and of the file in it, if one is named.
    fn to_open(&self, id: &str, file: Option<&str>) -> Result<Vec<PathBuf>> {
        let folder = self.folder_to_open(id)?;
        let file = file.map(|file| file_in(&folder, file)).transpose()?;
        Ok(iter::once(folder).chain(file).collect())
    }

    /// The full path of the folder in which a conversation works, without links.
    pub(crate) fn folder_to_open(&self, id: &str) -> Result<PathBuf> {
        let conversation = self.conversation(id)?;
        let more = conversation.more.ok_or_else(|| {
            Error::Failed("the folder of this conversation can't be read".to_owned())
        })?;
        if let Some(removed) = more.copy_removed {
            let day = removed.at.strftime("%-d %B %Y");
            return Err(conflict(format!(
                "the private copy of this conversation was removed on {day}"
            )));
        }
        if conversation.summary.closing.is_some() {
            return Err(conflict(
                "this conversation or its private copy is being removed",
            ));
        }
        let all = self.conversations_dir();
        let all = all.canonicalize().map_err(at(&all))?;
        let folder = more.place.folder(&all.join(id));
        let full = full_folder(&folder)?;
        // An agent works in a folder that Flab made, so nothing else may have taken its place.
        if full != folder && !matches!(more.place, Place::Folder { .. }) {
            return Err(conflict(format!(
                "in place of {} there is a link, so Flab doesn't open it",
                folder.display()
            )));
        }
        Ok(full)
    }
}

fn conflict(why: impl Into<String>) -> Error {
    Error::Conflict(why.into())
}

fn no_desktop() -> Result<()> {
    has_desktop().then_some(()).ok_or_else(|| {
        conflict("an editor opens on the computer where Flab runs, and Flab finds no desktop there")
    })
}

/// The path without links of a folder that is there and can be read.
fn full_folder(folder: &Path) -> Result<PathBuf> {
    let full = folder.canonicalize().and_then(|full| {
        fs::read_dir(&full)?;
        Ok(full)
    });
    let full = full.map_err(|error| {
        if is_gone(&error) {
            Error::NotFound(format!("there is no folder {} here", folder.display()))
        } else {
            at(folder)(error)
        }
    })?;
    written(&full)?;
    Ok(full)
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
    let invalid = |words: &str| Err(Error::Invalid(words.to_owned()));
    let steps = name.split('/').any(|part| matches!(part, "." | ".."));
    if name.is_empty() || name.contains('\0') || name.starts_with('/') || steps {
        return invalid("name the file with its path inside the folder, without `.` and `..`");
    }
    let file = match folder.join(name).canonicalize() {
        Ok(file) => file,
        // What a name that isn't UTF-8 becomes on its way to the page.
        Err(error) if is_gone(&error) && name.contains('\u{fffd}') => {
            return invalid(
                "the name of this file isn't written in UTF-8. Open its folder instead",
            );
        }
        Err(error) if is_gone(&error) => {
            return Err(Error::NotFound(format!(
                "there is no file {name:?} in this folder any more"
            )));
        }
        Err(error) => return Err(at(&folder.join(name))(error)),
    };
    if !file.starts_with(folder) {
        return invalid("this is a link that leads out of the folder, so Flab doesn't open it");
    }
    if !fs::metadata(&file).map_err(at(&file))?.is_file() {
        return invalid("this isn't a file");
    }
    written(&file)?;
    // The editors open the folders that such a file names, or another computer, in place of the file.
    let lower = file.to_string_lossy().to_lowercase();
    if lower.ends_with(".code-workspace") {
        return invalid(
            "an editor would open the folders that this file names, and not the file, so Flab \
             doesn't open it",
        );
    }
    Ok(file)
}

/// The editor that opens, with its program.
fn choose<'a>(chosen: Option<&str>, here: &'a Here) -> Result<&'a (&'static Editor, PathBuf)> {
    let is_it = |editor: &Editor| chosen.is_none_or(|chosen| editor.id == chosen);
    let usual = here.found.iter().find(|(editor, _)| is_it(editor));
    usual.ok_or_else(|| {
        let known: Vec<_> = EDITORS.iter().filter(|editor| is_it(editor)).collect();
        let skipped = here.skipped.iter().filter(|(editor, _)| is_it(editor));
        let skipped: Vec<_> = skipped.map(|(_, why)| why.as_str()).collect();
        conflict(match (chosen, &known[..]) {
            (Some(chosen), []) => unknown(chosen),
            _ if !skipped.is_empty() => skipped.join(". "),
            (Some(_), [editor, ..]) => format!(
                "{} is your editor, and Flab doesn't find it in `PATH`",
                editor.name
            ),
            (None, _) => {
                let names: Vec<_> = known.iter().map(|editor| editor.name).collect();
                format!(
                    "Flab finds no editor in `PATH` that it can open. It knows {}",
                    names.join(", ")
                )
            }
        })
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

fn search_path() -> OsString {
    env::var_os("PATH").unwrap_or_default()
}

/// Looks for the editors in the folders of `PATH` that are written in full. A program in one of the
/// folders that are `kept_out`, which have no links themselves, doesn't count.
fn look(path: &OsStr, kept_out: &[PathBuf]) -> Here {
    let mut here = Here {
        found: Vec::new(),
        skipped: Vec::new(),
    };
    for editor in &EDITORS {
        let mut skipped = None;
        let found = env::split_paths(path).find_map(|folder| {
            let program = folder.join(editor.program);
            let real = program.canonicalize().ok()?;
            if !folder.is_absolute() || !is_program(&program) || !is_really(editor, &real) {
                return None;
            }
            // Where the command is, and where it leads.
            let places = [folder.canonicalize().ok()?.join(editor.program), real];
            let mut inside = places
                .iter()
                .filter_map(|place| Some((place, holder(place, kept_out)?)));
            let Some((place, kept_out)) = inside.next() else {
                return Some(program);
            };
            skipped.get_or_insert_with(|| {
                format!(
                    "{} is at {}, inside {}, where agents work, so Flab doesn't start it",
                    editor.name,
                    place.display(),
                    kept_out.display()
                )
            });
            None
        });
        match (found, skipped) {
            (Some(program), _) => here.found.push((editor, program)),
            (None, Some(why)) => here.skipped.push((editor, why)),
            (None, None) => {}
        }
    }
    here
}

/// Whether what a command leads to is that editor, and not another one that is linked in its place.
fn is_really(editor: &Editor, real: &Path) -> bool {
    // Every command of a snap is a link to `snap`, which goes by the name that it was started with.
    real.file_name()
        .is_some_and(|name| name == editor.program || name == "snap")
}

/// The folders of `PATH` in which Flab looks for an editor.
fn trusted(path: &OsStr, kept_out: &[PathBuf]) -> impl Iterator<Item = PathBuf> {
    env::split_paths(path).filter(move |folder| {
        let real = folder.canonicalize();
        folder.is_absolute() && real.is_ok_and(|real| holder(&real, kept_out).is_none())
    })
}

/// The one of these folders that `path` is in.
fn holder<'a>(path: &Path, folders: &'a [PathBuf]) -> Option<&'a PathBuf> {
    folders.iter().find(|folder| path.starts_with(folder))
}

/// What the editor gets of Flab's variables.
fn environment(
    all: impl IntoIterator<Item = (OsString, OsString)>,
    folder: &Path,
    kept_out: &[PathBuf],
) -> Vec<(OsString, OsString)> {
    // What is in there could be of an agent, such as settings for the editor.
    let leads_there = |value: &OsStr| {
        env::split_paths(value).any(|path| {
            path.is_absolute()
                && (path.starts_with(folder)
                    || path
                        .canonicalize()
                        .is_ok_and(|real| real.starts_with(folder)))
        })
    };
    let mut kept = Vec::new();
    for (name, value) in all {
        let Some(known) = name.to_str() else {
            continue;
        };
        if known == "PATH" {
            // It was made of such folders, so it can be put together again.
            let path = env::join_paths(trusted(&value, kept_out)).unwrap_or_default();
            kept.push((name, path));
            continue;
        }
        let usual = USUAL.contains(&known) || known.starts_with("LC_") || known.starts_with("XDG_");
        // The home folder goes along also when it is the one that opens.
        if usual && known != NOT_THIS && (known == "HOME" || !leads_there(&value)) {
            kept.push((name, value));
        }
    }
    kept
}

/// Starts an editor, and returns once it is there or has handed over to one that is open.
///
/// Nothing ties it to this process: it has no pipe to it, and it leads a process group of its own,
/// so closing the terminal of Flab doesn't reach it. Flab never signals it. If Flab runs as a service,
/// systemd ends the editor with it.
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
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::os::unix::net::UnixListener;
    use std::time::Instant;

    use flab_runner::talk::{self, What};
    use jiff::Timestamp;
    use serde_json::json;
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

    /// Where the program of this editor is.
    fn find(id: &str, path: &OsStr, kept_out: &[PathBuf]) -> Option<PathBuf> {
        let mut here = look(path, kept_out).found.into_iter();
        here.find_map(|(editor, program)| (editor.id == id).then_some(program))
    }

    fn wait_until(what: &str, condition: impl Fn() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < Duration::from_secs(30), "no {what}");
            thread::sleep(Duration::from_millis(20));
        }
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
            let opened = core.open_in_editor("none", None, None, &by);
            assert!(matches!(opened, Err(Error::NotAllowed(_))), "{by:?}");
            let listed = core.editors(&by);
            assert!(matches!(listed, Err(Error::NotAllowed(_))), "{by:?}");
        }
        let opened = core.open_in_editor("none", None, None, &Asker::page(None));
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
        let kept_out = [opened, data];

        let bad = [
            "opened/bin",
            "data/conversations/c1/files",
            "linked",
            "all-linked",
            "folder",
            "text",
            "not-there",
        ];
        assert_eq!(find("vscode", &place.search(&bad), &kept_out), None);
        let mut path = place.search(&bad);
        path.push(":.:bin::");
        assert_eq!(find("vscode", &path, &kept_out), None);
        path.push(":");
        path.push(place.path("bin"));
        assert_eq!(find("vscode", &path, &kept_out), Some(good));
        assert!(look(OsStr::new(""), &kept_out).found.is_empty());
    }

    #[test]
    fn a_program_in_a_known_repository_or_a_private_copy_does_not_count() {
        let place = Place::new();
        let core = Core::open(&place.path("data"), Vec::new()).unwrap();
        fs::create_dir(place.path("elsewhere")).unwrap();
        symlink(place.path("elsewhere"), place.path("shop")).unwrap();
        let known = json!({
            "repositories": {"example.com/shop": place.path("shop"), "gone": place.path("gone")},
            "flab_repository": place.path("flab"),
        });
        fs::write(place.path("data/settings.json"), known.to_string()).unwrap();
        let bad = [
            "elsewhere/bin",
            "flab/bin",
            "data/conversations/c1/worktree",
        ];
        for folder in bad {
            place.program(&format!("{folder}/code"));
        }
        let good = place.program("bin/code");

        let kept_out = core.without_programs(&core.settings().unwrap());
        assert!(look(&place.search(&bad), &kept_out).found.is_empty());
        let path = place.search(&[&bad[..], &["shop/bin", "bin"]].concat());
        assert_eq!(find("vscode", &path, &kept_out), Some(good));
        let all = [(OsString::from("PATH"), path)];
        let kept = environment(all, &place.path("opened"), &kept_out);
        assert_eq!(kept[0].1, place.path("bin"));
    }

    #[test]
    fn a_command_that_leads_to_another_program_is_not_that_editor() {
        let place = Place::new();
        let find = |id, folder| find(id, &place.search(&[folder]), &[]);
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
    }

    #[test]
    fn the_chosen_editor_opens_or_none() {
        let place = Place::new();
        place.program("bin/codium");
        place.program("bin/code-insiders");
        let here = look(&place.search(&["bin"]), &[]);
        let name = |chosen| choose(chosen, &here).map(|(editor, _)| editor.id);
        assert_eq!(name(None).unwrap(), "vscode-insiders");
        assert_eq!(name(Some("vscodium")).unwrap(), "vscodium");
        for (chosen, words) in [
            ("vscode", "VS Code is your editor, and Flab doesn't find it"),
            ("cursor", "Flab knows vscode, vscode-insiders, vscodium"),
            ("/bin/sh", "there is no editor"),
            ("codium", "there is no editor"),
            ("", "there is no editor"),
        ] {
            let refused = name(Some(chosen)).unwrap_err().to_string();
            assert!(refused.contains(words), "{chosen}: {refused}");
        }
        let nothing = look(OsStr::new(""), &[]);
        let none = choose(None, &nothing).unwrap_err().to_string();
        assert!(none.contains("Flab finds no editor"), "{none}");
    }

    #[test]
    fn an_editor_that_is_skipped_is_named_with_the_reason() {
        let place = Place::new();
        let code = place.program("shop/bin/code");
        // The command is outside, and leads into it.
        let codium = place.program("shop/tools/codium");
        fs::create_dir(place.path("bin")).unwrap();
        symlink(&codium, place.path("bin/codium")).unwrap();
        let kept_out = [place.path("shop")];
        let why = |name: &str, program: &Path| {
            format!(
                "{name} is at {}, inside {}, where agents work, so Flab doesn't start it",
                program.display(),
                kept_out[0].display()
            )
        };
        let (code, codium) = (why("VS Code", &code), why("VSCodium", &codium));
        let refused = |chosen, here: &Here| choose(chosen, here).unwrap_err().to_string();

        let here = look(&place.search(&["shop/bin", "bin"]), &kept_out);
        assert_eq!(refused(Some("vscode"), &here), code);
        assert_eq!(refused(Some("vscodium"), &here), codium);
        assert_eq!(refused(None, &here), format!("{code}. {codium}"));
        // Nothing was skipped of these.
        let other = refused(Some("vscode-insiders"), &here);
        assert!(other.contains("doesn't find it in `PATH`"), "{other}");
        assert!(!other.contains("agents work"), "{other}");
        let other = refused(Some("cursor"), &here);
        assert!(other.contains("there is no editor"), "{other}");

        // Another one that is found opens, unless the skipped one was chosen.
        place.program("good/codium");
        let here = look(&place.search(&["shop/bin", "bin", "good"]), &kept_out);
        assert_eq!(choose(None, &here).unwrap().0.id, "vscodium");
        assert_eq!(refused(Some("vscode"), &here), code);
        assert_eq!(here.skipped.len(), 1);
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
        symlink("round", folder.join("round")).unwrap();
        place.write("opened/all.code-workspace");
        place.write("opened/ALL.Code-Workspace");
        symlink("all.code-workspace", folder.join("notes.txt")).unwrap();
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
            ("round", "symbolic links"),
            ("all.code-workspace", "folders that this file names"),
            ("ALL.Code-Workspace", "folders that this file names"),
            ("notes.txt", "folders that this file names"),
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
    }

    #[test]
    fn a_folder_that_is_gone_or_cannot_be_read_is_not_opened() {
        let place = Place::new();
        place.write("elsewhere/a");
        symlink(place.path("elsewhere"), place.path("linked")).unwrap();
        // The person's own folder may be a link.
        let linked = full_folder(&place.path("linked")).unwrap();
        assert_eq!(linked, place.path("elsewhere"));
        for gone in ["nowhere", "elsewhere/a"] {
            let refused = full_folder(&place.path(gone));
            assert!(matches!(refused, Err(Error::NotFound(_))), "{refused:?}");
        }

        let odd = place.path("").join(OsStr::from_bytes(b"odd\xff"));
        fs::create_dir(&odd).unwrap();
        let refused = full_folder(&odd).unwrap_err().to_string();
        assert!(refused.contains("isn't written in UTF-8"), "{refused}");

        let closed = place.path("closed");
        fs::create_dir(&closed).unwrap();
        let allow = |mode| fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
        allow(0o000);
        // Whoever may read everything sees nothing here.
        let readable = fs::read_dir(&closed).is_ok();
        let refused = full_folder(&closed);
        allow(0o700);
        if !readable {
            let refused = refused.unwrap_err().to_string();
            assert!(refused.contains("Permission denied"), "{refused}");
        }
    }

    #[test]
    fn a_conversation_that_is_being_removed_or_whose_folder_is_replaced_is_not_opened() {
        let place = Place::new();
        let core = Core::open(&place.path("data"), Vec::new()).unwrap();
        // With the folder in which it works, inside its own.
        let conversation = |id: &str, works_in: talk::Place| {
            let about = talk::Conversation {
                prepare: None,
                id: id.to_owned(),
                at: Timestamp::now(),
                by: Some(Asker::page(None)),
                product: None,
                place: works_in,
                engine: talk::Engine {
                    name: "fake".to_owned(),
                    command: vec!["fake".to_owned()],
                    model: None,
                    effort: None,
                    mode: None,
                    shown_mode: None,
                    begins: None,
                },
                automation: None,
                makes: None,
                asked: None,
                from: None,
            };
            let dir = core.conversations_dir().join(id);
            talk::create(&dir, &about).unwrap();
            dir
        };
        let copy = || talk::Place::Copy {
            repository: place.path("shop"),
            commit: "0".repeat(40),
            taken: Vec::new(),
            included: Vec::new(),
        };
        for (id, works_in, name) in [
            ("c1", talk::Place::Empty, "files"),
            ("c2", copy(), "worktree"),
        ] {
            let dir = conversation(id, works_in);
            let refused = core.folder_to_open(id);
            assert!(matches!(refused, Err(Error::NotFound(_))), "{refused:?}");
            place.write(format!("elsewhere/{id}/file"));
            symlink(place.path(&format!("elsewhere/{id}")), dir.join(name)).unwrap();
            let refused = core.folder_to_open(id).unwrap_err().to_string();
            assert!(refused.contains("there is a link"), "{refused}");
            fs::remove_file(dir.join(name)).unwrap();
            fs::create_dir(dir.join(name)).unwrap();
            assert_eq!(core.folder_to_open(id).unwrap(), dir.join(name));

            talk::say(&dir, &Asker::page(None), None, vec![What::Delete {}]).unwrap();
            let refused = core.folder_to_open(id).unwrap_err().to_string();
            assert!(refused.contains("is being removed"), "{refused}");
        }
    }

    #[test]
    fn an_editor_gets_the_desktop_and_nothing_of_flab_or_the_folder() {
        let place = Place::new();
        for folder in ["home", "opened/bin", "data", "bin"] {
            fs::create_dir_all(place.path(folder)).unwrap();
        }
        let opened = place.path("opened");
        let kept_out = [opened.clone(), place.path("data")];
        let set = |name: &str, value: &OsStr| (OsString::from(name), value.to_owned());
        let mut path = place.search(&["opened/bin", "bin", "data"]);
        path.push(":relative");
        let all = [
            set("HOME", place.path("home").as_os_str()),
            set("DISPLAY", OsStr::new(":0")),
            set("LC_TIME", OsStr::new("de_DE.UTF-8")),
            set("XDG_RUNTIME_DIR", OsStr::new("/run/user/1")),
            set("KDE_SESSION_VERSION", OsStr::new("6")),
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
        let kept = environment(all.clone(), &opened, &kept_out);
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
                "KDE_SESSION_VERSION",
                "SSH_AUTH_SOCK",
                "PATH"
            ]
        );
        assert_eq!(kept[6].1, place.path("bin"));

        // The editor finds the person's own settings also with the home folder opened.
        let home = place.path("home");
        let kept = environment(all, &home, &[]);
        assert!(kept.contains(&("HOME".into(), home.into())));
    }

    #[test]
    fn a_start_that_fails_says_why() {
        let place = Place::new();
        let started = |name: &str, text: &str| {
            program::write(&place.path(name), text);
            start(Command::new(place.path(name)), "VSCodium")
        };
        started("fine", FINE).unwrap();
        for (name, text, words) in [
            (
                "fails",
                "#!/bin/sh\nexit 3\n",
                "VSCodium didn't open: its program ended with exit status: 3",
            ),
            (
                "broken",
                "#!/nowhere/sh\n",
                "VSCodium didn't open: No such file",
            ),
        ] {
            let refused = started(name, text).unwrap_err().to_string();
            assert!(refused.contains(words), "{refused}");
        }
    }

    #[test]
    fn an_editor_that_ends_later_is_not_left_as_a_zombie() {
        let place = Place::new();
        // It ends by itself, so nothing is left behind if the test fails.
        let text = r#"#!/bin/sh
here=$(dirname "$0")
echo $$ > "$here/pid.part"
mv "$here/pid.part" "$here/pid"
for i in $(seq 1500); do
  [ -e "$here/close" ] && exit 0
  sleep 0.02
done"#;
        program::write(&place.path("waits"), text);
        start(Command::new(place.path("waits")), "VSCodium").unwrap();
        wait_until("start", || place.path("pid").exists());
        let pid = fs::read_to_string(place.path("pid")).unwrap();
        let process = Path::new("/proc").join(pid.trim());
        assert!(process.exists());
        place.write("close");
        // A zombie would stay there as long as this process does.
        wait_until("end", || !process.exists());
    }
}
