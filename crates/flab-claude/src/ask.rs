//! What `claude` asks the person: whether a tool may run, and questions of its own.
//!
//! An answer never says to remember anything, so nothing is written into anybody's settings. The
//! one thing that it sets is the mode after plan mode, to the one that asks. What can't be
//! understood is refused.

use std::path::Path;

use serde_json::{Map, Value, json};

use crate::tools::{self, There};

/// How many questions can be open at once.
const OPEN: usize = 64;
/// How much a tool can be given and still be shown whole.
const WHOLE: usize = 1 << 20;

/// A question that the runner was asked, for `claude`.
pub struct Open {
    /// The id of the request to the runner.
    pub ours: String,
    /// The id of the request of `claude`.
    pub theirs: String,
    /// The subagent that asks, if it is one that was announced.
    pub agent: Option<String>,
    what: What,
}

enum What {
    /// What the tool was given.
    Permission(Value),
    /// To leave plan mode.
    Plan(Value),
    Questions(Value),
}

/// What goes to the runner.
pub struct Request {
    pub method: &'static str,
    pub params: Value,
}

/// Whose request it is, and where they work.
pub struct From<'a> {
    pub session: &'a str,
    /// The folder that the runner gave the session. Flab looks at nothing outside of it.
    pub place: &'a Path,
    /// The folder in which `claude` says that it works.
    pub folder: Option<&'a str>,
}

pub fn allow(input: &Value) -> Value {
    json!({"behavior": "allow", "updatedInput": input})
}

pub fn deny(why: &str) -> Value {
    json!({"behavior": "deny", "message": why})
}

/// Leaves plan mode. Which mode follows is said here, so that the person can be told before.
fn leave_plan_mode(input: &Value) -> Value {
    let mut answer = allow(input);
    answer["updatedPermissions"] =
        json!([{"type": "setMode", "mode": "default", "destination": "session"}]);
    answer
}

/// Also ends the turn.
fn stop() -> Value {
    json!({"behavior": "deny", "message": "The person stopped the turn.", "interrupt": true})
}

/// The request for the runner, or the answer for `claude` if nobody is asked.
pub fn ask(
    ours: String,
    theirs: &str,
    request: &Value,
    from: &From,
    forms: bool,
    open: &mut Vec<Open>,
) -> Result<Request, Value> {
    let tool = request["tool_name"]
        .as_str()
        .filter(|name| !name.is_empty());
    let id = request["tool_use_id"].as_str();
    let input = &request["input"];
    let (Some(tool), Some(id), true) = (tool, id, input.is_object()) else {
        return Err(deny("Flab doesn't understand this request."));
    };
    if open.len() >= OPEN {
        return Err(deny("Too many questions are open already."));
    }
    if tools::too_deep(input) {
        return Err(deny("This is nested too deeply to be shown to the person."));
    }
    if input.to_string().len() > WHOLE {
        return Err(deny("This is too long to be shown to the person."));
    }
    let (what, asked) = if tool == "AskUserQuestion" {
        if !forms {
            return Err(deny(
                "Nobody can answer questions here. Go on with your own judgment, and say what you \
                 assumed.",
            ));
        }
        let Some((message, fields)) = form(input) else {
            return Err(deny("Flab doesn't understand these questions."));
        };
        let schema = json!({"type": "object", "properties": fields, "required": []});
        let params = json!({
            "sessionId": from.session, "mode": "form", "message": message, "requestedSchema": schema,
        });
        let method = "elicitation/create";
        (What::Questions(input.clone()), Request { method, params })
    } else {
        let params = permission(from, id, tool, request);
        let method = "session/request_permission";
        let what = if tool == "ExitPlanMode" {
            What::Plan
        } else {
            What::Permission
        };
        (what(input.clone()), Request { method, params })
    };
    open.push(Open {
        ours,
        theirs: theirs.to_owned(),
        agent: None,
        what,
    });
    Ok(asked)
}

fn permission(from: &From, id: &str, tool: &str, request: &Value) -> Value {
    let input = &request["input"];
    // An agent below the main one can work in a worktree of its own.
    let folder = from.folder.filter(|_| request["agent_id"].is_null());
    // Nothing of it is cut.
    let mut call = tools::call(id, tool, input);
    // Leaving plan mode happens in no folder.
    let in_a_folder = tool != "ExitPlanMode";
    // Claude Code names one path, where a link leads. The same command can lead elsewhere later.
    let may_lead_elsewhere = request["blocked_path"].as_str().is_some_and(|path| {
        input["command"]
            .as_str()
            .is_some_and(|command| !names_only(command, path, from.place))
    });
    if in_a_folder {
        call.insert("rawInput".into(), shown(input, folder).into());
        if folder.is_none() {
            // Without the tool's name, Flab offers to remember nothing and lets nothing that it
            // remembers answer this.
            call.remove("name");
        }
    }
    if may_lead_elsewhere {
        call.remove("name");
    }
    call.insert("status".into(), "pending".into());
    let mut content = Vec::new();
    let mut say = |text: String| {
        content.push(json!({"type": "content", "content": {"type": "text", "text": text}}));
    };
    if tool == "ExitPlanMode" {
        call.insert("title".into(), "Leave plan mode".into());
        match input["plan"]
            .as_str()
            .filter(|plan| !plan.trim().is_empty())
        {
            Some(plan) => say(plan.to_owned()),
            None => say("The plan is missing: Claude Code sent none.".into()),
        }
        say("If you allow this, it leaves plan mode and then asks before changes.".into());
    }
    if in_a_folder && folder.is_none() {
        say("Flab doesn't know in which folder this would run, so it remembers no answer.".into());
    }
    if may_lead_elsewhere {
        say("It can lead elsewhere the next time, so Flab remembers no answer.".into());
    }
    if let Some(why) = request["decision_reason"].as_str() {
        say(format!("Claude Code says: {}", tools::cut(why, 2000)));
    }
    if let Some(path) = request["blocked_path"].as_str() {
        say(format!("The path that it asks about: {path}"));
        // A command doesn't name its files. As a location, this one counts when the runner compares
        // requests, and when it looks whether a path leads elsewhere.
        let mut all = call.remove("locations").unwrap_or_else(|| json!([]));
        if let Some(all) = all.as_array_mut()
            && all.iter().all(|one| one["path"] != path)
        {
            all.push(json!({"path": path}));
        }
        call.insert("locations".into(), all);
    }
    if tool == "Write" {
        content.extend(written(input, from.place, folder));
    } else {
        content.extend(edited(tool, input));
    }
    if !content.is_empty() {
        call.insert("content".into(), content.into());
    }
    let option = |id, name, kind| json!({"optionId": id, "name": name, "kind": kind});
    json!({
        "sessionId": from.session, "toolCall": call,
        "options": [
            option("allow", "Allow once", "allow_once"),
            option("reject", "Reject", "reject_once"),
        ],
    })
}

/// The input as the person sees it, with the folder. It is never what `claude` gets back. A `cwd`
/// that the tool was given itself moves aside, so that it can't pass for the folder.
/// Whether `path` is all that the command names, as it is written and with no link on the way.
///
/// Flab doesn't read a shell. So it takes only one program with flags and this path: no other word,
/// quote, pattern or second command.
fn names_only(command: &str, path: &str, place: &Path) -> bool {
    let plain = |word: &str| {
        word.chars()
            .all(|one| one.is_alphanumeric() || "/._-+,@:=".contains(one))
    };
    let mut words = command.split(' ').filter(|word| !word.is_empty());
    let program = words.next();
    let mut named = false;
    let only = words.all(|word| {
        let is_it = word == path;
        named |= is_it;
        is_it || (word.starts_with('-') && !word.contains('/') && plain(word))
    });
    let written = Path::new(path);
    let no_link = written
        .ancestors()
        .filter(|part| !place.starts_with(part))
        .all(|part| match part.symlink_metadata() {
            Ok(found) => !found.is_symlink(),
            Err(error) => error.kind() == std::io::ErrorKind::NotFound,
        });
    only && named
        && program.is_some_and(|one| plain(one) && !one.contains(['/', '=']))
        && plain(path)
        && written.is_absolute()
        && !written
            .components()
            .any(|part| part == std::path::Component::ParentDir)
        && no_link
}

fn shown(input: &Value, folder: Option<&str>) -> Map<String, Value> {
    let mut shown = input.as_object().cloned().unwrap_or_default();
    if let Some(given) = shown.remove("cwd") {
        let mut name = String::from("cwd_given_to_the_tool");
        while shown.contains_key(&name) {
            name.push('_');
        }
        shown.insert(name, given);
    }
    shown.insert("cwd".into(), folder.unwrap_or("unknown").into());
    shown
}

fn text(text: &str) -> Value {
    json!({"type": "content", "content": {"type": "text", "text": text}})
}

/// What a `Write` would do to what is there.
fn written(input: &Value, place: &Path, folder: Option<&str>) -> Vec<Value> {
    let (Some(path), Some(new)) = (input["file_path"].as_str(), input["content"].as_str()) else {
        return Vec::new();
    };
    let mut diff = json!({"type": "diff", "path": path, "newText": new});
    let full = Path::new(path);
    let full = if full.is_absolute() {
        Some(full.to_owned())
    } else {
        folder.map(|folder| Path::new(folder).join(full))
    };
    let Some(full) = full else {
        return vec![text(
            "Flab can't tell whether something is at this path. Writing would replace it.",
        )];
    };
    match tools::there(place, &full) {
        There::Nothing => vec![diff],
        There::Text(old) => {
            diff["oldText"] = old.into();
            vec![text("This replaces the file that is there."), diff]
        }
        There::Something => vec![text(
            "Something is at this path already, and Flab can't show it. Writing replaces it.",
        )],
        There::Elsewhere => vec![text(
            "There is no preview: this path leads out of the conversation's folder or through a \
             link, so Flab didn't look at what is there. Writing would replace it.",
        )],
    }
}

/// The part that an `Edit` is asked to change.
fn edited(tool: &str, input: &Value) -> Option<Value> {
    if tool != "Edit" {
        return None;
    }
    Some(json!({
        "type": "diff", "path": input["file_path"].as_str()?,
        "oldText": input["old_string"].as_str()?, "newText": input["new_string"].as_str()?,
    }))
}

/// The questions as fields of a form: a list to choose from, and a field for other words.
fn form(input: &Value) -> Option<(String, Map<String, Value>)> {
    let questions = input["questions"].as_array()?;
    let mut fields = Map::new();
    for (number, one) in questions.iter().enumerate() {
        let question = one["question"].as_str()?;
        let header = one["header"].as_str().unwrap_or("Question");
        let options = one["options"].as_array()?.iter().map(|option| {
            let label = option["label"].as_str()?;
            let title = match option["description"].as_str() {
                Some(description) => format!("{label}: {description}"),
                None => label.to_owned(),
            };
            Some(json!({"const": label, "title": title}))
        });
        let options = options.collect::<Option<Vec<_>>>()?;
        let mut field = json!({"title": header, "description": question});
        if one["multiSelect"] == true {
            field["type"] = "array".into();
            field["items"] = json!({"anyOf": options});
        } else {
            field["type"] = "string".into();
            field["oneOf"] = options.into();
        }
        fields.insert(format!("q{number}"), field);
        // Whoever knows this can take the words from where the person writes anyway.
        let own = json!({
            "type": "string", "title": format!("{header}, in your own words"),
            "_meta": {"flab/own_words": format!("q{number}")},
        });
        fields.insert(format!("q{number}_own"), own);
    }
    let message = match questions.as_slice() {
        [] => return None,
        [one] => one["question"].as_str()?.to_owned(),
        all => format!("Claude Code has {} questions", all.len()),
    };
    Some((message, fields))
}

impl Open {
    /// What `claude` hears, from the runner's answer. Without a result, the runner couldn't ask.
    pub fn answer(&self, result: &Value) -> Value {
        match &self.what {
            What::Permission(input) | What::Plan(input) => {
                let outcome = &result["outcome"];
                match (outcome["outcome"].as_str(), outcome["optionId"].as_str()) {
                    (Some("selected"), Some("allow")) => match self.what {
                        What::Plan(_) => leave_plan_mode(input),
                        _ => allow(input),
                    },
                    (Some("cancelled"), _) => stop(),
                    _ => deny("The person rejected this."),
                }
            }
            What::Questions(input) => match result["action"].as_str() {
                Some("accept") => answers(input, &result["content"]),
                Some("cancel") => stop(),
                _ => deny("The person skipped the question."),
            },
        }
    }
}

/// `AskUserQuestion` gets the answers in its input, under the words of each question.
fn answers(input: &Value, filled: &Value) -> Value {
    let questions = input["questions"].as_array().into_iter().flatten();
    let mut answers = Map::new();
    for (number, one) in questions.enumerate() {
        let chosen = &filled[format!("q{number}")];
        let own = filled[format!("q{number}_own")].as_str();
        let own = own.filter(|own| !own.trim().is_empty());
        let mut all: Vec<&str> = match chosen {
            Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
            one => one.as_str().into_iter().collect(),
        };
        // Own words stand instead of one choice, and beside several.
        if own.is_some() && one["multiSelect"] != true {
            all.clear();
        }
        all.extend(own);
        if let Some(question) = one["question"].as_str()
            && !all.is_empty()
        {
            answers.insert(question.to_owned(), all.join(", ").into());
        }
    }
    if answers.is_empty() {
        return deny("The person skipped the question.");
    }
    let mut input = input.clone();
    input["answers"] = answers.into();
    allow(&input)
}
