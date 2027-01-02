//! What must not be in a recording, which is in the repository for everybody.

use std::fs;

use crate::sanitize::{IDS, date_in, uuid_in};

/// Beginnings of paths of a person's or a test's folders, and of keys.
const WORDS: [&str; 9] = [
    "/home/",
    "/Users/",
    "/root/",
    "/tmp/",
    "/var/folders/",
    "/run/user/",
    "sk-ant",
    "Bearer ",
    "-----BEGIN",
];
/// Names of users that are also ordinary words.
const COMMON: [&str; 6] = ["root", "runner", "user", "test", "admin", "build"];

pub fn found(text: &str) -> impl Iterator<Item = String> {
    // The folder of the test has a home of its own, and a place for what is temporary.
    let outside = text
        .replace("{dir}/home/", "{dir}/")
        .replace("{dir}/tmp/", "{dir}/");
    let mut found: Vec<String> = WORDS
        .iter()
        .filter(|word| outside.contains(*word))
        .map(|word| format!("it has {word:?}"))
        .collect();
    let is_part = |c: char| c.is_ascii_alphanumeric() || "_-.@".contains(c);
    let user = std::env::var("USER").unwrap_or_default();
    let host = fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    for word in text.split(|c| !is_part(c)) {
        let word = word.trim_matches('.');
        let is_name = |name: &str| {
            let name = name.trim();
            name.len() >= 3 && !COMMON.contains(&name) && word.eq_ignore_ascii_case(name)
        };
        if is_name(&user) || is_name(&host) {
            found.push("it names this user or computer".to_owned());
        }
        let address = word.split_once('@').is_some_and(|(before, after)| {
            !before.is_empty() && after.contains('.') && after != "example.com"
        });
        if address {
            found.push(format!("it has an address such as {word:?}"));
        }
        let made_up = word.contains("00000000-0000-4000-8000-");
        if uuid_in(word).is_some() && !made_up {
            found.push(format!("it has an id: {word}"));
        }
        // Long, of letters and several digits: a name of a field has one or two.
        let id = IDS.iter().find_map(|prefix| word.strip_prefix(prefix));
        let (part, least) = id.map_or((word, 24), |rest| (rest, 12));
        let digits = part.chars().filter(char::is_ascii_digit).count();
        let mixed = digits >= 4 && part.chars().any(|c| c.is_ascii_alphabetic());
        let plain = part.chars().all(|c| c.is_ascii_alphanumeric());
        if part.len() >= least && mixed && plain {
            found.push(format!("it has what can be a key or an id: {word}"));
        }
    }
    let mut rest = text;
    while let Some(at) = date_in(rest) {
        let date = &rest[at..at + 10];
        if date != "2026-12-24" {
            found.push(format!("it has a date: {date}"));
        }
        rest = &rest[at + 10..];
    }
    found.sort();
    found.dedup();
    found.into_iter()
}

#[test]
fn what_is_private_is_found() {
    for text in [
        "in /home/ana/shop",
        "ana@shop.org",
        "id 3f2b8c1e-9a4d-4c7b-8f11-0a1b2c3d4e5f",
        "ses_01J9ZQ8M4K2X7V5B3N6C1D0F",
        "x0123456789abcdefghijklmnop",
        "on 2027-01-02",
    ] {
        assert!(found(text).next().is_some(), "{text}");
    }
    let fine = "ses_1 msg_2 00000000-0000-4000-8000-000000000003 2026-12-24T10:00:00Z {dir}/files";
    assert_eq!(found(fine).collect::<Vec<_>>(), Vec::<String>::new());
}
