//! What tools share and what they keep.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/records` | The kinds that there are records of, and how many |
//! | `GET /api/records/{owner}/{name}` | The records of a kind, the newest first |
//! | `POST /api/records/{owner}/{name}` | Creates one from [`NewRecord`] |
//! | `GET /api/records/{owner}/{name}/{id}` | One record |
//! | `POST /api/records/{owner}/{name}/{id}/change` | New content from [`ChangeRecord`]. Status 409 if someone else was first |
//! | `POST /api/records/{owner}/{name}/{id}/remove` | Removes the revision in `{"revision": 3}`, also with 409 |
//! | `GET /api/records/{owner}/{name}/{id}/history` | Every version, also of one that was removed |
//! | `POST /api/actions` | Asks for an action with [`NewAction`]. Returns how it ended, or what a person has to allow first |
//! | `GET /api/actions?kind=&id=` | What was asked for, about one thing or everything |
//! | `POST /api/events/publish` | Publishes [`NewEvent`] |
//! | `GET /api/events/published?after=&name=&limit=` | See [`EventFilter`] |
//! | `GET /api/stored/{owner}/{tool}?key=` | `{"value": ...}`, or `{}` if there is none |
//! | `POST /api/stored/{owner}/{tool}` | Stores [`NewStored`]. Returns what is there now |
//!
//! A tool can only do what is in its `extension.yaml`, and only reach its own store.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::{Asker, Who};
use serde::Deserialize;
use serde_json::json;

use super::{Json, Query, Reply, reading, reply};
use crate::actions::{NewAction, perform};
use crate::journal::{EventFilter, NewEvent};
use crate::records::{ChangeRecord, NewRecord};
use crate::stored::NewStored;
use crate::tools::Tools;
use crate::{Core, Error, Result};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/records", get(list_kinds))
        .route("/api/records/{owner}/{name}", get(list).post(create))
        .route("/api/records/{owner}/{name}/{id}", get(read))
        .route("/api/records/{owner}/{name}/{id}/change", post(change))
        .route("/api/records/{owner}/{name}/{id}/remove", post(remove))
        .route("/api/records/{owner}/{name}/{id}/history", get(history))
        .route("/api/actions", get(asked).post(act))
        .route("/api/events/publish", post(publish))
        .route("/api/events/published", get(published))
        .route("/api/stored/{owner}/{tool}", get(stored).post(store))
}

type OfKind = Path<(String, String)>;
type OfRecord = Path<(String, String, String)>;

async fn list_kinds(State(core): State<Core>) -> Reply {
    reply(json!({"kinds": reading(core, Core::record_kinds).await?}))
}

async fn list(State(core): State<Core>, Path((owner, name)): OfKind) -> Reply {
    let kind = format!("{owner}/{name}");
    let records = reading(core, move |core| core.records(&kind)).await?;
    reply(json!({"records": records}))
}

async fn read(State(core): State<Core>, Path((owner, name, id)): OfRecord) -> Reply {
    let kind = format!("{owner}/{name}");
    reply(reading(core, move |core| core.record(&kind, &id)).await?)
}

async fn history(State(core): State<Core>, Path((owner, name, id)): OfRecord) -> Reply {
    let kind = format!("{owner}/{name}");
    let history = reading(core, move |core| core.record_history(&kind, &id)).await?;
    reply(json!({"history": history}))
}

/// Changes something if whoever asks may write this kind.
async fn writing<T: Send + 'static>(
    core: Core,
    tools: Tools,
    by: Asker,
    kind: String,
    write: impl FnOnce(&Core, &str, &Asker) -> Result<T> + Send + 'static,
) -> Result<T> {
    let write = move |core: &Core| {
        tools.check_declared(&by, "writes", &kind, |tool| &tool.writes)?;
        write(core, &kind, &by)
    };
    reading(core, write).await
}

async fn create(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Path((owner, name)): OfKind,
    Json(new): Json<NewRecord>,
) -> Reply {
    let create = move |core: &Core, kind: &str, by: &Asker| core.create_record(kind, new, by);
    reply(writing(core, tools, by, format!("{owner}/{name}"), create).await?)
}

async fn change(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Path((owner, name, id)): OfRecord,
    Json(new): Json<ChangeRecord>,
) -> Reply {
    let change = move |core: &Core, kind: &str, by: &Asker| core.change_record(kind, &id, new, by);
    reply(writing(core, tools, by, format!("{owner}/{name}"), change).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    revision: u64,
}

async fn remove(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Path((owner, name, id)): OfRecord,
    Json(Remove { revision }): Json<Remove>,
) -> Reply {
    let remove =
        move |core: &Core, kind: &str, by: &Asker| core.remove_record(kind, &id, revision, by);
    writing(core, tools, by, format!("{owner}/{name}"), remove).await?;
    reply(json!({}))
}

async fn act(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewAction>,
) -> Reply {
    let performing = tools.clone();
    reply(
        tools
            .act(new, by, |order| perform(performing, order))
            .await?,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    kind: Option<String>,
    id: Option<String>,
}

async fn asked(State(core): State<Core>, Query(about): Query<About>) -> Reply {
    let on = match (about.kind, about.id) {
        (Some(kind), Some(id)) => Some((kind, id)),
        (None, None) => None,
        _ => return Err(Error::Invalid("give both `kind` and `id`".to_owned())),
    };
    let asked = move |core: &Core| {
        let on = on.as_ref();
        core.asked(on.map(|(kind, id)| (kind.as_str(), id.as_str())))
    };
    reply(json!({"actions": reading(core, asked).await?}))
}

async fn publish(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewEvent>,
) -> Reply {
    let publish = move |core: &Core| {
        tools.check_declared(&by, "events", &new.event, |tool| &tool.events)?;
        core.publish(new, &by)
    };
    reply(reading(core, publish).await?)
}

async fn published(State(core): State<Core>, Query(filter): Query<EventFilter>) -> Reply {
    reply(reading(core, move |core| core.published(&filter)).await?)
}

/// A tool has its own store and no other.
fn own_store(by: &Asker, owner: &str, tool: &str) -> Result<String> {
    let name = format!("{owner}/{tool}");
    match &by.who {
        Who::Tool { claimed_name } if *claimed_name != name => Err(Error::NotAllowed(format!(
            "{claimed_name} can't use what {name} keeps for itself"
        ))),
        _ => Ok(name),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    key: String,
}

async fn stored(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path((owner, tool)): Path<(String, String)>,
    Query(Key { key }): Query<Key>,
) -> Reply {
    let tool = own_store(&by, &owner, &tool)?;
    let value = reading(core, move |core| core.stored(&tool, &key)).await?;
    reply(match value {
        Some(value) => json!({"value": value}),
        None => json!({}),
    })
}

async fn store(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path((owner, tool)): Path<(String, String)>,
    Json(new): Json<NewStored>,
) -> Reply {
    let tool = own_store(&by, &owner, &tool)?;
    let value = reading(core, move |core| core.store(&tool, new)).await?;
    reply(json!({"value": value}))
}
