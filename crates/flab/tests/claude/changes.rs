//! How a change of Claude Code reaches whoever answers: as the file before and after, as ACP has
//! it, and as a part that says so where the file can't be known.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use flab_runner::talk::Choice;
use serde_json::{Value, json};

use crate::asking::ask;
use crate::bench::Chat;

/// What the person gets to see of each of these tool calls, in these files. All are answered with
/// "No".
fn asked(prepare: impl Fn(&Path), calls: &[(&str, Value)]) -> Vec<Value> {
    let asks = calls.iter().enumerate();
    let asks: Vec<_> = asks
        .map(|(at, (tool, input))| ask(&format!("a{at}"), tool, input))
        .collect();
    let chat = Chat::new(&json!({"turns": [asks]}));
    chat.say("First");
    let files = chat.run_dir().join("files");
    fs::create_dir_all(&files).unwrap();
    prepare(&files);
    let mut runner = chat.runner("0.1");
    let requests = (1..=calls.len()).map(|number| {
        let request = format!("r{number}");
        chat.wait_for_request(&request);
        let open = chat.look().open.remove(0);
        chat.answer(&request, Choice::No);
        json!({"call": open.request["toolCall"], "shows": open.shows})
    });
    let requests = requests.collect();
    assert!(runner.wait().unwrap().success());
    requests
}

fn edit(path: &str, old: &str, new: &str) -> (&'static str, Value) {
    let input = json!({
        "file_path": path, "old_string": old, "new_string": new, "replace_all": false,
    });
    ("Edit", input)
}

/// The same for every place in the file.
fn edit_all(path: &str, old: &str, new: &str) -> (&'static str, Value) {
    let (tool, mut input) = edit(path, old, new);
    input["replace_all"] = true.into();
    (tool, input)
}

/// Whether it is a part, and the text before and after.
fn sides(one: &Value) -> (bool, Option<&str>, &str) {
    let content = one["call"]["content"].as_array().unwrap();
    let diff = content.iter().find(|part| part["type"] == "diff").unwrap();
    (
        diff["_meta"]["flab/part"].as_bool().unwrap(),
        diff["oldText"].as_str(),
        diff["newText"].as_str().unwrap(),
    )
}

#[test]
fn an_edit_shows_the_whole_file_before_and_after() {
    let shown = asked(
        |files| {
            fs::write(files.join("a.txt"), "one\ntwo\nthree\ntwo\n").unwrap();
            fs::write(files.join("end"), "one\ntwo").unwrap();
            fs::write(files.join("empty"), "").unwrap();
            fs::write(files.join("ends"), "one\r\ntwo\nthree\r\n").unwrap();
        },
        &[
            edit("a.txt", "three", "3"),
            edit_all("a.txt", "two", "2"),
            edit("end", "one", "1"),
            edit("a.txt", "three", ""),
            edit("a.txt", "three\n", ""),
            edit("new", "", "all of it"),
            edit("empty", "", "all of it"),
            edit("ends", "two", "2"),
        ],
    );
    let before = Some("one\ntwo\nthree\ntwo\n");
    let expected = [
        (false, before, "one\ntwo\n3\ntwo\n"),
        (false, before, "one\n2\nthree\n2\n"),
        // No line break is added to what has none.
        (false, Some("one\ntwo"), "1\ntwo"),
        // Claude Code takes the line away too, see `tests/harnesses/approval.rs`.
        (false, before, "one\ntwo\ntwo\n"),
        (false, before, "one\ntwo\ntwo\n"),
        (false, None, "all of it"),
        (false, Some(""), "all of it"),
        // The other lines keep their ends.
        (false, Some("one\r\ntwo\nthree\r\n"), "one\r\n2\nthree\r\n"),
    ];
    for (one, expected) in shown.iter().zip(expected) {
        assert_eq!(sides(one), expected);
    }
    let words = &shown[1]["shows"]["notes"][0];
    assert!(words.as_str().unwrap().starts_with("Every place"));
    assert_eq!(shown[0]["shows"]["notes"], json!(null));
}

#[test]
fn an_edit_whose_file_is_not_known_is_a_part_and_says_so() {
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("notes.md");
    fs::write(&secret, "three months\nof notes\n").unwrap();
    let shown = asked(
        |files| {
            fs::write(files.join("twice"), "two\ntwo\n").unwrap();
            fs::write(files.join("big"), format!("two{}", "x".repeat(400_000))).unwrap();
            fs::write(files.join("grows"), "two".repeat(1_000)).unwrap();
            fs::write(files.join("ends"), "one\r\ntwo\r\n").unwrap();
            fs::write(files.join("mixed"), "one\ntwo\none\r\ntwo\r\n").unwrap();
            symlink(&secret, files.join("link")).unwrap();
            symlink(outside.path(), files.join("way")).unwrap();
        },
        &[
            edit(secret.to_str().unwrap(), "three", "3"),
            edit("link", "three", "3"),
            edit("way/notes.md", "three", "3"),
            edit("twice", "two", "2"),
            edit("twice", "nowhere", "2"),
            edit("missing", "two", "2"),
            edit("big", "two", "2"),
            edit_all("grows", "two", &"2".repeat(1_000)),
            // Claude Code chooses the ends of the lines itself there.
            edit("ends", "two", "2\n3"),
            edit("ends", "two", ""),
            edit("ends", "one\ntwo", "1"),
            edit_all("mixed", "one\ntwo", "1"),
        ],
    );
    for one in &shown {
        let (is_part, before, after) = sides(one);
        let input = &one["call"]["rawInput"];
        assert!(is_part, "{input}");
        // What the tool was given, and nothing of the file.
        assert_eq!(before, input["old_string"].as_str());
        assert_eq!(after, input["new_string"].as_str().unwrap());
        assert!(!one.to_string().contains("months"), "{one}");
    }
    for one in &shown[..3] {
        let file = &one["shows"]["files"][0];
        assert_eq!(
            (&file["outside"], &file["short"]),
            (&json!(true), &json!(null))
        );
    }
    let real = secret.canonicalize().unwrap().display().to_string();
    assert_eq!(shown[1]["shows"]["files"][0]["leads_to"], json!(real));
}

#[test]
fn a_path_is_whole_in_the_title_and_short_only_beside_it() {
    let long = format!("{}receipts.ts", "a-folder-with-a-long-name/".repeat(12));
    let shown = asked(
        |_| {},
        &[("Write", json!({"file_path": long, "content": "x"}))],
    );
    let title = shown[0]["call"]["title"].as_str().unwrap();
    assert_eq!(title, format!("Write {long}"));
    let file = &shown[0]["shows"]["files"][0];
    assert_eq!(
        (&file["path"], &file["short"]),
        (&json!(long), &json!(long))
    );
}
