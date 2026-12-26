//! A model with scripted answers, for tests. See `docs/stack.md`, section "Testing without a
//! model".
//!
//! It speaks the streaming part of OpenAI's chat completions API, which most engines can use.

use std::collections::VecDeque;
use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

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
        });
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let app = Router::new()
            .route("/v1/chat/completions", post(complete))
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

impl Drop for FakeModel {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn complete(State(shared): State<Arc<Shared>>, Json(request): Json<Value>) -> Response {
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
    } else {
        Some(Reply::Text("title".into()))
    };
    while let Some(Reply::After(time, next)) = reply {
        tokio::time::sleep(time).await;
        reply = Some(*next);
    }
    match reply {
        Some(reply) => {
            let events = [(header::CONTENT_TYPE, "text/event-stream")];
            (events, stream(&reply)).into_response()
        }
        // A client error, so that engines don't try again.
        None => {
            let error = json!({"error": {"message": "the fake model's script is over"}});
            (StatusCode::BAD_REQUEST, Json(error)).into_response()
        }
    }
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
        Reply::Text(text) => {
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
