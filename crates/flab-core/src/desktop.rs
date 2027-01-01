//! Flab in the applications menu: a desktop entry and its icon, in the person's own data folder of
//! XDG. See `docs/decisions/0108-the-desktop-app.md`.
//!
//! Both files are inside this program, and each says that it is Flab's. Flab writes over and deletes
//! only those that say so, and never a link.

use std::env;
use std::fs::{self, File};
use std::io::{self, Write as _};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;

use crate::error::at;
use crate::{Error, Result};

/// Their names stay, because the window's class is `flab-app`, by which its entry is found.
const ENTRY: &str = include_str!("../../flab-app/desktop/flab-app.desktop");
const ICON: &str = include_str!("../../flab-app/desktop/flab.svg");
/// What says that a file is Flab's.
const ENTRY_MARK: &str = "X-Flab-Own=true";
const ICON_MARK: &str = "<!-- Flab wrote this file, and may change or delete it. -->";
/// The switch of `flab` that the entry starts it with.
pub const FROM_MENU: &str = "--from-menu";
/// A larger file isn't one of Flab's.
const LARGEST: u64 = 64 * 1024;

/// The entry of one person, for one `flab`.
pub struct Menu {
    /// `$XDG_DATA_HOME`, or `~/.local/share`.
    data: PathBuf,
    /// The `flab` that the entry is to start.
    program: PathBuf,
}

/// What Setup says about it.
#[derive(Debug, Serialize)]
pub struct MenuState {
    /// Flab's entry is there.
    pub added: bool,
    /// The program that it starts.
    pub program: Option<PathBuf>,
    /// The file of the entry.
    pub file: PathBuf,
    /// Why Flab can't add it, and what to do.
    pub problem: Option<String>,
}

/// What taking it out did.
#[derive(Debug, Default, Serialize)]
pub struct Removed {
    pub removed: bool,
    /// Why a file of the same name stays, in a sentence each.
    pub left: Vec<String>,
}

enum There {
    Nothing,
    /// What the file says.
    Flabs(String),
    /// Why it isn't Flab's to change.
    Other(String),
}

/// The variable that names the program of the window, `flab-app`. Empty means that there is none.
pub const APP: &str = "FLAB_APP";

/// The program `flab-app`: the one that [`APP`] names, or else the one beside this program or on
/// `PATH`. Without one, why, unless [`APP`] is empty.
pub fn app_program() -> std::result::Result<PathBuf, Option<String>> {
    if let Some(chosen) = env::var_os(APP) {
        if chosen.is_empty() {
            return Err(None);
        }
        return if is_program(Path::new(&chosen)) {
            std::path::absolute(&chosen).map_err(|error| Some(error.to_string()))
        } else {
            let chosen = chosen.display();
            Err(Some(format!("{APP} names {chosen}, which isn't a program")))
        };
    }
    let beside = env::current_exe()
        .ok()
        .map(|flab| flab.with_file_name("flab-app"));
    beside
        .filter(|program| is_program(program))
        .or_else(|| on_path("flab-app"))
        .ok_or_else(|| Some("`flab-app`, the program of the window, isn't installed".to_owned()))
}

/// The program of this name in a folder of `PATH` that is written in full.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(name))
        .find(|program| is_program(program))
}

pub(crate) fn is_program(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
}

/// Whether there is a desktop here that somebody can see, as far as Flab can tell, so one with an
/// applications menu and with windows. Over SSH and in WSL there is none.
pub fn has_desktop() -> bool {
    why_no_desktop().is_none()
}

/// Why there is none, in a sentence.
pub fn why_no_desktop() -> Option<&'static str> {
    let set = |name: &str| env::var_os(name).is_some_and(|value| !value.is_empty());
    if !cfg!(target_os = "linux") {
        return Some("Flab knows only the desktops of Linux.");
    }
    if set("SSH_CONNECTION") {
        return Some("Flab was started over SSH, so it has no desktop here.");
    }
    if ["WSL_DISTRO_NAME", "WSL_INTEROP"].into_iter().any(set) {
        return Some("Flab runs in WSL, where it has no desktop.");
    }
    if !["DISPLAY", "WAYLAND_DISPLAY"].into_iter().any(set) {
        return Some("Flab was started without a desktop.");
    }
    None
}

impl Menu {
    /// The one of whoever runs this program, for this program.
    pub fn here() -> Result<Self> {
        let full = |name| {
            let path = env::var_os(name).map(PathBuf::from);
            path.filter(|path| path.is_absolute())
        };
        let data = full("XDG_DATA_HOME").or_else(|| Some(full("HOME")?.join(".local/share")));
        let data = data.ok_or_else(|| {
            Error::Failed(
                "there is no home folder for an entry, as `HOME` isn't set. Set it to the full \
                 path of yours, and try again"
                    .to_owned(),
            )
        })?;
        let program = env::current_exe().map_err(at(Path::new("flab")))?;
        Ok(Self::new(data, program))
    }

    pub fn new(data: PathBuf, program: PathBuf) -> Self {
        Self { data, program }
    }

    pub fn entry(&self) -> PathBuf {
        self.data.join("applications/flab-app.desktop")
    }

    pub fn icon(&self) -> PathBuf {
        self.data.join("icons/hicolor/scalable/apps/flab.svg")
    }

    /// The program that the entry is to start.
    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn state(&self) -> Result<MenuState> {
        let (added, program, problem) = match self.there_entry()? {
            There::Flabs(text) => (true, named_in(&text), None),
            There::Other(why) => (false, None, Some(why)),
            There::Nothing => {
                let other = match self.there_icon()? {
                    There::Other(why) => Some(why),
                    _ => None,
                };
                (false, None, self.unfit().or(other))
            }
        };
        Ok(MenuState {
            added,
            program,
            file: self.entry(),
            problem,
        })
    }

    /// Writes both files, or neither. Once more is no error.
    pub fn add(&self) -> Result<()> {
        if let Some(why) = self.unfit() {
            return Err(Error::Conflict(why));
        }
        let program = self.program.to_str().expect("it is fit");
        let entry = self.there_entry()?;
        let icon = self.there_icon()?;
        for there in [&entry, &icon] {
            if let There::Other(why) = there {
                return Err(Error::Conflict(why.clone()));
            }
        }
        let new_icon = matches!(icon, There::Nothing);
        let text = format!("{ICON}{ICON_MARK}\n");
        write(&self.icon(), &text, new_icon)?;
        let new_entry = matches!(entry, There::Nothing);
        if let Err(error) = write(&self.entry(), &entry_of(program), new_entry) {
            if new_icon {
                let _ = fs::remove_file(self.icon());
            }
            return Err(error);
        }
        // Desktops read the icons again when the folder of their theme is newer.
        let theme = File::open(self.data.join("icons/hicolor"));
        let _ = theme.and_then(|theme| theme.set_modified(SystemTime::now()));
        Ok(())
    }

    /// Deletes those of the two files that are Flab's.
    pub fn remove(&self) -> Result<Removed> {
        let mut done = Removed::default();
        let both = [
            (self.entry(), self.there_entry()?),
            (self.icon(), self.there_icon()?),
        ];
        for (file, there) in both {
            match there {
                There::Flabs(_) => {
                    fs::remove_file(&file).map_err(at(&file))?;
                    done.removed = true;
                }
                There::Other(why) => done.left.push(why),
                There::Nothing => {}
            }
        }
        match (done.removed, done.left.first()) {
            (false, Some(why)) => Err(Error::Conflict(why.clone())),
            _ => Ok(done),
        }
    }

    /// Puts this program in Flab's entry if the one that it names is gone. It never makes an entry,
    /// and leaves one that another installation of Flab still answers to. Gives back the one that
    /// was named, if it changed anything.
    pub fn repair(&self) -> Result<Option<PathBuf>> {
        let There::Flabs(text) = self.there_entry()? else {
            return Ok(None);
        };
        let Some(named) = named_in(&text) else {
            return Ok(None);
        };
        let gone = matches!(named.try_exists(), Ok(false));
        if named == self.program || self.unfit().is_some() {
            return Ok(None);
        }
        if !gone && !updated(&named, &self.program) {
            return Ok(None);
        }
        let (Some(before), Some(now)) = (named.to_str(), self.program.to_str()) else {
            return Ok(None);
        };
        // Only where the program is named, so that what somebody changed stays.
        let changed: String = text
            .split_inclusive('\n')
            .map(|line| {
                if line.starts_with("Exec=") {
                    line.replacen(&quoted(before), &quoted(now), 1)
                } else if line.starts_with("TryExec=") {
                    line.replacen(&escaped(before), &escaped(now), 1)
                } else {
                    line.to_owned()
                }
            })
            .collect();
        write(&self.entry(), &changed, false)?;
        Ok(Some(named))
    }

    /// Why this program can't be in an entry, and what to do instead.
    fn unfit(&self) -> Option<String> {
        if let Some(cache) = cache_of(&self.program) {
            return Some(format!(
                "this Flab runs from the cache of {cache}, which is emptied some day, and then the \
                 entry would start nothing. Install Flab with `npm install -g @forkline/flab`, and \
                 add it with that one"
            ));
        }
        let shown = self.program.display();
        let Some(path) = self.program.to_str() else {
            return Some(format!(
                "{shown} isn't written in UTF-8, so no entry can name it. Install Flab in another \
                 folder"
            ));
        };
        // The specification has no `=` there. It writes `%` twice, but GLib looks for the program
        // before it reads that as one, and then GNOME shows nothing.
        if path.contains(['=', '%']) || path.chars().any(char::is_control) {
            return Some(format!(
                "no entry can start {shown}, which has a `=`, a `%` or a control character in it. \
                 Install Flab in another folder"
            ));
        }
        (!self.program.is_file()).then(|| {
            "the program of this Flab was replaced or removed since it started. Start Flab again"
                .to_owned()
        })
    }

    fn there_entry(&self) -> Result<There> {
        there(&self.entry(), |text| {
            text.lines().any(|line| line.trim_end() == ENTRY_MARK)
        })
    }

    fn there_icon(&self) -> Result<There> {
        there(&self.icon(), |text| text.contains(ICON_MARK))
    }
}

/// What is at a place where Flab would write.
fn there(file: &Path, marked: impl Fn(&str) -> bool) -> Result<There> {
    let shown = file.display();
    let about = match fs::symlink_metadata(file) {
        Ok(about) => about,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(There::Nothing),
        Err(error) => return Err(at(file)(error)),
    };
    if about.is_symlink() {
        return Ok(There::Other(format!(
            "{shown} is a link, which Flab neither writes through nor removes. Remove it yourself, \
             then try again"
        )));
    }
    if about.is_file() && about.len() <= LARGEST {
        let text = fs::read(file).map_err(at(file))?;
        if let Ok(text) = String::from_utf8(text)
            && marked(&text)
        {
            return Ok(There::Flabs(text));
        }
    }
    Ok(There::Other(format!(
        "{shown} isn't Flab's, so Flab leaves it as it is. Move it away, then try again"
    )))
}

/// The whole file or nothing. A `new` one takes the place of nothing that appeared meanwhile.
fn write(file: &Path, content: &str, new: bool) -> Result<()> {
    let folder = file.parent().expect("it is a file in a folder");
    fs::create_dir_all(folder).map_err(at(folder))?;
    let mut draft = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    draft
        .write_all(content.as_bytes())
        .and_then(|()| {
            let readable = fs::Permissions::from_mode(0o644);
            draft.as_file().set_permissions(readable)
        })
        .and_then(|()| draft.as_file().sync_data())
        .map_err(at(file))?;
    let kept = if new {
        draft.persist_noclobber(file)
    } else {
        draft.persist(file)
    };
    kept.map_err(|error| at(file)(error.error))?;
    Ok(())
}

/// The entry that starts this program.
fn entry_of(program: &str) -> String {
    let mut entry = String::new();
    for line in ENTRY.lines() {
        if line.starts_with("Exec=") {
            entry += &format!("Exec={} {FROM_MENU}\n", quoted(program));
            entry += &format!("TryExec={}\n", escaped(program));
        } else {
            entry += line;
            entry.push('\n');
        }
    }
    entry + ENTRY_MARK + "\n"
}

/// The program in `Exec=`, quoted as the Desktop Entry Specification says. A backslash is escaped
/// twice: once in the quotes, and once as in every value.
fn quoted(program: &str) -> String {
    let mut quoted = String::from("\"");
    for character in program.chars() {
        match character {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str(r"\\");
                quoted.push(character);
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

/// A value that is read as it is, such as `TryExec=`.
fn escaped(value: &str) -> String {
    value.replace('\\', r"\\")
}

/// The program that an entry names.
fn named_in(entry: &str) -> Option<PathBuf> {
    let value = entry
        .lines()
        .find_map(|line| line.strip_prefix("TryExec="))?;
    Some(PathBuf::from(value.replace(r"\\", "\\")))
}

/// Whose cache a program runs from, if it does.
fn cache_of(program: &Path) -> Option<&'static str> {
    let parts: Vec<_> = program
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    if parts.iter().any(|part| part == "_npx") {
        return Some("npx");
    }
    let bunx = |part: &str| part.starts_with("bunx-") || part.starts_with(".bunx-");
    if parts.iter().any(|part| bunx(part)) {
        return Some("bunx");
    }
    // `…/dlx/<what>/<when>/node_modules/…`
    parts
        .windows(4)
        .any(|four| four[0] == "dlx" && four[3] == "node_modules")
        .then_some("`pnpm dlx`")
}

/// pnpm keeps each version in a folder of its own, also after an update. So the program that was
/// named is still there, and is no installation of its own.
fn updated(named: &Path, program: &Path) -> bool {
    match (in_pnpm(named), in_pnpm(program)) {
        (Some((one, before)), Some((other, now))) => one == other && later(&now, &before),
        _ => false,
    }
}

/// The folder with all versions of Flab's program in a store of pnpm, and the version of this one.
fn in_pnpm(program: &Path) -> Option<(PathBuf, String)> {
    let parts: Vec<_> = program
        .components()
        .map(|part| part.as_os_str().to_str())
        .collect::<Option<_>>()?;
    let before = |end: usize| parts[..end].iter().collect::<PathBuf>();
    parts.iter().enumerate().find_map(|(at, part)| match *part {
        // pnpm 11 and newer: `links/@forkline/flab-linux-x64-gnu/<version>/…`
        "links" => {
            let [scope, package, version] = parts.get(at + 1..at + 4)? else {
                return None;
            };
            let ours = *scope == "@forkline" && package.starts_with("flab-linux-");
            ours.then(|| (before(at + 3), (*version).to_owned()))
        }
        // Older ones: `.pnpm/@forkline+flab-linux-x64-gnu@<version>/…`
        ".pnpm" => {
            let folder = parts.get(at + 1)?;
            let (package, version) = folder.rsplit_once('@')?;
            let ours = package.starts_with("@forkline+flab-linux-");
            ours.then(|| (before(at + 1).join(package), version.to_owned()))
        }
        _ => None,
    })
}

/// Whether one version of Flab comes after another, such as `0.1.0` after `0.1.0-rc.2`.
fn later(one: &str, other: &str) -> bool {
    let number = |part: &str| part.parse::<u64>().ok();
    let order = |version: &str| {
        let (release, before) = match version.split_once('-') {
            Some((release, before)) => (release, Some(before)),
            None => (version, None),
        };
        let release: Vec<_> = release.split('.').map(number).collect();
        let before: Option<Vec<_>> = before.map(|before| {
            let parts = before.split('.');
            parts.map(|part| (number(part), part.to_owned())).collect()
        });
        // A release comes after all that lead up to it.
        (release, before.is_none(), before)
    };
    order(one) > order(other)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::process::Command;
    use std::thread::sleep;
    use std::time::Duration;

    use super::*;
    use crate::program;

    /// A data folder, and a program in a folder of this name.
    fn menu(dir: &Path, program: &str) -> Menu {
        let program = dir.join(program);
        let says = "#!/bin/sh\nprintf '%s\\n' \"$0\" \"$@\" >\"$SAID\"\n";
        program::write(&program, says);
        Menu::new(dir.join("data"), program)
    }

    fn read(file: &Path) -> String {
        fs::read_to_string(file).unwrap()
    }

    fn refusal(result: Result<impl std::fmt::Debug>) -> String {
        match result {
            Err(Error::Conflict(why)) => why,
            other => panic!("not refused: {other:?}"),
        }
    }

    #[test]
    fn both_files_are_added_and_taken_out_again() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), "bin/flab");
        assert!(!menu.state().unwrap().added);
        menu.add().unwrap();
        // Once more is no error.
        menu.add().unwrap();
        let entry = read(&menu.entry());
        let program = menu.program().display();
        for line in [
            "Name=Flab".to_owned(),
            "StartupWMClass=flab-app".to_owned(),
            "Icon=flab".to_owned(),
            format!("Exec=\"{program}\" --from-menu"),
            format!("TryExec={program}"),
            "X-Flab-Own=true".to_owned(),
        ] {
            assert!(entry.lines().any(|one| one == line), "{line}: {entry}");
        }
        assert!(read(&menu.icon()).starts_with("<svg"));
        let mode = |file: PathBuf| fs::metadata(file).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(menu.entry()), mode(menu.icon())), (0o644, 0o644));
        let state = menu.state().unwrap();
        assert!(state.added && state.problem.is_none(), "{state:?}");
        assert_eq!(state.program.as_deref(), Some(menu.program()));
        // Nothing else is left behind.
        let applications = menu.entry().parent().unwrap().to_owned();
        assert_eq!(fs::read_dir(applications).unwrap().count(), 1);

        let done = menu.remove().unwrap();
        assert!(done.removed && done.left.is_empty(), "{done:?}");
        assert!(!menu.entry().exists() && !menu.icon().exists());
        assert!(!menu.remove().unwrap().removed);
    }

    #[test]
    fn a_file_that_is_not_flabs_stays_as_it_is() {
        for name in [
            "applications/flab-app.desktop",
            "icons/hicolor/scalable/apps/flab.svg",
        ] {
            let dir = tempfile::tempdir().unwrap();
            let menu = menu(dir.path(), "bin/flab");
            let file = dir.path().join("data").join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "[Desktop Entry]\nName=Mine\n").unwrap();
            for why in [refusal(menu.add()), refusal(menu.remove())] {
                assert!(why.contains("isn't Flab's") && why.contains(name), "{why}");
            }
            assert!(menu.state().unwrap().problem.unwrap().contains(name));
            assert_eq!(read(&file), "[Desktop Entry]\nName=Mine\n");
            // Neither was written.
            let other = if file == menu.entry() {
                menu.icon()
            } else {
                menu.entry()
            };
            assert!(!other.exists(), "{name}");
        }
    }

    #[test]
    fn a_link_is_not_written_through_nor_removed() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), "bin/flab");
        // Even to a file that has the mark.
        let elsewhere = dir.path().join("dotfiles");
        fs::write(&elsewhere, "X-Flab-Own=true\nTryExec=/gone/flab\n").unwrap();
        fs::create_dir_all(menu.entry().parent().unwrap()).unwrap();
        symlink(&elsewhere, menu.entry()).unwrap();
        for why in [refusal(menu.add()), refusal(menu.remove())] {
            assert!(why.contains("is a link"), "{why}");
        }
        assert_eq!(menu.repair().unwrap(), None);
        assert!(menu.entry().is_symlink());
        assert_eq!(read(&elsewhere), "X-Flab-Own=true\nTryExec=/gone/flab\n");
    }

    #[test]
    fn what_is_flabs_goes_although_the_other_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), "bin/flab");
        menu.add().unwrap();
        fs::write(menu.icon(), "<svg/>").unwrap();
        let done = menu.remove().unwrap();
        assert!(done.removed, "{done:?}");
        assert!(done.left[0].contains("flab.svg"), "{done:?}");
        assert!(!menu.entry().exists());
        assert_eq!(read(&menu.icon()), "<svg/>");
    }

    #[test]
    fn without_the_entry_there_is_no_icon_either() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), "bin/flab");
        let applications = menu.entry().parent().unwrap().to_owned();
        fs::create_dir_all(&applications).unwrap();
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o500)).unwrap();
        let added = menu.add();
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(added.is_err());
        assert!(!menu.entry().exists() && !menu.icon().exists());
    }

    #[test]
    fn a_program_that_will_not_stay_gets_no_entry() {
        for (program, why) in [
            (
                ".npm/_npx/0e86/node_modules/@forkline/flab-linux-x64-gnu/bin/flab",
                "cache of npx",
            ),
            (
                ".cache/pnpm/dlx/5240/19a-1/node_modules/.pnpm/flab",
                "cache of `pnpm dlx`",
            ),
            (
                "bunx-1000-@forkline/flab@latest/node_modules/flab",
                "cache of bunx",
            ),
            (
                ".bun/install/cache/.bunx-1000/@forkline/flab",
                "cache of bunx",
            ),
            ("a=b/flab", "which has a `=`"),
            ("100%/flab", "which has a `=`, a `%`"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let menu = menu(dir.path(), program);
            let said = refusal(menu.add());
            assert!(said.contains(why), "{program}: {said}");
            assert_eq!(menu.state().unwrap().problem, Some(said));
            assert!(!menu.entry().exists() && !menu.icon().exists(), "{program}");
        }
        let dir = tempfile::tempdir().unwrap();
        let gone = Menu::new(dir.path().join("data"), dir.path().join("flab (deleted)"));
        assert!(refusal(gone.add()).contains("Start Flab again"));
        // A folder that only has such a name is no cache.
        assert_eq!(cache_of(Path::new("/home/ana/dlx/flab/target/flab")), None);
    }

    /// A path with everything that the specification has a rule for.
    const ODD: &str = "o d\\d \"q\" 'q' $HOME `id` ;&|<>~*?#()/flab";

    #[test]
    fn a_path_is_quoted_so_that_the_desktop_starts_it() {
        assert_eq!(quoted("/a b/flab"), "\"/a b/flab\"");
        assert_eq!(quoted("/$`\"\\"), r#""/\\$\\`\\"\\\\""#);
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), ODD);
        menu.add().unwrap();
        assert_eq!(
            menu.state().unwrap().program.as_deref(),
            Some(menu.program())
        );
        match Command::new("desktop-file-validate")
            .arg(menu.entry())
            .output()
        {
            Ok(checked) => {
                let said = String::from_utf8_lossy(&checked.stdout);
                assert!(checked.status.success(), "{said}");
            }
            Err(_) => eprintln!("skipped: desktop-file-validate isn't installed"),
        }
        // The reader of GLib, as most desktops have it. It also looks at `TryExec`.
        let said = dir.path().join("said");
        let launched = Command::new("gio")
            .arg("launch")
            .arg(menu.entry())
            .env("HOME", dir.path())
            .env("SAID", &said)
            .status();
        let Ok(launched) = launched else {
            return eprintln!("skipped: gio isn't installed");
        };
        assert!(launched.success());
        let wanted = format!("{}\n--from-menu\n", menu.program().display());
        for _ in 0..500 {
            if fs::read_to_string(&said).is_ok_and(|said| said == wanted) {
                return;
            }
            sleep(Duration::from_millis(20));
        }
        panic!("it started {:?}", fs::read_to_string(&said));
    }

    #[test]
    fn an_entry_that_names_a_program_that_is_gone_gets_this_one() {
        let dir = tempfile::tempdir().unwrap();
        let old = menu(dir.path(), "node 22/a b/flab");
        // No entry, and none is made.
        assert_eq!(old.repair().unwrap(), None);
        assert!(!old.entry().exists());
        old.add().unwrap();
        // Somebody changed the name.
        let changed = read(&old.entry()).replace("Name=Flab\n", "Name=My Flab\n");
        fs::write(old.entry(), &changed).unwrap();

        // Two installations that both are there: it stays as it is.
        let new = menu(dir.path(), "node 24/a b/flab");
        assert_eq!(new.repair().unwrap(), None);
        assert_eq!(read(&new.entry()), changed);

        fs::remove_file(old.program()).unwrap();
        // Not one from a cache.
        let passing = menu(dir.path(), "_npx/1/flab");
        assert_eq!(passing.repair().unwrap(), None);
        assert_eq!(read(&new.entry()), changed);

        assert_eq!(new.repair().unwrap().as_deref(), Some(old.program()));
        let entry = read(&new.entry());
        assert_eq!(entry, changed.replace("node 22", "node 24"));
        assert_eq!(new.repair().unwrap(), None);
    }

    #[test]
    fn a_file_that_is_not_flabs_is_never_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let menu = menu(dir.path(), "bin/flab");
        fs::create_dir_all(menu.entry().parent().unwrap()).unwrap();
        let theirs = "Exec=\"/gone/flab\"\nTryExec=/gone/flab\n";
        fs::write(menu.entry(), theirs).unwrap();
        assert_eq!(menu.repair().unwrap(), None);
        assert_eq!(read(&menu.entry()), theirs);
    }

    #[test]
    fn an_update_of_pnpm_moves_the_entry_and_nothing_older_does() {
        let package = "node_modules/@forkline/flab-linux-x64-gnu/bin/flab";
        for (before, after) in [
            (
                "store/v11/links/@forkline/flab-linux-x64-gnu/0.1.0-rc.2/a1/",
                "store/v11/links/@forkline/flab-linux-x64-gnu/0.1.0/b2/",
            ),
            (
                "global/5/.pnpm/@forkline+flab-linux-x64-gnu@0.1.0-rc.2/",
                "global/5/.pnpm/@forkline+flab-linux-x64-gnu@0.1.0-rc.10/",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let old = menu(dir.path(), &format!("{before}{package}"));
            let new = menu(dir.path(), &format!("{after}{package}"));
            new.add().unwrap();
            // An older one that still runs doesn't take it back.
            assert_eq!(old.repair().unwrap(), None);
            old.add().unwrap();
            assert_eq!(new.repair().unwrap().as_deref(), Some(old.program()));
            assert_eq!(new.state().unwrap().program.as_deref(), Some(new.program()));
            // Another store is another installation.
            let other = menu(dir.path(), &format!("other/{after}{package}"));
            other.add().unwrap();
            assert_eq!(new.repair().unwrap(), None);
        }
    }

    #[test]
    fn a_release_comes_after_what_led_to_it() {
        for (later_one, earlier) in [
            ("0.1.0", "0.1.0-rc.2"),
            ("0.1.0-rc.10", "0.1.0-rc.9"),
            ("0.10.0", "0.9.9"),
        ] {
            assert!(later(later_one, earlier), "{later_one} {earlier}");
            assert!(!later(earlier, later_one), "{earlier} {later_one}");
        }
        assert!(!later("0.1.0", "0.1.0"));
    }
}
