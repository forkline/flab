//! Only asks for a folder with the system's dialog, says which one, and ends. No WebKit, no page and
//! no socket: the window of Flab is another process, and nothing in it can reach this one. See
//! `docs/decisions/0108-the-desktop-app.md`.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::thread;

use flab_local::app::CHOOSER_OPEN;
use gtk::glib;
use gtk::prelude::*;
use gtk::{FileChooserAction, FileChooserNative, ResponseType, Window};

/// The dialog of the desktop where a portal gives one, and else GTK's own. See
/// [`flab_local::app::CHOOSE_FOLDER`] for what it prints.
pub fn folder(start: &OsStr) -> Result<(), String> {
    // As the window of Flab, so that a desktop keeps them together.
    glib::set_prgname(Some("flab-app"));
    glib::set_application_name("Flab");
    gtk::init().map_err(|_| "there is no desktop to open a window on")?;
    // Flab holds the other end of the input. When it closes, nobody waits for the answer.
    thread::spawn(|| {
        let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
        std::process::exit(0);
    });
    let dialog = FileChooserNative::new(
        Some("Choose a folder for Flab"),
        None::<&Window>,
        FileChooserAction::SelectFolder,
        Some("_Choose"),
        Some("_Cancel"),
    );
    dialog.set_current_folder(start);
    say(CHOOSER_OPEN.as_bytes())?;
    if dialog.run() == ResponseType::Accept
        && let Some(folder) = dialog.filename()
    {
        say(&[folder.as_os_str().as_bytes(), b"\0"].concat())?;
    }
    Ok(())
}

fn say(bytes: &[u8]) -> Result<(), String> {
    let mut out = io::stdout();
    let said = out.write_all(bytes).and_then(|()| out.flush());
    said.map_err(|error| error.to_string())
}
