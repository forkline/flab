//! The folder dialog that Setup asks Flab for, with a stand-in for each program that could show one.
//! Nothing is ever shown. See `docs/decisions/0102-first-start-without-a-tour.md`.

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::net::TcpStream;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::process::Command;
use std::thread;

use serde_json::{Value, json};

use crate::bench::{Bench, Server, wait_until};
use crate::program;

const CHOOSE: &str = "/api/ready/choose-folder";

/// As `flab-app` behaves: it writes down how it was asked, says that the dialog is open, and prints
/// what the test puts into `answer`. It ends by itself, so nothing is left behind if a test fails.
const APP: &str = r#"here=$(dirname "$0")
printf '%s\n' "$$" >> "$here/pids"
printf '%s\n' "$GTK_USE_PORTAL" > "$here/portal"
printf '%s\0' "$@" > "$here/args"
printf 'open\n'
for i in $(seq 1500); do
  if [ -e "$here/answer" ]; then
    cat "$here/answer"
    rm "$here/answer"
    exit 0
  fi
  sleep 0.02
done"#;

/// A bench whose Flab has a desktop, only the programs of the test on its `PATH`, and as the window's
/// program one of this text.
struct Desk {
    bench: Bench,
}

impl Desk {
    fn new(app: &str) -> Self {
        let desk = Self {
            bench: Bench::simple(),
        };
        desk.program("flab-app", app);
        // What Flab and the stand-ins start, so that no real dialog is ever found.
        let path = std::env::var_os("PATH").unwrap();
        for name in ["git", "sh", "cat", "dirname", "rm", "seq", "sleep"] {
            let found = std::env::split_paths(&path).map(|folder| folder.join(name));
            let found = found.into_iter().find(|program| program.is_file()).unwrap();
            symlink(found, desk.file(name)).unwrap();
        }
        desk
    }

    fn file(&self, name: &str) -> PathBuf {
        self.bench.path(&format!("programs/{name}"))
    }

    fn program(&self, name: &str, script: &str) {
        program::write(&self.file(name), &format!("#!/bin/sh\n{script}\n"));
    }

    fn command(&self) -> Command {
        let mut command = self.bench.command(env!("CARGO_BIN_EXE_flab"));
        for name in [
            "SSH_CONNECTION",
            "WSL_DISTRO_NAME",
            "WSL_INTEROP",
            "WAYLAND_DISPLAY",
            "GTK_USE_PORTAL",
            "XDG_CURRENT_DESKTOP",
        ] {
            command.env_remove(name);
        }
        command
            .env("DISPLAY", ":none")
            .env("FLAB_APP", self.file("flab-app"))
            .env("PATH", self.bench.path("programs"));
        command
    }

    fn answer(&self, bytes: &[u8]) {
        // Whole at once, for the stand-in that looks for it.
        fs::write(self.file("answer.new"), bytes).unwrap();
        fs::rename(self.file("answer.new"), self.file("answer")).unwrap();
    }

    /// How the dialog was asked for.
    fn args(&self) -> Vec<String> {
        let args = fs::read_to_string(self.file("args")).unwrap_or_default();
        args.split_terminator('\0').map(str::to_owned).collect()
    }

    fn pids(&self) -> Vec<String> {
        let pids = fs::read_to_string(self.file("pids")).unwrap_or_default();
        pids.lines().map(str::to_owned).collect()
    }

    fn until_open(&self, times: usize) -> String {
        wait_until("the dialog", || self.pids().len() == times);
        self.pids().pop().unwrap()
    }
}

/// Whether the process is gone, or only waits to be reaped.
fn gone(pid: &str) -> bool {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let state = stat.rsplit_once(") ").map(|(_, rest)| &rest[..1]);
    matches!(state, None | Some("Z"))
}

/// A signed-in page.
struct Signed<'a> {
    server: &'a Server,
    host: String,
    origin: String,
    key: String,
}

impl<'a> Signed<'a> {
    fn new(bench: &Bench, server: &'a Server) -> Self {
        let (status, key) = server.sign_in(&bench.code());
        assert_eq!(status, 200);
        let host = format!("localhost:{}", server.port());
        Self {
            server,
            origin: format!("http://{host}"),
            host,
            key: format!("Bearer {}", key["key"].as_str().unwrap()),
        }
    }

    fn headers(&self) -> [(&str, &str); 3] {
        [
            ("Host", &self.host),
            ("Origin", &self.origin),
            ("Authorization", &self.key),
        ]
    }

    /// Presses the button and waits for the whole answer.
    fn choose(&self, typed: &str) -> (u16, Value) {
        let body = json!({"typed": typed});
        let answer = self
            .server
            .ask("POST", CHOOSE, &self.headers(), Some(&body));
        // One that comes later comes in chunks.
        let chunked = answer.headers.get("transfer-encoding");
        let body = match chunked {
            Some(_) => unchunked(&answer.body),
            None => answer.body.clone(),
        };
        let value = serde_json::from_str(&body);
        (
            answer.status,
            value.unwrap_or_else(|_| panic!("{answer:?}")),
        )
    }

    /// Presses the button and reads only that the answer began. Dropping it goes away.
    fn press(&self) -> TcpStream {
        let body = json!({"typed": ""});
        let mut stream = self
            .server
            .open("POST", CHOOSE, &self.headers(), Some(&body));
        let mut head = [0; 12];
        stream.read_exact(&mut head).unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        stream
    }
}

fn unchunked(mut body: &str) -> String {
    let mut whole = String::new();
    while let Some((size, rest)) = body.split_once("\r\n") {
        let size = usize::from_str_radix(size, 16).unwrap();
        if size == 0 {
            break;
        }
        whole.push_str(&rest[..size]);
        body = &rest[size + 2..];
    }
    whole
}

#[test]
fn a_person_chooses_one_folder_at_a_time() {
    let desk = Desk::new(APP);
    let bench = &desk.bench;
    let server = bench.serve_as(desk.command());
    let page = Signed::new(bench, &server);
    assert_eq!(server.request("GET", "/api/ready", None).0, 403);
    let ready = server.ask("GET", "/api/ready", &page.headers(), None);
    let ready: Value = serde_json::from_str(&ready.body).unwrap();
    assert_eq!(ready["choose_folder"], true, "{ready}");

    // With the token, and as a tool: nothing opens.
    let typed = json!({"typed": "/"});
    let (status, answer) = server.request("POST", CHOOSE, Some(&typed));
    assert_eq!(status, 403, "{answer}");
    let mut tool = page.headers().to_vec();
    tool.push(("Flab-Claimed-Tool", "local/x"));
    let (status, answer) = server.send("POST", CHOOSE, &tool, Some(&typed));
    assert_eq!(status, 403, "{answer}");
    assert_eq!(desk.pids(), Vec::<String>::new());

    // It begins at the nearest folder that is there, and a name is no switch.
    let odd = bench.path("home/-x y é");
    fs::create_dir_all(&odd).unwrap();
    thread::scope(|scope| {
        let first = scope.spawn(|| page.choose("~/-x y é/gone"));
        desk.until_open(1);
        assert_eq!(desk.args(), ["--choose-folder", odd.to_str().unwrap()]);
        assert_eq!(fs::read_to_string(desk.file("portal")).unwrap(), "1\n");
        let (status, answer) = page.choose("/");
        assert_eq!(status, 409, "{answer}");
        assert!(answer["error"].as_str().unwrap().contains("open already"));
        assert_eq!(desk.pids().len(), 1);
        let chosen = bench.path("shop");
        desk.answer(&[chosen.as_os_str().as_bytes(), b"\0"].concat());
        let (status, answer) = first.join().unwrap();
        assert_eq!((status, answer), (200, json!({"folder": chosen})));
    });

    // Nothing chosen.
    desk.answer(b"");
    let (status, answer) = page.choose("-x");
    assert_eq!((status, answer), (200, json!({"folder": null})));
    let home = bench.path("home");
    assert_eq!(desk.args(), ["--choose-folder", home.to_str().unwrap()]);

    // What the field can't hold is said, and isn't changed into something else.
    for (name, why) in [
        (&b"/a\nb\0"[..], "line break"),
        (b"/a\xffb\0", "UTF-8"),
        (b"/cut off", "ended unexpectedly"),
    ] {
        desk.answer(name);
        let (status, answer) = page.choose("");
        assert_eq!(status, 200);
        let said = answer["error"].as_str().unwrap();
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn stopping_to_wait_ends_the_dialog_and_so_does_the_end_of_flab() {
    let desk = Desk::new(APP);
    let server = desk.bench.serve_as(desk.command());
    let page = Signed::new(&desk.bench, &server);

    let waiting = page.press();
    let first = desk.until_open(1);
    assert!(!gone(&first));
    // The page stops to wait, or is closed.
    drop(waiting);
    wait_until("the first dialog to end", || gone(&first));

    // And the place is free again.
    let _waiting = page.press();
    let second = desk.until_open(2);
    assert!(!gone(&second));
    server.stop();
    wait_until("the second dialog to end", || gone(&second));
}

#[test]
fn without_the_windows_program_another_one_shows_the_dialog() {
    // As one that lacks a library.
    let desk = Desk::new("echo 'error while loading shared libraries' >&2\nexit 127");
    let chosen = desk.bench.path("shop");
    desk.program(
        "zenity",
        &format!(
            r#"here=$(dirname "$0")
printf '%s\0' "$@" > "$here/args"
[ -e "$here/nothing" ] && exit 1
[ -e "$here/broken" ] && exit 255
printf '%s\n' '{}'"#,
            chosen.display()
        ),
    );
    let server = desk.bench.serve_as(desk.command());
    let page = Signed::new(&desk.bench, &server);
    let home = desk.bench.path("home");

    let (status, answer) = page.choose("");
    assert_eq!((status, answer), (200, json!({"folder": chosen})));
    let inside = format!("--filename={}/", home.display());
    assert_eq!(
        desk.args(),
        [
            "--file-selection",
            "--directory",
            "--title=Choose a folder for Flab",
            &inside,
        ]
    );
    fs::write(desk.file("nothing"), "").unwrap();
    assert_eq!(page.choose("").1, json!({"folder": null}));

    // On KDE its own comes first, and the next one if that one shows nothing.
    fs::remove_file(desk.file("nothing")).unwrap();
    fs::write(desk.file("broken"), "").unwrap();
    let said = page.choose("").1;
    let said = said["error"].as_str().unwrap();
    assert!(
        said.contains("`flab-app` and `zenity` couldn't show one"),
        "{said}"
    );
    drop(server);
    desk.program(
        "kdialog",
        &format!(
            r#"printf '%s\0' "$@" > "$(dirname "$0")/args"
printf '%s\n' '{}'"#,
            chosen.display()
        ),
    );
    let mut command = desk.command();
    command.env("XDG_CURRENT_DESKTOP", "KDE");
    let server = desk.bench.serve_as(command);
    let page = Signed::new(&desk.bench, &server);
    assert_eq!(page.choose("").1, json!({"folder": chosen}));
    assert_eq!(
        desk.args(),
        [
            "--title",
            "Choose a folder for Flab",
            "--getexistingdirectory",
            home.to_str().unwrap(),
        ]
    );
}

#[test]
fn without_a_desktop_or_a_program_there_is_no_dialog() {
    for (name, value) in [
        ("DISPLAY", ""),
        ("SSH_CONNECTION", "1"),
        ("WSL_DISTRO_NAME", "x"),
        // No program of the window, and no other on the `PATH`.
        ("FLAB_APP", ""),
    ] {
        let desk = Desk::new(APP);
        let mut command = desk.command();
        command.env(OsStr::new(name), value);
        let server = desk.bench.serve_as(command);
        let page = Signed::new(&desk.bench, &server);
        let ready = server.ask("GET", "/api/ready", &page.headers(), None);
        let ready: Value = serde_json::from_str(&ready.body).unwrap();
        assert_eq!(ready["choose_folder"], false, "{name}: {ready}");
        let (status, answer) = page.choose("");
        assert_eq!(status, 409, "{name}: {answer}");
        assert_eq!(desk.pids(), Vec::<String>::new(), "{name}");
    }
}
