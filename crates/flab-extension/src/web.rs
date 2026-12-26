//! The requests of one extension. Each address is checked here, also after a redirect, and here a
//! token is added. See `docs/decisions/0075-where-typescript-runs.md#which-servers`.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use flate2::read::MultiGzDecoder;
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::client::conn::http1::{self, SendRequest};
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::task::JoinSet;
use url::Url;

use crate::contract::{Failed, Fetch, Got, Reason, Redirect, body, cut};
use crate::network::Network;
use crate::reach::{Reach, port, server_of};
use crate::recorded::Recorded;
use crate::secret::{Secret, hide_all, hide_text};

const MOST_REDIRECTS: usize = 5;
/// After `429` without a `retry-after` in seconds, and the longest that one is believed.
const WAIT: u64 = 60;
const LONGEST_WAIT: u64 = 60 * 60;
const LONGEST_ADDRESS: usize = 16_000;
const MOST_HEADERS: usize = 100;
/// Flab sets these, or they could make a server take the request for another one.
const OWN: [&str; 12] = [
    "host",
    "connection",
    "content-length",
    "transfer-encoding",
    "te",
    "trailer",
    "upgrade",
    "expect",
    "keep-alive",
    "accept-encoding",
    "cookie",
    "cookie2",
];
/// Some servers take a `GET` with one of these for something that changes things.
const OTHER_METHOD: [&str; 3] = [
    "x-http-method-override",
    "x-http-method",
    "x-method-override",
];

/// A part of an answer can have a part of the token, and Flab wouldn't know that. The last one is an
/// old name for the first, and some servers still know it.
const PARTS: [&str; 3] = ["range", "if-range", "request-range"];

/// As servers compare names that they hand on to a program: many make `_` of `-`.
fn plain(name: &str) -> String {
    name.replace('_', "-")
}

/// Whether an extension can't set a header with this name, in lower case.
pub fn is_flabs_own(name: &str) -> bool {
    let name = &*plain(name);
    OWN.contains(&name)
        || OTHER_METHOD.contains(&name)
        || name.starts_with("proxy-")
        || name.starts_with("sec-")
}

/// What one extension may ask while it runs. Dropping this ends its connections.
pub struct Web {
    pub network: Network,
    /// Instead of the network, for `flab check`.
    pub recorded: Option<Arc<dyn Recorded>>,
    pub reach: Reach,
    pub secrets: Vec<Secret>,
    /// Its file says that it changes things.
    pub changes: bool,
    /// The one request that changes something, in a run for a press of a person. Then every other
    /// one only reads.
    pub write: Option<Write>,
    /// Whether the extension had it sent already, however that went.
    pub was_sent: AtomicBool,
    pub sent_how: Mutex<Sent>,
    /// For one request, with all its redirects.
    pub longest: Duration,
    /// In bytes, after unpacking.
    pub largest: usize,
    /// Requests that were sent, also for redirects.
    pub sent: AtomicUsize,
    /// The longest that a server asked to be left alone, or 0.
    pub wait_seconds: AtomicU64,
    /// How far the clock of the last server that said its time was ahead of this one.
    pub clock: Mutex<Option<jiff::SignedDuration>>,
    pub open: Connections,
}

/// A request that changes something, made by Flab from the file of the extension and from what a
/// person saw and wrote.
#[derive(Clone, Debug)]
pub struct Write {
    pub method: Method,
    pub url: Url,
    /// JSON, if it sends anything.
    pub body: Bytes,
}

/// What is known about the request that changes something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sent {
    /// Nothing of it left this computer.
    #[default]
    No,
    /// It may have arrived.
    Unclear,
    /// All of an answer came, with this status.
    Answered(u16),
}

/// Connections that can be used again, by scheme, host and port.
#[derive(Default)]
pub struct Connections {
    idle: Mutex<HashMap<(String, String, u16), Vec<Sender>>>,
    drivers: Mutex<JoinSet<()>>,
}
type Sender = SendRequest<Full<Bytes>>;

fn lock<T>(it: &Mutex<T>) -> MutexGuard<'_, T> {
    it.lock().unwrap_or_else(PoisonError::into_inner)
}

fn refused(message: impl Into<String>) -> Failed {
    Failed::new(Reason::Refused, message)
}

impl Web {
    /// How long a server wants to be left alone, if one said that it was asked too often.
    pub fn wait(&self) -> Option<Duration> {
        let seconds = self.wait_seconds.load(Ordering::Relaxed);
        (seconds > 0).then(|| Duration::from_secs(seconds))
    }

    pub fn clock(&self) -> Option<jiff::SignedDuration> {
        *lock(&self.clock)
    }

    pub async fn fetch(&self, ask: &Fetch) -> Result<Got, Failed> {
        self.in_time(self.follow(ask)).await
    }

    /// Sends the one request that a person asked for, once. It is all Flab's: the extension can only
    /// say when.
    pub async fn send_write(&self) -> Result<Got, Failed> {
        self.in_time(self.write_once()).await
    }

    async fn write_once(&self) -> Result<Got, Failed> {
        let Some(Write { method, url, body }) = &self.write else {
            return Err(refused(
                "Nobody asked to change anything. Only a person can, with a button of Flab’s.",
            ));
        };
        if self.was_sent.swap(true, Ordering::SeqCst) {
            return Err(refused(
                "This was sent already, and Flab sends it once for each press.",
            ));
        }
        if !self.reach.has(url) {
            let server = server_of(url);
            return Err(refused(format!("“{server}” isn’t one of its servers.")));
        }
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT, HeaderValue::from_static("application/json"));
        if !body.is_empty() {
            let json = HeaderValue::from_static("application/json");
            headers.insert(header::CONTENT_TYPE, json);
        }
        let request = self.request(url, method, &headers, body)?;
        let known = |how: Sent| *lock(&self.sent_how) = how;
        if let Some(recorded) = &self.recorded {
            self.sent.fetch_add(1, Ordering::Relaxed);
            let got = recorded.fetch(method.as_str(), url, body)?;
            known(Sent::Answered(got.status));
            return Ok(got);
        }
        // Never over a connection that was open before: the server could just have closed it, and
        // nobody would know whether this arrived.
        let mut sender = self.connected(url).await?;
        self.sent.fetch_add(1, Ordering::Relaxed);
        known(Sent::Unclear);
        let answer = sender.send_request(request).await;
        let answer = answer.map_err(|error| no_answer(url, &error))?;
        // Also one that sends on, which is never followed.
        let got = self.read(url, answer, sender).await?;
        known(Sent::Answered(got.status));
        Ok(got)
    }

    async fn in_time(
        &self,
        asking: impl Future<Output = Result<Got, Failed>>,
    ) -> Result<Got, Failed> {
        let got = tokio::time::timeout(self.longest, asking).await;
        let got = got.unwrap_or_else(|_| {
            let seconds = self.longest.as_secs_f32();
            let message = format!("The server didn’t answer within {seconds} seconds.");
            Err(Failed::new(Reason::Late, message))
        });
        // An error can repeat what the server said.
        got.map_err(|failed| Failed {
            message: cut(&hide_text(&self.secrets, &failed.message), 500),
            ..failed
        })
    }

    async fn follow(&self, ask: &Fetch) -> Result<Got, Failed> {
        if ask.url.len() > LONGEST_ADDRESS {
            return Err(refused("The address is too long."));
        }
        let mut url = Url::parse(&ask.url)
            .map_err(|_| refused(format!("“{}” isn’t an address.", cut(&ask.url, 100))))?;
        let mut method = self.method(ask)?;
        let mut body = Bytes::from(body(ask)?);
        if !body.is_empty() && is_reading(&method) {
            return Err(refused(format!("A `{method}` can’t send anything.")));
        }
        let mut headers = self.headers(ask, &url, body.len())?;
        for step in 0..=MOST_REDIRECTS {
            url.set_fragment(None);
            if !self.reach.has(&url) {
                let how = if step > 0 {
                    "The server sends on to"
                } else {
                    "The extension asks"
                };
                let server = server_of(&url);
                return Err(refused(format!(
                    "{how} “{server}”, which isn’t one of its servers. `talks-to` in extension.yaml \
                     names them."
                )));
            }
            let request = self.request(&url, &method, &headers, &body)?;
            if let Some(recorded) = &self.recorded {
                self.sent.fetch_add(1, Ordering::Relaxed);
                return recorded.fetch(method.as_str(), &url, &body);
            }
            let (answer, sender) = self.send(&url, request).await?;
            let status = answer.status();
            let to = answer.headers().get(header::LOCATION);
            let follows = ask.redirect == Redirect::Follow && self.write.is_none();
            let next = to.filter(|_| follows && sends_on(status));
            let Some(next) = next else {
                return self.read(&url, answer, sender).await;
            };
            let to = String::from_utf8_lossy(next.as_bytes());
            let next = url.join(&to).map_err(|_| {
                Failed::new(
                    Reason::Network,
                    "The server sends on to something that isn’t an address.",
                )
            })?;
            // An honest server repeats what it was asked, and the next one could be anybody's. The
            // extension never sees this address, so nothing was taken out of it.
            let has_token = |secret: &Secret| secret.is_in(&to) || secret.is_in(next.as_str());
            if self.secrets.iter().any(has_token) {
                return Err(refused(
                    "The server sends on to an address with the token in it.",
                ));
            }
            // Its own sign-in stays at the server that it was for.
            if server_of(&next) != server_of(&url) {
                headers.remove(header::AUTHORIZATION);
            }
            url = next;
            let becomes_get = status == StatusCode::SEE_OTHER && method != Method::HEAD
                || method == Method::POST
                    && matches!(status, StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND);
            if becomes_get {
                method = Method::GET;
                body = Bytes::new();
                headers.remove(header::CONTENT_TYPE);
            }
        }
        Err(Failed::new(
            Reason::Network,
            "The server sends on again and again.",
        ))
    }

    fn method(&self, ask: &Fetch) -> Result<Method, Failed> {
        let method = Method::from_bytes(ask.method.to_ascii_uppercase().as_bytes())
            .ok()
            .filter(|method| !matches!(*method, Method::CONNECT | Method::TRACE));
        let method = method.ok_or_else(|| {
            let method = cut(&ask.method, 20);
            refused(format!("An extension can’t send a `{method}`."))
        })?;
        if self.write.is_some() && !is_reading(&method) {
            return Err(refused(format!(
                "An extension can’t send a `{method}` by itself. Flab sends what a person asked for, \
                 with `send`."
            )));
        }
        if !self.changes && !is_reading(&method) {
            return Err(refused(format!(
                "An extension can only read, and `{method}` could change something. Its file has to \
                 say that it changes things, with `changes: true`."
            )));
        }
        Ok(method)
    }

    /// The headers that the extension wants, if it may. `url` is where it asks first, and `length`
    /// that of what it sends.
    fn headers(&self, ask: &Fetch, url: &Url, length: usize) -> Result<HeaderMap, Failed> {
        if ask.headers.len() > MOST_HEADERS {
            return Err(refused("The request has too many headers."));
        }
        let mut headers = HeaderMap::new();
        for (name, value) in &ask.headers {
            let wrong = || refused(format!("The header `{}` can’t be sent.", cut(name, 50)));
            let header = HeaderName::try_from(name.as_str()).map_err(|_| wrong())?;
            let value = HeaderValue::try_from(value.as_str()).map_err(|_| wrong())?;
            let same = plain(header.as_str());
            let is = |secret: &Secret| plain(secret.header().as_str()) == same;
            let is_tokens = self.secrets.iter().any(is);
            if !self.secrets.is_empty() && PARTS.contains(&&*same) {
                return Err(refused(format!(
                    "With a token, an extension can’t set the header `{header}`. Flab has to see whole \
                     answers, to take the token out of them."
                )));
            }
            // Some packages set what Flab sets anyway. It is left out here and never passed on, so
            // that Flab makes it anew for each address that it is sent on to.
            if !is_tokens && is_given(ask, header.as_str(), value.as_bytes(), url, length) {
                continue;
            }
            if is_tokens || is_flabs_own(header.as_str()) {
                return Err(refused(format!(
                    "An extension can’t set the header `{header}`. Flab does that itself."
                )));
            }
            headers.append(header, value);
        }
        Ok(headers)
    }

    fn request(
        &self,
        url: &Url,
        method: &Method,
        headers: &HeaderMap,
        body: &Bytes,
    ) -> Result<Request<Full<Bytes>>, Failed> {
        let host = host_of(url);
        // Only the path: the server is the one that this is connected to.
        let path = &url[url::Position::BeforePath..url::Position::AfterQuery];
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, host)
            .body(Full::new(body.clone()))
            .map_err(|error| refused(format!("This can’t be a request: {error}.")))?;
        let all = request.headers_mut();
        for (name, value) in headers {
            all.append(name, value.clone());
        }
        let usual = [
            (header::USER_AGENT, "Flab"),
            (header::ACCEPT, "*/*"),
            (header::ACCEPT_ENCODING, "gzip"),
        ];
        for (name, value) in usual {
            all.entry(name).or_insert(HeaderValue::from_static(value));
        }
        for secret in &self.secrets {
            if let Some(value) = secret.for_url(url) {
                all.insert(secret.header(), value.clone());
            }
        }
        Ok(request)
    }

    /// Sends it once. Only if a connection that was kept is closed before anything was sent, it goes
    /// over another one.
    async fn send(
        &self,
        url: &Url,
        request: Request<Full<Bytes>>,
    ) -> Result<(Response<Incoming>, Sender), Failed> {
        self.sent.fetch_add(1, Ordering::Relaxed);
        let mut request = request;
        let kept = lock(&self.open.idle).get_mut(&key(url)).and_then(Vec::pop);
        if let Some(mut sender) = kept.filter(|sender| !sender.is_closed()) {
            match sender.try_send_request(request).await {
                Ok(answer) => return Ok((answer, sender)),
                Err(mut error) => match error.take_message() {
                    Some(unsent) => request = unsent,
                    None => return Err(no_answer(url, &error.into_error())),
                },
            }
        }
        let mut sender = self.connected(url).await?;
        let answer = sender.send_request(request).await;
        Ok((answer.map_err(|error| no_answer(url, &error))?, sender))
    }

    /// A new connection, over which nothing was sent yet.
    async fn connected(&self, url: &Url) -> Result<Sender, Failed> {
        let stream = self.network.connect(url, &self.reach).await?;
        let shaken = http1::handshake(TokioIo::new(stream)).await;
        let (sender, connection) = shaken.map_err(|error| no_answer(url, &error))?;
        lock(&self.open.drivers).spawn(async move {
            // What goes wrong, the request says.
            let _ = connection.await;
        });
        Ok(sender)
    }

    async fn read(
        &self,
        url: &Url,
        answer: Response<Incoming>,
        mut sender: Sender,
    ) -> Result<Got, Failed> {
        let (parts, mut incoming) = answer.into_parts();
        if parts.status == StatusCode::TOO_MANY_REQUESTS {
            let said = parts.headers.get(header::RETRY_AFTER);
            let said = said.and_then(|it| it.to_str().ok()?.trim().parse::<u64>().ok());
            let seconds = said.unwrap_or(WAIT).clamp(1, LONGEST_WAIT);
            self.wait_seconds.fetch_max(seconds, Ordering::Relaxed);
        }
        let date = parts.headers.get(header::DATE);
        let date = date.and_then(|it| jiff::fmt::rfc2822::parse(it.to_str().ok()?).ok());
        if let Some(date) = date {
            let ahead = date.timestamp().duration_since(jiff::Timestamp::now());
            *lock(&self.clock) = Some(ahead);
        }
        let mut read = Vec::new();
        while let Some(frame) = incoming.frame().await {
            let frame = frame.map_err(|error| {
                Failed::new(Reason::Network, format!("The answer broke off: {error}."))
            })?;
            if let Ok(data) = frame.into_data() {
                if read.len() + data.len() > self.largest {
                    return Err(self.too_large());
                }
                read.extend_from_slice(&data);
            }
        }
        if !sender.is_closed() && sender.ready().await.is_ok() {
            let mut idle = lock(&self.open.idle);
            idle.entry(key(url)).or_default().push(sender);
        }
        let packed = parts.headers.get(header::CONTENT_ENCODING);
        let packed = packed.map(|it| it.as_bytes().to_ascii_lowercase());
        let body = match packed.as_deref() {
            None | Some(b"" | b"identity") => read,
            Some(b"gzip" | b"x-gzip") if read.is_empty() => read,
            Some(b"gzip" | b"x-gzip") => {
                let most = self.largest;
                let unpacked = tokio::task::spawn_blocking(move || unpack(&read, most)).await;
                match unpacked {
                    Ok(Ok(Some(body))) => body,
                    Ok(Ok(None)) => return Err(self.too_large()),
                    _ => {
                        let message = "The answer can’t be unpacked.";
                        return Err(Failed::new(Reason::Network, message));
                    }
                }
            }
            // Flab couldn't look for the token in it.
            Some(_) => {
                let message = "The answer is packed in a way that Flab doesn’t know.";
                return Err(Failed::new(Reason::Network, message));
            }
        };
        let hidden =
            |bytes: &[u8]| String::from_utf8_lossy(&hide_all(&self.secrets, bytes)).into_owned();
        let headers = parts.headers.iter().filter(|(name, _)| {
            // The first belongs to a browser, and the others were true before unpacking.
            ![
                header::SET_COOKIE,
                header::CONTENT_ENCODING,
                header::CONTENT_LENGTH,
                header::TRANSFER_ENCODING,
            ]
            .contains(name)
        });
        let url = hidden(url.as_str().as_bytes());
        let headers = headers
            .map(|(name, value)| (name.as_str().to_owned(), hidden(value.as_bytes())))
            .collect();
        // In a large answer this takes a while, and Flab has other things to do.
        let secrets = self.secrets.clone();
        let look = move || match hide_all(&secrets, &body) {
            Cow::Owned(hidden) => hidden,
            Cow::Borrowed(_) => body,
        };
        let body = tokio::task::spawn_blocking(look).await;
        let body = body
            .map_err(|_| Failed::new(Reason::Network, "Flab couldn’t look through the answer."))?;
        Ok(Got {
            status: parts.status.as_u16(),
            url,
            headers,
            body,
        })
    }

    /// Counted after unpacking, so that a small answer can't become a huge one.
    fn too_large(&self) -> Failed {
        let most = self.largest / 1_000_000;
        let message = format!("The answer is larger than {most} MB.");
        Failed::new(Reason::Large, message)
    }
}

fn no_answer(url: &Url, error: &hyper::Error) -> Failed {
    let message = format!("“{}” didn’t answer: {error}.", server_of(url));
    Failed::new(Reason::Network, message)
}

/// What Flab sends as `host`.
fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

/// Whether this header says exactly what Flab says itself, and says it once.
fn is_given(ask: &Fetch, name: &str, value: &[u8], url: &Url, length: usize) -> bool {
    let given = match name {
        "host" => value.eq_ignore_ascii_case(host_of(url).as_bytes()),
        "content-length" => value == length.to_string().as_bytes(),
        "connection" => value == b"keep-alive" || value == b"close",
        _ => return false,
    };
    let same = |(other, _): &&(String, String)| other.eq_ignore_ascii_case(name);
    given && ask.headers.iter().filter(same).count() == 1
}

fn key(url: &Url) -> (String, String, u16) {
    let host = url.host_str().unwrap_or_default();
    (url.scheme().to_owned(), host.to_owned(), port(url))
}

fn is_reading(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD)
}

fn sends_on(status: StatusCode) -> bool {
    matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308)
}

/// Nothing if it is larger than `most`.
fn unpack(packed: &[u8], most: usize) -> std::io::Result<Option<Vec<u8>>> {
    let mut unpacked = Vec::new();
    let more = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
    MultiGzDecoder::new(packed)
        .take(more)
        .read_to_end(&mut unpacked)?;
    Ok((unpacked.len() <= most).then_some(unpacked))
}
