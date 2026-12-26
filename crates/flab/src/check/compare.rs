//! Whether the tickets of a case are the ones that it says should come out.

use flab_core::tickets::{FIELDS, Printed, Ticket, clean};
use flab_factory::closest;
use jiff::Timestamp;
use serde_json::{Map, Value};

/// As many differences as a case says.
const MOST: usize = 8;

/// What differs, each in a sentence.
pub fn tickets(
    expected: Option<&[Map<String, Value>]>,
    count: Option<usize>,
    printed: &Printed,
) -> Vec<String> {
    let mut said = Vec::new();
    if let Some(expected) = expected {
        each(expected, &printed.tickets, &mut said);
    }
    if let Some(count) = count
        && printed.count != Some(count)
    {
        said.push(match printed.count {
            Some(was) => format!("It gave `count` {was}, expected {count}."),
            None => format!("It gave no `count`, expected {count}."),
        });
    }
    said.truncate(MOST);
    said
}

fn each(expected: &[Map<String, Value>], given: &[Ticket], said: &mut Vec<String>) {
    let ids: Vec<_> = given.iter().map(|it| it.id.as_str()).collect();
    let wanted: Vec<_> = expected
        .iter()
        .map(|it| it.get("id").and_then(Value::as_str))
        .collect();
    if expected.len() != given.len() {
        let listed = |ids: &[&str]| match ids {
            [] => String::new(),
            ids => format!(" ({})", ids.join(", ")),
        };
        let number = |count: usize| match count {
            1 => "1 ticket".to_owned(),
            count => format!("{count} tickets"),
        };
        let wanted_ids: Vec<_> = wanted.iter().copied().flatten().collect();
        said.push(format!(
            "It gave {}{}, expected {}{}.",
            number(given.len()),
            listed(&ids),
            number(expected.len()),
            listed(&wanted_ids),
        ));
        return;
    }
    // All there, but not where they belong.
    if let Some(wanted) = wanted.iter().copied().collect::<Option<Vec<_>>>() {
        let sorted = |mut all: Vec<&str>| {
            all.sort_unstable();
            all.join("\n")
        };
        if wanted != ids && sorted(wanted.clone()) == sorted(ids.clone()) {
            said.push(format!(
                "The order is {}, expected {}.",
                ids.join(", "),
                wanted.join(", ")
            ));
            return;
        }
    }
    for (expected, ticket) in expected.iter().zip(given) {
        let which = format!("Ticket {}", ticket.id);
        for (name, wanted) in expected {
            if !FIELDS.contains(&name.as_str()) {
                let near = closest(name, &FIELDS).map(|it| format!(" Did you mean `{it}`?"));
                said.push(format!(
                    "`tickets` expects `{}`, which is no field of a ticket.{}",
                    clean(name, false),
                    near.unwrap_or_default()
                ));
                continue;
            }
            let was = match name.as_str() {
                "text" => ticket.text.clone().map(Value::String),
                name => ticket.data.get(name).cloned(),
            };
            differ(&which, name, was.as_ref(), wanted, said);
        }
    }
}

/// Of an object, only the fields that are expected are compared. `null` expects nothing there.
fn differ(which: &str, name: &str, was: Option<&Value>, wanted: &Value, said: &mut Vec<String>) {
    match (was, wanted) {
        (None | Some(Value::Null), Value::Null) => {}
        (Some(Value::Object(was)), Value::Object(wanted)) => {
            for (part, wanted) in wanted {
                let name = format!("{name}.{}", clean(part, false));
                differ(which, &name, was.get(part), wanted, said);
            }
        }
        (Some(Value::Array(was)), Value::Array(wanted)) if was.len() == wanted.len() => {
            for (at, (was, wanted)) in was.iter().zip(wanted).enumerate() {
                differ(which, &format!("{name}[{at}]"), Some(was), wanted, said);
            }
        }
        (Some(was), wanted) if was == wanted || is_same_time(name, was, wanted) => {}
        (was_value, wanted) => {
            let was = was_value.map_or("isn’t there".to_owned(), |it| {
                format!("is {}", written(it))
            });
            let zone = match is_hours_apart(name, wanted, was_value) {
                true => " Is it the time zone?",
                false => "",
            };
            said.push(format!(
                "{which}: `{name}` {was}, expected {}.{zone}",
                written(wanted)
            ));
        }
    }
}

/// Flab writes a time in its own way, and the case may write it in another.
fn is_same_time(name: &str, was: &Value, wanted: &Value) -> bool {
    let time = |it: &Value| it.as_str()?.parse::<Timestamp>().ok();
    name == "changed" && time(was).is_some() && time(was) == time(wanted)
}

/// As two times are that differ only by their zone.
fn is_hours_apart(name: &str, wanted: &Value, was: Option<&Value>) -> bool {
    let time = |it: &Value| it.as_str()?.parse::<Timestamp>().ok();
    let (Some(wanted), Some(was)) = (time(wanted), was.and_then(time)) else {
        return false;
    };
    let apart = (wanted.as_second() - was.as_second()).abs();
    // No zone is further from another than 26 hours.
    name == "changed" && apart > 0 && apart % 3600 == 0 && apart <= 26 * 3600
}

fn written(value: &Value) -> String {
    let text = match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let short: String = text.chars().take(100).collect();
    format!("`{}`", clean(&short, false))
}
