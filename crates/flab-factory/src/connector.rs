//! Providers and connections: who can give a kind of thing, and how a person set one up. See
//! `docs/decisions/0070-providers-and-connections.md`.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::{
    added::is_added_name,
    adds::read_yes_or_no,
    command::{Command, SHELLS, read_command, read_number},
    fields::{Fields, check_name, read_file, some_texts, text},
    problem::{Problem, Reporter, closest, quoted, suggest},
    rewrite,
    tool::{LONGEST_NAME, TOOL_FILE, hides_text, read_advice, read_title},
    yaml::{self, Entry, Node, Value},
};

/// The kinds that a provider can give.
pub const PROVIDED: [&str; 3] = ["flab/ticket", "flab/agent", "flab/automation"];
const FIELDS: [&str; 10] = [
    "kind", "title", "provides", "settings", "offers", "talks-to", "runs", "changes", "writes",
    "contract",
];
const SETTING: [&str; 8] = [
    "title", "hint", "advice", "optional", "more", "choices", "secret", "yours",
];
const OFFER: [&str; 2] = ["title", "settings"];
/// More than a person takes in at a look.
const MOST_OFFERS: usize = 6;
const SECRET: [&str; 4] = ["server", "header", "form", "for"];
const WRITE: [&str; 2] = ["send", "with"];
/// What a request that changes something can be. One that only reads isn't among them.
const METHODS: [&str; 4] = ["POST", "PUT", "PATCH", "DELETE"];
const CODE: [&str; 4] = ["main", "seconds", "megabytes", "minutes"];
/// What the name of a file of code ends with.
const ENDINGS: [&str; 4] = [".ts", ".js", ".mjs", COMPILED];
/// A component of WebAssembly, which Flab runs as it is.
const COMPILED: &str = ".wasm";
/// The version of the contract that Flab speaks.
const CONTRACT: &str = "1";
const SECONDS: u64 = 30;
const MOST_SECONDS: u64 = 600;
const MEGABYTES: u64 = 16;
const EXAMPLE: &str = "provides: { flab/ticket: main.ts }";
const CONNECTION: [&str; 3] = ["uses", "title", "settings"];
/// Yours can also turn a shared one off for you.
const YOUR_CONNECTION: [&str; 4] = ["uses", "title", "off", "settings"];
/// How long a provider can ask to be left alone after an answer.
const MOST_MINUTES: u64 = 24 * 60;
const LONGEST_SETTING: usize = 1_000;

/// An extension that can give things of some kinds: a validated `extension.yaml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Connector {
    pub title: String,
    /// By kind.
    pub provides: BTreeMap<String, Provided>,
    /// What each connection has to say, in the order of the file.
    pub settings: Vec<(String, Setting)>,
    /// What most people want from it, for the form to offer first.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<Offer>,
    /// The servers that it asks, such as `https://api.example` or `{server}`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub talks_to: Vec<String>,
    /// The programs that its code starts, each with how to install it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<(String, String)>,
    /// It changes things there, so with a token it can do more than read.
    pub changes: bool,
    /// The only requests that change something, each for one press of a person on Flab's page.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub writes: BTreeMap<Change, Write>,
}

/// What a person can do with an agent elsewhere. Flab knows these and no others, so that a button
/// always says what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// Answers the question that it asks.
    Answer,
    /// Writes to it.
    Reply,
    /// Has one that stopped go on.
    Wake,
    /// Ends it for good, with the agents that the person saw.
    Cancel,
}

impl Change {
    pub const ALL: [Self; 4] = [Self::Answer, Self::Reply, Self::Wake, Self::Cancel];

    pub fn name(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::Reply => "reply",
            Self::Wake => "wake",
            Self::Cancel => "cancel",
        }
    }

    /// What its request has to say, besides the `id` in its address. Without one of these, the
    /// other side could do something else than what the person saw, or do it twice.
    pub fn needs(self) -> &'static [&'static str] {
        match self {
            Self::Answer => &["question", "text"],
            Self::Reply => &["text", "key"],
            Self::Wake => &[],
            Self::Cancel => &["open"],
        }
    }
}

/// One request that changes something. All of it is in the file, and what a person saw and wrote is
/// put into it. Nothing in it comes from the code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Write {
    pub method: String,
    /// From the only server of `talks-to`, with `{id}` as one of its parts.
    path: String,
    /// The fields of its body, each with its text or with one value such as `{text}`.
    with: Vec<(String, String)>,
}

impl Write {
    /// Where it goes, for the thing with this id. Nothing if the id can't be a part of an address.
    pub fn path(&self, id: &str) -> Option<String> {
        // A server takes these for another folder.
        if ["", ".", ".."].contains(&id) {
            return None;
        }
        let mut part = String::new();
        for byte in id.bytes() {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                part.push(char::from(byte));
            } else {
                part += &format!("%{byte:02X}");
            }
        }
        Some(self.path.replace(ID, &part))
    }

    /// What it sends, as JSON. Nothing if it sends nothing. `value` gives those in braces.
    pub fn body(&self, value: impl Fn(&str) -> Json) -> Option<Json> {
        let fields = self.with.iter().map(|(field, says)| {
            let said = named(says).map_or_else(|| json!(says), &value);
            (field.clone(), said)
        });
        (!self.with.is_empty()).then(|| Json::Object(fields.collect()))
    }

    /// For a person, such as `POST https://api.example/runs/{id}/answer with question_id, text`.
    #[must_use]
    pub fn text(&self, server: &str) -> String {
        let says = self.with.iter().map(|(field, says)| match named(says) {
            Some(_) => field.clone(),
            None => format!("{field} = “{says}”"),
        });
        let says: Vec<_> = says.collect();
        let with = if says.is_empty() { "" } else { " with " };
        let server = server.trim_end_matches('/');
        format!(
            "{} {server}{}{with}{}",
            self.method,
            self.path,
            says.join(", ")
        )
    }
}

const ID: &str = "{id}";

/// The name of the value, if the text is one.
fn named(says: &str) -> Option<&str> {
    says.strip_prefix('{')?.strip_suffix('}')
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Provided {
    pub by: By,
    /// How long an answer is good for at least.
    pub minutes: u64,
}

/// Whether the file of a connector is compiled already, and nobody can read what it does.
pub fn is_compiled(main: &str) -> bool {
    main.ends_with(COMPILED)
}

/// What gives the things.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum By {
    /// A program that prints them. Its values are settings. With `contract` it asks Flab questions.
    Command { command: Command, contract: bool },
    /// TypeScript or WebAssembly that Flab runs in a locked process.
    Code {
        /// The file, from the folder of the connector.
        main: String,
        seconds: u64,
        megabytes: u64,
    },
}

/// Settings that go together, under a name that says what a person gets with them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Offer {
    pub title: String,
    pub settings: BTreeMap<String, String>,
}

/// How a token is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SecretForm {
    /// One of `talks-to`, and the only server that gets it.
    pub server: String,
    pub header: String,
    /// Such as `token {}`.
    pub form: String,
    /// A token for looking alone. It is used instead of the other one of its server and header,
    /// which then only goes along when a person presses a button of Flab's.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub looking: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Setting {
    pub title: String,
    /// An example.
    pub hint: Option<String>,
    /// What to choose and why, in a sentence or two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advice: Option<String>,
    /// It can be empty.
    pub optional: bool,
    /// Few need it, so the form has it behind "More options".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    /// The only values. The first is the usual one.
    pub choices: Vec<String>,
    /// The setting names a file with a token. Only Flab reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<SecretForm>,
    /// It is about the person or their computer, so Flab's page writes it only to their own file.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
}

impl Setting {
    /// Whether it is about the person: marked so, or a file with a token. So is the name that
    /// their harness has for the service's MCP server.
    pub fn is_yours(&self, name: &str) -> bool {
        self.yours || self.secret.is_some() || name == "mcp_server"
    }
}

/// A provider, set up once by a person: a file in `connections/`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Connection {
    /// The folder of the connector.
    pub uses: String,
    pub title: String,
    /// All that the connector knows, also those that the file leaves out.
    pub settings: BTreeMap<String, String>,
    /// Those that the person didn't write. Their values are the author's usual ones, and never count
    /// as the person's choice of a server or of a file.
    #[serde(skip)]
    pub usual: BTreeSet<String>,
    /// Those that are needed and that nobody has said yet. It can't be asked before they are.
    #[serde(skip)]
    pub lacks: Vec<String>,
}

/// What one file of a connection says, as far as it says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Side {
    pub uses: String,
    /// The shared file always has one.
    pub title: Option<String>,
    /// Only yours: a shared one that isn't for this person.
    pub off: bool,
    /// An empty text is a value too.
    pub settings: BTreeMap<String, String>,
}

impl Connector {
    /// Reads the connector in `folder`. On failure, returns every mistake found.
    pub fn load(folder: &Path) -> Result<Self, Vec<Problem>> {
        let file = folder.join(TOOL_FILE);
        let mut report = Reporter::new(&file);
        let text = read_file(&file, &mut report);
        let read = text.and_then(|text| read_connector(&text, Some(folder), &mut report));
        finished(read, report)
    }

    /// Reads one that isn't in a folder. Its command has only the files that `files` names.
    pub fn parse(text: &str, file: &Path, files: &[&str]) -> Result<Self, Vec<Problem>> {
        let mut report = Reporter::new(file);
        let mut read = read_connector(text, None, &mut report);
        for provided in read.iter_mut().flat_map(|read| read.provides.values_mut()) {
            if let By::Command { command, .. } = &mut provided.by {
                command.files = files.iter().map(|&name| name.to_owned()).collect();
                command.files.sort();
            }
        }
        finished(read, report)
    }
}

impl Connection {
    /// Reads the text of a connection. `find` gives the connector with a name, if it can be used, and
    /// `known` are the names of all. `file` is only for messages.
    pub fn parse(
        text: &str,
        file: &Path,
        known: &[&str],
        find: impl FnOnce(&str) -> Option<Connector>,
    ) -> Result<Self, Vec<Problem>> {
        let (side, connector) = Side::parse(text, file, false, known, find)?;
        Ok(Self::of(
            side.uses,
            side.title.unwrap_or_default(),
            &side.settings,
            &connector,
        ))
    }

    /// The connection that has these values, with the usual ones of the connector for the rest.
    pub fn of(
        uses: String,
        title: String,
        given: &BTreeMap<String, String>,
        connector: &Connector,
    ) -> Self {
        let (mut settings, mut usual) = (BTreeMap::new(), BTreeSet::new());
        let mut lacks = Vec::new();
        for (name, setting) in &connector.settings {
            let value = given.get(name).cloned().unwrap_or_default();
            if !value.is_empty() {
                settings.insert(name.clone(), value);
                continue;
            }
            if !setting.optional && setting.choices.is_empty() {
                lacks.push(name.clone());
            }
            let first = setting.choices.first().cloned();
            settings.insert(name.clone(), first.unwrap_or_default());
            usual.insert(name.clone());
        }
        Self {
            uses,
            title,
            settings,
            usual,
            lacks,
        }
    }

    /// The text of a file that says this. What is the same as in `before` stays as it was written
    /// there. Settings with nothing in them are left out.
    pub fn write(&self, before: Option<&str>) -> String {
        let settings = self.settings.iter().filter(|(_, value)| !value.is_empty());
        let side = Side {
            uses: self.uses.clone(),
            title: Some(self.title.clone()),
            off: false,
            settings: settings.map(|(a, b)| (a.clone(), b.clone())).collect(),
        };
        side.write(before)
    }
}

impl Side {
    /// Reads one file, `yours` or the shared one, with the connector that it uses.
    pub fn parse(
        text: &str,
        file: &Path,
        yours: bool,
        known: &[&str],
        find: impl FnOnce(&str) -> Option<Connector>,
    ) -> Result<(Self, Connector), Vec<Problem>> {
        let mut report = Reporter::new(file);
        let node = yaml::parse(text, 1, &mut report);
        let read = node.and_then(|node| read_connection(node, yours, known, find, &mut report));
        finished(read, report)
    }

    /// The text of a file that says this, with everything that it names. What is the same as in
    /// `before` stays as it was written there.
    pub fn write(&self, before: Option<&str>) -> String {
        let mut wanted = json!({ "uses": self.uses });
        if let Some(title) = &self.title {
            wanted["title"] = json!(title);
        }
        if self.off {
            wanted["off"] = json!("true");
        }
        if !self.settings.is_empty() {
            wanted["settings"] = json!(self.settings);
        }
        let says_this = |text: &String| {
            let mut report = Reporter::new(Path::new(""));
            let node = yaml::parse(text, 1, &mut report);
            node.is_some_and(|node| plain(&node) == wanted) && report.finish().is_empty()
        };
        let changed = before.and_then(|before| rewrite::rewrite(before, &wanted));
        changed
            .filter(says_this)
            .unwrap_or_else(|| rewrite::write(&wanted))
    }
}

/// Why this can't be the name of a connection, if it can't.
pub fn check_connection_name(name: &str, file: &Path) -> Option<Problem> {
    let mut report = Reporter::new(file);
    check_name(name, 0, "the name of a connection", &mut report);
    // Things of this computer have this as their connection, so one elsewhere would pass for them.
    if name == "local" {
        report.add(
            0,
            "A connection can't be called local.".to_owned(),
            "Give it another name.",
        );
    }
    if name.len() > LONGEST_NAME {
        report.add(
            0,
            format!("The name of this connection is longer than {LONGEST_NAME} characters."),
            "Give it a shorter name.",
        );
    }
    let problem = report.finish().into_iter().next()?;
    Some(Problem {
        line: None,
        ..problem
    })
}

fn finished<T>(read: Option<T>, report: Reporter) -> Result<T, Vec<Problem>> {
    let problems = report.finish();
    match read {
        Some(read) if problems.is_empty() => Ok(read),
        _ => Err(problems),
    }
}

fn read_connector(text: &str, folder: Option<&Path>, report: &mut Reporter) -> Option<Connector> {
    let node = yaml::parse(text, 1, report)?;
    let mut fields = Fields::read(node, 1, "a connector", &FIELDS, report)?;
    if let Some(node) = fields.require("kind", "kind: connector", report) {
        let line = node.line;
        if crate::fields::text(node, "`kind`", report).is_some_and(|kind| kind != "connector") {
            report.add(line, "This isn't a connector.", "Write `kind: connector`.");
        }
    }
    let title = fields.require("title", "title: GitHub", report);
    let title = title.and_then(|node| read_title(node, report));
    let settings = fields.take("settings");
    let settings = settings.map(|node| read_settings(node, report));
    let settings = settings.unwrap_or_default();
    let offers = fields.take("offers");
    let offers = offers.map(|node| read_offers(node, &settings, report));
    let provides = fields.require("provides", EXAMPLE, report);
    let provides = provides.map(|node| read_provides(node, folder, report));
    let mut provides = provides.unwrap_or_default();
    if let (Some(agents), Some(automations)) =
        (provides.get("flab/agent"), provides.get("flab/automation"))
    {
        let same = matches!((&agents.by, &automations.by),
            (By::Code { main: one, .. }, By::Code { main: other, .. }) if one == other);
        if !same {
            report.add(
                fields.line_of("provides"),
                "`flab/automation` comes from the same code as `flab/agent`.",
                "Name the same file for both, such as `main.ts`.",
            );
        }
    }
    let has_code = provides
        .values()
        .any(|one| matches!(one.by, By::Code { .. }));
    let contract = fields.take("contract");
    let contract = contract.is_some_and(|node| read_contract(node, has_code, report));
    for provided in provides.values_mut() {
        if let By::Command { contract: asks, .. } = &mut provided.by {
            *asks = contract;
        }
    }
    let asks = has_code || contract;
    let talks_to = fields.take("talks-to");
    let talks_to = talks_to.map(|node| read_servers(node, &settings, report));
    let runs = fields.take("runs");
    let runs = runs.map(|node| read_runs(node, report));
    let changes = fields.take("changes");
    let changes = changes.is_some_and(|node| read_yes_or_no(node, "`changes`", report));
    let talks_to = talks_to.unwrap_or_default();
    let runs = runs.unwrap_or_default();
    let writes = fields.take("writes");
    let writes = writes.map(|node| read_writes(node, report));
    let writes = writes.unwrap_or_default();
    let offers = offers.unwrap_or_default();
    // A server that a person chose may be at home, so the author can't choose it for them.
    let chosen = |offer: &Offer| {
        let mut names = talks_to.iter().flat_map(|server| values(server));
        names.any(|name| offer.settings.contains_key(name))
    };
    if offers.iter().any(chosen) {
        report.add(
            fields.line_of("offers"),
            "An offer can't choose the server.",
            "Leave it out. The person fills it in.",
        );
    }
    if fields.has("writes") {
        let mut wrong =
            |message: &str, fix: &str| report.add(fields.line_of("writes"), message, fix);
        if !provides.contains_key("flab/agent") && !provides.is_empty() {
            wrong(
                "`writes` is for a connector that gives `flab/agent`.",
                "Remove it.",
            );
        }
        // Flab makes these requests, and can't keep a program from making others.
        if !has_code && !provides.is_empty() || !runs.is_empty() {
            wrong(
                "With `writes`, only Flab changes something, and a program could do it too.",
                "Write the connector in TypeScript, without `runs`. Else remove `writes`.",
            );
        }
        if talks_to.len() != 1 {
            wrong(
                "`writes` needs exactly one server under `talks-to`.",
                "Name the one that the requests go to.",
            );
        }
    }

    for name in ["talks-to", "changes"] {
        if !asks && !provides.is_empty() && fields.has(name) {
            report.add(
                fields.line_of(name),
                format!("`{name}` is for a connector that asks Flab, and this one only prints."),
                "Write the connector in TypeScript, or say `contract: 1` if its program asks \
                 questions. Else remove this.",
            );
        }
    }
    if !has_code && !provides.is_empty() && fields.has("runs") {
        report.add(
            fields.line_of("runs"),
            "`runs` is for TypeScript and WebAssembly. A program of your own can start what \
             it wants.",
            "Remove it.",
        );
    }
    check_secrets(
        &settings,
        &talks_to,
        asks,
        fields.line_of("settings"),
        report,
    );
    check_used(&provides, &settings, asks, &fields, report);
    Some(Connector {
        title: title?,
        provides,
        settings,
        offers,
        talks_to,
        runs,
        changes,
        writes,
    })
}

/// `answer: { send: "POST /runs/{id}/answer", with: { question: "{question}", text: "{text}" } }`
fn read_writes(node: Node, report: &mut Reporter) -> BTreeMap<Change, Write> {
    let known = Change::ALL.map(Change::name);
    let line = node.line;
    let Some(mut fields) = Fields::read(node, line, "`writes`", &known, report) else {
        return BTreeMap::new();
    };
    let writes = Change::ALL.into_iter().filter_map(|change| {
        let node = fields.take(change.name())?;
        Some((change, read_write(change, node, report)?))
    });
    writes.collect()
}

fn read_write(change: Change, node: Node, report: &mut Reporter) -> Option<Write> {
    let (name, line) = (change.name(), node.line);
    let mut fields = Fields::read(node, line, format!("`{name}`"), &WRITE, report)?;
    let example = "send: \"POST /runs/{id}/answer\"";
    let send = fields.require("send", example, report)?;
    let line = send.line;
    let send = crate::fields::text(send, "`send`", report)?;
    let (method, path) = send.split_once(' ').unwrap_or_default();
    let is_plain = |part: &str| {
        let allowed = |c: char| c.is_ascii_alphanumeric() || "-_.~".contains(c);
        part == ID || !["", ".", ".."].contains(&part) && part.chars().all(allowed)
    };
    let parts: Vec<_> = path.split('/').skip(1).collect();
    let is_path = path.starts_with('/') && parts.iter().all(|part| is_plain(part));
    let ids = parts.iter().filter(|part| **part == ID).count();
    if !METHODS.contains(&method) || !is_path || ids != 1 {
        report.add(
            line,
            format!("`{send}` isn't a request that Flab can send for `{name}`."),
            format!(
                "Write it as `{example}`: one of {}, and a path with `{ID}` as one of its parts. The \
                 server is the one under `talks-to`.",
                quoted(&METHODS)
            ),
        );
        return None;
    }
    let mut with = Vec::new();
    match fields.take("with").map(|node| (node.line, node.value)) {
        None | Some((_, Value::Invalid)) => {}
        Some((_, Value::Map(entries))) => {
            for Entry { key, line, value } in entries {
                let Some(says) = crate::fields::text(value, "the value of a field", report) else {
                    continue;
                };
                let known = |value: &str| value == "key" || change.needs().contains(&value);
                if says.contains(['{', '}']) && !named(&says).is_some_and(known) {
                    let mut values: Vec<_> = change.needs().to_vec();
                    values.push("key");
                    values.dedup();
                    report.add(
                        line,
                        format!("`{says}` isn't something that a person gives with `{name}`."),
                        format!(
                            "Write a plain text, or one of {} in braces.",
                            quoted(&values)
                        ),
                    );
                }
                with.push((key, says));
            }
        }
        Some((line, _)) => report.add(
            line,
            "`with` should give each field of the body a value.",
            "Write it as `with: { text: \"{text}\" }`.",
        ),
    }
    for need in change.needs() {
        if !with.iter().any(|(_, says)| named(says) == Some(need)) {
            report.add(
                line,
                format!("`{name}` doesn't send `{{{need}}}`."),
                "Add it under `with`. Without it, something else could happen than what the person \
                 saw, or it could happen twice.",
            );
        }
    }
    Some(Write {
        method: method.to_owned(),
        path: path.to_owned(),
        with,
    })
}

/// Every value of a command is a setting. A program that only prints has no other way to get one.
fn check_used(
    provides: &BTreeMap<String, Provided>,
    settings: &[(String, Setting)],
    asks: bool,
    fields: &Fields,
    report: &mut Reporter,
) {
    let names: Vec<_> = settings.iter().map(|(name, _)| name.as_str()).collect();
    let mut used = BTreeSet::new();
    for (kind, provided) in provides {
        let By::Command { command, .. } = &provided.by else {
            continue;
        };
        for value in command.values() {
            used.insert(value.to_owned());
            if !names.contains(&value) {
                let fix = match closest(value, &names) {
                    Some(near) => format!("Did you mean `{{{near}}}`?"),
                    None => {
                        format!("Add it, such as `settings: {{ {value}: {{ title: Name }} }}`.")
                    }
                };
                let message = format!(
                    "The command for `{kind}` needs `{{{value}}}`, and no setting has that name."
                );
                report.add(fields.line_of("provides"), message, fix);
            }
            let is_secret = settings
                .iter()
                .any(|(name, one)| name == value && one.secret.is_some());
            if is_secret {
                report.add(
                    fields.line_of("provides"),
                    format!("`{{{value}}}` is a secret, and no program gets one."),
                    "Remove it from `run`. Flab adds the token to the requests itself.",
                );
            }
        }
    }
    // What asks Flab gets all settings.
    for name in names {
        if !asks && !provides.is_empty() && !used.contains(name) {
            report.add(
                fields.line_of("settings"),
                format!("Nothing uses the setting `{name}`."),
                format!("Use it in `run`, such as `\"{name}={{{name}}}\"`, or remove it."),
            );
        }
    }
}

fn read_contract(node: Node, has_code: bool, report: &mut Reporter) -> bool {
    let line = node.line;
    let Some(version) = crate::fields::text(node, "`contract`", report) else {
        return false;
    };
    if has_code {
        report.add(
            line,
            "`contract` is for a program. TypeScript and WebAssembly need none.",
            "Remove it.",
        );
        false
    } else if version != CONTRACT {
        report.add(
            line,
            format!("This Flab speaks version {CONTRACT} of the contract, and not `{version}`."),
            format!("Write `contract: {CONTRACT}`, or update Flab."),
        );
        false
    } else {
        true
    }
}

/// The values in braces of a text.
fn values(text: &str) -> impl Iterator<Item = &str> {
    let after = text.split('{').skip(1);
    after.filter_map(|rest| Some(rest.split_once('}')?.0))
}

fn read_servers(node: Node, settings: &[(String, Setting)], report: &mut Reporter) -> Vec<String> {
    let servers = some_texts(node, "`talks-to`", report);
    for (server, line) in &servers {
        let whole = server
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .is_some_and(|name| !name.contains(['{', '}']));
        let host = server.strip_prefix("https://");
        // Flab shows a server as it reads it, and refuses one that it reads as another than is
        // written: see `Reach` in flab-extension. So also no upper case and no other alphabet.
        let is_plain = |host: &str| {
            let is_one =
                |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-._:{}".contains(c);
            !host.is_empty() && !host.ends_with('.') && host.chars().all(is_one)
        };
        if !whole && !host.is_some_and(is_plain) {
            report.add(
                *line,
                format!("`{server}` isn't a server."),
                "Write it as `https://api.example`, in small plain letters and without a path, or \
                 as `{server}` for a setting that the person fills in.",
            );
        }
        for value in values(server) {
            // A server that a person chose may be at home. A choice of the author would be taken
            // for the person's when they write nothing.
            let has_choices =
                |(name, one): &(String, Setting)| whole && name == value && !one.choices.is_empty();
            if settings.iter().any(has_choices) {
                report.add(
                    *line,
                    format!("`{value}` names a server, so it can't have `choices`."),
                    "Only the person can name such a server. Use `hint` for an example, or write \
                     the servers under `talks-to`.",
                );
            }
            let is_one = |(name, one): &(String, Setting)| name == value && one.secret.is_none();
            if !settings.iter().any(is_one) {
                report.add(
                    *line,
                    format!("`{server}` needs a setting `{value}`, and there is none."),
                    format!("Add it, such as `{value}: {{ title: Server }}` under `settings`."),
                );
            }
        }
    }
    servers.into_iter().map(|(server, _)| server).collect()
}

fn read_runs(node: Node, report: &mut Reporter) -> Vec<(String, String)> {
    let example = "runs: { gh: Install it from https://cli.github.com }";
    let entries = match node.value {
        Value::Map(entries) if !entries.is_empty() => entries,
        Value::Invalid => return Vec::new(),
        _ => {
            report.add(
                node.line,
                "`runs` should name each program, and say how to install it.",
                format!("Write it as `{example}`."),
            );
            return Vec::new();
        }
    };
    let mut programs = Vec::new();
    for Entry { key, line, value } in entries {
        let is_name = |c: char| c.is_ascii_alphanumeric() || "._+-".contains(c);
        if key.starts_with(['-', '.']) || !key.chars().all(is_name) {
            report.add(
                line,
                format!("`{key}` can't be the name of a program."),
                "Write only its name, such as `gh`. Flab looks for it in `PATH`.",
            );
        } else if SHELLS.contains(&key.as_str()) {
            report.add(
                line,
                format!("`{key}` is a shell."),
                "Name the program that it would start.",
            );
        }
        if let Some(how) = crate::fields::text(value, "how to install it", report) {
            programs.push((key, how));
        }
    }
    programs
}

fn check_secrets(
    settings: &[(String, Setting)],
    talks_to: &[String],
    asks: bool,
    line: usize,
    report: &mut Reporter,
) {
    for (name, setting) in settings {
        let Some(secret) = &setting.secret else {
            continue;
        };
        if !asks {
            report.add(
                line,
                format!("`{name}` is a secret, and only Flab can add one to a request."),
                "Write the connector in TypeScript, or say `contract: 1`. Else remove `secret`.",
            );
        } else if !talks_to.contains(&secret.server) {
            report.add(
                line,
                format!(
                    "`{name}` is for `{}`, which `talks-to` doesn't name.",
                    secret.server
                ),
                "Write the server as it is under `talks-to`.",
            );
        }
        let is_other = |(_, other): &&(String, Setting)| {
            other.secret.as_ref().is_some_and(|other| {
                !other.looking && other.server == secret.server && other.header == secret.header
            })
        };
        if secret.looking && !settings.iter().any(|one| is_other(&one)) {
            report.add(
                line,
                format!("`{name}` is for looking, and there is no other token for its server."),
                "Remove `for: looking`, or add the token that it stands in for.",
            );
        }
        if !setting.choices.is_empty() {
            report.add(
                line,
                format!("`{name}` is a secret, so it can't have `choices`."),
                "Remove them.",
            );
        }
    }
}

fn read_provides(
    node: Node,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> BTreeMap<String, Provided> {
    let mut provides = BTreeMap::new();
    let line = node.line;
    let entries = match node.value {
        Value::Map(entries) if !entries.is_empty() => entries,
        Value::Invalid => return provides,
        _ => {
            report.add(
                line,
                "`provides` should have a kind, and what gives its things.",
                format!("Write it as `{EXAMPLE}`."),
            );
            return provides;
        }
    };
    // What starts by itself can come with the agents, from the same code.
    let has = |kind: &str| entries.iter().any(|entry| entry.key == kind);
    if entries.len() > 1 && !(entries.len() == 2 && has("flab/agent") && has("flab/automation")) {
        report.add(
            line,
            "A connector gives one kind of thing.",
            "Make a folder for each kind. Only `flab/agent` and `flab/automation` go together.",
        );
    }
    for Entry {
        key,
        line,
        mut value,
    } in entries
    {
        if !PROVIDED.contains(&key.as_str()) {
            let message = format!("A connector can't provide `{key}`.");
            report.add(line, message, suggest(&key, &PROVIDED));
            continue;
        }
        let is_code = match &value.value {
            // A command of one word that is a file is written `./file`.
            Value::Text(text) => {
                !text.starts_with("./")
                    && !text.contains(char::is_whitespace)
                    && ENDINGS.iter().any(|ending| text.ends_with(ending))
            }
            Value::Map(fields) => fields.iter().any(|field| field.key == "main"),
            _ => false,
        };
        if is_code {
            if let Some(provided) = read_code(&key, value, line, folder, report) {
                provides.insert(key, provided);
            }
            continue;
        }
        let mut minutes = 1;
        if let Value::Map(fields) = &mut value.value {
            if key == "flab/agent"
                && let Some(field) = fields.iter().find(|field| field.key == "minutes")
            {
                report.add(
                    field.line,
                    "Flab asks for agents every few seconds while somebody looks.",
                    "Remove `minutes`.",
                );
            }
            if let Some(at) = fields.iter().position(|field| field.key == "minutes") {
                let node = fields.remove(at).value;
                minutes = read_number(node, "minutes", 1..=MOST_MINUTES, report).unwrap_or(1);
            }
            if let Some(at) = fields.iter().position(|field| field.key == "follows") {
                report.add(
                    fields.remove(at).line,
                    "A command of a connector can't follow its output.",
                    "Remove `follows`. Flab runs it again when it's time.",
                );
            }
        }
        if let Some(command) = read_command(&key, value, line, folder, report) {
            let by = By::Command {
                command,
                contract: false,
            };
            provides.insert(key, Provided { by, minutes });
        }
    }
    provides
}

/// `main.ts`, or `{ main: main.ts, seconds: 60 }`.
fn read_code(
    kind: &str,
    node: Node,
    line: usize,
    folder: Option<&Path>,
    report: &mut Reporter,
) -> Option<Provided> {
    let (mut seconds, mut megabytes, mut minutes) = (SECONDS, MEGABYTES, 1);
    let main = if matches!(node.value, Value::Map(_)) {
        let owner = format!("the connector's `{kind}`");
        let mut fields = Fields::read(node, line, owner, &CODE, report)?;
        if kind == "flab/agent" && fields.has("minutes") {
            report.add(
                fields.line_of("minutes"),
                "Flab asks for agents every few seconds while somebody looks.",
                "Remove `minutes`.",
            );
        }
        let mut number = |name: &str, most: u64, usual: u64, report: &mut Reporter| {
            let node = fields.take(name);
            node.and_then(|node| read_number(node, name, 1..=most, report))
                .unwrap_or(usual)
        };
        seconds = number("seconds", MOST_SECONDS, seconds, report);
        megabytes = number("megabytes", MEGABYTES, megabytes, report);
        minutes = number("minutes", MOST_MINUTES, minutes, report);
        fields.require("main", "main: main.ts", report)?
    } else {
        node
    };
    let line = main.line;
    let main = crate::fields::text(main, "`main`", report)?;
    let parts = Path::new(&main).components();
    let stays = parts.into_iter().all(
        |part| matches!(part, Component::Normal(name) if !name.to_string_lossy().starts_with('.')),
    );
    if !stays || !ENDINGS.iter().any(|ending| main.ends_with(ending)) {
        report.add(
            line,
            format!("`{main}` can't be the file of a connector."),
            "Name a `.ts`, `.js` or `.wasm` file in the connector's folder, such as `main.ts`.",
        );
        return None;
    }
    if folder.is_some_and(|folder| !folder.join(&main).is_file()) {
        report.add(
            line,
            format!("There is no file `{main}` in the connector's folder."),
            if main.ends_with(COMPILED) {
                "Build it, such as with `sh build.sh` in this folder, or repair the name."
            } else {
                "Create it, or repair the name."
            },
        );
    }
    Some(Provided {
        by: By::Code {
            main,
            seconds,
            megabytes,
        },
        minutes,
    })
}

fn read_settings(node: Node, report: &mut Reporter) -> Vec<(String, Setting)> {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        _ => {
            report.add(
                node.line,
                "`settings` should give each setting a name.",
                "Write it as `settings: { filter: { title: Filter } }`.",
            );
            return Vec::new();
        }
    };
    let mut settings = Vec::new();
    for Entry { key, line, value } in entries {
        check_name(&key, line, "the name of a setting", report);
        let owner = format!("the setting `{key}`");
        let Some(mut fields) = Fields::read(value, line, owner, &SETTING, report) else {
            continue;
        };
        let title = fields.require("title", "title: Filter", report);
        let title = title.and_then(|node| read_title(node, report));
        let hint = fields.take("hint");
        let hint = hint.and_then(|node| text(node, "`hint`", report));
        let advice = fields.take("advice");
        let advice = advice.and_then(|node| read_advice(node, report));
        let optional = fields.take("optional");
        let optional = optional.is_some_and(|node| read_yes_or_no(node, "`optional`", report));
        let choices = fields.take("choices");
        let choices = choices.map(|node| some_texts(node, "`choices`", report));
        let choices = choices.unwrap_or_default().into_iter();
        let secret = fields.take("secret");
        let secret = secret.and_then(|node| read_secret(node, report));
        let yours = fields.take("yours");
        let yours = yours.is_some_and(|node| read_yes_or_no(node, "`yours`", report));
        let choices: Vec<_> = choices.map(|(choice, _)| choice).collect();
        let more = fields.take("more");
        let more = more.is_some_and(|node| read_yes_or_no(node, "`more`", report));
        if more && !optional && choices.is_empty() {
            report.add(
                line,
                format!("`{key}` has to be filled in, so it can't be behind `more`."),
                "Remove `more`, or say `optional: true`.",
            );
        }
        let setting = Setting {
            title: title.unwrap_or_default(),
            hint,
            advice,
            optional,
            more,
            choices,
            secret,
            yours,
        };
        settings.push((key, setting));
    }
    settings
}

/// `offers: [{ title: Assigned to me, settings: { filter: "assignee:@me" } }]`
fn read_offers(node: Node, settings: &[(String, Setting)], report: &mut Reporter) -> Vec<Offer> {
    let line = node.line;
    let items = match node.value {
        Value::List(items) => items,
        Value::Invalid => return Vec::new(),
        _ => {
            report.add(
                line,
                "`offers` should be a list.",
                "Write it as `offers: [{ title: Open ones, settings: { state: open } }]`.",
            );
            return Vec::new();
        }
    };
    if items.len() > MOST_OFFERS {
        report.add(
            line,
            format!("A connector has at most {MOST_OFFERS} offers."),
            "Keep those that most people want.",
        );
    }
    let names: Vec<_> = settings.iter().map(|(name, _)| name.as_str()).collect();
    let mut offers = Vec::new();
    for item in items.into_iter().take(MOST_OFFERS) {
        let line = item.line;
        let Some(mut fields) = Fields::read(item, line, "an offer", &OFFER, report) else {
            continue;
        };
        let title = fields.require("title", "title: Assigned to me", report);
        let title = title.and_then(|node| read_title(node, report));
        let said = fields.require("settings", "settings: { state: open }", report);
        let Some(Value::Map(entries)) = said.map(|node| node.value) else {
            report.add(
                line,
                "An offer should give settings a value.",
                "Write it as `settings: { state: open }`.",
            );
            continue;
        };
        let mut chosen = BTreeMap::new();
        for Entry { key, line, value } in entries {
            let Some(value) = crate::fields::text(value, "the value of a setting", report) else {
                continue;
            };
            let Some((_, setting)) = settings.iter().find(|(name, _)| *name == key) else {
                let message = format!("There is no setting `{key}`.");
                report.add(line, message, suggest(&key, &names));
                continue;
            };
            if setting.is_yours(&key) {
                report.add(
                    line,
                    format!("`{key}` is about the person, so an offer can't fill it in."),
                    "Remove it.",
                );
            } else if !setting.choices.is_empty() && !setting.choices.contains(&value) {
                report.add(
                    line,
                    format!("`{key}` can't be `{value}`."),
                    format!("Write one of `{}`.", setting.choices.join("`, `")),
                );
            }
            chosen.insert(key, value);
        }
        offers.push(Offer {
            title: title.unwrap_or_default(),
            settings: chosen,
        });
    }
    offers
}

fn read_secret(node: Node, report: &mut Reporter) -> Option<SecretForm> {
    let line = node.line;
    let example = "secret: { server: \"{server}\", form: \"token {}\" }";
    if !matches!(node.value, Value::Map(_)) {
        report.add(
            line,
            "`secret` should say for which server it is, and how it is sent.",
            format!("Write it as `{example}`."),
        );
        return None;
    }
    let mut fields = Fields::read(node, line, "`secret`", &SECRET, report)?;
    let server = fields.require("server", example, report);
    let server = server.and_then(|node| crate::fields::text(node, "`server`", report));
    let header = fields.take("header");
    let header = header.and_then(|node| crate::fields::text(node, "`header`", report));
    let header = header.unwrap_or_else(|| "authorization".to_owned());
    let form = fields.take("form");
    let form = form.and_then(|node| crate::fields::text(node, "`form`", report));
    let form = form.unwrap_or_else(|| "Bearer {}".to_owned());
    let is_name = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if !header.chars().all(is_name) {
        let message = format!("`{header}` can't be the name of a header.");
        report.add(line, message, "Write one such as `authorization`.");
    }
    if form.matches("{}").count() != 1 {
        report.add(
            line,
            "`form` needs `{}` once, where the token goes.",
            "Write it such as `token {}`.",
        );
    }
    let looking = fields.take("for");
    let looking = looking.and_then(|node| {
        let line = node.line;
        let word = crate::fields::text(node, "`for`", report)?;
        if word != "looking" {
            let message = format!("`{word}` isn't something that a token can be for.");
            report.add(line, message, "Write `for: looking`, or remove it.");
        }
        Some(())
    });
    Some(SecretForm {
        server: server?,
        header,
        form,
        looking: looking.is_some(),
    })
}

/// What a connection says whose connector belongs to an extension of somebody else that isn't added
/// on this computer.
pub(crate) fn not_added(uses: &str) -> String {
    format!(
        "The connector `{uses}` is of an extension that isn't added on this computer, or is off."
    )
}

const NOT_ADDED: &str = "Run `flab add`, which asks you about all that is new.";

fn read_connection(
    node: Node,
    yours: bool,
    known: &[&str],
    find: impl FnOnce(&str) -> Option<Connector>,
    report: &mut Reporter,
) -> Option<(Side, Connector)> {
    let allowed: &[&str] = if yours { &YOUR_CONNECTION } else { &CONNECTION };
    let mut fields = Fields::read(node, 1, "a connection", allowed, report)?;
    let title = match yours {
        true => fields.take("title"),
        false => fields.require("title", "title: Work", report),
    };
    let needs_title = !yours || title.is_some();
    let title = title.and_then(|node| read_title(node, report));
    let off = fields.take("off");
    let off = off.is_some_and(|node| read_yes_or_no(node, "`off`", report));
    let uses = fields.require("uses", "uses: github", report)?;
    let line = uses.line;
    let uses = text(uses, "`uses`", report)?;
    if !known.contains(&uses.as_str()) && is_added_name(&uses) {
        report.add(line, not_added(&uses), NOT_ADDED);
        return None;
    }
    if !known.contains(&uses.as_str()) {
        report.add(
            line,
            format!("There is no connector `{uses}`."),
            suggest(&uses, known),
        );
        return None;
    }
    let Some(connector) = find(&uses) else {
        report.add(
            line,
            format!("The connector `{uses}` has mistakes, so it can't be used."),
            format!("Correct `connectors/{uses}/{TOOL_FILE}` first."),
        );
        return None;
    };
    let entries = match fields.take("settings").map(|node| (node.line, node.value)) {
        None | Some((_, Value::Invalid)) => Vec::new(),
        Some((_, Value::Map(entries))) => entries,
        Some((line, _)) => {
            report.add(
                line,
                "`settings` should give each setting a value.",
                "Write it as `settings: { filter: \"is:open\" }`.",
            );
            Vec::new()
        }
    };
    let names = connector.settings.iter();
    let names: Vec<_> = names.map(|(name, _)| name.as_str()).collect();
    let mut given = BTreeMap::new();
    for Entry { key, line, value } in entries {
        if !names.contains(&key.as_str()) {
            let message = format!("`{uses}` has no setting `{key}`.");
            report.add(line, message, suggest(&key, &names));
            continue;
        }
        let value = match value.value {
            Value::Text(value) => value,
            Value::Invalid => continue,
            _ => {
                let message = format!("`{key}` should be a single value.");
                report.add(line, message, "Write it as plain text, in quotes.");
                continue;
            }
        };
        given.insert(key, (value.trim().to_owned(), line));
    }
    let mut settings = BTreeMap::new();
    for (name, setting) in &connector.settings {
        let Some((value, line)) = given.remove(name) else {
            continue;
        };
        if value.contains(hides_text) || value.chars().count() > LONGEST_SETTING {
            report.add(
                line,
                format!("`{name}` has a line break, a character that nobody can see, or more than {LONGEST_SETTING} characters."),
                "Write it on one line, with plain characters.",
            );
        }
        let is_choice = |value: &String| setting.choices.contains(value);
        if !value.is_empty() && !setting.choices.is_empty() && !is_choice(&value) {
            let choices: Vec<_> = setting.choices.iter().map(String::as_str).collect();
            report.add(
                line,
                format!("`{name}` can't be `{value}`."),
                format!("Use one of: {}.", quoted(&choices)),
            );
        }
        settings.insert(name.clone(), value);
    }
    if needs_title && title.is_none() {
        return None;
    }
    let side = Side {
        uses,
        title,
        off,
        settings,
    };
    Some((side, connector))
}

fn plain(node: &Node) -> Json {
    match &node.value {
        Value::Text(text) => json!(text),
        Value::Invalid => Json::Null,
        Value::List(items) => items.iter().map(plain).collect(),
        Value::Map(entries) => {
            let fields = entries.iter();
            let fields = fields.map(|Entry { key, value, .. }| (key.clone(), plain(value)));
            Json::Object(fields.collect())
        }
    }
}
