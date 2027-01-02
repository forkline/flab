//! Going back to before a message, and going on in a second conversation.

use std::fs;

use flab_fake_model::Reply;
use flab_runner::talk::{Choice, State, WentState, What};
use serde_json::json;

use crate::bench::{Chat, Harness, Running, until};

fn require(holds: bool, what: impl Into<String>) -> Result<(), String> {
    if holds { Ok(()) } else { Err(what.into()) }
}

fn text(text: &str) -> Reply {
    Reply::Text(text.into())
}

fn read(chat: &Chat, name: &str) -> Option<String> {
    fs::read_to_string(chat.files().join(name)).ok()
}

fn write(chat: &Chat, name: &str, content: &[u8]) -> Result<(), String> {
    fs::write(chat.files().join(name), content).map_err(|error| error.to_string())
}

/// Sends a message and answers every question with yes, until its turn is over.
fn send(chat: &Chat, runner: &mut Running, message: &str) -> Result<(), String> {
    chat.message(message)?;
    say_yes(chat, runner)
}

fn say_yes(chat: &Chat, runner: &mut Running) -> Result<(), String> {
    let ended = chat.turns();
    chat.wait(runner, "the turn to end", || {
        let look = chat.look()?;
        for open in &look.open {
            let request = open.id.clone();
            let answer = Choice::Once;
            // It may be on its way already.
            let _ = chat.say(What::Answer { request, answer });
        }
        Ok(chat.events("turn.ended").len() > ended && look.state == State::Ready)
    })?;
    chat.count_turn();
    Ok(())
}

/// The ids of the messages that were sent.
fn sent(chat: &Chat) -> Vec<String> {
    let all = chat.events("message.sending").into_iter();
    all.filter_map(|one| one["message"].as_str().map(str::to_owned))
        .collect()
}

/// Waits until as many goings back as this are done, and until the runner, which has nothing else
/// to do then, has ended.
fn gone(chat: &Chat, runner: &mut Running, count: usize) -> Result<Vec<String>, String> {
    until("the files to go back", || {
        let look = chat.look()?;
        if let Some(failed) = look.backs.last().and_then(|one| one.failed.as_ref()) {
            return Err(format!("it failed: {failed}"));
        }
        let done = look.backs.iter().filter(|one| one.state == WentState::Done);
        Ok(done.count() == count && look.state == State::Ready)
    })?;
    runner.exit()?;
    let look = chat.look()?;
    let left = look.backs.last().map(|one| one.left.clone());
    let left = left.unwrap_or_default().into_iter();
    Ok(left.map(|one| one.path).collect())
}

/// What the model got last, of the conversation.
fn history(chat: &Chat) -> String {
    let latest = chat.model().requests().pop().unwrap_or_default();
    latest["messages"].to_string()
}

/// Two turns that change files, with the person at work between them and after.
fn two_turns(chat: &Chat, runner: &mut Running) -> Result<(), String> {
    send(chat, runner, "Make the first ones. MARK-ONE")?;
    write(chat, "shared.txt", b"agent\nperson\n")?;
    send(chat, runner, "Change them. MARK-TWO")?;
    let after = read(chat, "shared.txt");
    require(
        after.as_deref() == Some("agent\nperson\nagain\n"),
        format!("the second turn left {after:?}"),
    )?;
    write(chat, "shared.txt", b"agent\nperson\nagain\nlater\n")?;
    write(chat, ".env", b"made up\n")?;
    write(chat, "large.bin", &vec![b'x'; 6 << 20])?;
    write(chat, "output.log", b"ignored\n")
}

fn script(harness: &Harness) -> [Reply; 4] {
    let shell = harness.shell;
    let first = "printf 'agent\\n' > shared.txt; echo one > one.txt; echo same > old-name.txt; \
        printf '*.log\\n' > .gitignore";
    let second = "echo again >> shared.txt; rm one.txt; echo two > two.txt; \
        mv old-name.txt new-name.txt";
    [shell(first), text("Made."), shell(second), text("Changed.")]
}

/// The files and the history are as before the second message. `when` says which look this is.
fn is_before_the_second(chat: &Chat, when: &str) -> Result<(), String> {
    let files = [
        "shared.txt",
        "one.txt",
        "old-name.txt",
        "two.txt",
        "new-name.txt",
    ];
    let found = files.map(|name| read(chat, name));
    let found = found.each_ref().map(Option::as_deref);
    let wanted = [
        Some("agent\nperson\n"),
        Some("one\n"),
        Some("same\n"),
        None,
        None,
    ];
    require(found == wanted, format!("{when}, the files are {found:?}"))
}

pub fn go_back(harness: &Harness, can: Result<(), &str>) -> Result<(), String> {
    let mut all = script(harness).to_vec();
    all.extend([
        (harness.shell)("echo three > three.txt"),
        text("Third."),
        text("Fourth."),
    ]);
    let chat = Chat::new(harness, all)?;
    if let Err(reason) = can {
        let before = "m1".to_owned();
        let refused = chat.say(What::Back { before });
        let said = format!("{refused:?}");
        return require(said.contains(reason), format!("Flab said {said}"));
    }
    let mut runner = chat.runner()?;
    two_turns(&chat, &mut runner)?;
    let [first, second] = <[String; 2]>::try_from(sent(&chat)).map_err(|all| format!("{all:?}"))?;

    let before = second.clone();
    chat.say(What::Back {
        before: before.clone(),
    })?;
    let left = gone(&chat, &mut runner, 1)?;
    is_before_the_second(&chat, "after going back")?;
    require(left == [".env", "large.bin"], format!("it left {left:?}"))?;
    let kept = [".env", "large.bin", "output.log"];
    require(
        kept.iter().all(|name| chat.files().join(name).exists()),
        "a file that no tree has is gone",
    )?;

    let back = chat.look()?.backs[0].id.clone();
    require(chat.look()?.backs[0].can_undo, "it can't be undone")?;
    // What somebody writes after going back stays also when that is undone.
    write(&chat, "one.txt", b"mine\n")?;
    chat.say(What::Undo { back })?;
    runner = chat.runner()?;
    let left = gone(&chat, &mut runner, 2)?;
    require(
        left == [".env", "large.bin", "one.txt"] || left == ["one.txt"],
        format!("undoing left {left:?}"),
    )?;
    require(
        read(&chat, "shared.txt").as_deref() == Some("agent\nperson\nagain\nlater\n")
            && read(&chat, "two.txt").as_deref() == Some("two\n")
            && read(&chat, "new-name.txt").as_deref() == Some("same\n")
            && read(&chat, "one.txt").as_deref() == Some("mine\n"),
        "undoing didn't bring all back",
    )?;

    chat.say(What::Back { before })?;
    runner = chat.runner()?;
    gone(&chat, &mut runner, 3)?;
    is_before_the_second(&chat, "after going back again")?;
    // A stop before the end was noted: another runner does the rest.
    chat.forget_from_last("back.done")?;
    write(&chat, "one.txt", b"mine\n")?;
    runner = chat.runner()?;
    gone(&chat, &mut runner, 3)?;
    is_before_the_second(&chat, "after going back was finished later")?;

    // Somebody writes a file before going back has ended: it stays, also when that is undone.
    chat.forget_from_last("back.done")?;
    write(&chat, "shared.txt", b"written meanwhile\n")?;
    write(&chat, "meanwhile.txt", b"new\n")?;
    runner = chat.runner()?;
    let left = gone(&chat, &mut runner, 3)?;
    require(
        left.iter().any(|path| path == "shared.txt"),
        format!("it left {left:?}"),
    )?;
    let back = chat.look()?.backs[2].id.clone();
    chat.say(What::Undo { back })?;
    runner = chat.runner()?;
    gone(&chat, &mut runner, 4)?;
    require(
        read(&chat, "shared.txt").as_deref() == Some("written meanwhile\n")
            && read(&chat, "meanwhile.txt").as_deref() == Some("new\n")
            && read(&chat, "two.txt").as_deref() == Some("two\n"),
        "undoing took what was written meanwhile",
    )?;

    // One that failed after it changed files can be undone too.
    chat.say(What::Back {
        before: second.clone(),
    })?;
    runner = chat.runner()?;
    gone(&chat, &mut runner, 5)?;
    chat.forget_from_last("back.done")?;
    let failed = chat.look()?.backs[4].id.clone();
    chat.note(json!({"type": "back.failed", "said": failed, "reason": "made up"}))?;
    let shown = chat.look()?.backs[4].clone();
    require(shown.can_undo, format!("it can't be undone: {shown:?}"))?;
    chat.say(What::Undo { back: failed })?;
    runner = chat.runner()?;
    until("the failed one to be undone", || {
        let look = chat.look()?;
        let done = look.backs.iter().filter(|one| one.state == WentState::Done);
        Ok(done.count() == 5 && look.state == State::Ready)
    })?;
    runner.exit()?;
    require(
        read(&chat, "two.txt").as_deref() == Some("two\n"),
        "undoing the failed one didn't bring the files back",
    )?;
    chat.say(What::Back {
        before: second.clone(),
    })?;
    runner = chat.runner()?;
    until("the files to go back", || {
        let look = chat.look()?;
        let done = look.backs.iter().filter(|one| one.state == WentState::Done);
        Ok(done.count() == 6 && look.state == State::Ready)
    })?;
    runner.exit()?;

    // Not while a turn runs, here while it waits for an answer.
    chat.message("Make a third one. MARK-THREE")?;
    runner = chat.runner()?;
    chat.wait(&mut runner, "a question", || {
        Ok(!chat.look()?.open.is_empty())
    })?;
    let history = history(&chat);
    require(
        history.contains("MARK-ONE") && !history.contains("MARK-TWO"),
        format!("the model got {history}"),
    )?;
    let refused = chat.say(What::Back {
        before: first.clone(),
    });
    require(refused.is_err(), "it went back while a turn ran")?;
    say_yes(&chat, &mut runner)?;
    let old = chat.look()?.backs[6].id.clone();
    let refused = chat.say(What::Undo { back: old });
    require(refused.is_err(), "it undid after another message")?;

    // Back to before the first message, where there is no history to copy.
    // Not while a step of a commit or a push runs, which holds this lock.
    let lock = fs::File::create(chat.run_dir().join("outward.lock"));
    let lock = lock.map_err(|error| error.to_string())?;
    lock.try_lock().map_err(|error| error.to_string())?;
    let refused = chat.say(What::Back {
        before: first.clone(),
    });
    require(refused.is_err(), "it went back while a push ran")?;
    drop(lock);

    chat.say(What::Back { before: first })?;
    gone(&chat, &mut runner, 7)?;
    require(
        read(&chat, "shared.txt").is_none() && read(&chat, "three.txt").is_none(),
        "the files aren't as before the first message",
    )?;
    chat.message("Begin again. MARK-FOUR")?;
    runner = chat.runner()?;
    say_yes(&chat, &mut runner)?;
    let history = self::history(&chat);
    require(
        history.contains("MARK-FOUR") && !history.contains("MARK-ONE"),
        format!("the model got {history}"),
    )
}

pub fn go_aside(harness: &Harness, can: Result<(), &str>) -> Result<(), String> {
    let mut all = script(harness).to_vec();
    all.extend([
        (harness.shell)("echo three > three.txt"),
        text("Aside."),
        text("Third."),
        (harness.shell)("echo three > three.txt"),
        text("Aside from earlier."),
    ]);
    let mut chat = Chat::new(harness, all)?;
    if let Err(reason) = can {
        let refused = chat.go_aside(None).map(drop);
        let said = format!("{refused:?}");
        return require(said.contains(reason), format!("Flab said {said}"));
    }
    let mut runner = chat.runner()?;
    two_turns(&chat, &mut runner)?;
    let second = sent(&chat).pop().ok_or("no message was sent")?;
    chat.message("Make a third one. MARK-THREE")?;
    chat.wait(&mut runner, "a question", || {
        Ok(!chat.look()?.open.is_empty())
    })?;
    let first = (chat.files(), chat.record(), chat.said());

    // From now, while a turn runs: from before its message.
    chat.go_aside(None)?;
    chat.message("And on the side? MARK-ASIDE")?;
    let mut aside = chat.runner()?;
    say_yes(&chat, &mut aside)?;
    let history = history(&chat);
    require(
        history.contains("MARK-TWO")
            && !history.contains("MARK-THREE")
            && history.contains("MARK-ASIDE"),
        format!("the model of the second one got {history}"),
    )?;
    require(
        read(&chat, "shared.txt").as_deref() == Some("agent\nperson\nagain\nlater\n")
            && read(&chat, "two.txt").as_deref() == Some("two\n")
            && read(&chat, "one.txt").is_none(),
        "the copy hasn't got the files as they were",
    )?;
    let about = chat
        .look()?
        .aside_of
        .ok_or("it doesn't say what it is beside")?;
    require(about.ready && about.turns == 2, format!("{about:?}"))?;
    aside.stop();
    chat.look_at("c1");
    require(
        (chat.record(), chat.said()) == (first.1, first.2),
        "the first conversation has another record now",
    )?;
    require(
        !first.0.join("three.txt").exists(),
        "the turn of the first one went on by itself",
    )?;
    let open = chat.look()?.open;
    let request = open.first().ok_or("the question is gone")?.id.clone();
    let answer = Choice::Conversation;
    chat.say(What::Answer { request, answer })?;
    say_yes(&chat, &mut runner)?;
    require(
        read(&chat, "three.txt").is_some(),
        "the turn of the first one didn't go on",
    )?;

    // From before an earlier message, with the files of then.
    chat.go_aside(Some(&second))?;
    chat.message("And from there? MARK-EARLIER")?;
    let mut aside = chat.runner()?;
    chat.wait(&mut aside, "a question", || {
        let ended = chat.events("turn.ended").len() > chat.turns();
        Ok(ended || !chat.look()?.open.is_empty())
    })?;
    require(
        !chat.look()?.open.is_empty(),
        "a yes for the first conversation counted in the second one",
    )?;
    say_yes(&chat, &mut aside)?;
    let history = self::history(&chat);
    require(
        history.contains("MARK-ONE")
            && !history.contains("MARK-TWO")
            && history.contains("MARK-EARLIER"),
        format!("the model of the second one got {history}"),
    )?;
    is_before_the_second(&chat, "in the one that went on aside")
}
