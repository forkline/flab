//! The notes of products. See `docs/decisions/0106-notes-of-a-product.md`.

use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use serde::Deserialize;

use super::{Json, Reply, reading, reply};
use crate::Core;
use crate::tools::{ConfirmNote, SaveNote, Tools};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/notes", get(list))
        .route("/api/notes/{product}/{name}", get(read))
        .route("/api/notes/{product}/{name}/save", post(save))
        .route("/api/notes/{product}/{name}/confirm", post(confirm))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    q: Option<String>,
}

async fn list(State(core): State<Core>, Query(search): Query<Search>) -> Reply {
    reply(reading(core, move |core| core.product_notes(search.q.as_deref())).await?)
}

async fn read(
    State(core): State<Core>,
    extract::Path((product, name)): extract::Path<(String, String)>,
) -> Reply {
    reply(reading(core, move |core| core.product_note(&product, &name)).await?)
}

async fn save(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path((product, name)): extract::Path<(String, String)>,
    Json(new): Json<SaveNote>,
) -> Reply {
    reply(tools.save_note(&product, &name, new, &by).await?)
}

async fn confirm(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path((product, name)): extract::Path<(String, String)>,
    Json(seen): Json<ConfirmNote>,
) -> Reply {
    reply(tools.confirm_note(&product, &name, seen, &by).await?)
}
