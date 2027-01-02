//! The page of a server on this computer, beside the conversation. See `docs/decisions/0111`.
//!
//! | Request | Result |
//! | --- | --- |
//! | `POST /api/local-pages` | Looks whether `{"address": "http://localhost:5173/"}` can be shown, and answers `{"id"}` for [`HOLDER`], or `{"refused": "flab"}`, `"silent"` or `"framing"`: [`Refused`]. With `conversation`, the id of the one that it is beside, its agent may look at that server |
//! | `GET /local-page/{id}` | A page without a script that holds the one frame with that address. It is there once |
//!
//! **Who may:** only Flab's own page with the person's session. Not a tool that the page asks for, not
//! a program with the token, and no agent. Flab's page asks only after a press of the person.
//!
//! What keeps the shown page where it is, and everything else out of it, is the policy of the holder:
//! its `frame-src` names the one server. So nothing leads that frame to another host, to another port
//! or to Flab. The policy of Flab's own page stays closed, and no tool learns the id of a holder.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Router};
use flab_runner::asker::{Asker, Through, Who};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use super::{Json, Reply, reply};
use crate::{Core, Error, Result, secret};

/// Where the holders are, on the host of Flab's page.
pub const HOLDER: &str = "/local-page/";
/// Each is loaded right after it was asked for. This many may wait.
const MOST_HELD: usize = 16;
const LONGEST_ADDRESS: usize = 8 * 1024;
/// A server that builds its page first takes longer than this. Then the page is simply shown.
const PATIENCE: Duration = Duration::from_secs(2);
const LARGEST_HEAD: usize = 32 * 1024;

/// What the shown page may do. It keeps its origin, which is never Flab's, so its sign-in and its
/// storage work. It can't lead the window of Flab elsewhere, open dialogs or save files. Neither can a
/// window that it opens: one without these limits could reach Flab's by way of its opener.
const SANDBOX: &str = "allow-scripts allow-same-origin allow-forms allow-popups";

pub fn routes() -> Router<Core> {
    Router::new().route("/api/local-pages", post(open))
}

/// What keeps an address on this computer from being shown.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Refused {
    /// It is Flab itself.
    Flab,
    /// Nothing listens there.
    Silent,
    /// The page says that no other one may show it in a frame.
    Framing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    address: String,
    /// The conversation that the page is beside. Its agent may look at this server then.
    #[serde(default)]
    conversation: Option<String>,
}

async fn open(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Extension(pages): Extension<LocalPages>,
    Json(wanted): Json<Wanted>,
) -> Reply {
    if by.who != Who::Person || by.through != Some(Through::Page) {
        let message = "only Flab's own page opens a page of this computer";
        return Err(Error::NotAllowed(message.to_owned()));
    }
    let address = Address::read(&wanted.address).ok_or_else(|| {
        Error::Invalid("this isn't the address of a page on this computer".to_owned())
    })?;
    if address.port == pages.port {
        return reply(json!({"refused": Refused::Flab}));
    }
    // Also if it can't be shown: the person asked for it, and a browser of its own needs no frame.
    if let Some(conversation) = &wanted.conversation {
        core.opened_beside(conversation, &address)?;
    }
    match address.look(pages.port).await {
        Some(refused) => reply(json!({"refused": refused})),
        None => reply(json!({"id": pages.hold(address)?})),
    }
}

/// An `http` address on this computer, which a policy can name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Address {
    host: String,
    port: u16,
    /// From the first `/` on.
    rest: String,
}

impl Address {
    /// As a browser writes it: small letters, and nothing but ASCII. A name before the host is none,
    /// and neither is an IPv6 address, which no policy can name.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("http://")?;
        if text.len() > LONGEST_ADDRESS || !text.bytes().all(|byte| byte.is_ascii_graphic()) {
            return None;
        }
        let (server, rest) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (host, port) = match server.split_once(':') {
            Some((host, port)) => (host, number(port)?),
            None => (server, 80),
        };
        if !is_here(host) {
            return None;
        }
        // Where a server says that it listens everywhere, this computer is meant.
        let host = if host == "0.0.0.0" { "127.0.0.1" } else { host };
        let slash = if rest.starts_with('/') { "" } else { "/" };
        Some(Self {
            host: host.to_owned(),
            port,
            rest: format!("{slash}{rest}"),
        })
    }

    pub(crate) fn server(&self) -> String {
        match self.port {
            80 => self.host.clone(),
            port => format!("{}:{port}", self.host),
        }
    }

    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// Without what comes after `?` or `#`, where a word can be that signs in.
    pub(crate) fn plain(&self) -> Self {
        let path = self.rest.split(['?', '#']).next().unwrap_or("/");
        Self {
            rest: path.to_owned(),
            ..self.clone()
        }
    }

    /// Whether it is there and lets itself be shown, as far as one can know before. It asks for the
    /// head only, and leaves out what comes after `?`: a word that signs in once stays unused.
    async fn look(&self, flab: u16) -> Option<Refused> {
        let Some(mut stream) = self.connect().await else {
            return Some(Refused::Silent);
        };
        let path = self.rest.split(['?', '#']).next().unwrap_or("/");
        let server = self.server();
        let head = format!(
            "HEAD {path} HTTP/1.1\r\nHost: {server}\r\nAccept: text/html\r\nConnection: close\r\n\r\n"
        );
        let answer = timeout(PATIENCE, async {
            stream.write_all(head.as_bytes()).await.ok()?;
            let mut answer = Vec::new();
            while !answer.windows(4).any(|end| end == b"\r\n\r\n") && answer.len() < LARGEST_HEAD {
                if stream.read_buf(&mut answer).await.ok()? == 0 {
                    break;
                }
            }
            Some(String::from_utf8_lossy(&answer).into_owned())
        });
        let answer = answer.await.ok().flatten()?;
        refuses_frames(&answer, flab).then_some(Refused::Framing)
    }

    /// A browser tries both addresses of `localhost`, and so does this.
    async fn connect(&self) -> Option<TcpStream> {
        let addresses: &[&str] = match self.host.as_str() {
            "127.0.0.1" => &["127.0.0.1"],
            _ => &["::1", "127.0.0.1"],
        };
        for address in addresses {
            let connected = timeout(PATIENCE, TcpStream::connect((*address, self.port))).await;
            if let Ok(Ok(stream)) = connected {
                return Some(stream);
            }
        }
        None
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "http://{}{}", self.server(), self.rest)
    }
}

fn number(port: &str) -> Option<u16> {
    let isnt = port.is_empty() || !port.bytes().all(|byte| byte.is_ascii_digit());
    (!isnt).then(|| port.parse().ok())?.filter(|port| *port > 0)
}

/// Names that a browser never asks anybody about, and the two numbers that servers print.
fn is_here(host: &str) -> bool {
    if ["localhost", "127.0.0.1", "0.0.0.0"].contains(&host) {
        return true;
    }
    let plain =
        |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte);
    host.strip_suffix(".localhost").is_some_and(|names| {
        let mut names = names.split('.');
        names.all(|name| !name.is_empty() && name.bytes().all(plain))
    })
}

/// Whether the head of an answer keeps Flab's page from showing it in a frame, as a browser reads it.
fn refuses_frames(answer: &str, flab: u16) -> bool {
    let mut lines = answer.split("\r\n");
    // One that only leads on doesn't count. Where it leads to says it.
    if lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .is_some_and(|code| code.starts_with('3'))
    {
        return false;
    }
    let headers: Vec<_> = lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_ascii_lowercase()))
        .collect();
    let all = |name: &'static str| {
        let named = headers.iter().filter(move |(one, _)| one == name);
        named.map(|(_, value)| value.as_str())
    };
    let policies = all("content-security-policy").flat_map(|value| value.split(','));
    let ancestors: Vec<_> = policies
        .filter_map(|policy| {
            let mut parts = policy.split(';').map(str::trim);
            parts.find_map(|part| part.strip_prefix("frame-ancestors"))
        })
        .collect();
    if !ancestors.is_empty() {
        let own = ["*", "http:", "http://localhost:*", "localhost:*"].map(str::to_owned);
        let own = own.into_iter().chain([
            format!("localhost:{flab}"),
            format!("http://localhost:{flab}"),
        ]);
        let own: Vec<_> = own.collect();
        let allows = |list: &&str| {
            list.split_whitespace()
                .any(|one| own.iter().any(|own| own == one))
        };
        return !ancestors.iter().all(allows);
    }
    all("x-frame-options").any(|value| value.contains("deny") || value.contains("sameorigin"))
}

/// The addresses that wait for their holder to be loaded.
#[derive(Clone)]
pub struct LocalPages {
    /// Flab's own.
    port: u16,
    held: Arc<Mutex<VecDeque<(String, Address)>>>,
}

impl LocalPages {
    pub fn new(port: u16) -> Self {
        let held = Arc::default();
        Self { port, held }
    }

    fn hold(&self, address: Address) -> Result<String> {
        let id = secret::new()?;
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        held.push_back((id.clone(), address));
        if held.len() > MOST_HELD {
            held.pop_front();
        }
        Ok(id)
    }

    fn take(&self, id: &str) -> Option<Address> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let at = held.iter().position(|(one, _)| secret::same(id, one))?;
        held.remove(at).map(|(_, address)| address)
    }

    /// The holder, for `GET /local-page/{id}`. Flab's page puts the address into the frame, once it
    /// listens for what the policy stops.
    pub fn page(&self, id: &str) -> Response {
        let Some(address) = self.take(id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let server = address.server();
        let shown = escaped(&address.to_string());
        let page = format!(
            "<!doctype html>\n<meta charset=\"utf-8\">\n<title>{server}</title>\n\
             <style>html, body {{ height: 100%; margin: 0 }} iframe {{ display: block; width: 100%; \
             height: 100%; border: 0; background: #fff }}</style>\n\
             <iframe data-address=\"{shown}\" title=\"The page at {server}\" sandbox=\"{SANDBOX}\" \
             referrerpolicy=\"no-referrer\"></iframe>\n"
        );
        let policy = [
            "default-src 'none'",
            "style-src 'unsafe-inline'",
            &format!("frame-src http://{server}"),
            "base-uri 'none'",
            "form-action 'none'",
            &format!("frame-ancestors http://localhost:{}", self.port),
        ]
        .join("; ");
        let mut response = Html(page).into_response();
        let value = HeaderValue::try_from(policy).expect("a host and a port are plain text");
        let headers = response.headers_mut();
        headers.insert(header::CONTENT_SECURITY_POLICY, value);
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        response
    }
}

fn escaped(text: &str) -> String {
    let text = text.replace('&', "&amp;").replace('"', "&quot;");
    text.replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_on_this_computer_is_read() {
        let read =
            |text: &str| Address::read(text).map(|one| format!("{}{}", one.server(), one.rest));
        for (text, expected) in [
            ("http://localhost:5173/", "localhost:5173/"),
            ("http://localhost:5173", "localhost:5173/"),
            ("http://localhost/", "localhost/"),
            ("http://localhost:80/a", "localhost/a"),
            ("http://127.0.0.1:8000/a?b=c#d", "127.0.0.1:8000/a?b=c#d"),
            ("http://0.0.0.0:8000/", "127.0.0.1:8000/"),
            ("http://shop.localhost:3000?x", "shop.localhost:3000/?x"),
            (
                "http://a.b_c.localhost:3000/@evil",
                "a.b_c.localhost:3000/@evil",
            ),
        ] {
            assert_eq!(read(text).as_deref(), Some(expected), "{text}");
        }
        for text in [
            "",
            "localhost:5173",
            "https://localhost:5173/",
            "http://example.com/",
            "http://localhost.example.com/",
            "http://evil-localhost/",
            "http://.localhost/",
            "http://a..localhost/",
            "http://localhost:5173@example.com/",
            "http://you@localhost:5173/",
            "http://localhost\\@example.com/",
            "http://localhost:0/",
            "http://localhost:+80/",
            "http://localhost:70000/",
            "http://localhost:/",
            "http://localhost;frame-src/",
            "http://*.localhost/",
            "http://[::1]:5173/",
            "http://127.0.0.2/",
            "http://192.168.0.1/",
            "http://localhost/a b",
            "http://localhost/a\r\nX: y",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn a_page_says_who_may_show_it() {
        let refuses =
            |headers: &str| refuses_frames(&format!("HTTP/1.1 200 OK\r\n{headers}\r\n\r\n"), 7);
        for headers in [
            "X-Frame-Options: DENY",
            "x-frame-options: sameorigin",
            "Content-Security-Policy: default-src 'self'; frame-ancestors 'none'",
            "Content-Security-Policy: frame-ancestors 'self'\r\nX-Frame-Options: ALLOWALL",
            "Content-Security-Policy: frame-ancestors *, frame-ancestors http://localhost:8",
        ] {
            assert!(refuses(headers), "{headers}");
        }
        for headers in [
            "Content-Type: text/html",
            "Content-Security-Policy: default-src 'self'",
            "Content-Security-Policy: frame-ancestors *\r\nX-Frame-Options: DENY",
            "Content-Security-Policy: frame-ancestors 'self' http://localhost:7",
        ] {
            assert!(!refuses(headers), "{headers}");
        }
        assert!(!refuses_frames(
            "HTTP/1.1 302 Found\r\nX-Frame-Options: DENY\r\n\r\n",
            7
        ));
        assert!(!refuses_frames("no HTTP at all", 7));
    }

    #[test]
    fn a_holder_is_there_once_and_names_one_server() {
        let pages = LocalPages::new(7);
        let address = Address::read("http://localhost:5173/?a=\"><script>&b").unwrap();
        let id = pages.hold(address.clone()).unwrap();
        assert_eq!(pages.take("other"), None);
        let page = pages.page(&id);
        let policy = page.headers()[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        assert!(
            policy.contains("frame-src http://localhost:5173;"),
            "{policy}"
        );
        assert_eq!(pages.page(&id).status(), StatusCode::NOT_FOUND);
        assert_eq!(escaped(&address.rest), "/?a=&quot;&gt;&lt;script&gt;&amp;b");
        // Those that nobody loaded make room.
        let first = pages.hold(address.clone()).unwrap();
        for _ in 0..MOST_HELD {
            pages.hold(address.clone()).unwrap();
        }
        assert_eq!(pages.take(&first), None);
    }
}
