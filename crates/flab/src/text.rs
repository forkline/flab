//! Runs, conversations and work items as text for a person.

use std::path::Path;

use flab_core::model::{
    About, Answered, ContextEntry, Evidence, FileWarning, Of, OpenedFrom, Run, Source, Status,
    Summary, Visit, VisitState, Waiting, Work, WorkChange, WorkState, Wrote,
};
use flab_core::{Conversation, Conversations, Understood, When, Where, state_name};
use flab_runner::asker::{Asker, Through, Who, Worker};
use flab_runner::harness::{StartKind, Starts};
use flab_runner::run::{self, RunResult, Usage};
use flab_runner::talk::{Kind, Place, State};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Map, Value, json};

pub fn list(runs: &[Summary]) -> String {
    if runs.is_empty() {
        return "There are no runs yet. Start one with: flab run <product> \"<what to do>\"\n"
            .into();
    }
    let header = ["RUN", "STATE", "PRODUCT", "FACTORY", "STARTED", "TITLE"].map(str::to_owned);
    let rows = runs.iter().map(|run| {
        [
            run.reference.id.clone(),
            state(&run.state).to_owned(),
            or_unknown(run.product.as_deref()),
            or_unknown(run.factory.as_deref().map(short).as_deref()),
            or_unknown(run.created.map(time).as_deref()),
            one_line(&run.title),
        ]
    });
    table("", std::iter::once(header).chain(rows).collect())
}

/// `folder` is where the run is on this machine.
pub fn run(run: &Run, folder: &Path) -> String {
    let about = &run.summary;
    let id = &about.reference.id;
    let mut text = format!("{}\n", one_line(&about.title));
    let facts = [
        Some(format!("Run {id}")),
        about.product.clone(),
        about.factory.as_deref().map(short),
        about
            .commit
            .as_deref()
            .map(|commit| format!("from {}", cut(commit))),
        about
            .created
            .map(|created| format!("started {}{}", time(created), by(about.started_by.as_ref()))),
    ];
    let facts: Vec<_> = facts.into_iter().flatten().collect();
    text += &format!("{}\n\n", facts.join(", "));
    if let Some(of) = &about.of {
        text += &format!("{}\n\n", from_elsewhere(of, about.checked_here));
    }

    text += &match &about.state {
        run::State::Finished {
            reason: Some(reason),
            ..
        } => format!("It {}: {reason}\n", state(&about.state)),
        run::State::Finished {
            result,
            cancelled_by,
            ..
        } => match result {
            RunResult::Cancelled => format!("It was cancelled{}\n", by(cancelled_by.as_ref())),
            _ => format!("It {}\n", state(&about.state)),
        },
        run::State::Waiting { .. } => "It waits for you\n".to_owned(),
        run::State::Running => "It is running\n".to_owned(),
        run::State::Queued => format!("It hasn't started. Start it with: flab resume {id}\n"),
        run::State::Unknown => {
            format!("Its runner is gone and it didn't end. Continue it with: flab resume {id}\n")
        }
    };
    for problem in &about.problems {
        text += &format!("Problem: {problem}\n");
    }
    for action in &run.unknown {
        text += &format!("Unknown how it ended: {}\n", one_line(action));
    }

    if !run.visits.is_empty() {
        let rows = run.visits.iter().map(visit).collect();
        text += &format!("\n{}", table("  ", rows));
    }
    for visit in &run.visits {
        for call in &visit.refused {
            text += &format!("Refused in {}: {}\n", visit.stage, one_line(call));
        }
    }
    if !run.answers.is_empty() {
        text += "\nAnswers\n";
        let rows = run.answers.iter().map(answer).collect();
        text += &table("  ", rows);
    }
    for resumed in &run.resumed {
        let at = time(resumed.at);
        text += &format!("\nResumed {at}{}\n", by(Some(&resumed.by)));
    }
    if let run::State::Waiting { question } = &about.state {
        text += &format!("\n{}\n", question.text);
        if !run.context.is_empty() {
            text += &context_text(&run.context);
        }
        if !run.warning.is_empty() {
            text += &format!("\n{}\n", warning_text(&run.warning));
        }
        for option in &question.options {
            text += &format!("  flab answer {id} {option}\n");
        }
    }

    text += &format!("\nUsed    {}\n", usage(&run.usage));
    if let Some(branch) = &run.branch {
        text += &format!("Branch  {} ({})\n", branch.name, cut(&branch.commit));
    }
    let mut diffs = run.visits.iter().flat_map(|visit| &visit.evidence);
    if let Some(diff) = diffs.rfind(|one| one.about == About::Diff) {
        text += &format!("Diff    {}\n", folder.join(&diff.path).display());
    }
    text += &format!("Folder  {}\n", folder.display());
    text
}

/// Whose branch a run is about, and what is known about that commit.
fn from_elsewhere(of: &Of, checked_here: Option<Status>) -> String {
    let from = match of.from {
        OpenedFrom::You => "you",
        OpenedFrom::Team => "somebody in your team",
        OpenedFrom::Outside => "somebody who isn't in your team",
        OpenedFrom::Bot => "a bot",
        OpenedFrom::Unknown => "somebody that Flab doesn't know",
    };
    let opened = match &of.opened_by {
        Some(who) => format!("opened by {} ({from})", one_line(who)),
        None => format!("from {from}"),
    };
    let branch = of.branch_repository.as_ref();
    let branch = branch.map(|name| format!(", with a branch in {}", one_line(name)));
    let opened = opened + &branch.unwrap_or_default();
    let name = of.url.as_ref().unwrap_or(&of.reference);
    let checks = match checked_here {
        Some(Status::Passed) => "all checks of the product passed",
        Some(Status::Failed) => "a check of the product failed",
        Some(Status::Unknown) | None => "not every check of the product has a result",
    };
    format!(
        "It is about {} of {}, {opened}\nAt commit {}: {checks}",
        one_line(name),
        one_line(&of.repository),
        cut(&of.commit)
    )
}

pub fn works(works: &[Work]) -> String {
    if works.is_empty() {
        return "There are no such work items. Add one with: flab add \"<what to do>\"\n".into();
    }
    let header = [
        "ITEM",
        "STATE",
        "LOOK AGAIN",
        "WAITING FOR",
        "NEXT STEP",
        "TITLE",
    ];
    let rows = works.iter().map(|work| {
        let cell = |text: Option<String>| one_line(&text.unwrap_or_else(|| "-".to_owned()));
        [
            work.reference.id.clone(),
            work_state(work.state).to_owned(),
            cell(work.look_again.as_ref().map(when)),
            cell(work.waiting_for.as_ref().map(waiting)),
            cell(work.next_step.clone()),
            one_line(&work.title),
        ]
    });
    let header = header.map(str::to_owned);
    table("", std::iter::once(header).chain(rows).collect())
}

/// `history` can be empty if nobody asked for it.
pub fn work(work: &Work, history: &[WorkChange]) -> String {
    let id = &work.reference.id;
    let mut text = format!("{}\n", one_line(&work.title));
    let created = work.created.map(|created| {
        let by = by(work.created_by.as_ref());
        format!("created {}{by}", time(created))
    });
    let facts = [
        Some(format!("Work item {id}")),
        work.product.clone(),
        Some(work_state(work.state).to_owned()),
        created,
    ];
    let facts: Vec<_> = facts.into_iter().flatten().collect();
    text += &format!("{}\n", facts.join(", "));
    for problem in &work.problems {
        text += &format!("Problem: {}\n", one_line(problem));
    }

    let details = [
        ("Next step", work.next_step.clone()),
        ("Waiting for", work.waiting_for.as_ref().map(waiting)),
        ("Look again", work.look_again.as_ref().map(when)),
        ("Made from", work.source.as_ref().map(source)),
    ];
    let details = details.into_iter();
    let rows: Vec<_> = details
        .filter_map(|(name, value)| Some([name.to_owned(), one_line(&value?)]))
        .collect();
    if !rows.is_empty() {
        text += &format!("\n{}", table("", rows));
    }
    if work.text.trim() != work.title {
        text += &format!("\n{}\n", work.text.trim());
    }
    if let Some(run) = &work.closing_suggested_by {
        let run = &run.id;
        text +=
            &format!("\nRun {run} succeeded. If that was all, close it with: flab close {id}\n");
    }
    let changes = history
        .iter()
        .filter(|change| change.kind != "work.created");
    let rows: Vec<_> = changes.flat_map(changed).collect();
    if !rows.is_empty() {
        text += &format!("\nChanges\n{}", table("  ", rows));
    }
    text
}

/// One row for each field.
fn changed(change: &WorkChange) -> impl Iterator<Item = [String; 3]> {
    change.fields.iter().map(|(name, edit)| {
        let value = |value: &Option<Value>| value.as_ref().map_or("nothing".to_owned(), field);
        let (before, after) = (value(&edit.before), value(&edit.after));
        [
            format!("{}{}", time(change.at), by(change.by.as_ref())),
            name.replace('_', " "),
            format!("{before} -> {after}"),
        ]
    })
}

fn field(value: &Value) -> String {
    let text = if let Ok(waits) = serde_json::from_value::<Waiting>(value.clone()) {
        waiting(&waits)
    } else if let Some(text) = value.as_str() {
        text.parse::<When>()
            .map_or(text.to_owned(), |date| when(&date))
    } else {
        value.to_string()
    };
    one_line(&text)
}

/// What Flab made of the line, and how to correct it.
pub fn understood(line: &Understood, id: &str) -> String {
    let correct = format!("flab change {id} --look-again <date>");
    match (&line.look_again, &line.date_words, &line.unclear) {
        (Some(date), Some(words), _) => format!(
            "\nFlab read \"{words}\" as {}. If that is wrong: {correct}\n",
            when(date)
        ),
        (_, _, Some(reason)) => format!("\nIt has no date: {reason}. To set one: {correct}\n"),
        _ => String::new(),
    }
}

pub fn conversations(list: &Conversations) -> String {
    if list.conversations.is_empty() {
        return "There are no such conversations. Start one with: flab talk \"<your message>\"\n"
            .into();
    }
    let header = ["CONVERSATION", "STATE", "PRODUCT", "CHANGED", "TITLE"].map(str::to_owned);
    let rows = list.conversations.iter().map(|one| {
        [
            one.reference.id.clone(),
            one.state.map_or("unknown", state_name).to_owned(),
            one.product.clone().unwrap_or_else(|| "-".to_owned()),
            or_unknown(one.changed.map(time).as_deref()),
            named(&one.title),
        ]
    });
    let mut text = table("", std::iter::once(header).chain(rows).collect());
    if list.more {
        text += "There are more. Look for one with --text, --product or --state\n";
    }
    text
}

/// The title of a conversation for a person. JSON keeps the empty one.
fn named(title: &str) -> String {
    match title {
        "" => "Without a title".to_owned(),
        title => plain(title),
    }
}

/// `folder` is where everything about it is on this machine.
pub fn conversation(conversation: &Conversation, folder: &Path) -> String {
    let about = &conversation.summary;
    let started = about.started.map(|started| {
        let by = by(about.started_by.as_ref());
        format!("started {}{by}", time(started))
    });
    let facts = [
        Some(format!("Conversation {}", about.reference.id)),
        about.product.clone(),
        about.engine.clone(),
        about.model.as_deref().map(plain),
        started,
    ];
    let facts: Vec<_> = facts.into_iter().flatten().collect();
    let mut text = format!("{}\n{}\n", named(&about.title), facts.join(", "));
    for problem in &about.problems {
        text += &format!("Problem: {}\n", plain(problem));
    }
    if let Some(folder) = &about.folder {
        let flab = conversation.more.as_ref().map(|more| &more.place);
        let what = match flab {
            Some(Place::Folder { flab: true, .. }) => "your Flab repository",
            _ => "your folder",
        };
        text += &format!("It works in {what} {}\n", folder.display());
    }
    text += &format!("Folder  {}\n\n", folder.display());
    text
}

/// What the engine gets and what stays behind, before it starts.
pub fn place(place: &Where, in_folder: bool, taken: &[String]) -> String {
    let mut text = String::new();
    if in_folder {
        let what = match place.repository.is_empty() {
            true => "your Flab repository",
            false => "your folder",
        };
        text += &format!("It works in {what} {}\n", place.folder.display());
        for other in &place.in_folder {
            let title = named(&other.title);
            text += &format!(
                "Another one works there too: {title} ({})\n",
                other.reference.id
            );
        }
        return text;
    }
    let stay: Vec<_> = place
        .changed
        .iter()
        .map(|one| &one.path)
        .filter(|path| !taken.contains(path))
        .map(|path| plain(path))
        .collect();
    if !stay.is_empty() {
        text += &format!(
            "Not committed, so not in the copy: {}\nTake one along with --take <file>\n",
            some(&stay)
        );
    }
    if !place.included.is_empty() {
        let names: Vec<_> = place.included.iter().map(|one| plain(&one.path)).collect();
        text += &format!("Ignored by Git, and in the copy: {}\n", some(&names));
    }
    text
}

/// What an engine takes from the repository by itself, before it is started there.
pub fn repository_starts(starts: &[Starts], lead: &str) -> String {
    if starts.is_empty() {
        return String::new();
    }
    let mut text = format!("{lead} starts or uses these of the repository without asking:\n");
    for one in starts {
        let kind = match one.kind {
            StartKind::Hook => "hook",
            StartKind::Server => "MCP server",
            StartKind::Helper => "helper",
            StartKind::Variable => "variable",
            StartKind::Plugin => "plugin",
            StartKind::Unknown => {
                text += &format!("  {}: Flab can't say all that is in it\n", plain(&one.file));
                continue;
            }
        };
        let runs = one.runs.as_ref().map(|runs| format!(": {}", plain(runs)));
        let runs = runs.unwrap_or_default();
        text += &format!(
            "  {kind} {}{runs} ({})\n",
            plain(&one.name),
            plain(&one.file)
        );
    }
    text
}

fn some(names: &[String]) -> String {
    const SHOWN: usize = 5;
    let mut text = names[..names.len().min(SHOWN)].join(", ");
    if names.len() > SHOWN {
        text += &format!(" and {} more", names.len() - SHOWN);
    }
    text
}

/// One thing that somebody said or did.
pub fn entry(entry: &Map<String, Value>) -> String {
    let get = |name: &str| entry.get(name).and_then(Value::as_str);
    let said = |name: &str| plain_lines(get(name).unwrap_or_default());
    let state = get("state").unwrap_or_default().replace('_', " ");
    let seconds = entry.get("seconds").and_then(Value::as_f64);
    let took = seconds
        .map(|took| format!(", {took} s"))
        .unwrap_or_default();
    // The words are the engine's. The command stands behind them as it is, with what hides in it.
    let title = || {
        let command = get("command").unwrap_or_default();
        let words = indented(&said("title"), "    ");
        if command.is_empty() || get("title") == Some(command) {
            return words;
        }
        format!("{words}: {}", indented(&visible(command), "    "))
    };
    match get("type").unwrap_or_default() {
        "message" => {
            let pictures = entry.get("pictures").and_then(Value::as_array);
            let pictures = pictures.into_iter().flatten().map(|one| {
                let name = plain(one["name"].as_str().unwrap_or("a picture"));
                format!("> [{name}, {} x {}]\n", one["width"], one["height"])
            });
            let pictures: String = pictures.collect();
            format!("> {}\n{pictures}\n", indented(&said("text"), "> "))
        }
        "answer" => format!("{}\n\n", said("text").trim_end()),
        "tool" => {
            let exit = entry.get("exit").and_then(Value::as_i64);
            let exit = exit.filter(|code| *code != 0);
            let exit = exit
                .map(|code| format!(", exit code {code}"))
                .unwrap_or_default();
            let changes = entry.get("changes").and_then(Value::as_array);
            let changes = changes.into_iter().flatten().map(|change| {
                let path = plain(change["path"].as_str().unwrap_or_default());
                format!("    {path} +{} -{}\n", change["added"], change["removed"])
            });
            let changes: String = changes.collect();
            format!("  {} ({state}{exit}{took})\n{changes}\n", title())
        }
        "permission" | "form" => {
            let by = serde_json::from_value(entry.get("by").cloned().unwrap_or_default()).ok();
            let by = self::by(by.as_ref());
            let remembered = entry.contains_key("remembered");
            let before = if remembered {
                " as you said before"
            } else {
                &by
            };
            format!("  Asked: {} ({state}{before})\n\n", title())
        }
        "agent" => format!("  Another agent: {} ({state}{took})\n\n", title()),
        "note" => {
            let what = match get("what").unwrap_or_default() {
                "stopped" => "Stopped",
                "interrupted" => "Interrupted",
                "turn_failed" => "The engine couldn't go on",
                "session_lost" => "The engine doesn't know this conversation any more",
                "no_tools" => "The agent began without Flab's tools",
                "model" => "Model",
                "branch" => "Branch",
                "branch_failed" => "There is no branch",
                "summary" => "Summarized here",
                "limit" => return limit(get("until")),
                other => other,
            };
            match get("text") {
                Some(text) => format!("  {what}: {}\n\n", indented(&plain_lines(text), "    ")),
                None => format!("  {what}\n\n"),
            }
        }
        // Nobody asked for what it thought.
        _ => String::new(),
    }
}

/// That a limit is reached, with the time on this computer's clock until which it counts.
fn limit(until: Option<&str>) -> String {
    let until = until.and_then(|until| until.parse::<Timestamp>().ok());
    let Some(until) = until else {
        return "  The limit is reached\n\n".to_owned();
    };
    let until = until.to_zoned(TimeZone::system());
    format!("  Limit until {}\n\n", until.strftime("%H:%M"))
}

/// What it waits for, and how to go on.
pub fn what_now(conversation: &Conversation) -> String {
    let id = &conversation.summary.reference.id;
    let Some(more) = &conversation.more else {
        return String::new();
    };
    let mut text = String::new();
    for open in &more.open {
        let title = match open.kind {
            Kind::Permission => &open.request["toolCall"]["title"],
            Kind::Form => &open.request["message"],
        };
        let title = plain_lines(title.as_str().unwrap_or_default());
        text += &format!("It asks ({}): {}\n", open.id, indented(&title, "    "));
        let request = if more.open.len() > 1 {
            format!(" --request {}", open.id)
        } else {
            String::new()
        };
        match open.kind {
            Kind::Permission => {
                // The title is what a model says about it. This is what it would do.
                let input = &open.request["toolCall"]["rawInput"];
                let command = input["command"].as_str().map(str::to_owned);
                let input = command.or_else(|| (!input.is_null()).then(|| input.to_string()));
                if let Some(input) = input {
                    text += &format!("    {}\n", indented(&visible(&input), "    "));
                }
                for answer in &open.answers {
                    let answer = json!(answer);
                    let answer = answer.as_str().unwrap_or_default();
                    text += &format!("  flab allow {id} {answer}{request}\n");
                }
            }
            Kind::Form => {
                let fields = &open.request["requestedSchema"]["properties"];
                if !open.only_skip {
                    text += &format!("    {}\n", visible(&fields.to_string()));
                    text += &format!(
                        "  flab allow {id} --form '{{\"<field>\": \"<value>\"}}'{request}\n"
                    );
                }
                text += &format!("  flab allow {id} no{request}\n");
            }
        }
    }
    if more.unread > 0 {
        text += &format!(
            "Lines of said.jsonl that can't be read, so what they say isn't shown or sent: {}\n",
            more.unread
        );
    }
    if let Some(reason) = &conversation.summary.held {
        text += &format!(
            "Your message waits, because it can't be sent: {}\n",
            plain(reason)
        );
    } else if !more.waiting.is_empty() {
        text += &match more.waiting.len() {
            1 => "One message waits\n".to_owned(),
            count => format!("{count} messages wait\n"),
        };
    }
    text += &match conversation.summary.state {
        Some(State::Asking) => String::new(),
        Some(State::Working) => format!("It works. Stop it with: flab stop {id}\n"),
        Some(State::Interrupted) => {
            let reason = plain(more.reason.as_deref().unwrap_or("nobody knows why"));
            format!("It was interrupted: {reason}\nGo on with: flab talk {id} \"<your message>\"\n")
        }
        Some(State::Ready) | None => format!("Go on with: flab talk {id} \"<your message>\"\n"),
    };
    text
}

/// One line of someone else's text.
pub fn plain(text: &str) -> String {
    one_line(&plain_lines(text))
}

/// Someone else's text without what would control the terminal, hide something or turn it around.
pub(crate) fn plain_lines(text: &str) -> String {
    let mut plain = String::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            // Such as `ESC [ 31 m`. The rest of any other code stays, which does nothing.
            '\u{1b}' if rest.next_if_eq(&'[').is_some() => {
                while rest
                    .next_if(|c| ('\u{20}'..='\u{3f}').contains(c))
                    .is_some()
                {}
                rest.next_if(|c| ('\u{40}'..='\u{7e}').contains(c));
            }
            '\n' => plain.push('\n'),
            '\t' => plain.push_str("    "),
            c if c.is_control() || is_hidden(c) => {}
            c => plain.push(c),
        }
    }
    plain
}

/// The same for something to decide about: what is hidden is shown as a code.
fn visible(text: &str) -> String {
    let text = text.chars().map(|c| match c {
        '\n' => "\n".to_owned(),
        c if c.is_control() || is_hidden(c) => c.escape_unicode().to_string(),
        c => c.to_string(),
    });
    text.collect()
}

fn is_hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn indented(text: &str, indent: &str) -> String {
    text.trim_end().replace('\n', &format!("\n{indent}"))
}

fn work_state(state: WorkState) -> &'static str {
    match state {
        WorkState::Open => "open",
        WorkState::Closed => "closed",
    }
}

fn source(source: &Source) -> String {
    let Source {
        kind,
        id,
        url,
        wrote,
        gone,
    } = source;
    let url = url.iter().map(|url| format!(", {url}"));
    let wrote = wrote.map(|wrote| match wrote {
        Wrote::Flab => ", text put together by Flab",
        Wrote::Engine => ", text written by the engine",
        Wrote::Person => ", text written by you",
    });
    let url = url.collect::<String>();
    let gone = if *gone { ", which was deleted" } else { "" };
    format!("{kind} {id}{url}{}{gone}", wrote.unwrap_or_default())
}

fn waiting(waiting: &Waiting) -> String {
    match waiting {
        Waiting::Person { name } => name.clone(),
        Waiting::Deployment { name } => format!("deployment {name}"),
        Waiting::Date { date } => when(date),
        Waiting::Text { text } => text.clone(),
    }
}

/// In the time zone of this machine, like all times here.
fn when(when: &When) -> String {
    match when {
        When::Day(day) => day.strftime("%a %Y-%m-%d").to_string(),
        When::Moment(moment) => {
            let moment = moment.with_time_zone(TimeZone::system());
            moment.strftime("%a %Y-%m-%d %H:%M").to_string()
        }
    }
}

fn visit(visit: &Visit) -> [String; 4] {
    let state = match (&visit.outcome, visit.state) {
        (Some(outcome), _) => outcome,
        (None, VisitState::Running) => "running",
        (None, VisitState::Waiting) => "waiting",
        (None, VisitState::Finished) => "no outcome",
        (None, VisitState::Unknown) => "unknown",
    };
    // The first one is the agent of the stage itself.
    let agents = match visit.agents.len().saturating_sub(1) {
        0 => None,
        1 => Some("1 subagent".to_owned()),
        count => Some(format!("{count} subagents")),
    };
    let checks = visit.evidence.iter().filter_map(check);
    let without = visit
        .without_tools
        .then(|| "without Flab's tools".to_owned());
    let more: Vec<_> = without.into_iter().chain(agents).chain(checks).collect();
    [
        visit.stage.clone(),
        state.to_owned(),
        visit.seconds.map(seconds).unwrap_or_default(),
        more.join(", "),
    ]
}

fn answer(answered: &Answered) -> [String; 3] {
    let given = &answered.answer;
    let message = given.message.as_deref().map(one_line);
    [
        answered.question.stage.clone(),
        format!("{}{}", given.answer, by(given.by.as_ref())),
        message.unwrap_or_default(),
    ]
}

/// Says only what Flab knows, to go after what was done.
fn by(asker: Option<&Asker>) -> String {
    let Some(Asker { who, through }) = asker else {
        return String::new();
    };
    match (who, through) {
        (Who::Person, _) => " on Flab's page".to_owned(),
        (Who::Tool { claimed_name }, _) => {
            format!(" on Flab's page, which named the tool {claimed_name}")
        }
        (Who::Agent(Worker::Turn(turn)), _) => format!(" by the agent of run {}", turn.run),
        (Who::Agent(Worker::Conversation { conversation }), _) => {
            format!(" by an agent in conversation {conversation}")
        }
        (Who::Account, Some(Through::Command)) => " with a command".to_owned(),
        (Who::Account, _) => " by a program with Flab's token".to_owned(),
        (Who::Flab, _) => " by Flab".to_owned(),
    }
}

fn check(evidence: &Evidence) -> Option<String> {
    let About::Check { name, status, .. } = &evidence.about else {
        return None;
    };
    let status = match status {
        Status::Passed => "passed",
        Status::Failed => "failed",
        Status::Unknown => "has no result",
    };
    Some(format!("{name} {status}"))
}

/// The first few files and how many more, for a warning next to the question.
fn warning_text(files: &[FileWarning]) -> String {
    const SHOWN: usize = 3;
    let mut parts: Vec<String> = files
        .iter()
        .take(SHOWN)
        .map(|file| {
            let kind = if file.binary { "binary" } else { "large" };
            let size = file
                .size
                .map_or_else(|| "unknown size".to_owned(), size_words);
            format!("{} ({}: {})", file.name, kind, size)
        })
        .collect();
    let more = files.len().saturating_sub(SHOWN);
    if more > 0 {
        parts.push(format!("and {more} more"));
    }
    format!("Warning: the result has {}", parts.join(", "))
}

/// What happened in the visit that led to a limit question, shown next to it.
fn context_text(entries: &[ContextEntry]) -> String {
    let mut text = String::new();
    for entry in entries {
        text += &format!("\nLast time `{}`:\n", entry.stage);
        if let Some(said) = &entry.said {
            let shortened = if said.shortened {
                let full = said
                    .full_at
                    .as_deref()
                    .map(|path| format!(" The whole text is at {path}."))
                    .unwrap_or_default();
                format!(" (shortened{full})")
            } else {
                String::new()
            };
            text += &format!("  It said:{shortened}\n");
            for line in said.text.lines() {
                text += &format!("    {line}\n");
            }
        }
        for check in &entry.failed_checks {
            let shortened = if check.output.shortened {
                let full = check
                    .output
                    .full_at
                    .as_deref()
                    .map(|path| format!(" The whole output is at {path}."))
                    .unwrap_or_default();
                format!(" (shortened{full})")
            } else {
                String::new()
            };
            text += &format!("  Check `{}` failed{shortened}:\n", check.name);
            for line in check.output.text.lines() {
                text += &format!("    {line}\n");
            }
        }
    }
    text
}

/// Like `8.6 MB` or `42 KB`.
fn size_words(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1_000.0)
    } else {
        format!("{bytes} bytes")
    }
}

fn state(state: &run::State) -> &'static str {
    match state {
        run::State::Queued => "queued",
        run::State::Running => "running",
        run::State::Waiting { .. } => "waiting",
        run::State::Unknown => "unknown",
        run::State::Finished { result, .. } => match result {
            RunResult::Succeeded => "succeeded",
            RunResult::Failed => "failed",
            RunResult::Cancelled => "cancelled",
        },
    }
}

fn usage(usage: &Usage) -> String {
    let nothing = usage
        .tokens
        .as_ref()
        .is_some_and(|tokens| tokens.total == 0);
    if nothing && usage.cost.is_none() && !usage.incomplete {
        return seconds(usage.seconds);
    }
    let tokens = match &usage.tokens {
        Some(tokens) => format!("{} tokens in and {} out", tokens.input, tokens.output),
        None => "an unknown number of tokens".to_owned(),
    };
    let cost = match &usage.cost {
        Some(cost) => format!("{:.2} {}", cost.amount, cost.currency),
        None => "unknown cost".to_owned(),
    };
    let more = if usage.incomplete { ", or more" } else { "" };
    format!("{tokens}, {cost}{more}, {}", seconds(usage.seconds))
}

fn seconds(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, 0, seconds) => format!("{seconds} s"),
        (0, minutes, seconds) => format!("{minutes} min {seconds} s"),
        (hours, minutes, _) => format!("{hours} h {minutes} min"),
    }
}

/// In the time zone of this machine.
fn time(time: Timestamp) -> String {
    let time = time.to_zoned(TimeZone::system());
    time.strftime("%Y-%m-%d %H:%M").to_string()
}

/// `feature@4f1c2ab` instead of the full hash.
fn short(factory: &str) -> String {
    match factory.split_once('@') {
        Some((name, commit)) => format!("{name}@{}", cut(commit)),
        None => factory.to_owned(),
    }
}

fn cut(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

fn or_unknown(text: Option<&str>) -> String {
    text.unwrap_or("?").to_owned()
}

fn one_line(text: &str) -> String {
    text.replace('\n', " ")
}

/// Aligns columns. The last one may be of any length.
fn table<const N: usize>(indent: &str, rows: Vec<[String; N]>) -> String {
    let mut widths = [0; N];
    for row in &rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.chars().count());
        }
    }
    let mut text = String::new();
    for row in rows {
        let cells = row.iter().zip(widths);
        let cells: Vec<_> = cells
            .map(|(cell, width)| format!("{cell:width$}"))
            .collect();
        text += &format!("{indent}{}\n", cells.join("  ").trim_end());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use flab_core::model::{FailedCheck, ShownText};

    #[test]
    fn warning_text_shows_first_three_and_how_many_more() {
        let files = vec![
            FileWarning {
                name: "a.bin".to_owned(),
                size: Some(1_000_000),
                binary: true,
            },
            FileWarning {
                name: "b.bin".to_owned(),
                size: Some(2_000_000),
                binary: true,
            },
            FileWarning {
                name: "c.bin".to_owned(),
                size: Some(3_000_000),
                binary: true,
            },
            FileWarning {
                name: "d.bin".to_owned(),
                size: Some(4_000_000),
                binary: true,
            },
            FileWarning {
                name: "e.bin".to_owned(),
                size: Some(5_000_000),
                binary: true,
            },
        ];
        let text = warning_text(&files);
        assert!(text.contains("a.bin"));
        assert!(text.contains("b.bin"));
        assert!(text.contains("c.bin"));
        assert!(!text.contains("d.bin"));
        assert!(!text.contains("e.bin"));
        assert!(text.contains("and 2 more"));
    }

    #[test]
    fn test_context_text_formats_said() {
        let entries = vec![ContextEntry {
            stage: "build".to_string(),
            said: Some(ShownText {
                text: "Hello world".to_string(),
                shortened: false,
                full_at: None,
            }),
            failed_checks: vec![],
        }];

        let text = context_text(&entries);
        assert!(text.contains("Last time `build`"));
        assert!(text.contains("It said"));
        assert!(text.contains("Hello world"));
    }

    #[test]
    fn test_context_text_shows_shortened_notice() {
        let entries = vec![ContextEntry {
            stage: "test".to_string(),
            said: Some(ShownText {
                text: "Long text...".to_string(),
                shortened: true,
                full_at: Some("output.txt".to_string()),
            }),
            failed_checks: vec![],
        }];

        let text = context_text(&entries);
        assert!(text.contains("(shortened"));
        assert!(text.contains("The whole text is at output.txt."));
    }

    #[test]
    fn test_context_text_formats_failed_checks() {
        let entries = vec![ContextEntry {
            stage: "lint".to_string(),
            said: None,
            failed_checks: vec![FailedCheck {
                name: "clippy".to_string(),
                output: ShownText {
                    text: "error: unused variable".to_string(),
                    shortened: false,
                    full_at: None,
                },
            }],
        }];

        let text = context_text(&entries);
        assert!(text.contains("Check `clippy` failed"));
        assert!(text.contains("error: unused variable"));
    }

    #[test]
    fn a_limit_is_said_with_its_time_on_this_clock() {
        let until = "2026-12-24T15:00:00Z";
        let time: Timestamp = until.parse().expect("it is a time");
        let time = time.to_zoned(TimeZone::system()).strftime("%H:%M");
        assert_eq!(limit(Some(until)), format!("  Limit until {time}\n\n"));
        assert_eq!(limit(None), "  The limit is reached\n\n");
    }

    #[test]
    fn test_context_text_returns_empty_for_no_entries() {
        let text = context_text(&[]);
        assert_eq!(text, "");
    }
}
