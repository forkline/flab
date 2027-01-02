//! Setup: see [`crate::ready`]. Only a person on Flab's page gets an answer.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/ready` | What Flab has and needs, and how it is set up: [`crate::ready::Ready`]. It starts no engine and no program of a connector |
//! | `POST /api/ready/folders` | The folders whose paths begin with `typed`, only their names |
//! | `POST /api/ready/choose-folder` | Has a folder dialog open on the computer that runs Flab, beginning at `typed`: [`crate::ready::FolderDialog`]. Answers `{"folder": path}`, or with `null` if nothing was chosen, and nothing else about the disk. The answer comes when the person is done, after empty lines that keep the connection, and an `error` can then only be in the body. Closing the connection ends the dialog. One at a time |
//! | `POST /api/ready/product-at` | The name of the `product` that has this `folder`, or a folder above it, or `null`. Of several, the nearest one. The folder is compared as text, and nothing at it is touched. Only with `resolve`, for a path that a person typed or sent with a press, its links are followed. Nothing else about the disk |
//! | `POST /api/ready/look` | What the `folder` is that was chosen for a product: [`crate::ready::FolderLook`]. Nothing in it runs |
//! | `POST /api/ready/change` | The plan of a `wish`, and with its `agree` the change: [`crate::ready::Change`] |
//! | `POST /api/ready/engine` | Starts the engine `name`, has it open a session and ends it. After the answer, asks who is signed in if it only says that on a press, which `GET /api/engines/{name}` gives once it is known. 409 while it is being asked already |
//! | `POST /api/ready/setting` | Sets one value of `settings.json`, with `{"name", "value"}`, or takes it out with `{"name", "usual": true}`. With `was: {"set", "value"}` nothing is written if the file says something else by then. A model and its engine are kept together: the answer has in `also` what changed with it, and `also: {"value" or "usual", "was"}` in a request takes that back with it. One step, and the answer has `old` and `new` for Undo: [`crate::ready::SettingChange`] |
//! | `POST /api/ready/menu` | With `{"add": true}`, adds Flab to the applications menu, and with `false` takes it out: [`crate::desktop`]. The answer says in `left` which files stay because they aren't Flab's |
//! | `POST /api/ready/close-steps` | "First steps" isn't shown any more |
//!
//! The names of the settings are those of [`crate::ready::Name`]: `conversation.engine`,
//! `conversation.model`, `tool_maker.engine`, `tool_maker.model`, `idle_minutes` (`null` is never),
//! `daily_file`, `editor` (one of the ids of `GET /api/editors`, `null` is the first that is there),
//! `task_lists` (`false` keeps Flab from switching on the list of tasks of an engine),
//! `notifications` (`true` or `false`) and `models.<engine>` for the usual model of each engine. A wish of `change` can also be `{"what": "change_product", "product",
//! "checks"?, "factory"?}`: all the checks as they should be, and the name of the default factory,
//! or `null` for none. What is left out stays.

use std::convert::Infallible;
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::Asker;
use futures_util::stream;
use serde::Deserialize;
use serde_json::json;

use super::{Json, Reply, reading, reply};
use crate::ready::{FolderDialog, NewSetting, Wish};
use crate::tools::Tools;
use crate::{Core, Result};

/// How often an empty line goes out while a folder dialog is open, so that no browser gives up on the
/// answer, however long somebody thinks.
const STILL_WAITING: Duration = Duration::from_secs(10);

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/ready", get(ready))
        .route("/api/ready/folders", post(folders))
        .route("/api/ready/choose-folder", post(choose_folder))
        .route("/api/ready/product-at", post(product_at))
        .route("/api/ready/look", post(look))
        .route("/api/ready/change", post(change))
        .route("/api/ready/engine", post(engine))
        .route("/api/ready/setting", post(setting))
        .route("/api/ready/menu", post(menu))
        .route("/api/ready/close-steps", post(close_steps))
}

async fn ready(Extension(tools): Extension<Tools>, Extension(by): Extension<Asker>) -> Reply {
    reply(tools.ready_state(&by).await?)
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

async fn choose_folder(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Typed { typed }): Json<Typed>,
) -> Result<Response> {
    let dialog = core.folder_dialog(typed, &by)?;
    Ok((
        [(header::CONTENT_TYPE, "application/json")],
        answered(dialog),
    )
        .into_response())
}

/// An empty line at once and then every [`STILL_WAITING`], which JSON allows before its value, and at
/// last the answer. The body owns the dialog, so when the client goes away or Flab ends, so does it.
fn answered(dialog: FolderDialog) -> Body {
    let waiting = Box::pin(dialog.chosen());
    let lines = stream::unfold(Some((waiting, false)), |state| async {
        let (mut waiting, began) = state?;
        let done = match began {
            true => tokio::time::timeout(STILL_WAITING, &mut waiting).await,
            false => return Some(("\n".to_owned(), Some((waiting, true)))),
        };
        Some(match done {
            Err(_) => ("\n".to_owned(), Some((waiting, true))),
            Ok(Ok(folder)) => (json!({"folder": folder}).to_string(), None),
            Ok(Err(error)) => (json!({"error": error.to_string()}).to_string(), None),
        })
    });
    Body::from_stream(futures_util::StreamExt::map(lines, Ok::<_, Infallible>))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chosen {
    folder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    folder: String,
    /// Left out, nothing at the folder is touched. See [`Core::product_at`].
    #[serde(default)]
    resolve: bool,
}

async fn product_at(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(At { folder, resolve }): Json<At>,
) -> Reply {
    let product = core.product_at(folder, resolve, &by).await?;
    reply(json!({"product": product}))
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

async fn setting(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewSetting>,
) -> Reply {
    reply(reading(core, move |core| core.set_one_setting(new, &by)).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InMenu {
    add: bool,
}

async fn menu(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(InMenu { add }): Json<InMenu>,
) -> Reply {
    reply(reading(core, move |core| core.set_menu(add, &by)).await?)
}

async fn close_steps(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reading(core, move |core| core.close_first_steps(&by)).await?;
    reply(json!({}))
}
