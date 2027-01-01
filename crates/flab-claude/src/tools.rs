//! Claude Code's tools in ACP's words.

use std::fs;
use std::io::Read;
use std::path::{Component, Path};

use rustix::fs::{AtFlags, FileType, Mode, OFlags, fstat, openat, statat};
use rustix::io::Errno;
use serde_json::{Map, Value, json};

/// How much of one text of a tool's input or output goes into the record. A request for permission
/// is never cut.
const TEXT: usize = 256 * 1024;
/// How deeply an input may be nested. The record is read with a limit of 128 for a whole line.
const DEPTH: usize = 100;

pub fn kind(tool: &str) -> &'static str {
    match tool {
        "Bash" => "execute",
        "Read" => "read",
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => "edit",
        "Glob" | "Grep" => "search",
        "WebFetch" | "WebSearch" => "fetch",
        "ExitPlanMode" | "EnterPlanMode" => "switch_mode",
        _ => "other",
    }
}

/// The fields of a tool call that say what it does.
pub fn call(id: &str, tool: &str, input: &Value) -> Map<String, Value> {
    let path = input["file_path"].as_str();
    let path = path.or_else(|| input["notebook_path"].as_str());
    let title = match (tool, input["command"].as_str(), path) {
        // The model's words for the command. The command itself is in the input, and Flab shows that
        // wherever somebody decides about it.
        ("Bash", Some(command), _) => {
            let words = input["description"].as_str().map(str::trim);
            let words = words.filter(|words| !words.is_empty());
            words.unwrap_or(command).to_owned()
        }
        (_, _, Some(path)) => format!("{tool} {path}"),
        _ => tool.to_owned(),
    };
    let mut call = Map::new();
    call.insert("toolCallId".into(), id.into());
    call.insert("name".into(), tool.into());
    call.insert("kind".into(), kind(tool).into());
    call.insert("title".into(), cut(&title, 500).into());
    call.insert("rawInput".into(), input.clone());
    if let Some(path) = path {
        call.insert("locations".into(), json!([{"path": path}]));
    }
    call
}

/// The list that `TodoWrite` sets, as the entries of ACP's `plan`. Each needs a priority there, which
/// Claude Code's tasks don't have.
pub fn plan(input: &Value) -> Option<Value> {
    let todos = input["todos"].as_array()?;
    let entries = todos.iter().map(
        |one| json!({"content": one["content"], "priority": "medium", "status": one["status"]}),
    );
    Some(entries.collect())
}

/// Keeps the beginning and the end, and says how much is missing.
pub fn cut(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut start = most / 2;
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = text.len() - most / 2;
    while !text.is_char_boundary(end) {
        end += 1;
    }
    let lost = end - start;
    format!(
        "{}\n[Flab left out {lost} bytes]\n{}",
        &text[..start],
        &text[end..]
    )
}

/// Whether it is nested too deeply for those who read it later.
pub fn too_deep(value: &Value) -> bool {
    let mut open = vec![(value, 1)];
    while let Some((value, depth)) = open.pop() {
        if depth > DEPTH {
            return true;
        }
        match value {
            Value::Array(all) => open.extend(all.iter().map(|one| (one, depth + 1))),
            Value::Object(all) => open.extend(all.values().map(|one| (one, depth + 1))),
            _ => {}
        }
    }
    false
}

/// Every text in it, cut to what the record takes.
pub fn shortened(value: &Value) -> Value {
    match value {
        Value::String(text) => cut(text, TEXT).into(),
        Value::Array(all) => all.iter().map(shortened).collect(),
        Value::Object(all) => {
            let all = all
                .iter()
                .map(|(name, value)| (name.clone(), shortened(value)));
            Value::Object(all.collect())
        }
        other => other.clone(),
    }
}

/// What a tool returned, from the `content` of a `tool_result`.
pub fn output(content: &Value) -> String {
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => {
            let texts = parts.iter().filter_map(|part| part["text"].as_str());
            texts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    };
    cut(&text, TEXT)
}

/// The change that `Write` or `Edit` made, from their `tool_use_result`, which has the file as it
/// was before.
pub fn made(tool: &str, result: &Value) -> Option<Value> {
    if !matches!(tool, "Write" | "Edit") {
        return None;
    }
    let path = result["filePath"].as_str()?;
    let before = result["originalFile"].as_str();
    let after = if let Some(content) = result["content"].as_str() {
        content.to_owned()
    } else {
        let old = result["oldString"].as_str()?;
        let new = result["newString"].as_str()?;
        let times = if result["replaceAll"] == true {
            usize::MAX
        } else {
            1
        };
        let before = before.filter(|before| !old.is_empty() && before.contains(old))?;
        // Not to build a text that is far too long first.
        let grows = before
            .matches(old)
            .take(times)
            .count()
            .saturating_mul(new.len());
        if grows > TEXT {
            return Some(left_out(path));
        }
        before.replacen(old, new, times)
    };
    if after.len() > TEXT || before.is_some_and(|before| before.len() > TEXT) {
        return Some(left_out(path));
    }
    let mut diff = json!({"type": "diff", "path": path, "newText": after});
    if let Some(before) = before {
        diff["oldText"] = before.into();
    }
    Some(diff)
}

fn left_out(path: &str) -> Value {
    let text = format!("Flab left out the change to {path}, which is too long.");
    json!({"type": "content", "content": {"type": "text", "text": text}})
}

/// What a `Write` would replace.
pub enum There {
    Nothing,
    Text(String),
    /// Something that isn't a text file of a size that can be shown.
    Something,
    /// Outside of the place, or behind a link. Flab didn't look.
    Elsewhere,
}

/// Looks at what is at a path that the engine named, only below `place` and through no link, so
/// that a request can't show the person's other files. It goes down folder by folder, because one
/// can become a link at any time.
pub fn there(place: &Path, path: &Path) -> There {
    // `claude` can name the place without the links that lead to it.
    let real = fs::canonicalize(place).ok();
    let below = path.strip_prefix(place).ok();
    let below = below.or_else(|| path.strip_prefix(real.as_deref()?).ok());
    let Some(below) = below else {
        return There::Elsewhere;
    };
    let mut names = Vec::new();
    for part in below.components() {
        match part {
            Component::Normal(name) => names.push(name),
            _ => return There::Elsewhere,
        }
    }
    let Some(file) = names.pop() else {
        return There::Something;
    };
    let folder = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC;
    let Ok(mut at) = rustix::fs::open(place, folder, Mode::empty()) else {
        return There::Elsewhere;
    };
    for name in names {
        at = match openat(&at, name, folder | OFlags::NOFOLLOW, Mode::empty()) {
            Ok(next) => next,
            Err(Errno::NOENT) => return There::Nothing,
            Err(_) => return There::Elsewhere,
        };
    }
    let is_file = |mode| FileType::from_raw_mode(mode) == FileType::RegularFile;
    match statat(&at, file, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(about) if FileType::from_raw_mode(about.st_mode) == FileType::Symlink => {
            return There::Elsewhere;
        }
        // Opening a pipe or a device can already do something.
        Ok(about) if !is_file(about.st_mode) => return There::Something,
        Ok(_) => {}
        Err(Errno::NOENT) => return There::Nothing,
        Err(_) => return There::Something,
    }
    // It may have become something else since, so this neither follows nor waits.
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let Ok(file) = openat(&at, file, flags | OFlags::NOCTTY, Mode::empty()) else {
        return There::Something;
    };
    if !fstat(&file).is_ok_and(|about| is_file(about.st_mode)) {
        return There::Something;
    }
    let mut text = String::new();
    let read = fs::File::from(file)
        .take(TEXT as u64 + 1)
        .read_to_string(&mut text);
    if read.is_ok() && text.len() <= TEXT {
        There::Text(text)
    } else {
        There::Something
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_command_is_named_by_what_it_is_for_and_is_there_word_for_word() {
        let input = json!({"command": "cargo test", "description": " Run the tests "});
        let made = call("1", "Bash", &input);
        assert_eq!(
            (&made["title"], &made["rawInput"]),
            (&json!("Run the tests"), &input)
        );
        for words in [json!(null), json!(" "), json!(3)] {
            let input = json!({"command": "cargo test", "description": words});
            assert_eq!(call("1", "Bash", &input)["title"], "cargo test");
        }
    }

    #[test]
    fn only_a_text_file_of_the_place_itself_is_shown() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().canonicalize().unwrap();
        let place = dir.join("place");
        fs::create_dir_all(place.join("inner")).unwrap();
        fs::create_dir(dir.join("place-of-others")).unwrap();
        for file in ["secret", "place-of-others/secret", "place/inner/mine"] {
            fs::write(dir.join(file), "words").unwrap();
        }
        fs::write(place.join("largest"), "x".repeat(TEXT)).unwrap();
        fs::write(place.join("larger"), "x".repeat(TEXT + 1)).unwrap();
        fs::write(place.join("bytes"), [0xff, 0xfe]).unwrap();
        symlink(dir.join("secret"), place.join("link")).unwrap();
        symlink("inner/mine", place.join("link-inside")).unwrap();
        symlink(&dir, place.join("out")).unwrap();
        symlink("nowhere", place.join("dangling")).unwrap();
        symlink(&place, dir.join("other-name")).unwrap();
        let pipe = Mode::RUSR | Mode::WUSR;
        let made =
            rustix::fs::mknodat(rustix::fs::CWD, place.join("pipe"), FileType::Fifo, pipe, 0);
        made.unwrap();

        let look = |path: &str| match there(&place, &dir.join(path)) {
            There::Nothing => "nothing".to_owned(),
            There::Text(text) => format!("{} bytes", text.len()),
            There::Something => "something".to_owned(),
            There::Elsewhere => "elsewhere".to_owned(),
        };
        for (path, found) in [
            ("place/inner/mine", "5 bytes"),
            ("place/./inner//mine", "5 bytes"),
            ("place/largest", "262144 bytes"),
            ("place/larger", "something"),
            ("place/bytes", "something"),
            ("place/pipe", "something"),
            ("place/inner", "something"),
            ("place", "something"),
            ("place/new", "nothing"),
            ("place/new/new", "nothing"),
            ("secret", "elsewhere"),
            ("place-of-others/secret", "elsewhere"),
            ("place/../secret", "elsewhere"),
            ("place/inner/../inner/mine", "elsewhere"),
            ("place/link", "elsewhere"),
            ("place/link-inside", "elsewhere"),
            ("place/out/secret", "elsewhere"),
            ("place/dangling", "elsewhere"),
            // Only the name that the runner gave, and the one without links.
            ("other-name/inner/mine", "elsewhere"),
        ] {
            assert_eq!(look(path), found, "{path}");
        }
        for path in ["/dev/zero", "/proc/self/environ"] {
            assert!(matches!(there(&place, Path::new(path)), There::Elsewhere));
        }
        // The place can be behind a link itself.
        for name in ["other-name", "place"] {
            let found = there(&dir.join("other-name"), &dir.join(name).join("inner/mine"));
            assert!(matches!(found, There::Text(_)), "{name}");
        }
    }
}
