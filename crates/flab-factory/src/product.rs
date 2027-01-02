use std::{path::Path, str::FromStr};

use croner::parser::{CronParser, Seconds, Year};
use serde::{Deserialize, Serialize};

use crate::{
    address::has_password,
    fields::{Fields, check_name, own_name, read_file, resolve, some_texts, text, texts},
    limits::duration,
    problem::{Problem, Reporter, closest, suggest},
    tool::{hides_text, read_title},
    yaml::{self, Entry, Node, Value},
};

const PRODUCT_FILE: &str = "product.yaml";
/// The longest address of an automation elsewhere, and the longest words about when it starts.
const LONGEST_ADDRESS: usize = 500;
const LONGEST_STARTS: usize = 100;
const LONGEST_PREFIX: usize = 100;
/// How long each command that prepares a private copy may take, unless the product says otherwise.
const PREPARE_SECONDS: u64 = 10 * 60;
/// The question shows them all, so there aren't many and none is long.
const MOST_PREPARE: usize = 20;
const LONGEST_COMMAND: usize = 2_000;
/// Words that a part of an address has when it carries a secret.
const SECRETS: [&str; 7] = [
    "token", "secret", "key", "password", "passwd", "sig", "auth",
];

/// Something you build, and when factories work on it: a validated `product.yaml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    pub name: String,
    pub repositories: Vec<String>,
    /// The command behind each check that factories ask for, in the order they were written.
    pub checks: Vec<Check>,
    /// The factory used unless another one is chosen.
    pub factory: Option<FactoryVersion>,
    pub automations: Vec<Automation>,
    /// Those that start elsewhere, which Flab only shows.
    pub elsewhere: Vec<Declared>,
    /// The commands that prepare each private copy, if there are any.
    pub prepare: Option<Prepare>,
}

/// Commands that prepare a private copy before an agent works in it. Flab runs them only once a
/// person has allowed them as they are. See
/// `docs/decisions/0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepare {
    /// Each is run by `sh` at the top of the copy, in this order.
    pub commands: Vec<String>,
    /// How long each may take.
    pub timeout_seconds: u64,
}

/// An automation that another system starts, and that nobody can read for Flab. It is a line of
/// text that starts nothing. See `docs/decisions/0021-triggers-in-products.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Declared {
    /// The `https` address of its page, where it can be changed.
    pub elsewhere: String,
    pub title: String,
    /// When it starts, in the person's own words.
    pub starts: String,
    /// The beginning of the names of its branches, whose pull requests Flab counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branches: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub command: String,
}

/// A factory at a Git commit, written `feature@4f1c2ab`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryVersion {
    pub factory: String,
    /// A commit hash, which may be abbreviated.
    pub commit: String,
}

/// Starts runs without being asked, once a person has turned it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Automation {
    pub factory: FactoryVersion,
    pub when: Trigger,
    pub overlap: Overlap,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Something happened in a connected system.
    Event {
        /// Written `connector/event`, such as `github/issue.opened`.
        event: String,
        /// Empty if the labels don't matter.
        labels: Vec<String>,
    },
    Schedule {
        /// A cron expression with five fields.
        schedule: String,
        /// An IANA name, such as `Europe/Madrid`.
        timezone: String,
    },
}

/// What to do when the previous run is still going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlap {
    /// Start once it has ended.
    Queue,
    /// Don't start.
    Skip,
}

impl Product {
    /// Reads the product in `folder`. On failure, returns every mistake found.
    pub fn load(folder: &Path) -> Result<Self, Vec<Problem>> {
        read_product(folder, None, None)
    }

    /// The command behind a check.
    pub fn check(&self, name: &str) -> Option<&str> {
        let check = self.checks.iter().find(|check| check.name == name)?;
        Some(&check.command)
    }
}

impl FromStr for FactoryVersion {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (factory, commit) = text.split_once('@').ok_or(())?;
        let is_commit =
            (7..=64).contains(&commit.len()) && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
        if factory.is_empty() || !is_commit {
            return Err(());
        }
        Ok(Self {
            factory: factory.to_owned(),
            commit: commit.to_owned(),
        })
    }
}

/// Like [`Product::load`], but also checks the name and the factories it uses if those are given.
pub(crate) fn read_product(
    folder: &Path,
    expected_name: Option<&str>,
    factories: Option<&[&str]>,
) -> Result<Product, Vec<Problem>> {
    let file = folder.join(PRODUCT_FILE);
    let mut report = Reporter::new(&file);
    let product = read_definition(&file, expected_name, factories, &mut report);
    let problems = report.finish();
    match product {
        Some(product) if problems.is_empty() => Ok(product),
        _ => {
            debug_assert!(!problems.is_empty(), "failed without saying why");
            Err(problems)
        }
    }
}

fn read_definition(
    file: &Path,
    expected_name: Option<&str>,
    factories: Option<&[&str]>,
    report: &mut Reporter,
) -> Option<Product> {
    let content = read_file(file, report)?;
    let node = yaml::parse(&content, 1, report)?;
    let known = [
        "name",
        "repositories",
        "prepare",
        "checks",
        "factory",
        "automations",
    ];
    let mut fields = Fields::read(node, 1, "a product", &known, report)?;
    let name = own_name(&mut fields, expected_name, report);
    let repositories = fields
        .require(
            "repositories",
            "repositories: [github.com/acme/billing]",
            report,
        )
        .map(|node| some_texts(node, "`repositories`", report));
    // The message doesn't repeat it, because it can be shown and logged.
    for (text, line) in repositories.iter().flatten() {
        if has_password(text) {
            report.add(
                *line,
                "A repository has a password or a token in its address, and Flab neither keeps nor \
                 shows it.",
                "Write the host and the path only, such as `github.com/acme/billing`.",
            );
        }
    }
    let prepare = fields
        .take("prepare")
        .and_then(|node| read_prepare(node, report));
    let checks = fields
        .take("checks")
        .map(|node| read_checks(node, report))
        .unwrap_or_default();
    let factory = fields
        .take("factory")
        .and_then(|node| read_version(node, factories, report));
    let (automations, elsewhere) = fields
        .take("automations")
        .map(|node| read_automations(node, factories, report))
        .unwrap_or_default();
    Some(Product {
        name: name?,
        repositories: repositories?
            .into_iter()
            .map(|(text, _)| text)
            .filter(|text| !has_password(text))
            .collect(),
        checks,
        factory,
        automations,
        elsewhere,
        prepare,
    })
}

fn read_prepare(node: Node, report: &mut Reporter) -> Option<Prepare> {
    let line = node.line;
    let known = ["commands", "timeout"];
    let example = "commands: [pnpm install]";
    let mut fields = Fields::read(node, line, "`prepare`", &known, report)?;
    let node = fields.require("commands", example, report)?;
    let commands = some_texts(node, "`commands`", report);
    if commands.len() > MOST_PREPARE {
        let message = format!("`prepare` has more than {MOST_PREPARE} commands.");
        report.add(line, message, "Put them into a script in the repository.");
    }
    for (command, line) in &commands {
        let hides = |c: char| c != '\n' && c != '\t' && hides_text(c);
        if command.len() > LONGEST_COMMAND || command.contains(hides) {
            report.add(
                *line,
                "A command of `prepare` is too long, or has characters that can't be seen.",
                "Put it into a script in the repository.",
            );
        }
    }
    let timeout_seconds = match fields.take("timeout") {
        Some(node) => {
            let line = node.line;
            let text = text(node, "`timeout`", report)?;
            let time = duration(&text).filter(|time| !time.is_zero());
            if time.is_none() {
                report.add(
                    line,
                    format!("`{text}` isn't a time limit."),
                    "Write a number and `s`, `m` or `h`, such as `15m`.",
                );
            }
            time?.as_secs()
        }
        None => PREPARE_SECONDS,
    };
    Some(Prepare {
        commands: commands.into_iter().map(|(command, _)| command).collect(),
        timeout_seconds,
    })
}

fn read_checks(node: Node, report: &mut Reporter) -> Vec<Check> {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Vec::new(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                "`checks` should give each check a command.",
                "Write them as `name: command`, such as `{ test: just test }`.",
            );
            return Vec::new();
        }
    };
    let mut checks = Vec::new();
    for Entry { key, line, value } in entries {
        check_name(&key, line, "the name of a check", report);
        if let Some(command) = text(value, &format!("The command for `{key}`"), report) {
            checks.push(Check { name: key, command });
        }
    }
    checks
}

fn read_version(
    node: Node,
    factories: Option<&[&str]>,
    report: &mut Reporter,
) -> Option<FactoryVersion> {
    let line = node.line;
    let text = text(node, "`factory`", report)?;
    let Ok(version) = text.parse::<FactoryVersion>() else {
        report.add(
            line,
            format!("`{text}` doesn't name a version of a factory."),
            "Write the factory, `@` and a Git commit of at least 7 characters, such as `feature@4f1c2ab`.",
        );
        return None;
    };
    if let Some(factories) = factories {
        let name = &version.factory;
        let message = format!("There is no factory `{name}` (`factories/{name}`).");
        resolve(name, factories, line, message, report)?;
    }
    Some(version)
}

fn read_automations(
    node: Node,
    factories: Option<&[&str]>,
    report: &mut Reporter,
) -> (Vec<Automation>, Vec<Declared>) {
    let (mut own, mut elsewhere) = (Vec::new(), Vec::new());
    match node.value {
        Value::List(items) => {
            for item in items {
                let is_elsewhere = matches!(&item.value, Value::Map(fields)
                    if fields.iter().any(|field| field.key == "elsewhere"));
                if is_elsewhere {
                    elsewhere.extend(read_declared(item, report));
                } else {
                    own.extend(read_automation(item, factories, report));
                }
            }
        }
        Value::Invalid => {}
        Value::Text(_) | Value::Map(_) => {
            report.add(
                node.line,
                "`automations` should be a list.",
                "Start each automation with `- factory: ...` or `- elsewhere: ...`.",
            );
        }
    }
    (own, elsewhere)
}

/// One that starts elsewhere. Its texts are shown as they are, so they are read strictly.
fn read_declared(node: Node, report: &mut Reporter) -> Option<Declared> {
    let line = node.line;
    let known = ["elsewhere", "title", "starts", "branches"];
    let mut fields = Fields::read(node, line, "an automation elsewhere", &known, report)?;
    let address = fields
        .require(
            "elsewhere",
            "elsewhere: https://ci.example.com/schedules/deps",
            report,
        )
        .and_then(|node| read_page(node, report));
    let title = fields
        .require("title", "title: Update dependencies", report)
        .and_then(|node| read_title(node, report));
    let starts = fields
        .require("starts", "starts: Mondays at 6", report)
        .and_then(|node| read_words(node, report));
    let branches = fields
        .take("branches")
        .and_then(|node| read_prefix(node, report));
    Some(Declared {
        elsewhere: address?,
        title: title?,
        starts: starts?,
        branches,
    })
}

/// The address of a page: `https`, and no secret in it. The message doesn't repeat it.
fn read_page(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let address = text(node, "`elsewhere`", report)?;
    let mut wrong = |message: &str, fix: &str| {
        report.add(line, message, fix);
        None
    };
    let example = "Write it like `https://ci.example.com/schedules/deps`.";
    let Some(rest) = address.strip_prefix("https://") else {
        return wrong("`elsewhere` isn't an `https` address.", example);
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let is_odd = |c: char| c.is_whitespace() || c == '\\' || hides_text(c);
    if host.is_empty() || address.contains(is_odd) || address.len() > LONGEST_ADDRESS {
        return wrong(
            "`elsewhere` isn't the address of a page.",
            "Write one with a host, without spaces, of at most 500 characters.",
        );
    }
    let after = rest[host.len()..].to_ascii_lowercase();
    let has_secret = after
        .split(['?', '&', '#', ';'])
        .skip(1)
        .filter_map(|part| part.split_once('='))
        .any(|(name, _)| SECRETS.iter().any(|secret| name.contains(secret)));
    if host.contains('@') || has_secret {
        return wrong(
            "`elsewhere` has a user name, a password or a token in it, and Flab neither keeps nor \
             shows it.",
            "Write the address of the page without it.",
        );
    }
    Some(address)
}

fn read_words(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let words = text(node, "`starts`", report)?;
    let words = words.trim();
    if words.contains(hides_text) || words.chars().count() > LONGEST_STARTS {
        report.add(
            line,
            "`starts` should be a few words on one line.",
            "Say when it starts, such as `Mondays at 6`, in at most 100 characters.",
        );
    }
    Some(words.to_owned())
}

/// The beginning of the name of a branch, as Git allows one.
fn read_prefix(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let prefix = text(node, "`branches`", report)?;
    let is_odd = |c: char| c.is_whitespace() || hides_text(c) || "~^:?*[\\".contains(c);
    if prefix.is_empty()
        || prefix.len() > LONGEST_PREFIX
        || prefix.starts_with(['-', '/', '.'])
        || prefix.contains("..")
        || prefix.contains("//")
        || prefix.contains(is_odd)
    {
        report.add(
            line,
            "`branches` isn't how the name of a branch can begin.",
            "Write the beginning of the names, such as `deps/`.",
        );
        return None;
    }
    Some(prefix)
}

fn read_automation(
    node: Node,
    factories: Option<&[&str]>,
    report: &mut Reporter,
) -> Option<Automation> {
    let line = node.line;
    let known = ["factory", "when", "overlap"];
    let mut fields = Fields::read(node, line, "an automation", &known, report)?;
    let factory = fields
        .require("factory", "factory: feature@4f1c2ab", report)
        .and_then(|node| read_version(node, factories, report));
    let when = fields
        .require("when", "when: { event: github/issue.opened }", report)
        .and_then(|node| read_trigger(node, report));
    let overlap = fields
        .require("overlap", "overlap: skip", report)
        .and_then(|node| read_overlap(node, report));
    Some(Automation {
        factory: factory?,
        when: when?,
        overlap: overlap?,
    })
}

fn read_overlap(node: Node, report: &mut Reporter) -> Option<Overlap> {
    let line = node.line;
    let overlap = text(node, "`overlap`", report)?;
    let message = format!("`{overlap}` isn't a way to handle overlapping runs.");
    match resolve(&overlap, &["queue", "skip"], line, message, report)?.as_str() {
        "queue" => Some(Overlap::Queue),
        _ => Some(Overlap::Skip),
    }
}

fn read_trigger(node: Node, report: &mut Reporter) -> Option<Trigger> {
    let line = node.line;
    let known = ["event", "labels", "schedule", "timezone"];
    let mut fields = Fields::read(node, line, "`when`", &known, report)?;
    let is_event = match (fields.has("event"), fields.has("schedule")) {
        (true, false) => true,
        (false, true) => false,
        (both, _) => {
            let message = if both {
                "`when` has both an `event` and a `schedule`."
            } else {
                "`when` doesn't say what starts the automation."
            };
            let fix = "Use either `event` or `schedule`. For both, write two automations.";
            report.add(line, message, fix);
            return None;
        }
    };
    let (misplaced, needed) = if is_event {
        ("timezone", "schedule")
    } else {
        ("labels", "event")
    };
    if fields.has(misplaced) {
        report.add(
            fields.line_of(misplaced),
            format!("`{misplaced}` only works together with `{needed}`."),
            "Remove it.",
        );
    }

    if is_event {
        let event = read_event(fields.take("event")?, report);
        let labels = fields
            .take("labels")
            .map(|node| texts(node, "`labels`", report))
            .unwrap_or_default();
        Some(Trigger::Event {
            event: event?,
            labels: labels.into_iter().map(|(label, _)| label).collect(),
        })
    } else {
        let schedule = read_schedule(fields.take("schedule")?, report);
        let timezone = fields
            .require("timezone", "timezone: Europe/Madrid", report)
            .and_then(|node| read_timezone(node, report));
        Some(Trigger::Schedule {
            schedule: schedule?,
            timezone: timezone?,
        })
    }
}

fn read_event(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let event = text(node, "`event`", report)?;
    let valid = event.split_once('/').is_some_and(|(connector, name)| {
        !connector.is_empty() && !name.is_empty() && !event.contains(char::is_whitespace)
    });
    if !valid {
        report.add(
            line,
            format!("`{event}` doesn't name an event."),
            "Write the connector, `/` and the event, such as `github/issue.opened`.",
        );
    }
    valid.then_some(event)
}

fn read_schedule(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let schedule = text(node, "`schedule`", report)?;
    let parsed = CronParser::builder()
        .seconds(Seconds::Disallowed)
        .year(Year::Disallowed)
        .build()
        .parse(&schedule);
    if parsed.is_err() {
        report.add(
            line,
            format!("`{schedule}` isn't a valid schedule."),
            "Write five fields: minute, hour, day of the month, month and day of the week. `0 6 * * 1` is Mondays at 6:00.",
        );
        return None;
    }
    Some(schedule)
}

fn read_timezone(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let timezone = text(node, "`timezone`", report)?;
    let known: Vec<_> = jiff_tzdb::available().collect();
    if known.contains(&timezone.as_str()) {
        return Some(timezone);
    }
    let fix = match closest(&timezone, &known) {
        Some(_) => suggest(&timezone, &known),
        None => "Write a region and a city, such as `Europe/Madrid`, or `UTC`.".to_owned(),
    };
    report.add(line, format!("There is no time zone `{timezone}`."), fix);
    None
}
