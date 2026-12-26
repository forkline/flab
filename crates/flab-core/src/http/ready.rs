//! "Get ready": see [`crate::ready`]. Only a person on Flab's page gets an answer.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/ready` | What Flab has and needs: [`crate::ready::Ready`] |
//! | `POST /api/ready/folders` | The folders whose paths begin with `typed`, only their names |
//! | `POST /api/ready/look` | What the `folder` is that was chosen for a product: [`crate::ready::FolderLook`]. Nothing in it runs |
//! | `POST /api/ready/change` | The plan of a `wish`, and with its `agree` the change: [`crate::ready::Change`] |
//! | `POST /api/ready/engine` | Starts the engine `name`, has it open a session and ends it |
//! | `POST /api/ready/close-steps` | "First steps" isn't shown any more |

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::Asker;
use serde::Deserialize;
use serde_json::json;

use super::{Json, Reply, reading, reply};
use crate::Core;
use crate::ready::Wish;

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/ready", get(ready))
        .route("/api/ready/folders", post(folders))
        .route("/api/ready/look", post(look))
        .route("/api/ready/change", post(change))
        .route("/api/ready/engine", post(engine))
        .route("/api/ready/close-steps", post(close_steps))
}

async fn ready(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reply(reading(core, move |core| core.ready(&by)).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Typed {
    typed: String,
}

async fn folders(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Typed { typed }): Json<Typed>,
) -> Reply {
    let folders = core.folders(typed, &by).await?;
    reply(json!({"folders": folders}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chosen {
    folder: String,
}

async fn look(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Chosen { folder }): Json<Chosen>,
) -> Reply {
    reply(reading(core, move |core| core.look_into(&folder, &by)).await?)
}

#[derive(Deserialize)]
struct Wanted {
    wish: Wish,
    agree: Option<String>,
}

async fn change(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Wanted { wish, agree }): Json<Wanted>,
) -> Reply {
    reply(core.get_ready(wish, agree.as_deref(), &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Named {
    name: String,
}

async fn engine(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Named { name }): Json<Named>,
) -> Reply {
    reply(core.try_engine(&name, &by).await?)
}

async fn close_steps(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reading(core, move |core| core.close_first_steps(&by)).await?;
    reply(json!({}))
}
