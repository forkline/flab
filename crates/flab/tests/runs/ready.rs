//! "Get ready": from nothing to a finished run, and what stands in the way. See
//! `docs/decisions/0102-first-start-without-a-tour.md`.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, approve, write};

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
    let asks: [(&str, &str, Option<&Value>); 6] = [
        ("GET", "/api/ready", None),
        ("POST", "/api/ready/folders", Some(&json!({"typed": "/"}))),
        ("POST", "/api/ready/look", Some(&json!({"folder": "/"}))),
        ("POST", "/api/ready/change", Some(&wish)),
        (
            "POST",
            "/api/ready/engine",
            Some(&json!({"name": "opencode"})),
        ),
        ("POST", "/api/ready/close-steps", Some(&json!({}))),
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
    assert!(
        tried["said"].as_str().unwrap().contains("not signed in"),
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
