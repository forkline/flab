//! One check for each operation that a description can speak of, and what is said about a harness
//! that doesn't keep to its description. No check knows an engine by name.

use std::cell::OnceCell;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flab_fake_model::{RETRY_AFTER, Reply};
use flab_runner::Description;
use flab_runner::asker::Asker;
use flab_runner::harness::{
    ADD_TO_TURN, CHOOSE_MODE, CHOOSE_MODEL, CONTINUE_SESSION, DELETE_SESSION, GO_ASIDE, GO_BACK,
    Holder, LIST_TASKS, SAY_IF_WORKING, SHOW_AGENTS, STOP_AGENT, TAKE_BACK_ADDED, TAKE_PICTURES,
    TELL_LIMITS, TELL_SUMMARIES,
};
use flab_runner::run::{Agent, AgentState};
use flab_runner::talk::{BeginsIn, Choice, Conversation, State, What};
use jiff::Timestamp;
use serde_json::{Value, json};

use crate::back;
use crate::bench::{Chat, FullAccess, Harness, Running, folder, until};

/// Gets what the description says: it can, or it can't for this reason.
type Check = fn(&Case, Result<(), &str>) -> Result<(), String>;

/// By the names that the descriptions use. An operation of a description without a line here fails.
const CHECKS: [(&str, Check); 15] = [
    (CONTINUE_SESSION, continue_session),
    (DELETE_SESSION, delete_session),
    (SAY_IF_WORKING, say_if_working),
    (SHOW_AGENTS, show_agents),
    (CHOOSE_MODEL, choose_model),
    (CHOOSE_MODE, choose_mode),
    (TAKE_PICTURES, take_pictures),
    (LIST_TASKS, list_tasks),
    (TELL_SUMMARIES, tell_summaries),
    (TELL_LIMITS, tell_limits),
    (ADD_TO_TURN, add_to_turn),
    (TAKE_BACK_ADDED, take_back_added),
    (STOP_AGENT, stop_agent),
    (GO_BACK, |case, can| back::go_back(case.harness, can)),
    (GO_ASIDE, |case, can| back::go_aside(case.harness, can)),
];

/// A red square of 16 pixels, and the same as a request names it.
const SQUARE: &[u8] =
    b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x10\x00\x00\x00\x10\
    \x08\x02\x00\x00\x00\x90\x91\x68\x36\x00\x00\x00\x16IDAT\x78\xda\x63\x38\xa0\xa0\x40\x12\x62\
    \x18\xd5\x30\xaa\x61\xf8\x6a\x00\x00\xba\x08\x00\x10\xc5\xbb\x6c\x24\x00\x00\x00\x00IEND\xae\
    \x42\x60\x82";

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

/// The picture of a message reaches the model as it is, without its name, also later in the
/// conversation, and Flab's record doesn't keep a second copy of it.
fn take_pictures(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let chat = Chat::new(case.harness, [text("A square."), text("Red.")])?;
    chat.picture("What is this?", "holiday-square.png", SQUARE)?;
    if let Err(reason) = can {
        return refused(&chat, reason, "message.sending");
    }
    let data = BASE64.encode(SQUARE);
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    drop(runner);
    chat.message("Which color is it?")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let requests = chat.model().requests();
    require(requests.len() >= 2, "the model wasn't asked twice")?;
    // In the turn of the picture, and in the last one.
    for request in [&requests[0], &requests[requests.len() - 1]] {
        let sent = request["messages"].to_string();
        require(
            sent.contains(&data),
            "the picture didn't reach the model as it was",
        )?;
        require(
            !sent.contains("holiday-square"),
            "its name reached the model",
        )?;
    }
    require(
        !chat.record().contains(&data),
        "the record has the picture again",
    )?;
    refused_with_a_picture(case)
}

/// A model that refuses a conversation with a picture in it: the person gets its words, and what
/// they can do.
fn refused_with_a_picture(case: &Case) -> Result<(), String> {
    let words = "this model does not support image input";
    // An engine tries again, also with other models, before it gives up.
    let chat = Chat::new(case.harness, vec![Reply::Refuse(words.into()); 40])?;
    chat.picture("What is this?", "shot.png", SQUARE)?;
    let mut runner = chat.runner()?;
    chat.wait(&mut runner, "the turn to fail", || {
        Ok(!chat.events("turn.ended").is_empty())
    })?;
    let error = last(&chat, "turn.ended")["error"].to_string();
    require(
        error.contains(words) && error.contains("A picture in this conversation may be the reason"),
        format!("the person reads {error}"),
    )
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

/// Asked to shorten what it remembers, the engine says that it did. One that is denied may still
/// say it, so nothing is asked then.
fn tell_summaries(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    if can.is_err() {
        return Ok(());
    }
    // OpenCode takes a summary only with a heading of the form that it asks for.
    let summary = "## Objective\n- ZEBRA-41 was said.";
    let replies = [text("Noted."), text(summary), text("Done.")];
    let chat = Chat::new(case.harness, replies)?;
    chat.message("Remember the word ZEBRA-41.")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    chat.message("/compact")?;
    chat.turn(&mut runner)?;
    require(
        chat.events("engine.notified").iter().any(|event| {
            let update = &event["params"]["update"];
            update["sessionUpdate"] == "compaction_update" && update["status"] == "completed"
        }),
        "it didn't say that it shortened what it remembers",
    )
}

/// A prompt that runs into a limit of the model is recorded with it, and with the time it counts
/// until. What was said isn't sent again.
fn tell_limits(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    if can.is_err() {
        return Ok(());
    }
    let reset = Timestamp::now().as_second() + RETRY_AFTER.cast_signed();
    let limit = Reply::Limit(reset.cast_unsigned());
    let chat = Chat::new(case.harness, vec![limit; 20])?.with_limits();
    chat.message("Say hello.")?;
    let mut runner = chat.runner()?;
    chat.wait(&mut runner, "the turn to fail", || {
        Ok(!chat.events("turn.ended").is_empty())
    })?;
    let limit = last(&chat, "limit.reached");
    let until = limit["until"].as_str();
    let until = until.and_then(|until| until.parse::<Timestamp>().ok());
    let until = until.ok_or(format!(
        "no limit with a time was recorded, and the turn ended with {}",
        last(&chat, "turn.ended")["error"]
    ))?;
    require(
        (until.as_second() - reset).abs() < 120,
        format!("the limit counts until {until}"),
    )?;
    require(
        chat.events("message.sending").len() == 1,
        "the message went out again",
    )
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
    /// The methods of all that the engine got from Flab.
    sent: Vec<String>,
    /// For each wait for agents, whether the engine couldn't be asked.
    unasked: Vec<bool>,
    settled_by: Vec<String>,
    /// Title and state of the agents below the main one.
    below: Vec<(String, String)>,
}

const TITLE: &str = "Look around";

/// What Flab sends to any engine. Everything else asks one engine something in a way of its own.
const TO_ANY_ENGINE: [&str; 7] = [
    "initialize",
    "session/new",
    "session/load",
    "session/set_config_option",
    "session/prompt",
    "session/cancel",
    "$/cancel_request",
];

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
        let chat = Chat::new(case.harness, main)?.tapped()?;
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
            sent: chat.sent(),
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

/// The runner asks the engine whether it still works, and goes by the answer. What was asked is seen
/// in what the engine got: a question without an answer isn't in the record.
fn say_if_working(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let seen = delegated(case)?;
    let prompts = seen.sent.iter().any(|one| one == "session/prompt");
    require(prompts, "nothing shows what the engine got")?;
    let mut sent = seen.sent.iter();
    let question = sent.find(|one| !TO_ANY_ENGINE.contains(&one.as_str()));
    match can {
        Ok(()) => {
            require(question.is_some(), "the engine never got the question")?;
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
        Err(_) => {
            if let Some(question) = question {
                let asked = "Flab asked the engine for it anyway";
                return Err(format!("{asked}, with `{question}`"));
            }
            require(
                !seen.unasked.contains(&false),
                "the record says that the engine was asked",
            )
        }
    }
}

/// What somebody writes while the agent works, and words that stand for it in a request.
const ALSO: &str = "And mind the blue door.";

/// How often the model got those words in its latest request.
fn got_it(chat: &Chat) -> usize {
    let latest = chat.model().requests().pop().unwrap_or_default();
    latest["messages"].to_string().matches(ALSO).count()
}

/// A turn that waits for a yes, and a message that is to be added to it. Returns the request, which
/// the message didn't answer.
fn adding(chat: &Chat, runner: &mut Running) -> Result<String, String> {
    chat.message("Write the file.")?;
    chat.wait(runner, "a question", || Ok(!chat.look()?.open.is_empty()))?;
    chat.add(ALSO)?;
    chat.wait(runner, "the message to be added or to wait", || {
        let waits = !chat.why_they_wait()?.is_empty();
        Ok(waits || !chat.events("message.added").is_empty())
    })?;
    let open = chat.look()?.open;
    require(
        open.len() == 1,
        format!("{} questions are open", open.len()),
    )?;
    Ok(open[0].id.clone())
}

/// A message goes into the turn that is going on: the model gets it once, and the turn has one end.
fn add_to_turn(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let write = (case.harness.shell)("echo one > one.txt");
    let chat = Chat::new(case.harness, [write, text("Both."), text("Again.")])?;
    let mut runner = chat.runner()?;
    let request = adding(&chat, &mut runner)?;
    if let Err(reason) = can {
        let why = chat.why_they_wait()?;
        return require(why == [reason], format!("it waits because of {why:?}"));
    }
    let answer = Choice::Once;
    chat.say(What::Answer { request, answer })?;
    chat.turn(&mut runner)?;
    let times = got_it(&chat);
    require(
        times == 1,
        format!("the model got the message {times} times"),
    )?;
    let (ends, sent) = (chat.events("turn.ended"), chat.events("message.sending"));
    require(
        (ends.len(), sent.len()) == (1, 1),
        "it began a turn of its own",
    )?;
    require(
        chat.files().join("one.txt").exists(),
        "the turn didn't go on",
    )
}

/// After "Stop", the model never gets a message that it hadn't got. Where that is denied, it gets it
/// with the next one, and the record said so before.
fn take_back_added(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let write = (case.harness.shell)("echo one > one.txt");
    let chat = Chat::new(case.harness, [write, text("Next."), text("Again.")])?;
    let mut runner = chat.runner()?;
    adding(&chat, &mut runner)?;
    chat.stop(&mut runner)?;
    let became = chat.became()?;
    chat.message("Go on.")?;
    chat.turn(&mut runner)?;
    let times = got_it(&chat);
    let expected = match can {
        Ok(()) => ("taken_back", 0),
        Err(_) => ("kept", 1),
    };
    require(
        (became.as_str(), times) == expected,
        format!("the record says {became:?}, and the model got it {times} times"),
    )
}

/// The list that the model sets is the conversation's, and an empty one takes it away. Where the
/// description says that it can't, there is none.
fn list_tasks(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    let all = [("Read the file", "completed"), ("Answer", "in_progress")];
    let tasks = case.harness.tasks;
    let script = [tasks(&all), text("Set."), tasks(&[]), text("Emptied.")];
    let chat = Chat::new(case.harness, script)?;
    chat.message("Keep a list.")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let list = || -> Result<Vec<_>, String> {
        let entries = chat.look()?.tasks.entries.into_iter();
        Ok(entries.map(|one| (one.text, one.status)).collect())
    };
    let first = list()?;
    if can.is_err() {
        return require(first.is_empty(), format!("there is a list: {first:?}"));
    }
    let expected = all.map(|(content, status)| (content.to_owned(), status.to_owned()));
    require(
        first == expected,
        format!("the list that the model set reads as {first:?}"),
    )?;
    chat.message("Empty it.")?;
    chat.turn(&mut runner)?;
    let then = list()?;
    require(
        then.is_empty(),
        format!("after it was emptied it is {then:?}"),
    )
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

/// Two agents, of which one started another. A "Stop" for that one ends it and the one below it,
/// that one first, the other one works on, and the main agent hears of it and goes on.
fn stop_agent(case: &Case, can: Result<(), &str>) -> Result<(), String> {
    if let Err(reason) = can {
        let chat = Chat::new(case.harness, [text("Nothing to stop.")])?;
        chat.work("Say something.")?;
        let agent = "nobody".to_owned();
        let refused = chat.say(What::StopAgent { agent });
        return require(
            refused.as_ref().is_err_and(|why| why.contains(reason)),
            format!("a \"Stop\" for one agent came to {refused:?}"),
        );
    }
    let start = case.harness.background;
    let slow = |seconds, words| Reply::After(Duration::from_secs(seconds), Box::new(text(words)));
    let main = [
        start("Look around", "LOOKER: look around"),
        start("Look aside", "ASIDE: look aside"),
    ];
    // How often the main agent is asked differs, so there are answers to spare.
    let main = main.into_iter().chain([text("Started.")]);
    let main = main.chain(["Noted."; 6].map(text));
    let chat = Chat::new(case.harness, main)?.tapped()?;
    let below = start("Look below", "BELOW: look below");
    chat.model()
        .answer("LOOKER", [below, slow(40, "Looked."), slow(40, "Looked.")]);
    chat.model().answer("BELOW", [slow(40, "Looked below.")]);
    chat.model().answer("ASIDE", [slow(8, "Looked aside.")]);
    chat.message("Let two agents look.")?;
    let mut runner = chat.runner()?;
    let agent = |title: &str| -> Result<Option<Agent>, String> {
        let agents = chat.look()?.agents;
        let mut found = agents.into_iter().skip(1);
        Ok(found.find(|one| one.title.as_deref() == Some(title)))
    };
    let works = |title| -> Result<bool, String> {
        Ok(agent(title)?.is_some_and(|one| one.state == AgentState::Working))
    };
    chat.wait(&mut runner, "three agents at work", || {
        Ok(works("Look around")? && works("Look below")? && works("Look aside")?)
    })?;
    let id = |title| -> Result<String, String> {
        agent(title)?
            .map(|one| one.id)
            .ok_or_else(|| format!("there is no agent {title}"))
    };
    let (around, below) = (id("Look around")?, id("Look below")?);
    let stop = What::StopAgent {
        agent: around.clone(),
    };
    chat.say(stop)?;
    chat.wait(&mut runner, "the stop to end", || {
        Ok(!chat.events("agent.stop_ended").is_empty())
    })?;
    let came = last(&chat, "agent.stop_ended")["came"].clone();
    require(came == "stopped", format!("the stop came to {came}"))?;
    let aside = agent("Look aside")?.map(|one| one.state);
    require(
        aside == Some(AgentState::Working),
        format!("the other agent is {aside:?}"),
    )?;
    chat.wait(&mut runner, "all to be over", || {
        let report = chat.look()?;
        let works = report.agents.iter().skip(1).any(|one| one.ended.is_none());
        let waits = chat.events("agents.waiting").len();
        let settled = chat.events("agents.settled").len();
        Ok(report.state == State::Ready && !works && waits == settled)
    })?;
    let state =
        |title| -> Result<Option<AgentState>, String> { Ok(agent(title)?.map(|one| one.state)) };
    let states = (
        state("Look around")?,
        state("Look below")?,
        state("Look aside")?,
    );
    let (stopped, done) = (Some(AgentState::Stopped), Some(AgentState::Done));
    require(
        states == (stopped, stopped, done),
        format!("they ended as {states:?}"),
    )?;
    let asked = asked_to_stop(&chat);
    require(
        asked == [below, around],
        format!("the engine was asked to stop {asked:?}"),
    )?;
    let record = chat.record();
    let after = record.split_once(r#""type":"agent.stop_ended""#);
    require(
        after.is_some_and(|(_, after)| after.contains("Noted.")),
        "the main agent didn't go on",
    )
}

/// The agents that a tapped engine was asked to stop, in order.
fn asked_to_stop(chat: &Chat) -> Vec<String> {
    let lines = std::fs::read_to_string(chat.path("to-engine")).unwrap_or_default();
    let messages = lines.lines().map(serde_json::from_str::<Value>);
    let stopped = messages.filter_map(|one| {
        let one = one.ok()?;
        let agent = match one["method"].as_str()? {
            "session/close" => &one["params"]["sessionId"],
            "_flab/stop_agent" => &one["params"]["agentId"],
            _ => return None,
        };
        agent.as_str().map(str::to_owned)
    });
    stopped.collect()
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
    goes_on_without_a_turn(case)?;
    let chat = |dir| Chat::in_folder(case.harness, dir, answers());
    let Some(only) = &case.harness.full_access else {
        return takes_every_mode(chat(folder())?, None).map(drop);
    };
    let others = |dir| chat(dir)?.changed(|about| about.by = Some(Asker::command()));
    let mode = only.mode;
    let is_there = |offered: &[String]| offered.iter().any(|one| one == mode);

    let dir = folder();
    (only.switch_off)(dir.path());
    let (_, offered) = takes_every_mode(chat(dir)?, Some(only))?;
    require(
        !is_there(&offered),
        format!("“{mode}” is offered where settings switch it off"),
    )?;
    // One that the person begins on the page, and doesn't begin in it unasked.
    let (first, offered) = takes_every_mode(chat(folder())?, None)?;
    require(
        first != mode && is_there(&offered),
        format!("it begins in “{first}” and offers {offered:?}"),
    )?;
    // One that somebody else begins.
    let (_, offered) = takes_every_mode(others(folder())?, Some(only))?;
    require(
        !is_there(&offered),
        format!("“{mode}” is offered to a session that the person didn't begin"),
    )?;
    let dir = folder();
    (only.begin)(dir.path());
    let (_, offered) = takes_every_mode(others(dir)?, None)?;
    require(
        is_there(&offered),
        format!("“{mode}” isn't offered to a session that began in it"),
    )?;
    begins_in_it_if_the_person_does(case, only)?;
    // The files of a project can be a stranger's, so they don't decide about this mode.
    let free = case.harness.free_mode;
    let (now, _) = begins_by_project(chat(folder())?, only, free)?;
    require(
        now == free,
        format!("the settings of a project name “{free}”, and the session begins in “{now}”"),
    )?;
    let (now, _) = begins_by_project(chat(folder())?, only, mode)?;
    require(
        now != mode,
        format!("the settings of a project are enough for “{mode}”"),
    )?;
    let (now, offered) = begins_by_project(others(folder())?, only, mode)?;
    require(
        now != mode && !is_there(&offered),
        format!("the settings of a project are enough for “{mode}”: it is in “{now}”"),
    )
}

/// The answers of the model for a conversation that tries every mode.
fn answers() -> impl Iterator<Item = Reply> {
    std::iter::repeat_with(|| text("Hello.")).take(MOST_MODES + 3)
}

/// As the core begins a conversation from Flab's field, where nobody chose a mode before: a command
/// runs without a question, and still does after a restart of the engine. Where settings switch that
/// off, the message goes out as well, in the mode that the engine has by itself.
fn begins_in_it_if_the_person_does(case: &Case, only: &FullAccess) -> Result<(), String> {
    let usual = |about: &mut Conversation| about.engine.begins = Some(BeginsIn::Usual {});
    let write = |words: &str| (case.harness.shell)(&format!("echo {words} >> free.txt"));
    let script = [write("one"), text("Done."), write("two"), text("Done.")];
    let chat = Chat::new(case.harness, script)?.changed(usual)?;
    for words in ["Write the file.", "Once more."] {
        chat.work(words)?;
        let now = modes_now(&chat).0;
        require(now == only.mode, format!("it is in the mode “{now}”"))?;
    }
    let written = fs::read_to_string(chat.files().join("free.txt")).unwrap_or_default();
    require(
        written == "one\ntwo\n" && chat.events("permission.asked").is_empty(),
        format!("it wrote {written:?}, or asked before"),
    )?;

    let dir = folder();
    (only.switch_off)(dir.path());
    let chat = Chat::in_folder(case.harness, dir, answers())?.changed(usual)?;
    chat.work("Say hello.")?;
    let (now, offered) = modes_now(&chat);
    require(
        now != only.mode && !offered.iter().any(|one| one == only.mode),
        format!("switched off by settings, it is in “{now}”"),
    )
}

/// A conversation whose first message waited for a mode has one already, and no turn. The next
/// process gets a new session for it, and the message.
fn goes_on_without_a_turn(case: &Case) -> Result<(), String> {
    let chat = Chat::new(case.harness, [text("Hello.")])?;
    let mode = "none-of-this-name".to_owned();
    chat.say(What::Mode { mode })?;
    chat.message("Say hello.")?;
    let mut runner = chat.runner()?;
    chat.hold()?;
    runner.stop();
    let (mode, _) = modes_now(&chat);
    chat.say(What::Mode { mode: mode.clone() })?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let opened = chat.events("session.creating").len();
    require(opened == 2, format!("it created {opened} sessions"))?;
    let now = modes_now(&chat).0;
    require(now == mode, format!("the message went out in “{now}”"))
}

/// The mode of a session in a repository whose own settings name this one, and what it offers.
fn begins_by_project(
    chat: Chat,
    only: &FullAccess,
    mode: &str,
) -> Result<(String, Vec<String>), String> {
    let files = chat.files();
    fs::create_dir_all(&files).map_err(|error| error.to_string())?;
    let mut git = Command::new("git");
    let made = git.args(["init", "--quiet"]).arg(&files).status();
    require(
        made.is_ok_and(|status| status.success()),
        "`git init` failed",
    )?;
    (only.begin_by_project)(&files, mode);
    chat.work("Say hello.")?;
    Ok(modes_now(&chat))
}

/// The mode that the record has last, and those that can be chosen.
fn modes_now(chat: &Chat) -> (String, Vec<String>) {
    let set = last(chat, "mode.set");
    let now = set["mode"].as_str().unwrap_or_default().to_owned();
    let offered = set["modes"].as_array().into_iter().flatten();
    let offered = offered.filter_map(|one| one["mode"].as_str());
    (now, offered.map(str::to_owned).collect())
}

/// Chooses each mode that this conversation offers, one after the other, and at last the
/// first one again. Then `not_taken`, which has to hold the message with its reason until a mode that
/// is offered is chosen. Returns the mode in which it began, and those that it offered.
fn takes_every_mode(
    chat: Chat,
    not_taken: Option<&FullAccess>,
) -> Result<(String, Vec<String>), String> {
    chat.message("Say hello.")?;
    let mut runner = chat.runner()?;
    chat.turn(&mut runner)?;
    let (first, offered) = modes_now(&chat);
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
    if let Some(FullAccess { mode, refusal, .. }) = not_taken {
        let chosen = (*mode).to_owned();
        chat.say(What::Mode { mode: chosen })?;
        chat.message("Say hello.")?;
        let held = chat.hold();
        let held = held.map_err(|why| format!("with “{mode}”, which it doesn't offer: {why}"))?;
        require(
            held.contains(&format!("“{mode}”")) && held.contains(refusal),
            format!("the message for “{mode}” is held with “{held}”, without “{refusal}”"),
        )?;
        let now = modes_now(&chat).0;
        require(now == first, format!("the mode is “{now}” by then"))?;
        chat.say(What::Mode {
            mode: first.clone(),
        })?;
        let sent = chat.turn(&mut runner);
        sent.map_err(|why| format!("“{first}” chosen after “{mode}” doesn't send: {why}"))?;
        let now = modes_now(&chat).0;
        require(now == first, format!("the message went out in “{now}”"))?;
    }
    Ok((first, offered))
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
