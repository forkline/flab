//! The factories of the Flab repository. See `docs/decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it`.

use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use serde_json::json;

use super::{Json, Reply, reply};
use crate::Core;
use crate::tools::{NewDraft, SaveFactory, Tools};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/factories", get(list))
        .route("/api/factories/{name}", get(read))
        .route("/api/factories/{name}/draft", post(draft))
        .route("/api/factories/{name}/save", post(save))
}

type Named = extract::Path<String>;

async fn list(Extension(tools): Extension<Tools>) -> Reply {
    reply(json!({"factories": tools.factories().await?}))
}

async fn read(Extension(tools): Extension<Tools>, extract::Path(name): Named) -> Reply {
    reply(tools.factory(&name).await?)
}

async fn draft(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<NewDraft>,
) -> Reply {
    let revision = tools.draft_factory(&name, new, &by).await?;
    reply(json!({"revision": revision}))
}

async fn save(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): Named,
    Json(new): Json<SaveFactory>,
) -> Reply {
    reply(tools.save_factory(&name, new, &by).await?)
}
