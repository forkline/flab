//! Running the commands of tools, and what a person allows them.
//!
//! The request stays open until the command ends. If the client goes away first, the server drops
//! the operation, and that ends the command. See `docs/decisions/0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits`.

use std::collections::BTreeMap;
use std::convert::Infallible;

use axum::body::Body;
use axum::extract::State;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Router, extract};
use flab_runner::asker::Asker;
use futures_util::stream::{self, Stream};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::{FLUSH, Json, Reply, reply};
use crate::tools::{Prepared, Ran, Ready, Tools, Values, text_of};
use crate::{Core, Error, Result};

/// So many pieces wait for a client that is slower than the command. Then the command waits too.
const WAITING: usize = 4;

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/tools/{name}/commands/{command}/run", post(run))
        .route("/api/tools/{name}/commands/{command}/allow", post(allow))
        .route(
            "/api/tools/{name}/commands/{command}/withdraw",
            post(withdraw),
        )
        .route("/api/tools/{name}/links/allow", post(allow_links))
        .route("/api/products/{name}/prepare/allow", post(allow_preparing))
        .route(
            "/api/products/{name}/prepare/withdraw",
            post(withdraw_preparing),
        )
        .route("/api/tools/{name}/links/withdraw", post(withdraw_links))
}

type Named = extract::Path<(String, String)>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AllowPreparing {
    /// One of the product's repositories. By default the first.
    repository: Option<String>,
    /// The `content` of what the person saw.
    content: String,
}

async fn allow_preparing(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(product): extract::Path<String>,
    Json(new): Json<AllowPreparing>,
) -> Result<Response> {
    let repository = new.repository.as_deref();
    let allowed = core.allow_preparing(&product, repository, &new.content, &by)?;
    Ok(reply(allowed)?.into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WithdrawPreparing {
    repository: Option<String>,
}

async fn withdraw_preparing(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(product): extract::Path<String>,
    Json(new): Json<WithdrawPreparing>,
) -> Result<Response> {
    core.withdraw_preparing(&product, new.repository.as_deref(), &by)?;
    Ok(reply(json!({}))?.into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    #[serde(default)]
    values: BTreeMap<String, Value>,
    /// The version of a preview, for a panel that isn't saved yet.
    preview: Option<String>,
    /// Send what it prints as it comes. Only for a command that follows, and then it's needed.
    #[serde(default)]
    follow: bool,
}

async fn run(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path((tool, command)): Named,
    Json(new): Json<Run>,
) -> Result<Response> {
    let values = texts(new.values)?;
    let preview = new.preview.as_deref();
    if !new.follow {
        let ran = tools.run(&tool, &command, &values, preview, &by).await?;
        return Ok(reply(ran)?.into_response());
    }
    let prepared = tools.prepare(&tool, &command, &values, preview, &by);
    match prepared.await? {
        Prepared::Asks(question) => Ok(reply(Ran::Asks { question })?.into_response()),
        Prepared::Ready(ready) if !ready.follows() => Err(Error::Invalid(format!(
            "the command `{command}` ends by itself. Leave out `onText`, or add `follows: true` to \
             it in extension.yaml"
        ))),
        Prepared::Ready(ready) => {
            let kind = [(header::CONTENT_TYPE, "application/x-ndjson")];
            Ok((kind, Body::from_stream(pieces(ready))).into_response())
        }
    }
}

/// One JSON object on each line: `{"text": "..."}` for what the command printed, and in the end
/// `{"ended": {...}}`, if it ends by itself. The stream owns the command, so when the client goes
/// away, the command ends. An empty line follows [`FLUSH`] after the last piece, so that it arrives
/// in WebKit too.
fn pieces(ready: Ready) -> impl Stream<Item = std::result::Result<String, Infallible>> {
    let (to, from) = mpsc::channel(WAITING);
    let running = Box::pin(ready.follow(to));
    let start = Some((running, from, Vec::new(), None::<Instant>));
    stream::unfold(start, async |state| {
        let (mut running, mut from, mut rest, mut flush_at) = state?;
        loop {
            let piece = tokio::select! {
                // Everything that it printed comes before its end.
                biased;
                Some(piece) = from.recv() => piece,
                ran = &mut running => {
                    let mut last = String::new();
                    while let Ok(piece) = from.try_recv() {
                        rest.extend(piece);
                    }
                    if !rest.is_empty() {
                        last = line_of(&json!({"text": String::from_utf8_lossy(&rest)}));
                    }
                    last += &line_of(&json!({"ended": ran}));
                    return Some((Ok(last), None));
                }
                // Only after a piece, so a command that says nothing has no timer.
                () = tokio::time::sleep_until(flush_at.unwrap_or_else(Instant::now)),
                    if flush_at.is_some() =>
                {
                    return Some((Ok("\n".to_owned()), Some((running, from, rest, None))));
                }
            };
            rest.extend(piece);
            let text = take_text(&mut rest);
            if !text.is_empty() {
                let line = line_of(&json!({"text": text}));
                flush_at = Some(Instant::now() + FLUSH);
                return Some((Ok(line), Some((running, from, rest, flush_at))));
            }
        }
    })
}

fn line_of(value: &Value) -> String {
    format!("{value}\n")
}

/// Takes the text out of what was read. A letter that isn't complete yet stays.
fn take_text(bytes: &mut Vec<u8>) -> String {
    let complete = match str::from_utf8(bytes) {
        Err(error) if error.error_len().is_none() => error.valid_up_to(),
        // A letter that is wrong in the middle can hide one that isn't complete at the end.
        Err(_) => {
            let last = bytes.iter().rposition(|byte| byte & 0xC0 != 0x80);
            let last = last.unwrap_or(0);
            match str::from_utf8(&bytes[last..]) {
                Err(error) if error.error_len().is_none() => last,
                _ => bytes.len(),
            }
        }
        Ok(_) => bytes.len(),
    };
    let rest = bytes.split_off(complete);
    let text = String::from_utf8_lossy(bytes).into_owned();
    *bytes = rest;
    text
}

fn texts(values: BTreeMap<String, Value>) -> Result<Values> {
    let values = values.into_iter();
    values
        .map(|(name, value)| text_of(&name, &value).map(|text| (name, text)))
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Allow {
    content: String,
    preview: Option<String>,
}

async fn allow(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path((tool, command)): Named,
    Json(new): Json<Allow>,
) -> Reply {
    let preview = new.preview.as_deref();
    tools
        .allow(&tool, &command, &new.content, preview, &by)
        .await?;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Of {
    /// Takes back what the conversation or the run of this preview may do.
    preview: Option<String>,
}

/// One yes is for all commands of a tool, so whichever is named, all of them go.
async fn withdraw(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path((tool, _)): Named,
    extract::Query(of): extract::Query<Of>,
) -> Reply {
    tools.withdraw(&tool, of.preview.as_deref(), &by).await?;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Links {
    server: String,
}

async fn allow_links(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(tool): extract::Path<String>,
    Json(to): Json<Links>,
) -> Reply {
    tools.allow_links(&tool, &to.server, &by).await?;
    reply(json!({}))
}

async fn withdraw_links(
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(tool): extract::Path<String>,
) -> Reply {
    tools.withdraw_links(&tool, &by).await?;
    reply(json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_that_is_cut_waits_for_its_rest() {
        let mut rest = Vec::new();
        let mut take = |bytes: &[u8]| {
            rest.extend_from_slice(bytes);
            take_text(&mut rest)
        };
        let euro = "€".as_bytes();
        assert_eq!(take(b"a"), "a");
        assert_eq!(take(&euro[..1]), "");
        assert_eq!(take(&euro[1..2]), "");
        assert_eq!(
            take(&[&euro[2..], b"b\xff", &euro[..2]].concat()),
            "€b\u{fffd}"
        );
        assert_eq!(take(&euro[2..]), "€");
        // What isn't text at all doesn't wait for ever.
        assert_eq!(take(b"\xff\xfe"), "\u{fffd}\u{fffd}");
    }
}
