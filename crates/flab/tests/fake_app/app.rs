//! Behaves like `flab-app` towards `flab`, and shows nothing. It writes down how it was started and
//! what it is asked for, and ends by itself. `FAKE_APP` can have the name of a failure.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;
use std::{env, thread};

use flab_local::app::{Place, Reply};
use serde_json::json;

const PORT: u16 = 7373;

fn main() -> ExitCode {
    let home = env::var("HOME").unwrap();
    let home = Path::new(&home);
    let args: Vec<_> = env::args().skip(1).collect();
    // The question that says what is wrong.
    if let [flag, text] = args.as_slice()
        && flag == "--say"
    {
        say(home, "said", text);
        return ExitCode::SUCCESS;
    }
    let value = |name: &str| {
        let place = args.iter().position(|arg| arg == name)?;
        args.get(place + 1).cloned()
    };
    let switches: Vec<_> = env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .filter(|name| name.contains("SANDBOX") || name.starts_with("TAURI"))
        .collect();
    let started = json!({
        "args": args, "switches": switches, "folder": env::current_dir().unwrap(),
        "data": env::var("FLAB_DATA_DIR").unwrap(), "cache": env::var("XDG_CACHE_HOME").unwrap(),
        "path": env::var("PATH").unwrap_or_default(),
        "token": env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default(),
    });
    say(home, "started", &started.to_string());
    match env::var("FAKE_APP").unwrap_or_default().as_str() {
        "" => {}
        "problem" => {
            reply(&Reply::Problem("the page didn’t load".to_owned()));
            return ExitCode::FAILURE;
        }
        said => {
            eprintln!("{said}");
            return ExitCode::FAILURE;
        }
    }

    let place = Place::new(Path::new(&value("--data").unwrap())).unwrap();
    let claim = place.claim(Duration::ZERO).unwrap().expect("a second app");
    let mut open = BTreeSet::from([value("--folder")]);
    reply(&Reply::Opened { port: PORT });
    let gate = home.parent().unwrap().join("go");
    let home_of_the_test = home.to_owned();
    thread::spawn(move || {
        // With its test, and also if nobody lets it go.
        for _ in 0..3000 {
            if gate.exists() || !home_of_the_test.exists() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        std::process::exit(0);
    });
    loop {
        let (wish, asked) = claim.next().unwrap();
        say(home, "asked", &serde_json::to_string(&wish).unwrap());
        let is_new = wish.conversation.is_none() && open.insert(wish.folder);
        asked.answer(&match is_new {
            true => Reply::Opened { port: PORT },
            false => Reply::Focused { port: PORT },
        });
    }
}

fn reply(reply: &Reply) {
    println!("{}", serde_json::to_string(reply).unwrap());
}

fn say(home: &Path, name: &str, line: &str) {
    let mut file = File::options();
    fs::create_dir_all(home).unwrap();
    let file = file.create(true).append(true).open(home.join(name));
    writeln!(file.unwrap(), "{line}").unwrap();
}
