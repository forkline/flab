//! `flab check` runs a connector in TypeScript or WebAssembly against the answers in its `recorded.json`, so that
//! its author can test it without a server, a program or a token. See
//! `docs/connectors.md#record-what-the-server-answers`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use flab_build::Builder;
use flab_core::tickets::{CHANGE_FIELDS, FIELDS, Printed, clean};
use flab_extension::{
    Code, Failed, Got, Host, How, Job, Limits, Programs, Ran, Reach, Reason, Recorded, Run, Secret,
    Settings,
};
use flab_factory::TOOL_FILE;
use flab_factory::{By, Connection, Connector, Problem, Report, closest, code_files, is_compiled};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use url::Url;

use super::compare;
use super::stale::{self, Stale};

/// The file next to `extension.yaml`.
const FILE: &str = "recorded.json";
const LARGEST: u64 = 16_000_000;
/// Stands for every token, so that no file with one is ever read.
const TOKEN: &str = "recorded-made-up-token";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    /// What a connection would say. A secret one only has to be there: no file is read.
    #[serde(default)]
    settings: BTreeMap<String, String>,
    #[serde(default)]
    answers: Vec<Answer>,
    /// A part of the problem that it has to end with.
    problem: Option<String>,
    /// The tickets that should come out, in this order, each with the fields that are compared.
    tickets: Option<Vec<Map<String, Value>>>,
    /// The `count` that it should say.
    count: Option<usize>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    /// The address that is asked, for `fetch`.
    fetch: Option<String>,
    method: Option<String>,
    /// What has to be sent, if that tells two questions apart. JSON counts by what it says, as a
    /// text or written out here.
    body: Option<Value>,
    status: Option<u16>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// The program and its arguments, for `run`.
    run: Option<Vec<String>>,
    code: Option<i32>,
    #[serde(default)]
    errors: String,
    /// What comes back, as it is.
    text: Option<String>,
    /// The same as JSON.
    json: Option<Value>,
}

impl Answer {
    /// What it is recorded for, as far as it says.
    fn asked(&self) -> Option<String> {
        match (&self.fetch, &self.run) {
            (Some(url), _) => Some(format!("{} {url}", self.method.as_deref().unwrap_or("GET"))),
            (None, Some(words)) => Some(format!("run {}", json!(words))),
            (None, None) => None,
        }
    }

    fn output(&self) -> Vec<u8> {
        match (&self.text, &self.json) {
            (Some(text), _) => text.clone().into_bytes(),
            (None, Some(json)) => json.to_string().into_bytes(),
            (None, None) => Vec::new(),
        }
    }
}

/// Whether what was sent is what is recorded: the same JSON, however it is written, or else the
/// same text.
fn is_same_body(recorded: &Value, sent: &[u8]) -> bool {
    let json = |text: &[u8]| serde_json::from_slice::<Value>(text).ok();
    let recorded = match recorded {
        Value::String(text) if text.as_bytes() == sent => return true,
        Value::String(text) => json(text.as_bytes()),
        other => Some(other.clone()),
    };
    recorded.is_some() && recorded == json(sent)
}

/// The answers of one case, and what was asked that has none.
#[derive(Debug)]
struct Answers {
    answers: Vec<Answer>,
    missing: Mutex<Vec<String>>,
    /// Which of the answers were asked for.
    used: Mutex<HashSet<usize>>,
}

impl Answers {
    /// The first answer that fits, which is now one that was asked for.
    fn take(&self, fits: impl Fn(&Answer) -> bool) -> Option<&Answer> {
        let at = self.answers.iter().position(fits)?;
        let mut used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        used.insert(at);
        self.answers.get(at)
    }

    fn unused(&self) -> Vec<&Answer> {
        let used = self.used.lock().unwrap_or_else(PoisonError::into_inner);
        let all = self.answers.iter().enumerate();
        all.filter(|(at, _)| !used.contains(at))
            .map(|(_, answer)| answer)
            .collect()
    }

    fn missing(&self, what: String) -> Failed {
        let message = format!("There is no recorded answer for {what}.");
        let mut missing = self.missing.lock().unwrap_or_else(PoisonError::into_inner);
        missing.push(what);
        Failed::new(Reason::Network, message)
    }
}

impl Recorded for Answers {
    fn fetch(&self, method: &str, url: &Url, body: &[u8]) -> Result<Got, Failed> {
        let found = self.take(|one| {
            let same_address = |it: &String| Url::parse(it).is_ok_and(|it| it == *url);
            one.fetch.as_ref().is_some_and(same_address)
                && one.method.as_deref().unwrap_or("GET") == method
                && one.body.as_ref().is_none_or(|it| is_same_body(it, body))
        });
        let found = found.ok_or_else(|| self.missing(format!("{method} {url}")))?;
        let headers = found.headers.iter();
        Ok(Got {
            status: found.status.unwrap_or(200),
            url: url.to_string(),
            headers: headers
                .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
                .collect(),
            body: found.output(),
        })
    }

    fn run(&self, run: &Run) -> Result<Ran, Failed> {
        let words: Vec<_> = std::iter::once(&run.program)
            .chain(&run.args)
            .cloned()
            .collect();
        let found = self.take(|one| one.run.as_ref() == Some(&words));
        let found = found.ok_or_else(|| self.missing(format!("run {}", json!(words))))?;
        Ok(Ran {
            code: Some(found.code.unwrap_or(0)),
            output: found.output(),
            errors: found.errors.clone().into_bytes(),
        })
    }
}

/// What one case gave.
#[derive(Debug, Serialize)]
pub struct Outcome {
    connector: PathBuf,
    case: String,
    tickets: Vec<String>,
    notes: Vec<String>,
    /// The problem that it ended with.
    problem: Option<String>,
    /// What it wrote for its author, if something was wrong.
    #[serde(skip_serializing_if = "String::is_empty")]
    log: String,
    /// The problems of the report say what is wrong with it.
    #[serde(skip)]
    failed: bool,
}

impl Outcome {
    /// Whether the line about it says something that no problem says.
    pub fn has_more_to_say(&self) -> bool {
        !self.failed || !self.log.is_empty()
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, “{}”: ", self.connector.display(), self.case)?;
        if !self.log.is_empty() {
            let log = self.log.replace('\n', "\n  | ");
            writeln!(f, "the connector wrote:\n  | {log}")?;
            write!(f, "  ")?;
        }
        if self.failed {
            return write!(f, "see above");
        }
        if let Some(problem) = &self.problem {
            return write!(f, "it says “{problem}”");
        }
        match self.tickets.len() {
            0 => write!(f, "no tickets"),
            1 => write!(f, "1 ticket ({})", self.tickets[0]),
            count => write!(f, "{count} tickets ({})", self.tickets.join(", ")),
        }?;
        for note in &self.notes {
            write!(f, ", and it notes “{note}”")?;
        }
        Ok(())
    }
}

/// The code of a connector, as it would run. A component is read as it is, and TypeScript is built.
async fn code_of(
    builder: &Builder,
    folder: &Path,
    shown: &Path,
    main: &str,
) -> anyhow::Result<Result<Code, Vec<Problem>>> {
    if is_compiled(main) {
        // The same files that Flab would take, so with the same limits.
        let files = code_files("", Some(folder));
        let component = files.and_then(|mut files| {
            files
                .remove(main)
                .ok_or_else(|| format!("{main} isn't a file of the connector."))
        });
        return Ok(component.map(Code::WebAssembly).map_err(|message| {
            vec![Problem {
                file: shown.join(main),
                line: None,
                message,
                fix: "Keep only the connector in its folder.".to_owned(),
            }]
        }));
    }
    let out = tempfile::tempdir()?;
    if let Err(problems) = builder
        .build_connector(folder, main, Some(out.path()))
        .await
    {
        let problems = problems.into_iter().map(|mut one| {
            one.file = shown.join(&one.file);
            one
        });
        return Ok(Err(problems.collect()));
    }
    Ok(Ok(Code::TypeScript {
        code: fs::read_to_string(out.path().join("main.js"))?,
        map: fs::read(out.path().join("main.js.map")).ok(),
    }))
}

/// The words that start Flab's own process for code.
fn sandbox() -> std::io::Result<Vec<OsString>> {
    Ok(vec![std::env::current_exe()?.into(), "sandbox".into()])
}

/// Builds each connector in TypeScript, and runs it against its recorded answers. Mistakes go into
/// the report.
pub async fn run(report: &mut Report) -> anyhow::Result<(Vec<Outcome>, Vec<String>)> {
    let builder = crate::tools::builder(None)?;
    let mut outcomes = Vec::new();
    let mut notes = Vec::new();
    for (folder, connector) in std::mem::take(&mut report.valid_connectors) {
        let Some(By::Code { main, .. }) = connector.provides.values().map(|one| &one.by).next()
        else {
            continue;
        };
        if connector.provides.contains_key("flab/agent") {
            notes.push(format!(
                "{}: it gives agents, and `flab check` can't try those with recorded answers yet.",
                label_of(&folder, &folder)
            ));
            continue;
        }
        // `./main.ts` reads better as `main.ts`.
        let shown = folder.strip_prefix(".").unwrap_or(&folder).to_owned();
        let label = label_of(&folder, &shown);
        if is_compiled(main) {
            match stale::look(&folder, &shown, main) {
                // What runs isn't the code that is there, so its cases would say nothing.
                Some(Stale::Wrong(problem)) => {
                    report.problems.push(*problem);
                    continue;
                }
                Some(Stale::Perhaps(note)) => notes.push(format!("{label}: {note}")),
                None => {}
            }
        }
        let code = match code_of(&builder, &folder, &shown, main).await? {
            Ok(code) => code,
            Err(problems) => {
                report.problems.extend(problems);
                continue;
            }
        };
        let cases = match read(&folder, &shown) {
            Ok(cases) => cases,
            Err(problem) => {
                report.problems.push(*problem);
                continue;
            }
        };
        if cases.is_empty() {
            notes.push(format!(
                "{label}: {FILE} has no cases, so nothing of the connector ran. Record what the \
                 server answers there."
            ));
        }
        // No case runs it, so a file that can't run would pass.
        if cases.is_empty()
            && let Code::WebAssembly(component) = &code
            && let Err(trouble) = Host::new(sandbox()?).compile(component.clone()).await
        {
            report.problems.push(Problem {
                file: shown.join(main),
                line: None,
                message: clean(&trouble.problem, false),
                fix: "Build the component again.".to_owned(),
            });
        }
        // The same mistake in several cases is said once.
        let mut wrong: Vec<(String, String, Vec<String>)> = Vec::new();
        let mut add = |case: &str, message: String, fix: String| {
            let same = |it: &&mut (String, String, Vec<String>)| it.0 == message && it.1 == fix;
            match wrong.iter_mut().find(same) {
                Some(found) => found.2.push(case.to_owned()),
                None => wrong.push((message, fix, vec![case.to_owned()])),
            }
        };
        let mut uncompared = Vec::new();
        let mut fields = BTreeSet::new();
        for case in &cases {
            if case.tickets.is_none() && case.problem.is_none() {
                uncompared.push(format!("“{}”", case.name));
            }
            match one(&connector, &code, case).await {
                Ok((outcome, problems, unknown)) => {
                    for (message, fix) in problems {
                        add(&case.name, message, fix);
                    }
                    fields.extend(unknown);
                    outcomes.push(Outcome {
                        connector: label.clone().into(),
                        ..outcome
                    });
                }
                Err(message) => add(&case.name, message, "Repair what is recorded.".to_owned()),
            }
        }
        for (message, fix, names) in wrong {
            let names: Vec<_> = names.iter().map(|name| format!("“{name}”")).collect();
            report.problems.push(Problem {
                // What has to change for this is in the connector's own file.
                file: shown.join(if message.contains("changes things") {
                    TOOL_FILE
                } else {
                    FILE
                }),
                line: None,
                message: format!("{}: {message}", names.join(", ")),
                fix,
            });
        }
        for field in fields {
            match meant(&field) {
                // Most likely a slip. A newer Flab may know more fields, but hardly one so close.
                Some(near) => report.problems.push(Problem {
                    file: shown.join(main),
                    line: None,
                    message: format!("A ticket has `{field}`, which Flab doesn’t read."),
                    fix: format!("Did you mean `{near}`?"),
                }),
                None => notes.push(format!(
                    "{label}: a ticket has `{field}`, which Flab doesn’t read. What only your \
                     tracker has goes into `more`."
                )),
            }
        }
        if !uncompared.is_empty() {
            notes.push(format!(
                "{label}: nobody compared the tickets of {}. Write what should come out into the \
                 case, such as `\"tickets\": [{{\"id\": \"shop#7\", \"state\": \"open\"}}]`.",
                uncompared.join(", ")
            ));
        }
    }
    Ok((outcomes, notes))
}

/// What the folder is called in a line: `.` says nothing.
fn label_of(folder: &Path, shown: &Path) -> String {
    if !shown.as_os_str().is_empty() && shown != Path::new(".") {
        return shown.display().to_string();
    }
    let real = folder.canonicalize().ok();
    let name = real.as_deref().and_then(Path::file_name);
    name.map_or_else(|| ".".to_owned(), |it| it.to_string_lossy().into_owned())
}

/// The cases of a connector. None if it has no file with them.
fn read(folder: &Path, shown: &Path) -> Result<Vec<Case>, Box<Problem>> {
    let file = folder.join(FILE);
    let wrong = |line: Option<usize>, message: String| {
        Box::new(Problem {
            file: shown.join(FILE),
            line,
            message,
            fix: "Write it as `[{\"name\": …, \"settings\": {…}, \"answers\": [{\"fetch\": …, \
                  \"json\": …}]}]`."
                .to_owned(),
        })
    };
    let Ok(about) = fs::metadata(&file) else {
        return Ok(Vec::new());
    };
    if !about.is_file() || about.len() > LARGEST {
        return Err(wrong(
            None,
            "This isn't a file of at most 16 MB.".to_owned(),
        ));
    }
    let text = fs::read_to_string(&file).map_err(|error| wrong(None, error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| wrong(Some(error.line()), format!("{error}.")))
}

const REPAIR: &str = "Repair the connector or what is recorded.";

/// What to do about a problem that a case ended with. These are the mistakes that are made first.
fn advice(problem: &str) -> &'static str {
    let says = |words: &[&str]| words.iter().any(|it| problem.contains(it));
    if says(&["isn’t one of its servers"]) {
        "Add the server under `talks-to` in extension.yaml, or ask only the server of a setting."
    } else if says(&["changes things"]) {
        "Ask with `GET`, or, if the server only takes `POST`, write `changes: true` in \
         extension.yaml; then the person is asked."
    } else if says(&["nothing of WASI"]) {
        "Build it for `wasm32-unknown-unknown`, such as with `sh build.sh`."
    } else if says(&["module of WebAssembly"]) {
        "`sh build.sh` makes the component."
    } else if says(&["there is no setting", "There is no setting"]) {
        "Use a name that `settings` in extension.yaml declares, or add it there."
    } else if says(&["missing field"]) {
        "Compare the struct with `json` of that answer in recorded.json. If the server calls it \
         otherwise, name that with `#[serde(rename = \"…\")]`."
    } else if says(&["SyntaxError", "isn’t what the connector expects"]) {
        "Compare what the code reads with `json` or `text` of that answer in recorded.json."
    } else if says(&[
        "not iterable",
        "of undefined",
        "of null",
        "answered undefined",
    ]) {
        "The code expects something else than it got. Is an `await` missing, or is a name wrong? \
         Compare with recorded.json, and `console.log` shows a value."
    } else {
        REPAIR
    }
}

/// What to do about a question without an answer, with those that are recorded.
fn for_missing(what: &str, answers: &[Answer]) -> String {
    let recorded: Vec<_> = answers.iter().filter_map(Answer::asked).collect();
    let mut fix = "Add it to the `answers` of this case in recorded.json, or repair what the code \
                   asks."
        .to_owned();
    let has_body = |one: &Answer| one.body.is_some() && one.asked().is_some_and(|it| it == what);
    if answers.iter().any(has_body) {
        fix.push_str(" One is recorded for it with another `body` than the code sent.");
    }
    if what.contains("undefined") {
        fix.push_str(" `undefined` in it means that the name of a setting or a field is wrong.");
    }
    if !recorded.is_empty() {
        fix.push_str(&format!(
            " Recorded: {}.",
            clean(&recorded.join(", "), false)
        ));
    }
    fix
}

/// The field of a ticket that a name which Flab doesn't know was probably meant to be.
fn meant(name: &str) -> Option<String> {
    match name.strip_prefix("changes.") {
        Some(name) => closest(name, &CHANGE_FIELDS).map(|it| format!("changes.{it}")),
        None => closest(name, &FIELDS).map(str::to_owned),
    }
}

/// Runs one case. The error is about the case itself, and the problems about what came of it.
async fn one(
    connector: &Connector,
    code: &Code,
    case: &Case,
) -> Result<(Outcome, Vec<(String, String)>, BTreeSet<String>), String> {
    // The same checks and the same usual values as for a connection.
    let connection = Connection {
        lacks: Vec::new(),
        usual: BTreeSet::new(),
        uses: "it".to_owned(),
        title: "It".to_owned(),
        settings: case.settings.clone(),
    };
    let connection = Connection::parse(&connection.write(None), Path::new(FILE), &["it"], |_| {
        Some(connector.clone())
    })
    .map_err(|problems| {
        let said = problems
            .iter()
            .map(|one| format!("{} {}", one.message, one.fix));
        said.collect::<Vec<_>>().join(" ")
    })?;
    // A case is asked like a connection, so it has to say all that is needed.
    if let Some(name) = connection.lacks.first() {
        return Err(format!(
            "The setting `{name}` is missing. Add it to the case."
        ));
    }
    // As for a connection that is asked: all that are declared, with the usual ones for those
    // that the case leaves out.
    let (by_author, by_person): (BTreeMap<_, _>, BTreeMap<_, _>) = connection
        .settings
        .into_iter()
        .partition(|(name, _)| connection.usual.contains(name));
    let settings = Settings {
        by_person: by_person.clone(),
        by_author,
    };
    let mut tokens = Vec::new();
    for (name, setting) in &connector.settings {
        if let Some(how) = &setting.secret
            && by_person.contains_key(name)
        {
            tokens.push((name, how));
        }
    }
    let refused = |trouble: flab_extension::Trouble| clean(&trouble.to_string(), false);
    let reach = Reach::new(&connector.talks_to, &settings).map_err(refused)?;
    let mut secrets = Vec::new();
    for (name, how) in tokens {
        let how = How {
            server: how.server.clone(),
            header: how.header.clone(),
            form: how.form.clone(),
        };
        secrets.push(Secret::new(name, TOKEN, &how, &settings).map_err(refused)?);
    }
    let mut programs = Programs::default();
    for (name, _) in &connector.runs {
        // Never started: what is recorded answers.
        programs.found.insert(name.clone(), PathBuf::new());
    }
    let answers = Arc::new(Answers {
        answers: case.answers.clone(),
        missing: Mutex::default(),
        used: Mutex::default(),
    });
    let job = Job {
        code: code.clone(),
        give: "flab/ticket".to_owned(),
        settings,
        reach,
        secrets,
        changes: connector.changes,
        programs,
        limits: Limits::default(),
        kept: None,
        about: None,
        find: Vec::new(),
        change: None,
    };
    let sandbox = sandbox().map_err(|error| error.to_string())?;
    let host = Host::new(sandbox).with_recorded(answers.clone());
    let mut printed = Printed::default();
    // Which ticket each line is, counted from 1, to name one without an `id`.
    let mut places = BTreeMap::new();
    let (mut line_number, mut ticket_number) = (0, 0);
    let finished = host
        .ask(&job, |line| {
            line_number += 1;
            let read = serde_json::from_slice::<Map<String, Value>>(line);
            if read.is_ok_and(|it| it.contains_key("ticket")) {
                ticket_number += 1;
                places.insert(line_number, ticket_number);
            }
            printed.line(line);
        })
        .await;

    let problem = printed.trouble.as_ref().map(|it| it.problem.clone());
    let problem = problem.or_else(|| {
        let trouble = finished.end.as_ref().err();
        trouble.map(|trouble| clean(&trouble.problem, false))
    });
    let mut wrong = Vec::new();
    let mut missing = HashSet::new();
    for what in answers
        .missing
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
    {
        if missing.insert(what.clone()) {
            wrong.push((
                format!(
                    "It asked for {}, and there is no recorded answer.",
                    clean(what, false)
                ),
                for_missing(what, &case.answers),
            ));
        }
    }
    for one in &printed.wrong {
        let which = match (&one.id, places.get(&one.line)) {
            (Some(id), _) => format!("Ticket {id}"),
            (None, Some(1)) => "The first ticket".to_owned(),
            (None, Some(number)) => format!("Ticket number {number}"),
            (None, None) => "A line that it gave".to_owned(),
        };
        let mut message = format!("{which}: {}", one.message);
        if one.message.ends_with("is missing.") {
            message.push_str(" Your code gave nothing for it.");
        }
        wrong.push((
            message,
            "A ticket needs `id`, `title` and `url` as texts, and `state` as `open` or `closed`. \
             Compare the names in the code with those of the recorded answer."
                .to_owned(),
        ));
    }
    let is_as_expected = match (&case.problem, &problem) {
        (Some(expected), Some(problem)) => problem.contains(expected),
        (Some(_), None) => false,
        (None, problem) => problem.is_none(),
    };
    // A mistake of the code says the same whatever the case expects.
    let is_mistake = problem.as_deref().is_some_and(|it| {
        it.starts_with("The connector has a mistake")
            || it.starts_with("The extension failed")
            || it.contains("changes things")
    });
    match (&case.problem, &problem) {
        _ if is_as_expected => {}
        // What is missing says it already.
        _ if !missing.is_empty() => {}
        (Some(expected), _) if !is_mistake => {
            let says = problem
                .as_ref()
                .map_or("no problem".to_owned(), |it| format!("“{it}”"));
            let fix = problem.as_deref().map_or(REPAIR, advice);
            wrong.push((
                format!("It should say “{expected}”, and says {says}."),
                fix.to_owned(),
            ));
        }
        (_, Some(problem)) => wrong.push((
            format!("The connector says: “{problem}”"),
            advice(problem).to_owned(),
        )),
        (_, None) => {}
    }
    // What came out is only worth comparing if all of it was read and it ended as it should.
    if is_as_expected && missing.is_empty() && printed.wrong.is_empty() {
        for message in compare::tickets(case.tickets.as_deref(), case.count, &printed) {
            wrong.push((
                message,
                "Repair the connector, or what the case expects.".to_owned(),
            ));
        }
    }
    if is_as_expected && missing.is_empty() {
        for answer in answers.unused() {
            let what = answer.asked().unwrap_or_else(|| "nothing".to_owned());
            wrong.push((
                format!(
                    "The answer for {} is recorded, and was never asked for.",
                    clean(&what, false)
                ),
                "Ask for it in the code, such as the next page, or remove it from the case. If two \
                 answers are for the same address, the second is never used: keep one of them."
                    .to_owned(),
            ));
        }
    }
    // Of a panic in Rust, the problem says it all, and the rest is the engine's.
    let is_panic = problem
        .as_deref()
        .is_some_and(|it| it.starts_with("The connector has a mistake"));
    let log = if wrong.is_empty() || is_panic {
        String::new()
    } else {
        clean(finished.log.trim_end(), true)
    };
    let ids = printed.tickets.iter().map(|ticket| ticket.id.clone());
    let outcome = Outcome {
        connector: PathBuf::new(),
        case: case.name.clone(),
        tickets: ids.collect(),
        notes: printed.notes.clone(),
        problem,
        log,
        failed: !wrong.is_empty(),
    };
    Ok((outcome, wrong, printed.unknown))
}
