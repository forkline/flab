//! What every command prints with.

use std::io::{self, Write};

use serde::Serialize;

pub fn print_json(value: &impl Serialize) -> anyhow::Result<()> {
    Ok(writeln!(
        io::stdout(),
        "{}",
        serde_json::to_string_pretty(value)?
    )?)
}

pub fn print(text: &str) -> anyhow::Result<()> {
    // Titles and messages can come from anywhere, and must not control the terminal.
    let text = text.replace(|c: char| c.is_control() && c != '\n', " ");
    Ok(write!(io::stdout(), "{text}")?)
}
