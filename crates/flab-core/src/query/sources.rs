//! What a query can ask about: the fields of Flab's own kinds, which `flab-factory` lists, and the data
//! that tools share.

use std::collections::{BTreeSet, HashMap, HashSet};

use flab_factory::{Query, repository_address};
use flab_runner::run::{AgentState, Request};
use serde_json::{Map, Value, json};

use super::{Answer, Moment, Row, answer};
use crate::model::{Of, Product, Ref, Run, Waiting, Work, WorkState};
use crate::places::of_page;
use crate::when::When;
use crate::{ConversationSummary, Core, NoteSummary, Result};

impl Core {
    /// Answers the query of a panel, as someone sees it at this moment. A query about the output of a
    /// command is for the page that ran it.
    pub fn query(&self, query: &Query, moment: &Moment) -> Result<Answer> {
        answer(query, self.rows(&query.from)?, moment)
    }

    fn rows(&self, kind: &str) -> Result<Vec<Row>> {
        let flab = |fields: Vec<Value>| {
            let rows = fields.into_iter().map(|data| {
                let id = data["id"].as_str().map(str::to_owned);
                row(id.map(|id| Ref::local(kind, id)), data)
            });
            rows.collect()
        };
        Ok(match kind {
            "flab/run" => {
                let mut runs = self.index()?.run_fields()?;
                let places = self.places()?;
                for run in &mut runs {
                    // A check from elsewhere already says its own.
                    if run.get("of").is_none() {
                        let of = places.of_product(run["product"].as_str());
                        put_repository(run, of);
                    }
                }
                flab(runs)
            }
            "flab/conversation" => {
                let mut all = self.index()?.conversations()?;
                self.place_conversations(&mut all)?;
                flab(all.iter().map(conversation_fields).collect())
            }
            "flab/work" => {
                let mut works = self.index()?.plain_works()?;
                let places = self.places()?;
                for work in &mut works {
                    work.repository = places.of_work(work);
                }
                flab(works.iter().map(work_fields).collect())
            }
            "flab/product" => flab(self.list_products()?.iter().map(product_fields).collect()),
            "flab/note" => flab(
                self.product_notes(None)?
                    .notes
                    .iter()
                    .map(note_fields)
                    .collect(),
            ),
            // They aren't on this computer. `Tools` asks the connections, while somebody looks.
            "flab/ticket" => Vec::new(),
            _ => {
                let records = self.records(kind)?.into_iter().map(|record| {
                    let mut data = record.data;
                    let mut add = |name: &str, value: Value| {
                        data.entry(name).or_insert(value);
                    };
                    add("id", record.reference.id.clone().into());
                    add("created", json!(record.created));
                    add("changed", json!(record.changed));
                    row(Some(record.reference), Value::Object(data))
                });
                records.collect()
            }
        })
    }
}

fn row(reference: Option<Ref>, data: Value) -> Row {
    Row {
        reference,
        data,
        unknown: 0,
    }
}

/// Without what isn't known.
fn fields<const N: usize>(all: [(&str, Value); N]) -> Value {
    let known = all.into_iter().filter(|(_, value)| !value.is_null());
    let known = known.map(|(name, value)| (name.to_owned(), value));
    Value::Object(known.collect::<Map<_, _>>())
}

/// Adds the fact to what is known of a thing. None isn't known, and is left out.
fn put_repository(data: &mut Value, of: Vec<String>) {
    if let (Value::Object(data), false) = (data, of.is_empty()) {
        data.insert("repository".to_owned(), json!(of));
    }
}

fn list_of(all: &[String]) -> Value {
    Some(all)
        .filter(|all| !all.is_empty())
        .map_or(Value::Null, |all| json!(all))
}

/// The name of a factory, and that with a short version, from `feature@4f1c2ab...`.
fn factory(full: Option<&String>) -> (Value, Value) {
    let Some(full) = full else {
        return (Value::Null, Value::Null);
    };
    let Some((name, version)) = full.split_once('@') else {
        return (json!(full), json!(full));
    };
    let short: String = version.chars().take(7).collect();
    (json!(name), json!(format!("{name}@{short}")))
}

fn note_fields(note: &NoteSummary) -> Value {
    // Only a note with a question is a decision.
    let decision = note.question.as_ref().map(|_| match note.answer {
        Some(_) => "decided",
        None => "open",
    });
    fields([
        ("repository", list_of(&note.repository)),
        ("id", json!(note.reference.id)),
        ("title", json!(note.title)),
        ("product", json!(note.product)),
        ("decision", json!(decision)),
        ("files_changed", json!(note.files_changed)),
    ])
}

pub fn run_fields(run: &Run) -> Value {
    let summary = &run.summary;
    let usage = &run.usage;
    // More was used than this says, so nobody should add it up.
    let known = |value: Value| {
        if usage.incomplete { Value::Null } else { value }
    };
    let tokens = usage.tokens.as_ref().map(|tokens| tokens.total);
    let cost = match &usage.cost {
        Some(cost) => json!({"amount": cost.amount, "currency": cost.currency}),
        // No engine did anything. Otherwise nobody said what it cost.
        None if tokens == Some(0) => json!(0),
        None => Value::Null,
    };
    // In a list these are one word: how it ended, or else what it's doing.
    let state = json!(summary.state);
    let state = state.get("result").or(state.get("state")).cloned();
    let (factory, version) = factory(summary.factory.as_ref());
    fields([
        ("id", json!(summary.reference.id)),
        ("title", json!(summary.title)),
        ("state", json!(state)),
        ("product", json!(summary.product)),
        ("factory", factory),
        ("factory_version", version),
        ("work", json!(summary.work.as_ref().map(|work| &work.id))),
        ("started", json!(summary.created)),
        ("ended", json!(summary.ended)),
        ("cost", known(cost)),
        (
            "currency",
            json!(usage.cost.as_ref().map(|cost| &cost.currency)),
        ),
        ("tokens", known(json!(tokens))),
        ("seconds", known(json!(usage.seconds))),
        (
            "branch",
            json!(run.branch.as_ref().map(|branch| &branch.name)),
        ),
        (
            "branch_commit",
            json!(run.branch.as_ref().map(|branch| &branch.commit)),
        ),
        ("of", json!(summary.of.as_ref().map(name_of))),
        ("of_commit", json!(summary.of.as_ref().map(|of| &of.commit))),
        ("checked_here", json!(summary.checked_here)),
        // Only a check from elsewhere says it here. The others are where their product is.
        (
            "repository",
            json!(
                summary
                    .of
                    .as_ref()
                    .and_then(|of| repository_address(&of.repository))
                    .map(|address| [address])
            ),
        ),
    ])
}

/// The address of the pull request, or else the repository and the branch.
fn name_of(of: &Of) -> String {
    let name = of.reference.strip_prefix("refs/heads/");
    let name = name.unwrap_or(&of.reference);
    let branch = || format!("{} {name}", of.repository);
    of.url.clone().unwrap_or_else(branch)
}

fn conversation_fields(one: &ConversationSummary) -> Value {
    let cost = one.usage.cost.as_ref();
    let tokens = one.usage.tokens.as_ref();
    fields([
        ("id", json!(one.reference.id)),
        ("title", json!(one.title)),
        ("state", json!(one.state)),
        ("product", json!(one.product)),
        ("repository", list_of(&one.repository)),
        ("engine", json!(one.engine)),
        ("model", json!(one.model)),
        ("started", json!(one.started)),
        ("changed", json!(one.changed)),
        ("answered", json!(one.answered)),
        // That a message can't be sent, and no words of why.
        ("held", json!(one.held.as_ref().map(|_| "yes"))),
        ("files", json!(Some(one.files).filter(|files| *files > 0))),
        ("work", json!(one.work.as_ref().map(|work| &work.id))),
        ("turns", json!(one.turns)),
        ("tokens", json!(tokens.map(|tokens| tokens.total))),
        (
            "cost",
            json!(cost.map(|cost| json!({"amount": cost.amount, "currency": cost.currency}))),
        ),
        ("currency", json!(cost.map(|cost| &cost.currency))),
    ])
}

fn work_fields(work: &Work) -> Value {
    let waiting = work.waiting_for.as_ref().map(|waiting| match waiting {
        Waiting::Person { name } | Waiting::Deployment { name } => name.clone(),
        Waiting::Date { date } => date.to_string(),
        Waiting::Text { text } => text.clone(),
    });
    fields([
        ("id", json!(work.reference.id)),
        ("title", json!(work.title)),
        ("state", json!(work.state)),
        ("product", json!(work.product)),
        ("repository", list_of(&work.repository)),
        ("next_step", json!(work.next_step)),
        ("waiting_for", json!(waiting)),
        (
            "look_again",
            json!(work.look_again.as_ref().map(plain_time)),
        ),
        ("created", json!(work.created)),
        ("changed", json!(work.changed)),
    ])
}

/// What Flab itself knows about tickets, by their address.
#[derive(Default)]
pub struct AboutTickets {
    /// The newest first.
    pub works: Vec<Work>,
    on: HashMap<String, On>,
    left: Left,
    checked: Checked,
    /// The pull requests that Forkline named, as [`comparable`] writes their addresses. Who asks
    /// adds them, from what Flab has of the connections.
    pub reported: HashSet<String>,
}

/// The branches that runs of Flab left, each by the address of its repository in small letters and
/// its name, with the commits that Flab made them at and the run of each, the newest run first.
type Left = HashMap<(String, String), Vec<(Option<String>, String)>>;

/// The runs that checked a pull request here, by its address as [`comparable`] writes it. The newest
/// first.
type Checked = HashMap<String, Vec<Check>>;

struct Check {
    run: String,
    product: Option<String>,
    commit: String,
    /// `passed`, `failed` or `unknown`.
    result: String,
    /// The checks said something then, also if the product has others since.
    has_said: bool,
}

/// What works on a ticket.
#[derive(Default)]
struct On {
    /// Of `asking`, `working` and `stopped`, those that something is.
    agents: BTreeSet<&'static str>,
    /// The engines and factories.
    by: BTreeSet<String>,
}

pub struct ByTicket<'a> {
    works: HashMap<&'a str, &'a Work>,
    on: &'a HashMap<String, On>,
    left: &'a Left,
    checked: &'a Checked,
    reported: &'a HashSet<String>,
}

/// The address of the ticket that it was made from.
pub fn ticket_of(work: &Work) -> Option<&str> {
    // Items from before have the older kind.
    let source = work.source.as_ref();
    let source = source.filter(|it| ["flab/ticket", "tickets/ticket"].contains(&it.kind.as_str()));
    source.and_then(|it| it.url.as_deref())
}

impl Core {
    /// The address of the ticket that a work item was made from.
    pub fn ticket_of_work(&self, id: &str) -> Result<Option<String>> {
        let works = self.index()?.plain_works()?;
        let work = works.iter().find(|work| work.reference.id == id);
        Ok(work.and_then(ticket_of).map(str::to_owned))
    }

    /// Which work items there are, and what works on which ticket. Only what a person's press made
    /// counts: the source of a work item, and the cards that were sent in a conversation.
    pub fn about_tickets(&self) -> Result<AboutTickets> {
        let index = self.index()?;
        let works = index.plain_works()?;
        let conversations = index.conversations()?;
        let mut talked = Vec::new();
        for one in conversations {
            if one.works_on.is_empty() {
                continue;
            }
            let found = index.conversation(&one.reference.id)?;
            let agents = found.and_then(|it| it.more).map(|more| more.agents);
            talked.push(Talked {
                id: one.reference.id,
                on: one.works_on,
                engine: one.engine,
                agents: agents.into_iter().flatten().map(|it| it.state).collect(),
            });
        }
        let runs = index.run_fields()?;
        let on = on_tickets(&works, &talked, &runs);
        drop(index);
        let left = self.left_by_runs(&runs)?;
        Ok(AboutTickets {
            works,
            on,
            left,
            checked: checked_by(&runs, |run, product| self.has_these_checks(run, product)),
            reported: HashSet::new(),
        })
    }

    /// Whether the product still has the checks that this run ran. Otherwise nobody knows what those
    /// that it has now would say.
    fn has_these_checks(&self, run: &str, product: Option<&str>) -> bool {
        let now = product.and_then(|name| self.settings().ok()?.product(name).ok());
        let then = self.folder(run).ok();
        let then = then.and_then(|folder| Request::load(&folder).ok());
        now.zip(then)
            .is_some_and(|(now, then)| now.checks == then.checks)
    }

    /// The branches that runs left, each with the repositories of its product.
    fn left_by_runs(&self, runs: &[Value]) -> Result<Left> {
        let mut left = runs
            .iter()
            .filter_map(|run| Some((run["product"].as_str()?, run["branch"].as_str()?, run)))
            .peekable();
        if left.peek().is_none() {
            return Ok(Left::new());
        }
        let settings = self.settings()?;
        let mut found = Left::new();
        for (product, branch, run) in left {
            // One that is gone or has a mistake says nothing.
            let Ok(product) = settings.product(product) else {
                continue;
            };
            for repository in product.repositories {
                let Some(address) = repository_address(&repository) else {
                    continue;
                };
                let at = (address.to_lowercase(), branch.to_owned());
                let commit = run["branch_commit"].as_str().map(str::to_lowercase);
                let id = run["id"].as_str().unwrap_or_default().to_owned();
                found.entry(at).or_default().push((commit, id));
            }
        }
        Ok(found)
    }
}

/// A conversation that a ticket was sent to.
struct Talked {
    id: String,
    on: Vec<String>,
    engine: Option<String>,
    agents: Vec<AgentState>,
}

fn on_tickets(works: &[Work], talked: &[Talked], runs: &[Value]) -> HashMap<String, On> {
    // A work item is on what it was made from, also through a conversation.
    let sent: HashMap<&str, &[String]> = talked
        .iter()
        .map(|one| (one.id.as_str(), one.on.as_slice()))
        .collect();
    let mut of_work: HashMap<&str, Vec<&str>> = HashMap::new();
    for work in works {
        let mut urls: Vec<_> = ticket_of(work).into_iter().collect();
        let source = work.source.as_ref();
        let source = source.filter(|it| it.kind == "flab/conversation");
        if let Some(cards) = source.and_then(|it| sent.get(it.id.as_str())) {
            urls.extend(cards.iter().map(String::as_str));
        }
        if !urls.is_empty() {
            of_work.insert(&work.reference.id, urls);
        }
    }
    let mut on: HashMap<String, On> = HashMap::new();
    for one in talked {
        for url in &one.on {
            let on = on.entry(url.clone()).or_default();
            let words = one.agents.iter().filter_map(|state| agent_word(*state));
            on.agents.extend(words);
            on.by.extend(one.engine.clone());
        }
    }
    // One that checks a pull request doesn't work on it, and has its own field.
    for run in runs.iter().filter(|run| run["of"].is_null()) {
        let Some(urls) = run["work"].as_str().and_then(|work| of_work.get(work)) else {
            continue;
        };
        let word = match run["state"].as_str() {
            Some("waiting") => Some("asking"),
            Some("queued" | "running") => Some("working"),
            Some("failed" | "cancelled" | "interrupted") => Some("stopped"),
            _ => None,
        };
        for url in urls {
            let on = on.entry((*url).to_owned()).or_default();
            on.agents.extend(word);
            on.by.extend(run["factory"].as_str().map(str::to_owned));
        }
    }
    on
}

/// `is_current` says whether a run ran the checks that its product has now.
fn checked_by(runs: &[Value], is_current: impl Fn(&str, Option<&str>) -> bool) -> Checked {
    let mut checked = Checked::new();
    for run in runs {
        let text = |name: &str| run[name].as_str().map(str::to_owned);
        if let (Some(of), Some(run), Some(commit), Some(mut result)) = (
            text("of"),
            text("id"),
            text("of_commit"),
            text("checked_here"),
        ) {
            let product = text("product");
            let has_said = result != "unknown";
            if result == "passed" && !is_current(&run, product.as_deref()) {
                "unknown".clone_into(&mut result);
            }
            let check = Check {
                run,
                product,
                commit,
                result,
                has_said,
            };
            checked.entry(comparable(&of)).or_default().push(check);
        }
    }
    checked
}

/// What the runs say about the commit that a pull request has now, and which run says it.
///
/// Of each product, the newest one that has a result counts, because one that ended half way takes
/// nothing back. Several products can be in one repository. Then one that failed says more than all
/// that passed, and one without a result more than those that have one.
fn checked_here<'a>(checks: &'a [Check], now: Option<&str>) -> Option<(&'a str, &'a str)> {
    let last = checks.first()?;
    let Some(now) = now else {
        // The connection doesn't say which commit it has, so nobody knows whether this is still true.
        return Some(("unknown", &last.run));
    };
    let of_now = checks
        .iter()
        .filter(|check| check.commit.eq_ignore_ascii_case(now));
    let mut of_products: Vec<&Check> = Vec::new();
    for check in of_now {
        let mut before = of_products.iter_mut();
        match before.find(|before| before.product == check.product) {
            None => of_products.push(check),
            Some(found) if !found.has_said && check.has_said => *found = check,
            Some(_) => {}
        }
    }
    let weight = |check: &&Check| match check.result.as_str() {
        "failed" => 2,
        "passed" => 0,
        _ => 1,
    };
    // Of several, the last one, so the newest.
    let Some(says) = of_products.into_iter().rev().max_by_key(weight) else {
        return Some(("older", &last.run));
    };
    Some((&says.result, &says.run))
}

fn agent_word(state: AgentState) -> Option<&'static str> {
    match state {
        AgentState::Asking => Some("asking"),
        AgentState::Queued | AgentState::Starting | AgentState::Working | AgentState::Waiting => {
            Some("working")
        }
        AgentState::Failed | AgentState::Stopped => Some("stopped"),
        AgentState::Done | AgentState::Unknown => None,
    }
}

/// The work item of each ticket, by the address that it was made from. Of several, an open one goes
/// before a closed one, and otherwise the newest.
pub fn by_ticket(about: &AboutTickets) -> ByTicket<'_> {
    let mut found: HashMap<&str, &Work> = HashMap::new();
    for work in &about.works {
        let Some(url) = ticket_of(work) else {
            continue;
        };
        let kept = found.entry(url).or_insert(work);
        if kept.state != WorkState::Open && work.state == WorkState::Open {
            *kept = work;
        }
    }
    ByTicket {
        works: found,
        on: &about.on,
        left: &about.left,
        checked: &about.checked,
        reported: &about.reported,
    }
}

/// Who made a pull request, and how Flab knows. A report is what a run of Flab left, if the newest
/// commit is still the one that Flab made, or what Forkline named. `run_branch` is a branch with the
/// name of one that a run left, where Flab can't say that for the newest commit. The others are
/// claims, because anybody can write an address into a text or call a branch `claude/…`. Nothing may
/// depend on them but what a page says.
/// The run of Flab that left the branch of a pull request: the one that left its newest commit, or
/// else the newest run that left a branch of this name. It is a link and no claim, because the
/// branch is in a repository of the run's product.
fn run_of(data: &Map<String, Value>, known: &ByTicket<'_>) -> Option<String> {
    let text = |name: &str| data.get(name).and_then(Value::as_str);
    if text("type") != Some("change") {
        return None;
    }
    let repository =
        repository_of_branch(text("url")?, text("container"), text("branch_repository"))?;
    let runs = known.left.get(&(repository, text("branch")?.to_owned()))?;
    let newest = text("commit").map(str::to_lowercase);
    let exact = runs
        .iter()
        .find(|(commit, _)| *commit == newest && newest.is_some());
    exact.or_else(|| runs.first()).map(|(_, id)| id.clone())
}

fn made_by(
    data: &Map<String, Value>,
    known: &ByTicket<'_>,
) -> Option<(&'static str, &'static str)> {
    let text = |name: &str| data.get(name).and_then(Value::as_str);
    if text("type") != Some("change") {
        return None;
    }
    let url = text("url")?;
    let branch = text("branch");
    let left = branch.and_then(|branch| {
        let repository = repository_of_branch(url, text("container"), text("branch_repository"))?;
        known.left.get(&(repository, branch.to_owned()))
    });
    // Somebody may have added commits to it, or pushed others under its name.
    let is_as_left = left.zip(text("commit")).is_some_and(|(runs, newest)| {
        let newest = newest.to_lowercase();
        runs.iter()
            .any(|(commit, _)| commit.as_ref() == Some(&newest))
    });
    if is_as_left {
        Some(("flab", "report"))
    } else if known.reported.contains(&comparable(url)) {
        Some(("forkline", "report"))
    } else if left.is_some() {
        Some(("flab", "run_branch"))
    } else if text("session").is_some() {
        Some(("claude", "link"))
    } else if branch.is_some_and(|branch| branch.starts_with("claude/")) {
        Some(("claude", "branch"))
    } else {
        None
    }
}

/// The address of a pull request as two of them are compared.
pub fn comparable(url: &str) -> String {
    url.trim_end_matches('/').to_lowercase()
}

/// The address of the repository that has the branch of a pull request, such as
/// `github.com/robin/shop`: the host of the pull request, with the name of the branch's repository.
/// Somebody else's branch of the same name is in another one.
fn repository_of_branch(
    url: &str,
    container: Option<&str>,
    branch_repository: Option<&str>,
) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let (host, _) = rest.split_once(&format!("/{}/", container?))?;
    let address = repository_address(&format!("https://{host}/{}", branch_repository?))?;
    Some(address.to_lowercase())
}

/// Adds to a ticket what follows from its open changes, from the work item made from it and from
/// what works on it. See `docs/decisions/0089-dashboards-are-configured.md`.
pub fn ticket_facts(data: &mut Map<String, Value>, known: &ByTicket<'_>) {
    let text = |name: &str| data.get(name).and_then(Value::as_str);
    if let Some(repository) = text("url")
        .zip(text("container"))
        .and_then(|(url, container)| of_page(url, Some(container)))
    {
        data.insert("repository".to_owned(), json!([repository]));
    }
    if let Some(Value::Array(changes)) = data.get("changes") {
        let open = changes.iter().filter(|change| change["state"] == "open");
        let open: Vec<_> = open.cloned().collect();
        for name in ["draft", "checks", "review", "asks_me"] {
            let mut values: Vec<Value> = Vec::new();
            for value in open.iter().filter_map(|change| change.get(name)) {
                if !values.contains(value) {
                    values.push(value.clone());
                }
            }
            // An empty list says that there is none. It isn't said if nobody knows.
            if open.is_empty() || !values.is_empty() {
                data.insert(name.to_owned(), values.into());
            }
        }
    }
    if let Some((who, from)) = made_by(data, known) {
        data.insert("made_by".to_owned(), json!(who));
        data.insert("made_by_from".to_owned(), json!(from));
    }
    if let Some(run) = run_of(data, known) {
        data.insert("made_by_run".to_owned(), json!(run));
    }
    // The address tells tickets apart.
    let url = data.get("url").and_then(Value::as_str).map(str::to_owned);
    let url = url.as_deref();
    if let Some(on) = url.and_then(|url| known.on.get(url)) {
        data.insert("agents".to_owned(), json!(on.agents));
        data.insert("worked_by".to_owned(), json!(on.by));
    }
    let checks = url.and_then(|url| known.checked.get(&comparable(url)));
    let now = data.get("commit").and_then(Value::as_str);
    if let Some((result, run)) = checks.and_then(|checks| checked_here(checks, now)) {
        let (result, run) = (json!(result), json!(run));
        data.insert("checked_here".to_owned(), result);
        data.insert("checked_here_run".to_owned(), run);
    }
    let Some(work) = url.and_then(|url| known.works.get(url)) else {
        return;
    };
    let fields = work_fields(work);
    for (name, of) in [
        ("work", "state"),
        ("next_step", "next_step"),
        ("waiting_for", "waiting_for"),
        ("look_again", "look_again"),
    ] {
        if let Some(value) = fields.get(of) {
            data.insert(name.to_owned(), value.clone());
        }
    }
}

/// Without the name of the time zone, which only Flab writes after a time.
fn plain_time(when: &When) -> String {
    let text = when.to_string();
    let plain = text.split('[').next().unwrap_or_default();
    plain.to_owned()
}

fn product_fields(product: &Product) -> Value {
    let (factory, version) = factory(product.factory.as_ref());
    fields([
        ("id", json!(product.name)),
        ("title", json!(product.name)),
        ("factory", factory),
        ("factory_version", version),
        ("runs", json!(product.runs.len())),
    ])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use flab_factory::fields_of;
    use flab_runner::run::{RunResult, State, Usage};
    use serde_json::from_value;

    use super::*;
    use crate::model::{Source, Summary};

    fn run(state: State, usage: Usage) -> Run {
        let summary: Summary = from_value(json!({
            "ref": Ref::run("r1"),
            "title": "Add a button",
            "state": "queued",
            "work": Ref::work("w1"),
            "product": "shop",
            "factory": format!("feature@{}", "4f1c2ab9".repeat(5)),
            "created": "2026-12-23T10:00:00Z",
            "ended": "2026-12-23T11:00:00Z",
            "problems": [],
        }))
        .unwrap();
        Run {
            summary: Summary { state, ..summary },
            start: None,
            stages: Vec::new(),
            usage,
            limits: None,
            allowed: None,
            visits: Vec::new(),
            answers: Vec::new(),
            asked: Vec::new(),
            resumed: Vec::new(),
            branch: None,
            goal: None,
            unknown: Vec::new(),
            warning: Vec::new(),
            context: Vec::new(),
        }
    }

    fn usage(tokens: u64, cost: Option<f64>, incomplete: bool) -> Usage {
        Usage {
            tokens: from_value(json!({"input": tokens, "output": 0, "total": tokens})).unwrap(),
            cost: cost
                .map(|amount| from_value(json!({"amount": amount, "currency": "USD"})).unwrap()),
            incomplete,
            seconds: 60.0,
        }
    }

    fn names(data: &Value) -> BTreeSet<&str> {
        data.as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect()
    }

    fn listed(kind: &str) -> BTreeSet<&'static str> {
        let fields = fields_of(kind).unwrap();
        fields.iter().map(|(name, _)| *name).collect()
    }

    /// What `flab check` accepts is what there is.
    #[test]
    fn a_ticket_says_its_repository_by_the_address_of_its_page() {
        let repository = |ticket: Value| facts_of(ticket, &[]).remove("repository");
        assert_eq!(
            repository(pull(7, "fix", "acme/shop", json!({}))),
            Some(json!(["example.com/acme/shop"]))
        );
        // Without the name that the tracker gives it, nothing says where its path ends.
        let issue = json!({"url": "https://example.com/acme/shop/issues/7", "container": "shop"});
        assert_eq!(repository(issue), None);
    }

    #[test]
    fn every_listed_field_exists() {
        let finished = State::Finished {
            result: RunResult::Failed,
            reason: None,
            cancelled_by: None,
        };
        let mut run = run(finished, usage(10, Some(0.5), false));
        run.branch = Some(flab_runner::run::Branch {
            name: "flab/add-a-button".to_owned(),
            commit: "4f1c2ab9".repeat(5),
        });
        run.summary.of = Some(
            from_value(json!({
                "repository": "example.com/shop", "ref": "refs/heads/fix", "commit": LEFT,
            }))
            .unwrap(),
        );
        run.summary.checked_here = Some(crate::model::Status::Passed);
        let run = run_fields(&run);
        assert_eq!(run["of"], "example.com/shop fix");
        assert_eq!(run["repository"], json!(["example.com/shop"]));
        assert_eq!(names(&run), listed("flab/run"));
        assert_eq!(
            (&run["state"], &run["factory"]),
            (&json!("failed"), &json!("feature"))
        );
        assert_eq!(run["factory_version"], "feature@4f1c2ab");

        let when = "2026-12-24T01:30:00+01:00[Europe/Madrid]";
        let work = work_fields(&Work {
            reference: Ref::work("w1"),
            title: "Add a button".to_owned(),
            text: "Add a button".to_owned(),
            product: Some("shop".to_owned()),
            repository: vec!["github.com/acme/shop".to_owned()],
            created: Some("2026-12-23T10:00:00Z".parse().unwrap()),
            created_by: None,
            source: None,
            state: WorkState::Open,
            next_step: Some("Ask".to_owned()),
            waiting_for: Some(Waiting::Person {
                name: "Kim".to_owned(),
            }),
            look_again: Some(when.parse().unwrap()),
            part_of: None,
            links: Vec::new(),
            product_notes: Vec::new(),
            below: None,
            notes: None,
            changed: Some("2026-12-23T10:00:00Z".parse().unwrap()),
            changed_by: None,
            revision: 2,
            closing_suggested_by: None,
            problems: Vec::new(),
        });
        assert_eq!(names(&work), listed("flab/work"));
        assert_eq!(work["look_again"], "2026-12-24T01:30:00+01:00");

        let note = note_fields(&NoteSummary {
            reference: Ref::local("flab/note", "shop/round".to_owned()),
            name: "round".to_owned(),
            product: "shop".to_owned(),
            repository: vec!["github.com/acme/shop".to_owned()],
            title: "Round once".to_owned(),
            about: Vec::new(),
            question: Some("Once?".to_owned()),
            answer: None,
            uncommitted: false,
            mistakes: 0,
            files_changed: Some(2),
        });
        assert_eq!(names(&note), listed("flab/note"));
        assert_eq!(note["decision"], "open");

        let conversation = conversation_fields(
            &from_value(json!({
                "ref": Ref::conversation("c1"), "title": "Why?", "state": "ready", "product": "shop",
                "repository": ["github.com/acme/shop"],
                "engine": "opencode", "model": "m", "started": "2026-12-23T10:00:00Z",
                "changed": "2026-12-23T11:00:00Z", "turns": 1, "runner": false, "problems": [],
            "answered": "2026-12-23T11:00:00Z", "files": 2,
            "held": "no engine", "wanted": "Why?", "came": "Because.", "failed": "no model",
            "work": Ref::work("w1"),
                "usage": {
                    "tokens": {"input": 1, "output": 2, "total": 3},
                    "cost": {"amount": 0.5, "currency": "USD"}, "without_agents": 0,
                },
            }))
            .unwrap(),
        );
        assert_eq!(names(&conversation), listed("flab/conversation"));
        // A query says that a message is held, and has no words of the conversation.
        assert_eq!(conversation["held"], "yes");
        let text = conversation.to_string();
        for words in ["no engine", "Because.", "no model"] {
            assert!(!text.contains(words), "{text}");
        }

        let product = product_fields(&Product {
            reference: Ref::product("shop"),
            name: "shop".to_owned(),
            factory: Some("feature@4f1c2ab".to_owned()),
            repository_known: true,
            problems: Vec::new(),
            runs: vec![Ref::run("r1")],
        });
        assert_eq!(names(&product), listed("flab/product"));
    }

    fn facts_of(ticket: Value, works: &[Work]) -> Map<String, Value> {
        let Value::Object(mut data) = ticket else {
            panic!("an object");
        };
        let about = AboutTickets {
            works: works.to_vec(),
            ..AboutTickets::default()
        };
        ticket_facts(&mut data, &by_ticket(&about));
        data
    }

    #[test]
    fn a_result_is_about_the_commit_that_a_pull_request_has_now() {
        let check = |run: &str, commit: &str, result: &str| {
            json!({
                "id": run, "of": "https://Example.com/acme/shop/pulls/7/", "of_commit": commit,
                "checked_here": result,
            })
        };
        let said = |runs: &[Value], commit: Value| {
            let about = AboutTickets {
                checked: checked_by(runs, |run, _| run != "r5"),
                ..AboutTickets::default()
            };
            let mut data = pull(7, "fix", "acme/shop", json!({"commit": commit}));
            let data = data.as_object_mut().unwrap();
            ticket_facts(data, &by_ticket(&about));
            let text = |name: &str| {
                data.get(name)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            };
            format!("{} {}", text("checked_here"), text("checked_here_run"))
        };
        // The newest first, as the index gives them.
        let runs = [
            check("r4", "c2", "unknown"),
            check("r3", "c2", "failed"),
            check("r2", "c2", "passed"),
            check("r1", "c1", "passed"),
        ];
        assert_eq!(said(&runs, json!("C2")), "failed r3");
        assert_eq!(said(&runs[..1], json!("c2")), "unknown r4");
        assert_eq!(said(&runs, json!("c1")), "passed r1");
        assert_eq!(said(&runs, json!("c3")), "older r4");
        // The connection doesn't say which one it has.
        assert_eq!(said(&runs, Value::Null), "unknown r4");
        assert_eq!(said(&[], json!("c1")), " ");
        // Its product has other checks now. One that failed stays one that failed, and doesn't come
        // back because of that.
        let older = [check("r5", "c1", "passed"), check("r1", "c1", "failed")];
        assert_eq!(said(&older, json!("c1")), "unknown r5");
        assert_eq!(
            said(&[check("r5", "c1", "passed")], json!("c1")),
            "unknown r5"
        );
        assert_eq!(
            said(&[check("r5", "c1", "failed")], json!("c1")),
            "failed r5"
        );
    }

    /// The commit that a run of Flab made its branch at.
    const LEFT: &str = "4f1c2ab94f1c2ab94f1c2ab94f1c2ab94f1c2ab9";

    /// Who made a pull request, when Flab knows of the branch `flab/fix` in `example.com/acme/shop`,
    /// made at [`LEFT`], and Forkline named the pull request 7.
    fn made(pull: Value) -> Option<(String, String)> {
        let Value::Object(mut data) = pull else {
            panic!("an object");
        };
        let about = AboutTickets {
            left: HashMap::from([(
                ("example.com/acme/shop".to_owned(), "flab/fix".to_owned()),
                vec![(Some(LEFT.to_owned()), "r1".to_owned())],
            )]),
            reported: HashSet::from([comparable("https://Example.com/acme/shop/pulls/7/")]),
            ..AboutTickets::default()
        };
        ticket_facts(&mut data, &by_ticket(&about));
        let said = |name: &str| Some(data.get(name)?.as_str()?.to_owned());
        Some((said("made_by")?, said("made_by_from")?))
    }

    fn pull(number: u32, branch: &str, of: &str, more: Value) -> Value {
        let mut pull = json!({
            "type": "change",
            "url": format!("https://example.com/acme/shop/pulls/{number}"),
            "container": "acme/shop",
            "branch": branch,
            "branch_repository": of,
        });
        for (name, value) in more.as_object().unwrap() {
            pull[name] = value.clone();
        }
        pull
    }

    fn by(who: &str, from: &str) -> Option<(String, String)> {
        Some((who.to_owned(), from.to_owned()))
    }

    #[test]
    fn a_pull_request_names_the_run_that_left_its_commit_or_else_the_newest_one() {
        let about = AboutTickets {
            left: HashMap::from([(
                ("example.com/acme/shop".to_owned(), "flab/fix".to_owned()),
                vec![
                    (None, "new".to_owned()),
                    (Some(LEFT.to_owned()), "old".to_owned()),
                ],
            )]),
            ..AboutTickets::default()
        };
        let run = |branch: &str, of: &str, commit: Value| {
            let Value::Object(mut data) = pull(1, branch, of, json!({ "commit": commit })) else {
                panic!("an object");
            };
            ticket_facts(&mut data, &by_ticket(&about));
            data.get("made_by_run")
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        assert_eq!(
            run("flab/fix", "acme/shop", json!(LEFT)).as_deref(),
            Some("old")
        );
        assert_eq!(
            run("flab/fix", "acme/shop", json!("abc")).as_deref(),
            Some("new")
        );
        // Somebody else's branch of the same name is another one, and so is another branch.
        assert_eq!(run("flab/fix", "robin/shop", json!(LEFT)), None);
        assert_eq!(run("flab/other", "acme/shop", json!(LEFT)), None);
    }

    #[test]
    fn who_made_a_pull_request_is_known_only_from_a_report() {
        let session = json!({"session": "https://claude.ai/code/session_MADEUP"});
        let none = json!({});
        let newest = json!({"commit": LEFT.to_uppercase()});
        let own = pull(1, "flab/fix", "Acme/Shop", newest.clone());
        assert_eq!(made(own), by("flab", "report"));
        // Somebody added a commit, nobody says which the newest is, or it is only the start of
        // the hash. Flab knows no more than that a run left a branch of this name.
        let start = json!({"commit": &LEFT[..12]});
        for other in [json!({"commit": "0a1b2c3d"}), none.clone(), start] {
            let moved = pull(1, "flab/fix", "acme/shop", other);
            assert_eq!(made(moved), by("flab", "run_branch"));
        }
        // A report of Forkline says more than that, and that says more than a link.
        let named = pull(7, "flab/fix", "acme/shop", none.clone());
        assert_eq!(made(named), by("forkline", "report"));
        let linked = pull(1, "flab/fix", "acme/shop", session.clone());
        assert_eq!(made(linked), by("flab", "run_branch"));
        let named = pull(7, "fix", "robin/shop", none.clone());
        assert_eq!(made(named), by("forkline", "report"));
        let linked = pull(2, "fix", "robin/shop", session.clone());
        assert_eq!(made(linked), by("claude", "link"));
        // Anybody can call a branch so, also a stranger.
        let claimed = pull(3, "claude/x", "robin/shop", none.clone());
        assert_eq!(made(claimed), by("claude", "branch"));
        // A report wins over what the pull request says of itself.
        let both = pull(7, "claude/x", "robin/shop", session.clone());
        assert_eq!(made(both), by("forkline", "report"));
        let mut both = pull(4, "flab/fix", "acme/shop", session.clone());
        both["commit"] = json!(LEFT);
        assert_eq!(made(both), by("flab", "report"));
        // A stranger's branch with the name of one of yours is in another repository.
        assert_eq!(made(pull(5, "flab/fix", "robin/shop", newest)), None);
        assert_eq!(made(pull(6, "claude-x", "robin/shop", none)), None);
        // Only of a pull request.
        let mut issue = pull(7, "claude/x", "robin/shop", session);
        issue["type"] = json!("issue");
        assert_eq!(made(issue), None);
    }

    #[test]
    fn a_ticket_says_what_each_open_change_has() {
        let data = facts_of(
            json!({"changes": [
                {"state": "open", "draft": true, "checks": "failed", "asks_me": false},
                {"state": "open", "draft": false, "checks": "failed"},
                {"state": "merged", "checks": "passed", "review": "approved"},
            ]}),
            &[],
        );
        assert_eq!(data["draft"], json!([true, false]));
        assert_eq!(data["checks"], json!(["failed"]));
        assert_eq!(data["asks_me"], json!([false]));
        // No open one says it, so nobody knows.
        assert_eq!(data.get("review"), None);
        // Without an open change there is none, and without the list nobody knows.
        let data = facts_of(json!({"changes": [{"state": "closed"}]}), &[]);
        assert_eq!((&data["checks"], &data["draft"]), (&json!([]), &json!([])));
        assert_eq!(facts_of(json!({}), &[]).len(), 0);
    }

    #[test]
    fn a_ticket_says_what_the_work_item_made_from_it_says() {
        let item = |url: &str, kind: &str, state, step: &str| Work {
            repository: Vec::new(),
            reference: Ref::local("flab/work", step.to_owned()),
            title: "Repair".to_owned(),
            text: "Repair".to_owned(),
            product: None,
            state,
            next_step: Some(step.to_owned()),
            waiting_for: Some(Waiting::Text {
                text: "close".to_owned(),
            }),
            look_again: Some("2026-12-28".parse().unwrap()),
            part_of: None,
            links: Vec::new(),
            product_notes: Vec::new(),
            below: None,
            notes: None,
            source: Some(Source {
                kind: kind.to_owned(),
                id: "1".to_owned(),
                url: Some(url.to_owned()),
                wrote: None,
                gone: false,
            }),
            created: None,
            created_by: None,
            changed: None,
            changed_by: None,
            closing_suggested_by: None,
            problems: Vec::new(),
            revision: 1,
        };
        let ticket = || json!({"url": "https://example.com/1"});
        let works = [
            item(
                "https://example.com/2",
                "flab/ticket",
                WorkState::Open,
                "other",
            ),
            item(
                "https://example.com/1",
                "flab/run",
                WorkState::Open,
                "not a ticket",
            ),
            item(
                "https://example.com/1",
                "flab/ticket",
                WorkState::Closed,
                "newer",
            ),
            item(
                "https://example.com/1",
                "tickets/ticket",
                WorkState::Open,
                "older",
            ),
        ];
        let data = facts_of(ticket(), &works);
        assert_eq!(
            (&data["work"], &data["next_step"]),
            (&json!("open"), &json!("older"))
        );
        assert_eq!(data["waiting_for"], "close");
        assert_eq!(data["look_again"], "2026-12-28");
        let data = facts_of(ticket(), &works[..3]);
        assert_eq!(data["work"], "closed");
        assert_eq!(facts_of(ticket(), &works[..2]).len(), 1);
    }

    #[test]
    fn a_run_only_costs_nothing_if_that_is_known() {
        let cost = |usage| run_fields(&run(State::Running, usage)).get("cost").cloned();
        assert_eq!(cost(usage(0, None, false)), Some(json!(0)));
        assert_eq!(cost(usage(10, None, false)), None);
        let known = json!({"amount": 0.5, "currency": "USD"});
        assert_eq!(cost(usage(10, Some(0.5), false)), Some(known));
        // A turn is going on, so it's more than that.
        assert_eq!(cost(usage(10, Some(0.5), true)), None);
    }

    #[test]
    fn what_works_on_a_ticket_follows_from_what_a_person_sent() {
        let work = |id: &str, kind: &str, at: &str, url: Option<&str>| -> Work {
            from_value(json!({
                "ref": Ref::work(id),
                "title": id,
                "text": "",
                "state": "open",
                "source": { "kind": kind, "id": at, "url": url },
                "created": "2026-12-23T10:00:00Z",
                "changed": "2026-12-23T10:00:00Z",
                "revision": 1,
                "problems": [],
            }))
            .unwrap()
        };
        let works = [
            work("w1", "flab/ticket", "acme/shop#1", Some("https://a/1")),
            work("w2", "flab/conversation", "c1", None),
        ];
        let talked = [Talked {
            id: "c1".to_owned(),
            on: vec!["https://a/2".to_owned()],
            engine: Some("opencode".to_owned()),
            agents: vec![AgentState::Asking, AgentState::Done],
        }];
        let runs = [
            json!({ "work": "w1", "state": "failed", "factory": "feature" }),
            json!({ "work": "w2", "state": "running", "factory": "feature" }),
            json!({ "work": "w3", "state": "running", "factory": "other" }),
        ];
        let on = on_tickets(&works, &talked, &runs);
        let of = |url| (on[url].agents.clone(), on[url].by.clone());
        let set = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect();
        assert_eq!(on.len(), 2);
        assert_eq!(
            of("https://a/1"),
            (BTreeSet::from(["stopped"]), set(&["feature"]))
        );
        assert_eq!(
            of("https://a/2"),
            (
                BTreeSet::from(["asking", "working"]),
                set(&["feature", "opencode"])
            )
        );
    }
}
