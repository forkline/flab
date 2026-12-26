//! The commands for work items. Each one does one operation of the core and prints the result.

use anyhow::bail;
use flab_core::model::{Waiting, Work, WorkState};
use flab_core::{ChangeWork, Core, Due, Error, NewWork, When, WorkFilter};
use flab_runner::asker::Asker;
use serde_json::json;

use crate::output::{print, print_json};
use crate::text;

/// Write down something to do, such as "Fix the rounding tomorrow at 10", or add an extension
///
/// Flab takes a date out of the text and shows what it understood. If it isn't clear, the text stays
/// as it is and there is no date.
///
/// The address of a Git repository alone, such as https://code.example/acme/tasks, adds the extension
/// in it. After it can come @ and a tag or a whole commit. The path of a folder, such as ./tasks, adds
/// the one in there. Without anything, this asks about all that others added to your Flab repository.
/// You see first what it can do, and nothing is added without your yes.
#[derive(clap::Args)]
pub struct Add {
    /// What to do, and when to look at it again. Or the address or the folder of an extension
    what: Option<String>,
    /// Keep the text as it is, and don't look for a date or an address
    #[arg(long)]
    as_is: bool,
    /// The product it is about
    #[arg(long)]
    product: Option<String>,
    /// Print the work item as JSON
    #[arg(long)]
    pub json: bool,
}

impl Add {
    /// What to add, if this isn't about something to do. `Some(None)` is everything that is new.
    pub fn extension(&self) -> Option<Option<&str>> {
        let is_work = self.as_is || self.product.is_some();
        let what = self.what.as_deref();
        (!is_work && what.is_none_or(crate::added::is_one)).then_some(what)
    }
}

/// List the open work items, the newest first
#[derive(clap::Args)]
pub struct List {
    /// Only those that wait for something
    #[arg(long)]
    waiting: bool,
    /// Only those to look at today, the oldest date first
    #[arg(long)]
    due: bool,
    /// Only the closed ones
    #[arg(long, conflicts_with_all = ["waiting", "due"])]
    closed: bool,
    /// Also the closed ones
    #[arg(long, conflicts_with_all = ["waiting", "due", "closed"])]
    all: bool,
    /// Only those of this product
    #[arg(long)]
    product: Option<String>,
    /// Print the work items as JSON
    #[arg(long)]
    json: bool,
}

/// Change a work item. An empty value, "", removes what was there
#[derive(clap::Args)]
pub struct Change {
    item: String,
    /// What to do
    #[arg(long)]
    text: Option<String>,
    #[arg(long)]
    product: Option<String>,
    /// What comes next
    #[arg(long)]
    next: Option<String>,
    /// What it waits for, in your words
    #[arg(long, value_name = "TEXT", group = "waiting")]
    wait_for: Option<String>,
    /// Who it waits for
    #[arg(long, value_name = "NAME", group = "waiting")]
    wait_for_person: Option<String>,
    /// The deployment it waits for
    #[arg(long, value_name = "NAME", group = "waiting")]
    wait_for_deployment: Option<String>,
    /// The date it waits for, such as "24 December"
    #[arg(long, value_name = "DATE", group = "waiting")]
    wait_until: Option<String>,
    /// When to look at it again, such as "tomorrow at 10" or 2026-12-24
    #[arg(long, value_name = "DATE")]
    look_again: Option<String>,
    /// Refuse if one of these fields changed after this revision. By default, the latest one counts
    #[arg(long)]
    revision: Option<u64>,
    /// Print the work item as JSON
    #[arg(long)]
    json: bool,
}

/// Close a work item
#[derive(clap::Args)]
pub struct Close {
    item: String,
    /// Print the work item as JSON
    #[arg(long)]
    json: bool,
}

/// Open a closed work item again
#[derive(clap::Args)]
pub struct Reopen {
    item: String,
    /// Print the work item as JSON
    #[arg(long)]
    json: bool,
}

pub fn add(core: &Core, args: Add) -> anyhow::Result<()> {
    let Some(what) = args.what else {
        bail!("say what to do")
    };
    let understood = if args.as_is {
        None
    } else {
        Some(core.read_line(&what, None)?)
    };
    let new = NewWork {
        product: args.product,
        look_again: understood.as_ref().and_then(|line| line.look_again.clone()),
        text: match &understood {
            Some(line) if line.text.is_empty() && line.look_again.is_some() => {
                bail!("this only says when. Say what to do too")
            }
            Some(line) => line.text.clone(),
            None => what,
        },
        ..NewWork::default()
    };
    let work = core.create_work(new, &Asker::command())?;
    if args.json {
        let mut json = serde_json::to_value(&work)?;
        json["understood"] = serde_json::to_value(understood)?;
        return print_json(&json);
    }
    print(&text::work(&work, &[]))?;
    if let Some(line) = understood {
        print(&text::understood(&line, &work.reference.id))?;
    }
    Ok(())
}

pub fn list(core: &Core, args: List) -> anyhow::Result<()> {
    let filter = WorkFilter {
        state: match (args.all, args.closed) {
            (true, _) => None,
            (_, true) => Some(WorkState::Closed),
            _ => Some(WorkState::Open),
        },
        product: args.product,
        waiting: args.waiting.then_some(true),
        due: args.due.then_some(Due::Today),
        ..WorkFilter::default()
    };
    let works = core.list_work(&filter)?;
    if args.json {
        print_json(&json!({"work": works}))
    } else {
        print(&text::works(&works))
    }
}

/// Shows an item with everything it said before.
pub fn show(core: &Core, id: &str, json: bool) -> anyhow::Result<()> {
    let work = core.work(id).map_err(|error| match error {
        Error::NotFound(_) => Error::NotFound(format!(
            "there is no run, no conversation and no work item with the id {id:?}"
        )),
        error => error,
    })?;
    let history = core.work_history(id)?;
    if json {
        let mut json = serde_json::to_value(&work)?;
        json["history"] = serde_json::to_value(&history)?;
        print_json(&json)
    } else {
        print(&text::work(&work, &history))
    }
}

pub fn change(core: &Core, args: Change) -> anyhow::Result<()> {
    let date = |text: String| match core.read_line(&text, None)? {
        line if line.text.is_empty() && line.look_again.is_some() => {
            Ok(line.look_again.expect("it was just checked"))
        }
        line => match (text.parse::<When>(), line.unclear) {
            (Ok(when), _) => Ok(when),
            (_, Some(reason)) => bail!("{text:?} isn't clear: {reason}"),
            (_, None) => bail!(
                "{text:?} isn't a date that Flab knows. Try \"tomorrow at 10\", \"24 December\" or \
                 2026-12-24"
            ),
        },
    };
    let name = |make: fn(String) -> Waiting| move |text| Ok(make(text));
    let mut waiting_for = None;
    for wanted in [
        given(args.wait_for, name(|text| Waiting::Text { text }))?,
        given(args.wait_for_person, name(|name| Waiting::Person { name }))?,
        given(
            args.wait_for_deployment,
            name(|name| Waiting::Deployment { name }),
        )?,
        given(args.wait_until, |text| {
            Ok(Waiting::Date { date: date(text)? })
        })?,
    ] {
        waiting_for = waiting_for.or(wanted);
    }
    let change = ChangeWork {
        revision: match args.revision {
            Some(revision) => revision,
            None => core.work(&args.item)?.revision,
        },
        text: args.text,
        product: given(args.product, Ok)?,
        next_step: given(args.next, Ok)?,
        waiting_for,
        look_again: given(args.look_again, date)?,
        ..ChangeWork::default()
    };
    let work = core.change_work(&args.item, change, &Asker::command())?;
    print_work(&work, args.json)
}

/// On the command line, an empty text stands for no value.
fn given<T>(
    text: Option<String>,
    read: impl FnOnce(String) -> anyhow::Result<T>,
) -> anyhow::Result<Option<Option<T>>> {
    match text {
        None => Ok(None),
        Some(text) if text.trim().is_empty() => Ok(Some(None)),
        Some(text) => Ok(Some(Some(read(text)?))),
    }
}

pub fn close(core: &Core, args: &Close) -> anyhow::Result<()> {
    let work = core.close_work(&args.item, &Asker::command())?;
    print_work(&work, args.json)
}

pub fn reopen(core: &Core, args: &Reopen) -> anyhow::Result<()> {
    let work = core.reopen_work(&args.item, &Asker::command())?;
    print_work(&work, args.json)
}

fn print_work(work: &Work, json: bool) -> anyhow::Result<()> {
    if json {
        print_json(work)
    } else {
        print(&text::work(work, &[]))
    }
}
