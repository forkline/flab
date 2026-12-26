//! Looking at a branch or a pull request from elsewhere before a run checks it. See
//! [`crate::NewLook`], and [`crate::NewRun`] for the start.

use axum::extract::State;
use axum::routing::post;
use axum::{Extension, Router};
use flab_runner::asker::Asker;

use super::{Json, Reply, reply};
use crate::branches::only_a_person;
use crate::tools::Tools;
use crate::{Core, NewLook};

pub fn routes() -> Router<Core> {
    Router::new().route("/api/branches/look", post(look))
}

async fn look(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewLook>,
) -> Reply {
    // First, because looking up a ticket can ask the connections.
    only_a_person(&by)?;
    let ticket = match &new.ticket {
        Some(ticket) => Some(tools.ticket(&ticket.connection, &ticket.id).await?),
        None => None,
    };
    let ticket = ticket.as_ref().and_then(serde_json::Value::as_object);
    reply(core.look_at_branch(new, ticket, &by).await?)
}
