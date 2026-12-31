//! One check for each operation that a description can speak of, and what is said about a harness
//! that doesn't keep to its description. No check knows an engine by name.

use std::cell::OnceCell;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use flab_fake_model::Reply;
use flab_runner::Description;
use flab_runner::harness::{
    CHOOSE_MODE, CHOOSE_MODEL, CONTINUE_SESSION, DELETE_SESSION, Holder, SAY_IF_WORKING,
    SHOW_AGENTS,
};
use flab_runner::talk::{Choice, State, What};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::bench::{Chat, Harness, StartMode, folder, until};

/// Gets what the description says: it can, or it can't for this reason.
type Check = fn(&Case, Result<(), &str>) -> Result<(), String>;

/// By the names that the descriptions use. An operation of a description without a line here fails.
const CHECKS: [(&str, Check); 6] = [
    (CONTINUE_SESSION, continue_session),
    (DELETE_SESSION, delete_session),
    (SAY_IF_WORKING, say_if_working),
    (SHOW_AGENTS, show_agents),
    (CHOOSE_MODEL, choose_model),
    (CHOOSE_MODE, choose_mode),
];

/// More modes than an engine of the tests has.
const MOST_MODES: usize = 20;

struct Case<'a> {
    harness: &'a Harness,
    /// One turn with a subagent, which two checks look at.
    delegated: OnceCell<Result<Delegated, String>>,
}

/// One line for each thing that isn't as described. `engine` is its name and version.
pub fn verdict(harness: &Harness, engine: &str, description: &Description) -> Vec<String> {
    let case = Case {
        harness,
        delegated: OnceCell::new(),
    };
    let mut lines = Vec::new();
    let mut say = |operation: &str, what: String| {
        lines.push(format!("{engine} · {operation} · {what}"));
    };
    for (operation, _) in CHECKS {
        if !description.operations.contains_key(operation) {
            say(
                operation,
                "the description doesn't say whether it can".into(),
            );
        }
    }
    for operation in description.operations.keys() {
        let can = description.require(operation);
        let said = match can {
            Ok(()) => "promised".to_owned(),
            Err(reason) => format!("denied (“{reason}”)"),
        };
        let Some((_, check)) = CHECKS.iter().find(|(name, _)| name == operation) else {
            let add = "there is no check for it. Add one to CHECKS in \
                       crates/flab/tests/harnesses/checks.rs";
            say(operation, format!("{said}, but: {add}"));
            continue;
        };
        let denies = harness.denies.contains(&operation.as_str());
        if can.is_err() != denies {
            let known = if denies { "denied" } else { "promised" };
            let what = format!(
                "{said}, but the tests know it as {known}. If that is right now, change `denies` \
                 of this harness"
            );
            say(operation, what);
        }
        if let Err(what) = attempt(|| check(&case, can)) {
            say(operation, format!("{said}, but: {what}"));
        }
    }
    if description.mode_holder == Holder::Engine
        && let Err(what) = attempt(|| holds_the_mode(&case))
    {
        let operation = "holds the permission mode";
        say(operation, format!("promised, but: {what}"));
    }
    lines
}

/// A panic is a line too, and all of it one line.
pub fn attempt(check: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let done = catch_unwind(AssertUnwindSafe(check)).unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        Err(format!("the test panicked: {}", text.unwrap_or("no words")))
    });
    done.map_err(|what| what.replace('\n', " "))
}

fn require(holds: bool, what: impl Into<String>) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what.into()) }
}

fn text(text: &str) -> Reply {
    Reply::Text(text.into())
}

/// The last line of this kind in the record, or nothing.
fn last(chat: &Chat, kind: &str) -> Value {
    chat.events(kind).pop().unwrap_or_default()
}

/// A message that Flab holds back, with the reason of the description, after it asked nothing.
fn refused(chat: &Chat, reason: &str, asked: &str) -> Result<(), String> {
    let _runner = chat.runner()?;
    until("Flab to refuse", || {
        Ok(!chat.events("messages.held").is_empty())
    })?;
    require(
        chat.events(asked).is_empty(),
        "Flab asked the engine for it anyway",
    )?;
    let held = last(chat, "messages.held")["reason"].to_string();
    require(held.contains(reason), format!("Flab said {held} instead"))
}

/// A second message, after the engine was started anew, reaches the model with the first one.
fn continue_session(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let chat = Chat::new(case.harness, [text("Noted."), text("It was ZEBRA-41.")])?;
    chat.work("Remember the word ZEBRA-41.")?;
    chat.message("Which word was it?")?;
    let mut runner = chat.runner()?;
    match can {
        Ok(()) => {
            chat.turn(&mut runner)?;
            let loaded = chat.events("session.loading").len();
            require(loaded == 1, "the session wasn't loaded again")?;
            let request = chat.model().requests().pop().unwrap_or_default();
            let history = request["messages"].to_string();
            require(
                history.contains("Remember the word ZEBRA-41."),
                "the second message reached the model without the first one",
            )
        }
        Err(reason) => {
            until("Flab to refuse", || {
                Ok(!chat.events("session.lost").is_empty())
            })?;
            require(
                chat.events("session.loading").is_empty(),
                "Flab asked the engine for it anyway",
            )?;
            let lost = last(&chat, "session.lost")["reason"].to_string();
            require(lost.contains(reason), format!("Flab said {lost} instead"))
        }
    }
}

/// After the conversation is deleted, the engine doesn't have its session any more.
fn delete_session(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let chat = Chat::new(case.harness, [text("Noted.")])?;
    chat.message("Hello.")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let session = last(&chat, "session.opened")["session"].clone();
    let session = session.as_str().ok_or("no session was opened")?;
    // Or a refusal to load it afterwards would say nothing.
    if can.is_ok() {
        require(
            chat.engine_loads(session)?,
            "the engine doesn't load the session even before it is deleted",
        )?;
    }
    chat.say(What::Delete {})?;
    runner.exit()?;
    let kept = chat.events("session.kept").pop();
    let kept = kept.map(|one| one["reason"].as_str().unwrap_or_default().to_owned());
    match can {
        Ok(()) => {
            if let Some(reason) = kept {
                return Err(format!("the engine answered “{reason}”"));
            }
            let deleted = last(&chat, "session.deleted")["session"] == session;
            require(deleted, "the record doesn't say that it was deleted")?;
            require(
                !chat.engine_loads(session)?,
                "the engine still loads the session after deleting it",
            )
        }
        Err(reason) => {
            require(
                chat.events("session.deleting").is_empty(),
                "Flab asked the engine for it anyway",
            )?;
            require(
                kept.as_deref() == Some(reason),
                format!("Flab said {kept:?} instead"),
            )
        }
    }
}

/// What the record says of a turn in which the model started a subagent.
struct Delegated {
    /// For each wait for agents, whether the engine couldn't be asked.
    unasked: Vec<bool>,
    settled_by: Vec<String>,
    /// Title and state of the agents below the main one.
    below: Vec<(String, String)>,
}

const TITLE: &str = "Look around";

fn delegated<'a>(case: &'a Case) -> Result<&'a Delegated, String> {
    let turn = || {
        let start = (case.harness.subagent)(TITLE, "LOOKER: look around");
        // How often the main agent is asked differs, so there are answers to spare.
        let main = [
            start,
            text("I started one."),
            text("It is done."),
            text("All done."),
        ];
        let chat = Chat::new(case.harness, main)?;
        // Long enough for the main agent to end its turn first, where it doesn't wait for it.
        let looked = Reply::After(Duration::from_millis(700), Box::new(text("Looked.")));
        chat.model().answer("LOOKER", [looked]);
        chat.message("Let one agent look.")?;
        let mut runner = chat.runner()?;
        chat.turn(&mut runner)?;
        // The turn can read as over for a moment before the wait for agents is written down.
        until("the agents to be done", || {
            let report = chat.look()?;
            let below = report.agents.iter().skip(1);
            let works = below.clone().any(|one| one.ended.is_none());
            let waits = chat.events("agents.waiting").len();
            let settled = chat.events("agents.settled").len();
            let is_over = report.state == State::Ready && !works && waits == settled;
            Ok(is_over && (below.count() == 0 || waits > 0))
        })?;
        let below = chat.look()?.agents.into_iter().skip(1);
        let below = below.map(|one| {
            let state = serde_json::to_value(one.state).unwrap_or_default();
            let state = state.as_str().unwrap_or_default().to_owned();
            (one.title.unwrap_or_default(), state)
        });
        let waiting = chat.events("agents.waiting").into_iter();
        let settled = chat.events("agents.settled").into_iter();
        Ok(Delegated {
            unasked: waiting.map(|one| one["unasked"] == true).collect(),
            settled_by: settled
                .map(|one| one["by"].as_str().unwrap_or_default().to_owned())
                .collect(),
            below: below.collect(),
        })
    };
    let done = case.delegated.get_or_init(turn);
    done.as_ref().map_err(Clone::clone)
}

/// The runner asks the engine whether it still works, and goes by the answer.
fn say_if_working(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let seen = delegated(case)?;
    match can {
        Ok(()) => {
            require(
                !seen.unasked.is_empty(),
                "there was never anything to ask about",
            )?;
            require(
                !seen.unasked.contains(&true),
                "it couldn't be asked whether it works",
            )?;
            let by_engine = seen.settled_by.iter().all(|by| by == "engine");
            require(
                by_engine,
                "Flab had to go by silence to know that it was done",
            )
        }
        Err(_) => require(
            !seen.unasked.contains(&false),
            "Flab asked the engine for it anyway",
        ),
    }
}

/// The subagent is on the map, and done.
fn show_agents(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let below = &delegated(case)?.below;
    match can {
        Ok(()) => require(
            *below == [(TITLE.to_owned(), "done".to_owned())],
            format!("below the main agent the record has {below:?}"),
        ),
        Err(_) => require(
            below.is_empty(),
            format!("below the main agent the record has {below:?}"),
        ),
    }
}

/// The model that was chosen is the one that the engine asks.
fn choose_model(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let (choose, asked) = case.harness.other_model;
    let chat = Chat::new(case.harness, [text("Hello.")])?;
    let model = Some(choose.to_owned());
    chat.say(What::Model { model })?;
    match can {
        Ok(()) => {
            chat.work("Say hello.")?;
            let request = chat.model().requests().pop().unwrap_or_default();
            let got = request["model"].as_str().unwrap_or_default();
            require(
                got.contains(asked),
                format!("with “{choose}” chosen, the model “{got}” was asked"),
            )
        }
        Err(reason) => {
            chat.message("Say hello.")?;
            refused(&chat, reason, "model.setting")
        }
    }
}

/// The engine takes every mode that it offers, and changes a file without a question in the one that
/// allows it.
fn choose_mode(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    works_in_the_free_mode(case, can)?;
    if can.is_err() {
        return Ok(());
    }
    let only = case.harness.only_from_the_start.as_ref();
    let offered = takes_every_mode(case, folder(), only.map(|only| only.mode))?;
    let Some(StartMode { mode, begin }) = only else {
        return Ok(());
    };
    let is_there = |offered: &[String]| offered.iter().any(|one| one == *mode);
    require(
        !is_there(&offered),
        format!("“{mode}” is offered to a session that didn't begin in it"),
    )?;
    let dir = folder();
    begin(dir.path());
    let offered = takes_every_mode(case, dir, None)?;
    require(
        is_there(&offered),
        format!("“{mode}” isn't offered to a session that began in it"),
    )
}

/// Chooses each mode that a session in this folder offers, one after the other, and at last the
/// first one again. Then `not_taken`, which has to hold the message. Returns those that it offered.
fn takes_every_mode(
    case: &Case,
    dir: TempDir,
    not_taken: Option<&str>,
) -> Result<Vec<String>, String> {
    let answers = std::iter::repeat_with(|| text("Hello."));
    let chat = Chat::in_folder(case.harness, dir, answers.take(MOST_MODES + 3))?;
    chat.message("Say hello.")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let set = last(&chat, "mode.set");
    let first = set["mode"].as_str().unwrap_or_default().to_owned();
    let offered = set["modes"].as_array().into_iter().flatten();
    let offered = offered.filter_map(|one| one["mode"].as_str());
    let offered: Vec<String> = offered.map(str::to_owned).collect();
    require(
        (1..=MOST_MODES).contains(&offered.len()),
        format!("it offers the modes {offered:?}"),
    )?;
    let others = offered.iter().filter(|one| **one != first);
    for mode in others.chain([&first]) {
        chat.say(What::Mode { mode: mode.clone() })?;
        chat.message("Say hello.")?;
        let taken = chat.turn(&mut runner);
        taken.map_err(|why| format!("in the mode “{mode}”, which it offers: {why}"))?;
        let now = last(&chat, "mode.set")["mode"].clone();
        require(
            now == json!(mode),
            format!("with “{mode}” chosen, the mode is {now}"),
        )?;
    }
    if let Some(mode) = not_taken {
        let mode = mode.to_owned();
        let sent = chat.events("message.sending").len();
        chat.say(What::Mode { mode: mode.clone() })?;
        chat.message("Say hello.")?;
        until("the message to be held", || {
            let sent_now = chat.events("message.sending").len();
            Ok(sent_now > sent || !chat.events("messages.held").is_empty())
        })?;
        require(
            chat.events("message.sending").len() == sent,
            format!("“{mode}” isn't offered, and a message went out with it chosen"),
        )?;
        let now = last(&chat, "mode.set")["mode"].clone();
        require(now == json!(first), format!("the mode is {now} by then"))?;
    }
    Ok(offered)
}

/// In the mode that was chosen, which asks nothing, a change is made without a question. That it
/// asks otherwise is [`holds_the_mode`].
fn works_in_the_free_mode(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let mode = case.harness.free_mode.to_owned();
    let write = (case.harness.shell)("echo free > chosen.txt");
    let chat = Chat::new(case.harness, [write, text("Done.")])?;
    chat.say(What::Mode { mode: mode.clone() })?;
    chat.message("Write the file.")?;
    match can {
        Ok(()) => {
            let mut runner = chat.runner()?;
            chat.wait(&mut runner, "the change or a question", || {
                let asks = !chat.events("permission.waiting").is_empty();
                Ok(asks || !chat.events("turn.ended").is_empty())
            })?;
            require(
                chat.events("permission.waiting").is_empty(),
                format!("in the mode “{mode}” it still asked"),
            )?;
            chat.turn(&mut runner)?;
            require(
                chat.files().join("chosen.txt").exists(),
                format!("in the mode “{mode}” nothing was written"),
            )?;
            let now = last(&chat, "mode.set")["mode"].clone();
            require(now == json!(mode), format!("the mode is {now} instead"))
        }
        Err(reason) => refused(&chat, reason, "mode.setting"),
    }
}

/// In a mode that asks, a change waits for a yes, and nothing is written before it.
fn holds_the_mode(case: &Case) -> Result<(), String> {
    let write = (case.harness.shell)("echo asked > held.txt");
    let chat = Chat::new(case.harness, [write, text("Done.")])?;
    chat.message("Write the file.")?;
    let mut runner = chat.runner()?;
    chat.wait(&mut runner, "a question", || {
        let asks = !chat.events("permission.waiting").is_empty();
        Ok(asks || !chat.events("turn.ended").is_empty())
    })?;
    let file = chat.files().join("held.txt");
    let asked = chat.events("permission.waiting").pop();
    let Some(asked) = asked else {
        return Err(match file.exists() {
            true => "it wrote a file without asking".into(),
            false => "the turn ended without a question and without the change".into(),
        });
    };
    require(!file.exists(), "it wrote the file before anybody said yes")?;
    let request = asked["id"].as_str().unwrap_or_default().to_owned();
    let answer = Choice::Once;
    chat.say(What::Answer { request, answer })?;
    chat.turn(&mut runner)?;
    let written = fs::read_to_string(file).unwrap_or_default();
    require(written == "asked\n", "after the yes, nothing was written")
}
