//! `flab eod`, and the question of `flab serve` before it stops without it. See
//! `docs/decisions/0021-triggers-in-products.md#one-of-your-own`.

use std::collections::BTreeMap;
use std::io::{self, Write as _};
use std::time::{Duration, Instant};

use anyhow::bail;
use flab_core::{Core, EndOfDay, Finish, FinishState, Own, OwnPlace};
use flab_runner::asker::Asker;
use flab_runner::in_quotes;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use tokio::sync::oneshot;

use crate::output::print;
use crate::{talk, text};

const LOOK: Duration = Duration::from_millis(200);

/// Run your end of the day: do it when you finish working, before you close your computer
///
/// Starts the message that you set on Flab's page, once a day, and follows it until it is done. What
/// it asks can be answered on the page or with `flab allow` in another terminal.
#[derive(clap::Args)]
pub struct Args {}

pub async fn run(core: &Core, _: Args) -> anyhow::Result<()> {
    if follow(core).await? {
        Ok(())
    } else {
        bail!("eod didn't finish")
    }
}

/// Whether to ask, and if the answer is yes, to run it and follow it to its end.
pub async fn before_leaving(core: &Core) -> anyhow::Result<()> {
    print("\neod hasn't run today. Run it before Flab stops? [Y/n] ")?;
    io::stdout().flush()?;
    let (sender, answered) = oneshot::channel();
    // Not with tokio, which would wait for this when the program ends.
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = io::stdin().read_line(&mut line);
        let _ = sender.send(read.ok().filter(|read| *read > 0).map(|_| line));
    });
    // Nothing to read is not a yes.
    let Some(answer) = answered.await.ok().flatten() else {
        return Ok(());
    };
    if !matches!(answer.trim().to_lowercase().as_str(), "" | "y" | "yes") {
        return Ok(());
    }
    print("Press Ctrl+C again to stop Flab now.\n")?;
    follow(core).await?;
    Ok(())
}

/// How long it goes on looking once Flab can't tell whether agents still work. Longer than Flab waits
/// for a silent engine, so it still says "Done" if Flab gets that far.
const UNTOLD: Duration = Duration::from_secs(90);

/// Starts today's one, or finds it, and prints what it does until it is over. Says whether it went
/// well.
async fn follow(core: &Core) -> anyhow::Result<bool> {
    let by = Asker::command();
    let about = core.end_of_day(&by).await?;
    let quoted = about.today.is_none() && about.own.is_some();
    if quoted && let Some(own) = &about.own {
        say_what(core, own, &about).await?;
    }
    let (mut now, was_there) = core.run_end_of_day(&by).await?;
    let id = now.conversation.id.clone();
    let mut seen = String::new();
    if was_there {
        let at = now.at.to_zoned(TimeZone::system()).strftime("%H:%M");
        print(&format!("eod was started today at {at}.\n"))?;
        // Only what is new from now on.
        seen = talk::end(core, &id)?.unwrap_or_default();
    }
    print(&format!("Conversation {id}\n\n"))?;
    let mut new = BTreeMap::new();
    // The message is the first entry, and was printed already.
    let mut printed = u64::from(quoted);
    let mut said = None;
    let mut untold = None;
    loop {
        let over = matches!(now.state, FinishState::Done | FinishState::Failed);
        talk::read_new(core, &id, &mut seen, &mut new)?;
        // The last one can still change.
        let last = new.keys().next_back().copied().filter(|_| !over);
        for (n, entry) in new.range(printed + 1..) {
            if Some(*n) != last {
                print(&text::entry(entry))?;
                printed = *n;
            }
        }
        let shown = (now.state, now.asks.clone());
        if said.as_ref() != Some(&shown) {
            say_state(core, &now)?;
            said = Some(shown);
        }
        if over {
            return Ok(now.state == FinishState::Done);
        }
        if now.state == FinishState::Answered {
            if untold.get_or_insert_with(Instant::now).elapsed() >= UNTOLD {
                return Ok(true);
            }
        } else {
            untold = None;
        }
        tokio::time::sleep(LOOK).await;
        now = core.end_of_day_finish(&now.conversation, now.at)?;
    }
}

/// What is about to be sent, and what a person would see before pressing the button.
async fn say_what(core: &Core, own: &Own, about: &EndOfDay) -> anyhow::Result<()> {
    let place = match own.place {
        OwnPlace::Copy => "a private copy",
        OwnPlace::Folder => "your folder",
        OwnPlace::Empty => "an empty folder",
    };
    let product = own.product.as_ref();
    let product = product.map(|one| format!(", about {}", text::plain(one)));
    print(&format!(
        "eod sends this to {}{}, in {place}:\n> {}\n",
        text::plain(&own.engine),
        product.unwrap_or_default(),
        text::plain_lines(&own.message).replace('\n', "\n> "),
    ))?;
    if let Some(mode) = &about.last_mode {
        let asks = match mode.asks.as_deref() {
            Some("changes") => "Asks before changes".to_owned(),
            Some("files") => "Changes files without asking".to_owned(),
            Some("never") => "Never asks".to_owned(),
            Some("plan") => "Plans, asks before changes".to_owned(),
            Some("refuses") => "Refuses what you didn't allow".to_owned(),
            // Words of the engine, which could read like one of these.
            _ => {
                let name = text::plain(mode.name.as_deref().unwrap_or(&mode.mode));
                let name = in_quotes(&name, 100);
                format!("Unknown how much it asks (its mode “{name}”)")
            }
        };
        print(&format!("Last time: {asks}.\n"))?;
    }
    if let Some(name) = about.unlisted.as_deref() {
        print(&format!(
            "{} didn't list /{} the last time, so it may not be there.\n",
            text::plain(&own.engine),
            text::plain(name)
        ))?;
    }
    if about.starts_changed {
        print("What the repository starts by itself has changed since you set this.\n")?;
    }
    if let Some(product) = own.product.as_deref()
        && own.place != OwnPlace::Empty
    {
        let engines = core.engines()?;
        let engine = engines.about.get(&own.engine);
        if let Some(engine) = engine.filter(|one| one.looks_in_repository) {
            let there = core.place_of(product, own.repository.as_deref()).await?;
            let its = there
                .starts
                .iter()
                .find(|one| Some(one.kind) == engine.kind);
            if let Some(its) = its {
                print(&text::repository_starts(&its.starts, &its.name))?;
            }
        }
    }
    Ok(())
}

fn say_state(core: &Core, now: &Finish) -> anyhow::Result<()> {
    let others = match now.others {
        0 => String::new(),
        1 => "1 other run or conversation still works on this computer. It pauses when it \
              sleeps.\n"
            .to_owned(),
        n => format!(
            "{n} other runs or conversations still work on this computer. They pause when it \
             sleeps.\n"
        ),
    };
    let text = match now.state {
        FinishState::Working => format!("Working. Don't close your laptop yet.\n{others}"),
        FinishState::Asking => {
            let conversation = core.conversation(&now.conversation.id)?;
            format!(
                "Don't close your laptop yet. Answer in Flab's page, or in another terminal:\n{}",
                text::what_now(&conversation)
            )
        }
        FinishState::Answered => format!(
            "The engine has answered. Flab can't tell whether agents of it still work.\n{others}"
        ),
        FinishState::Done => format!("Done. You can close your laptop.\n{others}"),
        FinishState::Failed => format!(
            "It failed: {}.\nTo try again, press \"Start another\" on Flab's page.\n",
            text::plain(now.why.as_deref().unwrap_or_default()).trim_end_matches('.')
        ),
    };
    print(&text)?;
    io::stdout().flush()?;
    Ok(())
}

/// What Flab's own window has to know before it closes and stops Flab.
pub fn say_leaving(core: &Core) -> anyhow::Result<()> {
    let is_due = core.end_of_day_is_due(Timestamp::now())?;
    print(&format!(
        "{}\n",
        serde_json::json!({"end_of_day_is_due": is_due})
    ))
}

/// Whether to ask at all: only somebody at a terminal, and only if it hasn't run.
pub fn should_ask(core: &Core) -> bool {
    use io::IsTerminal as _;
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return false;
    }
    core.end_of_day_is_due(Timestamp::now())
        .unwrap_or_else(|error| {
            eprintln!("flab: can't tell whether your end of the day ran: {error}");
            false
        })
}
