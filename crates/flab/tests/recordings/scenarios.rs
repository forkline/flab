//! What is recorded with each engine: what a person does, and what the scripted model answers.

use std::fs;
use std::path::Path;

use flab_fake_model::{RETRY_AFTER, Reply};
use flab_runner::talk::{Choice, State, What};
use jiff::Timestamp;
use serde_json::{Map, Value, json};

use crate::bench::{Chat, Harness, Running};

/// What the person does when a turn asks them.
type Answer = fn(&Chat) -> Result<(), String>;

pub struct Scenario {
    pub name: &'static str,
    /// The engine is signed in as somebody whose limit it names.
    pub limited: bool,
    /// The answers of the model, in a folder of the test. Only a real engine asks for them.
    pub replies: fn(&Harness, &Path) -> Vec<Reply>,
    pub play: fn(&Chat) -> Result<(), String>,
}

pub const ALL: [Scenario; 2] = [
    Scenario {
        name: "day",
        limited: false,
        replies: day_replies,
        play: day,
    },
    Scenario {
        name: "limit",
        limited: true,
        replies: |_, _| {
            let reset = Timestamp::now().as_second() + RETRY_AFTER.cast_signed();
            vec![Reply::Limit(reset.cast_unsigned()); 20]
        },
        play: limit,
    },
];

/// A red square of 16 pixels.
const SQUARE: &[u8] =
    b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x10\x00\x00\x00\x10\
    \x08\x02\x00\x00\x00\x90\x91\x68\x36\x00\x00\x00\x16IDAT\x78\xda\x63\x38\xa0\xa0\x40\x12\x62\
    \x18\xd5\x30\xaa\x61\xf8\x6a\x00\x00\xba\x08\x00\x10\xc5\xbb\x6c\x24\x00\x00\x00\x00IEND\xae\
    \x42\x60\x82";

fn text(text: &str) -> Reply {
    Reply::Text(text.into())
}

/// The model reads a file with the tool of this engine, and asks a question with it.
fn tools(harness: &Harness, file: &Path) -> (Reply, Reply) {
    let options = json!([
        {"label": "Red", "description": "The warm one"},
        {"label": "Blue", "description": "The calm one"},
    ]);
    let question = json!({"question": "Which color?", "header": "Color", "options": options});
    let file = file.display().to_string();
    if harness.id == Some("claude") {
        let read = Reply::Tool {
            name: "Read".into(),
            arguments: json!({"file_path": file}),
        };
        let mut question = question;
        question["multiSelect"] = false.into();
        let ask = Reply::Tool {
            name: "AskUserQuestion".into(),
            arguments: json!({"questions": [question]}),
        };
        (read, ask)
    } else {
        let read = Reply::Tool {
            name: "read".into(),
            arguments: json!({"path": file}),
        };
        let ask = Reply::Tool {
            name: "question".into(),
            arguments: json!({"questions": [question]}),
        };
        (read, ask)
    }
}

fn day_replies(harness: &Harness, root: &Path) -> Vec<Reply> {
    let file = root.join("data/conversations/c1/files/hello.txt");
    let (read, question) = tools(harness, &file);
    let list = |first, second| (harness.tasks)(&[("Read it", first), ("Write it", second)]);
    vec![
        read,
        text("The file says hello."),
        (harness.shell)("echo made > made.txt"),
        text("I made the file."),
        question,
        text("Then it is red."),
        list("in_progress", "pending"),
        list("completed", "in_progress"),
        text("The list is on its way."),
        text("A red square."),
        (harness.shell)("echo free > free.txt"),
        text("I didn't have to ask."),
        // OpenCode takes a summary only with a heading of the form that it asks for, and Claude
        // Code asks again if there is no `<summary>` around it.
        text("<summary>\n## Objective\n- A file was read, and two were made.\n</summary>"),
        (harness.shell)("sleep 30"),
    ]
}

/// Sends this, with a runner that works, and does what the turn asks of the person.
fn turn(
    chat: &Chat,
    runner: &mut Running,
    message: &str,
    answer: Option<Answer>,
) -> Result<(), String> {
    chat.message(message)?;
    if let Some(answer) = answer {
        chat.wait(runner, "a question to the person", || {
            Ok(chat.look()?.state == State::Asking)
        })?;
        answer(chat)?;
    }
    chat.turn(runner)
}

fn open(chat: &Chat) -> Result<(String, Value), String> {
    let open = chat.look()?.open.into_iter().next();
    let open = open.ok_or("nothing is open")?;
    Ok((open.id, open.request))
}

fn allow(chat: &Chat) -> Result<(), String> {
    let (request, _) = open(chat)?;
    let answer = Choice::Once;
    chat.say(What::Answer { request, answer })
}

/// The first choice of the first field.
fn choose(chat: &Chat) -> Result<(), String> {
    let (request, asked) = open(chat)?;
    let fields = asked["requestedSchema"]["properties"].as_object();
    let (name, field) = fields.and_then(|all| all.iter().next()).ok_or("no field")?;
    let choice = field["oneOf"][0]["const"]
        .as_str()
        .or_else(|| field["enum"][0].as_str())
        .ok_or_else(|| format!("no choice in {field}"))?;
    let values = Map::from_iter([(name.clone(), choice.into())]);
    let values = Some(values);
    chat.say(What::Form { request, values })
}

/// The folder in which the engine works, with a file to read. Its project asks OpenCode for no list
/// of tasks, and Flab's switch wins over that.
fn work_in(chat: &Chat) -> Result<(), String> {
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(chat.files())?;
        fs::write(chat.files().join("hello.txt"), "hello from a file\n")?;
        let settings = json!({"experimental": {"todo": false}});
        fs::write(chat.files().join("opencode.json"), settings.to_string())
    };
    write().map_err(|error| error.to_string())
}

fn day(chat: &Chat) -> Result<(), String> {
    work_in(chat)?;
    let mut runner = chat.runner()?;
    turn(chat, &mut runner, "What does hello.txt say?", None)?;
    // It can come after the turn has ended, so it is waited for and not compared at the end.
    chat.wait(&mut runner, "the context to be said", || {
        let context = chat.look()?.usage.context;
        Ok(context.is_some_and(|context| context.used > 0))
    })?;
    turn(chat, &mut runner, "Make a file.", Some(allow))?;
    turn(chat, &mut runner, "Ask me which color.", Some(choose))?;
    turn(chat, &mut runner, "Keep a list of what you do.", None)?;
    if chat.look()?.tasks.is_empty() {
        return Err("there is no list of tasks".into());
    }
    chat.picture("What is this?", "square.png", SQUARE)?;
    chat.turn(&mut runner)?;
    let (model, mode) = chat.others();
    let model = Some(model.to_owned());
    chat.say(What::Model { model })?;
    chat.say(What::Mode {
        mode: mode.to_owned(),
    })?;
    turn(chat, &mut runner, "Make another file.", None)?;
    turn(chat, &mut runner, "/compact", None)?;
    let summarized = chat.events("engine.notified").iter().any(|event| {
        let update = &event["params"]["update"];
        update["sessionUpdate"] == "compaction_update" && update["status"] == "completed"
    });
    if !summarized {
        return Err("nothing was said of a summary".into());
    }
    chat.message("Wait a while.")?;
    chat.wait(&mut runner, "the command to run", || {
        Ok(chat.record().contains("sleep 30"))
    })?;
    let number = chat.look()?.turn;
    chat.say(What::Stop { turn: number })?;
    chat.wait(&mut runner, "the turn to stop", || {
        let ended = chat.events("turn.ended").len();
        Ok(ended == number as usize && chat.look()?.state == State::Ready)
    })
}

fn limit(chat: &Chat) -> Result<(), String> {
    chat.message("Say hello.")?;
    let mut runner = chat.runner()?;
    chat.wait(&mut runner, "the turn to fail", || {
        Ok(!chat.events("turn.ended").is_empty() && chat.look()?.state == State::Ready)
    })
}
