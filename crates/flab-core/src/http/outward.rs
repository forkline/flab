//! From a conversation to a pull request.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/conversations/{id}/repository` | The steps so far: `{"steps": [...]}`. Asks nobody |
//! | `POST /api/conversations/{id}/repository/look` | What each press would do, from [`NewGitLook`]: [`crate::GitLook`]. Changes nothing |
//! | `POST /api/conversations/{id}/repository/commit` | Commits the chosen files, from [`NewCommitPress`]: the [`crate::Step`] |
//! | `POST /api/conversations/{id}/repository/push` | Pushes the branch, never with force and never the default one, from [`NewPush`]: the step |
//! | `POST /api/conversations/{id}/repository/pull-request` | Opens one on GitHub, from [`NewPullRequest`]: the step. Flab never merges |
//! | `POST /api/conversations/{id}/repository/checks` | Its checks and comments, from [`NewChecks`]: [`crate::Checks`] |
//! | `POST /api/conversations/{id}/repository/send` | Sends the chosen ones to the agent, from [`NewFailures`]: the conversation |
//!
//! All of it is only for a person on Flab's page: not for a tool, an agent or a program with the
//! token.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::Asker;
use serde_json::json;

use super::{Json, Reply, reading, reply};
use crate::{Core, NewChecks, NewCommitPress, NewFailures, NewGitLook, NewPullRequest, NewPush};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/conversations/{id}/repository", get(steps))
        .route("/api/conversations/{id}/repository/look", post(look))
        .route("/api/conversations/{id}/repository/commit", post(commit))
        .route("/api/conversations/{id}/repository/push", post(push))
        .route(
            "/api/conversations/{id}/repository/pull-request",
            post(pull_request),
        )
        .route("/api/conversations/{id}/repository/checks", post(checks))
        .route("/api/conversations/{id}/repository/send", post(send))
}

async fn steps(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
) -> Reply {
    let steps = reading(core, move |core| core.git_steps(&id, &by)).await?;
    reply(json!({"steps": steps}))
}

async fn look(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewGitLook>,
) -> Reply {
    reply(core.git_look(&id, new, &by).await?)
}

async fn commit(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewCommitPress>,
) -> Reply {
    reply(core.git_commit(&id, new, &by).await?)
}

async fn push(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewPush>,
) -> Reply {
    reply(core.git_push(&id, new, &by).await?)
}

async fn pull_request(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewPullRequest>,
) -> Reply {
    reply(core.git_pull_request(&id, new, &by).await?)
}

async fn checks(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewChecks>,
) -> Reply {
    reply(core.git_checks(&id, new, &by).await?)
}

async fn send(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewFailures>,
) -> Reply {
    reply(core.git_send(&id, new, &by).await?)
}
