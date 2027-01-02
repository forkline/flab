//! What an engine asks in a conversation, and what people answer. How requests are compared is
//! tested in `src/talk/same.rs`. Here it is what the engine gets.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Child;
use std::thread::sleep;
use std::time::Duration;

use flab_runner::asker::Asker;
use flab_runner::run::SpanState;
use flab_runner::talk::{self, Choice, Covers, Kind, Place, State, What};
use serde_json::{Value, json};

use crate::agents::status;
use crate::bench::{Bench, report, wait_until};
use crate::talk::Chat;

fn command(command: &str, description: &str, folder: &str) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "execute", "title": description,
        "locations": [{"path": folder}],
        "rawInput": {"command": command, "description": description, "cwd": folder},
    }})
}

fn change(path: &str, text: &str) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "write", "kind": "edit", "title": path,
        "locations": [{"path": format!("/copy/{path}")}],
        "rawInput": {"path": path, "content": text},
        "content": [{"type": "diff", "path": format!("/copy/{path}"), "newText": text}],
    }})
}

/// One turn that asks for these, one after the other.
fn turn(requests: &[Value]) -> Value {
    let steps = requests
        .iter()
        .flat_map(|one| [one.clone(), json!("answered")]);
    steps.collect::<Vec<_>>().into()
}

fn start(turns: &[Value]) -> (Chat, Child) {
    let chat = Chat::new(&json!(turns));
    chat.say("First");
    let runner = chat.runner("0.1");
    (chat, runner)
}

/// Waits until this one is open.
fn wait_for(chat: &Chat, request: &str) {
    wait_until(request, || {
        chat.look().open.iter().any(|one| one.id == request)
    });
}

/// Which answer decided each request, or nothing.
fn deciders(chat: &Chat) -> Vec<Value> {
    let answering = chat.bench.events_of("permission.answering").into_iter();
    answering.map(|event| event["answer"].clone()).collect()
}

#[test]
fn the_same_command_is_not_asked_for_again_and_any_other_is() {
    let (chat, runner) = start(&[turn(&[
        command("rm -r out", "Run the tests", "/copy"),
        command("rm -r out", "Try it again", "/copy"),
        command("rm  -r out", "Run the tests", "/copy"),
        command("rm -r out", "Run the tests", "/other"),
        command("rm -r out", "Once more", "/copy"),
    ])]);
    wait_for(&chat, "r1");
    let open = &chat.look().open[0];
    assert_eq!((open.kind, open.agent.as_str()), (Kind::Permission, "main"));
    assert_eq!(open.covers, Some(Covers::Command));
    assert_eq!(
        open.answers,
        [Choice::Once, Choice::Conversation, Choice::No]
    );
    assert_eq!(open.request["toolCall"]["rawInput"]["command"], "rm -r out");
    chat.answer("r1", Choice::Conversation).unwrap();
    // The second one was never open for anybody.
    wait_for(&chat, "r3");
    chat.answer("r3", Choice::Once).unwrap();
    wait_for(&chat, "r4");
    chat.answer("r4", Choice::No).unwrap();
    let report = report(runner);

    assert_eq!(report["state"], "ready", "{report:#}");
    // Never the engine's own "always".
    let expected = [
        "q1 allow_once",
        "q2 allow_once",
        "q3 allow_once",
        "q4 reject_once",
        "q5 allow_once",
    ];
    assert_eq!(chat.words(), expected);
    assert_eq!(deciders(&chat), ["a1", "a1", "a2", "a3", "a1"]);
    assert_eq!(report["allowed"].as_array().unwrap().len(), 1);
    assert_eq!(report["allowed"][0]["answer"], "a1");
    assert_eq!(report["allowed"][0]["uses"], 3);
}

#[test]
fn a_file_may_be_changed_again_and_another_one_may_not() {
    let (chat, runner) = start(&[turn(&[
        change("src/a.rs", "one"),
        change("src/a.rs", "two"),
        change("src/b.rs", "two"),
    ])]);
    wait_for(&chat, "r1");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Change));
    chat.answer("r1", Choice::Conversation).unwrap();
    wait_for(&chat, "r3");
    chat.answer("r3", Choice::No).unwrap();
    report(runner);
    assert_eq!(deciders(&chat), ["a1", "a1", "a2"]);
}

/// One turn in a folder of the person, which has a folder `sub`.
fn start_in_a_folder(requests: impl Fn(&Path) -> Vec<Value>) -> (Chat, Child) {
    let bench = Bench::new();
    fs::create_dir_all(bench.path("work/sub")).unwrap();
    let path = bench.path("work").canonicalize().unwrap();
    let engine = bench.engine(&json!([turn(&requests(&path))]));
    let place = Place::Folder {
        path,
        commit: None,
        changed: Vec::new(),
        top: None,
        git: None,
        flab: false,
    };
    let chat = Chat::with(bench, engine, None, place);
    chat.say("First");
    let runner = chat.runner("0.1");
    (chat, runner)
}

#[test]
fn a_yes_to_a_command_counts_for_its_other_arguments_and_for_nothing_else() {
    let (chat, runner) = start_in_a_folder(|work| {
        let run = |text: &str, folder: &Path| command(text, "x", folder.to_str().unwrap());
        vec![
            run("cargo test", work),
            run("cargo test -p core -- one", &work.join("sub")),
            run("cargo test; rm -r src", work),
            run("cargo test && rm -r src", work),
            run("cargo test | sh", work),
            run("cargo test $(rm -r src)", work),
            run("cargo test > src/a.rs", work),
            run("bash -c 'cargo test'", work),
            run("cargo build", work),
            run("cargo test", Path::new("/other")),
            run("cargo test --lib", work),
        ]
    });
    wait_for(&chat, "r1");
    let open = chat.look().open.remove(0);
    assert_eq!(open.covers, Some(Covers::Commands));
    let allows = open.allows.unwrap();
    assert_eq!(allows.short, "cargo test");
    assert_eq!(allows.rule, "Commands that begin with cargo test");
    chat.answer("r1", Choice::Conversation).unwrap();
    for request in ["r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10"] {
        wait_for(&chat, request);
        chat.answer(request, Choice::No).unwrap();
    }
    let report = report(runner);
    let deciders = deciders(&chat);
    assert_eq!((&deciders[1], &deciders[10]), (&json!("a1"), &json!("a1")));
    assert_eq!(report["allowed"][0]["allows"]["short"], "cargo test");
    assert_eq!(report["allowed"][0]["uses"], 3);
}

#[test]
fn in_a_folder_that_is_not_known_a_yes_counts_for_exactly_this_command() {
    let (chat, runner) = start_in_a_folder(|work| {
        let run = |command: &str, name: &str, folder: &str| {
            json!({"request": {
                "toolCallId": "1", "name": "shell", "kind": "execute", "title": "x",
                "rawInput": {"command": command, name: folder},
            }})
        };
        vec![
            run("cargo test", "cwd", work.to_str().unwrap()),
            run("cargo test", "cwd", "unknown"),
            run("cargo test", "cwd", "unknown"),
            run("cargo test --lib", "cwd", "unknown"),
            run("cargo test", "workdir", "box:/work"),
            run("cargo test --lib", "workdir", "sub"),
        ]
    });
    wait_for(&chat, "r1");
    assert_eq!(chat.look().open[0].covers, Some(Covers::Commands));
    chat.answer("r1", Choice::Conversation).unwrap();
    // The yes for the folder doesn't answer it, and one for this command is no yes to others.
    for (request, answer) in [
        ("r2", Choice::Conversation),
        ("r4", Choice::No),
        ("r5", Choice::No),
    ] {
        wait_for(&chat, request);
        let open = chat.look().open.remove(0);
        assert_eq!(open.covers, Some(Covers::Command), "{request}");
        assert_eq!(open.allows.unwrap().rule, "Exactly this command");
        chat.answer(request, answer).unwrap();
    }
    report(runner);
    assert_eq!(deciders(&chat), ["a1", "a2", "a2", "a3", "a4", "a1"]);
}

#[test]
fn a_yes_to_a_change_counts_for_the_folder_without_what_is_hidden_or_leads_out() {
    let (chat, runner) = start_in_a_folder(|work| {
        symlink("/etc", work.join("link")).unwrap();
        vec![
            edit(&work.join("a.rs")),
            edit(&work.join("sub/b.rs")),
            edit(&work.join(".env")),
            edit(&work.join(".git/hooks/pre-commit")),
            edit(&work.join("link/hosts")),
            edit(Path::new("/other/a.rs")),
            edit(&work.join("c.rs")),
        ]
    });
    wait_for(&chat, "r1");
    let open = chat.look().open.remove(0);
    assert_eq!(open.covers, Some(Covers::Changes));
    assert_eq!(open.allows.unwrap().rule, "Changing files in this folder");
    chat.answer("r1", Choice::Conversation).unwrap();
    for request in ["r3", "r4", "r5", "r6"] {
        wait_for(&chat, request);
        chat.answer(request, Choice::No).unwrap();
    }
    report(runner);
    let expected = ["a1", "a1", "a2", "a3", "a4", "a5", "a1"];
    assert_eq!(deciders(&chat), expected);
}

fn edit(path: &Path) -> Value {
    json!({"request": {
        "toolCallId": "1", "name": "write", "kind": "edit", "title": "x",
        "locations": [{"path": path}],
        "rawInput": {"path": path, "content": "x"},
    }})
}

/// What is shown is beside the request, which stays as the engine sent it.
#[test]
fn a_request_comes_with_what_there_is_to_know_about_its_files() {
    let (chat, runner) = start_in_a_folder(|work| {
        symlink("/etc", work.join("link")).unwrap();
        vec![
            edit(&work.join("sub/a.rs")),
            edit(&work.join("link/hosts")),
            edit(Path::new("/other/a.rs")),
            command("make", "x", work.to_str().unwrap()),
        ]
    });
    let mut all = Vec::new();
    for request in ["r1", "r2", "r3", "r4"] {
        wait_for(&chat, request);
        let mut open = chat.look().open.remove(0);
        all.push((open.shows.take().unwrap(), open));
        chat.answer(request, Choice::No).unwrap();
    }
    report(runner);
    let files: Vec<_> = all[..3].iter().map(|(shows, _)| &shows.files[0]).collect();
    assert_eq!(files[0].short.as_deref(), Some("sub/a.rs"));
    assert!(!files[0].outside);
    for file in &files[1..] {
        assert!(file.outside && file.short.is_none(), "{file:?}");
    }
    let hosts = Path::new("/etc/hosts").canonicalize().unwrap();
    assert_eq!(files[1].leads_to.as_deref(), hosts.to_str());
    let folder = all[3].0.folder.as_ref().unwrap();
    assert_eq!((folder.short.as_deref(), folder.outside), (Some(""), false));
    // What decides goes by the whole path.
    let call = &all[0].1.request["toolCall"];
    assert_eq!(call["locations"][0]["path"], json!(files[0].path));
    assert_eq!(call["rawInput"]["path"], json!(files[0].path));
    assert!(Path::new(&files[0].path).is_absolute());
    assert_eq!(all[0].1.covers, Some(Covers::Changes));
    assert_eq!(all[1].1.covers, None);
}

/// A runner from before wrote nothing about how to show it.
#[test]
fn a_record_from_before_is_still_shown() {
    let (chat, runner) = start(&[turn(&[command("make", "x", "/copy")])]);
    wait_for(&chat, "r1");
    let file = chat.dir().join("events.jsonl");
    let written = fs::read_to_string(&file).unwrap();
    // Each part begins with an empty line, so that a torn one ends.
    let lines = written.lines().filter(|line| !line.is_empty());
    let before = lines.map(|line| {
        let mut event: Value = serde_json::from_str(line).unwrap();
        if event["type"] == "permission.waiting" {
            let shows = event.as_object_mut().unwrap().remove("shows");
            assert!(shows.is_some_and(|shows| shows["folder"]["outside"] == true));
        }
        format!("{event}\n")
    });
    // The runner waits and writes nothing, so its record can be another one for a moment.
    fs::write(&file, before.collect::<String>()).unwrap();
    let open = chat.look().open.remove(0);
    fs::write(&file, written).unwrap();
    assert_eq!((open.id.as_str(), open.shows), ("r1", None));
    assert_eq!(open.request["toolCall"]["rawInput"]["command"], "make");
    chat.answer("r1", Choice::No).unwrap();
    report(runner);
}

/// The text of a path can stay the same while it comes to lead somewhere else.
#[test]
fn what_was_allowed_does_not_follow_a_path_that_leads_elsewhere() {
    let bench = Bench::new();
    let (work, outside) = (bench.path("work"), bench.path("outside"));
    for folder in [&work, &work.join("sub"), &outside] {
        fs::create_dir(folder).unwrap();
    }
    fs::write(outside.join("notes"), "x").unwrap();
    let cwd = work.join("sub").display().to_string();
    let requests = [
        edit(&work.join("notes")),
        edit(&work.join("sub/new")),
        command("cargo test", "x", &cwd),
    ];
    let test = turn(&requests);
    let engine = bench.engine(&json!([test, test]));
    let chat = Chat::with(bench, engine, None, Place::Empty);
    chat.say("First");
    let runner = chat.runner("0.1");
    for request in ["r1", "r2", "r3"] {
        wait_for(&chat, request);
        chat.answer(request, Choice::Conversation).unwrap();
    }
    report(runner);

    // The file and the folder are now links that lead out.
    symlink(outside.join("notes"), work.join("notes")).unwrap();
    fs::remove_dir(work.join("sub")).unwrap();
    symlink(&outside, work.join("sub")).unwrap();
    chat.say("Second");
    let runner = chat.runner("0.1");
    for request in ["r4", "r5", "r6"] {
        wait_for(&chat, request);
        assert_eq!(chat.look().open[0].answers, [Choice::Once, Choice::No]);
        chat.answer(request, Choice::Once).unwrap();
    }
    report(runner);
    assert_eq!(deciders(&chat), ["a1", "a2", "a3", "a4", "a5", "a6"]);
}

/// Where `..` leads depends on what is before it, so it is asked for every time.
#[test]
fn a_path_with_two_dots_is_never_allowed_for_more_than_once() {
    let one = edit(Path::new("/copy/a/../notes"));
    let command = command("cargo test", "x", "/copy/..");
    let (chat, runner) = start(&[turn(&[one, command])]);
    for request in ["r1", "r2"] {
        wait_for(&chat, request);
        assert_eq!(chat.look().open[0].answers, [Choice::Once, Choice::No]);
        chat.answer(request, Choice::Once).unwrap();
    }
    report(runner);
}

#[test]
fn what_was_allowed_counts_for_the_next_runner_until_it_is_taken_back() {
    let test = turn(&[command("cargo test", "x", "/copy")]);
    let (chat, runner) = start(&[test.clone(), test.clone(), test]);
    wait_for(&chat, "r1");
    chat.answer("r1", Choice::Conversation).unwrap();
    report(runner);

    chat.say("Second");
    chat.work();
    assert_eq!(deciders(&chat), ["a1", "a1"]);

    let answer = "a1".to_owned();
    chat.try_say(What::Forget { answer }).unwrap();
    assert!(chat.look().allowed.is_empty());
    let answer = "a1".to_owned();
    assert!(chat.try_say(What::Forget { answer }).is_err());
    chat.say("Third");
    let runner = chat.runner("0.1");
    wait_for(&chat, "r3");
    chat.answer("r3", Choice::Once).unwrap();
    report(runner);
    assert_eq!(deciders(&chat), ["a1", "a1", "a2"]);
}

#[test]
fn two_requests_wait_at_once_and_the_first_answer_counts() {
    let (chat, runner) = start(&[json!([
        command("one", "x", "/copy"),
        command("two", "x", "/copy"),
        command("one", "y", "/copy"),
        "answered",
        "answered",
        "answered",
    ])]);
    wait_for(&chat, "r3");
    assert_eq!(chat.look().open.len(), 3);
    assert_eq!(chat.look().state, State::Asking);
    chat.answer("r2", Choice::No).unwrap();
    for answer in [Choice::Once, Choice::No] {
        let error = chat.answer("r2", answer).unwrap_err().to_string();
        assert!(error.contains("already answered"), "{error}");
    }
    let error = chat.answer("r9", Choice::Once).unwrap_err().to_string();
    assert!(error.contains("no such question"), "{error}");
    // This one answers both that are the same.
    chat.answer("r1", Choice::Conversation).unwrap();
    let error = chat.answer("r3", Choice::No).unwrap_err().to_string();
    assert!(error.contains("already answered"), "{error}");
    report(runner);
    let mut words = chat.words();
    words.sort();
    assert_eq!(words, ["q1 allow_once", "q2 reject_once", "q3 allow_once"]);
}

#[test]
fn two_people_who_answer_at_the_same_time_get_one_answer() {
    let (chat, runner) = start(&[turn(&[command("one", "x", "/copy")])]);
    wait_for(&chat, "r1");
    let accepted: usize = std::thread::scope(|scope| {
        let answers = [Choice::Once, Choice::No, Choice::Once, Choice::No];
        let chat = &chat;
        let threads = answers.map(|answer| scope.spawn(move || chat.answer("r1", answer).is_ok()));
        threads
            .map(|one| usize::from(one.join().unwrap()))
            .iter()
            .sum()
    });
    assert_eq!(accepted, 1);
    report(runner);
    assert_eq!(chat.words().len(), 1);
}

#[test]
fn a_request_that_says_too_little_can_only_be_allowed_once() {
    let vague = json!({"request": {"toolCallId": "1", "kind": "execute", "title": "ls"}});
    let (chat, runner) = start(&[turn(&[vague.clone(), vague])]);
    wait_for(&chat, "r1");
    assert_eq!(chat.look().open[0].answers, [Choice::Once, Choice::No]);
    let error = chat.answer("r1", Choice::Conversation).unwrap_err();
    assert!(error.to_string().contains("say enough"), "{error}");
    chat.answer("r1", Choice::Once).unwrap();
    wait_for(&chat, "r2");
    chat.answer("r2", Choice::Once).unwrap();
    report(runner);
    assert_eq!(chat.words(), ["q1 allow_once", "q2 allow_once"]);
}

#[test]
fn an_engine_that_offers_only_always_gets_no() {
    let call = &command("ls", "x", "/copy")["request"];
    let only_always = json!({"request_with": [call, ["allow_always", "reject_once"]]});
    // Nobody knows which of the two is the one that people mean.
    let two = json!({"request_with": [call, ["allow_once", "allow_once"]]});
    let (chat, runner) = start(&[turn(&[only_always, two])]);
    for request in ["r1", "r2"] {
        wait_for(&chat, request);
        assert_eq!(chat.look().open[0].answers, [Choice::No]);
        for answer in [Choice::Once, Choice::Conversation] {
            let error = chat.answer(request, answer).unwrap_err().to_string();
            assert!(error.contains("no way to allow"), "{error}");
        }
        chat.answer(request, Choice::No).unwrap();
    }
    report(runner);
    // Without an option for "no", ACP's answer is "cancelled".
    assert_eq!(chat.words(), ["q1 reject_once", "q2 cancelled"]);
}

#[test]
fn no_can_come_with_what_to_do_instead() {
    let (chat, runner) = start(&[
        turn(&[command("rm -r src", "x", "/copy")]),
        json!([{"say": "Good"}]),
    ]);
    wait_for(&chat, "r1");
    let no = What::Answer {
        request: "r1".into(),
        answer: Choice::No,
    };
    let instead = What::Message {
        text: "Only remove src/old".into(),
        along: Vec::new(),
        pictures: Vec::new(),
        add: false,
    };
    let said = talk::say(&chat.dir(), &Asker::page(None), None, vec![no, instead]).unwrap();
    assert_eq!((said[0].id.as_str(), said[1].id.as_str()), ("a1", "m2"));
    let report = report(runner);
    assert_eq!(report["turn"], 2, "{report:#}");
    assert_eq!(chat.words(), ["q1 reject_once", "Good"]);
}

#[test]
fn stop_cancels_what_is_open() {
    let (chat, runner) = start(&[json!([
        command("one", "x", "/copy"),
        command("two", "x", "/copy"),
        "answered",
        "answered",
        "until_cancelled",
    ])]);
    wait_for(&chat, "r2");
    chat.stop();
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["open"], json!([]));
    assert_eq!(chat.words(), ["q1 cancelled", "q2 cancelled"]);
    assert_eq!(deciders(&chat), [Value::Null, Value::Null]);
    let ended = &chat.bench.events_of("turn.ended")[0];
    assert_eq!(ended["stop_reason"], "cancelled");
    let error = chat.answer("r1", Choice::Once).unwrap_err().to_string();
    assert!(error.contains("already answered"), "{error}");
}

/// What the map draws: how long a person was asked, and not what something said before decided.
#[test]
fn the_record_says_how_long_you_were_asked() {
    let (chat, runner) = start(&[turn(&[
        command("cargo test", "x", "/copy"),
        command("cargo test", "x", "/copy"),
        command("cargo build", "x", "/copy"),
    ])]);
    let asked = || {
        let report = chat.look();
        let main = report.agents.into_iter().next().unwrap();
        let spans = main.spans.into_iter();
        let asked = spans.filter(|span| span.state == SpanState::Asking);
        asked.map(|span| span.to.is_some()).collect::<Vec<_>>()
    };
    wait_for(&chat, "r1");
    assert_eq!(asked(), [false]);
    chat.answer("r1", Choice::Conversation).unwrap();
    // The second one is the same command, and nobody was asked.
    wait_for(&chat, "r3");
    assert_eq!(asked(), [true, false]);
    chat.answer("r3", Choice::Once).unwrap();
    report(runner);
    assert_eq!(asked(), [true, true]);
}

/// Nothing else of Flab runs in that time, and an engine without use would end after 0.1 s.
#[test]
fn a_request_waits_as_long_as_it_has_to() {
    let (chat, runner) = start(&[turn(&[command("one", "x", "/copy")])]);
    wait_for(&chat, "r1");
    sleep(Duration::from_secs(1));
    assert_eq!(chat.look().state, State::Asking);
    chat.answer("r1", Choice::Once).unwrap();
    assert_eq!(report(runner)["state"], "ready");
    assert_eq!(chat.words(), ["q1 allow_once"]);
}

#[test]
fn an_agent_below_can_ask_after_the_turn() {
    let mut call = command("cargo test", "x", "/copy");
    call["request"]["_meta"] = json!({"opencode/child-session": {
        "id": "a", "parentID": "s1", "title": "Look",
    }});
    let first = json!([
        status("a", "s1", "running"), "end_turn", {"think": 300}, call, "answered", call,
        "answered", status("a", "s1", "completed"), {"busy": false},
    ]);
    let (chat, runner) = start(&[first]);
    wait_for(&chat, "r1");
    sleep(Duration::from_millis(400));
    let asking = serde_json::to_value(chat.look()).unwrap();
    assert_eq!(asking["state"], "asking", "{asking:#}");
    assert_eq!(asking["open"][0]["agent"], "a");
    let agents = &asking["agents"];
    assert_eq!(
        [&agents[0]["state"], &agents[1]["state"]],
        ["waiting", "asking"]
    );
    chat.answer("r1", Choice::Conversation).unwrap();
    let report = report(runner);
    assert_eq!(report["agents"][1]["state"], "done", "{report:#}");
    assert_eq!(chat.words(), ["q1 allow_once", "q2 allow_once"]);
}

#[test]
fn stop_while_only_an_agent_below_asks_ends_the_engine() {
    let first = json!([
        status("a", "s1", "running"),
        "end_turn",
        command("one", "x", "/copy"),
        "hang",
    ]);
    let (chat, runner) = start(&[first]);
    wait_for(&chat, "r1");
    chat.stop();
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["agents"][1]["state"], "unknown");
    assert_eq!(deciders(&chat), [Value::Null]);
}

#[test]
fn a_request_goes_away_with_its_engine_or_when_the_engine_says_so() {
    let (chat, runner) = start(&[
        json!([command("one", "x", "/copy"), {"think": 200}, {"take_back": 1}, {"think": 200}]),
        json!([command("one", "x", "/copy"), {"think": 200}, {"exit": 3}]),
    ]);
    wait_for(&chat, "r1");
    chat.say("Second");
    wait_for(&chat, "r2");
    assert_eq!(chat.look().open.len(), 1);
    let report = report(runner);
    assert_eq!(report["state"], "interrupted", "{report:#}");
    assert_eq!(report["open"], json!([]));
    assert_eq!(deciders(&chat), [Value::Null]);
    let error = chat.answer("r2", Choice::Once).unwrap_err().to_string();
    assert!(error.contains("is gone"), "{error}");
}

fn fill(chat: &Chat, request: &str, values: &Value) -> flab_runner::Result<()> {
    let form = What::Form {
        request: request.into(),
        values: values.as_object().cloned(),
    };
    chat.try_say(form).map(|_| ())
}

#[test]
fn a_form_is_filled_in_or_skipped() {
    let fields = json!({
        "q0": {"type": "string", "title": "Rounding",
            "oneOf": [{"const": "up", "title": "Up"}, {"const": "down", "title": "Down"}]},
        "q0_custom": {"type": "string"},
    });
    let unknown = json!({"x": {"type": "colour"}});
    let (chat, runner) = start(&[json!([
        {"form": fields}, "answered", {"form": fields}, "answered", {"form": unknown}, "answered",
    ])]);
    wait_for(&chat, "r1");
    let open = &chat.look().open[0];
    assert_eq!((open.kind, open.only_skip), (Kind::Form, false));
    assert_eq!(open.request["message"], "Which one?");
    let error = fill(&chat, "r1", &json!({"q0": "left"})).unwrap_err();
    assert!(error.to_string().contains("q0 can't be"), "{error}");
    // It isn't a request for permission.
    assert!(chat.answer("r1", Choice::Once).is_err());
    fill(&chat, "r1", &json!({"q0": "up", "q0_custom": "to even"})).unwrap();
    assert!(fill(&chat, "r1", &Value::Null).is_err());

    wait_for(&chat, "r2");
    fill(&chat, "r2", &Value::Null).unwrap();
    wait_for(&chat, "r3");
    assert!(chat.look().open[0].only_skip);
    let error = fill(&chat, "r3", &json!({"x": "red"})).unwrap_err();
    assert!(error.to_string().contains("only be skipped"), "{error}");
    fill(&chat, "r3", &Value::Null).unwrap();
    report(runner);
    let expected = [
        r#"q1 {"action":"accept","content":{"q0":"up","q0_custom":"to even"}}"#,
        r#"q2 {"action":"decline"}"#,
        r#"q3 {"action":"decline"}"#,
    ];
    assert_eq!(chat.words(), expected);
}
