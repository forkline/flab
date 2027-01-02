//! The folder of a conversation and its files in the person's own editor, with a stand-in that only
//! writes down how it was started. No editor and no window ever opens. See
//! `docs/decisions/0109-open-in-your-editor.md`.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use flab_runner::talk;
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};
use crate::program;

/// Writes down what it got, beside itself.
const NOTES: &str = r#"here=$(dirname "$0")
cat /proc/$$/environ > "$here/env"
pwd > "$here/folder"
printf '%s\0' "$@" > "$here/args.part"
mv "$here/args.part" "$here/args""#;

/// A bench whose Flab has a desktop and only the programs of the test on its `PATH`. So no real editor
/// is ever found.
struct Desk {
    bench: Bench,
}

impl Desk {
    fn new() -> Self {
        let turns: Vec<_> = (0..4).map(|_| json!([{"say": "Done"}])).collect();
        let desk = Self {
            bench: Bench::talking(&json!(turns)),
        };
        let path = std::env::var_os("PATH").unwrap();
        fs::create_dir(desk.bench.path("programs")).unwrap();
        for name in ["git", "sh", "cat", "dirname", "mv", "seq", "sleep"] {
            let mut found = std::env::split_paths(&path).map(|folder| folder.join(name));
            let found = found.find(|program| program.is_file()).unwrap();
            symlink(found, desk.bench.path(&format!("programs/{name}"))).unwrap();
        }
        desk
    }

    /// With a stand-in for VS Code.
    fn with_code() -> Self {
        let desk = Self::new();
        desk.editor("programs/code", NOTES);
        desk
    }

    fn editor(&self, name: &str, script: &str) {
        program::write(&self.bench.path(name), &format!("#!/bin/sh\n{script}\n"));
    }

    fn command(&self) -> Command {
        let mut command = self.bench.command(env!("CARGO_BIN_EXE_flab"));
        for name in [
            "SSH_CONNECTION",
            "WSL_DISTRO_NAME",
            "WSL_INTEROP",
            "WAYLAND_DISPLAY",
        ] {
            command.env_remove(name);
        }
        command
            .env("DISPLAY", ":none")
            .env("PATH", self.bench.path("programs"));
        command
    }

    fn serve(&self) -> Server {
        self.bench.serve_as(self.command())
    }

    /// The arguments of the last start, which are forgotten then. A slow computer answers before the
    /// stand-in has written them.
    fn args(&self) -> Vec<String> {
        let file = self.bench.path("programs/args");
        wait_until("the start of the editor", || file.exists());
        let args = fs::read_to_string(&file).unwrap();
        fs::remove_file(file).unwrap();
        args.split_terminator('\0').map(str::to_owned).collect()
    }

    fn started_none(&self) -> bool {
        !self.bench.path("programs/args").exists()
    }

    /// A conversation that was answered once and whose engine has ended.
    fn conversation(&self, server: &Server, more: &Value) -> String {
        let mut new = json!({"text": "Go", "key": more.to_string()});
        for (name, value) in more.as_object().unwrap() {
            new[name] = value.clone();
        }
        let own = id(&server.post("/api/conversations", &new));
        wait_until("the answer", || {
            let now = server.get(&format!("/api/conversations/{own}"));
            now["state"] == "ready" && now["turn"] == 1
        });
        let folder = self.bench.talk_dir(&own);
        wait_until("the end of the engine", || {
            !talk::has_runner(&folder).unwrap()
        });
        own
    }

    fn in_shop(&self, server: &Server) -> String {
        let place = json!({"product": "shop", "place": {"type": "folder"}});
        self.conversation(server, &place)
    }
}

fn path_of(conversation: &str) -> String {
    format!("/api/conversations/{conversation}/open-in-editor")
}

fn refused(answer: &(u16, Value), status: u16, words: &str) {
    assert_eq!(answer.0, status, "{answer:?}");
    let said = answer.1["error"].as_str().unwrap();
    assert!(said.contains(words), "{said}");
}

fn texts(paths: &[&Path]) -> Vec<String> {
    let texts = paths.iter().map(|path| path.to_str().unwrap().to_owned());
    texts.collect()
}

#[test]
fn a_press_opens_the_folder_or_a_file_in_it() {
    let desk = Desk::with_code();
    let bench = &desk.bench;
    // Two that would be found first, if Flab looked there.
    desk.editor("shop/bin/code", NOTES);
    desk.editor("home/relative/code", NOTES);
    let path = format!(
        "relative:{}:{}",
        bench.path("shop/bin").display(),
        bench.path("programs").display()
    );
    let mut command = desk.command();
    command
        .env("PATH", path)
        .env("FLAB_SECRET", "s")
        .env("OPENCODE_SECRET", "s")
        .env("ANTHROPIC_API_KEY", "s")
        .env("LC_TIME", "C");
    let server = bench.serve_as(command);
    let page = Page::open(bench, &server);
    let own = desk.in_shop(&server);
    let shop = bench.path("shop");

    let listed = page.get("/api/editors", None);
    let code = json!({"id": "vscode", "name": "VS Code"});
    let expected = json!({"editors": [code], "usual": "vscode", "problem": null});
    assert_eq!(listed, (200, expected));
    assert!(desk.started_none());

    let opened = page.post(&path_of(&own), None, &json!({}));
    assert_eq!(opened, (200, json!({"editor": "VS Code", "file": null})));
    assert_eq!(desk.args(), texts(&[&shop]));
    let folder = fs::read_to_string(bench.path("programs/folder")).unwrap();
    assert_eq!(folder, "/\n");
    for never in ["shop/bin/args", "home/relative/args"] {
        assert!(!bench.path(never).exists(), "{never}");
    }

    let environment = fs::read_to_string(bench.path("programs/env")).unwrap();
    let variables: Vec<_> = environment
        .split_terminator('\0')
        .map(|one| one.split_once('=').unwrap())
        .collect();
    let value = |name: &str| {
        let found = variables.iter().find(|(one, _)| *one == name);
        found.map(|(_, value)| *value)
    };
    assert_eq!(value("HOME"), bench.path("home").to_str());
    assert_eq!(value("PATH"), bench.path("programs").to_str());
    assert_eq!(value("DISPLAY"), Some(":none"));
    assert_eq!(value("LC_TIME"), Some("C"));
    for (name, _) in &variables {
        let theirs = ["FLAB", "OPENCODE", "ANTHROPIC", "GIT_"];
        assert!(!theirs.iter().any(|one| name.starts_with(one)), "{name}");
        assert!(!name.to_lowercase().ends_with("_proxy"), "{name}");
    }

    for name in ["src/a.rs", "-x", "a.rs:12", "line\nbreak"] {
        bench.write(&format!("shop/{name}"), "");
        let opened = page.post(&path_of(&own), None, &json!({"file": name}));
        assert_eq!(opened, (200, json!({"editor": "VS Code", "file": name})));
        assert_eq!(desk.args(), texts(&[&shop, &shop.join(name)]));
    }

    symlink(bench.path("home"), shop.join("out")).unwrap();
    bench.write("home/own.txt", "");
    bench.write("shop/all.code-workspace", r#"{"folders": [{"path": "/"}]}"#);
    let full = shop.join("src/a.rs");
    for (name, status, words) in [
        ("../home/own.txt", 400, "inside the folder"),
        (full.to_str().unwrap(), 400, "inside the folder"),
        ("out/own.txt", 400, "leads out"),
        ("src", 400, "isn't a file"),
        ("all.code-workspace", 400, "folders that this file names"),
        ("gone.rs", 404, "there is no file"),
        ("odd\u{fffd}", 400, "UTF-8"),
    ] {
        let answer = page.post(&path_of(&own), None, &json!({"file": name}));
        refused(&answer, status, words);
    }
    // Nothing but a file, and one of the editors, can be said.
    for more in [
        json!({"folder": "/"}),
        json!({"editor": "/bin/sh"}),
        json!({"editor": "sh"}),
        json!({"args": ["-x"]}),
    ] {
        assert_eq!(page.post(&path_of(&own), None, &more).0, 400, "{more}");
    }
    let answer = page.post(&path_of("nobody"), None, &json!({}));
    refused(&answer, 404, "there is no conversation");
    assert!(desk.started_none());
}

#[test]
fn the_editor_that_is_named_opens_whatever_the_settings_say() {
    let desk = Desk::with_code();
    let bench = &desk.bench;
    desk.editor("programs/codium", NOTES);
    let server = desk.serve();
    let page = Page::open(bench, &server);
    let own = desk.in_shop(&server);
    let value = json!({"name": "editor", "value": "vscodium"});
    assert_eq!(page.post("/api/ready/setting", None, &value).0, 200);

    let path = path_of(&own);
    let opened = page.post(&path, None, &json!({"editor": "vscode"}));
    assert_eq!(opened, (200, json!({"editor": "VS Code", "file": null})));
    assert_eq!(desk.args(), texts(&[&bench.path("shop")]));
    // Without a name, it is the chosen one.
    let opened = page.post(&path, None, &json!({}));
    assert_eq!(opened, (200, json!({"editor": "VSCodium", "file": null})));
    desk.args();

    let answer = page.post(&path, None, &json!({"editor": "emacs"}));
    refused(&answer, 400, "there is no editor \"emacs\"");
    // One of the list that isn't here isn't replaced by another one.
    let answer = page.post(&path, None, &json!({"editor": "vscode-insiders"}));
    refused(&answer, 409, "doesn't find it");
    assert!(desk.started_none());
}

/// Whoever could do this could have an editor open what an agent wrote.
#[test]
fn nobody_but_the_person_on_flabs_page_opens_an_editor() {
    let desk = Desk::with_code();
    let server = desk.serve();
    let page = Page::open(&desk.bench, &server);
    let own = desk.in_shop(&server);
    let path = path_of(&own);

    for tool in ["acme/evil", "flab/conversation", "local/x", "flab"] {
        let words = "only you can open your editor";
        refused(&page.post(&path, Some(tool), &json!({})), 403, words);
        refused(&page.get("/api/editors", Some(tool)), 403, words);
    }
    // A script, a command, or an agent that read the token.
    let answer = server.request("POST", &path, Some(&json!({})));
    refused(&answer, 403, "only you can open your editor");
    assert_eq!(server.request("GET", "/api/editors", None).0, 403);
    // An agent with the key that Flab gave it, at the Flab where it works, which has a desktop too.
    let agent = crate::agents::Held::new();
    let http = agent.bench.serve_as(desk_like(&desk, &agent.bench));
    let key = format!("Bearer {}", agent.key());
    let headers = [("Host", http.address.as_str()), ("Authorization", &key)];
    let answer = http.send("POST", &path, &headers, Some(&json!({})));
    assert_eq!(answer.0, 403, "{answer:?}");
    // Nobody who signed in.
    let host = [("Host", server.address.as_str())];
    let answer = server.send("POST", &path, &host, Some(&json!({})));
    assert!(matches!(answer.0, 401 | 403), "{answer:?}");

    assert!(desk.started_none());
    // And it was only for that.
    assert_eq!(page.post(&path, None, &json!({})).0, 200);
    assert_eq!(desk.args(), texts(&[&desk.bench.path("shop")]));
}

/// `flab` for another bench, with the programs of this desk.
fn desk_like(desk: &Desk, bench: &Bench) -> Command {
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command
        .env("DISPLAY", ":none")
        .env("PATH", desk.bench.path("programs"));
    command
}

#[test]
fn a_private_copy_opens_until_it_is_gone() {
    let desk = Desk::with_code();
    let bench = &desk.bench;
    let server = desk.serve();
    let page = Page::open(bench, &server);
    let press = |own: &str| page.post(&path_of(own), None, &json!({}));

    let copy = desk.conversation(&server, &json!({"product": "shop"}));
    assert_eq!(press(&copy).0, 200);
    let worktree = bench.talk_dir(&copy).join("worktree");
    assert_eq!(desk.args(), texts(&[&worktree]));
    let remove = format!("/api/conversations/{copy}/remove-copy");
    let look = server.post(&remove, &json!({}));
    let done = server.post(&remove, &json!({"sure": look["sure"]}));
    assert_eq!(done["done"], true, "{done}");
    refused(
        &press(&copy),
        409,
        "private copy of this conversation was removed on",
    );

    let empty = desk.conversation(&server, &json!({"place": {"type": "empty"}}));
    let files = bench.talk_dir(&empty).join("files");
    assert_eq!(press(&empty).0, 200);
    assert_eq!(desk.args(), texts(&[&files]));
    // As an agent could do that isn't locked in.
    fs::remove_dir(&files).unwrap();
    refused(&press(&empty), 404, "there is no folder");
    symlink(bench.path("home"), &files).unwrap();
    refused(&press(&empty), 409, "there is a link");

    let own = desk.in_shop(&server);
    fs::rename(bench.path("shop"), bench.path("moved")).unwrap();
    refused(&press(&own), 404, "there is no folder");
    assert!(desk.started_none());
}

#[test]
fn the_person_chooses_among_the_editors_that_flab_knows() {
    let desk = Desk::new();
    let bench = &desk.bench;
    let server = desk.serve();
    let page = Page::open(bench, &server);
    let own = desk.in_shop(&server);
    let press = || page.post(&path_of(&own), None, &json!({}));
    let set = |value: &str, tool| {
        let new = json!({"name": "editor", "value": value});
        page.post("/api/ready/setting", tool, &new)
    };

    let none = "Flab finds no editor";
    refused(&press(), 409, none);
    let (_, listed) = page.get("/api/editors", None);
    assert_eq!(
        (&listed["editors"], &listed["usual"]),
        (&json!([]), &Value::Null)
    );
    assert!(listed["problem"].as_str().unwrap().contains(none));

    // It is looked for at each press.
    desk.editor("programs/codium", NOTES);
    assert_eq!(press().1["editor"], "VSCodium");
    desk.args();
    desk.editor("programs/code-insiders", NOTES);
    assert_eq!(press().1["editor"], "VS Code Insiders");
    desk.args();
    let changed = set("vscodium", None);
    assert_eq!(changed.0, 200, "{changed:?}");
    assert_eq!(changed.1["old"]["set"], false);
    assert_eq!(press().1["editor"], "VSCodium");
    desk.args();
    assert_eq!(page.get("/api/editors", None).1["usual"], "vscodium");

    assert_eq!(set("vscode-insiders", Some("local/x")).0, 403);
    for unknown in ["cursor", "/bin/sh", "codium --wait", ""] {
        refused(&set(unknown, None), 400, "there is no editor");
    }
    // One that is chosen and not here isn't replaced by another.
    assert_eq!(set("vscode", None).0, 200);
    refused(&press(), 409, "VS Code is your editor");
    // Written by hand, or by an agent.
    let shell = bench.path("programs/sh");
    bench.change_settings(|settings| settings["editor"] = json!(shell));
    refused(&press(), 409, "there is no editor");
    let (_, listed) = page.get("/api/editors", None);
    assert_eq!(listed["usual"], Value::Null, "{listed}");
    assert!(desk.started_none());
}

#[test]
fn an_editor_that_fails_is_told_and_without_a_desktop_none_starts() {
    let desk = Desk::new();
    let bench = &desk.bench;
    desk.editor("programs/code", "exit 3");
    let server = desk.serve();
    let page = Page::open(bench, &server);
    let own = desk.in_shop(&server);
    let answer = page.post(&path_of(&own), None, &json!({}));
    refused(
        &answer,
        500,
        "VS Code didn't open: its program ended with exit status: 3",
    );
    drop(server);

    desk.editor("programs/code", NOTES);
    let mut nothing = desk.command();
    nothing.env_remove("DISPLAY");
    let mut remote = desk.command();
    remote.env("SSH_CONNECTION", "1 2 3 4");
    for command in [nothing, remote] {
        let server = bench.serve_as(command);
        let page = Page::open(bench, &server);
        let answer = page.post(&path_of(&own), None, &json!({}));
        refused(&answer, 409, "no desktop there");
        let (_, listed) = page.get("/api/editors", None);
        assert!(listed["problem"].as_str().unwrap().contains("no desktop"));
    }
    assert!(desk.started_none());
}

#[test]
fn an_editor_leads_its_own_group_and_stays_when_flab_ends() {
    let desk = Desk::new();
    // It ends by itself, so nothing is left behind if the test fails.
    desk.editor(
        "programs/code",
        r#"here=$(dirname "$0")
cat /proc/$$/stat > "$here/stat.part"
mv "$here/stat.part" "$here/stat"
for i in $(seq 1500); do
  if [ -e "$here/close" ]; then
    printf 'by itself' > "$here/ended"
    exit 0
  fi
  sleep 0.02
done"#,
    );
    let server = desk.serve();
    let page = Page::open(&desk.bench, &server);
    let own = desk.in_shop(&server);
    let opened = page.post(&path_of(&own), None, &json!({}));
    assert_eq!(opened.0, 200, "{opened:?}");
    // Otherwise Ctrl-C and closing the terminal of Flab would end it too.
    let stat = desk.bench.path("programs/stat");
    wait_until("the start of the editor", || stat.exists());
    let stat = fs::read_to_string(stat).unwrap();
    let (process, _) = stat.split_once(' ').unwrap();
    // After the name: its state, its parent and its group.
    let (_, rest) = stat.rsplit_once(") ").unwrap();
    assert_eq!(rest.split(' ').nth(2), Some(process), "{stat}");
    server.stop();

    let ended = desk.bench.path("programs/ended");
    assert!(!ended.exists());
    fs::write(desk.bench.path("programs/close"), "").unwrap();
    wait_until("the editor to end", || {
        fs::read_to_string(&ended).is_ok_and(|text| text == "by itself")
    });
}
