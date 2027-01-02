//! Setup: from nothing to a finished run, and what stands in the way. See
//! `docs/decisions/0102-first-start-without-a-tour.md`.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, approve, wait_until, write};

/// Somebody who has nothing: no settings, no Git identity and no engine, with only `git` on the
/// `PATH`.
fn nobody(bench: &Bench) -> Command {
    fs::remove_file(bench.data().join("settings.json")).unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|folder| folder.join("git"))
        .find(|git| git.is_file())
        .unwrap();
    fs::create_dir(bench.path("only-git")).unwrap();
    symlink(git, bench.path("only-git/git")).unwrap();
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    command.env("PATH", bench.path("only-git"));
    for role in ["AUTHOR", "COMMITTER"] {
        command.env_remove(format!("GIT_{role}_NAME"));
        command.env_remove(format!("GIT_{role}_EMAIL"));
    }
    command
}

fn ready(page: &Page) -> Value {
    let (status, ready) = page.get("/api/ready", None);
    assert_eq!(status, 200, "{ready}");
    ready
}

fn change(page: &Page, wish: &Value, agree: Option<&str>) -> (u16, Value) {
    let body = json!({"wish": wish, "agree": agree});
    page.post("/api/ready/change", None, &body)
}

/// The plan of a wish, which changes nothing.
fn plan(page: &Page, wish: &Value) -> Value {
    let (status, answer) = change(page, wish, None);
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("plan")),
        "{answer}"
    );
    answer["plan"].clone()
}

fn agree(page: &Page, wish: &Value) -> Value {
    let plan = plan(page, wish);
    let (status, answer) = change(page, wish, plan["agree"].as_str());
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("done")),
        "{answer}"
    );
    answer
}

fn refused(page: &Page, wish: &Value) -> String {
    let (status, answer) = change(page, wish, None);
    assert_ne!(status, 200, "{answer}");
    answer["error"].as_str().unwrap().to_owned()
}

fn settings(bench: &Bench) -> String {
    fs::read_to_string(bench.data().join("settings.json")).unwrap()
}

fn project(bench: &Bench, name: &str) -> String {
    bench.write(&format!("{name}/greeting.txt"), "hello\n");
    bench.write(
        &format!("{name}/justfile"),
        "test:\n  touch ran\nbuild:\n  touch ran\n",
    );
    bench.git_init(name);
    bench.path(name).to_str().unwrap().to_owned()
}

#[test]
fn from_nothing_to_a_run_that_is_accepted() {
    let bench = Bench::new(json!([[write("right")]]), approve(1));
    let flab_of_the_bench = bench.path("flab");
    let nothing = nobody(&bench);
    let shop = project(&bench, "cart");
    let server = bench.serve_as(nothing);
    let page = Page::open(&bench, &server);

    let now = ready(&page);
    assert_eq!(
        (&now["flab"], &now["complete"], &now["git"]["ok"]),
        (&Value::Null, &json!(false), &json!(false)),
        "{now}"
    );
    let missing: Vec<_> = now["engines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|engine| (engine["name"].as_str(), engine["missing"].as_str()))
        .collect();
    assert_eq!(
        missing,
        [
            (Some("opencode"), Some("opencode")),
            (Some("claude"), Some("claude"))
        ]
    );

    // Without a name, Git can't make the first commit, and it says where to say it.
    let flab = bench.path("home/myflab");
    let wish = json!({"what": "flab", "folder": "~/myflab"});
    assert!(refused(&page, &wish).contains("Git’s name"));
    assert!(!flab.exists());

    let name = json!({"what": "git_name", "name": "Ana", "email": "ana@example.com"});
    let shown = plan(&page, &name);
    assert!(
        shown["files"][0]["diff"]
            .as_str()
            .unwrap()
            .contains("+\tname = Ana"),
        "{shown}"
    );
    assert!(!bench.path("home/gitconfig").exists());
    agree(&page, &name);
    assert_eq!(ready(&page)["git"]["ok"], true);

    let shown = plan(&page, &wish);
    assert!(!flab.exists(), "a plan changes nothing");
    assert_eq!(shown["files"].as_array().unwrap().len(), 2, "{shown}");
    agree(&page, &wish);
    assert_eq!(
        settings(&bench),
        format!("{{\n  \"flab_repository\": \"{}\"\n}}\n", flab.display())
    );
    assert!(flab.join("README.md").is_file());

    // The folder for a product, and what Flab finds in it without running anything.
    let (status, found) = page.post("/api/ready/look", None, &json!({"folder": shop}));
    assert_eq!(status, 200, "{found}");
    assert_eq!(found["checks"][0]["command"], "just test");
    assert_eq!(found["repository"], "local/cart");
    let product = json!({"what": "product", "folder": shop, "name": "cart",
        "checks": [{"name": "test", "command": "grep -q right answer"}]});
    let shown = plan(&page, &product);
    assert!(
        shown["files"][0]["diff"]
            .as_str()
            .unwrap()
            .contains("local/cart")
    );
    agree(&page, &product);
    assert!(!bench.path("cart/ran").exists());
    assert_eq!(ready(&page)["products"][0]["folder"], shop);

    // From here on, the programs of a computer are there, for the checks to run.
    server.stop();
    let server = bench.serve();
    let page = Page::open(&bench, &server);

    // An engine, which the person wrote into settings.json by hand.
    let fake = flab_of_the_bench.with_file_name("engine.json");
    let engine = Bench::engine_command(&fake, &json!([[write("right")]]));
    let by_hand = settings(&bench).replacen(
        "{\n",
        &format!("{{\n  \"engines\": {{\"mine\": {engine}}},\n"),
        1,
    );
    fs::write(bench.data().join("settings.json"), &by_hand).unwrap();
    let (status, tried) = page.post("/api/ready/engine", None, &json!({"name": "mine"}));
    assert_eq!((status, &tried["ok"]), (200, &json!(true)), "{tried}");
    assert_eq!(tried["model"], "default");
    // This engine offers it, so no session of the try is left with it.
    assert_eq!(tried["deleted"], true, "{tried}");

    agree(&page, &json!({"what": "engine", "engine": "mine"}));
    assert_eq!(
        settings(&bench),
        by_hand.replace(
            "\n}\n",
            ",\n  \"conversation\": {\n    \"engine\": \"mine\"\n  }\n}\n"
        )
    );

    let first =
        json!({"what": "first_run", "product": "cart", "engine": "mine", "model": "fake/m"});
    let done = agree(&page, &first);
    assert_eq!(done["factory"], "first");
    // It is there now, so there is nothing to agree to.
    let (status, again) = change(&page, &first, None);
    assert_eq!((status, &again["result"]), (200, &json!("done")), "{again}");

    let new = json!({"product": "cart", "text": "Answer right", "factory": "first"});
    let (status, run) = page.post("/api/runs", None, &new);
    assert_eq!(status, 200, "{run}");
    let id = run["ref"]["id"].as_str().unwrap();
    bench.wait_for(id, "waiting");
    let answer = json!({"question": 1, "answer": "accept"});
    let (status, answered) = page.post(&format!("/api/runs/{id}/answer"), None, &answer);
    assert_eq!(status, 200, "{answered}");
    bench.wait_for(id, "succeeded");

    let now = ready(&page);
    assert_eq!(now["steps"]["ran"], true, "{now}");
    assert_eq!(now["complete"], true, "{now}");
    let (status, _) = page.post("/api/ready/close-steps", None, &json!({}));
    assert_eq!(status, 200);
    assert_eq!(ready(&page)["steps"]["closed"], true);
}

#[test]
fn only_a_person_on_flabs_page() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let wish = json!({"wish": {"what": "git_name", "name": "a", "email": "b"}});
    let before = settings(&bench);
    let asks: [(&str, &str, Option<&Value>); 8] = [
        ("GET", "/api/ready", None),
        ("POST", "/api/ready/folders", Some(&json!({"typed": "/"}))),
        ("POST", "/api/ready/look", Some(&json!({"folder": "/"}))),
        (
            "POST",
            "/api/ready/choose-folder",
            Some(&json!({"typed": "/"})),
        ),
        ("POST", "/api/ready/change", Some(&wish)),
        (
            "POST",
            "/api/ready/engine",
            Some(&json!({"name": "opencode"})),
        ),
        ("POST", "/api/ready/close-steps", Some(&json!({}))),
        (
            "POST",
            "/api/ready/setting",
            Some(&json!({"name": "idle_minutes", "value": 1})),
        ),
    ];
    for (method, path, body) in asks {
        // With the token, and as a tool.
        let (status, answer) = server.request(method, path, body);
        assert_eq!(status, 403, "{path}: {answer}");
        let (status, answer) = match body {
            Some(body) => page.post(path, Some("local/x"), body),
            None => page.get(path, Some("local/x")),
        };
        assert_eq!(status, 403, "{path}: {answer}");
    }
    assert_eq!(settings(&bench), before);
}

#[test]
fn a_mistake_says_what_to_do() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    bench.write("plain/file.txt", "x");
    let plain = bench.path("plain");
    let look = json!({"folder": plain});
    let (status, answer) = page.post("/api/ready/look", None, &look);
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"].as_str().unwrap().contains("git init"),
        "{answer}"
    );
    let product = json!({"what": "product", "folder": plain, "name": "p", "checks": []});
    assert!(refused(&page, &product).contains("git init"));
    bench.git("plain", &["init", "--quiet"]);
    assert!(refused(&page, &product).contains("no commit yet"));
    let taken = json!({"what": "flab", "folder": plain.join("file.txt")});
    assert!(refused(&page, &taken).contains("Choose a folder"));
    let full = json!({"what": "flab", "folder": bench.path("home")});
    assert!(refused(&page, &full).contains("empty folder"));

    // Folder names only, as they are typed.
    fs::create_dir(bench.path("home/shop-one")).unwrap();
    bench.write("home/shop-file", "");
    let typed = json!({"typed": "~/shop"});
    let (_, listed) = page.post("/api/ready/folders", None, &typed);
    assert_eq!(listed["folders"], json!(["~/shop-one"]));

    // One that doesn't answer says why, and it is kept.
    bench.change_settings(|settings| {
        settings["engines"]["broken"] = json!(["sh", "-c", "echo not signed in >&2; exit 3"]);
    });
    let (status, tried) = page.post("/api/ready/engine", None, &json!({"name": "broken"}));
    assert_eq!((status, &tried["ok"]), (200, &json!(false)), "{tried}");
    let said = "It isn’t signed in, or its sign-in has run out.";
    assert_eq!(tried["said"], said, "{tried}");
    assert!(
        tried["details"].as_str().unwrap().contains("not signed in"),
        "{tried}"
    );

    // A broken settings.json is not written over.
    fs::write(bench.data().join("settings.json"), "{ // mine\n}").unwrap();
    let engine = json!({"what": "engine", "engine": "opencode"});
    assert!(refused(&page, &engine).contains("settings.json"));
    assert_eq!(settings(&bench), "{ // mine\n}");
}

#[test]
fn a_team_repository_says_what_it_still_needs() {
    let bench = Bench::simple();
    bench.change_settings(|settings| {
        let flab = settings["flab_repository"].clone();
        *settings = json!({"flab_repository": flab});
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let now = ready(&page);
    assert_eq!(now["products"][0]["repository"], "example.com/shop");
    assert_eq!(now["products"][0]["folder"], Value::Null);
    assert_eq!(now["missing_engines"], json!(["builder", "reviewer"]));
    let shop = bench.path("shop");
    let locate = json!({"what": "locate", "repository": "example.com/shop", "folder": shop});
    let shown = plan(&page, &locate);
    assert_eq!(shown["files"].as_array().unwrap().len(), 1);
    agree(&page, &locate);
    assert_eq!(ready(&page)["products"][0]["folder"], json!(shop));

    // What was agreed to is this plan. If the file changed meanwhile, there is a new one.
    let use_engine = json!({"what": "engine", "engine": "opencode"});
    let shown = plan(&page, &use_engine);
    bench.change_settings(|settings| settings["idle_minutes"] = json!(1));
    let (status, answer) = change(&page, &use_engine, shown["agree"].as_str());
    assert_eq!(
        (status, &answer["result"]),
        (200, &json!("plan")),
        "{answer}"
    );
}

/// The disk is full for Flab alone: no file of its process may grow past a limit.
#[test]
fn a_full_disk_leaves_the_file_as_it_was() {
    let bench = Bench::simple();
    bench.change_settings(|settings| settings["conversation"] = json!({"engine": "builder"}));
    // Larger than the limit, and everything that Flab writes for itself is smaller.
    let by_hand = format!("{}{}", settings(&bench), " ".repeat(3 * 1024 * 1024));
    fs::write(bench.data().join("settings.json"), &by_hand).unwrap();
    let wish = json!({"what": "engine", "engine": "reviewer"});
    let agreed = {
        let server = bench.serve();
        let page = Page::open(&bench, &server);
        plan(&page, &wish)["agree"].as_str().unwrap().to_owned()
    };
    let flab = env!("CARGO_BIN_EXE_flab");
    let mut command = bench.command("sh");
    // A process past its limit gets a signal, which would end it, and ignoring that is inherited.
    command.args([
        "-c",
        "trap '' XFSZ; ulimit -f 4096; exec \"$0\" \"$@\"",
        flab,
    ]);
    let server: Server = bench.serve_as(command);
    let page = Page::open(&bench, &server);
    let (status, answer) = change(&page, &wish, Some(&agreed));
    assert_eq!(status, 500, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("Free some space"),
        "{answer}"
    );
    assert_eq!(settings(&bench), by_hand);
}

fn looked_at(page: &Page, folder: &Path) -> (u16, Value) {
    page.post("/api/ready/look", None, &json!({"folder": folder}))
}

/// Somebody else's folder comes with Git's settings of theirs, which can name programs.
#[test]
fn a_strange_folder_runs_nothing_that_was_not_shown() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let ran = bench.path("ran");

    // Its commit is missing, and Git would fetch it, with a program that the folder names.
    bench.write("lazy/file.txt", "x");
    bench.git("lazy", &["init", "--quiet", "--initial-branch=main"]);
    for (key, value) in [
        ("core.repositoryFormatVersion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.url", "ssh://example.com/x"),
        (
            "core.sshCommand",
            &format!("touch {}; false", ran.display()),
        ),
    ] {
        bench.git("lazy", &["config", key, value]);
    }
    bench.write(
        "lazy/.git/refs/heads/main",
        &format!("{}\n", "1".repeat(40)),
    );
    let (status, answer) = looked_at(&page, &bench.path("lazy"));
    assert_eq!(status, 400, "{answer}");
    assert!(!ran.exists(), "looking at a folder ran a program of it");

    // One that Git runs when Flab works there is in the plan, whole.
    let clean = format!("touch {}; cat", ran.display());
    let shop = project(&bench, "cart");
    bench.git("cart", &["config", "filter.x.clean", &clean]);
    bench.git("cart", &["config", "core.hooksPath", "elsewhere"]);
    bench.git("cart", &["config", "remote.a.url", "https://example.com/a"]);
    bench.git("cart", &["config", "remote.b.url", "ext::sh -c x"]);
    let product = json!({"what": "product", "folder": shop, "name": "cart", "checks": []});
    let says = plan(&page, &product)["says"].to_string();
    assert!(
        says.contains(&format!("filter.x.clean = {clean}")),
        "{says}"
    );
    assert!(says.contains("remote.b.url = ext::sh -c x"), "{says}");
    assert!(!says.contains("remote.a"), "{says}");
    assert!(!says.contains("elsewhere"), "Flab runs no hooks: {says}");

    // Also in a folder that seems to be new.
    fs::create_dir(bench.path("theirs")).unwrap();
    bench.git("theirs", &["init", "--quiet"]);
    bench.git("theirs", &["config", "filter.x.clean", &clean]);
    bench.write("theirs/.git/info/attributes", "* filter=x\n");
    let flab = json!({"what": "flab", "folder": bench.path("theirs")});
    let says = plan(&page, &flab)["says"].to_string();
    assert!(
        says.contains(&format!("filter.x.clean = {clean}")),
        "{says}"
    );
    assert!(!ran.exists());

    // A README that leads out isn't written to.
    fs::create_dir(bench.path("linked")).unwrap();
    bench.git("linked", &["init", "--quiet"]);
    bench.write("home/mine", "mine");
    symlink(bench.path("home/mine"), bench.path("linked/README.md")).unwrap();
    let flab = json!({"what": "flab", "folder": bench.path("linked")});
    assert!(refused(&page, &flab).contains("empty folder"));
}

/// As if the folder belonged to somebody else, whose settings Git doesn't trust.
#[test]
fn a_folder_that_git_refuses_says_so() {
    let bench = Bench::simple();
    let shop = project(&bench, "cart");
    let mut flab = bench.command(env!("CARGO_BIN_EXE_flab"));
    flab.env("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1");
    let server = bench.serve_as(flab);
    let page = Page::open(&bench, &server);
    let (_, answer) = looked_at(&page, Path::new(&shop));
    let error = answer["error"].as_str().unwrap();
    assert!(error.contains("safe.directory"), "{error}");
    assert!(!error.contains("git init"), "{error}");
}

#[test]
fn the_git_file_that_was_shown_is_the_one_that_changes() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let name = json!({"what": "git_name", "name": "Ana", "email": "ana@example.com"});
    let link = bench.path("home/gitconfig");
    let real = bench.path("home/dotfiles");

    // Two of the same, a comment and settings that Flab doesn't know.
    let by_hand = "# mine\n[user]\n\tname = A\n[user]\n\tname = B\n[alias]\n\tx = y ; z\n";
    fs::write(&real, by_hand).unwrap();
    symlink(&real, &link).unwrap();
    let shown = plan(&page, &name);
    assert_eq!(shown["files"][0]["path"], json!(real), "where it really is");
    // Another program of Git's is writing it.
    let lock = bench.path("home/dotfiles.lock");
    fs::write(&lock, "").unwrap();
    let (status, answer) = change(&page, &name, shown["agree"].as_str());
    assert_eq!(status, 409, "{answer}");
    assert_eq!(fs::read_to_string(&real).unwrap(), by_hand);
    fs::remove_file(&lock).unwrap();
    agree(&page, &name);
    assert!(link.is_symlink() && !lock.exists());
    let after = fs::read_to_string(&real).unwrap();
    assert!(after.starts_with("# mine\n") && after.contains("\tx = y ; z\n"));
    assert_eq!(
        bench.git("home", &["config", "--global", "user.name"]),
        "Ana"
    );

    // One that may not be written says so before anybody agrees, and so does one that isn't there.
    let other = json!({"what": "git_name", "name": "Bo", "email": "bo@example.com"});
    fs::set_permissions(&real, fs::Permissions::from_mode(0o444)).unwrap();
    assert!(refused(&page, &other).contains("may not be written"));
    fs::remove_file(&real).unwrap();
    assert!(refused(&page, &other).contains("leads to nothing"));
    assert!(link.is_symlink());

    // The same holds for Flab's own settings.
    let settings = bench.data().join("settings.json");
    let elsewhere = bench.path("home/settings");
    fs::rename(&settings, &elsewhere).unwrap();
    symlink(&elsewhere, &settings).unwrap();
    let engine = json!({"what": "engine", "engine": "reviewer"});
    assert_eq!(plan(&page, &engine)["files"][0]["path"], json!(elsewhere));
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o400)).unwrap();
    assert!(refused(&page, &engine).contains("may not be written"));
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o600)).unwrap();
    agree(&page, &engine);
    assert!(settings.is_symlink());
}

#[test]
fn engines_that_are_tried_at_once_both_count() {
    let bench = Bench::simple();
    bench.change_settings(|settings| {
        for name in ["one", "two"] {
            let script = format!(
                "pwd > \"$HOME/{name}\"; until test -e \"$HOME/go\"; do sleep 0.02; done; exit 3"
            );
            settings["engines"][name] = json!(["sh", "-c", script]);
        }
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    std::thread::scope(|scope| {
        for name in ["one", "two"] {
            let page = &page;
            scope.spawn(move || page.post("/api/ready/engine", None, &json!({"name": name})));
        }
        crate::bench::wait_until("both to work", || {
            ["one", "two"]
                .iter()
                .all(|name| bench.path("home").join(name).exists())
        });
        bench.write("home/go", "");
    });
    let now = ready(&page);
    for name in ["one", "two"] {
        let engines = now["engines"].as_array().unwrap();
        let engine = engines.iter().find(|one| one["name"] == name).unwrap();
        assert_eq!(engine["tried"]["ok"], false, "{engine}");
        // An engine reads settings in the folders above, and others can write into `/tmp`.
        let folder = fs::read_to_string(bench.path("home").join(name)).unwrap();
        let folder = Path::new(folder.trim());
        assert!(folder.starts_with(bench.data()), "{}", folder.display());
        assert!(!folder.exists(), "nothing is left");
    }
}

#[test]
fn an_engine_that_hangs_does_not_hold_up_another() {
    let bench = Bench::simple();
    let session = bench.path("session.json");
    bench.change_settings(|settings| {
        let script =
            "touch \"$HOME/slow\"; until test -e \"$HOME/go\"; do sleep 0.02; done; exit 3";
        settings["engines"]["slow"] = json!(["sh", "-c", script]);
        settings["engines"]["quick"] = Bench::engine_command(&session, &json!([]));
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let tried = |name: &str| page.post("/api/ready/engine", None, &json!({"name": name}));
    std::thread::scope(|scope| {
        let slow = scope.spawn(|| tried("slow"));
        crate::bench::wait_until("the slow one to work", || bench.path("home/slow").exists());
        let (status, quick) = tried("quick");
        assert_eq!((status, &quick["ok"]), (200, &json!(true)), "{quick}");
        assert!(!slow.is_finished(), "it still waits");
        bench.write("home/go", "");
        let (status, slow) = slow.join().unwrap();
        assert_eq!((status, &slow["ok"]), (200, &json!(false)), "{slow}");
    });
}

#[test]
fn who_is_signed_in_to_opencode_is_asked_on_a_press_and_kept() {
    let bench = Bench::simple();
    let engine = Bench::engine_command(&bench.path("session.json"), &json!([]));
    let [engine, session, turns] = [0, 1, 2].map(|at| engine[at].as_str().unwrap());
    let script = format!(
        r#"#!/bin/sh
echo "$1" >> "$HOME/asked"
case "$1" in
acp) test -e "$HOME/broken" && exit 3; exec '{engine}' '{session}' '{turns}';;
--version) echo 'opencode v2.6.6';;
auth) while test -e "$HOME/hold"; do sleep 0.05; done; echo '[{{"id":"openai","connections":[{{"type":"env"}}]}}]';;
models) echo openai/one;;
esac
"#
    );
    bench.write("programs/opencode", &script);
    let program = bench.path("programs/opencode");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    bench.change_settings(|settings| settings["engines"]["mine"] = json!([program, "acp"]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let check = || server.get("/api/engines/mine");
    let tried = || {
        let (status, tried) = page.post("/api/ready/engine", None, &json!({"name": "mine"}));
        assert_eq!(status, 200, "{tried}");
        tried
    };
    let unknown = |check: Value| {
        assert_eq!(check["version"], "2.6.6", "{check}");
        assert_eq!(check["signed_in"], Value::Null, "{check}");
        assert_eq!(check.get("signed_in_at"), None, "{check}");
    };

    // Before a press, nothing that starts a server is asked.
    unknown(check());
    unknown(check());
    let asked = fs::read_to_string(bench.path("home/asked")).unwrap();
    assert_eq!(asked, "--version\n--version\n");

    // The try is answered and kept while the question about the sign-in still waits.
    bench.write("home/hold", "");
    let press = tried();
    assert_eq!(press["ok"], true, "{press}");
    assert_eq!(press.get("signed_in"), None, "{press}");
    let now = ready(&page);
    assert_eq!(named(&now["engines"], "mine")["tried"]["ok"], true, "{now}");
    unknown(check());
    fs::remove_file(bench.path("home/hold")).unwrap();
    let signed_in = || wait_until("the sign-in", || check()["signed_in"] == true);
    signed_in();
    let now = check();
    assert_eq!(now["signed_in_at"], press["at"], "{now}");

    // A try that fails keeps nothing about the sign-in.
    bench.write("home/broken", "");
    let press = tried();
    assert_eq!(press["ok"], false, "{press}");
    assert_eq!(press.get("signed_in"), None, "{press}");
    unknown(check());

    // What was kept before there was a sign-in in it is still read.
    fs::remove_file(bench.path("home/broken")).unwrap();
    tried();
    signed_in();
    let file = bench.data().join("engine-checks.json");
    let mut kept: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    kept["mine"].as_object_mut().unwrap().remove("signed_in");
    fs::write(&file, kept.to_string()).unwrap();
    unknown(check());
    let now = ready(&page);
    assert_eq!(named(&now["engines"], "mine")["tried"]["ok"], true, "{now}");
}

/// A connector in the Flab repository that starts `program`, and whose code is `main`.
fn program_connector(bench: &Bench, name: &str, program: &str, main: &str) {
    let text = format!(
        "kind: connector\ntitle: The {name}\nprovides:\n  flab/ticket: main.ts\nruns:\n  {program}: \
         Get it from https://example.com/{program}, and sign in.\nsettings:\n  filter:\n    title: \
         Filter\n    advice: Start with what is yours.\n    optional: true\n"
    );
    bench.write(&format!("flab/connectors/{name}/extension.yaml"), &text);
    bench.write(&format!("flab/connectors/{name}/main.ts"), main);
    let connection = format!("uses: {name}\ntitle: My {name}\n");
    bench.write(&format!("flab/connections/{name}.yaml"), &connection);
}

const SIGNED_OUT: &str = "import { connector, Problem } from '@forkline/flab-connector'\n\
     export default connector(async function* () {\n  throw new Problem('“git” isn’t signed in.', \
     'Log in.')\n})\n";

fn named<'a>(all: &'a Value, name: &str) -> &'a Value {
    let all = all.as_array().unwrap();
    let found = all.iter().find(|one| one["name"] == name);
    found.unwrap_or_else(|| panic!("no {name}: {all:?}"))
}

/// A command of the person's own under a name that Flab offers is not taken for that engine.
#[test]
fn what_belongs_to_an_engine_goes_by_its_command_and_not_by_its_name() {
    let bench = Bench::simple();
    bench.change_settings(|settings| {
        for name in ["opencode", "claude"] {
            settings["engines"][name] = json!(["flab-no-such-program"]);
        }
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let now = ready(&page);
    for (name, title, rank) in [("opencode", "OpenCode", 0), ("claude", "Claude Code", 1)] {
        let engine = named(&now["engines"], name);
        assert_eq!(engine.get("asks_link"), None, "{engine}");
        let may = engine["may"].as_str().unwrap();
        assert!(may.starts_with("A command of your own"), "{may}");
        assert_eq!(
            engine["install"],
            "Install “flab-no-such-program”, or change its command in settings.json."
        );
        // Flab has no version or sign-in to ask for.
        assert_eq!(server.get(&format!("/api/engines/{name}")), Value::Null);
        // The title and the order go by the name.
        assert_eq!(
            (&engine["title"], &engine["rank"]),
            (&json!(title), &json!(rank))
        );
    }
}

#[test]
fn ready_says_how_everything_is_set_up() {
    let bench = Bench::simple();
    bench.write("home/gitconfig", "[user]\n\tname = Ana\n");
    program_connector(&bench, "gone", "flab-no-such-program", SIGNED_OUT);
    bench.write("flab/connections/work.yaml", "uses: github\ntitle: Work\n");
    bench.write(
        "flab/products/shop/product.yaml",
        "name: shop\nrepositories: [example.com/shop]\nchecks:\n  test: just test\nfactory: \
         fix@1234567\nautomations:\n  - { elsewhere: \"https://example.com/a\", title: A, starts: \
         daily }\n",
    );
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let now = ready(&page);

    let engine = named(&now["engines"], "builder");
    assert_eq!(engine["in_file"], true, "{engine}");
    assert!(engine["path"].as_str().unwrap().ends_with("fake-engine"));
    assert_eq!(engine["program"], "fake-engine");
    assert_eq!(engine["install"], Value::Null);
    let opencode = named(&now["engines"], "opencode");
    assert_eq!(opencode["in_file"], false);
    assert_eq!(opencode["default"], true);
    let claude = named(&now["engines"], "claude");
    assert_eq!(claude["path"], Value::Null);
    assert!(claude["install"].as_str().unwrap().contains("claude-code"));
    // What the page shows of an engine, and which one it begins with.
    let shown = |one: &Value| json!([one["title"], one["rank"], one["asks_link"]]);
    assert_eq!(
        shown(opencode),
        json!(["OpenCode", 0, "https://opencode.ai/docs/permissions"])
    );
    assert_eq!(shown(claude), json!(["Claude Code", 1, null]));
    assert_eq!(shown(engine), json!(["builder", null, null]));

    assert_eq!(now["git"]["name"], "Ana");
    assert_eq!(now["git"]["name_from"], json!(bench.path("home/gitconfig")));
    assert_eq!(now["git"]["email_from"], Value::Null);

    let product = &now["products"][0];
    assert_eq!(product["checks"], json!(["test"]));
    let commands = json!([{"name": "test", "command": "just test"}]);
    assert_eq!(product["check_commands"], commands);
    assert_eq!(
        product["factory"],
        json!({"name": "fix", "commit": "1234567"})
    );
    assert_eq!(
        (&product["automations"], &product["elsewhere"]),
        (&json!(0), &json!(1))
    );
    let file = bench.path("flab/products/shop/product.yaml");
    assert_eq!(product["file"], json!(file));

    let gone = named(&now["connections"], "gone");
    assert_eq!(
        (&gone["uses"], &gone["title"]),
        (&json!("gone"), &json!("My gone"))
    );
    assert_eq!(gone["waits_for_yes"], true, "{gone}");
    let work = named(&now["connections"], "work");
    assert_eq!(work["lacks"], json!(["Search, as on GitHub"]), "{work}");
    assert_eq!(work["waits_for_yes"], false);
    let connector = named(&now["connectors"], "gone");
    assert_eq!(connector["builtin"], false);
    assert_eq!(connector["programs"][0]["path"], Value::Null);
    let install = "Get it from https://example.com/flab-no-such-program, and sign in.";
    assert_eq!(connector["programs"][0]["install"], install);
    // Those that come with Flab are there without a connection, with their programs.
    let forgejo = named(&now["connectors"], "forgejo");
    assert_eq!(
        (&forgejo["builtin"], &forgejo["programs"]),
        (&json!(true), &json!([]))
    );
    let github = named(&now["connectors"], "github");
    assert_eq!(github["programs"][0]["name"], "gh");

    // The tool and the connections page hear of the program, also before a yes.
    let why = format!("“flab-no-such-program” isn’t installed. {install}");
    let query = json!({"query": {"from": "flab/ticket"}});
    let tickets = server.post("/api/query", &query);
    assert_eq!(
        named(&tickets["connections"], "gone")["why"],
        why,
        "{tickets}"
    );
    let set_up = server.get("/api/connections");
    let known = named(&set_up["connections"], "gone");
    assert_eq!(known["warnings"], json!([why]), "{known}");
    let listed = named(&set_up["connectors"], "gone");
    assert_eq!(listed["settings"][0]["advice"], "Start with what is yours.");

    let settings = &now["settings"];
    assert_eq!(settings["file"], json!(bench.data().join("settings.json")));
    let value = |name: &str| settings["values"][name].clone();
    assert_eq!(
        value("conversation.engine"),
        json!({"value": "opencode", "set": false, "usual": "opencode"})
    );
    assert_eq!(
        value("idle_minutes"),
        json!({"value": 10, "set": false, "usual": 10})
    );
    assert_eq!(value("daily_file")["value"], Value::Null);
    assert_eq!(value("tool_maker.model")["set"], false);
}

#[test]
fn a_program_that_is_not_signed_in_is_named_to_a_tool() {
    let bench = Bench::simple();
    program_connector(&bench, "mine", "git", SIGNED_OUT);
    let server = bench.serve();
    crate::connections::allowed(&bench, &server, &["mine"]);
    let now = crate::connections::wait_for(&server, "mine", "failed");
    assert_eq!(now["problem"], "“git” isn’t signed in.", "{now}");
    let why = "“git” isn’t signed in. Get it from https://example.com/git, and sign in.";
    assert_eq!(now["why"], why);
    let query = json!({"query": {"from": "flab/ticket"}});
    let tickets = server.post("/api/query", &query);
    let told = named(&tickets["connections"], "mine");
    assert_eq!(told["why"], why, "{tickets}");
    // Nothing else of the error goes to a tool.
    assert_eq!(told.get("problem"), None);
}

fn set(page: &Page, body: &Value) -> (u16, Value) {
    page.post("/api/ready/setting", None, body)
}

fn done(page: &Page, body: &Value) -> Value {
    let (status, answer) = set(page, body);
    assert_eq!(status, 200, "{body}: {answer}");
    answer
}

#[test]
fn one_setting_is_written_in_one_step_and_can_be_undone() {
    let bench = Bench::simple();
    let by_hand = format!("{}\n", settings(&bench));
    fs::write(bench.data().join("settings.json"), &by_hand).unwrap();
    let server = bench.serve();
    let page = Page::open(&bench, &server);

    let changed = done(&page, &json!({"name": "idle_minutes", "value": 2.5}));
    assert_eq!(
        changed,
        json!({
            "name": "idle_minutes",
            "old": {"value": 10, "set": false, "usual": 10},
            "new": {"value": 2.5, "set": true, "usual": 10},
        })
    );
    // `null` is never, and it isn't the usual one.
    let never = done(&page, &json!({"name": "idle_minutes", "value": null}));
    assert_eq!(
        never["new"],
        json!({"value": null, "set": true, "usual": 10})
    );
    done(&page, &json!({"name": "idle_minutes", "usual": true}));
    assert_eq!(settings(&bench), by_hand, "nothing else moved");

    for body in [
        json!({"name": "conversation.engine", "value": "builder"}),
        json!({"name": "conversation.model", "value": " fake/m "}),
        json!({"name": "tool_maker.engine", "value": "reviewer"}),
        json!({"name": "tool_maker.model", "value": "fake/n"}),
        json!({"name": "daily_file", "value": "~/notes/{year}/{day}.md"}),
        json!({"name": "editor", "value": "vscodium"}),
        json!({"name": "task_lists", "value": false}),
    ] {
        done(&page, &body);
    }
    let now = ready(&page)["settings"]["values"].clone();
    assert_eq!(now["conversation.model"]["value"], "fake/m");
    assert_eq!(now["daily_file"]["set"], true);
    assert_eq!(now["editor"]["value"], "vscodium");
    for name in [
        "conversation.engine",
        "conversation.model",
        "tool_maker.engine",
        "tool_maker.model",
        "daily_file",
        "editor",
        "task_lists",
    ] {
        done(&page, &json!({"name": name, "usual": true}));
    }
    assert_eq!(settings(&bench), by_hand);

    for (body, words) in [
        (
            json!({"name": "conversation.engine", "value": "nobody"}),
            "there is no engine `nobody`",
        ),
        (
            json!({"name": "tool_maker.model", "value": "  "}),
            "write the model",
        ),
        (json!({"name": "idle_minutes", "value": -1}), "from 0"),
        (
            json!({"name": "task_lists", "value": "no"}),
            "`true` or `false`",
        ),
        (json!({"name": "idle_minutes", "value": "soon"}), "from 0"),
        (
            json!({"name": "daily_file", "value": "notes.md"}),
            "begin with `/` or `~/`",
        ),
        (
            json!({"name": "daily_file", "value": "~/{week}.md"}),
            "nothing else in braces",
        ),
        (json!({"name": "daily_file", "value": 3}), "write the path"),
        (
            json!({"name": "editor", "value": "/bin/sh"}),
            "there is no editor",
        ),
        (json!({"name": "editor", "value": null}), "name an editor"),
        (json!({"name": "idle_minutes"}), "say a `value`"),
        (
            json!({"name": "idle_minutes", "value": 1, "usual": true}),
            "say a `value`",
        ),
    ] {
        let (status, answer) = set(&page, &body);
        assert_eq!(status, 400, "{body}: {answer}");
        let said = answer["error"].as_str().unwrap();
        assert!(said.contains(words), "{body}: {said}");
    }
    let (status, _) = set(&page, &json!({"name": "engines", "value": {}}));
    assert_eq!(status, 400, "only these names");
    assert_eq!(settings(&bench), by_hand);

    // Headings of the person's own stay when only the path changes.
    let named = json!({"path": "/a/{day}.md", "agenda": "Plan"});
    done(&page, &json!({"name": "daily_file", "value": named}));
    let moved = done(
        &page,
        &json!({"name": "daily_file", "value": "/b/{day}.md"}),
    );
    assert_eq!(
        moved["new"]["value"],
        json!({"path": "/b/{day}.md", "agenda": "Plan"})
    );
    assert_eq!(moved["old"]["value"], named);
}

#[test]
fn a_setting_is_written_only_into_a_file_that_may_be() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let body = json!({"name": "idle_minutes", "value": 3});
    let file = bench.data().join("settings.json");
    let elsewhere = bench.path("home/settings");
    fs::rename(&file, &elsewhere).unwrap();
    symlink(&elsewhere, &file).unwrap();
    let by_hand = settings(&bench);
    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o400)).unwrap();
    let (status, answer) = set(&page, &body);
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("may not be written")
    );
    assert_eq!(settings(&bench), by_hand);

    fs::set_permissions(&elsewhere, fs::Permissions::from_mode(0o600)).unwrap();
    done(&page, &body);
    assert!(file.is_symlink(), "a link stays one");
    let written: Value = serde_json::from_str(&settings(&bench)).unwrap();
    assert_eq!(written["idle_minutes"], 3);

    fs::write(&file, "{ // mine\n}").unwrap();
    let (status, answer) = set(&page, &body);
    assert_eq!(status, 400, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("settings.json"));
    assert_eq!(settings(&bench), "{ // mine\n}");

    fs::remove_file(&elsewhere).unwrap();
    let (status, answer) = set(&page, &body);
    assert_eq!(status, 400, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("leads to nothing")
    );
}

#[test]
fn a_failed_check_is_short_and_stays_when_another_engine_answers() {
    let bench = Bench::simple();
    let session = bench.path("session.json");
    bench.change_settings(|settings| {
        let script = "for i in 1 2 3; do echo warming up >&2; done; echo Error: not logged in >&2; \
                      exit 3";
        settings["engines"]["broken"] = json!(["sh", "-c", script]);
        settings["engines"]["works"] = Bench::engine_command(&session, &json!([]));
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let tried = |name: &str| {
        let (status, tried) = page.post("/api/ready/engine", None, &json!({"name": name}));
        assert_eq!(status, 200, "{tried}");
        tried
    };
    let failed = tried("broken");
    let said = "It isn’t signed in, or its sign-in has run out.";
    assert_eq!(failed["said"], said, "{failed}");
    let details = failed["details"].as_str().unwrap();
    assert_eq!(details.matches("warming up").count(), 1, "{details}");
    assert!(details.contains("not logged in"), "{details}");

    assert_eq!(tried("works")["ok"], true);
    let now = ready(&page);
    let broken = &named(&now["engines"], "broken")["tried"];
    assert_eq!(
        (&broken["said"], &broken["details"]),
        (&failed["said"], &failed["details"])
    );
    assert!(broken["at"].is_string());
    assert_eq!(named(&now["engines"], "works")["tried"]["ok"], true);
}

const PRODUCT: &str = "# The shop.\nname: shop\nrepositories:\n  - example.com/shop # the only one\n\
checks:\n  test: just test # all of them\n  lint: just lint # slow\n# What starts elsewhere.\n\
automations:\n  - { elsewhere: \"https://example.com/a\", title: A, starts: daily }\n";

fn change_product(rest: Value) -> Value {
    let mut wish = json!({"what": "change_product", "product": "shop"});
    let rest = rest.as_object().unwrap().clone();
    wish.as_object_mut().unwrap().extend(rest);
    wish
}

#[test]
fn a_product_gets_other_checks_and_another_factory() {
    let bench = Bench::simple();
    bench.write("flab/products/shop/product.yaml", PRODUCT);
    bench.commit("flab");
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let file = || fs::read_to_string(bench.path("flab/products/shop/product.yaml")).unwrap();

    let wish = change_product(json!({"checks": [
        {"name": "test", "command": "just test-all"},
        {"name": "fmt", "command": "just fmt: check"},
    ]}));
    let shown = plan(&page, &wish);
    assert_eq!(file(), PRODUCT, "a plan changes nothing");
    let says = shown["says"].to_string();
    assert!(says.contains("Change the product shop"), "{says}");
    assert!(
        says.contains("comments go with what is removed: # slow"),
        "{says}"
    );
    agree(&page, &wish);
    let changed = file();
    for kept in [
        "# The shop.",
        "# the only one",
        "# all of them",
        "# What starts elsewhere.",
    ] {
        assert!(changed.contains(kept), "{kept}: {changed}");
    }
    let now = ready(&page);
    let commands = json!([
        {"name": "test", "command": "just test-all"},
        {"name": "fmt", "command": "just fmt: check"},
    ]);
    assert_eq!(now["products"][0]["check_commands"], commands, "{changed}");
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    // It is so already.
    let (status, again) = change(&page, &wish, None);
    assert_eq!((status, &again["result"]), (200, &json!("done")), "{again}");

    let head = bench.git("flab", &["rev-parse", "--short", "HEAD"]);
    let chosen = change_product(json!({"factory": "feature"}));
    agree(&page, &chosen);
    let now = ready(&page);
    let factory = json!({"name": "feature", "commit": head});
    assert_eq!(now["products"][0]["factory"], factory, "{}", file());
    // Left alone by a change of something else, and taken away with `null`.
    let none = change_product(json!({"checks": []}));
    let says = plan(&page, &none)["says"].to_string();
    assert!(says.contains("asks for the check"), "{says}");
    agree(&page, &none);
    assert_eq!(ready(&page)["products"][0]["factory"], factory);
    assert!(!file().contains("checks"), "{}", file());
    agree(&page, &change_product(json!({"factory": null})));
    assert_eq!(ready(&page)["products"][0]["factory"], Value::Null);

    for (wish, words) in [
        (
            change_product(json!({"factory": "nope"})),
            "no committed factory",
        ),
        (
            change_product(json!({"factory": "feature@0000000"})),
            "at the commit",
        ),
        (
            change_product(json!({"checks": [{"name": "a b", "command": "x"}]})),
            "name of a check",
        ),
        (
            change_product(json!({"checks": [{"name": "a", "command": " "}]})),
            "on one line",
        ),
        (
            change_product(json!({"checks": [
                {"name": "a", "command": "x"}, {"name": "a", "command": "y"}
            ]})),
            "two checks",
        ),
    ] {
        assert!(refused(&page, &wish).contains(words), "{wish}");
    }

    // What can't be changed safely is left alone, and says why.
    let one = change_product(json!({"checks": [{"name": "test", "command": "x"}]}));
    let path = bench.path("flab/products/shop/product.yaml");
    let before = file();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    assert!(refused(&page, &one).contains("may not be written"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    fs::rename(&path, bench.path("home/product.yaml")).unwrap();
    symlink(bench.path("home/product.yaml"), &path).unwrap();
    assert!(refused(&page, &one).contains("is a link"));
    fs::remove_file(&path).unwrap();
    fs::write(&path, format!("{before}nonsense: 1\n")).unwrap();
    assert!(refused(&page, &one).contains("nonsense"));
}

#[test]
fn a_folder_belongs_to_the_product_of_the_nearest_folder_above_it() {
    let bench = Bench::simple();
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let inside = project(&bench, "inside");
    bench.write("shop/deep/er/file", "");
    symlink(bench.path("shop/deep"), bench.path("home/short")).unwrap();
    symlink(bench.path("shop"), bench.path("home/whole")).unwrap();
    let ask = |body: Value| {
        let (status, answer) = page.post("/api/ready/product-at", None, &body);
        assert_eq!(status, 200, "{answer}");
        answer["product"].clone()
    };
    // What an address names, and what a person typed and sent with a press.
    let named = |folder: &str| ask(json!({"folder": folder}));
    let typed = |folder: &str| ask(json!({"folder": folder, "resolve": true}));
    let shop = bench.path("shop").to_str().unwrap().to_owned();
    let above = bench.path("shop").parent().unwrap().to_owned();
    let above = above.to_str().unwrap().to_owned();

    // A link that leads into a product is only followed for what a person typed: an address can
    // come from anybody, and following a link can reach another computer.
    for link in ["~/short", "~/short/er", "~/whole", "~/whole/deep"] {
        assert_eq!(named(link), Value::Null, "{link}");
        assert_eq!(typed(link), "shop", "{link}");
    }
    for folder in [
        shop.clone(),
        format!("{shop}/"),
        format!("{shop}/deep/er"),
        format!("{shop}/./deep//er/."),
        format!("{shop}/deep/er/../.."),
        format!("{above}/elsewhere/../shop"),
        "~/../shop".to_owned(),
    ] {
        // The home folder of the bench is beside `shop`.
        assert_eq!(named(&folder), "shop", "{folder}");
    }
    for folder in [shop.clone(), format!("{shop}/deep/er")] {
        assert_eq!(typed(&folder), "shop", "{folder}");
    }
    // Compared as text, a folder needn't be there.
    assert_eq!(named(&format!("{shop}/none")), "shop");
    assert_eq!(typed(&format!("{shop}/none")), Value::Null);
    // Not the one above, not one whose name only begins like it, and not one that leads out again.
    for folder in [
        above.clone(),
        format!("{shop}-two"),
        format!("{shop}/.."),
        format!("{shop}/deep/../../other"),
        inside,
        "shop".to_owned(),
        "~other".to_owned(),
    ] {
        assert_eq!(named(&folder), Value::Null, "{folder}");
        assert_eq!(typed(&folder), Value::Null, "{folder}");
    }
}

#[test]
fn a_folder_of_a_product_is_recognised_as_written_and_as_it_resolves() {
    let bench = Bench::simple();
    // The settings name the folder through a link.
    symlink(bench.path("shop"), bench.path("home/linked")).unwrap();
    bench.change_settings(|settings| {
        settings["repositories"]["example.com/shop"] = json!(bench.path("home/linked"));
    });
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let linked = bench.path("home/linked").to_str().unwrap().to_owned();
    let shop = bench.path("shop").to_str().unwrap().to_owned();
    for folder in [
        shop,
        format!("{linked}/deep"),
        linked,
        "~/linked".to_owned(),
    ] {
        let body = json!({"folder": folder});
        let (status, answer) = page.post("/api/ready/product-at", None, &body);
        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["product"], "shop", "{folder}");
    }
}
