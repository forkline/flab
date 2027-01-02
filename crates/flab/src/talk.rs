//! The commands for conversations. Each one does one operation of the core. Those that make an engine
//! work wait until it is done or asks for something, unless somebody doesn't want that.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::{Context as _, bail};
use flab_core::{
    Conversation, ConversationFilter, Core, EntryFilter, EntryPart, NewConversation, NewMessage,
    NewPlace, Reply, Stop,
};
use flab_runner::asker::Asker;
use flab_runner::talk::{Choice, Kind, Open, State};
use serde_json::{Map, Value};

use crate::output::{print, print_json};
use crate::text;

/// How often to look at what an engine does.
const LOOK: Duration = Duration::from_millis(100);
/// As many entries as `flab show` shows.
const SHOWN: usize = 30;

/// Talk to an engine: flab talk "Why is the total one cent off?" --product billing
///
/// Waits until it is done or asks you for something. It goes on without this command too. To go on
/// with a conversation, give its id first: flab talk <id> "And in the other currency?"
#[derive(clap::Args)]
pub struct Talk {
    /// Your message, or the id of a conversation and then your message
    #[arg(required = true, num_args = 1..=2, value_names = ["ID", "MESSAGE"])]
    words: Vec<String>,
    /// The product to talk about. The engine gets a private copy of its repository
    #[arg(long)]
    product: Option<String>,
    /// Let the engine work in your own checkout, and not in a copy. Flab can't take anything back there
    #[arg(long, requires = "product")]
    in_my_folder: bool,
    /// Let the engine work in your Flab repository itself, to change your factories, products and
    /// connections. Flab can't take anything back there
    #[arg(long, conflicts_with_all = ["product", "in_my_folder", "take"])]
    in_flab_repository: bool,
    /// Take along this file, which isn't committed. Can be given several times
    #[arg(
        long,
        value_name = "FILE",
        requires = "product",
        conflicts_with = "in_my_folder"
    )]
    take: Vec<String>,
    /// One of the engines in the settings
    #[arg(long)]
    engine: Option<String>,
    /// The model, as the engine calls it
    #[arg(long)]
    model: Option<String>,
    #[command(flatten)]
    after: After,
}

#[derive(clap::Args)]
pub struct After {
    /// Don't wait for the engine
    #[arg(long)]
    no_wait: bool,
    /// Print the conversation and what is new in it as JSON
    #[arg(long)]
    json: bool,
}

/// List the conversations, the newest first
#[derive(clap::Args)]
pub struct List {
    /// Only those about this product
    #[arg(long)]
    product: Option<String>,
    /// Only those in this state
    #[arg(long, value_parser = ["asking", "working", "ready", "interrupted"])]
    state: Option<String>,
    /// Only those with this in the title, or in the beginning of the first message
    #[arg(long)]
    text: Option<String>,
    /// Print the conversations as JSON
    #[arg(long)]
    json: bool,
}

/// Answer an engine that asks whether it may do something
///
/// `once` allows it this time, `conversation` each time that it asks for exactly the same in this
/// conversation, and `no` refuses it. With `no`, most engines end their turn.
#[derive(clap::Args)]
pub struct Allow {
    conversation: String,
    #[arg(value_parser = ["once", "conversation", "no"], required_unless_present = "form")]
    answer: Option<String>,
    /// Which request, if there are several, such as r2
    #[arg(long)]
    request: Option<String>,
    /// With `no`: what it should do instead
    #[arg(long)]
    message: Option<String>,
    /// Fill in a form, with its fields as JSON
    #[arg(long, value_name = "JSON", conflicts_with_all = ["answer", "message"], value_parser = form)]
    form: Option<Form>,
    #[command(flatten)]
    after: After,
}

#[derive(Clone)]
struct Form(Map<String, Value>);

fn form(json: &str) -> serde_json::Result<Form> {
    serde_json::from_str(json).map(Form)
}

/// Stop what an engine is doing in a conversation
///
/// Messages that wait aren't sent any more.
#[derive(clap::Args)]
pub struct StopIt {
    conversation: String,
    /// Send the messages that wait afterwards
    #[arg(long)]
    send: bool,
    /// Print the conversation as JSON
    #[arg(long)]
    json: bool,
}

pub async fn talk(core: &Core, args: Talk) -> anyhow::Result<()> {
    let by = Asker::command();
    let mut words = args.words.into_iter();
    let (first, second) = (words.next().unwrap_or_default(), words.next());
    if let Some(text) = second {
        if args.product.is_some()
            || args.in_flab_repository
            || args.engine.is_some()
            || args.model.is_some()
        {
            bail!(
                "the product, the place, the engine and the model are chosen when a conversation \
                 begins"
            );
        }
        let seen = end(core, &first)?;
        let new = NewMessage {
            text,
            ..NewMessage::default()
        };
        let conversation = core.write_message(&first, new, &by).await?;
        return after(core, conversation, seen, args.after).await;
    }
    if core.conversation(&first).is_ok() {
        bail!("what do you want to say? flab talk {first} \"<your message>\"");
    }
    let place = if args.in_flab_repository {
        Some(NewPlace::Flab { seen: None })
    } else if args.in_my_folder {
        Some(NewPlace::Folder {
            repository: None,
            seen: None,
        })
    } else if args.take.is_empty() {
        None
    } else {
        Some(NewPlace::Copy {
            unprepared: false,
            repository: None,
            commit: None,
            taken: args.take.clone(),
            included: None,
            seen: None,
        })
    };
    let about = match &args.product {
        _ if args.after.json => None,
        Some(product) => Some(core.place_of(product, None).await?),
        None if args.in_flab_repository => Some(core.flab_place().await?),
        None => None,
    };
    if let Some(about) = about {
        let own = args.in_my_folder || args.in_flab_repository;
        print(&text::place(&about, own, &args.take))?;
        let engines = core.engines()?;
        let engine = args.engine.as_ref().unwrap_or(&engines.default);
        let kind = engines.about.get(engine).and_then(|about| about.kind);
        if let Some(own) = about.starts.iter().find(|one| Some(one.kind) == kind) {
            print(&text::repository_starts(&own.starts, &own.name))?;
        }
    }
    let new = NewConversation {
        text: first,
        product: args.product,
        place,
        engine: args.engine,
        model: args.model,
        ..NewConversation::default()
    };
    let conversation = core.talk(new, &by).await?;
    after(core, conversation, None, args.after).await
}

pub async fn list(core: &Core, args: List) -> anyhow::Result<()> {
    core.finish_removals().await?;
    let filter = ConversationFilter {
        product: args.product,
        state: args.state,
        text: args.text,
        ..ConversationFilter::default()
    };
    let list = core.list_conversations(&filter)?;
    if args.json {
        print_json(&list)
    } else {
        print(&text::conversations(&list))
    }
}

pub fn show(core: &Core, conversation: &Conversation, json: bool) -> anyhow::Result<()> {
    let id = &conversation.summary.reference.id;
    let filter = EntryFilter {
        limit: Some(SHOWN),
        ..EntryFilter::default()
    };
    // One that can't be read has none.
    let page = core.entries(id, &filter).ok();
    let (entries, more) = page
        .map(|page| (page.entries, page.more))
        .unwrap_or_default();
    if json {
        return print_all(conversation, &entries);
    }
    let folder = core.conversation_folder(id)?;
    print(&text::conversation(conversation, &folder))?;
    if more {
        print("  …\n")?;
    }
    for entry in &entries {
        print(&text::entry(entry))?;
    }
    print(&text::what_now(conversation))
}

pub async fn allow(core: &Core, args: Allow) -> anyhow::Result<()> {
    let id = &args.conversation;
    let conversation = core.conversation(id)?;
    let open = conversation.more.map(|more| more.open).unwrap_or_default();
    let named = |open: &&Open| args.request.as_ref().is_none_or(|name| *name == open.id);
    let mut matching = open.iter().filter(named);
    let request = match (matching.next(), matching.next()) {
        (Some(request), None) => request,
        (Some(_), Some(_)) => {
            let names: Vec<_> = open.iter().map(|one| one.id.as_str()).collect();
            bail!(
                "it asks for several things. Choose one with --request: {}",
                names.join(", ")
            )
        }
        (None, _) => bail!("conversation {id} doesn't ask for anything like that"),
    };
    let (answer, values) = match (args.form, args.answer.as_deref(), request.kind) {
        (Some(Form(values)), ..) => (None, Some(Some(values))),
        (None, Some("no"), Kind::Form) => (None, Some(None)),
        (None, _, Kind::Form) => {
            bail!("this is a form. Fill it in with --form, or skip it with `no`")
        }
        (None, Some("once"), _) => (Some(Choice::Once), None),
        (None, Some("conversation"), _) => (Some(Choice::Conversation), None),
        (None, ..) => (Some(Choice::No), None),
    };
    let reply = Reply {
        request: request.id.clone(),
        answer,
        message: args.message,
        values,
    };
    // Its entry is there already, and says soon what the answer was.
    let seen = end(core, id)?;
    let conversation = core.reply(id, reply, &Asker::command()).await?;
    after(core, conversation, seen, args.after).await
}

pub async fn stop(core: &Core, args: StopIt) -> anyhow::Result<()> {
    let id = &args.conversation;
    let turn = core.conversation(id)?.summary.turns;
    let send = args.send;
    let stopping = core
        .stop(id, Stop { turn, send }, &Asker::command())
        .await?;
    let conversation = if send {
        stopping.conversation
    } else {
        done(core, id).await?
    };
    if args.json {
        return print_all(&conversation, &[]);
    }
    for message in &stopping.taken_back {
        print(&format!("Not sent: {}\n", text::plain(&message.text)))?;
    }
    print(&text::what_now(&conversation))
}

/// How far a conversation is, to say later what is new.
pub(crate) fn end(core: &Core, id: &str) -> anyhow::Result<Option<String>> {
    let filter = EntryFilter {
        limit: Some(1),
        ..EntryFilter::default()
    };
    Ok(Some(core.entries(id, &filter)?.end))
}

fn print_all(conversation: &Conversation, entries: &[Map<String, Value>]) -> anyhow::Result<()> {
    let mut json = serde_json::to_value(conversation)?;
    json["entries"] = serde_json::to_value(entries)?;
    print_json(&json)
}

fn works(conversation: &Conversation) -> bool {
    conversation.summary.state == Some(State::Working)
}

async fn done(core: &Core, id: &str) -> anyhow::Result<Conversation> {
    loop {
        let conversation = core.conversation(id)?;
        if !works(&conversation) {
            return Ok(conversation);
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// Prints what happens after `seen` until nothing works or somebody has to answer.
async fn after(
    core: &Core,
    mut conversation: Conversation,
    seen: Option<String>,
    args: After,
) -> anyhow::Result<()> {
    let id = conversation.summary.reference.id.clone();
    if args.no_wait {
        return if args.json {
            print_all(&conversation, &[])
        } else {
            print(&text::conversation(
                &conversation,
                &core.conversation_folder(&id)?,
            ))
        };
    }
    if !args.json {
        print(&format!("Conversation {id}\n\n"))?;
    }
    let mut new: BTreeMap<u64, Map<String, Value>> = BTreeMap::new();
    let mut printed = 0;
    let mut seen = seen.unwrap_or_default();
    loop {
        // The state first. If nothing works then, everything is there.
        let works = works(&conversation);
        read_new(core, &id, &mut seen, &mut new)?;
        if !args.json {
            // The last one can still change.
            let last = new.keys().next_back().copied().filter(|_| works);
            for (n, entry) in new.range(printed + 1..) {
                if Some(*n) != last {
                    print(&text::entry(entry))?;
                    printed = *n;
                }
            }
        }
        if !works {
            break;
        }
        tokio::time::sleep(LOOK).await;
        conversation = core.conversation(&id)?;
    }
    if args.json {
        let entries: Vec<_> = new.into_values().collect();
        return print_all(&conversation, &entries);
    }
    print(&text::what_now(&conversation))
}

/// Puts together what is new. Without `seen`, that is everything.
pub(crate) fn read_new(
    core: &Core,
    id: &str,
    seen: &mut String,
    new: &mut BTreeMap<u64, Map<String, Value>>,
) -> anyhow::Result<()> {
    let number = |entry: &Map<String, Value>| entry.get("n").and_then(Value::as_u64);
    if seen.is_empty() {
        let page = core.entries(id, &EntryFilter::default())?;
        *seen = page.end;
        new.extend(
            page.entries
                .into_iter()
                .filter_map(|one| Some((number(&one)?, one))),
        );
        return Ok(());
    }
    loop {
        let news = core.news(id, &EntryFilter::default(), seen)?;
        *seen = news.end;
        for part in news.parts {
            match part {
                EntryPart::Entry(entry) => {
                    new.insert(number(&entry).context("an entry has a number")?, entry);
                }
                EntryPart::Add { entry, add } => {
                    // Without it, the entry began before this command.
                    if let Some(Value::String(text)) =
                        new.get_mut(&entry).and_then(|one| one.get_mut("text"))
                    {
                        *text += &add;
                    }
                }
            }
        }
        if !news.more {
            return Ok(());
        }
    }
}
