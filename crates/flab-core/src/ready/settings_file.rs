//! Changing `settings.json`, which a person writes by hand too. Only the value that is set changes.
//! Everything else stays as it is, byte for byte: the order, the spaces and what Flab doesn't read.

use serde_json::Value;

use crate::{Error, Result};

/// The text with the value at `path` set. The keys before the last one are objects, which are made
/// if they aren't there.
pub fn set(text: &str, path: &[&str], value: &Value) -> Result<String> {
    if text.trim().is_empty() {
        return Ok(format!("{}\n", nested(path, value, "", "  ")));
    }
    check(text)?;
    let start = skip_space(text.as_bytes(), 0);
    set_in(text, start, path, value, "")
}

/// The text without the value at `path`, and without an object that this leaves empty. The rest
/// stays as it is, as with [`set`].
pub fn remove(text: &str, path: &[&str]) -> Result<String> {
    if text.trim().is_empty() {
        return Ok(text.to_owned());
    }
    check(text)?;
    let start = skip_space(text.as_bytes(), 0);
    Ok(remove_in(text, start, path))
}

/// Fails unless it is a JSON object, which is all that the rest here reads.
fn check(text: &str) -> Result<()> {
    let broken = |reason: String| {
        Error::Invalid(format!(
            "settings.json isn't JSON that Flab can read ({reason}), so it wasn't changed. Repair \
             it, or move it away"
        ))
    };
    let parsed: Value = serde_json::from_str(text).map_err(|error| broken(error.to_string()))?;
    if !parsed.is_object() {
        return Err(broken("it has to be an object".to_owned()));
    }
    Ok(())
}

fn remove_in(text: &str, open: usize, path: &[&str]) -> String {
    let [key, rest @ ..] = path else {
        return text.to_owned();
    };
    let all = members(text, open);
    let Some(at) = all.iter().rposition(|member| member.key == *key) else {
        return text.to_owned();
    };
    if !rest.is_empty() {
        let start = all[at].start;
        if !text[start..].starts_with('{') {
            return text.to_owned();
        }
        let without = remove_in(text, start, rest);
        if without == text || !members(&without, start).is_empty() {
            return without;
        }
        return remove_in(&without, open, &[key]);
    }
    let without = match (all.len(), all.get(at + 1)) {
        (1, _) => replace(text, open + 1, matching(text.as_bytes(), open), ""),
        // Up to where the next one begins, which takes its place.
        (_, Some(next)) => replace(text, all[at].key_at, next.key_at, ""),
        // The comma before the last one goes with it.
        (_, None) => replace(text, all[at - 1].end, all[at].end, ""),
    };
    // An earlier one of the same name would count from now on.
    remove_in(&without, open, path)
}

fn set_in(text: &str, open: usize, path: &[&str], value: &Value, indent: &str) -> Result<String> {
    let [key, rest @ ..] = path else {
        return Ok(text.to_owned());
    };
    let members = members(text, open);
    let inner = members
        .first()
        .and_then(|first| indent_before(text, first.key_at))
        .unwrap_or_else(|| format!("{indent}  "));
    let unit = inner.strip_prefix(indent).filter(|unit| !unit.is_empty());
    let unit = unit.unwrap_or("  ");
    // The last one of a name wins when the file is read.
    if let Some(found) = members.iter().rev().find(|member| member.key == *key) {
        let at = &text[found.start..found.end];
        if rest.is_empty() {
            let same = serde_json::from_str::<Value>(at).is_ok_and(|old| old == *value);
            if same {
                return Ok(text.to_owned());
            }
            return Ok(replace(text, found.start, found.end, &written(value)));
        }
        if at.starts_with('{') {
            return set_in(text, found.start, rest, value, &inner);
        }
        // Such as `null`.
        let object = nested(rest, value, &inner, unit);
        return Ok(replace(text, found.start, found.end, &object));
    }
    let member = if rest.is_empty() {
        format!("{}: {}", written(&Value::from(*key)), written(value))
    } else {
        let object = nested(rest, value, &inner, unit);
        format!("{}: {object}", written(&Value::from(*key)))
    };
    let one_line = !text[open..matching(text.as_bytes(), open)].contains('\n');
    Ok(match members.last() {
        Some(last) if one_line => replace(text, last.end, last.end, &format!(", {member}")),
        Some(last) => replace(text, last.end, last.end, &format!(",\n{inner}{member}")),
        None => {
            let close = matching(text.as_bytes(), open);
            let object = format!("{{\n{inner}{member}\n{indent}}}");
            replace(text, open, close + 1, &object)
        }
    })
}

/// An object for the keys, on lines of their own.
fn nested(path: &[&str], value: &Value, indent: &str, unit: &str) -> String {
    let [key, rest @ ..] = path else {
        return written(value);
    };
    let inner = format!("{indent}{unit}");
    let value = nested(rest, value, &inner, unit);
    format!(
        "{{\n{inner}{}: {value}\n{indent}}}",
        written(&Value::from(*key))
    )
}

fn written(value: &Value) -> String {
    serde_json::to_string(value).expect("it is valid JSON")
}

fn replace(text: &str, start: usize, end: usize, with: &str) -> String {
    format!("{}{with}{}", &text[..start], &text[end..])
}

/// The spaces in front of what starts a line.
fn indent_before(text: &str, at: usize) -> Option<String> {
    let line = text[..at].rfind('\n')? + 1;
    let before = &text[line..at];
    before.trim().is_empty().then(|| before.to_owned())
}

struct Member {
    key: String,
    key_at: usize,
    /// Where the value starts and ends.
    start: usize,
    end: usize,
}

/// The members of the object that starts at `open`, in a text that is known to be JSON.
fn members(text: &str, open: usize) -> Vec<Member> {
    let bytes = text.as_bytes();
    let mut members = Vec::new();
    let mut at = skip_space(bytes, open + 1);
    while bytes.get(at) == Some(&b'"') {
        let key_at = at;
        let key_end = string_end(bytes, at);
        let key = serde_json::from_str(&text[at..key_end]).unwrap_or_default();
        let colon = skip_space(bytes, key_end);
        let start = skip_space(bytes, colon + 1);
        let end = value_end(bytes, start);
        members.push(Member {
            key,
            key_at,
            start,
            end,
        });
        at = skip_space(bytes, end);
        if bytes.get(at) == Some(&b',') {
            at = skip_space(bytes, at + 1);
        }
    }
    members
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while matches!(bytes.get(at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
        at += 1;
    }
    at
}

fn string_end(bytes: &[u8], at: usize) -> usize {
    let mut at = at + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn value_end(bytes: &[u8], at: usize) -> usize {
    match bytes.get(at) {
        Some(b'"') => string_end(bytes, at),
        Some(b'{' | b'[') => matching(bytes, at) + 1,
        _ => (at..bytes.len())
            .find(|&at| matches!(bytes[at], b',' | b'}' | b']' | b' ' | b'\n' | b'\r' | b'\t'))
            .unwrap_or(bytes.len()),
    }
}

/// The bracket that closes the one at `open`.
fn matching(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0;
    let mut at = open;
    while at < bytes.len() {
        match bytes[at] {
            b'"' => {
                at = string_end(bytes, at);
                continue;
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return at;
                }
            }
            _ => {}
        }
        at += 1;
    }
    bytes.len().saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_the_value_changes() {
        let by_hand = "{\n    \"daily_file\":  \"~/n/{year}.md\",\n    \"engines\": { \"mine\": [\"a\", \"}\"] },\n    \"repositories\": {\n        \"x/y\": \"/a\"\n    }\n}\n";
        let with = set(by_hand, &["flab_repository"], &json!("/l")).unwrap();
        assert_eq!(
            with,
            by_hand.replace("    }\n}\n", "    },\n    \"flab_repository\": \"/l\"\n}\n")
        );
        let with = set(by_hand, &["repositories", "p/q"], &json!("/b")).unwrap();
        assert_eq!(
            with,
            by_hand.replace("\"/a\"\n", "\"/a\",\n        \"p/q\": \"/b\"\n")
        );
        let with = set(by_hand, &["repositories", "x/y"], &json!("/c")).unwrap();
        assert_eq!(with, by_hand.replace("\"/a\"", "\"/c\""));
        assert_eq!(
            set(by_hand, &["repositories", "x/y"], &json!("/a")).unwrap(),
            by_hand
        );
    }

    #[test]
    fn a_value_goes_as_it_came() {
        let by_hand = "{\n    \"daily_file\":  \"~/n/{year}.md\",\n    \"engines\": { \"mine\": [\"a\", \"}\"] }\n}\n";
        for path in [&["idle_minutes"][..], &["conversation", "engine"]] {
            let with = set(by_hand, path, &json!(1)).unwrap();
            assert_eq!(remove(&with, path).unwrap(), by_hand, "{path:?}");
        }
        assert_eq!(
            remove("{\"a\": 1, \"b\": 2}", &["a"]).unwrap(),
            "{\"b\": 2}"
        );
        assert_eq!(
            remove("{\"a\": 1, \"b\": 2}", &["b"]).unwrap(),
            "{\"a\": 1}"
        );
        assert_eq!(remove("{\n  \"a\": 1\n}\n", &["a"]).unwrap(), "{}\n");
        assert_eq!(remove("{\"a\": 1, \"a\": 2}", &["a"]).unwrap(), "{}");
        let two = "{\"c\": {\"engine\": \"x\", \"model\": \"y\"}}";
        assert_eq!(
            remove(two, &["c", "model"]).unwrap(),
            "{\"c\": {\"engine\": \"x\"}}"
        );
        for untouched in [&["x"][..], &["a", "b"]] {
            assert_eq!(remove("{\"a\": null}", untouched).unwrap(), "{\"a\": null}");
        }
        assert!(remove("{", &["a"]).is_err());
    }

    #[test]
    fn what_is_not_there_is_made() {
        assert_eq!(
            set("", &["conversation", "engine"], &json!("claude")).unwrap(),
            "{\n  \"conversation\": {\n    \"engine\": \"claude\"\n  }\n}\n"
        );
        assert_eq!(set("{}", &["a"], &json!(1)).unwrap(), "{\n  \"a\": 1\n}");
        assert_eq!(
            set("{\"b\": null}", &["b", "c"], &json!(1)).unwrap(),
            "{\"b\": {\n    \"c\": 1\n  }}"
        );
        assert_eq!(
            set("{\"b\": 2}", &["a"], &json!(1)).unwrap(),
            "{\"b\": 2, \"a\": 1}"
        );
        for broken in ["{", "[1]", "{// no comments\n}"] {
            let error = set(broken, &["a"], &json!(1)).unwrap_err().to_string();
            assert!(error.contains("wasn't changed"), "{error}");
        }
    }
}
