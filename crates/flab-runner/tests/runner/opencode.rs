//! The runner with the real OpenCode and a fake model. Skipped where OpenCode isn't installed,
//! unless `FLAB_REQUIRE_HARNESSES=1`.

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use crate::bench::{Bench, report, wait_until};
use crate::run::{BUILD_ONLY, Line, path};
use crate::talk::{Chat, words_in};
use flab_fake_model::{FakeModel, Gate, Reply};
use flab_runner::FULL_ACCESS;
use flab_runner::talk::{Choice, Covers, Kind, Place, State, What};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

/// One test at a time has a real OpenCode. Each takes a lot of the computer, and Cargo would
/// otherwise run one for every core.
static TURN: Mutex<()> = Mutex::new(());

pub struct OpenCode {
    bench: Bench,
    model: FakeModel,
    _runtime: Runtime,
    /// Given back last, when the rest is gone.
    _turn: MutexGuard<'static, ()>,
}

impl OpenCode {
    fn new(script: impl IntoIterator<Item = Reply>) -> Option<Self> {
        // A test that failed leaves nothing behind that the next one would see.
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let bench = Bench::new();
        static INSTALLED: OnceLock<bool> = OnceLock::new();
        let installed = *INSTALLED.get_or_init(|| {
            let version = bench.command("opencode").arg("--version").output();
            version.is_ok_and(|output| output.status.success())
        });
        if !installed {
            flab_fake_model::not_installed("OpenCode");
            return None;
        }
        let runtime = Runtime::new().unwrap();
        let model = runtime.block_on(FakeModel::start(script)).unwrap();
        let config = bench.path("home/config/opencode");
        fs::create_dir_all(&config).unwrap();
        let mut settings = model.opencode_config();
        // By default OpenCode doesn't ask.
        settings["permission"] = json!({"external_directory": "ask"});
        fs::write(config.join("opencode.json"), settings.to_string()).unwrap();
        Some(Self {
            bench,
            model,
            _runtime: runtime,
            _turn: turn,
        })
    }

    /// Talks to OpenCode in an empty folder.
    fn talk(&self) -> Chat {
        let command = vec!["opencode".into(), "acp".into()];
        self.talk_with(Bench::new(), command)
    }

    /// The same, and everything that OpenCode writes to Flab also goes to the returned file.
    fn talk_overheard(&self) -> (Chat, PathBuf) {
        let bench = Bench::new();
        let file = bench.path("from-opencode.jsonl");
        let command = ["sh", "-c", r#"opencode acp | tee -a "$0""#];
        let mut command: Vec<String> = command.map(str::to_owned).to_vec();
        command.push(file.to_str().unwrap().to_owned());
        (self.talk_with(bench, command), file)
    }

    fn talk_with(&self, bench: Bench, command: Vec<String>) -> Chat {
        self.lend_settings(&bench);
        Chat::with(bench, command, Some("mock/m"), Place::Empty)
    }

    fn lend_settings(&self, bench: &Bench) {
        let config = "home/config/opencode";
        fs::create_dir_all(bench.path(config)).unwrap();
        let settings = |bench: &Bench| bench.path(config).join("opencode.json");
        fs::copy(settings(&self.bench), settings(bench)).unwrap();
    }

    /// Makes it ask before each of these.
    fn ask_before(&self, what: &Value) {
        let file = self.bench.path("home/config/opencode/opencode.json");
        let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        settings["permission"] = what.clone();
        fs::write(file, settings.to_string()).unwrap();
    }

    /// Runs the factory of a line with OpenCode in place of its scripted engines.
    fn run(&self, line: &Line) -> Value {
        self.lend_settings(&line.bench);
        for worker in ["builder", "reviewer"] {
            let file = line.bench.path(&format!("factory/workers/{worker}.md"));
            let text = "---\nengine: opencode\nmodel: mock/m\n---\nDo your part.\n";
            fs::write(file, text).unwrap();
        }
        line.start()
    }

    fn stage(&self, checks: Value) -> Value {
        let mut stage = self.bench.stage(json!([]), checks);
        stage["engine"] = json!(["opencode", "acp"]);
        stage["model"] = json!("mock/m");
        stage
    }
}

fn shell(command: &str) -> Reply {
    Reply::Tool {
        name: "shell".into(),
        arguments: json!({"command": command, "description": "test"}),
    }
}

#[test]
fn opencode_completes_a_stage() {
    let script = [shell("echo bye > new.txt"), Reply::Text("All done".into())];
    let Some(opencode) = OpenCode::new(script) else {
        return;
    };
    let checks = json!([{"name": "test", "command": "grep bye new.txt", "timeout_seconds": 5}]);
    let report = opencode.bench.start(&opencode.stage(checks));

    assert_eq!(report["outcome"], "passed", "{report}");
    assert_eq!(report["unknown"], json!([]));
    assert!(report["usage"]["tokens"]["total"].as_u64().unwrap() > 0);
    assert_eq!(report["usage"]["session_cost"], json!(null));
    assert!(
        opencode
            .bench
            .read("evidence/1/diff.patch")
            .contains("+bye")
    );
    assert_eq!(opencode.model.requests().len(), 2);
    let described = &opencode.bench.events_of("session.described")[0]["harness"];
    let version = opencode.bench.command("opencode").arg("--version").output();
    let version = String::from_utf8(version.unwrap().stdout).unwrap();
    assert_eq!(described["id"], "opencode", "{described:#}");
    // It prints its name before the number, as `opencode v2.6.6`.
    let version = version
        .split_whitespace()
        .last()
        .unwrap()
        .trim_start_matches('v');
    assert_eq!(described["version"].as_str(), Some(version));
    let tried = match version {
        "2.6.6" => "tried",
        _ => "other",
    };
    assert_eq!(described["tried"]["state"], tried);
    for operation in [
        "continue_session",
        "delete_session",
        "say_if_working",
        "show_agents",
        "choose_model",
        "choose_mode",
    ] {
        let state = &described["operations"][operation]["state"];
        assert_eq!(state, "can", "{operation}: {described:#}");
    }
    // Its terminal service ends by itself, but a moment later than OpenCode.
    wait_until("OpenCode's helpers to end", || {
        opencode.bench.processes().is_empty()
    });
}

/// Only covers OpenCode's file tools. Its shell writes anywhere without asking.
#[test]
fn opencode_asks_before_editing_outside_the_working_copy() {
    let Some(opencode) = OpenCode::new([]) else {
        return;
    };
    let file = opencode.bench.repository().join("greeting.txt");
    opencode.model.push(Reply::Tool {
        name: "write".into(),
        arguments: json!({"path": file, "content": "changed"}),
    });
    opencode.model.push(Reply::Text("I could not".into()));
    let report = opencode.bench.start(&opencode.stage(json!([])));
    assert_eq!(opencode.bench.events_of("permission.answering").len(), 1);
    // OpenCode ends the turn after a no, and the runner has it go on.
    assert_eq!(report["outcome"], "unchecked", "{report:#}");
    assert_eq!(opencode.bench.events_of("prompt.sending").len(), 2);
    assert_eq!(fs::read_to_string(file).unwrap(), "hello\n");
}

#[test]
fn opencode_works_through_the_example_factory() {
    let done = |text: &str| Reply::Text(text.into());
    let Some(opencode) = OpenCode::new([
        shell("echo wrong > answer"),
        done("I wrote it"),
        done("It has to say right.\n\nOutcome: changes"),
        shell("echo right > answer"),
        done("I corrected it"),
        done("Outcome: approved"),
    ]) else {
        return;
    };
    let bench = &opencode.bench;
    // The example uses the model `provider/model`.
    let settings = bench.path("home/config/opencode/opencode.json");
    let mut config: Value = serde_json::from_slice(&fs::read(&settings).unwrap()).unwrap();
    let mut provider = config["provider"]["mock"].clone();
    provider["models"] = json!({"model": provider["models"]["m"]});
    config["provider"] = json!({"provider": provider});
    fs::write(settings, config.to_string()).unwrap();

    let product = bench.path("product");
    fs::create_dir(&product).unwrap();
    let definition = "name: product\nrepositories: [example.com/product]\n\
        checks: { test: test -s answer, lint: 'true' }\n";
    fs::write(product.join("product.yaml"), definition).unwrap();

    let run = |arguments: &[&str]| {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab-runner"));
        command.arg("run").args(arguments);
        report(command.stdout(Stdio::piped()).spawn().unwrap())
    };
    let run_dir = bench.run_dir();
    let run_dir = run_dir.to_str().unwrap();
    let factory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/factories/feature"
    );
    let factory = format!("--factory={factory}");
    let product = format!("--product={}", product.display());

    // The fake model has no price and the example limits only the cost.
    let waiting = run(&[
        "start",
        run_dir,
        &factory,
        &product,
        "--work-item=Answer right",
    ]);
    let limits = json!({"limits": ["cost"]});
    assert_eq!(waiting["question"]["about"], limits, "{waiting:#}");
    let waiting = run(&["answer", run_dir, "1", "continue"]);
    assert_eq!(waiting["question"]["stage"], "ship", "{waiting:#}");
    let finished = run(&["answer", run_dir, "2", "accept"]);
    assert_eq!(finished["result"], "succeeded", "{finished:#}");

    let session = |visit: usize| &finished["visits"][visit]["session"];
    assert_eq!(session(0), session(2));
    assert_ne!(session(1), session(3));
    let modes = bench.events_of("mode.set");
    let modes: Vec<_> = modes.iter().map(|event| &event["mode"]).collect();
    assert_eq!(modes, ["build", "plan", "build", "plan"]);
    // The model sees the builder's first turn and the review, so it is the same conversation.
    let messages = opencode.model.requests()[3]["messages"].to_string();
    for part in ["echo wrong > answer", "It has to say right."] {
        assert!(messages.contains(part), "{part} is not in {messages}");
    }
    assert_eq!(
        bench.ask_git(&["show", "flab/answer-right:answer"]),
        "right"
    );
    assert_eq!(fs::read_dir(bench.repository()).unwrap().count(), 2);
}

/// Starts a subagent, or gives more work to one from before.
fn subagent(title: &str, task: &str, session: Option<&str>) -> Reply {
    let mut arguments = json!({"agent": "general", "description": title, "prompt": task});
    if let Some(session) = session {
        arguments["sessionID"] = json!(session);
    }
    Reply::Tool {
        name: "subagent".into(),
        arguments,
    }
}

fn text(text: &str) -> Reply {
    Reply::Text(text.into())
}

fn after(milliseconds: u64, reply: Reply) -> Reply {
    Reply::After(Duration::from_millis(milliseconds), Box::new(reply))
}

/// The three mistakes of `docs/experiments/0026-what-opencode-says-about-subagents.md`.
#[test]
fn opencodes_subagents_work_after_the_turn_and_speak_for_themselves() {
    let Some(opencode) = OpenCode::new([
        subagent("Write it", "WRITER: write the answer", None),
        text("It is on its way."),
        after(1500, text("The answer is there.")),
        subagent("Look at it", "LOOKER: look at the answer", None),
        after(700, text("I wait.")),
        after(300, text("It is too short.\n\nOutcome: changes")),
    ]) else {
        return;
    };
    let writer = [shell("sleep 1; echo right > answer"), text("Written.")];
    opencode.model.answer("WRITER", writer);
    let looker = [text("Outcome: approved")];
    opencode.model.answer("LOOKER", looker);
    let factory = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: stopped } }
  review: { worker: reviewer, next: { approved: done, changes: stopped } }
";
    let line = Line::new(factory, json!([]), json!([]));
    let report = opencode.run(&line);

    let stages = ["build passed", "review changes"];
    assert_eq!(path(&report), stages, "{report:#}");
    let visit = |number: usize| &report["visits"][number];
    assert_eq!(visit(0)["said"], json!(["The answer is there."]));
    let said = "It is too short.\n\nOutcome: changes";
    assert_eq!(visit(1)["said"], json!([said]));
    assert_eq!(report["usage"]["incomplete"], true);

    let agent = &visit(0)["agents"][0];
    assert_eq!(agent["title"], "Write it");
    assert_eq!(agent["state"], "done");
    assert_eq!(report["unknown"], json!([]));
    let settled = line.bench.events_of("agents.settled");
    assert_eq!(settled.len(), 2);
    for one in settled {
        assert_eq!(one["by"], "engine");
    }
}

#[test]
fn opencodes_subagents_start_others_ask_and_fail() {
    let Some(opencode) = OpenCode::new([
        subagent("Outer", "OUTER: split it", None),
        subagent("Fails", "FAILS: do it", None),
        text("I started two."),
        text("One is done."),
        text("Two are done."),
        text("All are done."),
        text("Really."),
    ]) else {
        return;
    };
    let outside = opencode.bench.repository().join("greeting.txt");
    let write = Reply::Tool {
        name: "write".into(),
        arguments: json!({"path": outside, "content": "changed"}),
    };
    let model = &opencode.model;
    let outer = [
        subagent("Inner", "INNER: do a part", None),
        text("I wait for it."),
        after(300, text("The inner one is done.")),
    ];
    model.answer("OUTER", outer);
    model.answer("INNER", [shell("sleep 1; echo right > answer"), write]);
    model.answer("FAILS", [shell("sleep 0.2")]);
    let line = Line::new(BUILD_ONLY, json!([]), json!([]));
    let report = opencode.run(&line);

    assert_eq!(path(&report), ["build passed"], "{report:#}");
    let agents = report["visits"][0]["agents"].as_array().unwrap();
    let find = |title: &str| agents.iter().find(|agent| agent["title"] == title).unwrap();
    assert_eq!(find("Outer")["state"], "done", "{report:#}");
    assert_eq!(find("Fails")["state"], "failed");
    // The runner said no to its request, like it does for the main agent.
    let inner = find("Inner");
    assert_eq!(inner["state"], "stopped");
    assert_eq!(inner["parent"], find("Outer")["id"]);
    assert_eq!(line.bench.events_of("permission.answering").len(), 1);
    assert_eq!(fs::read_to_string(outside).unwrap(), "hello\n");
}

/// OpenCode says nothing about a subagent from before the session was loaded.
#[test]
fn opencodes_earlier_subagent_is_waited_for_in_a_loaded_session() {
    let Some(opencode) = OpenCode::new([
        subagent("Write it", "WRITER: write the answer", None),
        text("Started."),
        text("Done."),
    ]) else {
        return;
    };
    let writer = [
        shell("echo wrong > answer"),
        text("Written."),
        shell("sleep 1.5; echo right > answer"),
        text("Written again."),
    ];
    opencode.model.answer("WRITER", writer);
    let checks = json!([{"name": "test", "command": "grep right answer", "timeout_seconds": 5}]);
    let report = opencode.bench.start(&opencode.stage(checks));
    assert_eq!(report["outcome"], "failed", "{report:#}");

    let updates = opencode.bench.events_of("engine.notified");
    let mut ids = updates.iter();
    let id = ids.find_map(|event| event["params"]["childSessionId"].as_str());
    let again = subagent("Write it again", "It has to say right", id);
    opencode.model.push(again);
    opencode.model.push(text("I asked it again."));
    opencode.model.push(after(500, text("Now it is right.")));
    let report = opencode.bench.resume(&["--message", "The check failed"]);
    assert_eq!(report["outcome"], "passed", "{report:#}");
    // Its end was never told.
    assert_eq!(report["unknown"], json!(["agent: Write it again"]));
}

#[test]
fn ten_messages_with_an_idle_end_between_each_are_one_session_of_opencode() {
    let script = (1..=10).map(|number| text(&format!("Answer {number}.")));
    let Some(opencode) = OpenCode::new(script) else {
        return;
    };
    let chat = opencode.talk();
    for number in 1..=10 {
        chat.say(&format!("Question {number}?"));
        let report = chat.work();
        assert_eq!(report["state"], "ready", "{report:#}");
    }
    let requests = opencode.model.requests();
    assert_eq!(requests.len(), 10);
    let messages = requests[9]["messages"].to_string();
    for number in 1..=9 {
        let question = format!("Question {number}?");
        assert_eq!(messages.matches(&question).count(), 1, "{messages}");
        assert!(messages.contains(&format!("Answer {number}.")));
    }
    let report = chat.look();
    assert_eq!((report.turn, report.model.as_deref()), (10, Some("mock/m")));
    assert_eq!(chat.bench.events_of("engine.idle").len(), 10);
    assert_eq!(chat.bench.events_of("session.creating").len(), 1);
}

#[test]
fn opencode_deletes_the_session_of_a_deleted_conversation() {
    let Some(opencode) = OpenCode::new([text("Answer."), text("Another.")]) else {
        return;
    };
    let chat = opencode.talk();
    chat.say("Question?");
    assert_eq!(chat.work()["state"], "ready");
    chat.try_say(What::Delete {}).unwrap();
    chat.work();
    let deleted = chat.bench.events_of("session.deleted");
    assert_eq!(
        deleted.len(),
        1,
        "{:#?}",
        chat.bench.events_of("session.kept")
    );
    let engine = flab_runner::talk::forgetting(&chat.dir()).unwrap();
    assert_eq!(engine, Default::default());
}

/// A model for a conversation in which a subagent ends after the turn, and OpenCode then says so by
/// itself with `own`.
fn goes_on_by_itself(own: Reply) -> Option<OpenCode> {
    let opencode = OpenCode::new([
        subagent("Look", "LOOKER: look", None),
        text("I wait."),
        own,
        text("Here is your answer."),
    ])?;
    let looker = [after(300, text("Looked."))];
    opencode.model.answer("LOOKER", looker);
    Some(opencode)
}

#[test]
fn opencodes_own_words_arrive_when_nothing_comes_in_between() {
    let own = after(1500, text("The looker is done."));
    let Some(opencode) = goes_on_by_itself(own) else {
        return;
    };
    let chat = opencode.talk();
    chat.say("Start one");
    let report = chat.work();
    assert_eq!(report["state"], "ready", "{report:#}");
    let words = chat.words().concat();
    assert!(words.ends_with("The looker is done."), "{words}");
}

/// OpenCode can say that nothing works while its last words are still on their way, and it drops
/// those when a message comes. So only what it wrote to Flab has to be there. See
/// `docs/experiments/0141-words-of-opencode-that-a-message-cuts-off.md`.
#[test]
fn a_message_waits_while_opencode_goes_on_by_itself_and_nothing_that_arrived_is_lost() {
    let gate = Gate::default();
    let own = Reply::Held("The looker is done.".into(), gate.clone());
    let Some(opencode) = goes_on_by_itself(own) else {
        return;
    };
    let (chat, from_opencode) = opencode.talk_overheard();
    chat.say("Start one");
    let runner = chat.runner("0.1");
    wait_until("the first of its own words", || {
        chat.dir().join("events.jsonl").exists() && chat.words().concat().ends_with("The ")
    });
    chat.say("Another question");
    // The model still holds the rest, so OpenCode works. Flab asks it five times a second.
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(chat.look().waiting.len(), 1);
    assert_eq!(chat.bench.events_of("message.sending").len(), 1);
    gate.open();
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    assert_eq!(report["waiting"], json!([]));

    // Flab keeps all that OpenCode wrote, in its order.
    let written = fs::read_to_string(from_opencode).unwrap();
    let written: Vec<Value> = written
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let words = chat.words();
    assert_eq!(words, words_in(&written));
    // Its own words come before the answer, as far as it wrote them, and the answer is whole. The
    // record may have the new message above them.
    let words = words.concat();
    let own = &words[words.find("The ").unwrap()..];
    let own = own.strip_suffix("Here is your answer.");
    assert!(
        own.is_some_and(|own| "The looker is done.".starts_with(own)),
        "{words}"
    );
}

#[test]
fn stop_also_stops_opencodes_subagents_and_the_session_goes_on() {
    let Some(opencode) = OpenCode::new([
        subagent("Write", "WRITER: write", None),
        text("It works."),
        text("Yes, still here."),
    ]) else {
        return;
    };
    let writer = [shell("sleep 3; echo late > late.txt"), text("Written.")];
    opencode.model.answer("WRITER", writer);
    let chat = opencode.talk();
    chat.say("Start one");
    let runner = chat.runner("0.1");
    chat.wait_for_event("agents.waiting", 1);
    wait_until("the command", || {
        let agents = chat.look().agents;
        agents.get(1).is_some_and(|agent| agent.doing.is_some())
    });
    chat.stop();
    chat.wait_for(State::Ready);
    report(runner);
    let stopped = serde_json::to_value(chat.look()).unwrap();
    assert_eq!(stopped["agents"][1]["state"], "unknown", "{stopped:#}");

    chat.say("Are you there?");
    let after = chat.work();
    assert_eq!(after["state"], "ready", "{after:#}");
    let last = opencode.model.requests().pop().unwrap().to_string();
    assert!(last.contains("Start one") && last.contains("Are you there?"));
    std::thread::sleep(Duration::from_secs(3));
    assert!(!chat.dir().join("files/late.txt").exists());
}

#[test]
fn opencode_may_do_the_same_again_in_a_conversation_and_nothing_else() {
    let write = |text: &str| Reply::Tool {
        name: "write".into(),
        arguments: json!({"path": "a.txt", "content": text}),
    };
    let Some(opencode) = OpenCode::new([
        shell("echo one >> ran.txt"),
        shell("echo one >> ran.txt"),
        write("one"),
        write("two"),
        text("Done."),
        shell("echo one >> ran.txt"),
        shell("echo two >> ran.txt"),
        text("Never said."),
    ]) else {
        return;
    };
    opencode.ask_before(&json!({"shell": "ask", "edit": "ask"}));
    let chat = opencode.talk();
    chat.say("Run it");
    let runner = chat.runner("0.1");
    let open = |id: &str| {
        wait_until(id, || chat.look().open.iter().any(|one| one.id == id));
        chat.look().open.remove(0)
    };
    assert_eq!(open("r1").covers, Some(Covers::Command));
    chat.answer("r1", Choice::Conversation).unwrap();
    assert_eq!(open("r3").covers, Some(Covers::Changes));
    chat.answer("r3", Choice::Conversation).unwrap();
    assert_eq!(report(runner)["state"], "ready");
    assert_eq!(fs::read(chat.dir().join("files/a.txt")).unwrap(), b"two");

    // Another process of OpenCode, which knows nothing of what was allowed.
    chat.say("Again");
    let runner = chat.runner("0.1");
    let other = open("r6");
    let input = &other.request["toolCall"]["rawInput"];
    assert_eq!(input["command"], "echo two >> ran.txt");
    chat.answer("r6", Choice::No).unwrap();
    let report = report(runner);
    assert_eq!(report["state"], "ready", "{report:#}");
    let ran = fs::read_to_string(chat.dir().join("files/ran.txt")).unwrap();
    assert_eq!(ran, "one\none\none\n");
    let reasons = chat.bench.events_of("turn.ended").into_iter();
    let reasons: Vec<_> = reasons.map(|event| event["stop_reason"].clone()).collect();
    assert_eq!(reasons, ["end_turn", "cancelled"]);
}

#[test]
fn opencodes_question_is_a_form() {
    let options =
        json!([{"label": "Up", "description": "x"}, {"label": "Down", "description": "y"}]);
    let questions = json!([{"question": "Which way?", "header": "Way", "options": options}]);
    let question = || Reply::Tool {
        name: "question".into(),
        arguments: json!({"questions": questions}),
    };
    let Some(opencode) = OpenCode::new([question(), text("Up it is."), question()]) else {
        return;
    };
    let chat = opencode.talk();
    chat.say("Ask me");
    let runner = chat.runner("0.1");
    let open = |id: &str| {
        wait_until(id, || chat.look().open.iter().any(|one| one.id == id));
        chat.look().open.remove(0)
    };
    let form = open("r1");
    assert!(!form.only_skip, "{form:?}");
    let choices = &form.request["requestedSchema"]["properties"]["q0"]["oneOf"];
    let fill = |request: &str, values: Option<Value>| {
        let values = values.map(|values| values.as_object().unwrap().clone());
        let request = request.to_owned();
        chat.try_say(What::Form { request, values }).unwrap();
    };
    fill("r1", Some(json!({"q0": choices[0]["const"]})));
    chat.say("Once more");
    open("r2");
    let asked = opencode.model.requests()[1]["messages"].to_string();
    assert!(asked.contains("Up"), "{asked}");
    fill("r2", None);
    report(runner);
    let ended = chat.bench.events_of("turn.ended");
    // Skipping ends the turn.
    assert_eq!(ended[1]["stop_reason"], "cancelled");
}

/// A rule that asks can't be told from one of OpenCode's own. What a rule forbids is never asked.
#[test]
fn opencode_has_flabs_full_access_and_its_own_no_still_wins() {
    let question = Reply::Tool {
        name: "question".into(),
        arguments: json!({"questions": [{"question": "Which way?", "header": "Way",
            "options": [{"label": "Up", "description": "x"}]}]}),
    };
    let read = Reply::Tool {
        name: "read".into(),
        arguments: json!({"path": ".env"}),
    };
    let Some(opencode) = OpenCode::new([
        shell("touch asked.txt"),
        shell("rm asked.txt"),
        read,
        question,
        shell("touch planned.txt"),
        text("Done."),
    ]) else {
        return;
    };
    let rules = json!({"shell": {"touch *": "ask", "rm *": "deny"}});
    opencode.ask_before(&rules);
    let chat = opencode.talk();
    let files = chat.dir().join("files");
    fs::create_dir_all(&files).unwrap();
    fs::write(files.join(".env"), "KEY=x").unwrap();
    let choose = |mode: &str| {
        let mode = mode.to_owned();
        chat.try_say(What::Mode { mode }).unwrap();
    };
    let open = |id: &str| {
        wait_until(id, || chat.look().open.iter().any(|one| one.id == id));
        chat.look().open.remove(0)
    };
    choose(FULL_ACCESS);
    chat.say("Run it");
    let runner = chat.runner("0.1");
    // The first one that a person sees is the agent's question.
    assert_eq!(open("r1").kind, Kind::Form);
    assert!(files.join("asked.txt").exists());
    let allowed = chat.bench.events_of("permission.allowed");
    let allowed: Vec<_> = allowed.iter().map(|one| &one["option"]).collect();
    assert_eq!(allowed, ["once", "once"]);
    choose("plan");
    let request = "r1".to_owned();
    chat.try_say(What::Form {
        request,
        values: None,
    })
    .unwrap();
    chat.say("Plan it");
    open("r2");
    assert_eq!(chat.look().mode.unwrap().mode, "plan");
    chat.answer("r2", Choice::No).unwrap();
    report(runner);
    assert!(!files.join("planned.txt").exists());
}
