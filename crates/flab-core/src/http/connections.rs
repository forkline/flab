//! Connections and what they give. See `docs/decisions/0070-providers-and-connections.md`.
//!
//! # What a person changes
//!
//! One press of a button on Flab's page is one `POST /api/connections/{name}/change`:
//!
//! ```text
//! {"key": "...", "change": "answer", "id": "...", "question": "...", "text": "..."}
//! {"key": "...", "change": "reply",  "id": "...", "text": "..."}
//! {"key": "...", "change": "wake",   "id": "..."}
//! {"key": "...", "change": "cancel", "id": "...", "open": ["...", "..."]}
//! ```
//!
//! `id` is the one of the agent, `question` the one that was shown, with what it said as
//! `question_text` for the journal, and `open` has every agent that
//! was shown as one that ends with it, also if there is none. The page makes `key` for each press,
//! such as with `crypto.randomUUID()`: 16 to 64 letters, digits and dashes. A text has up to 4,000
//! characters. The answer comes when it ended, which can take half a minute, and closing the page
//! stops nothing.
//!
//! | `result` | What it means | What the page can do |
//! | --- | --- | --- |
//! | `done` | It happened. `when` is `now` or `next`, for a text that the agent gets with its next turn. `task` is what the service calls the work that this started, and `stopped` has those that ended. `reason` is something to know besides | |
//! | `refused` | Nothing changed, and `reason` says why. `now` has what is true now, if that is why, and `wait` how many seconds the service wants to be left alone | Show `now`. The next press is another one, with a new `key` |
//! | `failed` | Nothing was sent. `reason` says why, and `wait` how many seconds the service still wants to be left alone | Offer it again |
//! | `unknown` | It was sent, or Flab was stopped before it knew. It may have happened | Offer "Send again", with the same body and `"again": true` |
//! | `asks` | Nothing happened, and nothing was written down. `question` is what a person has to allow first, as in `/question` | Ask, and send the same body again |
//!
//! `now` can have `state` and `word` of the agent, `question` (`id`, `text` and `options`, with `cut` if the text is only its beginning and `left_out` for how many answers aren't among them, or `null`
//! if nothing is asked any more), and the lists `open` and `also`. Each of them has `id`, and can have
//! `title`, `role`, `state` and `word`. `open` is what the next `cancel` has to name. `also` ends with
//! it too, and is only to be shown. All of these are texts of strangers, without markup.
//!
//! The same body again, without `again`, sends nothing: it gets how it ended, without `now`. With
//! `again`, it's sent again if it `failed` or is `unknown`, with the same key. Once a time was unclear,
//! only a `done` changes that.
//!
//! Status 400 is a body that makes no sense, 403 is somebody else than a person on Flab's page, 404 no
//! such connection or a change that it can't do, and 409 something else on its way to this agent, or a
//! key that was used for something else. In each of them nothing was sent.
//!
//! # One conversation elsewhere
//!
//! `GET /api/connections/{name}/conversation?id=` has what a person has to see before they press
//! anything, in the shape of a conversation, with `there`: where it is, the open `question`, the
//! `open` agents and `also`, what it `can` and why it `cannot` do the rest, when it was `seen`, `wait_until`
//! if the service asked to be left alone until then, why
//! there is nothing newer (`problem`), and the `presses` as below.
//! `GET /api/connections/{name}/entries?id=&agent=&before=&limit=&since=` has its entries, as
//! those of a conversation. Both ask the service only if what Flab holds is older than 5 seconds
//! while it works or asks, and 30 otherwise, and Flab forgets it 2 minutes after the last read.
//!
//! `GET /api/connections/{name}/listed?id=` says with `listed` whether a look has listed the id or
//! somebody has opened it, and asks the service nothing. Flab's page asks this before it lets a tool
//! have or choose one.
//! `GET /api/connections/{name}/changes?id=` has `{"changes": [...]}`, the oldest first, one for each
//! press: `key`, `change`, `text`, `question`, `question_text`, `open`, `at`, `times` (how often it was sent), and what
//! the answer above has, without `now`. `on_its_way` instead of `result` says that Flab is waiting for
//! an answer. `can_repeat` says that `again` would send it. The stream of events says
//! `change.changed`, with the agent, whenever one of these is different. What a connection of
//! `POST /api/agents/look` can do is in its `changes`, and one without them has no buttons. Its
//! `wait_until` says that its server asked to be left alone until then, so it is as of `at`.

use std::time::Duration;

use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use serde::Deserialize;
use serde_json::json;

use super::{Json, Query, Reply, reply};
use crate::tools::{Mine, NewChange, NewConnection, Share, ThereEntries, Tools, Wanted};
use crate::{Core, Error};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/connections", get(set_up))
        .route("/api/repositories", get(repositories))
        .route("/api/connections/look", post(look))
        .route("/api/agents/look", post(agents))
        .route("/api/automations/look", post(automations))
        .route("/api/agents/connections", get(agent_connections))
        .route("/api/agents/of", post(agents_of))
        .route("/api/connections/{name}/ticket", post(ticket))
        .route("/api/connections/{name}/change", post(change))
        .route("/api/connections/{name}/changes", get(changes))
        .route("/api/connections/{name}/conversation", get(conversation))
        .route("/api/connections/{name}/listed", get(listed))
        .route("/api/connections/{name}/entries", get(entries))
        .route("/api/connections/{name}/question", get(question))
        .route("/api/connections/{name}/allow", post(allow))
        .route("/api/connections/{name}/withdraw", post(withdraw))
        .route("/api/connections/{name}/ids/allow", post(allow_ids))
        .route("/api/connections/{name}/ids/withdraw", post(withdraw_ids))
        .route("/api/connections/{name}/would-allow", post(would_allow))
        .route("/api/connections/{name}/save", post(save))
        .route("/api/connections/{name}/mine", post(mine))
        .route("/api/connections/{name}/share", post(share))
}

async fn repositories(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
) -> Reply {
    let listed = tokio::task::spawn_blocking(move || tools.repositories(&by)).await;
    let repositories = listed.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({"repositories": repositories}))
}

type Named = extract::Path<String>;

async fn set_up(Extension(tools): Extension<Tools>, Extension(by): Extension<Asker>) -> Reply {
    reply(tools.set_up(&by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    /// The stamp of the last answer.
    seen: Option<String>,
    /// Also those that were asked a while ago.
    #[serde(default)]
    again: bool,
}

async fn look(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(look): Json<Look>,
) -> Reply {
    let look = tools.look_at_connections(look.seen.as_deref(), look.again, &by);
    reply(look.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookAtAgents {
    seen: Option<String>,
    #[serde(default)]
    again: bool,
    /// In seconds: an answer that isn't older than this is good enough.
    within: Option<u32>,
}

async fn agents(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(look): Json<LookAtAgents>,
) -> Reply {
    let within = look
        .within
        .map(|seconds| Duration::from_secs(seconds.into()));
    let look = tools.look_at_agents(look.seen.as_deref(), look.again, within, &by);
    reply(look.await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LookAtAutomations {
    #[serde(default)]
    again: bool,
}

async fn automations(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(look): Json<LookAtAutomations>,
) -> Reply {
    reply(tools.look_at_automations(look.again, &by).await?)
}

async fn agent_connections(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
) -> Reply {
    reply(tools.agent_connections(&by).await?)
}

/// What somebody looks at: what a conversation started elsewhere, or all of one connection.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum What {
    Conversation(String),
    Connection(String),
}

async fn agents_of(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(what): Json<What>,
) -> Reply {
    reply(match &what {
        What::Conversation(id) => tools.look_elsewhere(id, &by).await?,
        What::Connection(name) => tools.look_at_agents_of(name, &by).await?,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    id: String,
}

async fn ticket(
    Extension(tools): Extension<Tools>,
    extract::Path(name): Named,
    Json(ticket): Json<Ticket>,
) -> Reply {
    reply(tools.ticket(&name, &ticket.id).await?)
}

async fn change(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<NewChange>,
) -> Reply {
    reply(tools.change_through(&name, new, by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Of {
    id: String,
}

async fn changes(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Query(of): Query<Of>,
) -> Reply {
    reply(tools.changes_through(&name, &of.id, &by).await?)
}

async fn listed(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Query(of): Query<Of>,
) -> Reply {
    let listed = tools.is_listed(&name, &of.id, &by).await?;
    reply(serde_json::json!({ "listed": listed }))
}

async fn conversation(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Query(of): Query<Of>,
) -> Reply {
    reply(tools.read_there(&name, &of.id, &by).await?)
}

async fn entries(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Query(wanted): Query<ThereEntries>,
) -> Reply {
    reply(tools.entries_there(&name, wanted, &by).await?)
}

async fn question(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
) -> Reply {
    reply(tools.connection_asks(&name, &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Allow {
    content: String,
}

async fn allow(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<Allow>,
) -> Reply {
    tools.allow_connection(&name, &new.content, &by).await?;
    reply(json!({}))
}

async fn withdraw(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
) -> Reply {
    tools.withdraw_connection(&name, &by).await?;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AllowIds {
    content: String,
    /// Only for this conversation. Without it, for all.
    conversation: Option<String>,
}

async fn allow_ids(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<AllowIds>,
) -> Reply {
    let conversation = new.conversation.as_deref();
    tools
        .allow_ids(&name, &new.content, conversation, &by)
        .await?;
    reply(json!({}))
}

async fn withdraw_ids(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
) -> Reply {
    tools.withdraw_ids(&name, &by).await?;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WouldAllow {
    connection: Wanted,
    base: Option<String>,
}

async fn would_allow(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<WouldAllow>,
) -> Reply {
    let would = tools.save_would_allow(&name, new.connection, new.base, &by);
    reply(would.await?)
}

async fn save(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<NewConnection>,
) -> Reply {
    reply(tools.save_connection(&name, new, &by).await?)
}

async fn mine(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(what): Json<Mine>,
) -> Reply {
    tools.change_your_connection(&name, what, &by).await?;
    reply(json!({}))
}

async fn share(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<Share>,
) -> Reply {
    reply(tools.share_connection(&name, new, &by).await?)
}
