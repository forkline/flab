//! Giving your own tools and connectors away. See
//! `docs/decisions/0072-what-an-extension-is-made-of.md#sharing`.

use axum::routing::get;
use axum::{Extension, Router};
use flab_runner::asker::Asker;

use super::{Json, Reply, reply};
use crate::Core;
use crate::tools::{ShareRequest, Tools};

pub fn routes() -> Router<Core> {
    Router::new().route("/api/share", get(list).post(share))
}

async fn list(Extension(tools): Extension<Tools>, Extension(by): Extension<Asker>) -> Reply {
    reply(tools.can_share(&by).await?)
}

async fn share(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(wanted): Json<ShareRequest>,
) -> Reply {
    reply(tools.give_away(wanted, &by).await?)
}
