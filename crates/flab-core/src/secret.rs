//! Making, comparing and proving secrets.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

use crate::{Result, random};

/// 64 characters that nobody can guess.
pub fn new() -> Result<String> {
    Ok(hex(&random::<32>()?))
}

/// What only someone who knows the secret can make of these words, and what doesn't give it away.
/// None of the words may hold a line break. The page does the same in `ui/shell/public/here.js`.
pub fn sign(secret: &str, words: &[&str]) -> String {
    let mut key = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any length will do");
    key.update(words.join("\n").as_bytes());
    hex(&key.finalize().into_bytes())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Compares secrets without telling by the time it takes how much was right.
pub fn same(given: &str, secret: &str) -> bool {
    let pairs = given.bytes().zip(secret.bytes());
    given.len() == secret.len() && pairs.fold(0, |differences, (a, b)| differences | (a ^ b)) == 0
}
