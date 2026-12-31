//! The query and the block of a panel, which is a tool without code. See
//! `docs/decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields`.
//!
//! What a query means is in `crates/flab-core/src/query.rs` and `ui/tool/src/query.ts`. Here is only
//! how it's written, and which fields Flab's own kinds have.

use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Deref,
};

use serde::{Deserialize, Serialize};

use crate::{
    adds::{is_added_kind, read_kind_name, read_yes_or_no},
    command::Command,
    fields::{Fields, some_texts, text},
    problem::{Reporter, closest, quoted, suggest},
    setting::ToolSetting,
    tool::{KINDS, read_title},
    yaml::{Entry, Node, Value},
};

pub(crate) const FIELDS: [&str; 7] = [
    "from", "where", "since", "group", "measure", "sort", "limit",
];
const MEASURES: [&str; 4] = ["sum", "average", "min", "max"];
const FORMATS: [&str; 8] = [
    "number", "compact", "money", "percent", "duration", "date", "time", "age",
];
const TONES: [&str; 5] = ["good", "attention", "bad", "running", "quiet"];
/// The most rows of an answer, and the most days or weeks.
pub const MOST_ROWS: usize = 1_000;
/// The most lines that make the columns of a board, and the most fields of a second line.
const MOST_RULES: usize = 30;
const MOST_NOTES: usize = 6;

/// What a field of one of Flab's own kinds holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// The id of a thing of this kind.
    Thing(&'static str),
    Text,
    /// Any number of them, such as the labels of a ticket. A value in `where` is one of them.
    Texts,
    /// Any number of these words.
    SomeOf(&'static [&'static str]),
    /// One of these words.
    OneOf(&'static [&'static str]),
    Number,
    Money,
    /// Seconds.
    Duration,
    Time,
}

use Holds::{Duration, Money, Number, OneOf, SomeOf, Text, Texts, Thing, Time};

type Field = (&'static str, Holds);

pub const CONVERSATION_STATES: [&str; 4] = ["asking", "working", "ready", "interrupted"];

/// The states of a run, as the run list says them.
pub const RUN_STATES: [&str; 7] = [
    "queued",
    "running",
    "waiting",
    "unknown",
    "succeeded",
    "failed",
    "cancelled",
];

const RUN: [Field; 19] = [
    ("repository", Texts),
    ("id", Thing("flab/run")),
    ("title", Text),
    ("state", OneOf(&RUN_STATES)),
    ("product", Thing("flab/product")),
    ("factory", Text),
    ("factory_version", Text),
    ("work", Thing("flab/work")),
    ("started", Time),
    ("ended", Time),
    ("cost", Money),
    ("currency", Text),
    ("tokens", Number),
    ("seconds", Duration),
    // The one that it left in your repository, and the commit that Flab made it at.
    ("branch", Text),
    ("branch_commit", Text),
    // The pull request or branch from elsewhere that it works on, the commit of it, and what the
    // checks say about that commit.
    ("of", Text),
    ("of_commit", Text),
    ("checked_here", OneOf(&["passed", "failed", "unknown"])),
];
const CONVERSATION: [Field; 17] = [
    ("repository", Texts),
    ("id", Thing("flab/conversation")),
    ("title", Text),
    ("state", OneOf(&CONVERSATION_STATES)),
    ("product", Thing("flab/product")),
    ("engine", Text),
    ("model", Text),
    ("started", Time),
    ("changed", Time),
    ("answered", Time),
    // Missing unless a message that waits can't be sent.
    ("held", OneOf(&["yes"])),
    ("files", Number),
    ("work", Thing("flab/work")),
    ("turns", Number),
    ("tokens", Number),
    ("cost", Money),
    ("currency", Text),
];
const WORK: [Field; 10] = [
    ("repository", Texts),
    ("id", Thing("flab/work")),
    ("title", Text),
    ("state", OneOf(&["open", "closed"])),
    ("product", Thing("flab/product")),
    ("next_step", Text),
    ("waiting_for", Text),
    ("look_again", Time),
    ("created", Time),
    ("changed", Time),
];
const NOTE: [Field; 6] = [
    ("repository", Texts),
    ("id", Thing("flab/note")),
    ("title", Text),
    ("product", Thing("flab/product")),
    ("decision", OneOf(&["decided", "open"])),
    ("files_changed", Number),
];
/// What a provider can say about a ticket. The rest is for code: `reason`, `changes` and `more`.
const TICKET: [Field; 41] = [
    ("repository", Texts),
    ("id", Thing("flab/ticket")),
    ("title", Text),
    ("state", OneOf(&["open", "closed"])),
    ("container", Text),
    ("people", Texts),
    ("labels", Texts),
    ("milestone", Text),
    ("changed", Time),
    ("url", Text),
    ("connection", Text),
    ("type", OneOf(&["issue", "change"])),
    ("author", Text),
    ("opened", Time),
    ("from", OneOf(&["you", "team", "outside", "bot"])),
    ("last_from", OneOf(&["you", "team", "outside"])),
    ("last_by", Text),
    ("last_at", Time),
    ("answered", OneOf(&["yes", "no"])),
    ("unanswered_since", Time),
    // Each value that an open change has.
    ("draft", SomeOf(&YES_OR_NO)),
    ("checks", SomeOf(&["none", "running", "passed", "failed"])),
    ("review", SomeOf(&["waiting", "approved", "changes_wanted"])),
    ("asks_me", SomeOf(&YES_OR_NO)),
    // Of a pull request: the tickets that it closes, and where its changes are.
    ("closes", Texts),
    ("branch", Text),
    ("branch_repository", Text),
    ("commit", Text),
    ("fork", OneOf(&YES_OR_NO)),
    ("session", Text),
    // The run of Flab that left its branch.
    ("made_by_run", Text),
    // Who made it, and how Flab knows. A `report` is known. `run_branch` says only that a run left a
    // branch of this name.
    ("made_by", OneOf(&["forkline", "claude", "flab"])),
    (
        "made_by_from",
        OneOf(&["report", "run_branch", "link", "branch"]),
    ),
    // Of the work item that was made from the ticket.
    ("work", OneOf(&["open", "closed"])),
    ("next_step", Text),
    ("waiting_for", Text),
    ("look_again", Time),
    // Of what works on it, from a person's press.
    ("agents", SomeOf(&["asking", "working", "stopped"])),
    ("worked_by", Texts),
    // Of the runs that checked it here. `older` means that all of them were for another commit.
    (
        "checked_here",
        OneOf(&["passed", "failed", "unknown", "older"]),
    ),
    ("checked_here_run", Thing("flab/run")),
];
const YES_OR_NO: [&str; 2] = ["true", "false"];
/// The fields of a ticket that are notes of the person on the work item made from it.
const NOTES: [&str; 8] = [
    "work",
    "next_step",
    "waiting_for",
    "look_again",
    "agents",
    "worked_by",
    "checked_here",
    "checked_here_run",
];
const PRODUCT: [Field; 5] = [
    ("id", Thing("flab/product")),
    ("title", Text),
    ("factory", Text),
    ("factory_version", Text),
    ("runs", Number),
];

/// What a query can ask for of one of Flab's own kinds. Nothing for a kind that has no list, or that
/// isn't Flab's.
pub fn fields_of(kind: &str) -> Option<&'static [Field]> {
    match kind {
        "flab/conversation" => Some(&CONVERSATION),
        "flab/run" => Some(&RUN),
        "flab/work" => Some(&WORK),
        "flab/note" => Some(&NOTE),
        "flab/product" => Some(&PRODUCT),
        "flab/ticket" => Some(&TICKET),
        _ => None,
    }
}

/// The time that `since` is about.
pub fn since_field(kind: &str) -> Option<&'static str> {
    match kind {
        "flab/conversation" | "flab/run" => Some("started"),
        "flab/ticket" => Some("changed"),
        "flab/work" => Some("created"),
        kind if is_added_kind(kind) => Some("created"),
        _ => None,
    }
}

/// Everything that a form for panels lets people choose from.
#[derive(Clone, Debug, Serialize)]
pub struct Choices {
    /// Flab's own kinds that a panel can show.
    pub kinds: Vec<KindChoice>,
    pub measures: &'static [&'static str],
    pub blocks: Vec<BlockChoice>,
    pub formats: &'static [&'static str],
    pub tones: &'static [&'static str],
}

#[derive(Clone, Debug, Serialize)]
pub struct KindChoice {
    pub name: &'static str,
    pub fields: Vec<FieldChoice>,
    pub since: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct FieldChoice {
    pub name: &'static str,
    /// `text`, `texts`, `number`, `time` or `thing`.
    pub holds: &'static str,
    /// The only values it can have, if those are known.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub words: &'static [&'static str],
    /// The kind of the thing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub of: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockChoice {
    pub name: &'static str,
    pub options: &'static [&'static str],
}

pub fn choices() -> Choices {
    let field = |(name, holds): &Field| {
        let (holds, words, of): (_, &[&str], _) = match *holds {
            Thing(kind) => ("thing", &[], Some(kind)),
            Text => ("text", &[], None),
            Texts => ("texts", &[], None),
            SomeOf(words) => ("texts", words, None),
            OneOf(words) => ("text", words, None),
            Number | Money | Duration => ("number", &[], None),
            Time => ("time", &[], None),
        };
        FieldChoice {
            name,
            holds,
            words,
            of,
        }
    };
    let kinds = KINDS.iter().filter_map(|name| {
        let fields = fields_of(name)?.iter().map(field).collect();
        Some(KindChoice {
            name,
            fields,
            since: since_field(name).is_some(),
        })
    });
    let blocks = BLOCKS.iter().map(|name| BlockChoice {
        name,
        options: options_of(name),
    });
    Choices {
        kinds: kinds.collect(),
        measures: &MEASURES,
        blocks: blocks.collect(),
        formats: &FORMATS,
        tones: &TONES,
    }
}

/// A tool without code: what it asks for, and how it shows the answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Panel {
    pub query: Query,
    pub show: Show,
    /// The values that its command needs. Each is an input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
}

impl Panel {
    /// The first note on a work item that a panel of tickets asks for or shows, and whether that is
    /// in `query` or `show`.
    pub(crate) fn note_named(&self) -> Option<(&'static str, &str)> {
        if self.query.from != "flab/ticket" {
            return None;
        }
        let is_note = |field: &&str| is_note(field);
        let query = &self.query;
        let sort = query.sort.as_deref();
        let measured = query.measure.as_ref().map(Measure::name);
        let mut asked = query
            .only
            .fields()
            .chain(sort.map(|sort| sort.strip_prefix('-').unwrap_or(sort)))
            .chain(query.group.as_ref().map(Group::field))
            .chain(measured);
        if let Some(field) = asked.find(is_note) {
            return Some(("query", field));
        }
        let (Show::Bars(options)
        | Show::Line(options)
        | Show::Table(options)
        | Show::List(options)
        | Show::Board(options)
        | Show::Number(options)) = &self.show;
        let columns: Vec<&str> = match &options.columns {
            Some(Columns::By(field)) => vec![field],
            Some(Columns::Rules(rules)) => rules.iter().flat_map(|one| one.only.fields()).collect(),
            Some(Columns::Each(columns)) => columns.iter().map(|it| it.field.as_str()).collect(),
            None => Vec::new(),
        };
        let note = options.note.as_ref().map(Note::fields).unwrap_or_default();
        let shown = [&options.title, &options.state, &options.id];
        let mut shown = shown
            .into_iter()
            .flatten()
            .map(String::as_str)
            .chain(note)
            .chain(columns);
        shown.find(is_note).map(|field| ("show", field))
    }
}

/// How the form says to read work items, which is one press there.
pub(crate) const READ_WORK_FIX: &str = "Press “Also read my work items”.";
/// How the form asks which field is the title.
pub(crate) const TITLE_FIX: &str = "Choose it under “First line”.";

/// Whether a field is one of the notes on the work item made from a ticket.
pub(crate) fn is_note(field: &str) -> bool {
    let name = field.split('.').next().unwrap_or_default();
    NOTES.contains(&name)
}

/// As JSON it looks the same as in the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    /// A kind, which has a `/`, or the name of a command.
    pub from: String,
    /// What each field can be. In a panel, `{name}` stands for what an input points at.
    #[serde(default, rename = "where", skip_serializing_if = "Only::is_empty")]
    pub only: Only,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<SinceSaid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Group>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<Measure>,
    /// A field, with a `-` in front for the largest first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// What `where` asks of each field: one of some values, or for a time, how old it is at least.
/// Dereferences to the values.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, Wanted>", into = "BTreeMap<String, Wanted>")]
pub struct Only {
    pub values: BTreeMap<String, Vec<String>>,
    pub older_than: BTreeMap<String, Since>,
}

impl Only {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.older_than.is_empty()
    }

    /// Every field that is asked about.
    pub fn fields(&self) -> impl Iterator<Item = &str> {
        let older = self.older_than.keys();
        self.values.keys().chain(older).map(String::as_str)
    }
}

impl Deref for Only {
    type Target = BTreeMap<String, Vec<String>>;

    fn deref(&self) -> &Self::Target {
        &self.values
    }
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Wanted {
    Values(Vec<String>),
    Older { older_than: Since },
}

impl From<BTreeMap<String, Wanted>> for Only {
    fn from(wanted: BTreeMap<String, Wanted>) -> Self {
        let mut only = Self::default();
        for (field, wanted) in wanted {
            match wanted {
                Wanted::Values(values) => {
                    only.values.insert(field, values);
                }
                Wanted::Older { older_than } => {
                    only.older_than.insert(field, older_than);
                }
            }
        }
        only
    }
}

impl From<Only> for BTreeMap<String, Wanted> {
    fn from(only: Only) -> Self {
        let values = only.values.into_iter();
        let older = only.older_than.into_iter();
        values
            .map(|(field, values)| (field, Wanted::Values(values)))
            .chain(older.map(|(field, older_than)| (field, Wanted::Older { older_than })))
            .collect()
    }
}

/// What `since` says: a time, or in a panel `{name}`, for a setting with choices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SinceSaid {
    Time(Since),
    Setting(String),
}

impl SinceSaid {
    /// Nothing for a setting, which the page puts in before it asks.
    pub fn time(&self) -> Option<Since> {
        match self {
            Self::Time(since) => Some(*since),
            Self::Setting(_) => None,
        }
    }
}

/// What `{name}` can stand for where a query is read.
#[derive(Clone, Copy)]
struct Names<'a> {
    inputs: &'a [(String, String)],
    settings: &'a [(String, ToolSetting)],
}

impl Names<'_> {
    fn setting(&self, name: &str) -> Option<&ToolSetting> {
        let found = self.settings.iter().find(|(one, _)| one == name);
        found.map(|(_, setting)| setting)
    }
}

/// How far back. Days and weeks are those of the calendar, with today in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Since {
    Hours(u32),
    Days(u32),
    Weeks(u32),
}

impl TryFrom<String> for Since {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let wrong = || format!("`{text}` isn't a time that Flab can count back");
        let unit = text.chars().last().ok_or_else(wrong)?;
        let number = &text[..text.len() - unit.len_utf8()];
        if !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(wrong());
        }
        let number = number.parse().ok();
        let number = number.filter(|number| (1..=MOST_ROWS as u32).contains(number));
        let number = number.ok_or_else(wrong)?;
        match unit {
            'h' => Ok(Self::Hours(number)),
            'd' => Ok(Self::Days(number)),
            'w' => Ok(Self::Weeks(number)),
            _ => Err(wrong()),
        }
    }
}

impl From<Since> for String {
    fn from(since: Since) -> Self {
        match since {
            Since::Hours(number) => format!("{number}h"),
            Since::Days(number) => format!("{number}d"),
            Since::Weeks(number) => format!("{number}w"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Day,
    Week,
}

/// What makes one row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Group {
    By(String),
    /// One field with its step.
    Time(BTreeMap<String, Step>),
}

impl Group {
    pub fn field(&self) -> &str {
        match self {
            Self::By(field) => field,
            Self::Time(steps) => steps.keys().next().map_or("", String::as_str),
        }
    }

    pub fn step(&self) -> Option<Step> {
        match self {
            Self::By(_) => None,
            Self::Time(steps) => steps.values().next().copied(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    Count,
    Sum(String),
    Average(String),
    Min(String),
    Max(String),
}

impl Measure {
    /// The name of its value in an answer.
    pub fn name(&self) -> &str {
        match self {
            Self::Count => "count",
            Self::Sum(field) | Self::Average(field) | Self::Min(field) | Self::Max(field) => field,
        }
    }
}

impl Query {
    /// Reads a query from a page. An input has its value already, so nothing here stands for one. Says
    /// the same about a mistake as the check of a file.
    pub fn from_json(json: serde_json::Value) -> Result<Self, String> {
        let mut report = Reporter::new(std::path::Path::new("query"));
        let query = read_query(node_of(json), 1, None, None, &mut report);
        let first = report.finish().into_iter().next();
        match (query, first) {
            (Some(query), None) => Ok(query),
            (_, Some(problem)) => Err(format!("{} {}", problem.message, problem.fix)),
            (None, None) => Err("this isn't a query".to_owned()),
        }
    }

    /// Whether Flab keeps what it asks for. Otherwise a command prints it.
    pub fn is_kept(&self) -> bool {
        self.from.contains('/')
    }

    /// The rows of the answer are results. Otherwise they are things.
    pub fn has_results(&self) -> bool {
        self.group.is_some() || self.measure.is_some()
    }

    /// The fields that a row of the results has.
    fn results(&self) -> Vec<&str> {
        let group = self.group.as_ref().map(Group::field);
        let measure = self.measure.as_ref().map_or("count", Measure::name);
        group.into_iter().chain([measure]).collect()
    }

    /// What a field of the answer holds, if that's known.
    fn holds(&self, field: &str) -> Option<Holds> {
        if self.has_results() && self.measure.as_ref().is_none_or(|by| *by == Measure::Count) {
            let group = self.group.as_ref().map(Group::field);
            if group != Some(field) {
                return Some(Number);
            }
        }
        holds(&self.from, field)
    }

    /// The kind of thing that a row stands for, if Flab knows it.
    fn stands_for(&self) -> Option<String> {
        match (&self.group, &self.measure) {
            (None, None) => Some(self.from.clone()),
            (Some(Group::By(field)), _) => match holds(&self.from, field) {
                Some(Thing(kind)) => Some(kind.to_owned()),
                _ => None,
            },
            _ => None,
        }
    }
}

fn holds(kind: &str, field: &str) -> Option<Holds> {
    let known = fields_of(kind)?;
    let (_, holds) = known.iter().find(|(name, _)| *name == field)?;
    Some(*holds)
}

/// The block that shows the answer, with what is needed for it. Flab fills in what follows from the
/// query, such as that seconds are written as a duration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    Bars(Options),
    Line(Options),
    Table(Options),
    List(Options),
    Board(Options),
    Number(Options),
}

const BLOCKS: [&str; 6] = ["bars", "line", "table", "list", "board", "number"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// A line at this value, or what a bar is a share of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Columns>,
    /// The columns of a board that are always there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<Note>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tones: BTreeMap<String, String>,
    /// The field with the id of what a row stands for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// What to say without any rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Columns {
    /// Of a board: lines that say which card is where. The first one that fits counts. Tried first,
    /// because a column of a table would take a line without its `where` for its own.
    Rules(Vec<Rule>),
    /// Of a table: what each one shows.
    Each(Vec<Column>),
    /// Of a board: the field that says in which column a card is.
    By(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Column {
    pub field: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub state: bool,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub tones: BTreeMap<String, String>,
}

/// Lines with the same title are one column. One without `where` takes the rest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub title: String,
    #[serde(default, rename = "where", skip_serializing_if = "Only::is_empty")]
    pub only: Only,
}

/// The quiet second line of a row or card: one field, or several.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Note {
    Field(String),
    Each(Vec<NotePart>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotePart {
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

impl Note {
    pub fn fields(&self) -> Vec<&str> {
        match self {
            Self::Field(field) => vec![field],
            Self::Each(parts) => parts.iter().map(|part| part.field.as_str()).collect(),
        }
    }
}

/// The input that `{name}` stands for.
pub fn input_of(value: &str) -> Option<&str> {
    let name = value.strip_prefix('{')?.strip_suffix('}')?;
    let is_name = name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    is_name.then_some(name)
}

/// The rest of the tool, as far as a panel depends on it.
pub(crate) struct Around<'a> {
    /// Each with its kind.
    pub inputs: &'a [(String, String)],
    pub selects: &'a [(String, String)],
    pub commands: &'a [(String, Command)],
    /// Also those with a mistake.
    pub command_names: &'a [String],
    pub settings: &'a [(String, ToolSetting)],
}

pub(crate) fn read_panel(
    query: Node,
    show: Node,
    around: &Around,
    line_of: impl Fn(&str) -> usize,
    report: &mut Reporter,
) -> Option<Panel> {
    let line = line_of("query");
    let names = Names {
        inputs: around.inputs,
        settings: around.settings,
    };
    let query = read_query(query, line, Some(names), Some(around.command_names), report);
    // What is said about the block and the inputs depends on the query.
    let mut query = query?;
    let command = around.commands.iter().find(|(name, _)| *name == query.from);
    if command.is_some_and(|(_, command)| command.follows) {
        report.add(
            line,
            format!(
                "`{}` follows its output, and a panel needs all of it.",
                query.from
            ),
            "Remove `follows` from the command, or show its lines with code.",
        );
    }
    let values = command.map(|(_, command)| command.values());
    let values = values.unwrap_or_default().into_iter().map(str::to_owned);
    let values: Vec<_> = values.collect();
    check_inputs(&query, &values, around, &line_of, report);
    let show = read_show(show, &query, around.settings, report)?;
    check_settings_used(&query, &show, around, &line_of, report);
    if matches!(show, Show::Board(_)) {
        // It counts what it shows, and a count of the first hundred would mislead.
        query.limit.get_or_insert(MOST_ROWS);
    }
    check_selects(&query, &show, around.selects, line_of("selects"), report);
    Some(Panel {
        query,
        show,
        values,
    })
}

fn check_inputs(
    query: &Query,
    values: &[String],
    around: &Around,
    line_of: &impl Fn(&str) -> usize,
    report: &mut Reporter,
) {
    let names: Vec<_> = around.inputs.iter().map(|(name, _)| &**name).collect();
    for value in values {
        if !names.contains(&value.as_str()) {
            let message = format!(
                "The command `{}` needs a value for `{value}`, but the panel has no input with \
                 that name.",
                query.from
            );
            let near = closest(value, &names).map(|near| format!("Did you mean `{{{near}}}`?"));
            let file = near.clone().unwrap_or_else(|| {
                format!("Add it, for example `inputs: {{ {value}: flab/product }}`.")
            });
            let form = near.unwrap_or_else(|| {
                format!("Add it under “What it follows”, with the name {value}.")
            });
            report.add_or(
                line_of("commands"),
                (message.clone(), file),
                (message, form),
            );
        }
    }
    // One with a mistake may have used it.
    let from_broken = !query.is_kept()
        && !around
            .commands
            .iter()
            .any(|(command, _)| *command == query.from);
    let used = query.only.values().flatten();
    let used: BTreeSet<_> = used.filter_map(|value| input_of(value)).collect();
    for name in names {
        if !from_broken && !used.contains(name) && !values.iter().any(|value| value == name) {
            let field = around.inputs.iter().find(|(input, _)| input == name);
            let kind = field.map_or("flab/product", |(_, kind)| kind);
            let field = kind.split('/').next_back().unwrap_or(name);
            let message =
                format!("Nothing uses the input `{name}`, so the panel wouldn't follow it.");
            let file = format!(
                "Use it, for example `where: {{ {field}: \"{{{name}}}\" }}`, or remove it."
            );
            let form = format!(
                "Under “Only some of them”, give a field the value {{{name}}}, or remove “{name}” \
                 under “What it follows”."
            );
            report.add_or(
                line_of("inputs"),
                (message, file),
                (
                    format!("Nothing uses “{name}” yet, so the panel wouldn't follow it."),
                    form,
                ),
            );
        }
    }
}

fn check_selects(
    query: &Query,
    show: &Show,
    selects: &[(String, String)],
    line: usize,
    report: &mut Reporter,
) {
    let mut selects = selects.iter();
    let Some((name, kind)) = selects.next() else {
        return;
    };
    if selects.next().is_some() {
        let message = "A panel can select one thing, and this has more.";
        report.add_or(
            line,
            (message, "Keep the one that a row stands for."),
            (
                message,
                "Under “What others can follow”, keep the one that a row stands for.",
            ),
        );
        return;
    }
    let options = match show {
        Show::Bars(options) | Show::Table(options) | Show::List(options) | Show::Board(options) => {
            options
        }
        Show::Line(_) | Show::Number(_) => {
            report.add_or(
                line,
                (
                    "Nobody can select anything in a `line` or a `number`.",
                    "Remove `selects`, or use `bars`, `table`, `list` or `board`.",
                ),
                (
                    "Nobody can select anything in a line or one number.",
                    "Remove it under “What others can follow”, or show bars, a table, a list or a \
                     board.",
                ),
            );
            return;
        }
    };
    if query.is_kept() {
        let of = query.stands_for();
        if of.as_ref() != Some(kind) {
            let message = match &of {
                Some(of) => format!("A row here stands for a `{of}`, not for a `{kind}`."),
                None => "A row here doesn't stand for one thing.".to_owned(),
            };
            let (file, form) = match of {
                Some(of) => (
                    format!("Write `selects: {{ {name}: {of} }}`."),
                    format!("Under “What others can follow”, choose the kind {of}."),
                ),
                None => (
                    "Remove `selects`.".to_owned(),
                    "Remove it under “What others can follow”.".to_owned(),
                ),
            };
            report.add_or(line, (message.clone(), file), (message, form));
        }
    } else if options.id.is_none() {
        let message = "Flab doesn't know which field has the id of what a row stands for.";
        report.add_or(
            line,
            (
                message,
                "Say it in `show`, for example `show: { list: { title: name, id: name } }`.",
            ),
            (message, "Choose it under “Id of a row”."),
        );
    }
}

/// What a panel declares and never asks for does nothing.
fn check_settings_used(
    query: &Query,
    show: &Show,
    around: &Around,
    line_of: &impl Fn(&str) -> usize,
    report: &mut Reporter,
) {
    let (Show::Bars(options)
    | Show::Line(options)
    | Show::Table(options)
    | Show::List(options)
    | Show::Board(options)
    | Show::Number(options)) = show;
    let rules = match &options.columns {
        Some(Columns::Rules(rules)) => rules.as_slice(),
        _ => &[],
    };
    let wheres = rules
        .iter()
        .map(|rule| &rule.only)
        .chain(std::iter::once(&query.only));
    let since = match &query.since {
        Some(SinceSaid::Setting(value)) => Some(value),
        _ => None,
    };
    let values = wheres.flat_map(|only| only.values.values().flatten());
    let used: BTreeSet<_> = values
        .chain(since)
        .filter_map(|one| input_of(one))
        .collect();
    for (name, _) in around.settings {
        if !used.contains(name.as_str()) {
            report.add(
                line_of("settings"),
                format!("Nothing uses the setting `{name}`, so changing it would change nothing."),
                format!(
                    "Use it, for example `where: {{ factory: \"{{{name}}}\" }}`, or remove it."
                ),
            );
        }
        if around.inputs.iter().any(|(input, _)| input == name) {
            report.add(
                line_of("settings"),
                format!("`{name}` is an input and a setting, and `{{{name}}}` could be either."),
                "Give one of them another name.",
            );
        }
    }
}

/// Reads a query. `names` are what `{name}` can stand for, and `commands` the names of the tool's commands.
fn read_query(
    node: Node,
    line: usize,
    names: Option<Names>,
    commands: Option<&[String]>,
    report: &mut Reporter,
) -> Option<Query> {
    let mut fields = Fields::read(node, line, "`query`", &FIELDS, report)?;
    let from = fields.require("from", "from: flab/run", report);
    let from = from.and_then(|node| read_from(node, commands, report));
    // Nothing else can be checked without it.
    let from = from?;
    let only = fields.take("where");
    let only = only.map(|node| read_where(node, &from, names, false, report));
    let since = fields.take("since");
    let since = since.and_then(|node| read_since(node, &from, names, report));
    let group = fields.take("group");
    let group = group.map(|node| read_group(node, &from, report));
    let measure = fields.take("measure");
    let measure = measure.map(|node| read_measure(node, &from, report));
    // What the rows have depends on these two, and so does all that follows.
    let (group, measure) = match (group, measure) {
        (Some(None), _) | (_, Some(None)) => return None,
        (group, measure) => (group.flatten(), measure.flatten()),
    };
    let mut query = Query {
        from,
        only: only.unwrap_or_default(),
        since,
        group,
        measure,
        sort: None,
        limit: None,
    };
    if let [group, measure] = query.results()[..]
        && group == measure
    {
        report.add(
            fields.line_of("measure"),
            format!("`{group}` can't be the group and what is measured."),
            "Use another field for one of them.",
        );
    }
    let sort = fields.take("sort");
    query.sort = sort.and_then(|node| read_sort(node, &query, report));
    let limit = fields.take("limit");
    query.limit = limit.and_then(|node| {
        let line = node.line;
        let limit = text(node, "`limit`", report)?;
        let number = limit.parse().ok();
        let number = number.filter(|number| (1..=MOST_ROWS).contains(number));
        if number.is_none() {
            report.add(
                line,
                format!("`limit` can't be `{limit}`."),
                format!("Write a whole number from 1 to {MOST_ROWS}."),
            );
        }
        number
    });
    Some(query)
}

fn read_from(node: Node, commands: Option<&[String]>, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let from = text(node, "`from`", report)?;
    let commands = commands.unwrap_or_default();
    if commands.contains(&from) {
        return Some(from);
    }
    if from.contains('/') {
        let kind = read_kind_name(&from, line, report)?;
        if KINDS.contains(&kind.as_str()) && fields_of(&kind).is_none() {
            report.add(
                line,
                format!("There is no list of every `{kind}`, so a panel can't show one."),
                "Use `flab/run`, `flab/conversation`, `flab/work`, `flab/product` or `flab/ticket`, or a kind that a tool adds.",
            );
            return None;
        }
        return Some(kind);
    }
    let commands: Vec<_> = commands.iter().map(String::as_str).collect();
    let of_flab = format!("flab/{from}");
    let fix = if let Some(near) = closest(&from, &commands) {
        format!("Did you mean `{near}`?")
    } else if let Some(near) = closest(&of_flab, &KINDS) {
        format!("Did you mean `{near}`?")
    } else {
        "Write a kind, such as `flab/run`, or the name of one of the tool's `commands`.".to_owned()
    };
    report.add(line, format!("There is no kind or command `{from}`."), fix);
    None
}

/// Reports a field that one of Flab's own kinds doesn't have. The others can have any.
fn read_field(node: Node, what: &str, from: &str, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let field = text(node, what, report)?;
    check_field(&field, from, line, report).then_some(field)
}

/// What only one tracker has. Nobody but its provider knows what there is.
fn is_more(field: &str, from: &str) -> bool {
    from == "flab/ticket" && field.starts_with("more.")
}

fn check_field(field: &str, from: &str, line: usize, report: &mut Reporter) -> bool {
    let Some(known) = fields_of(from) else {
        return true;
    };
    let names: Vec<_> = known.iter().map(|(name, _)| *name).collect();
    if names.contains(&field) || is_more(field, from) {
        return true;
    }
    let message = format!("A `{from}` has no field `{field}`.");
    report.add(line, message, suggest(field, &names));
    false
}

/// Reports a field that can't be compared with a text or be a group. `what` is `where`, `group` or
/// `columns`.
fn check_is_text(field: &str, from: &str, what: &str, line: usize, report: &mut Reporter) -> bool {
    let (holds, fix) = match holds(from, field) {
        None | Some(Text | Thing(_) | OneOf(_)) => return true,
        Some(Texts | SomeOf(_)) if what == "where" => return true,
        Some(Texts | SomeOf(_)) => (
            "a list",
            "Use a field with one text, such as `state`.".to_owned(),
        ),
        Some(Number | Money | Duration) => (
            "a number",
            "Use a field with a text, such as `product`.".to_owned(),
        ),
        Some(Time) if what == "where" => (
            "a time",
            "Write `{ older_than: 30d }`, or use `since` for what is new enough.".to_owned(),
        ),
        Some(Time) if what == "columns" => (
            "a time",
            "Use a field with a text, such as `state`.".to_owned(),
        ),
        Some(Time) => ("a time", format!("Say how: `group: {{ {field}: day }}`.")),
    };
    let message = format!("`{field}` is {holds}, so it doesn't work in `{what}` like this.");
    report.add(line, message, fix);
    false
}

fn read_where(
    node: Node,
    from: &str,
    names: Option<Names>,
    is_column: bool,
    report: &mut Reporter,
) -> Only {
    let entries = match node.value {
        Value::Map(entries) => entries,
        Value::Invalid => return Only::default(),
        Value::Text(_) | Value::List(_) => {
            report.add(
                node.line,
                "`where` should give each field a value.",
                "Write it as `where: { state: failed }`.",
            );
            return Only::default();
        }
    };
    let mut only = Only::default();
    for Entry { key, line, value } in entries {
        if !check_field(&key, from, line, report) {
            continue;
        }
        if matches!(&value.value, Value::Map(of) if of.iter().any(|one| one.key == "older_than")) {
            if let Some(age) = read_older_than(value, &key, from, report) {
                only.older_than.insert(key, age);
            }
            continue;
        }
        if !check_is_text(&key, from, "where", line, report) {
            continue;
        }
        let what = format!("`{key}`");
        let values = match value.value {
            Value::List(items) => {
                let items = items.into_iter().map(|item| unquoted(item, names));
                let items = Node {
                    line,
                    value: Value::List(items.collect()),
                };
                some_texts(items, &what, report)
            }
            _ => text(unquoted(value, names), &what, report)
                .map(|text| (text, line))
                .into_iter()
                .collect(),
        };
        for (value, line) in &values {
            check_value(&key, value, from, names, is_column, *line, report);
        }
        let values = values.into_iter().map(|(value, _)| value).collect();
        only.values.insert(key, values);
    }
    only
}

/// `{ older_than: 30d }`: a time that is at least so long ago.
fn read_older_than(node: Node, field: &str, from: &str, report: &mut Reporter) -> Option<Since> {
    let line = node.line;
    if holds(from, field).is_some_and(|holds| holds != Time) {
        report.add(
            line,
            format!("`{field}` isn't a time, so it has no age."),
            "Use `older_than` with a time, such as `last_at`.",
        );
        return None;
    }
    let mut fields = Fields::read(node, line, format!("`{field}`"), &["older_than"], report)?;
    let node = fields.take("older_than")?;
    read_time(node, "`older_than`", report)
}

/// `24h`, `7d` or `4w`.
fn read_time(node: Node, what: &str, report: &mut Reporter) -> Option<Since> {
    let line = node.line;
    let time = text(node, what, report)?;
    match Since::try_from(time) {
        Ok(time) => Some(time),
        Err(message) => {
            report.add(
                line,
                format!("{message}."),
                "Write hours, days or weeks as `24h`, `7d` or `4w`, up to 1000 of them.",
            );
            None
        }
    }
}

/// `{product}` without quotes is a group of fields in YAML. In a panel it can only mean the input.
fn unquoted(node: Node, names: Option<Names>) -> Node {
    if names.is_some()
        && let Value::Map(entries) = &node.value
        && let [Entry { key, value, .. }] = entries.as_slice()
        && matches!(&value.value, Value::Text(text) if text.is_empty())
    {
        return Node {
            line: node.line,
            value: Value::Text(format!("{{{key}}}")),
        };
    }
    node
}

fn check_value(
    field: &str,
    value: &str,
    from: &str,
    names: Option<Names>,
    is_column: bool,
    line: usize,
    report: &mut Reporter,
) {
    let holds = holds(from, field);
    if let Some(all) = names
        && let Some(name) = input_of(value)
    {
        if let Some(setting) = all.setting(name) {
            if let Some(OneOf(words) | SomeOf(words)) = holds {
                for choice in setting
                    .choices
                    .iter()
                    .filter(|one| !words.contains(&one.as_str()))
                {
                    let message = format!(
                        "The `{field}` of a `{from}` is never `{choice}`, which `{name}` can be."
                    );
                    report.add(line, message, suggest(choice, words));
                }
            }
            return;
        }
        let inputs = all.inputs;
        if is_column {
            report.add(
                line,
                "The `where` of a column can't follow an input.",
                "Write a value, or a setting. The `where` of `query` can follow an input.",
            );
            return;
        }
        let Some((_, kind)) = inputs.iter().find(|(input, _)| input == name) else {
            let names: Vec<_> = inputs.iter().map(|(name, _)| name.as_str()).collect();
            let fix = match closest(name, &names) {
                Some(near) => format!("Did you mean `{{{near}}}`?"),
                None => format!("Add it, for example `inputs: {{ {name}: flab/product }}`."),
            };
            report.add(line, format!("This panel has no input `{name}`."), fix);
            return;
        };
        match holds {
            Some(Thing(of)) if of == kind => {}
            Some(Thing(of)) => report.add(
                line,
                format!("`{field}` is a `{of}`, but the input `{name}` is a `{kind}`."),
                format!("Use an input of the kind `{of}`."),
            ),
            Some(_) => report.add(
                line,
                format!("`{field}` can't follow an input, because it isn't the id of a thing."),
                "Write a value, such as `where: { state: failed }`.",
            ),
            None => {}
        }
        return;
    }
    if let Some(OneOf(words) | SomeOf(words)) = holds
        && !words.contains(&value)
    {
        let message = format!("The `{field}` of a `{from}` is never `{value}`.");
        report.add(line, message, suggest(value, words));
    }
}

fn read_since(
    node: Node,
    from: &str,
    names: Option<Names>,
    report: &mut Reporter,
) -> Option<SinceSaid> {
    let line = node.line;
    if since_field(from).is_none() {
        let (message, fix) = if from.contains('/') {
            (
                format!("Flab doesn't know since when there is a `{from}`."),
                "Remove `since`.",
            )
        } else {
            (
                "Flab doesn't know which time `since` means in what a command prints.".to_owned(),
                "Remove `since`, and let the command print only what is new enough.",
            )
        };
        report.add(line, message, fix);
        return None;
    }
    let node = unquoted(node, names);
    if let Some(all) = names
        && let Value::Text(value) = &node.value
        && let Some(name) = input_of(value)
    {
        let how = "Declare it with choices, such as `choices: [7d, 30d]`.";
        let Some(setting) = all.setting(name) else {
            let message = format!("There is no setting `{name}`.");
            report.add(line, message, how);
            return None;
        };
        if setting.choices.is_empty() {
            let message = format!("`since` needs one of some choices, and `{name}` is free text.");
            report.add(line, message, how);
        }
        for choice in &setting.choices {
            if Since::try_from(choice.clone()).is_err() {
                report.add(
                    line,
                    format!(
                        "`{choice}`, which `{name}` can be, isn't a time that Flab can count back."
                    ),
                    "Write hours, days or weeks as `24h`, `7d` or `4w`.",
                );
            }
        }
        return Some(SinceSaid::Setting(value.clone()));
    }
    read_time(node, "`since`", report).map(SinceSaid::Time)
}

fn read_group(node: Node, from: &str, report: &mut Reporter) -> Option<Group> {
    let line = node.line;
    let Value::Map(entries) = node.value else {
        let field = read_field(node, "`group`", from, report)?;
        return check_is_text(&field, from, "group", line, report).then_some(Group::By(field));
    };
    let mut entries = entries.into_iter();
    let (Some(Entry { key, line, value }), None) = (entries.next(), entries.next()) else {
        report.add(
            line,
            "`group` should have one field.",
            "Write it as `group: factory` or `group: { started: day }`.",
        );
        return None;
    };
    if input_of(&format!("{{{key}}}")).is_some()
        && matches!(&value.value, Value::Text(text) if text.is_empty())
    {
        report.add(
            line,
            "`group` can't follow an input, because an input points at a thing and not at a field.",
            format!("Write a field, such as `group: {key}`."),
        );
        return None;
    }
    if !check_field(&key, from, line, report) {
        return None;
    }
    if holds(from, &key).is_some_and(|holds| holds != Time) {
        report.add(
            line,
            format!("`{key}` isn't a time, so it has no days or weeks."),
            format!("Write `group: {key}`."),
        );
        return None;
    }
    let step = text(value, "The step of `group`", report)?;
    let step = match step.as_str() {
        "day" => Step::Day,
        "week" => Step::Week,
        _ => {
            let message = format!("Flab can't group by `{step}`.");
            report.add(line, message, suggest(&step, &["day", "week"]));
            return None;
        }
    };
    Some(Group::Time(BTreeMap::from([(key, step)])))
}

fn read_measure(node: Node, from: &str, report: &mut Reporter) -> Option<Measure> {
    let line = node.line;
    let examples = "Write `measure: count`, or one of `sum`, `average`, `min` and `max` with a \
                    field, such as `measure: { sum: cost }`.";
    let mut entries = match node.value {
        Value::Map(entries) => entries.into_iter(),
        Value::Text(word) if word == "count" => return Some(Measure::Count),
        Value::Invalid => return None,
        Value::Text(_) | Value::List(_) => {
            report.add(line, "`measure` doesn't say what to work out.", examples);
            return None;
        }
    };
    let (Some(Entry { key, line, value }), None) = (entries.next(), entries.next()) else {
        report.add(line, "`measure` should have one field.", examples);
        return None;
    };
    if !MEASURES.contains(&key.as_str()) {
        let message = format!("Flab can't work out `{key}`.");
        let fix = match closest(&key, &MEASURES) {
            Some(near) => format!("Did you mean `{near}`?"),
            None => examples.to_owned(),
        };
        report.add(line, message, fix);
        return None;
    }
    let field = read_field(value, &format!("`{key}`"), from, report)?;
    if holds(from, &field).is_some_and(|holds| !matches!(holds, Number | Money | Duration)) {
        let known = fields_of(from).unwrap_or_default().iter();
        let numbers = known.filter(|(_, holds)| matches!(holds, Number | Money | Duration));
        let numbers: Vec<_> = numbers.map(|(name, _)| *name).collect();
        report.add(
            line,
            format!("`{field}` isn't a number."),
            if numbers.is_empty() {
                format!("A `{from}` has no numbers. Use `measure: count`.")
            } else {
                format!("Use one of: {}.", quoted(&numbers))
            },
        );
        return None;
    }
    Some(match key.as_str() {
        "sum" => Measure::Sum(field),
        "average" => Measure::Average(field),
        "min" => Measure::Min(field),
        _ => Measure::Max(field),
    })
}

fn read_sort(node: Node, query: &Query, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let sort = text(node, "`sort`", report)?;
    let field = sort.strip_prefix('-').unwrap_or(&sort);
    check_shown(field, query, line, report).then_some(sort)
}

/// Whether a row of the answer has this field.
fn check_shown(field: &str, query: &Query, line: usize, report: &mut Reporter) -> bool {
    if !query.has_results() {
        return check_field(field, &query.from, line, report);
    }
    let results = query.results();
    if results.contains(&field) {
        return true;
    }
    let message = format!("A row here has no `{field}`, only what is grouped and measured.");
    report.add(line, message, suggest(field, &results));
    false
}

fn read_show(
    node: Node,
    query: &Query,
    settings: &[(String, ToolSetting)],
    report: &mut Reporter,
) -> Option<Show> {
    let node_line = node.line;
    let (name, line, options) = match node.value {
        Value::Text(name) => (name, node_line, None),
        Value::Map(entries) if entries.len() == 1 => {
            let Entry { key, line, value } = entries.into_iter().next()?;
            (key, line, Some(value))
        }
        Value::Invalid => return None,
        Value::Map(_) | Value::List(_) => {
            report.add(
                node_line,
                "`show` should name one block.",
                "Write it as `show: bars` or `show: { table: { columns: [title, state] } }`.",
            );
            return None;
        }
    };
    if !BLOCKS.contains(&name.as_str()) {
        let message = format!("A panel can't show a `{name}`.");
        report.add(line, message, suggest(&name, &BLOCKS));
        return None;
    }
    let options = options.unwrap_or(Node {
        line,
        value: Value::Map(Vec::new()),
    });
    let options = read_options(options, &name, line, query, settings, report);
    if let Some([file, form]) = does_not_fit(&name, query) {
        report.add_or(line, file, form);
        return None;
    }
    let options = options?;
    Some(match name.as_str() {
        "bars" => Show::Bars(options),
        "line" => Show::Line(options),
        "table" => Show::Table(options),
        "list" => Show::List(options),
        "board" => Show::Board(options),
        _ => Show::Number(options),
    })
}

/// In a file's words, and in the form's.
fn does_not_fit(block: &str, query: &Query) -> Option<[(&'static str, &'static str); 2]> {
    let step = query.group.as_ref().and_then(Group::step);
    match block {
        "bars" if query.group.is_none() => Some([
            (
                "`bars` needs a bar for each group, and this query has none.",
                "Add a `group`, for example `group: factory`.",
            ),
            (
                "Bars need a group, to have a bar for each.",
                "Choose a field under “Group by”.",
            ),
        ]),
        "line" if step.is_none() => Some([
            (
                "`line` needs values over time, and this query has none.",
                "Group it by day or week, for example `group: { started: day }`.",
            ),
            (
                "A line needs values over time.",
                "Under “Group by”, choose a time.",
            ),
        ]),
        "board" if query.has_results() => Some([
            (
                "`board` shows the things themselves, and this query only has values.",
                "Remove `group` and `measure`, or show `bars`.",
            ),
            (
                "A board shows the things themselves, and this has only values.",
                "Under “Group by” choose “Don’t group them”, and under “Measure” nothing, or show bars.",
            ),
        ]),
        "number" if query.group.is_some() => Some([
            (
                "`number` shows one value, and this query has one for each group.",
                "Remove `group`, or show `bars`.",
            ),
            (
                "One number shows one value, and this has one for each group.",
                "Under “Group by” choose “Don’t group them”, or show bars.",
            ),
        ]),
        "number" if query.measure.is_none() => Some([
            (
                "`number` shows one value, and this query has none.",
                "Add a `measure`, for example `measure: count`.",
            ),
            (
                "One number shows one value, and this has none.",
                "Choose what to count under “Measure”.",
            ),
        ]),
        _ => None,
    }
}

fn options_of(block: &str) -> &'static [&'static str] {
    match block {
        "bars" | "line" => &["limit", "format", "currency", "empty"],
        "number" => &["format", "currency", "empty"],
        "table" => &["columns", "id", "empty"],
        "board" => &[
            "columns", "order", "title", "note", "format", "currency", "state", "tones", "id",
            "empty",
        ],
        _ => &[
            "title", "note", "format", "currency", "state", "tones", "id", "empty",
        ],
    }
}

fn read_options(
    node: Node,
    block: &str,
    line: usize,
    query: &Query,
    settings: &[(String, ToolSetting)],
    report: &mut Reporter,
) -> Option<Options> {
    let known = options_of(block);
    let mut fields = Fields::read(node, line, format!("`{block}`"), known, report)?;
    let mut options = Options::default();
    if let Some(node) = fields.take("limit") {
        let line = node.line;
        let limit = text(node, "`limit`", report)?;
        options.limit = limit.parse().ok().filter(|limit: &f64| limit.is_finite());
        if options.limit.is_none() {
            let message = format!("`limit` can't be `{limit}`.");
            report.add(line, message, "Write a number.");
        }
    }
    let measured = query.measure.as_ref().map_or("count", Measure::name);
    options.format = fields
        .take("format")
        .and_then(|node| read_format(node, report));
    options.currency = fields
        .take("currency")
        .and_then(|node| text(node, "`currency`", report));
    if matches!(block, "bars" | "line" | "number") && options.format.is_none() {
        options.format = format_of(query, measured);
    }
    options.empty = fields
        .take("empty")
        .and_then(|node| text(node, "`empty`", report));
    if let Some(node) = fields.take("id") {
        if query.is_kept() {
            report.add(
                node.line,
                "Flab knows the id of what a row stands for.",
                "Remove `id`. It is only for what a command prints.",
            );
        } else {
            options.id = text(node, "`id`", report);
        }
    }
    if block == "table" {
        let columns = read_columns(fields.take("columns"), line, query, report)?;
        options.columns = Some(Columns::Each(columns));
    }
    if block == "board" && !query.has_results() {
        match fields.take("columns") {
            // A list of fields is what a table has, and is said as that mistake below.
            Some(Node {
                value: Value::List(lines),
                line,
            }) if lines.is_empty()
                || lines.iter().any(|one| matches!(one.value, Value::Map(_))) =>
            {
                if fields.has("order") {
                    report.add(
                        fields.line_of("order"),
                        "`order` is for columns from one field, and these have lines.",
                        "Remove it. The columns are in the order of the lines.",
                    );
                    fields.take("order");
                }
                options.columns = Some(Columns::Rules(read_rules(
                    lines, line, query, settings, report,
                )));
            }
            columns => {
                let field = read_column_field(columns, line, query, report)?;
                options.order = read_order(fields.take("order"), &field, query, report);
                options.columns = Some(Columns::By(field));
            }
        }
    }
    if matches!(block, "list" | "board") {
        let mut shown = |name: &str, report: &mut Reporter| {
            let node = fields.take(name)?;
            let line = node.line;
            let field = text(node, &format!("`{name}`"), report)?;
            check_shown(&field, query, line, report).then_some(field)
        };
        options.title = shown("title", report);
        options.state = shown("state", report);
        options.tones = read_tones(fields.take("tones"), report);
        options.note = fields
            .take("note")
            .and_then(|node| read_note(node, query, report));
        fill_list(&mut options, block, &fields, query, report);
    }
    Some(options)
}

/// The lines of a board: `{ title: Answer them, where: { last_from: outside } }`.
fn read_rules(
    nodes: Vec<Node>,
    line: usize,
    query: &Query,
    settings: &[(String, ToolSetting)],
    report: &mut Reporter,
) -> Vec<Rule> {
    let how = "Write each as `{ title: New, where: { answered: no } }`, and the last one without \
               `where` for the rest.";
    if nodes.is_empty() || nodes.len() > MOST_RULES {
        report.add(
            line,
            format!("A `board` has from 1 to {MOST_RULES} lines in `columns`."),
            how,
        );
    }
    let lines = nodes.into_iter().take(MOST_RULES);
    lines
        .filter_map(|node| {
            let line = node.line;
            let known = ["title", "where"];
            let mut fields = Fields::read(node, line, "a column", &known, report)?;
            let title = fields.require("title", "title: New", report);
            let title = title.and_then(|node| read_title(node, report));
            let only = fields.take("where");
            let names = Names {
                inputs: &[],
                settings,
            };
            let only = only.map(|node| read_where(node, &query.from, Some(names), true, report));
            let only = only.unwrap_or_default();
            Some(Rule {
                title: title?,
                only,
            })
        })
        .collect()
}

/// `note: author`, or a list such as `[author, { field: opened, format: age }]`.
fn read_note(node: Node, query: &Query, report: &mut Reporter) -> Option<Note> {
    let line = node.line;
    let Value::List(parts) = node.value else {
        let field = text(node, "`note`", report)?;
        return check_shown(&field, query, line, report).then_some(Note::Field(field));
    };
    if parts.is_empty() || parts.len() > MOST_NOTES {
        report.add(
            line,
            format!("`note` has from 1 to {MOST_NOTES} fields."),
            "Write it as `note: [author, container]`.",
        );
    }
    let parts = parts.into_iter().take(MOST_NOTES);
    let parts = parts.filter_map(|node| {
        let line = node.line;
        let mut part = NotePart {
            field: String::new(),
            format: None,
        };
        if let Value::Text(_) = node.value {
            part.field = text(node, "A field of `note`", report)?;
        } else {
            let known = ["field", "format"];
            let mut fields = Fields::read(node, line, "a field of `note`", &known, report)?;
            let field = fields.require("field", "field: opened", report)?;
            part.field = text(field, "`field`", report)?;
            let format = fields.take("format");
            part.format = format.and_then(|node| read_format(node, report));
        }
        if !check_shown(&part.field, query, line, report) {
            return None;
        }
        part.format = part.format.or_else(|| format_of(query, &part.field));
        Some(part)
    });
    Some(Note::Each(parts.collect()))
}

/// The field that makes the columns of a board.
fn read_column_field(
    node: Option<Node>,
    line: usize,
    query: &Query,
    report: &mut Reporter,
) -> Option<String> {
    let Some(node) = node else {
        if matches!(holds(&query.from, "state"), Some(OneOf(_))) {
            return Some("state".to_owned());
        }
        report.add(
            line,
            "`columns` is missing from `board`.",
            "Say which field makes the columns, for example \
             `show: { board: { columns: state, title: name } }`.",
        );
        return None;
    };
    let line = node.line;
    if matches!(node.value, Value::List(_) | Value::Map(_)) {
        report.add(
            line,
            "`columns` of a `board` should be one field.",
            "Write one field, such as `columns: state`, or a list of lines with a `title` and \
             `where`.",
        );
        return None;
    }
    let field = text(node, "`columns`", report)?;
    let is_good = check_field(&field, &query.from, line, report)
        && check_is_text(&field, &query.from, "columns", line, report);
    is_good.then_some(field)
}

/// The columns that are always there. Flab knows them for its own states.
fn read_order(
    node: Option<Node>,
    field: &str,
    query: &Query,
    report: &mut Reporter,
) -> Vec<String> {
    let Some(node) = node else {
        return match holds(&query.from, field) {
            Some(OneOf(words)) => words.iter().map(|word| (*word).to_owned()).collect(),
            _ => Vec::new(),
        };
    };
    let words = some_texts(node, "`order`", report);
    for (word, line) in &words {
        check_value(field, word, &query.from, None, false, *line, report);
    }
    words.into_iter().map(|(word, _)| word).collect()
}

/// What a list or a board shows if nobody says it.
fn fill_list(
    options: &mut Options,
    block: &str,
    fields: &Fields,
    query: &Query,
    report: &mut Reporter,
) {
    if query.has_results() {
        let results = query.results();
        let measured = results.last().map(|name| (*name).to_owned());
        if let Some(group) = &query.group {
            options
                .title
                .get_or_insert_with(|| group.field().to_owned());
            options.note = options.note.take().or(measured.map(Note::Field));
        } else {
            options.title = options.title.take().or(measured);
        }
    } else if fields_of(&query.from).is_some() {
        options.title.get_or_insert_with(|| "title".to_owned());
        // A card doesn't have to say the name of its own column.
        let is_said = options.columns == Some(Columns::By("state".to_owned()));
        // Nor the state that all of them have.
        let is_one = query.only.get("state").is_some_and(|one| one.len() == 1);
        if !is_said && !is_one && matches!(holds(&query.from, "state"), Some(OneOf(_))) {
            options.state.get_or_insert_with(|| "state".to_owned());
        }
    } else if !fields.has("title") {
        let file = match block {
            "board" => "Say it, for example `show: { board: { columns: status, title: name } }`.",
            _ => "Say it, for example `show: { list: { title: name } }`.",
        };
        report.add_or(
            fields.line_of("title"),
            ("Flab doesn't know which field to show as the title.", file),
            ("Which field is the title?", TITLE_FIX),
        );
    }
    if options.format.is_none()
        && let Some(Note::Field(note)) = &options.note
    {
        options.format = format_of(query, note);
    }
}

fn read_columns(
    node: Option<Node>,
    line: usize,
    query: &Query,
    report: &mut Reporter,
) -> Option<Vec<Column>> {
    let columns = match node {
        None if query.has_results() => {
            let results = query.results().into_iter();
            let texts = results.map(|name| Node {
                line,
                value: Value::Text(name.to_owned()),
            });
            texts.collect()
        }
        None => {
            report.add(
                line,
                "`columns` is missing from `table`.",
                "Say which fields to show, for example \
                 `show: { table: { columns: [title, state] } }`.",
            );
            return None;
        }
        Some(node) => match node.value {
            Value::List(columns) if !columns.is_empty() => columns,
            Value::Invalid => return None,
            _ => {
                report.add(
                    node.line,
                    "`columns` should be a list of fields.",
                    "Write it as `columns: [title, state]`.",
                );
                return None;
            }
        },
    };
    let columns = columns.into_iter().filter_map(|node| {
        let line = node.line;
        let mut column = Column::default();
        if let Value::Text(_) = node.value {
            column.field = text(node, "A column", report)?;
        } else {
            let known = ["field", "title", "format", "currency", "state", "tones"];
            let mut fields = Fields::read(node, line, "a column", &known, report)?;
            let field = fields.require("field", "field: state", report)?;
            column.field = text(field, "`field`", report)?;
            let title = fields.take("title");
            column.title = title.and_then(|node| read_title(node, report));
            let format = fields.take("format");
            column.format = format.and_then(|node| read_format(node, report));
            let currency = fields.take("currency");
            column.currency = currency.and_then(|node| text(node, "`currency`", report));
            let state = fields.take("state");
            column.state = state.is_some_and(|node| read_yes_or_no(node, "`state`", report));
            column.tones = read_tones(fields.take("tones"), report);
        }
        if !check_shown(&column.field, query, line, report) {
            return None;
        }
        if column.format.is_none() {
            column.format = format_of(query, &column.field);
        }
        column.state |= matches!(query.holds(&column.field), Some(OneOf(_)));
        Some(column)
    });
    Some(columns.collect())
}

/// How to write a field, if that follows from what it holds.
fn format_of(query: &Query, field: &str) -> Option<String> {
    let group = query.group.as_ref();
    if group.is_some_and(|group| group.step().is_some() && group.field() == field) {
        return Some("date".to_owned());
    }
    let format = match query.holds(field)? {
        Money => "money",
        Duration => "duration",
        Time => "time",
        Thing(_) | Text | Texts | SomeOf(_) | OneOf(_) | Number => return None,
    };
    Some(format.to_owned())
}

fn read_format(node: Node, report: &mut Reporter) -> Option<String> {
    let line = node.line;
    let format = text(node, "`format`", report)?;
    if FORMATS.contains(&format.as_str()) {
        return Some(format);
    }
    let message = format!("There is no format `{format}`.");
    report.add(line, message, suggest(&format, &FORMATS));
    None
}

fn read_tones(node: Option<Node>, report: &mut Reporter) -> BTreeMap<String, String> {
    let entries = match node {
        None => return BTreeMap::new(),
        Some(Node {
            value: Value::Map(entries),
            ..
        }) => entries,
        Some(node) => {
            report.add(
                node.line,
                "`tones` should give words a meaning.",
                "Write it as `tones: { Pending: attention }`.",
            );
            return BTreeMap::new();
        }
    };
    let mut tones = BTreeMap::new();
    for Entry { key, line, value } in entries {
        let Some(tone) = text(value, &format!("The tone of `{key}`"), report) else {
            continue;
        };
        if TONES.contains(&tone.as_str()) {
            tones.insert(key, tone);
        } else {
            let message = format!("There is no tone `{tone}`.");
            report.add(line, message, suggest(&tone, &TONES));
        }
    }
    tones
}

/// The same tree as for a file, so that the same function reads both.
fn node_of(json: serde_json::Value) -> Node {
    use serde_json::Value as Json;
    let value = match json {
        Json::Null => Value::Text(String::new()),
        Json::Bool(is) => Value::Text(is.to_string()),
        Json::Number(number) => Value::Text(number.to_string()),
        Json::String(text) => Value::Text(text),
        Json::Array(items) => Value::List(items.into_iter().map(node_of).collect()),
        Json::Object(fields) => {
            let entries = fields.into_iter().map(|(key, value)| Entry {
                key,
                line: 1,
                value: node_of(value),
            });
            Value::Map(entries.collect())
        }
    };
    Node { line: 1, value }
}
