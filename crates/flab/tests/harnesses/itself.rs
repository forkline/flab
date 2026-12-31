//! What each real engine says about itself, asked through `flab serve`: first without any sign-in,
//! and then with a made-up key. The page asks by itself, and a press has Flab try the engine.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use flab_fake_model::{engines_are_required, not_installed};
use serde_json::{Value, json};

use super::bench::{Harness, Served, folder};

/// The answers before and after the press, what the press said, and how long each took.
struct Answers {
    before: (Value, Duration),
    press: (Value, Duration),
    after: (Value, Duration),
}

fn timed(ask: impl FnOnce() -> Result<Value, String>) -> Result<(Value, Duration), String> {
    let start = Instant::now();
    let answer = ask()?;
    Ok((answer, start.elapsed()))
}

/// Looks with a short pause until this holds, for at most so long. Whether it did.
fn within(
    limit: Duration,
    mut holds: impl FnMut() -> Result<bool, String>,
) -> Result<bool, String> {
    let start = Instant::now();
    loop {
        let held = holds()?;
        if held || start.elapsed() >= limit {
            return Ok(held);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether there is a folder that Flab made for asking an engine something.
fn is_being_asked(data: &Path) -> bool {
    let mut all = fs::read_dir(data).into_iter().flatten().flatten();
    all.any(|one| {
        let name = one.file_name();
        name.to_string_lossy().starts_with("engine-check-")
    })
}

/// What Flab answers about this engine, with `key` in its environment if there is one, or what
/// wasn't as it should be on the way. `signed_in` is what there is to wait for after a press.
fn asked(harness: &Harness, key: Option<&str>, signed_in: Option<bool>) -> Result<Answers, String> {
    let dir = folder();
    // All that isn't Flab's own is written below the temporary home.
    let home = dir.path().join("home");
    let mut server = Served::start(harness, dir.path(), key)?;
    // What Flab starts is found by the home that it inherits.
    if cfg!(target_os = "linux") {
        server.finds_what_runs()?;
    }
    // What the engine started has a moment to end.
    let nothing_is_left = |server: &Served, when: &str| {
        let start = Instant::now();
        while !server.running().is_empty() && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(20));
        }
        let left = server.running();
        if left.is_empty() {
            Ok(())
        } else {
            Err(format!("after {when} there still ran {left:?}"))
        }
    };
    let before = timed(|| server.get("/api/engines/harness"))?;
    nothing_is_left(&server, "the first question")?;
    // Whether a server of it has run.
    let served = |file: &str| home.join(file).exists();
    if harness.on_press.is_some_and(served) {
        return Err("before a press, a server of it ran".to_owned());
    }
    let press = timed(|| server.press())?;
    let data = dir.path().join("data");
    if harness.on_press.is_some() {
        // The sign-in is asked after the press was answered, so it comes later.
        if signed_in.is_some() {
            within(Duration::from_secs(10), || {
                Ok(!server.get("/api/engines/harness")?["signed_in"].is_null())
            })?;
        }
        // Two programs are asked, one after the other, so between them nothing runs. The question
        // has ended when its folder is gone, which is there before the press is answered. Each
        // program has 10 s.
        if !within(Duration::from_secs(25), || Ok(!is_being_asked(&data)))? {
            return Err("the question about the sign-in didn't end".to_owned());
        }
        // An answer is kept right after that.
        std::thread::sleep(Duration::from_millis(500));
    }
    nothing_is_left(&server, "the press")?;
    if let Some(file) = harness.on_press
        && !served(file)
    {
        return Err(format!(
            "the press made no {file}, so its absence says nothing"
        ));
    }
    let after = timed(|| server.get("/api/engines/harness"))?;
    nothing_is_left(&server, "the second question")?;
    server.stop()?;
    let mut beside: Vec<_> = fs::read_dir(dir.path())
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|one| one.file_name())
        .filter(|name| *name != "data")
        .collect();
    beside.sort();
    if beside != [home.file_name().expect("it has a name")] {
        return Err(format!("beside Flab's data folder there is {beside:?}"));
    }
    if is_being_asked(&data) {
        return Err("the folder of a check stayed".to_owned());
    }
    Ok(Answers {
        before,
        press,
        after,
    })
}

/// All that isn't as it should be, one line each.
fn hold_to(harness: &Harness) -> Vec<String> {
    let name = harness.id.expect("Flab knows it");
    let version = match harness.version() {
        Ok(Some(version)) => version,
        Ok(None) => {
            not_installed(name);
            return Vec::new();
        }
        Err(what) => return vec![format!("{name} · version · {what}")],
    };
    let mut lines = Vec::new();
    let cases = [
        ("without a sign-in", None, harness.signed_out),
        ("with a made-up key", Some(harness.key), Some(true)),
    ];
    for (case, key, signed_in) in cases {
        let line = |what: String| format!("{name} {version} · {case} · {what}");
        let answers = match asked(harness, key, signed_in) {
            Ok(answers) => answers,
            Err(what) => {
                lines.push(line(what));
                continue;
            }
        };
        let Answers {
            before,
            press,
            after,
        } = &answers;
        for (what, (answer, took)) in [("before", before), ("press", press), ("after", after)] {
            println!(
                "{name} {case} · {what}, after {} ms: {answer}",
                took.as_millis()
            );
        }
        for check in [&before.0, &after.0] {
            if check["version"] != json!(version) {
                lines.push(line(format!("the version is {}", check["version"])));
            }
            let versions = check["tried"]["versions"].as_array();
            let is_tried = versions.is_some_and(|all| all.contains(&json!(version)));
            let state = if is_tried { "tried" } else { "other" };
            if check["tried"]["state"] != state || (engines_are_required() && !is_tried) {
                lines.push(line(format!("`tried` is {}", check["tried"])));
            }
        }
        if harness.on_press.is_some() && press.0["ok"] != true {
            lines.push(line(format!("the try failed: {}", press.0)));
        }
        let at_once = if harness.on_press.is_some() {
            None
        } else {
            signed_in
        };
        if before.0["signed_in"] != json!(at_once) || !before.0["signed_in_at"].is_null() {
            lines.push(line(format!("before a press it answered {}", before.0)));
        }
        let kept = harness.on_press.is_some() && signed_in.is_some();
        let at = if kept { &press.0["at"] } else { &Value::Null };
        if after.0["signed_in"] != json!(signed_in) || after.0["signed_in_at"] != *at {
            lines.push(line(format!("after a press it answered {}", after.0)));
        }
    }
    lines
}

#[test]
fn every_installed_harness_answers_about_itself() {
    let lines: Vec<_> = super::ALL.iter().flat_map(hold_to).collect();
    assert!(lines.is_empty(), "\n{}\n", lines.join("\n"));
}
