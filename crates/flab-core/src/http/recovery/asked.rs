//! What an engine asks for, with all of it. Flab's page chooses what to show of the input, and this
//! screen shows the whole of it, so that nothing that the page shows is missing here. The changes to
//! files are drawn as the page draws them. See `asks.ts` of the page.

use std::fmt::Write;

use serde_json::{Value, json};

use super::page::{block, text};

/// How many lines around a change are drawn.
const AROUND: usize = 3;
/// The most, in bytes of JSON, that a screen shows of what one conversation asks. An agent can ask
/// for as much as it likes, and the screen has to come all the same.
pub const MOST: usize = 1024 * 1024;

pub fn size(request: &Value) -> usize {
    request.to_string().len()
}

fn content(request: &Value) -> Vec<&Value> {
    match &request["toolCall"]["content"] {
        Value::Array(all) => all.iter().collect(),
        Value::Null => Vec::new(),
        one => vec![one],
    }
}

/// A part of it can't be drawn, such as a picture or binary data.
pub fn is_hidden(request: &Value) -> bool {
    content(request).iter().any(|item| {
        let block = &item["content"];
        matches!(block["type"].as_str(), Some("image" | "audio"))
            || !block["data"].is_null()
            || !block["resource"]["blob"].is_null()
    })
}

pub fn write(request: &Value) -> String {
    // A form has none, and is shown whole.
    let call = match &request["toolCall"] {
        Value::Null => request,
        call => call,
    };
    let input = &call["rawInput"];
    let mut html = String::new();
    if let Some(command) = input["command"].as_str() {
        html.push_str(&block("Command", command));
        let folder = ["cwd", "workdir", "directory"]
            .iter()
            .find_map(|name| input[name].as_str());
        if let Some(folder) = folder {
            html.push_str(&block("In the folder", folder));
        }
    }
    let places = call["locations"].as_array().into_iter().flatten();
    let places: Vec<_> = places.filter_map(|place| place["path"].as_str()).collect();
    if !places.is_empty() {
        html.push_str(&block("Files that it names", &places.join("\n")));
    }
    let mut others = Vec::new();
    for item in content(request) {
        match (
            item["type"].as_str(),
            item["path"].as_str(),
            item["newText"].as_str(),
        ) {
            (Some("diff"), Some(path), Some(new)) => {
                // In the block, where each space of it counts.
                let path = path.replace('\n', "⟨000A⟩");
                let patch = patch(item["oldText"].as_str(), new);
                html.push_str(&block("Change to the file", &format!("{path}\n{patch}")));
            }
            _ => others.push(item),
        }
    }
    let mut all = call.clone();
    if let Some(all) = all.as_object_mut() {
        all.remove("content");
        if !others.is_empty() {
            all.insert("content".to_owned(), json!(others));
        }
    }
    let all = serde_json::to_string_pretty(&all).unwrap_or_default();
    html.push_str(&block("All that the engine says about it", &all));
    let kind = call["kind"].as_str().unwrap_or("something");
    let _ = write!(
        html,
        "<p class=\"quiet\">The engine calls this “{}”, and a model can have written its words.</p>",
        text(kind)
    );
    html
}

fn lines(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
    // One without an end has a line break here, which no other line can have.
    match lines.pop() {
        Some(last) if !last.is_empty() => lines.push(format!("{last}\n")),
        _ => {}
    }
    lines
}

/// The one place where two texts differ, with a few lines around it.
fn patch(before: Option<&str>, after: &str) -> String {
    let (old, new) = (lines(before.unwrap_or_default()), lines(after));
    let shortest = old.len().min(new.len());
    let start = (0..shortest).take_while(|&at| old[at] == new[at]).count();
    let end = (0..shortest - start)
        .take_while(|&at| old[old.len() - 1 - at] == new[new.len() - 1 - at])
        .count();
    let from = start.saturating_sub(AROUND);
    let until = |all: &[String]| all.len() - end.saturating_sub(AROUND);
    let mark = |mark: char, line: &String| match line.strip_suffix('\n') {
        Some(line) => format!("{mark}{line}\n\\ No line break at the end"),
        None => format!("{mark}{line}"),
    };
    let mut patch = Vec::new();
    if before.is_none() {
        patch.push("new file".to_owned());
    }
    patch.push(format!("@@ from line {} @@", from + 1));
    patch.extend(old[from..start].iter().map(|line| mark(' ', line)));
    patch.extend(
        old[start..old.len() - end]
            .iter()
            .map(|line| mark('-', line)),
    );
    patch.extend(
        new[start..new.len() - end]
            .iter()
            .map(|line| mark('+', line)),
    );
    patch.extend(
        old[old.len() - end..until(&old)]
            .iter()
            .map(|line| mark(' ', line)),
    );
    patch.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_drawn_with_the_lines_around_it() {
        let drawn = patch(Some("a\nb\nc\nd\ne\nf\ng\n"), "a\nb\nc\nd\nE\nf\ng\n");
        assert_eq!(drawn, "@@ from line 2 @@\n b\n c\n d\n-e\n+E\n f\n g");
        assert_eq!(
            patch(None, "x"),
            "new file\n@@ from line 1 @@\n+x\n\\ No line break at the end"
        );
        // The end of a text counts.
        assert!(patch(Some("x\n"), "x").contains("No line break"));
    }

    #[test]
    fn what_cant_be_drawn_is_noticed() {
        let request = |content| json!({"toolCall": {"content": content}});
        for hidden in [
            json!([{"type": "content", "content": {"type": "image", "data": "x"}}]),
            json!({"type": "content", "content": {"type": "resource", "resource": {"blob": "x"}}}),
        ] {
            assert!(is_hidden(&request(hidden)));
        }
        let text = json!([{"type": "content", "content": {"type": "text", "text": "hi"}}]);
        assert!(!is_hidden(&request(text)));
    }
}
