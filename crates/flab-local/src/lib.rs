//! How the programs of Flab on one computer find each other, through Flab's data folder: which ports
//! Flab is served on, and the one desktop app that shows it.
//!
//! It is small, because `flab-app` has it too, and that is only a window. See
//! `docs/decisions/0108-the-desktop-app.md`.

pub mod app;
pub mod serving;

/// Whether this can be the id of a conversation, a run or a work item. Ids come from files that an
/// engine can write to and from other programs, so they are checked before they are part of a path or
/// an address.
pub fn is_id(id: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
    (1..=64).contains(&id.len()) && id.bytes().all(allowed)
}
