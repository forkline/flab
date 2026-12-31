//! The commands for runs. Each one does one operation of the core and prints the result.

use anyhow::bail;
use flab_core::model::Run;
use flab_core::{Core, Error, Filter, NewAnswer, NewRun};
use flab_runner::asker::Asker;
use flab_runner::harness;
use flab_runner::run::State;
use serde_json::json;

use crate::output::{print, print_json};
use crate::{talk, text, work};

/// Give a factory something to do
///
/// Returns once it works on it. The run goes on by itself.
#[derive(clap::Args)]
pub struct Start {
    /// The product to work on. Not needed with --work if the work item names one
    product: Option<String>,
    /// What to do. Not given with --work
    text: Option<String>,
    /// Start from an existing work item, by its id
    #[arg(long = "work", value_name = "ID")]
    work_id: Option<String>,
    /// `name` or `name@commit`, by default the one that the product names
    #[arg(long)]
    factory: Option<String>,
    /// Print the run as JSON
    #[arg(long)]
    json: bool,
}

/// List the runs, the newest first
#[derive(clap::Args)]
pub struct List {
    /// Only the runs of this product
    #[arg(long)]
    product: Option<String>,
    /// Print the runs as JSON
    #[arg(long)]
    json: bool,
}

/// Show what happened in a run, in a conversation or to a work item
#[derive(clap::Args)]
pub struct Show {
    /// The id of a run, a conversation or a work item
    id: String,
    /// Print it as JSON
    #[arg(long)]
    json: bool,
}

/// Answer the question that a run waits for
#[derive(clap::Args)]
pub struct Answer {
    run: String,
    /// One of the options of the question
    option: String,
    /// Something to tell the next worker
    #[arg(long)]
    message: Option<String>,
    /// Print the run as JSON
    #[arg(long)]
    json: bool,
}

/// Continue a run whose runner is gone
#[derive(clap::Args)]
pub struct Resume {
    run: String,
    /// Print the run as JSON
    #[arg(long)]
    json: bool,
}

/// Cancel a run and wait until it stopped
#[derive(clap::Args)]
pub struct Cancel {
    run: String,
    /// Print the run as JSON
    #[arg(long)]
    json: bool,
}

pub async fn start(core: &Core, args: Start) -> anyhow::Result<()> {
    let new = match (&args.work_id, &args.text) {
        (Some(_), Some(_)) => {
            bail!("give either --work <id> or <product> <text>, not both")
        }
        (None, None) => {
            bail!("give either --work <id> or <product> <text>")
        }
        (Some(id), None) => {
            // Validate that the id is a work item, not a run or unknown.
            let work = match core.work(id) {
                Ok(work) => work,
                Err(Error::NotFound(_)) => match core.run(id) {
                    Ok(_) => bail!(
                        "{id} is a run, not a work item. Use `flab run <product> <text>` or \
                         `flab show {id}` to see it"
                    ),
                    Err(Error::NotFound(_)) => bail!("there is no work item {id}"),
                    Err(e) => return Err(e.into()),
                },
                Err(e) => return Err(e.into()),
            };
            if args.product.is_none() && work.product.is_none() {
                bail!(
                    "the work item {id} has no product; give one: `flab run --work {id} <product>`"
                );
            }
            NewRun {
                work: Some(id.clone()),
                product: args.product.or(work.product),
                factory: args.factory,
                ..NewRun::default()
            }
        }
        (None, Some(text)) => {
            let product = args.product.ok_or_else(|| {
                anyhow::anyhow!("give a product: `flab run <product> \"{}\"`", text)
            })?;
            NewRun {
                text: Some(text.clone()),
                product: Some(product),
                factory: args.factory,
                ..NewRun::default()
            }
        }
    };
    // The harnesses of the engines that are here, as far as they look at a repository.
    let looking: Vec<_> = harness::repositories().iter().map(|one| one.kind).collect();
    let engines = core.engines()?.about.into_values();
    let engines = engines.filter(|one| one.missing.is_none());
    let here: Vec<_> = engines
        .filter_map(|one| one.kind)
        .filter(|kind| looking.contains(kind))
        .collect();
    if !here.is_empty()
        && let Some(product) = new.product.as_ref().filter(|_| !args.json)
        && let Ok(place) = core.place_of(product, None).await
    {
        for one in place.starts.iter().filter(|one| here.contains(&one.kind)) {
            let lead = format!("A worker that is {}", one.name);
            print(&text::repository_starts(&one.starts, &lead))?;
        }
    }
    print_run(core, &core.start(new, Asker::command()).await?, args.json)
}

pub fn list(core: &Core, args: List) -> anyhow::Result<()> {
    let filter = Filter {
        product: args.product,
        work: None,
    };
    let runs = core.list_runs(&filter)?;
    if args.json {
        print_json(&json!({"runs": runs}))
    } else {
        print(&text::list(&runs))
    }
}

pub fn show(core: &Core, args: &Show) -> anyhow::Result<()> {
    match core.run(&args.id) {
        Err(Error::NotFound(_)) => match core.conversation(&args.id) {
            Err(Error::NotFound(_)) => work::show(core, &args.id, args.json),
            conversation => talk::show(core, &conversation?, args.json),
        },
        run => print_run(core, &run?, args.json),
    }
}

pub async fn answer(core: &Core, args: Answer) -> anyhow::Result<()> {
    let State::Waiting { question } = core.run(&args.run)?.summary.state else {
        bail!("run {} doesn't wait for an answer", args.run);
    };
    let answer = NewAnswer {
        question: question.id,
        answer: args.option,
        message: args.message,
    };
    print_run(
        core,
        &core.answer(&args.run, answer, &Asker::command()).await?,
        args.json,
    )
}

pub async fn resume(core: &Core, args: &Resume) -> anyhow::Result<()> {
    print_run(
        core,
        &core.resume(&args.run, &Asker::command()).await?,
        args.json,
    )
}

pub async fn cancel(core: &Core, args: &Cancel) -> anyhow::Result<()> {
    print_run(
        core,
        &core.cancel(&args.run, &Asker::command()).await?,
        args.json,
    )
}

fn print_run(core: &Core, run: &Run, json: bool) -> anyhow::Result<()> {
    if json {
        print_json(run)
    } else {
        let folder = core.folder(&run.summary.reference.id)?;
        print(&text::run(run, &folder))
    }
}
