//! How `flab` opens its own window, with a stand-in for the program of the window.

use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

use serde_json::Value;

use crate::bench::{Bench, text};

const OPENED: &str = "Flab is open in its own window.\n";
const FOCUSED: &str = "Flab is open already.";

/// `flab` as on a desktop where the window's program is installed. It draws nothing.
fn flab(bench: &Bench, args: &[&str]) -> Command {
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    for name in ["WAYLAND_DISPLAY", "SSH_CONNECTION", "WSL_DISTRO_NAME"] {
        command.env_remove(name);
    }
    let app = Path::new(env!("CARGO_BIN_EXE_flab"));
    let app = app.with_file_name("examples").join("fake-app");
    assert!(
        app.exists(),
        "build it with: cargo build -p flab --examples"
    );
    command
        .args(args)
        .env("DISPLAY", ":none")
        .env("FLAB_APP", app);
    command
}

fn output(mut command: Command) -> (bool, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = command.output().unwrap();
    (status.success(), text(&stdout), text(&stderr))
}

fn opens(bench: &Bench, args: &[&str]) -> String {
    let (worked, said, complained) = output(flab(bench, args));
    assert!(worked, "{args:?}: {complained}");
    assert_eq!(complained, "", "{args:?}");
    said
}

/// What the stand-in wrote down: how it was started, or what it was asked for.
fn lines(bench: &Bench, name: &str) -> Vec<Value> {
    let text = fs::read_to_string(bench.path("home").join(name)).unwrap_or_default();
    let lines = text.lines().map(serde_json::from_str);
    lines.collect::<Result<_, _>>().unwrap()
}

fn asked_for(bench: &Bench) -> Value {
    lines(bench, "asked").last().unwrap()["folder"].clone()
}

#[test]
fn it_opens_and_gives_the_terminal_back() {
    let bench = Bench::simple();
    let server = bench.serve();
    let mut command = flab(&bench, &[]);
    // What takes WebKit's sandbox away stays out.
    command.env("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "1");
    command.env("TAURI_WEBVIEW_AUTOMATION", "true");
    let (worked, said, complained) = output(command);
    assert_eq!(
        (worked, said.as_str(), complained.as_str()),
        (true, OPENED, "")
    );

    let started = lines(&bench, "started");
    let [started] = started.as_slice() else {
        panic!("{started:?}")
    };
    let data = bench.data();
    let data = data.to_str().unwrap();
    assert_eq!(started["args"][0], "--flab");
    assert_eq!(started["args"][2], "--data");
    assert_eq!(started["args"][3], data);
    // The user's cache folder isn't the one of the app, where a tool could reach it.
    assert_eq!(started["args"][4], "--cache");
    assert_eq!(
        started["args"][5],
        bench.path("home/cache").to_str().unwrap()
    );
    assert_eq!(
        started["cache"],
        bench.data().join("app/cache").to_str().unwrap()
    );
    // Every user can see arguments, so there is no code in them. The app makes one itself.
    assert_eq!(started["args"].as_array().unwrap().len(), 6, "{started}");
    assert_eq!(started["switches"], serde_json::json!([]));
    assert_eq!(started["folder"], "/");
    assert_eq!(started["data"], data);
    let mode = |name: &str| {
        let about = fs::metadata(bench.data().join("app").join(name)).unwrap();
        about.permissions().mode() & 0o777
    };
    assert_eq!(
        (mode(""), mode("log"), mode("socket")),
        (0o700, 0o600, 0o600)
    );

    // The running one is asked from then on.
    assert!(opens(&bench, &[]).starts_with(FOCUSED));
    let said = opens(&bench, &["--port", server.port()]);
    assert!(
        said.contains("It is the Flab at http://localhost:7373."),
        "{said}"
    );
    assert_eq!(lines(&bench, "started").len(), 1);
    assert_eq!(asked_for(&bench), Value::Null);
}

#[test]
fn a_folder_has_one_window_however_it_is_written() {
    let bench = Bench::simple();
    let _server = bench.serve();
    fs::create_dir_all(bench.path("shop/src/deep")).unwrap();
    symlink(bench.path("shop"), bench.path("home/link")).unwrap();
    let shop = bench.path("shop");
    let full = shop.to_str().unwrap();
    // The product is found by the folder of the terminal as well.
    let mut here = flab(&bench, &["."]);
    here.current_dir(bench.path("shop/src/deep"));
    let (worked, said, complained) = output(here);
    assert!(worked && said == OPENED, "{complained}");
    let started = lines(&bench, "started");
    let args = started[0]["args"].as_array().unwrap();
    let folder = args.iter().position(|arg| arg == "--folder").unwrap();
    assert_eq!(args[folder + 1], full);
    for name in [
        full,
        "../shop/",
        "link",
        "link/src",
        "../shop/src/../src/deep",
    ] {
        assert!(opens(&bench, &[name]).starts_with(FOCUSED), "{name}");
        assert_eq!(asked_for(&bench), full, "{name}");
    }

    // A repository that is no product yet, and a folder that is neither.
    fs::create_dir_all(bench.path("other/a/b")).unwrap();
    bench.git("other", &["init", "--quiet"]);
    fs::create_dir_all(bench.path("home/plain/a")).unwrap();
    // The home folder isn't meant, although it is a repository.
    bench.git("home", &["init", "--quiet"]);
    for (name, stands_for) in [("../other/a/b", "other"), ("plain/a", "home/plain/a")] {
        assert_eq!(opens(&bench, &[name]), OPENED, "{name}");
        assert_eq!(asked_for(&bench), bench.path(stands_for).to_str().unwrap());
    }
    assert_eq!(lines(&bench, "started").len(), 1);
}

#[test]
fn what_is_typed_is_a_command_or_else_a_folder() {
    let bench = Bench::simple();
    let _server = bench.serve();
    fs::create_dir_all(bench.path("home/conversations")).unwrap();
    fs::create_dir_all(bench.path("home/plain")).unwrap();
    bench.write("home/file", "");
    let refusal = |args: &[&str]| {
        let (worked, said, complained) = output(flab(&bench, args));
        assert!(!worked && said.is_empty(), "{args:?} said {said}");
        complained
    };
    assert!(refusal(&["./missing"]).contains("there is no folder ./missing"));
    assert!(refusal(&["file"]).contains("file is a file. `flab` opens folders"));
    // Most often a mistyped command.
    let mistyped = refusal(&["serv"]);
    assert!(mistyped.contains("unrecognized subcommand"), "{mistyped}");
    assert!(mistyped.contains("'serve'"), "{mistyped}");
    assert!(refusal(&["plain", "other"]).contains("Usage"));
    assert!(refusal(&["plain", "--nonsense"]).contains("Usage"));
    assert!(lines(&bench, "started").is_empty());

    // The command wins over the folder of its name.
    let (_, said, _) = output(flab(&bench, &["conversations"]));
    assert!(!said.contains("window"), "{said}");
    assert!(lines(&bench, "started").is_empty());
    assert_eq!(opens(&bench, &["./conversations"]), OPENED);
    assert_eq!(opens(&bench, &["plain"]), OPENED);
}

#[test]
fn without_a_window_it_is_the_browser_and_one_sentence_says_why() {
    let bench = Bench::simple();
    let server = bench.serve();
    let instead = "Flab opens in your browser, not in its own window: ";
    let missing = "fake-app: error while loading shared libraries: libwebkit2gtk-4.1.so.0: cannot \
                   open shared object file: No such file or directory";
    let check = |command: Command, why: Option<&str>| {
        let (worked, said, complained) = output(command);
        assert!(worked, "{complained}");
        // The browser of the tests doesn't start, so there is the link.
        assert!(said.contains("#sign-in="), "{said}");
        match why {
            Some(why) => assert!(
                complained.contains(&format!("{instead}{why}")),
                "{complained}"
            ),
            None => assert!(!complained.contains(instead), "{complained}"),
        }
        assert_eq!(
            complained.matches(instead).count(),
            usize::from(why.is_some())
        );
    };
    for (failure, why) in [
        (
            missing,
            "a library of the system is missing, libwebkit2gtk-4.1.so.0, which comes with \
             libwebkit2gtk-4.1-0 on Debian and Ubuntu, webkit2gtk4.1 on Fedora and webkit2gtk-4.1 \
             on Arch.",
        ),
        (
            "bwrap: No permissions to create new namespace",
            "WebKit's sandbox doesn't start",
        ),
        ("problem", "the page didn’t load."),
        ("something else", "its program ended: something else."),
    ] {
        let mut command = flab(&bench, &[]);
        command.env("FAKE_APP", failure);
        check(command, Some(why));
    }
    let started = lines(&bench, "started").len();
    let set = |name: &str, value: &str| {
        let mut command = flab(&bench, &[]);
        command.env(name, value);
        command
    };
    check(
        set("SSH_CONNECTION", "a b"),
        Some("you're connected over SSH"),
    );
    check(
        set("FLAB_APP", "/nowhere/flab-app"),
        Some("FLAB_APP names /nowhere"),
    );
    // Somebody chose these, or there is nothing to open anything on.
    check(set("FLAB_APP", ""), None);
    check(set("DISPLAY", ""), None);
    check(flab(&bench, &["--no-browser"]), None);
    check(flab(&bench, &["--browser"]), None);
    assert_eq!(lines(&bench, "started").len(), started);

    // The link has no room for the folder.
    let shop = bench.path("shop").to_str().unwrap().replace('/', "%2F");
    let address = format!("http://localhost:{}/#folder/{shop}\n", server.port());
    for args in [["--browser", "../shop"], ["../shop", "--browser"]] {
        let (_, said, complained) = output(flab(&bench, &args));
        assert!(said.contains(&address), "{said}{complained}");
    }
}

#[test]
fn starting_at_the_same_moment_gives_one_app() {
    let bench = Bench::simple();
    let _server = bench.serve();
    let all: Vec<_> = thread::scope(|scope| {
        let all = [&[][..], &["../shop"], &[], &["../shop"], &[], &[]];
        let all = all.map(|args| scope.spawn(|| opens(&bench, args)));
        all.into_iter().map(|one| one.join().unwrap()).collect()
    });
    let opened = all.iter().filter(|said| *said == OPENED).count();
    assert_eq!((opened, lines(&bench, "started").len()), (2, 1), "{all:?}");
}

#[test]
fn an_agent_and_a_tool_reach_no_window() {
    let bench = Bench::simple();
    let _server = bench.serve();
    assert_eq!(opens(&bench, &[]), OPENED);
    let run = bench.data().join("runs/inside");
    fs::create_dir_all(&run).unwrap();
    for name in ["FLAB_IN_TOOL", "FLAB_RUN_DIR"] {
        for args in [&[][..], &["../shop"], &["leaving"]] {
            let mut command = flab(&bench, args);
            command.env(name, &run);
            let (worked, said, _) = output(command);
            assert!(!worked && said.is_empty(), "{name} {args:?}: {said}");
        }
    }
    assert!(lines(&bench, "asked").is_empty());
}

#[test]
fn the_apps_own_flab_takes_the_next_port_if_a_stranger_has_its_own() {
    let bench = Bench::simple();
    let stranger = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = stranger.local_addr().unwrap().port();
    let wanted = format!("--port={port}");
    let mut serve = bench.command(env!("CARGO_BIN_EXE_flab"));
    serve.args([
        "serve",
        &wanted,
        "--or-next-port",
        "--until-stdin-closes",
        "--json",
    ]);
    let mut serve = serve
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let stdout = serve.stdout.take().unwrap();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(stdout), &mut line).unwrap();
    let about: Value = serde_json::from_str(&line).unwrap();
    let taken: u16 = about["url"]
        .as_str()
        .unwrap()
        .rsplit_once(':')
        .unwrap()
        .1
        .parse()
        .unwrap();
    assert_ne!(taken, port);

    // But not if it is this Flab that has it.
    let taken = format!("--port={taken}");
    let refusal = bench.refusal(&["serve", &taken, "--or-next-port", "--until-stdin-closes"]);
    assert!(refusal.contains("running already"), "{refusal}");
    drop(serve.stdin.take());
    assert!(serve.wait().unwrap().success());
}
