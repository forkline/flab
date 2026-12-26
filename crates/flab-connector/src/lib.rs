//! What a connector of Flab in Rust is written with: the same as `@forkline/flab-connector` in TypeScript.
//!
//! ```ignore
//! use flab_connector::{Flab, Problem, State, Ticket, connector};
//!
//! connector!(tickets);
//!
//! fn tickets(flab: &Flab) -> Result<(), Problem> {
//!     let answer = flab.fetch(format!("{}/issues", flab.setting("server")))?;
//!     if !answer.ok() {
//!         return Err(Problem::new(
//!             format!("The tracker answered {}.", answer.status),
//!             "Look at the connection.",
//!         ));
//!     }
//!     flab.ticket(Ticket::new("1", "Receipts are off", "https://tasks.example/1", State::Open));
//!     Ok(())
//! }
//! ```
//!
//! It reads and writes the lines of Flab's contract, so that a connector doesn't have to.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Serialize;
use serde::de::DeserializeOwned;
pub use serde_json::{Value, json};

/// The two functions that a component gets from Flab, and the one that it has.
#[doc(hidden)]
#[allow(unsafe_code)]
pub mod bindings {
    wit_bindgen::generate!({
        inline: r#"
            package flab:extension@1.0.0;

            world extension {
                import say: func(line: string);
                import hear: func() -> option<string>;
                export run: func() -> result;
            }
        "#,
        pub_export_macro: true,
        default_bindings_module: "flab_connector::bindings",
    });
}

/// Says which function is the connector. It gets [`Flab`] and returns `Result<(), Problem>`.
#[macro_export]
macro_rules! connector {
    ($main:path) => {
        struct FlabConnector;

        impl $crate::bindings::Guest for FlabConnector {
            fn run() -> Result<(), ()> {
                $crate::run($main)
            }
        }

        $crate::bindings::export!(FlabConnector with_types_in $crate::bindings);
    };
}

/// Why there is nothing, and what the person can do. Return it as the error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub problem: String,
    pub todo: String,
}

impl Problem {
    pub fn new(problem: impl Into<String>, todo: impl Into<String>) -> Self {
        Self {
            problem: problem.into(),
            todo: todo.into(),
        }
    }
}

/// Why a question to Flab has no answer. `?` makes a [`Problem`] of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// `refused`, `late`, `large`, `network` or `unknown`.
    pub why: String,
    pub message: String,
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Failed {}

impl From<Failed> for Problem {
    fn from(failed: Failed) -> Self {
        let todo = match failed.why.as_str() {
            "network" | "late" => "Look at the connection, or try again later.",
            "large" => "Choose fewer things in the connection.",
            _ => "Tell its author.",
        };
        Self::new(failed.message, todo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Open,
    Closed,
}

/// Why a ticket is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Done,
    NotPlanned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Waiting,
    Approved,
    ChangesWanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Checks {
    None,
    Running,
    Passed,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Type {
    Issue,
    /// Such as a pull request.
    Change,
}

/// Who wrote something, as the person sees it. A bot is what the tracker calls one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    You,
    Team,
    Outside,
    Bot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Answered {
    Yes,
    No,
}

/// What would solve a ticket, such as a pull request. What is `None` is not known.
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub id: String,
    pub url: String,
    pub state: ChangeState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checks: Option<Checks>,
    /// Whether the one who is signed in made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<bool>,
    /// Whether the one who is signed in is asked for a review.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks_me: Option<bool>,
}

impl Change {
    pub fn new(id: impl Into<String>, url: impl Into<String>, state: ChangeState) -> Self {
        Self {
            id: id.into(),
            url: url.into(),
            state,
            draft: None,
            review: None,
            checks: None,
            mine: None,
            asks_me: None,
        }
    }
}

/// A ticket. What is `None` is shown as not known. An empty list, and `Some(None)` as the milestone,
/// say that there is none.
///
/// ```ignore
/// Ticket { people: Some(vec![]), ..Ticket::new(id, title, url, State::Open) }
/// ```
#[derive(Clone, Debug, Serialize)]
pub struct Ticket {
    pub id: String,
    pub title: String,
    pub url: String,
    pub state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Reason>,
    /// Where it is, such as a repository.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<String>,
    /// Who has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub people: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<Option<String>>,
    /// With the zone, such as `2026-12-24T09:30:00Z`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed: Option<String>,
    /// As Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changes: Option<Vec<Change>>,
    /// What only this tracker has, as `json!({"myTracker": {"points": 3}})`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<Value>,
    // The facts. Say only what you saw.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<Type>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// Who opened it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Who>,
    /// Who wrote the last comment or review that wasn't a bot's, so never [`Who::Bot`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_from: Option<Who>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_at: Option<String>,
    /// Whether a person of the team has ever written. `No` only if you saw all that was written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<Answered>,
    /// The first word after the last one of you or the team, the opening included.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unanswered_since: Option<String>,
    /// Of a pull request: the ids of the tickets that it closes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closes: Option<Vec<String>>,
    /// Of a pull request: the branch with its changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The repository of that branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch_repository: Option<String>,
    /// Of a pull request: its newest commit, as its hash.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Whether that branch is in another repository than the pull request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fork: Option<bool>,
    /// The address of the session of Claude that its own text or its newest commit names: on
    /// `claude.ai`, a session's own address, and nothing after its id. Flab takes no other. Leave
    /// out one that the text only quotes or shows as code. Anybody can write one, so Flab shows it
    /// as what the pull request says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
}

impl Ticket {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        url: impl Into<String>,
        state: State,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            url: url.into(),
            state,
            reason: None,
            container: None,
            people: None,
            labels: None,
            milestone: None,
            changed: None,
            text: None,
            changes: None,
            more: None,
            kind: None,
            author: None,
            opened: None,
            from: None,
            last_from: None,
            last_by: None,
            last_at: None,
            answered: None,
            unanswered_since: None,
            closes: None,
            branch: None,
            branch_repository: None,
            commit: None,
            fork: None,
            session: None,
        }
    }
}

/// A part of an address, such as a value of its query, as `encodeURIComponent` writes it.
pub fn encode(part: &str) -> String {
    let mut encoded = String::new();
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// What to send, apart from the address. `Init::default()` is a `GET`.
#[derive(Clone, Copy, Debug)]
pub struct Init<'a> {
    pub method: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: Option<&'a str>,
}

impl Default for Init<'_> {
    fn default() -> Self {
        Self {
            method: "GET",
            headers: &[],
            body: None,
        }
    }
}

/// What a server said. Any status is an answer.
#[derive(Clone, Debug)]
pub struct Answer {
    pub status: u16,
    /// Where it came from, after all redirects.
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    /// Whether the status is from 200 to 299.
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The first header with this name, whatever its case.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(known, _)| known.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }

    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }

    /// The body as JSON, such as `answer.json::<Vec<Issue>>()?`.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, Problem> {
        serde_json::from_slice(&self.body).map_err(|error| {
            let problem = format!(
                "The answer of {} isn’t what the connector expects: {error}.",
                self.url
            );
            Problem::new(problem, "Tell its author.")
        })
    }
}

/// How a program ended, and what it wrote.
#[derive(Clone, Debug)]
pub struct Ran {
    /// `None` if a signal ended it.
    pub code: Option<i64>,
    pub output: String,
    pub errors: String,
}

type Say = Box<dyn FnMut(&str)>;
type Hear = Box<dyn FnMut() -> Option<String>>;

/// What a connector gets from Flab, and how it gives what it found.
pub struct Flab {
    settings: BTreeMap<String, String>,
    /// The names of the settings with a token, which the code never gets.
    secrets: Vec<String>,
    asked: Cell<u64>,
    say: RefCell<Say>,
    hear: RefCell<Hear>,
}

impl Flab {
    /// What the person wrote into the connection. Empty if they wrote nothing, and for a setting
    /// with a token.
    ///
    /// # Panics
    ///
    /// For a name that `extension.yaml` doesn't declare. Flab shows it as the problem of the run.
    #[track_caller]
    pub fn setting(&self, name: &str) -> &str {
        if self.secrets.iter().any(|secret| secret == name) {
            return "";
        }
        let Some(value) = self.settings.get(name) else {
            let all: Vec<_> = self.settings.keys().map(String::as_str).collect();
            panic!(
                "there is no setting `{name}` that the code can read. There are: {}. Check \
                 `settings` in extension.yaml.",
                all.join(", ")
            );
        };
        value
    }

    /// Whether Flab adds a token to the requests.
    pub fn signed_in(&self) -> bool {
        !self.secrets.is_empty()
    }

    /// Gives one ticket.
    pub fn ticket(&self, ticket: Ticket) {
        self.line(&json!({ "ticket": ticket }));
    }

    /// Says how many there are, if that is more than are given.
    pub fn count(&self, many: u64) {
        self.line(&json!({ "count": many }));
    }

    /// Says what isn't there and why.
    pub fn note(&self, text: impl AsRef<str>) {
        self.line(&json!({ "note": text.as_ref() }));
    }

    /// A `GET`. Flab makes the request, and only to the servers that `talks-to` names.
    pub fn fetch(&self, url: impl AsRef<str>) -> Result<Answer, Failed> {
        self.fetch_with(url, Init::default())
    }

    /// Another method than `GET` and `HEAD` needs `changes: true` in `extension.yaml`.
    pub fn fetch_with(&self, url: impl AsRef<str>, init: Init<'_>) -> Result<Answer, Failed> {
        let mut question = json!({
            "url": url.as_ref(),
            "method": init.method,
            "headers": init.headers,
        });
        if let Some(body) = init.body {
            question["text"] = body.into();
        }
        let answer = self.ask("fetch", question)?;
        let headers = serde_json::from_value(answer["headers"].clone());
        Ok(Answer {
            status: answer["status"]
                .as_u64()
                .and_then(|it| it.try_into().ok())
                .unwrap_or(0),
            url: answer["url"].as_str().unwrap_or_default().to_owned(),
            headers: headers.unwrap_or_default(),
            body: bytes(&answer),
        })
    }

    /// Starts a program that `runs` names in `extension.yaml`, without a shell, and waits for it.
    pub fn run(&self, program: &str, args: &[&str]) -> Result<Ran, Failed> {
        let answer = self.ask("run", json!({ "program": program, "args": args }))?;
        Ok(Ran {
            code: answer["code"].as_i64(),
            output: String::from_utf8_lossy(&bytes(&answer)).into_owned(),
            errors: answer["errors"].as_str().unwrap_or_default().to_owned(),
        })
    }

    fn line(&self, line: &Value) {
        (self.say.borrow_mut())(&line.to_string());
    }

    fn hear(&self) -> Option<Value> {
        let line = (self.hear.borrow_mut())()?;
        serde_json::from_str(&line).ok()
    }

    /// Only one question is open at a time, so the next line is its answer.
    fn ask(&self, what: &str, question: Value) -> Result<Value, Failed> {
        let number = self.asked.get() + 1;
        self.asked.set(number);
        self.line(&json!({ "ask": number, what: question }));
        let mut answer = self.hear().unwrap_or_default();
        if answer[what].is_object() {
            return Ok(answer[what].take());
        }
        let text = |name: &str, usual: &str| {
            let said = answer["failed"][name].as_str();
            said.unwrap_or(usual).to_owned()
        };
        Err(Failed {
            why: text("why", "unknown"),
            message: text(
                "message",
                "Flab gave no answer that the connector understands.",
            ),
        })
    }
}

/// What a server or a program wrote: Flab hands it over as text, or in base 64.
fn bytes(answer: &Value) -> Vec<u8> {
    if let Some(text) = answer["text"].as_str() {
        return text.as_bytes().to_vec();
    }
    let packed = answer["base64"].as_str().unwrap_or_default();
    BASE64.decode(packed).unwrap_or_default()
}

/// Runs a connector with other functions than Flab's, such as in a test. The error says that it
/// ended with a problem, which was said.
#[doc(hidden)]
// The interface's `run` gives `result`, without a value.
#[allow(clippy::result_unit_err)]
pub fn run_with(
    main: impl FnOnce(&Flab) -> Result<(), Problem>,
    say: impl FnMut(&str) + 'static,
    hear: impl FnMut() -> Option<String> + 'static,
) -> Result<(), ()> {
    let mut flab = Flab {
        settings: BTreeMap::new(),
        secrets: Vec::new(),
        asked: Cell::new(0),
        say: RefCell::new(Box::new(say)),
        hear: RefCell::new(Box::new(hear)),
    };
    let first = flab.hear().unwrap_or_default();
    flab.settings = serde_json::from_value(first["settings"].clone()).unwrap_or_default();
    flab.secrets = serde_json::from_value(first["secrets"].clone()).unwrap_or_default();
    main(&flab).map_err(|problem| flab.line(&json!(problem)))
}

/// What [`connector!`] calls.
#[doc(hidden)]
#[allow(clippy::result_unit_err)]
pub fn run(main: impl FnOnce(&Flab) -> Result<(), Problem>) -> Result<(), ()> {
    // A panic ends the component without a word, so say where it was. A component has no log.
    std::panic::set_hook(Box::new(|panic| {
        let what = panic.payload_as_str().unwrap_or("a panic");
        let at = panic.location().map_or(String::new(), |at| {
            format!(" ({}:{})", at.file(), at.line())
        });
        let problem = format!("The connector has a mistake: {what}{at}");
        bindings::say(
            &json!(Problem::new(problem.replace('\n', " "), "Tell its author.")).to_string(),
        );
    }));
    run_with(main, bindings::say, bindings::hear)
}
