//! The workspaces of the Flab repository. See `docs/decisions/0099-a-workspace-is-a-file.md`.
//!
//! A conversation can be about one, which its agent and the person change as a draft:
//!
//! | Request | Result |
//! | --- | --- |
//! | `POST /api/conversations/{id}/workspace` | Says which one, with [`WorkspaceWish`]. Answers the conversation |
//! | `GET /api/conversations/{id}/workspace` | The draft of it |
//! | `POST /api/conversations/{id}/workspace/change` | Arranges it, or takes a step back, with [`DraftChange`]. Answers the draft |
//! | `POST /api/conversations/{id}/workspace/keep` | Keeps the tools and the arrangement, with [`KeepDraft`]. Answers [`crate::DraftKept`] |
//! | `POST /api/conversations/{id}/workspace/take-back` | Takes that back, with [`TakeBack`]. Answers the draft |
//!
//! All but the second are only for a person on Flab's page.

use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use serde::Deserialize;
use serde_json::json;

use super::{Json, Reply, reply};
use crate::interface::Interface;
use crate::tools::{
    Change, DraftChange, KeepDraft, NewWorkspace, OrderChange, SetSettings, TakeBack, Tools,
    WorkspaceEdit, WorkspaceWish,
};
use crate::{Core, Error};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/workspaces", get(list).post(create))
        .route("/api/workspaces-order", post(order))
        .route("/api/workspaces/{name}/remove", post(remove))
        .route("/api/workspaces/{name}/open", post(open))
        .route("/api/workspaces/{name}/use", post(take))
        .route("/api/workspaces/{name}/arrange", post(arrange))
        .route("/api/workspaces/{name}/settings", post(set))
        .route("/api/workspaces/{name}/file", post(save))
        .route("/api/workspaces/{name}/history", get(history))
        .route("/api/conversations/{id}/workspace", get(draft).post(bind))
        .route(
            "/api/conversations/{id}/workspace/change",
            post(change_draft),
        )
        .route("/api/conversations/{id}/workspace/keep", post(keep_draft))
        .route(
            "/api/conversations/{id}/workspace/take-back",
            post(take_back),
        )
}

async fn draft(
    Extension(tools): Extension<Tools>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    let view = tokio::task::spawn_blocking(move || tools.draft_view(&id)).await;
    reply(view.map_err(|error| Error::Failed(error.to_string()))??)
}

async fn bind(
    extract::State(core): extract::State<Core>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(wish): Json<WorkspaceWish>,
) -> Reply {
    let flabs = flab.manifests()?;
    let bound =
        tokio::task::spawn_blocking(move || core.set_talk_workspace(&id, &wish, &flabs, &by)).await;
    reply(bound.map_err(|error| Error::Failed(error.to_string()))??)
}

async fn change_draft(
    Extension(tools): Extension<Tools>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(change): Json<DraftChange>,
) -> Reply {
    let flabs = flab.manifests()?;
    let view =
        tokio::task::spawn_blocking(move || tools.draft_change(&id, change, &flabs, &by)).await;
    reply(view.map_err(|error| Error::Failed(error.to_string()))??)
}

async fn keep_draft(
    Extension(tools): Extension<Tools>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(wanted): Json<KeepDraft>,
) -> Reply {
    reply(tools.keep_draft(&id, wanted, flab, &by).await?)
}

async fn take_back(
    Extension(tools): Extension<Tools>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(wanted): Json<TakeBack>,
) -> Reply {
    reply(tools.take_back_draft(&id, wanted, flab, &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    /// The `key` of the panel that the person saw.
    key: String,
}

async fn list(Extension(tools): Extension<Tools>) -> Reply {
    let listed = tokio::task::spawn_blocking(move || tools.workspaces()).await;
    reply(listed.map_err(|error| Error::Failed(error.to_string()))??)
}

async fn open(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(open): Json<Open>,
) -> Reply {
    let opened =
        tokio::task::spawn_blocking(move || tools.open_in_workspace(&name, &open.key, &by)).await;
    opened.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Use {
    /// Whether the file takes the place of Flab's own.
    #[serde(rename = "use")]
    used: bool,
}

async fn take(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(wanted): Json<Use>,
) -> Reply {
    let said =
        tokio::task::spawn_blocking(move || tools.use_workspace(&name, wanted.used, &by)).await;
    said.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

async fn arrange(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(change): Json<Change>,
) -> Reply {
    let done = tokio::task::spawn_blocking(move || tools.arrange(&name, change, &by)).await;
    done.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

async fn set(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(wanted): Json<SetSettings>,
) -> Reply {
    let done = tokio::task::spawn_blocking(move || tools.set_settings(&name, wanted, &by)).await;
    done.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

async fn create(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(wanted): Json<NewWorkspace>,
) -> Reply {
    let made = tokio::task::spawn_blocking(move || tools.create_workspace(wanted, &by)).await;
    let name = made.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({"name": name}))
}

async fn order(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(wanted): Json<OrderChange>,
) -> Reply {
    let done = tokio::task::spawn_blocking(move || tools.order_workspaces(wanted, &by)).await;
    done.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Remove {
    /// Brings back one that was removed.
    #[serde(default)]
    back: bool,
}

async fn remove(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(wanted): Json<Remove>,
) -> Reply {
    let done =
        tokio::task::spawn_blocking(move || tools.remove_workspace(&name, wanted.back, &by)).await;
    done.map_err(|error| Error::Failed(error.to_string()))??;
    reply(json!({}))
}

async fn save(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
    Json(wanted): Json<WorkspaceEdit>,
) -> Reply {
    reply(tools.save_workspace(&name, wanted, &by).await?)
}

async fn history(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(name): extract::Path<String>,
) -> Reply {
    let found = tokio::task::spawn_blocking(move || tools.workspace_history(&name, &by)).await;
    reply(found.map_err(|error| Error::Failed(error.to_string()))??)
}
