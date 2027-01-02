//! A model with scripted answers, for tests. See `docs/stack.md`, section "Testing without a
//! model".
//!
//! It speaks the streaming part of OpenAI's chat completions API, which most engines can use, and
//! of Anthropic's messages API, which Claude Code uses.

use std::collections::VecDeque;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::stream::{self, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// The longest that an answer is held back, so that no test waits for ever.
const HELD: Duration = Duration::from_secs(60);

/// What the model says when it is asked for its next answer.
#[derive(Debug, Clone)]
pub enum Reply {
    Text(String),
    /// A tool call. The engine runs it and asks again with the result.
    Tool {
        name: String,
        arguments: Value,
    },
    /// The same after a while, like a model that thinks.
    After(Duration, Box<Reply>),
    /// A text whose first word comes at once, and the rest when the gate is opened.
    Held(String, Gate),
    /// A request that the model refuses, with these words.
    Refuse(String),
    /// A request that runs into a limit, which counts until this time in seconds. An engine hears
    /// of it in both ways: `retry-after` as from OpenAI, and the headers of a subscription as from
    /// Anthropic.
    Limit(u64),
}

/// How long `retry-after` says to wait, in seconds, whatever the limit of a subscription says.
pub const RETRY_AFTER: u64 = 7200;

/// The answer of a limit that is reached, with the headers that name it.
fn limited(reset: u64, body: Value) -> Response {
    let reset = reset.to_string();
    let retry = RETRY_AFTER.to_string();
    let headers = [
        ("retry-after", retry.as_str()),
        ("anthropic-ratelimit-unified-status", "rejected"),
        ("anthropic-ratelimit-unified-reset", &reset),
        (
            "anthropic-ratelimit-unified-representative-claim",
            "five_hour",
        ),
        ("anthropic-ratelimit-unified-5h-status", "rejected"),
        ("anthropic-ratelimit-unified-5h-reset", &reset),
        ("anthropic-ratelimit-unified-5h-utilization", "1"),
    ];
    let mut response = (StatusCode::TOO_MANY_REQUESTS, Json(body)).into_response();
    for (name, value) in headers {
        let value = value.parse().expect("it is a header's value");
        response.headers_mut().insert(name, value);
    }
    response
}

/// Holds the rest of an answer back until a test lets it go.
#[derive(Debug, Clone, Default)]
pub struct Gate(Arc<watch::Sender<bool>>);

impl Gate {
    pub fn open(&self) {
        self.0.send_replace(true);
    }

    async fn opened(self) {
        let mut open = self.0.subscribe();
        let _ = tokio::time::timeout(HELD, open.wait_for(|open| *open)).await;
    }
}

/// A running server. Dropping it stops the server.
pub struct FakeModel {
    address: SocketAddr,
    shared: Arc<Shared>,
    server: JoinHandle<()>,
}

struct Shared {
    script: Mutex<VecDeque<Reply>>,
    /// Scripts of their own for some agents, with the text that their first message has.
    own: Mutex<Vec<(String, VecDeque<Reply>)>>,
    requests: Mutex<Vec<Value>>,
    /// For the ids of tool calls, which Claude Code tells apart by them.
    calls: AtomicUsize,
}

impl FakeModel {
    /// Starts a server on a free local port that gives these answers in order.
    ///
    /// Engines also make small requests of their own, such as asking for a title. Those come
    /// without tools, get a fixed answer and don't use up the script.
    pub async fn start(script: impl IntoIterator<Item = Reply>) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            script: Mutex::new(script.into_iter().collect()),
            own: Mutex::default(),
            requests: Mutex::default(),
            calls: AtomicUsize::new(0),
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let app = Router::new()
            .route("/v1/chat/completions", post(complete))
            .route("/v1/messages", post(message))
            .route("/v1/messages/count_tokens", post(count_tokens))
            // Claude Code asks this once, to see whether it can reach its model.
            .route("/api/hello", get(|| async {}))
            .with_state(shared.clone());
        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("serving never fails");
        });
        Ok(Self {
            address,
            shared,
            server,
        })
    }

    /// Adds an answer to the end of the script.
    pub fn push(&self, reply: Reply) {
        self.shared.script.lock().unwrap().push_back(reply);
    }

    /// Gives these answers, in order, to an agent whose first message contains this text. Without
    /// that, agents that work at the same time take each other's answers.
    pub fn answer(&self, agent: &str, script: impl IntoIterator<Item = Reply>) {
        let script = script.into_iter().collect();
        self.shared.own.lock().unwrap().push((agent.into(), script));
    }

    /// The requests that took an answer from a script, in order.
    pub fn requests(&self) -> Vec<Value> {
        self.shared.requests.lock().unwrap().clone()
    }

    /// The address that makes this available in Claude Code, as `ANTHROPIC_BASE_URL`.
    pub fn anthropic_url(&self) -> String {
        format!("http://{}", self.address)
    }

    /// Configuration that makes this available in OpenCode as the model `mock/m`.
    pub fn opencode_config(&self) -> Value {
        json!({"provider": {"mock": {
            "npm": "@ai-sdk/openai-compatible",
            "options": {"baseURL": format!("http://{}/v1", self.address), "apiKey": "x"},
            "models": {"m": {
                "name": "m",
                "tool_call": true,
                "limit": {"context": 100_000, "output": 4_000},
            }},
        }}})
    }
}

/// Variables with which a program in a test stays on this computer: each proxy is a port that only
/// the system could open, so nothing listens on it, and only this computer is reached without one.
pub const OFFLINE: [(&str, &str); 8] = {
    const NOWHERE: &str = "http://127.0.0.1:1";
    const HERE: &str = "127.0.0.1,localhost";
    [
        ("HTTP_PROXY", NOWHERE),
        ("http_proxy", NOWHERE),
        ("HTTPS_PROXY", NOWHERE),
        ("https_proxy", NOWHERE),
        ("ALL_PROXY", NOWHERE),
        ("all_proxy", NOWHERE),
        ("NO_PROXY", HERE),
        ("no_proxy", HERE),
    ]
};

/// What a test does that needs an engine which isn't installed: it is skipped on a person's
/// computer, and fails where `FLAB_REQUIRE_HARNESSES=1` says that the engine has to be there.
///
/// # Panics
///
/// With `FLAB_REQUIRE_HARNESSES=1`.
pub fn not_installed(engine: &str) {
    assert!(
        !engines_are_required(),
        "{engine} isn't installed, and FLAB_REQUIRE_HARNESSES=1 asks for it"
    );
    eprintln!("SKIPPED: {engine} is not installed");
}

/// Whether `FLAB_REQUIRE_HARNESSES=1` is set.
pub fn engines_are_required() -> bool {
    std::env::var_os("FLAB_REQUIRE_HARNESSES").is_some_and(|value| value == "1")
}

impl Drop for FakeModel {
    fn drop(&mut self) {
        self.server.abort();
    }
}

/// The next answer for whoever asks, or nothing if the script is over. A request without tools is
/// one of the engine's own.
async fn next_reply(shared: &Shared, request: Value) -> Option<Reply> {
    let has_tools = request["tools"]
        .as_array()
        .is_some_and(|tools| !tools.is_empty());
    let mut reply = if has_tools {
        let first = first_message(&request);
        shared.requests.lock().unwrap().push(request);
        let mut own = shared.own.lock().unwrap();
        match own.iter_mut().find(|(agent, _)| first.contains(agent)) {
            Some((_, script)) => script.pop_front(),
            None => shared.script.lock().unwrap().pop_front(),
        }
    } else if request["output_config"]["format"]["schema"]["properties"]["title"].is_object() {
        // Claude Code takes a title only in the form that it asks for.
        Some(Reply::Text(r#"{"title": "title"}"#.into()))
    } else {
        Some(Reply::Text("title".into()))
    };
    while let Some(Reply::After(time, next)) = reply {
        tokio::time::sleep(time).await;
        reply = Some(*next);
    }
    reply
}

/// A client error, so that engines don't try again.
const OVER: &str = "the fake model's script is over";

/// Sends the events of an answer. Of a held one, only `at_once` of them go out before its gate opens.
fn events(reply: Reply, mut stream: String, at_once: usize) -> Response {
    let body = match reply {
        Reply::Held(_, gate) => {
            let ends = stream.match_indices("\n\n").nth(at_once - 1);
            let rest = stream.split_off(ends.map_or(stream.len(), |(at, end)| at + end.len()));
            let rest = stream::once(async move {
                gate.opened().await;
                rest
            });
            let parts = stream::iter([stream]).chain(rest);
            Body::from_stream(parts.map(Ok::<_, io::Error>))
        }
        _ => Body::from(stream),
    };
    ([(header::CONTENT_TYPE, "text/event-stream")], body).into_response()
}

async fn complete(State(shared): State<Arc<Shared>>, Json(request): Json<Value>) -> Response {
    match next_reply(&shared, request).await {
        Some(Reply::Refuse(words)) => {
            let error = json!({"error": {"message": words, "type": "invalid_request_error"}});
            (StatusCode::BAD_REQUEST, Json(error)).into_response()
        }
        Some(Reply::Limit(reset)) => {
            // A quota that is used up, in OpenAI's words. A rate alone is tried again.
            let code = "insufficient_quota";
            let error = json!({"message": "the limit is reached", "type": code, "code": code});
            limited(reset, json!({"error": error}))
        }
        Some(reply) => {
            let all = stream(&reply);
            events(reply, all, 1)
        }
        None => {
            let error = json!({"error": {"message": OVER}});
            (StatusCode::BAD_REQUEST, Json(error)).into_response()
        }
    }
}

async fn message(State(shared): State<Arc<Shared>>, Json(request): Json<Value>) -> Response {
    let model = request["model"].clone();
    match next_reply(&shared, request).await {
        Some(Reply::Refuse(words)) => {
            let error = json!({"type": "invalid_request_error", "message": words});
            let body = json!({"type": "error", "error": error});
            (StatusCode::BAD_REQUEST, Json(body)).into_response()
        }
        Some(Reply::Limit(reset)) => {
            let error = json!({"type": "rate_limit_error", "message": "the limit is reached"});
            limited(reset, json!({"type": "error", "error": error}))
        }
        Some(reply) => {
            let call = shared.calls.fetch_add(1, Ordering::SeqCst) + 1;
            let all = message_stream(&reply, &model, call);
            // The start of the message and of its block come before the first word.
            events(reply, all, 3)
        }
        None => {
            let error = json!({"type": "invalid_request_error", "message": OVER});
            let body = json!({"type": "error", "error": error});
            (StatusCode::BAD_REQUEST, Json(body)).into_response()
        }
    }
}

async fn count_tokens() -> Json<Value> {
    Json(json!({"input_tokens": 10}))
}

/// What the agent was asked first. The content is a text or a list of parts.
fn first_message(request: &Value) -> String {
    let messages = request["messages"].as_array();
    let first = messages.and_then(|all| all.iter().find(|message| message["role"] == "user"));
    first.map_or_else(String::new, |first| match &first["content"] {
        Value::String(text) => text.clone(),
        parts => parts.to_string(),
    })
}

/// The answer as server-sent events, with text in one piece per word.
fn stream(reply: &Reply) -> String {
    let (deltas, finish_reason) = match reply {
        Reply::Text(text) | Reply::Held(text, _) => {
            let words = text.split_inclusive(' ');
            let deltas = words.map(|word| json!({"role": "assistant", "content": word}));
            (deltas.collect(), "stop")
        }
        Reply::Tool { name, arguments } => {
            let call = json!({
                "index": 0,
                "id": "call_1",
                "type": "function",
                "function": {"name": name, "arguments": arguments.to_string()},
            });
            let delta = json!({"role": "assistant", "tool_calls": [call]});
            (vec![delta], "tool_calls")
        }
        Reply::After(_, next) => return stream(next),
        Reply::Refuse(_) | Reply::Limit(_) => unreachable!("it is answered as an error"),
    };
    let mut chunks: Vec<Value> = deltas
        .into_iter()
        .map(|delta| chunk(json!([{"index": 0, "delta": delta, "finish_reason": null}])))
        .collect();
    chunks.push(chunk(
        json!([{"index": 0, "delta": {}, "finish_reason": finish_reason}]),
    ));
    let mut usage = chunk(json!([]));
    usage["usage"] = json!({"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15});
    chunks.push(usage);

    let events = chunks.iter().map(|chunk| format!("data: {chunk}\n\n"));
    events.chain(["data: [DONE]\n\n".into()]).collect()
}

/// The answer of the messages API as server-sent events. `call` makes the id of a tool call.
fn message_stream(reply: &Reply, model: &Value, call: usize) -> String {
    let (block, deltas, stop_reason): (Value, Vec<Value>, _) = match reply {
        Reply::Text(text) | Reply::Held(text, _) => {
            let words = text.split_inclusive(' ');
            let deltas = words.map(|word| json!({"type": "text_delta", "text": word}));
            let block = json!({"type": "text", "text": ""});
            (block, deltas.collect(), "end_turn")
        }
        Reply::Tool { name, arguments } => {
            let id = format!("toolu_{call}");
            let block = json!({"type": "tool_use", "id": id, "name": name, "input": {}});
            let input = arguments.to_string();
            let delta = json!({"type": "input_json_delta", "partial_json": input});
            (block, vec![delta], "tool_use")
        }
        Reply::After(_, next) => return message_stream(next, model, call),
        Reply::Refuse(_) | Reply::Limit(_) => unreachable!("it is answered as an error"),
    };
    let message = json!({
        "id": format!("msg_{call}"), "type": "message", "role": "assistant", "model": model,
        "content": [], "stop_reason": null, "stop_sequence": null,
        "usage": {"input_tokens": 10, "output_tokens": 1},
    });
    let mut all = vec![
        json!({"type": "message_start", "message": message}),
        json!({"type": "content_block_start", "index": 0, "content_block": block}),
    ];
    let deltas = deltas.into_iter();
    all.extend(
        deltas.map(|delta| json!({"type": "content_block_delta", "index": 0, "delta": delta})),
    );
    all.push(json!({"type": "content_block_stop", "index": 0}));
    all.push(json!({
        "type": "message_delta",
        "delta": {"stop_reason": stop_reason, "stop_sequence": null},
        "usage": {"output_tokens": 5},
    }));
    all.push(json!({"type": "message_stop"}));
    let lines = all.iter().map(|event| {
        let kind = event["type"].as_str().unwrap_or_default();
        format!("event: {kind}\ndata: {event}\n\n")
    });
    lines.collect()
}

fn chunk(choices: Value) -> Value {
    json!({
        "id": "chatcmpl-1",
        "object": "chat.completion.chunk",
        "created": 1,
        "model": "m",
        "choices": choices,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_streamed_word_by_word_and_ends_with_usage() {
        let stream = stream(&Reply::Text("all done".into()));
        let events: Vec<&str> = stream.trim_end().split("\n\n").collect();
        assert_eq!(events.len(), 5);
        assert!(events[1].contains(r#""content":"done""#));
        assert!(events[3].contains(r#""total_tokens":15"#));
        assert_eq!(events[4], "data: [DONE]");
    }

    /// The data of each event of a stream of the messages API.
    fn data(stream: &str) -> Vec<Value> {
        let events = stream.trim_end().split("\n\n");
        let events = events.map(|event| {
            let (name, data) = event.split_once("\ndata: ").unwrap();
            let data: Value = serde_json::from_str(data).unwrap();
            assert_eq!(name.strip_prefix("event: "), data["type"].as_str());
            data
        });
        events.collect()
    }

    #[test]
    fn a_message_has_its_text_word_by_word_and_ends_with_why() {
        let reply = Reply::Text("all done".into());
        let events = data(&message_stream(&reply, &json!("m"), 1));
        let kinds: Vec<_> = events.iter().map(|one| one["type"].as_str()).collect();
        assert_eq!(
            kinds,
            [
                "message_start",
                "content_block_start",
                "content_block_delta",
                "content_block_delta",
                "content_block_stop",
                "message_delta",
                "message_stop",
            ]
            .map(Some)
        );
        assert_eq!(events[0]["message"]["model"], "m");
        assert_eq!(events[3]["delta"]["text"], "done");
        assert_eq!(events[5]["delta"]["stop_reason"], "end_turn");
        assert_eq!(events[5]["usage"]["output_tokens"], 5);
    }

    #[test]
    fn a_message_with_a_tool_call_has_an_id_of_its_own() {
        let reply = Reply::Tool {
            name: "Bash".into(),
            arguments: json!({"command": "ls"}),
        };
        let after = Reply::After(Duration::ZERO, Box::new(reply));
        let events = data(&message_stream(&after, &json!("m"), 7));
        assert_eq!(events[1]["content_block"]["id"], "toolu_7");
        assert_eq!(events[1]["content_block"]["name"], "Bash");
        assert_eq!(events[2]["delta"]["partial_json"], r#"{"command":"ls"}"#);
        assert_eq!(events[4]["delta"]["stop_reason"], "tool_use");
    }

    /// Posts to a server and returns the status and the body.
    async fn post_to(model: &FakeModel, path: &str, request: &Value) -> (u16, String) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let body = request.to_string();
        let mut connection = tokio::net::TcpStream::connect(model.address).await.unwrap();
        let head = format!(
            "POST {path} HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\
             content-type: application/json\r\ncontent-length: {}\r\n\r\n",
            body.len()
        );
        connection
            .write_all(format!("{head}{body}").as_bytes())
            .await
            .unwrap();
        let mut answer = String::new();
        connection.read_to_string(&mut answer).await.unwrap();
        (answer[9..12].parse().unwrap(), answer)
    }

    #[tokio::test]
    async fn messages_follow_the_same_script_as_completions() {
        let model = FakeModel::start([Reply::Text("first".into())])
            .await
            .unwrap();
        model.answer("WRITER", [Reply::Text("written".into())]);
        let ask = |first: &str| {
            let messages = json!([{"role": "user", "content": [{"type": "text", "text": first}]}]);
            json!({"model": "m", "tools": [{"name": "Bash"}], "messages": messages})
        };
        let (_, answer) = post_to(&model, "/v1/messages", &ask("WRITER: write")).await;
        assert!(answer.contains("written"), "{answer}");
        let title = json!({"model": "m", "messages": []});
        let (_, answer) = post_to(&model, "/v1/messages?beta=true", &title).await;
        assert!(answer.contains("title"), "{answer}");
        let (_, answer) = post_to(&model, "/v1/messages", &ask("Do it")).await;
        assert!(answer.contains("first"), "{answer}");
        let (status, answer) = post_to(&model, "/v1/messages", &ask("Again")).await;
        assert_eq!(status, 400, "{answer}");
        assert!(answer.contains(OVER), "{answer}");
        assert_eq!(model.requests().len(), 3);
        let (status, answer) = post_to(&model, "/v1/messages/count_tokens", &ask("x")).await;
        assert_eq!(status, 200, "{answer}");
    }

    #[test]
    fn the_first_message_is_found_in_both_shapes() {
        for content in [json!("Do it"), json!([{"type": "text", "text": "Do it"}])] {
            let messages = json!([
                {"role": "system", "content": "Rules"},
                {"role": "user", "content": content},
                {"role": "user", "content": "More"},
            ]);
            let first = first_message(&json!({"messages": messages}));
            assert!(first.contains("Do it") && !first.contains("More"));
        }
    }
}
