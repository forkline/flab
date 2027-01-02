//! Flab's desktop app: windows on the page of a running Flab, and nothing else. `flab` starts it. See
//! `docs/decisions/0108-the-desktop-app.md`.
//!
//! There is no command that a page could call. All that this program does for the page is to sign it
//! in, to open links in the system's browser, and to say what the page itself can't: that it hangs,
//! that Flab has ended, or that the end of the day hasn't run.
//!
//! Without a window, it can also only say something (`--say`) or only ask for a folder
//! (`--choose-folder`), each for `flab`.

mod app;
mod choose;
mod download;
mod engine;
mod features;
mod guard;
mod log;
mod memory;
mod notice;
mod server;
mod window;

use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use flab_local::app::{CHOOSE_FOLDER, ConversationId, Place, Reply, Wish};
use gtk::glib::{self, MainContext};
use rustix::process::{Resource, Rlimit, getrlimit, setrlimit, setsid};
use tauri::RunEvent;

use crate::app::App;
use crate::engine::Engine;
use crate::log::Log;
use crate::server::Flab;

/// The one before may still be waiting for its Flab to end.
const FOR_THE_LAST_ONE: Duration = Duration::from_secs(15);

/// What `flab` starts it with.
struct Given {
    program: PathBuf,
    data: PathBuf,
    port: Option<u16>,
    folder: Option<String>,
    conversation: Option<ConversationId>,
    /// The user's cache folder, if a variable names it. This program has another one.
    cache: Option<OsString>,
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    // It stays in the session of the Flab that asks, so Ctrl+C there ends it too.
    if let [flag, start] = args.as_slice()
        && flag == CHOOSE_FOLDER
    {
        return match choose::folder(start) {
            Ok(()) => ExitCode::SUCCESS,
            Err(problem) => {
                eprintln!("flab-app: {problem}");
                ExitCode::FAILURE
            }
        };
    }
    // Closing the terminal doesn't end it, and Ctrl+C there doesn't reach it. It fails only if this is
    // the first process of a session already.
    let _ = setsid();
    // WebKit ends the program when its sandbox doesn't start, and nobody needs its memory in a file.
    let limit = getrlimit(Resource::Core);
    let _ = setrlimit(
        Resource::Core,
        Rlimit {
            current: Some(0),
            ..limit
        },
    );
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            report(&Reply::Problem(problem));
            ExitCode::FAILURE
        }
    }
}

/// Tells `flab`, which waits for this one line.
fn report(reply: &Reply) {
    let mut out = io::stdout();
    if let Ok(line) = serde_json::to_string(reply) {
        // It may not wait any more.
        let _ = writeln!(out, "{line}").and_then(|()| out.flush());
    }
}

fn run(args: Vec<OsString>) -> Result<(), String> {
    // What `flab` has to say when it was started from the applications menu and can't go on.
    if let [flag, text] = args.as_slice()
        && flag == "--say"
    {
        return notice::say(&text.to_string_lossy());
    }
    let given = read(args.into_iter())?;
    let place = Place::new(&given.data).map_err(|error| error.to_string())?;
    let claim = place.claim(FOR_THE_LAST_ONE);
    let claim = claim.map_err(|error| error.to_string())?;
    let claim = Arc::new(claim.ok_or("Flab's window is open already")?);
    let log = Log::open(&place.log()).map_err(|error| error.to_string())?;
    // The class of the windows. `flab-app.desktop` is found by it.
    glib::set_prgname(Some("flab-app"));
    glib::set_application_name("Flab");
    if place.cache().ok() != Some(glib::user_cache_dir()) {
        return Err("start it with `flab`".to_owned());
    }
    gtk::init().map_err(|_| "there is no desktop to open a window on")?;

    let flab = Flab {
        program: given.program,
        data: given.data,
        place: place.clone(),
        log,
        cache: given.cache,
    };
    let server = flab.find_or_start(given.port)?;
    let storage = place.storage();
    let engine = Engine::new(&storage, server.port);
    let engine = MainContext::default().block_on(engine)?;
    let tauri = tauri::Builder::default()
        .build(tauri::generate_context!())
        .map_err(|error| error.to_string())?;
    App::begin(
        tauri.handle().clone(),
        flab,
        server,
        engine,
        claim,
        Wish {
            folder: given.folder,
            conversation: given.conversation,
            token: None,
        },
    );
    tauri.run(|_, event| {
        // The app ends itself, after the question of the last window and with its own Flab.
        if let RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
    Ok(())
}

fn read(mut args: impl Iterator<Item = OsString>) -> Result<Given, String> {
    let (mut program, mut data, mut port) = (None, None, None);
    let (mut folder, mut conversation, mut cache) = (None, None, None);
    while let Some(name) = args.next() {
        let value = args.next().ok_or("start it with `flab`")?;
        match name.to_str() {
            Some("--flab") => program = Some(PathBuf::from(value)),
            Some("--data") => data = Some(PathBuf::from(value)),
            Some("--port") => port = value.to_str().and_then(|port| port.parse().ok()),
            Some("--folder") => folder = value.into_string().ok(),
            Some("--conversation") => {
                let id = value.into_string().unwrap_or_default();
                conversation = Some(id.try_into().map_err(str::to_owned)?);
            }
            Some("--cache") => cache = Some(value),
            _ => return Err("start it with `flab`".to_owned()),
        }
    }
    match (program, data) {
        (Some(program), Some(data)) if program.is_absolute() && data.is_absolute() => Ok(Given {
            program,
            data,
            port,
            folder,
            conversation,
            cache,
        }),
        _ => Err("start it with `flab`".to_owned()),
    }
}
