//! Answers that were written down, instead of a network and of programs. `flab check` runs an
//! extension against them, so that its author can test it.

use url::Url;

use crate::contract::{Failed, Got, Ran, Run};

/// Gives the answer to a question. Every rule about servers, headers and tokens is checked before.
pub trait Recorded: Send + Sync + std::fmt::Debug {
    fn fetch(&self, method: &str, url: &Url, body: &[u8]) -> Result<Got, Failed>;

    fn run(&self, run: &Run) -> Result<Ran, Failed>;
}
