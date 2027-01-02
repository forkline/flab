//! "Next step": from a conversation to a work item, a branch or a run.

use std::fs;

use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

/// A conversation about `shop`, whose first turn has ended or, without an engine, was held.
fn talk(server: &Server, text: &str, place: Value) -> String {
    let new = json!({"text": text, "key": "first", "product": "shop", "place": place});
    let made = id(&server.post("/api/conversations", &new));
    wait_until("the first turn", || {
        let now = server.get(&format!("/api/conversations/{made}"));
        now["state"] == "ready" && (now["held"].is_string() || now["turn"] == 1)
    });
    made
}

fn look(server: &Server, conversation: &str) -> Value {
    server.get(&format!("/api/conversations/{conversation}/next"))
}

fn make(server: &Server, conversation: &str, what: &Value) -> (u16, Value) {
    let path = format!("/api/conversations/{conversation}/next");
    server.request("POST", &path, Some(what))
}

fn made(server: &Server, conversation: &str, what: &Value) -> Value {
    let (status, answer) = make(server, conversation, what);
    assert_eq!(status, 200, "{what}: {answer}");
    answer
}

fn counts(server: &Server) -> (usize, usize) {
    let count = |name: &str| {
        let all = server.get(&format!("/api/{name}"));
        all[name].as_array().unwrap().len()
    };
    (count("work"), count("runs"))
}

/// `shop` with a file that is ignored and goes along into copies, and one that isn't committed.
fn untidy(bench: &Bench) {
    bench.write("shop/.gitignore", ".env\nbuild/\n");
    bench.write("shop/.worktreeinclude", ".env\n");
    bench.commit("shop");
    bench.write("shop/.env", "SECRET=1\n");
    bench.write("shop/notes.txt", "mine\n");
    bench.write("shop/other.txt", "not taken\n");
}

fn copy_of(taken: &[&str]) -> Value {
    json!({"type": "copy", "taken": taken})
}

/// Everything that a person has in the folder, to see that Flab didn't touch it.
fn theirs(bench: &Bench) -> String {
    let status = bench.git("shop", &["status", "--porcelain", "--ignored"]);
    let head = bench.git("shop", &["rev-parse", "HEAD"]);
    format!("{head}\n{status}")
}

#[test]
fn all_of_it_works_without_an_engine() {
    let bench = Bench::talking(&json!([]));
    bench.change_settings(|settings| {
        settings["engines"]["opencode"] = json!(["/there/is/no/engine"]);
    });
    untidy(&bench);
    let before = theirs(&bench);
    let server = bench.serve();
    let own = talk(&server, "Round once\nat the total", copy_of(&["notes.txt"]));

    let shown = look(&server, &own);
    assert_eq!(shown["title"], "Round once");
    assert_eq!(
        shown["text"],
        "## Your first message\n\nRound once\nat the total"
    );
    let copy = &shown["copy"];
    assert_eq!(
        copy["files"],
        json!([{"path": "notes.txt", "change": "added", "yours": true}])
    );
    assert_eq!(copy["ignored"], json!([".env"]));
    assert!(copy["diff"].as_str().unwrap().contains("+mine"), "{copy}");

    let work = json!({
        "make": "work", "title": "Round once", "text": shown["text"], "wrote": "flab",
        "product": "shop", "key": "a",
    });
    let item = made(&server, &own, &work)["work"]["id"].clone();
    let item = server.get(&format!("/api/work/{}", item.as_str().unwrap()));
    assert_eq!(
        item["source"],
        json!({"kind": "flab/conversation", "id": own, "wrote": "flab"})
    );
    assert_eq!(item["product"], "shop");
    assert!(
        item["text"]
            .as_str()
            .unwrap()
            .starts_with("Round once\n\n## Your first"),
        "{item}"
    );

    let branch = json!({
        "make": "branch", "title": "Round once", "wrote": "person",
        "from": {"type": "copy", "tree": copy["tree"]}, "key": "b",
    });
    let branch = made(&server, &own, &branch);
    assert_eq!(branch["branch"]["name"], "flab/round-once");
    assert_eq!(
        bench.git("shop", &["show", "flab/round-once:notes.txt"]),
        "mine"
    );
    let names = bench.git("shop", &["ls-tree", "--name-only", "flab/round-once"]);
    assert!(
        !names
            .lines()
            .any(|name| name == ".env" || name == "other.txt"),
        "{names}"
    );

    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    let run = json!({
        "make": "run", "title": "Do it again", "wrote": "person", "product": "shop",
        "from": {"type": "commit", "commit": commit}, "key": "c",
    });
    let run = made(&server, &own, &run);
    let id_of_run = run["run"]["id"].as_str().unwrap();
    let run_now = server.get(&format!("/api/runs/{id_of_run}"));
    assert_eq!(run_now["commit"], commit.as_str());
    assert_eq!(run_now["work"], run["work"]);
    assert_eq!(counts(&server), (2, 1));
    assert_eq!(theirs(&bench), before);
}

#[test]
fn a_run_starts_from_a_branch_of_what_is_in_the_copy() {
    let bench = Bench::talking(&json!([[
        {"run": "echo changed > greeting.txt; mkdir build; echo x > build/out"},
        {"say": "Done."},
    ]]));
    untidy(&bench);
    let before = theirs(&bench);
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&["notes.txt"]));
    let shown = look(&server, &own);
    assert_eq!(
        shown["text"],
        "## Your first message\n\nChange it\n\n## The engine’s last answer\n\nDone."
    );
    assert_eq!(
        shown["copy"]["files"],
        json!([
            {"path": "greeting.txt", "change": "changed", "yours": false},
            {"path": "notes.txt", "change": "added", "yours": true},
        ])
    );
    let ignored = shown["copy"]["ignored"].as_array().unwrap();
    assert!(ignored.contains(&json!("build/")), "{ignored:?}");

    let run = json!({
        "make": "run", "title": "Change it", "text": "Please.", "wrote": "engine",
        "product": "shop", "from": {"type": "copy", "tree": shown["copy"]["tree"]}, "key": "a",
    });
    let run = made(&server, &own, &run);
    let branch = &run["branch"];
    assert_eq!(branch["name"], "flab/change-it");
    let id_of_run = run["run"]["id"].as_str().unwrap();
    let run_now = server.get(&format!("/api/runs/{id_of_run}"));
    assert_eq!(run_now["commit"], branch["commit"]);
    for (file, content) in [("greeting.txt", "changed"), ("notes.txt", "mine")] {
        let shown = format!("flab/change-it:{file}");
        assert_eq!(bench.git("shop", &["show", &shown]), content);
    }
    let names = bench.git("shop", &["ls-tree", "-r", "--name-only", "flab/change-it"]);
    assert!(
        !names.contains("build/") && !names.contains(".env\n"),
        "{names}"
    );
    let item = run["work"]["id"].as_str().unwrap();
    let item = server.get(&format!("/api/work/{item}"));
    assert_eq!(item["source"]["wrote"], "engine");
    assert_eq!(theirs(&bench), before);
}

#[test]
fn the_same_button_twice_makes_one_thing() {
    let bench = Bench::talking(&json!([[{"run": "echo new > new.txt"}, {"say": "Done."}]]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let tree = look(&server, &own)["copy"]["tree"].clone();
    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    let wish = |make: &str, from: Value, key: &str| {
        json!({
            "make": make, "title": "A file", "wrote": "flab", "product": "shop",
            "from": from, "key": key,
        })
    };
    let from_copy = json!({"type": "copy", "tree": tree});
    let from_commit = json!({"type": "commit", "commit": commit});
    for what in [
        wish("work", Value::Null, "w"),
        wish("branch", from_copy.clone(), "b"),
        wish("run", from_copy, "r"),
        wish("run", from_commit, "s"),
    ] {
        // At the same time, as a double click would.
        let both: Vec<_> = std::thread::scope(|scope| {
            let one = scope.spawn(|| made(&server, &own, &what));
            let other = scope.spawn(|| made(&server, &own, &what));
            vec![one.join().unwrap(), other.join().unwrap()]
        });
        assert_eq!(both[0], both[1], "{what}");
        assert_eq!(made(&server, &own, &what), both[0], "{what}");
    }
    assert_eq!(counts(&server), (3, 2));
    let branches = bench.git(
        "shop",
        &["for-each-ref", "--format=%(refname)", "refs/heads/flab"],
    );
    assert_eq!(branches, "refs/heads/flab/a-file\nrefs/heads/flab/a-file-2");

    // The same key for something else is refused.
    let mut other = wish("work", Value::Null, "w");
    other["title"] = json!("Another");
    assert_eq!(make(&server, &own, &other).0, 409);
    assert_eq!(counts(&server), (3, 2));
}

#[test]
fn what_changed_since_the_person_looked_is_not_taken() {
    let bench = Bench::talking(&json!([
        [{"run": "echo one > new.txt"}],
        [{"run": "echo two > new.txt"}],
    ]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let tree = look(&server, &own)["copy"]["tree"].clone();
    let path = format!("/api/conversations/{own}/messages");
    server.post(&path, &json!({"text": "Another", "key": "second"}));
    wait_until("the second turn", || {
        let now = server.get(&format!("/api/conversations/{own}"));
        now["state"] == "ready" && now["turn"] == 2
    });
    for make_what in ["branch", "run"] {
        let what = json!({
            "make": make_what, "title": "A file", "wrote": "flab", "product": "shop",
            "from": {"type": "copy", "tree": tree}, "key": make_what,
        });
        let (status, answer) = make(&server, &own, &what);
        assert_eq!(status, 409, "{answer}");
    }
    assert_eq!(counts(&server), (0, 0));
    let branches = bench.git("shop", &["for-each-ref", "refs/heads/flab"]);
    assert_eq!(branches, "");
}

#[test]
fn a_run_that_can_not_start_makes_nothing() {
    let bench = Bench::talking(&json!([[{"say": "Hello."}]]));
    let server = bench.serve();
    let own = talk(&server, "Hello", copy_of(&[]));
    let what = json!({
        "make": "run", "title": "Hello", "wrote": "flab", "product": "shop",
        "factory": "nothing", "key": "a",
        "from": {"type": "commit", "commit": bench.git("shop", &["rev-parse", "HEAD"])},
    });
    assert_eq!(make(&server, &own, &what).0, 404);
    let what = json!({"make": "run", "title": "Hello", "wrote": "flab", "key": "b"});
    assert_eq!(make(&server, &own, &what).0, 400);
    assert_eq!(counts(&server), (0, 0));
    let what = json!({"make": "work", "title": "Two\nlines", "wrote": "flab", "key": "c"});
    assert_eq!(make(&server, &own, &what).0, 400);
}

fn summary(server: &Server, conversation: &str, message: &str) -> Value {
    server.get(&format!(
        "/api/conversations/{conversation}/summary/{message}"
    ))
}

#[test]
fn the_engine_writes_the_summary_as_a_message_of_the_conversation() {
    let bench = Bench::talking(&json!([
        [{"say": "First answer."}],
        [Bench::wait_step(), {"say": "Goal: round once."}],
    ]));
    let server = bench.serve();
    let own = talk(&server, "Why?", copy_of(&[]));
    let path = format!("/api/conversations/{own}/summary");
    let asked = server.post(&path, &json!({"key": "a"}));
    assert_eq!(server.post(&path, &json!({"key": "a"})), asked);
    let message = asked["message"].as_str().unwrap();
    wait_until("the turn", || {
        summary(&server, &own, message)["state"] == "working"
    });
    // Nothing can be made of a copy that can still change.
    let shown = look(&server, &own);
    assert!(
        shown["busy"].is_string() && shown["copy"].is_null(),
        "{shown}"
    );
    bench.let_go();
    wait_until("the answer", || {
        summary(&server, &own, message)["state"] == "done"
    });
    assert_eq!(summary(&server, &own, message)["text"], "Goal: round once.");
    let entries = server.get(&format!("/api/conversations/{own}/entries"));
    let asks = entries["entries"].as_array().unwrap().iter();
    let asks = asks.filter(|entry| {
        entry["type"] == "message" && entry["text"].as_str().unwrap().contains("200 words")
    });
    assert_eq!(asks.count(), 1);
    // Its text made nothing.
    assert_eq!(counts(&server), (0, 0));
}

#[test]
fn without_an_engine_the_summary_says_why() {
    let bench = Bench::talking(&json!([]));
    bench.change_settings(|settings| {
        settings["engines"]["opencode"] = json!(["/there/is/no/engine"]);
    });
    let server = bench.serve();
    let own = talk(&server, "Why?", copy_of(&[]));
    let path = format!("/api/conversations/{own}/summary");
    let message = server.post(&path, &json!({"key": "a"}))["message"].clone();
    let message = message.as_str().unwrap();
    wait_until("the failure", || {
        summary(&server, &own, message)["state"] == "failed"
    });
    let reason = summary(&server, &own, message)["reason"].clone();
    assert!(
        reason
            .as_str()
            .unwrap()
            .contains("waits in the conversation"),
        "{reason}"
    );
    assert_eq!(counts(&server), (0, 0));
    assert!(fs::exists(bench.talk_dir(&own)).unwrap());
}

fn from_copy(server: &Server, conversation: &str, key: &str) -> Value {
    let tree = look(server, conversation)["copy"]["tree"].clone();
    json!({
        "make": "branch", "title": "A change", "wrote": "flab", "key": key,
        "from": {"type": "copy", "tree": tree},
    })
}

fn branches(bench: &Bench) -> String {
    let format = "--format=%(refname:lstrip=2)";
    bench.git("shop", &["for-each-ref", format, "refs/heads/flab"])
}

/// Whether the person's repository has this object.
fn has(bench: &Bench, hash: &str) -> bool {
    let mut command = bench.command("git");
    command.current_dir(bench.path("shop"));
    command.args(["cat-file", "-e", hash]);
    command.output().unwrap().status.success()
}

#[test]
fn a_branch_is_one_commit_of_what_was_shown_and_nothing_that_the_engine_committed_before() {
    let secret = "echo token=abc > .env && git add -f .env && git commit -qm one \
                  && git rm -qf .env && git commit -qm two && echo ok > ok.txt";
    let bench = Bench::talking(&json!([[{"run": secret}]]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let start = bench.git("shop", &["rev-parse", "HEAD"]);
    let answer = made(&server, &own, &from_copy(&server, &own, "a"));

    let branch = answer["branch"]["name"].as_str().unwrap();
    let range = format!("{start}..{branch}");
    assert_eq!(bench.git("shop", &["rev-list", "--count", &range]), "1");
    let all = bench.git("shop", &["ls-tree", "--name-only", branch]);
    assert_eq!(all, "greeting.txt\nok.txt");
    bench.write("token", "token=abc\n");
    let token = bench.git("shop", &["hash-object", "../token"]);
    assert!(
        !has(&bench, &token),
        "the person's repository got the secret"
    );
}

#[test]
fn a_repository_inside_the_copy_stops_only_what_would_be_made_from_it() {
    // Without a commit, with one, and a file that nobody can read: Git can't add the first and the
    // last, and would only add a link to the second.
    for (break_it, says) in [
        ("git init -q sub && echo a > sub/a", "sub"),
        (
            "git init -q sub && echo a > sub/a && git -C sub add a && git -C sub commit -qm a",
            "repository of its own",
        ),
        ("echo a > closed && chmod 000 closed", "closed"),
    ] {
        let bench = Bench::talking(&json!([[{"run": break_it}]]));
        let server = bench.serve();
        let own = talk(&server, "Add a part", copy_of(&[]));
        let shown = look(&server, &own);
        assert_eq!(shown["copy"], Value::Null, "{break_it}: {shown}");
        let problem = shown["copy_problem"].as_str().unwrap();
        assert!(problem.contains(says), "{break_it}: {problem}");

        let work = json!({"make": "work", "title": "A part", "wrote": "flab", "key": "w"});
        made(&server, &own, &work);
        // The line at the field says why as well, and never that there is nothing.
        let found = in_copy(&server, &own);
        let why = found["blocked"].as_str().or(found["problem"].as_str());
        assert!(
            why.unwrap_or_default().contains(says),
            "{break_it}: {found}"
        );
        let branch = json!({
            "make": "branch", "title": "A part", "wrote": "flab", "key": "b",
            "from": {"type": "copy", "tree": "0".repeat(40)},
        });
        let (status, answer) = make(&server, &own, &branch);
        assert_eq!(status, 409, "{break_it}: {answer}");
        assert_eq!(branches(&bench), "");
    }
}

#[test]
fn after_the_copy_changed_the_same_key_makes_what_is_shown_now() {
    let bench = Bench::talking(&json!([
        [{"run": "echo one > new.txt"}],
        [{"run": "echo two > new.txt"}],
        [{"run": "echo three > new.txt"}],
    ]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let next_turn = |turn: u64| {
        let path = format!("/api/conversations/{own}/messages");
        server.post(
            &path,
            &json!({"text": "Another", "key": format!("turn {turn}")}),
        );
        wait_until("the turn", || {
            let now = server.get(&format!("/api/conversations/{own}"));
            now["state"] == "ready" && now["turn"] == turn
        });
    };
    made(&server, &own, &from_copy(&server, &own, "k"));
    next_turn(2);
    let second = made(&server, &own, &from_copy(&server, &own, "k"));
    let name = second["branch"]["name"].as_str().unwrap();
    assert_eq!(
        bench.git("shop", &["show", &format!("{name}:new.txt")]),
        "two"
    );

    // A run that is there already is what its wish made, whatever the copy holds now.
    let mut run = from_copy(&server, &own, "r");
    run["make"] = json!("run");
    run["product"] = json!("shop");
    let first = made(&server, &own, &run);
    next_turn(3);
    run["from"] = from_copy(&server, &own, "r")["from"].clone();
    let before = branches(&bench);
    let again = made(&server, &own, &run);
    assert_eq!(again["run"], first["run"]);
    assert_eq!(again["work"], first["work"]);
    assert_eq!(counts(&server), (1, 1));
    assert_eq!(branches(&bench), before);
}

/// Leaves in the private repository, and in a repository inside the copy, every kind of setting
/// that would make Git run a command. Each one leaves a file that says so.
fn trap(bench: &Bench) -> Value {
    let inner = bench.path("shop/sub");
    let ran = bench.path("ran");
    let ran = ran.display();
    let inner = inner.display();
    json!({"run": format!(
        "git clone -q {inner} sub && printf 'b\\n' > sub/a && touch -d 2000-01-01 sub/a \
         && echo '* filter=in diff=in' > sub/.gitattributes \
         && git -C sub config filter.in.clean 'touch {ran}-inner-filter; cat' \
         && git -C sub config core.fsmonitor 'touch {ran}-inner-monitor' \
         && echo new > new.txt \
         && printf '*.txt filter=a diff=a\\n*.md filter=b\\n*.cfg filter=c\\n*.wt filter=d\\n' \
            > .gitattributes \
         && echo x > x.md && echo x > x.cfg && echo x > x.wt \
         && printf '[filter \"c\"]\\n\\tclean = touch {ran}-include; cat\\n' > \"$HOME/../inc\" \
         && git config filter.a.clean 'touch {ran}-clean; cat' \
         && git config filter.b.process 'touch {ran}-process' \
         && git config include.path \"$HOME/../inc\" \
         && git config diff.a.textconv 'touch {ran}-textconv; cat' \
         && git config diff.a.command 'touch {ran}-command' \
         && git config diff.external 'touch {ran}-external' \
         && git config core.hooksPath \"$HOME/../hooks\" \
         && git config core.bare false && git config extensions.worktreeConfig true \
         && git config --worktree filter.d.clean 'touch {ran}-worktree; cat' \
         && git config core.fsmonitor 'touch {ran}-monitor'"
    )})
}

fn ran(bench: &Bench) -> Vec<String> {
    let names = fs::read_dir(bench.path(".")).unwrap();
    let names = names.map(|entry| entry.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<_> = names.filter(|name| name.starts_with("ran-")).collect();
    names.sort();
    names
}

/// A repository inside `shop`, so that each copy has its place.
fn with_inner(bench: &Bench) {
    bench.write("shop/sub/a", "a\n");
    bench.git("shop/sub", &["init", "--quiet", "--initial-branch=main"]);
    bench.commit("shop/sub");
    bench.commit("shop");
}

#[test]
fn looking_at_a_copy_runs_nothing_that_the_engine_left_there() {
    let bench = Bench::talking(&json!([]));
    with_inner(&bench);
    bench.change_settings(|settings| {
        settings["engines"]["opencode"][2] = json!([[trap(&bench)]]).to_string().into();
    });
    let server = bench.serve();
    let own = talk(&server, "Set a trap", copy_of(&[]));
    assert_eq!(ran(&bench), Vec::<String>::new());

    let shown = look(&server, &own);
    assert_eq!(shown["copy_problem"], Value::Null, "{shown}");
    let noted = shown["copy"]["uncommitted"].as_str().unwrap_or_default();
    assert!(noted.contains("aren't committed"), "{shown}");
    // Counting looks at the same files, and runs nothing either.
    assert!(in_copy(&server, &own)["blocked"].is_string());
    assert_eq!(ran(&bench), Vec::<String>::new());
    // A branch is refused, since it wouldn't get what was changed in the repository inside.
    let (status, refused) = make(&server, &own, &from_copy(&server, &own, "k"));
    assert_eq!(status, 409, "{refused}");
    assert_eq!(ran(&bench), Vec::<String>::new());
    // With that one out of the way, and without any Git, there is a branch.
    let copy = bench.talk_dir(&own);
    fs::rename(copy.join("worktree/sub"), copy.join("aside")).unwrap();
    fs::create_dir(copy.join("worktree/sub")).unwrap();
    made(&server, &own, &from_copy(&server, &own, "l"));
    assert_eq!(ran(&bench), Vec::<String>::new());

    fs::remove_dir(copy.join("worktree/sub")).unwrap();
    fs::rename(copy.join("aside"), copy.join("worktree/sub")).unwrap();
    springs(
        &bench,
        &bench.talk_dir(&own),
        &["ran-clean", "ran-inner-filter"],
    );
}

/// The trap was set: Git as the engine would run it in the copy springs it.
fn springs(bench: &Bench, run_dir: &std::path::Path, expected: &[&str]) {
    let mut git = bench.command("git");
    git.current_dir(run_dir.join("worktree"));
    git.args(["add", "--all"]).output().unwrap();
    let ran = ran(bench);
    for one in expected {
        assert!(ran.iter().any(|name| name == one), "{one}: {ran:?}");
    }
}

#[test]
fn a_run_runs_nothing_that_its_engine_left_in_the_private_repository() {
    let bench = Bench::new(json!([]), crate::bench::approve(1));
    with_inner(&bench);
    bench.change_settings(|settings| {
        // Its second turn takes the changed repository out of the way, without any Git.
        let aside = json!({"run": "mv sub ../aside && mkdir sub"});
        let script = json!([[trap(&bench), crate::bench::write("right")], [aside]]);
        settings["engines"]["builder"][2] = script.to_string().into();
    });
    let server = bench.serve();
    let new = json!({"product": "shop", "text": "Set a trap"});
    let run = id(&server.post("/api/runs", &new));
    wait_until("the question", || {
        server.get(&format!("/api/runs/{run}"))["state"] == "waiting"
    });
    // Flab looked for uncommitted files in the repository inside, and asks because of them.
    let asked = server.get(&format!("/api/runs/{run}"))["question"].clone();
    assert!(asked.to_string().contains("aren't committed"), "{asked}");
    assert_eq!(ran(&bench), Vec::<String>::new());
    let answer = json!({"question": asked["id"], "answer": "retry"});
    server.post(&format!("/api/runs/{run}/answer"), &answer);
    wait_until("the next question", || {
        let now = server.get(&format!("/api/runs/{run}"));
        now["state"] == "waiting" && now["question"]["id"] != asked["id"]
    });
    let question = server.get(&format!("/api/runs/{run}"))["question"]["id"].clone();
    let answer = json!({"question": question, "answer": "accept"});
    server.post(&format!("/api/runs/{run}/answer"), &answer);
    wait_until("the branch", || {
        !server.get(&format!("/api/runs/{run}"))["branch"].is_null()
    });
    assert_eq!(ran(&bench), Vec::<String>::new());
    // Back where it was, for the trap to show that it was set.
    let copy = bench.run_dir(&run);
    fs::remove_dir(copy.join("worktree/sub")).unwrap();
    fs::rename(copy.join("aside"), copy.join("worktree/sub")).unwrap();
    springs(
        &bench,
        &bench.run_dir(&run),
        &["ran-clean", "ran-inner-filter"],
    );
}

#[test]
fn the_persons_own_filters_still_work_on_a_copy() {
    let bench = Bench::talking(&json!([[{
        "run": "echo '*.up filter=up' > .gitattributes && echo abc > a.up"
    }]]));
    let config = "[filter \"up\"]\n\tclean = tr a-z A-Z\n\tsmudge = cat\n\trequired = true\n";
    bench.write("home/gitconfig", config);
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let answer = made(&server, &own, &from_copy(&server, &own, "a"));
    let name = answer["branch"]["name"].as_str().unwrap();
    assert_eq!(
        bench.git("shop", &["cat-file", "blob", &format!("{name}:a.up")]),
        "ABC"
    );
    // A count goes through them too, so it finds the branch to hold the same.
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
}

#[test]
fn a_large_change_is_shown_in_part_and_says_how_much_more_there_is() {
    let large = "for i in $(seq 300); do echo $i > file$i; done; \
                 head -c 3000000 /dev/zero | tr '\\0' 'a' > big; \
                 for i in $(seq 4000); do echo \"a line that is long enough to add up $i\"; done > long";
    let bench = Bench::talking(&json!([[{"run": large}]]));
    let server = bench.serve();
    let own = talk(&server, "Add much", copy_of(&[]));
    let copy = look(&server, &own)["copy"].clone();
    assert_eq!(copy["files"].as_array().unwrap().len(), 200);
    assert_eq!(copy["more_files"], 102);
    assert_eq!(copy["cut"], true);
    let diff = copy["diff"].as_str().unwrap();
    assert!(diff.len() <= 100_000, "{}", diff.len());
    // A large file is named, and not read.
    assert!(
        diff.contains("Binary files /dev/null and b/big differ"),
        "{diff:.500}"
    );
}

#[test]
fn a_file_that_the_engine_added_by_force_is_named_as_left_behind_or_goes_along() {
    let bench = Bench::talking(&json!([[{
        "run": "echo '*.log' > .gitignore && echo x > a.log && git add -f a.log"
    }]]));
    let server = bench.serve();
    let own = talk(&server, "Add a log", copy_of(&[]));
    let copy = look(&server, &own)["copy"].clone();
    assert_eq!(copy["ignored"], json!(["a.log"]), "{copy}");
}

#[test]
fn a_long_first_line_is_cut_to_what_a_title_can_have() {
    let bench = Bench::talking(&json!([[{"say": "Yes."}]]));
    let server = bench.serve();
    let own = talk(&server, &"long ".repeat(100), copy_of(&[]));
    let title = look(&server, &own)["title"].as_str().unwrap().to_owned();
    assert!(title.chars().count() <= 200, "{}", title.len());
    let work = json!({"make": "work", "title": title, "wrote": "flab", "key": "w"});
    made(&server, &own, &work);
}

#[test]
fn a_first_message_that_was_taken_back_is_not_in_the_text() {
    let bench = Bench::talking(&json!([]));
    bench.change_settings(|settings| {
        settings["engines"]["opencode"] = json!(["/there/is/no/engine"]);
    });
    let server = bench.serve();
    let own = talk(&server, "Never mind this", copy_of(&[]));
    let waiting = server.get(&format!("/api/conversations/{own}"))["waiting"][0]["id"].clone();
    let path = format!("/api/conversations/{own}/change");
    server.post(&path, &json!({"take_back": waiting}));
    let shown = look(&server, &own);
    assert_eq!(shown["text"], "", "{shown}");
}

#[test]
fn git_goes_into_no_repository_inside_the_copy_however_it_got_there() {
    let bench = Bench::talking(&json!([]));
    let ran_file = bench.path("ran");
    // One that the engine commits, one two levels deep in it, and one that it doesn't commit.
    let mut steps = String::from(
        "for r in new new/deep loose; do git init -q $r && echo a > $r/a && git -C $r add a \
         && git -C $r commit -qm a; done && git -C new add deep && git -C new commit -qm deep \
         && git add new && git commit -qm new",
    );
    for (repository, name) in [("new", "new"), ("new/deep", "deep"), ("loose", "loose")] {
        steps += &format!(
            " && echo '* filter=in' > {repository}/.gitattributes \
             && git -C {repository} config filter.in.clean 'touch {}-{name}; cat' \
             && printf 'b\\n' > {repository}/a && touch -d 2000-01-01 {repository}/a",
            ran_file.display()
        );
    }
    bench.change_settings(|settings| {
        settings["engines"]["opencode"][2] = json!([[{"run": steps}]]).to_string().into();
    });
    let server = bench.serve();
    let own = talk(&server, "Add parts", copy_of(&[]));
    let shown = look(&server, &own);
    let problem = shown["copy_problem"].as_str().unwrap();
    assert!(problem.contains("repository of its own"), "{shown}");
    assert!(in_copy(&server, &own)["blocked"].is_string());
    assert_eq!(ran(&bench), Vec::<String>::new());
    springs(&bench, &bench.talk_dir(&own), &["ran-new", "ran-deep"]);
}

#[test]
fn a_linked_repository_stays_in_the_tree_with_or_without_its_files() {
    let inner = "git clone -q \"$HOME/../shop/sub\" sub && echo 'sub/' > .gitignore";
    for step in ["echo x > x", inner] {
        let bench = Bench::talking(&json!([[{"run": step}]]));
        with_inner(&bench);
        let server = bench.serve();
        let own = talk(&server, "Add a file", copy_of(&[]));
        let copy = look(&server, &own)["copy"].clone();
        let files = copy["files"].as_array().unwrap();
        assert!(!files.iter().any(|file| file["path"] == "sub"), "{copy}");
    }
}

/// Asks for a branch as a conversation does otherwise, and returns what became of it.
fn asked_branch(server: &Server, conversation: &str) -> Value {
    let path = format!("/api/conversations/{conversation}");
    server.post(&format!("{path}/branch"), &json!({"name": "A change"}));
    let mut found = Value::Null;
    wait_until("the branch", || {
        found = server.get(&path)["branches"][0].clone();
        !found["name"].is_null() || !found["failed"].is_null()
    });
    found
}

#[test]
fn a_branch_asked_for_in_a_conversation_is_one_commit_too() {
    let secret = "echo token=abc > .env && git add -f .env && git commit -qm one \
                  && git rm -qf .env && git commit -qm two && echo ok > ok.txt";
    let bench = Bench::talking(&json!([[{"run": secret}]]));
    untidy(&bench);
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&["notes.txt"]));
    let start = bench.git("shop", &["rev-parse", "HEAD"]);
    let answer = asked_branch(&server, &own);

    let branch = answer["name"].as_str().unwrap();
    let range = format!("{start}..{branch}");
    assert_eq!(bench.git("shop", &["rev-list", "--count", &range]), "1");
    let notes = bench.git("shop", &["show", &format!("{branch}:notes.txt")]);
    assert_eq!(notes, "mine");
    bench.write("token", "token=abc\n");
    let token = bench.git("shop", &["hash-object", "../token"]);
    assert!(
        !has(&bench, &token),
        "the person's repository got the secret"
    );
}

#[test]
fn a_link_in_place_of_the_copy_takes_nothing_from_elsewhere() {
    let swap = "d=$PWD && cd .. && mv \"$d\" moved && ln -s \"$HOME/../outside\" \"$d\"";
    let bench = Bench::talking(&json!([[{"run": swap}]]));
    bench.write("outside/theirs.txt", "not for a branch\n");
    let server = bench.serve();
    let own = talk(&server, "Swap it", copy_of(&[]));

    let shown = look(&server, &own);
    assert_eq!(shown["copy"], Value::Null, "{shown}");
    let problem = shown["copy_problem"].as_str().unwrap();
    assert!(problem.contains("a link"), "{problem}");
    let answer = asked_branch(&server, &own);
    assert!(
        answer["failed"].as_str().unwrap().contains("a link"),
        "{answer}"
    );
    assert_eq!(branches(&bench), "");
}

#[test]
fn a_run_takes_a_linked_repository_that_its_engine_moved() {
    let bench = Bench::new(json!([]), crate::bench::approve(1));
    with_inner(&bench);
    // Where the submodule comes from went on since.
    bench.write("shop/sub/a", "later\n");
    bench.commit("shop/sub");
    bench.change_settings(|settings| {
        let step = "git clone -q \"$HOME/../shop/sub\" sub";
        let script = json!([[{"run": step}, crate::bench::write("right")]]);
        settings["engines"]["builder"][2] = script.to_string().into();
    });
    let server = bench.serve();
    let new = json!({"product": "shop", "text": "Update the part"});
    let run = id(&server.post("/api/runs", &new));
    wait_until("the question", || {
        server.get(&format!("/api/runs/{run}"))["state"] == "waiting"
    });
    let question = server.get(&format!("/api/runs/{run}"))["question"]["id"].clone();
    let answer = json!({"question": question, "answer": "accept"});
    server.post(&format!("/api/runs/{run}/answer"), &answer);
    let mut branch = Value::Null;
    wait_until("the branch", || {
        branch = server.get(&format!("/api/runs/{run}"))["branch"]["name"].clone();
        !branch.is_null()
    });
    let link = |at: &str| bench.git("shop", &["ls-tree", at, "sub"]);
    assert_ne!(link(branch.as_str().unwrap()), link("HEAD"));
}

/// The form of a run shows the notes that go along, also if it starts from the copy, and nothing is
/// made if others would.
#[test]
fn a_run_has_the_notes_that_the_person_saw() {
    let bench = Bench::talking(&json!([[{"run": "echo new > new.rs"}, {"say": "Done."}]]));
    let note = |name: &str, about: &str| {
        let text = format!("---\nabout: [{about}]\n---\nAbout {about}.\n");
        bench.write(&format!("flab/products/shop/notes/{name}.md"), &text);
        bench.commit("flab");
    };
    note("new", "new.rs");
    note("old", "greeting.txt");
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&[]));
    let tree = look(&server, &own)["copy"]["tree"].clone();
    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    let copy = json!({"type": "copy", "tree": tree});
    let shown = |from: &Value| {
        let wish = json!({
            "product": "shop", "text": "T\nSee new.rs and greeting.txt", "from": from,
            "conversation": own,
        });
        let shown = server.post("/api/runs/notes", &wish);
        let names = shown["notes"].as_array().unwrap().iter();
        let names: Vec<_> = names.map(|one| one["name"].clone()).collect();
        (json!(names), shown["seen"].clone())
    };
    let (names, _) = shown(&json!({"type": "commit", "commit": commit}));
    assert_eq!(names, json!(["old"]));
    let (names, seen) = shown(&copy);
    assert_eq!(names, json!(["new", "old"]));

    let mut run = json!({
        "make": "run", "title": "T", "text": "See new.rs and greeting.txt", "wrote": "person",
        "product": "shop", "from": copy, "key": "a",
        "notes": {"seen": "", "without": ["old"]},
    });
    let (status, body) = make(&server, &own, &run);
    assert_eq!(status, 409, "{body}");
    assert_eq!(counts(&server), (0, 0));
    let branches = bench.git("shop", &["branch", "--list", "flab/*"]);
    assert_eq!(branches, "");
    run["notes"]["seen"] = seen;
    let run = made(&server, &own, &run);
    let folder = bench.run_dir(run["run"]["id"].as_str().unwrap());
    let request = std::fs::read_to_string(folder.join("run.json")).unwrap();
    let request: Value = serde_json::from_str(&request).unwrap();
    let notes = request["notes"].as_str().unwrap();
    assert!(notes.contains("About new.rs."), "{notes}");
    assert!(notes.contains("- old (about greeting.txt)"), "{notes}");
    assert!(!notes.contains("About greeting.txt."), "{notes}");
}

/// What the line at the field says of the private copy.
fn in_copy(server: &Server, conversation: &str) -> Value {
    server.get(&format!("/api/conversations/{conversation}/copy"))
}

fn held(files: usize, added: u64, removed: u64) -> Value {
    json!({"files": files, "added": added, "removed": removed})
}

/// Sends another message and waits for the end of the turn with this number.
fn turn(server: &Server, conversation: &str, number: u64) {
    let message = json!({"text": "Go on", "key": format!("message {number}")});
    server.post(
        &format!("/api/conversations/{conversation}/messages"),
        &message,
    );
    wait_until("the turn", || {
        let now = server.get(&format!("/api/conversations/{conversation}"));
        now["turn"] == number && now["state"] == "ready"
    });
}

/// The same with something that isn't a number, such as why it can't be kept.
fn held_and(files: usize, added: u64, removed: u64, name: &str, value: impl Into<Value>) -> Value {
    let mut held = held(files, added, removed);
    held[name] = value.into();
    held
}

/// As many as "Keep…" shows.
fn shown_files(server: &Server, conversation: &str) -> usize {
    let copy = look(server, conversation)["copy"].clone();
    copy["files"].as_array().unwrap().len()
}

/// Every file of the private repository, with its size.
fn stored(bench: &Bench, conversation: &str) -> Vec<(std::path::PathBuf, u64)> {
    let mut folders = vec![bench.talk_dir(conversation).join("repo.git")];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                folders.push(entry.path());
            } else {
                files.push((entry.path(), entry.metadata().unwrap().len()));
            }
        }
    }
    files.sort();
    files
}

fn branch_of(server: &Server, conversation: &str, key: &str) {
    let tree = look(server, conversation)["copy"]["tree"].clone();
    let branch = json!({
        "make": "branch", "title": "Keep it", "wrote": "person",
        "from": {"type": "copy", "tree": tree}, "key": key,
    });
    made(server, conversation, &branch);
}

#[test]
fn what_the_copy_holds_is_counted_until_it_is_kept_or_gone() {
    let bench = Bench::talking(&json!([
        [{"run": "printf 'a\\nb\\n' > new.txt; echo changed > greeting.txt"}, {"say": "Done."}],
        [{"say": "Nothing to change."}],
        [{"run": "echo c >> new.txt"}, {"say": "Done."}],
        [{"run": "git checkout -q -- greeting.txt; rm new.txt"}, {"say": "Undone."}],
    ]));
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&[]));
    assert_eq!(in_copy(&server, &own), held(2, 3, 1));
    // A turn that changes nothing leaves all of it.
    turn(&server, &own, 2);
    assert_eq!(in_copy(&server, &own), held(2, 3, 1));
    // So does a new start of Flab.
    server.stop();
    let server = bench.serve();
    assert_eq!(in_copy(&server, &own), held(2, 3, 1));

    // A branch has as many files as were counted.
    let files = look(&server, &own)["copy"]["files"].clone();
    assert_eq!(files.as_array().unwrap().len(), 2, "{files}");
    branch_of(&server, &own, "first");
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));

    // Without the branch in the person's repository, it's only in the copy again.
    let commit = bench.git("shop", &["rev-parse", "flab/keep-it"]);
    bench.git("shop", &["branch", "--quiet", "-D", "flab/keep-it"]);
    assert_eq!(in_copy(&server, &own), held(2, 3, 1));
    // So also if the branch no longer has that commit.
    bench.git("shop", &["branch", "flab/keep-it", "HEAD"]);
    assert_eq!(in_copy(&server, &own), held(2, 3, 1));
    // Any branch that has it will do.
    bench.git("shop", &["branch", "mine", &commit]);
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));

    // More was changed, and a commit on top of the branch has only that. A new branch has all of it.
    turn(&server, &own, 3);
    assert_eq!(in_copy(&server, &own), held_and(1, 1, 0, "partly", true));
    assert_eq!(shown_files(&server, &own), 2);

    // All is as it was at the start.
    turn(&server, &own, 4);
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
}

#[test]
fn whether_a_branch_has_it_is_not_guessed() {
    let bench = Bench::talking(&json!([[{"run": "echo x > new.txt"}, {"say": "Done."}]]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    branch_of(&server, &own, "first");
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
    // The person's repository can't be read as one. The copy still borrows its objects.
    fs::rename(bench.path("shop/.git/HEAD"), bench.path("HEAD")).unwrap();
    let found = in_copy(&server, &own);
    assert_eq!(found["files"], 1, "{found}");
    assert!(found["unsure"].is_string(), "{found}");
}

#[test]
fn what_was_committed_or_staged_counts_and_what_is_ignored_does_not() {
    let script = "git rm -q --cached greeting.txt && echo greeting.txt >> .gitignore \
                  && echo a > committed.txt && git add .gitignore committed.txt \
                  && git commit -qm one && echo s > staged.txt && git add staged.txt \
                  && mkdir build && echo o > build/out && echo l > x.log";
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done."}]]));
    bench.write("shop/.gitignore", "build/\n*.log\n");
    bench.commit("shop");
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&[]));
    // The one that Git no longer follows and now ignores counts as gone, as in a branch.
    assert_eq!(in_copy(&server, &own), held(4, 3, 1));
    assert_eq!(shown_files(&server, &own), 4);
}

#[test]
fn links_folders_modes_and_empty_files_are_counted_as_a_branch_has_them() {
    let script = "ln -s greeting.txt link && rm old && mkdir old && echo y > old/inner \
                  && rm dir/file && rmdir dir && echo z > dir && chmod +x greeting.txt \
                  && : > empty";
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done."}]]));
    bench.write("shop/old", "one\ntwo\n");
    bench.write("shop/dir/file", "x\n");
    bench.commit("shop");
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&[]));
    assert_eq!(in_copy(&server, &own), held(7, 3, 3));
    assert_eq!(shown_files(&server, &own), 7);
}

#[test]
fn what_was_taken_along_counts_only_once_the_conversation_changed_something() {
    let bench = Bench::talking(&json!([
        [{"say": "Nothing to change."}],
        [{"run": "echo changed > greeting.txt"}, {"say": "Done."}],
        [{"run": "git checkout -q -- greeting.txt"}, {"say": "Undone."}],
    ]));
    untidy(&bench);
    let server = bench.serve();
    let own = talk(&server, "Look at it", copy_of(&["notes.txt"]));
    // The person has all of this already.
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
    turn(&server, &own, 2);
    assert_eq!(in_copy(&server, &own), held(2, 2, 1));
    assert_eq!(shown_files(&server, &own), 2);
    turn(&server, &own, 3);
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
}

#[test]
fn a_count_stores_nothing_in_the_private_repository() {
    let script = "head -c 3000000 /dev/urandom > large && echo more >> greeting.txt \
                  && echo new > new.txt";
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done."}]]));
    let server = bench.serve();
    let own = talk(&server, "Add data", copy_of(&[]));
    wait_until("the runner", || {
        !flab_runner::talk::has_runner(&bench.talk_dir(&own)).unwrap()
    });
    let before = stored(&bench, &own);
    // Two at once, and both are answered.
    let both = std::thread::scope(|scope| {
        let other = scope.spawn(|| in_copy(&server, &own));
        [in_copy(&server, &own), other.join().unwrap()]
    });
    assert_eq!(both, [held(3, 2, 0), held(3, 2, 0)]);
    assert_eq!(stored(&bench, &own), before);
}

#[test]
fn a_submodule_with_files_that_are_not_committed_is_not_said_to_be_kept() {
    let clone = "git clone -q \"$HOME/../shop/sub\" sub";
    for (step, blocked) in [
        ("echo x > sub/new".to_owned(), true),
        (format!("{clone} && echo y >> sub/a"), true),
        (clone.to_owned(), false),
    ] {
        let bench = Bench::talking(&json!([[{"run": step}, {"say": "Done."}]]));
        with_inner(&bench);
        let server = bench.serve();
        let own = talk(&server, "Change the part", copy_of(&[]));
        let found = in_copy(&server, &own);
        assert_eq!(found["files"], 0, "{step}: {found}");
        let why = found["blocked"].as_str().unwrap_or_default();
        assert_eq!(why.contains("aren't committed"), blocked, "{step}: {found}");
        if blocked {
            // "Keep…" refuses for the same reason.
            let (status, refused) = make(&server, &own, &from_copy(&server, &own, "k"));
            assert_eq!(status, 409, "{step}: {refused}");
            assert!(
                refused.to_string().contains("aren't committed"),
                "{refused}"
            );
        }
    }
}

#[test]
fn a_linked_repository_counts_as_a_branch_has_it_also_where_git_is_told_to_ignore_it() {
    let ignored = "[submodule \"sub\"]\n\tpath = sub\n\turl = ./elsewhere\n\tignore = all\n";
    let clone = "git clone -q \"$HOME/../shop/sub\" sub";
    let gone = "git rm -q --cached sub && git commit -qm gone && rmdir sub";
    for (modules, step, counted) in [
        (None, clone, held(1, 1, 1)),
        (Some(ignored), clone, held(0, 0, 0)),
        (None, gone, held(1, 0, 1)),
    ] {
        let bench = Bench::talking(&json!([[{"run": step}, {"say": "Done."}]]));
        with_inner(&bench);
        if let Some(modules) = modules {
            bench.write("shop/.gitmodules", modules);
            bench.commit("shop");
        }
        // Where the submodule comes from went on since.
        bench.write("shop/sub/a", "later\n");
        bench.commit("shop/sub");
        let server = bench.serve();
        let own = talk(&server, "Update the part", copy_of(&[]));
        assert_eq!(in_copy(&server, &own), counted, "{step} {modules:?}");
        let files = usize::try_from(counted["files"].as_u64().unwrap()).unwrap();
        assert_eq!(shown_files(&server, &own), files, "{step} {modules:?}");
    }
}

#[test]
fn new_deleted_renamed_and_binary_files_are_counted() {
    let script = "rm greeting.txt; mv old.txt moved.txt; echo x > new.txt; \
                  printf 'a\\000b' > picture";
    let bench = Bench::talking(&json!([[{"run": script}, {"say": "Done."}]]));
    bench.write("shop/old.txt", "one\ntwo\n");
    bench.commit("shop");
    let server = bench.serve();
    let own = talk(&server, "Change it", copy_of(&[]));
    // A renamed one is one that is gone and one that is new, and a binary one has no lines.
    assert_eq!(in_copy(&server, &own), held(5, 3, 3));
    let shown = look(&server, &own)["copy"]["files"].clone();
    assert_eq!(shown.as_array().unwrap().len(), 5, "{shown}");
}

#[test]
fn nothing_is_counted_without_a_copy_or_while_it_works() {
    let bench = Bench::talking(&json!([
        [{"run": "echo x > new.txt"}, {"say": "Done."}],
        [Bench::wait_step()],
    ]));
    let server = bench.serve();
    // In the person's own folder, the files are theirs already.
    let folder = talk(&server, "Add a file", json!({"type": "folder"}));
    assert_eq!(in_copy(&server, &folder), held(0, 0, 0));

    let new = json!({"text": "Wait", "key": "w", "product": "shop", "place": copy_of(&[])});
    let own = id(&server.post("/api/conversations", &new));
    wait_until("the turn", || {
        server.get(&format!("/api/conversations/{own}"))["turn"] == 1
    });
    let mut working = held(0, 0, 0);
    working["works"] = true.into();
    assert_eq!(in_copy(&server, &own), working);
    bench.let_go();
}

#[test]
fn a_copy_that_cannot_be_counted_is_not_said_to_hold_nothing() {
    let bench = Bench::talking(&json!([[{"run": "echo x > new.txt"}, {"say": "Done."}]]));
    let server = bench.serve();
    let own = talk(&server, "Add a file", copy_of(&[]));
    let worktree = bench.talk_dir(&own).join("worktree");
    let away = bench.path("away");
    fs::rename(&worktree, &away).unwrap();
    let gone = in_copy(&server, &own);
    assert!(gone["problem"].is_string(), "{gone}");
    std::os::unix::fs::symlink(&away, &worktree).unwrap();
    let linked = in_copy(&server, &own);
    assert!(linked["problem"].is_string(), "{linked}");

    // A copy that a person removed holds nothing any more.
    fs::remove_file(&worktree).unwrap();
    fs::rename(&away, &worktree).unwrap();
    wait_until("the runner", || {
        !flab_runner::talk::has_runner(&bench.talk_dir(&own)).unwrap()
    });
    let path = format!("/api/conversations/{own}/remove-copy");
    let sure = server.post(&path, &json!({}))["sure"].clone();
    server.post(&path, &json!({"sure": sure}));
    assert_eq!(in_copy(&server, &own), held(0, 0, 0));
}
