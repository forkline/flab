//! Changing the tools of the person, from Flab's page only. See
//! `docs/decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first`.

use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Json, Reply, reply};
use crate::interface::Interface;
use crate::tools::{Edit, InTalk, MadeIn, NewAsk, Tools};
use crate::{Core, Error};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/panels", get(choices))
        .route("/api/removed-tools", get(removed))
        .route("/api/tool-maker", get(maker))
        .route("/api/tool-requests", post(ask))
        .route("/api/tools/{name}/draft", get(draft))
        .route("/api/tools/{name}/changes", get(changes))
        .route("/api/tools/{name}/preview", post(preview))
        .route("/api/tools/{name}/edit", post(edit))
}

async fn choices() -> Reply {
    reply(flab_factory::choices())
}

async fn maker(Extension(tools): Extension<Tools>) -> Reply {
    reply(tools.maker()?)
}

async fn ask(
    Extension(tools): Extension<Tools>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewAsk>,
) -> Reply {
    reply(tools.ask(new, &flab, by).await?)
}

async fn removed(Extension(tools): Extension<Tools>) -> Reply {
    let (removed, blocked) = tools.removed().await?;
    reply(json!({"tools": removed, "blocked": blocked}))
}

async fn draft(
    Extension(tools): Extension<Tools>,
    extract::Path(tool): extract::Path<String>,
) -> Reply {
    reply(tools.draft(&tool).await?)
}

async fn changes(
    Extension(tools): Extension<Tools>,
    extract::Path(tool): extract::Path<String>,
) -> Reply {
    let (changes, uncommitted) = tools.changes(&tool).await?;
    reply(json!({"changes": changes, "uncommitted": uncommitted}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    /// The parts of a panel.
    draft: Option<Value>,
    /// A run in which an agent made the tool.
    run: Option<String>,
    /// Or a conversation.
    conversation: Option<InTalk>,
}

async fn preview(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(tool): extract::Path<String>,
    Json(new): Json<Look>,
) -> Reply {
    let preview = match (new.draft, new.run, new.conversation) {
        (Some(draft), None, None) => tools.preview(&tool, draft, &by).await?,
        (None, run, conversation) => {
            let from = MadeIn::of(run, conversation)?;
            tools.preview_made(&tool, &from, &by).await?
        }
        _ => {
            let message = "give one of `draft`, `run` and `conversation`";
            return Err(Error::Invalid(message.to_owned()));
        }
    };
    reply(preview)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    edit: Edit,
    /// What the plan said that the person agrees to.
    agree: Option<String>,
}

async fn edit(
    Extension(tools): Extension<Tools>,
    Extension(flab): Extension<Interface>,
    Extension(by): Extension<Asker>,
    extract::Path(tool): extract::Path<String>,
    Json(new): Json<Wanted>,
) -> Reply {
    reply(tools.edit(&tool, new.edit, new.agree, flab, &by).await?)
}
