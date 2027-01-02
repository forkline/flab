//! The recovery screen: plain HTML at `/recovery`, for when a tool, a theme, a workspace or the
//! whole page is broken. It needs no script and no file of the page. See
//! `docs/decisions/0105-the-recovery-screen.md`.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /recovery` | The form to sign in. Nothing else, whatever the address says |
//! | `POST /recovery` | A screen, or one thing done and then a screen |
//!
//! It can answer questions and allow commands, so it counts as much as Flab's page. A form is taken
//! only from its own origin, with a key in its body. There is no cookie, and nothing is in an
//! address. The key is one of its own, which the API doesn't know, and which ends with the server.

mod actions;
mod asked;
mod page;
mod screens;

use std::sync::{Arc, Mutex};

use axum::extract::rejection::FormRejection;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use axum::{Form, Router};
use serde::Deserialize;

use super::{one, reading};
use crate::sign_in::ThisServe;
use crate::tools::Tools;
use crate::{Core, Error, Result, secret};

pub const PATH: &str = "/recovery";
/// So many sign-ins are remembered. The oldest ends for a new one.
const MOST_KEYS: usize = 32;

pub struct Recovery {
    pub core: Core,
    pub tools: Tools,
    pub port: u16,
    this: ThisServe,
    keys: Mutex<Vec<Held>>,
}

/// A key of this screen, and the key of a page that it stands for. It counts no longer than that
/// one, so using a sign-in link a second time ends it too.
struct Held {
    key: String,
    page: String,
}

/// Every field that a form of this screen can send.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fields {
    /// A key of this screen.
    key: String,
    /// The pass of Flab's page, only to come in from there.
    page_key: String,
    /// The code of a link of `flab open`, or the whole link.
    code: String,
    #[serde(rename = "do")]
    action: String,
    what: String,
    after: String,
    run: String,
    conversation: String,
    request: String,
    question: String,
    /// Stands for what was on the screen when the button was pressed.
    seen: String,
    answer: String,
    message: String,
    turn: String,
    kind: String,
    name: String,
    evidence: String,
    offset: String,
}

pub fn routes(core: Core, tools: Tools, this: ThisServe) -> Router<Core> {
    let state = Arc::new(Recovery {
        core,
        tools,
        port: this.port,
        this,
        keys: Mutex::default(),
    });
    Router::new()
        .route(PATH, get(sign_in_form).post(post))
        .layer(middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
}

/// Only Flab's own host, and the same headers on every answer.
async fn guard(State(recovery): State<Arc<Recovery>>, request: Request, next: Next) -> Response {
    let port = recovery.port;
    let host = one(request.headers(), header::HOST).unwrap_or_default();
    let mut response = if host == format!("localhost:{port}") {
        next.run(request).await
    } else if host == format!("127.0.0.1:{port}") && request.method() == "GET" {
        Redirect::temporary(&format!("http://localhost:{port}{PATH}")).into_response()
    } else {
        (StatusCode::FORBIDDEN, "This host isn't Flab.").into_response()
    };
    let headers = response.headers_mut();
    let mut set = |name: HeaderName, value: &str| {
        if !headers.contains_key(&name) {
            let value = HeaderValue::try_from(value).expect("they are plain text");
            headers.insert(name, value);
        }
    };
    // A page with forms says `same-origin`: with `no-referrer`, a browser sends `Origin: null`
    // with its own forms. Either way nothing goes to another origin.
    set(header::REFERRER_POLICY, "no-referrer");
    set(header::CACHE_CONTROL, "no-store");
    set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    set(header::X_FRAME_OPTIONS, "DENY");
    set(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
    );
    set(
        HeaderName::from_static("cross-origin-opener-policy"),
        "same-origin",
    );
    set(
        HeaderName::from_static("cross-origin-resource-policy"),
        "same-origin",
    );
    response
}

async fn sign_in_form(State(recovery): State<Arc<Recovery>>) -> Response {
    recovery.sign_in(StatusCode::OK, None)
}

async fn post(
    State(recovery): State<Arc<Recovery>>,
    headers: HeaderMap,
    form: std::result::Result<Form<Fields>, FormRejection>,
) -> Response {
    // A browser says where a form is from. `null`, which a sandboxed frame and a file say, is not
    // Flab's screen, and neither is no word at all.
    let own = format!("http://localhost:{}", recovery.port);
    let fetched = |name, wanted| {
        let name = HeaderName::from_static(name);
        !headers.contains_key(&name) || one(&headers, name) == Some(wanted)
    };
    if one(&headers, header::ORIGIN) != Some(own.as_str())
        || !fetched("sec-fetch-site", "same-origin")
        || !fetched("sec-fetch-dest", "document")
    {
        return (
            StatusCode::FORBIDDEN,
            "This form isn't from Flab's recovery screen.",
        )
            .into_response();
    }
    let Ok(Form(fields)) = form else {
        return (StatusCode::BAD_REQUEST, "Flab can't read this form.").into_response();
    };
    let entered = {
        let recovery = recovery.clone();
        let (key, page_key, code) = (
            fields.key.clone(),
            fields.page_key.clone(),
            fields.code.clone(),
        );
        reading(recovery.core.clone(), move |_| {
            recovery.enter(&key, &page_key, &code)
        })
        .await
    };
    match entered {
        Ok(key) => actions::act(recovery, key, fields).await,
        Err(error @ Error::NotSignedIn(_)) => {
            recovery.sign_in(StatusCode::UNAUTHORIZED, Some(&error.to_string()))
        }
        Err(error) => recovery.sign_in(StatusCode::INTERNAL_SERVER_ERROR, Some(&error.to_string())),
    }
}

impl Recovery {
    /// The key of this screen for whoever sent the form.
    fn enter(&self, key: &str, page_key: &str, code: &str) -> Result<String> {
        if !key.is_empty() {
            let keys = self.keys();
            let held = keys.iter().find(|held| secret::same(key, &held.key));
            if let Some(held) = held
                && self.core.has_key(&held.page)?
            {
                return Ok(held.key.clone());
            }
        }
        // Flab's page brings its pass, or a code if it couldn't use that yet.
        if !page_key.is_empty()
            && let Some(page) = self.core.page_of(page_key, &self.this)?
        {
            return self.new_key(page);
        }
        // The whole link can be pasted as well.
        let code = code.rsplit("sign-in=").next().unwrap_or_default();
        let code = code.split('/').next().unwrap_or_default().trim();
        if !code.is_empty() {
            let page = self.core.sign_in(code)?.key;
            return self.new_key(page);
        }
        let message = "this screen isn't signed in, or Flab was started again since";
        Err(Error::NotSignedIn(message.to_owned()))
    }

    fn new_key(&self, page: String) -> Result<String> {
        let key = secret::new()?;
        let mut keys = self.keys();
        if keys.len() >= MOST_KEYS {
            keys.remove(0);
        }
        keys.push(Held {
            key: key.clone(),
            page,
        });
        Ok(key)
    }

    fn keys(&self) -> std::sync::MutexGuard<'_, Vec<Held>> {
        let keys = self.keys.lock();
        keys.unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn sign_in(&self, status: StatusCode, problem: Option<&str>) -> Response {
        page::sign_in(self.port, status, problem)
    }
}
