//! The fake model as a program, for tests that aren't written in Rust: `fake-model <script>`.
//!
//! The script is JSON, such as `[{"tool": ["shell", {"command": "ls"}]}, {"text": "Done"}]`. An
//! answer can have `after_ms`, which is how long the model thinks, and `for`, with a part of the
//! first message of the agent that gets it. The program prints OpenCode's configuration for this
//! model in one line, and ends when stdin closes.

use std::time::Duration;
use std::{env, io};

use flab_fake_model::{FakeModel, Reply};
use serde_json::Value;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let script: Vec<Value> = serde_json::from_str(&env::args().nth(1).ok_or("no script")?)?;
    let reply = |reply: &Value| {
        let answer = match reply["text"].as_str() {
            Some(text) => Reply::Text(text.to_owned()),
            None => Reply::Tool {
                name: reply["tool"][0].as_str().unwrap_or_default().to_owned(),
                arguments: reply["tool"][1].clone(),
            },
        };
        match reply["after_ms"].as_u64() {
            Some(time) => Reply::After(Duration::from_millis(time), Box::new(answer)),
            None => answer,
        }
    };
    let (own, all): (Vec<_>, Vec<_>) = script.iter().partition(|reply| reply["for"].is_string());
    let model = FakeModel::start(all.into_iter().map(reply)).await?;
    let mut agents: Vec<&str> = own
        .iter()
        .filter_map(|reply| reply["for"].as_str())
        .collect();
    agents.sort_unstable();
    agents.dedup();
    for agent in agents {
        let script = own.iter().filter(|reply| reply["for"] == agent);
        model.answer(agent, script.map(|value| reply(value)));
    }
    println!("{}", model.opencode_config());
    tokio::task::spawn_blocking(|| io::copy(&mut io::stdin(), &mut io::sink())).await??;
    Ok(())
}
