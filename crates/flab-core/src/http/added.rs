//! Extensions of others. See `docs/decisions/0072-what-an-extension-is-made-of.md#adding`.

use axum::routing::get;
use axum::{Extension, Router};
use flab_runner::asker::{Asker, Who};

use super::{Json, Reply, reading, reply};
use crate::tools::{ChangeAdded, Tools};
use crate::{Core, Error};

pub fn routes() -> Router<Core> {
    Router::new().route("/api/added", get(list).post(change))
}

async fn list(
    axum::extract::State(core): axum::extract::State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
) -> Reply {
    if matches!(by.who, Who::Tool { .. } | Who::Agent(_)) {
        let message = "only Flab's page sees what others wrote and you added";
        return Err(Error::NotAllowed(message.to_owned()));
    }
    reply(reading(core, move |_| Ok(tools.added())).await?)
}

async fn change(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(change): Json<ChangeAdded>,
) -> Reply {
    reply(tools.change_added(change, &by).await?)
}
