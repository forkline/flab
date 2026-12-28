//! Flab in the applications menu: `flab desktop`, Setup's button, and a start from the entry. See
//! `docs/decisions/0108-the-desktop-app.md`.

use std::env;
use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, text};

const FLAB: &str = env!("CARGO_BIN_EXE_flab");

fn entry(bench: &Bench) -> PathBuf {
    bench.path("home/data/applications/flab-app.desktop")
}

fn icon(bench: &Bench) -> PathBuf {
    bench.path("home/data/icons/hicolor/scalable/apps/flab.svg")
}

fn read(file: &Path) -> String {
    fs::read_to_string(file).unwrap_or_default()
}

/// Flab's entry for a program that isn't there.
fn stale(bench: &Bench) -> String {
    let stale =
        "[Desktop Entry]\nExec=\"/gone/flab\" --from-menu\nTryExec=/gone/flab\nX-Flab-Own=true\n";
    fs::create_dir_all(entry(bench).parent().unwrap()).unwrap();
    fs::write(entry(bench), stale).unwrap();
    stale.to_owned()
}

#[test]
fn flab_desktop_adds_it_and_takes_it_out_again() {
    let bench = Bench::simple();
    for _ in 0..2 {
        let said = bench.flab(&["desktop"]);
        assert!(
            said.starts_with(&format!(
                "Flab is in your applications menu. It starts {FLAB}."
            )),
            "{said}"
        );
    }
    let written = read(&entry(&bench));
    let exec = format!("Exec=\"{FLAB}\" --from-menu\nTryExec={FLAB}\n");
    assert!(written.contains(&exec), "{written}");
    assert!(icon(&bench).is_file());

    let said = bench.flab(&["desktop", "--remove"]);
    assert_eq!(said, "Flab isn't in your applications menu any more.\n");
    assert!(!entry(&bench).exists() && !icon(&bench).exists());
    let said = bench.flab(&["desktop", "--remove"]);
    assert_eq!(said, "Flab isn't in your applications menu.\n");

    // One that somebody else made stays.
    fs::write(entry(&bench), "[Desktop Entry]\n").unwrap();
    for args in [&["desktop"][..], &["desktop", "--remove"]] {
        let why = bench.refusal(args);
        assert!(why.contains("isn't Flab's"), "{why}");
    }
    assert_eq!(read(&entry(&bench)), "[Desktop Entry]\n");
}

#[test]
fn flab_desktop_is_refused_where_other_commands_are() {
    let bench = Bench::simple();
    let run = bench.run_dir("one");
    fs::create_dir_all(&run).unwrap();
    for (name, value, why) in [
        ("FLAB_IN_TOOL", Path::new("yes"), "Only a person can"),
        ("FLAB_RUN_DIR", &run, "only `flab check` works"),
    ] {
        let mut command = bench.command(FLAB);
        let output = command.arg("desktop").env(name, value).output().unwrap();
        assert!(!output.status.success(), "{name}");
        assert!(text(&output.stderr).contains(why), "{name}");
        assert!(!entry(&bench).exists(), "{name}");
    }
    // Nor is there a place without a home folder.
    let mut command = bench.command(FLAB);
    command
        .arg("desktop")
        .env_remove("HOME")
        .env_remove("XDG_DATA_HOME");
    command.env("FLAB_DATA_DIR", bench.data());
    let output = command.output().unwrap();
    assert!(!output.status.success());
    let why = text(&output.stderr);
    assert!(why.contains("there is no home folder"), "{why}");
}

#[test]
fn a_start_puts_this_program_in_an_entry_whose_program_is_gone() {
    let bench = Bench::simple();
    // None is made.
    drop(bench.serve());
    assert!(!entry(&bench).exists());

    let stale = stale(&bench);
    drop(bench.serve());
    assert_eq!(read(&entry(&bench)), stale.replace("/gone/flab", FLAB));

    // Also the start without a command, which may find the window open and serve nothing.
    fs::write(entry(&bench), &stale).unwrap();
    let _server = bench.serve();
    fs::write(entry(&bench), &stale).unwrap();
    bench.flab(&["--no-browser"]);
    assert_eq!(read(&entry(&bench)), stale.replace("/gone/flab", FLAB));
}

#[test]
fn only_a_person_on_flabs_page_adds_it() {
    let bench = Bench::simple();
    let mut command = bench.command(FLAB);
    for name in ["SSH_CONNECTION", "WSL_DISTRO_NAME", "WSL_INTEROP"] {
        command.env_remove(name);
    }
    command.env("DISPLAY", ":none");
    let server = bench.serve_as(command);
    let page = Page::open(&bench, &server);
    let menu = || page.get("/api/ready", None).1["menu"].clone();
    let add = json!({"add": true});

    // With the token, and as a tool.
    let (status, answer) = server.request("POST", "/api/ready/menu", Some(&add));
    assert_eq!(status, 403, "{answer}");
    let (status, answer) = page.post("/api/ready/menu", Some("local/x"), &add);
    assert_eq!(status, 403, "{answer}");
    assert!(!entry(&bench).exists());
    assert_eq!(
        menu(),
        json!({"added": false, "program": null, "file": entry(&bench), "problem": null})
    );

    let (status, answer) = page.post("/api/ready/menu", None, &add);
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        (&menu()["added"], &menu()["program"]),
        (&json!(true), &json!(FLAB))
    );
    let (status, answer) = page.post("/api/ready/menu", None, &json!({"add": false}));
    assert_eq!(
        (status, &answer["removed"]),
        (200, &json!(true)),
        "{answer}"
    );
    assert!(!entry(&bench).exists() && !icon(&bench).exists());

    fs::write(entry(&bench), "[Desktop Entry]\n").unwrap();
    let why = menu()["problem"].as_str().unwrap().to_owned();
    assert!(why.contains("isn't Flab's"), "{why}");
    let (status, answer) = page.post("/api/ready/menu", None, &add);
    assert_eq!(
        (status, &answer["error"]),
        (409, &Value::from(why)),
        "{answer}"
    );
    assert_eq!(read(&entry(&bench)), "[Desktop Entry]\n");
}

#[test]
fn setup_has_no_menu_where_there_is_no_desktop() {
    for (name, value) in [
        ("SSH_CONNECTION", "1 2 3 4"),
        ("WSL_DISTRO_NAME", "Ubuntu"),
        ("DISPLAY", ""),
    ] {
        let bench = Bench::simple();
        let mut command = bench.command(FLAB);
        for other in [
            "SSH_CONNECTION",
            "WSL_DISTRO_NAME",
            "WSL_INTEROP",
            "WAYLAND_DISPLAY",
        ] {
            command.env_remove(other);
        }
        command.env("DISPLAY", ":none").env(name, value);
        let server = bench.serve_as(command);
        let page = Page::open(&bench, &server);
        let (status, ready) = page.get("/api/ready", None);
        assert_eq!((status, &ready["menu"]), (200, &Value::Null), "{name}");
    }
}

/// A program of this text in the bench.
fn program(bench: &Bench, name: &str, script: &str) -> PathBuf {
    bench.write(name, &format!("#!/bin/sh\n{script}\n"));
    let path = bench.path(name);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// A login shell that greets, and adds a folder to `PATH` as a version manager does.
fn shell(bench: &Bench) -> PathBuf {
    let added = bench.path("added");
    let script = format!(
        "echo Welcome\nexport PATH=\"{}:$PATH\"\neval \"$4\"",
        added.display()
    );
    program(bench, "shells/bash", &script)
}

/// `flab` as the entry starts it, with a stand-in for the program of the window.
fn from_menu(bench: &Bench, shell: &Path) -> Command {
    let mut command = bench.command(FLAB);
    for name in ["WAYLAND_DISPLAY", "SSH_CONNECTION", "WSL_DISTRO_NAME"] {
        command.env_remove(name);
    }
    let app = Path::new(FLAB).with_file_name("examples").join("fake-app");
    command
        .arg("--from-menu")
        .env("SHELL", shell)
        .env("DISPLAY", ":none")
        .env("FLAB_APP", app)
        // Should a test miss its stand-in, no notification reaches somebody's desktop.
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent");
    command
}

/// The `PATH` that the program of the window was started with.
fn path_of_window(bench: &Bench) -> String {
    let started = read(&bench.path("home/started"));
    let started: Value = serde_json::from_str(started.lines().next().unwrap()).unwrap();
    started["path"].as_str().unwrap().to_owned()
}

fn log(bench: &Bench) -> String {
    read(&bench.data().join("app/menu.log"))
}

#[test]
fn from_the_menu_path_is_the_one_of_the_login_shell() {
    let added = |bench: &Bench| {
        let folder = bench.path("added");
        env::split_paths(&path_of_window(bench)).any(|one| one == folder)
    };
    // Only for a start from the entry.
    for (start, takes) in [(true, true), (false, false)] {
        let bench = Bench::simple();
        let _server = bench.serve();
        let mut command = from_menu(&bench, &shell(&bench));
        if !start {
            command = bench.command(FLAB);
            command.env("SHELL", shell(&bench)).env("DISPLAY", ":none");
            let app = Path::new(FLAB).with_file_name("examples").join("fake-app");
            command.env("FLAB_APP", app).env_remove("SSH_CONNECTION");
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        assert_eq!(added(&bench), takes);
        assert_eq!(log(&bench), "");
    }
}

#[test]
fn a_shell_that_fails_leaves_path_and_the_window_opens() {
    let bench = Bench::simple();
    let _server = bench.serve();
    let broken = program(&bench, "shells/zsh", "echo 'no such option' >&2\nexit 1");
    let output = from_menu(&bench, &broken).output().unwrap();
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(path_of_window(&bench), env::var("PATH").unwrap());
    let said = log(&bench);
    assert!(
        said.starts_with("PATH stays as the desktop gave it: your shell "),
        "{said}"
    );
    assert!(!bench.path("home/said").exists(), "nothing to ask about");
}

#[test]
fn from_the_menu_a_flab_that_cannot_start_says_so_on_the_screen() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    let why = format!("can't use port {port}: another program has it.");
    let shown = why.replacen('c', "C", 1);

    // In a question of the window's program.
    let bench = Bench::simple();
    let mut command = from_menu(&bench, &shell(&bench));
    let output = command.args(["--port", &port]).output().unwrap();
    assert!(!output.status.success());
    let said = read(&bench.path("home/said"));
    assert!(said.starts_with(&shown), "{said}");
    assert!(log(&bench).contains(&why));

    // Without that program as a notification.
    let bench = Bench::simple();
    let folder = bench.path("added");
    let notified = bench.path("notified");
    let script = format!("printf '%s\\n' \"$@\" >'{}'", notified.display());
    program(&bench, "added/notify-send", &script);
    let mut command = from_menu(&bench, &shell(&bench));
    command.env("FLAB_APP", "").args(["--port", &port]);
    assert!(!command.output().unwrap().status.success(), "{folder:?}");
    let said = read(&notified);
    assert!(said.contains("Flab couldn’t start"), "{said}");
    assert!(said.contains(&shown), "{said}");

    // Without both, it is in the log.
    let bench = Bench::simple();
    program(&bench, "added/notify-send", "exit 1");
    let mut command = from_menu(&bench, &shell(&bench));
    command.env("FLAB_APP", "").args(["--port", &port]);
    assert!(!command.output().unwrap().status.success());
    let said = log(&bench);
    assert!(said.contains(&why), "{said}");
    assert!(
        said.contains("Neither a window nor a notification"),
        "{said}"
    );
}

#[test]
fn from_the_menu_a_link_is_never_printed_to_nobody() {
    let nowhere = "Flab opened neither a window of its own nor a browser";
    // With a Flab that runs already, and with one that this would start.
    for running in [true, false] {
        let bench = Bench::simple();
        let _server = running.then(|| bench.serve());
        let mut command = from_menu(&bench, &shell(&bench));
        command
            .env("FAKE_APP", "problem")
            .arg("--until-stdin-closes");
        let output = command.output().unwrap();
        let printed = text(&output.stdout) + &text(&output.stderr);
        assert!(!output.status.success(), "{running}: {printed}");
        assert!(!printed.contains("sign-in="), "{printed}");
        let said = read(&bench.path("home/said"));
        assert!(said.starts_with(nowhere), "{running}: {said}");
    }
}
