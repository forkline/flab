//! A terminal in the folder of a conversation. See [`crate::terminals`].
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/conversations/{id}/terminals` | `{"terminals": [`[`About`]`], "most": 8}` |
//! | `POST /api/conversations/{id}/terminals` | Starts the person's shell there, with `{"columns", "rows"}`: an [`About`] |
//! | `GET /api/terminals/{terminal}/output?from=` | Server-sent events, each a [`Piece`](crate::terminals::Piece): what is kept from that byte on, and then what follows |
//! | `POST /api/terminals/{terminal}/input` | Types `{"data": "ls\r"}`. A page sends one after the other, so that they arrive in order |
//! | `POST /api/terminals/{terminal}/size` | `{"columns", "rows"}` |
//! | `POST /api/terminals/{terminal}/close` | Closes it: `{"running": [{"pid", "command"}]}`, what still runs and was left alone |
//!
//! **Who may:** only Flab's own page with the person's session. Not a tool that the page asks for, not
//! a program with the token, and no agent, which [`check`](super) turns away before. All routes here
//! are behind [`only_the_page`], which is the one place that says so.

use std::convert::Infallible;

use axum::extract::{DefaultBodyLimit, Path, Request};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::{Asker, Through, Who};
use futures_util::stream::{self, Stream};
use serde::Deserialize;
use serde_json::json;
use tokio::time::sleep;

use super::{FLUSH, Json, Query, Reply, reply};
use crate::terminals::{Following, MOST_IN_A_CONVERSATION, Size, Terminals};
use crate::{Core, Error};

/// What one request types, written as JSON.
const LARGEST_BODY: usize = 512 * 1024;

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/conversations/{id}/terminals", get(list).post(open))
        .route("/api/terminals/{terminal}/output", get(output))
        .route(
            "/api/terminals/{terminal}/input",
            post(input).layer(DefaultBodyLimit::max(LARGEST_BODY)),
        )
        .route("/api/terminals/{terminal}/size", post(size))
        .route("/api/terminals/{terminal}/close", post(close))
        .route_layer(middleware::from_fn(only_the_page))
}

/// Whoever types into a terminal runs commands with your user account, and whoever reads one sees
/// what you typed. So only the person on Flab's page may.
async fn only_the_page(Extension(by): Extension<Asker>, request: Request, next: Next) -> Response {
    if by.who != Who::Person || by.through != Some(Through::Page) {
        let message = "only Flab's own page has terminals";
        return Error::NotAllowed(message.to_owned()).into_response();
    }
    next.run(request).await
}

async fn list(Extension(terminals): Extension<Terminals>, Path(id): Path<String>) -> Reply {
    reply(json!({"terminals": terminals.list(&id), "most": MOST_IN_A_CONVERSATION}))
}

async fn open(
    Extension(terminals): Extension<Terminals>,
    Path(id): Path<String>,
    Json(size): Json<Size>,
) -> Reply {
    reply(terminals.open(&id, size).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct From {
    #[serde(default)]
    from: u64,
}

async fn output(
    Extension(terminals): Extension<Terminals>,
    Path(terminal): Path<String>,
    Query(wanted): Query<From>,
) -> crate::Result<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let following = terminals.follow(&terminal, wanted.from)?;
    Ok(Sse::new(events(following)).keep_alive(KeepAlive::default()))
}

/// Each piece as an event, and a comment after it, so that it arrives in WebKit.
fn events(following: Following) -> impl Stream<Item = Result<Event, Infallible>> {
    stream::unfold((following, false), async |(mut following, flush)| {
        if flush {
            sleep(FLUSH).await;
            return Some((Ok(Event::default().comment("")), (following, false)));
        }
        let piece = following.next().await?;
        let data = json!(piece).to_string();
        Some((Ok(Event::default().data(data)), (following, true)))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Typed {
    data: String,
}

async fn input(
    Extension(terminals): Extension<Terminals>,
    Path(terminal): Path<String>,
    Json(typed): Json<Typed>,
) -> Reply {
    terminals.type_into(&terminal, typed.data).await?;
    reply(json!({}))
}

async fn size(
    Extension(terminals): Extension<Terminals>,
    Path(terminal): Path<String>,
    Json(size): Json<Size>,
) -> Reply {
    terminals.resize(&terminal, size).await?;
    reply(json!({}))
}

async fn close(Extension(terminals): Extension<Terminals>, Path(terminal): Path<String>) -> Reply {
    reply(json!({"running": terminals.close(&terminal).await?}))
}
