//! What a person is shown before they allow a change is what the engine then does, and the numbers
//! of its lines are those of the file. The real engines take part, and none is known by name here
//! but for how its model calls the tool.

use std::fs;
use std::thread;

use flab_fake_model::{Reply, not_installed};
use flab_runner::harness::of_command;
use flab_runner::talk::{Choice, What};
use serde_json::{Value, json};

use crate::ALL;
use crate::bench::{Chat, Harness};
use crate::checks::attempt;

const BEFORE: &str = "one\ntwo\nthree\nfour\ntwo\nsix";

/// One text for another, in a file that is there.
struct Edit {
    before: &'static str,
    old: &'static str,
    new: &'static str,
    all: bool,
}

const EDITS: [Edit; 9] = [
    // In the middle, with a file whose last line has no end.
    Edit {
        before: BEFORE,
        old: "three",
        new: "3\nand more",
        all: false,
    },
    Edit {
        before: BEFORE,
        old: "two",
        new: "2",
        all: true,
    },
    // A line without its end, which an engine can take away too.
    Edit {
        before: BEFORE,
        old: "four",
        new: "",
        all: false,
    },
    Edit {
        before: BEFORE,
        old: "six",
        new: "6\n",
        all: false,
    },
    // With spaces at the end, which an engine can leave out.
    Edit {
        before: BEFORE,
        old: "one",
        new: "1  \nand  ",
        all: false,
    },
    // A text of which only one place is followed by the end of its line.
    Edit {
        before: "y one\none y\n",
        old: "y",
        new: "",
        all: true,
    },
    Edit {
        before: "one\ntwo\nthree\nfour\n",
        old: "two\nthree",
        new: "",
        all: false,
    },
    // Line ends of Windows, alone and beside others.
    Edit {
        before: "one\r\ntwo\r\nthree\r\n",
        old: "two",
        new: "2",
        all: false,
    },
    Edit {
        before: "one\ntwo\r\nthree\nfour\n",
        old: "three",
        new: "3",
        all: false,
    },
];

/// How the model of this engine calls the tools for it.
fn calls(harness: &Harness, path: &str, edit: &Edit) -> Vec<Reply> {
    let Edit { old, new, all, .. } = edit;
    let tool = |name: &str, arguments: Value| Reply::Tool {
        name: name.into(),
        arguments,
    };
    match harness.id {
        Some("claude") => vec![
            // It changes no file that it hasn't read.
            tool("Read", json!({"file_path": path})),
            tool(
                "Edit",
                json!({
                    "file_path": path, "old_string": old, "new_string": new, "replace_all": all,
                }),
            ),
        ],
        _ => vec![
            tool("read", json!({"path": path})),
            tool(
                "edit",
                json!({"path": path, "oldString": old, "newString": new, "replaceAll": all}),
            ),
        ],
    }
}

fn shows_what_it_does(harness: &Harness, edit: &Edit) -> Result<(), String> {
    let dir = crate::bench::folder();
    let root = dir
        .path()
        .canonicalize()
        .map_err(|error| error.to_string())?;
    let path = root.join("data/conversations/c1/files/a.txt");
    let mut script = calls(harness, path.to_str().expect("a plain path"), edit);
    script.push(Reply::Text("Done.".into()));
    let chat = Chat::in_folder(harness, dir, script)?;
    fs::create_dir_all(chat.files()).map_err(|error| error.to_string())?;
    fs::write(&path, edit.before).map_err(|error| error.to_string())?;
    chat.message("Change it")?;
    let mut runner = chat.runner()?;
    chat.wait(&mut runner, "a question about the change", || {
        Ok(!chat.look()?.open.is_empty())
    })?;
    let open = chat.look()?.open.remove(0);
    let request = open.id;
    chat.say(What::Answer {
        request,
        answer: Choice::Once,
    })?;
    chat.turn(&mut runner)?;
    let after = fs::read_to_string(&path).map_err(|error| error.to_string())?;
    let call = &open.request["toolCall"];
    let content = call["content"].as_array().into_iter().flatten();
    let changes: Vec<_> = content.filter(|part| part["type"] == "diff").collect();
    let [change] = changes[..] else {
        return Err(format!("it showed {} changes: {call}", changes.len()));
    };
    let before = edit.before;
    if after == before || change["oldText"] != before || change["newText"] != after.as_str() {
        return Err(format!(
            "it showed {change}, and then the file was {after:?}"
        ));
    }
    let done = chat.events("engine.notified").into_iter();
    let done = done.flat_map(|event| {
        let content = event["params"]["update"]["content"].as_array().cloned();
        content.unwrap_or_default()
    });
    let mut done = done.filter(|part| part["type"] == "diff");
    let done = done.next_back();
    let done = done.ok_or("it didn't show the change that it made")?;
    // An engine can say it without the ends that the lines have in the file.
    let plain = |text: &str| text.replace("\r\n", "\n");
    let said = |side: &str| done[side].as_str().map(plain);
    if said("oldText") != Some(plain(before)) || said("newText") != Some(plain(&after)) {
        return Err(format!("it said {done}, and the file was {after:?}"));
    }
    let shows = open.shows.unwrap_or_default();
    let short: Vec<_> = shows.files.iter().map(|one| one.short.as_deref()).collect();
    if short != [Some("a.txt")] {
        return Err(format!("it named {:?}", shows.files));
    }
    Ok(())
}

fn hold(harness: &Harness) -> Vec<String> {
    let command = (harness.command)(".".as_ref());
    let name = of_command(&command).map_or_else(|| command[0].clone(), |one| one.name);
    match harness.version() {
        Ok(Some(_)) => {}
        Ok(None) => {
            let missing = attempt(|| {
                not_installed(&name);
                Ok(())
            });
            return missing.err().into_iter().collect();
        }
        Err(what) => return vec![format!("{name} · version · {what}")],
    }
    let edits = EDITS.iter().enumerate();
    let lines = edits.filter_map(|(at, edit)| {
        let done = attempt(|| shows_what_it_does(harness, edit));
        Some(format!("{name} · change {at} · {}", done.err()?))
    });
    lines.collect()
}

#[test]
fn what_is_shown_of_a_change_is_what_happens_to_the_file() {
    let lines = thread::scope(|scope| {
        let all = ALL.each_ref();
        let all = all.map(|harness| scope.spawn(move || hold(harness)));
        let all = all.map(|one| one.join().expect("every panic became a line"));
        all.concat()
    });
    assert!(lines.is_empty(), "\n{}\n", lines.join("\n"));
}
