//! What starts without the person, as a connection says it: a `flab/automation` for each line. See
//! `docs/decisions/0021-triggers-in-products.md#one-that-lives-elsewhere`.
//!
//! The texts come from strangers. A long one is cut, and no row says more than its line.

use std::collections::BTreeSet;

use flab_factory::repository_address;
use serde_json::{Map, Value, json};

use crate::elsewhere::text;
use crate::tickets::{From, clean};

/// How many of one connection are kept.
pub const MOST: usize = 100;
/// The last starts of one.
const MOST_STARTS: usize = 10;
const MOST_LEFT: usize = 5;
const MOST_REPOSITORIES: usize = 50;
const SHORT: usize = 200;
const TITLE: usize = 500;
const WORD: usize = 100;
const LINE: usize = 300;
const OUTCOMES: &[&str] = &["left", "nothing", "failed", "skipped"];
const WHAT: &[&str] = &["pull_request", "comment", "review", "commit"];
/// What a provider can say of an automation.
const FIELDS: [&str; 13] = [
    "id",
    "title",
    "url",
    "word",
    "when",
    "covers",
    "note",
    "on",
    "next",
    "days",
    "more",
    "repositories",
    "starts",
];

/// One that fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Automation {
    pub id: String,
    /// The fields that are known, without the `id`.
    pub data: Map<String, Value>,
}

impl Automation {
    /// The addresses of the repositories that it names, itself or in its starts.
    pub fn repositories(&self) -> impl Iterator<Item = &str> {
        let all = self.data.get("repository").and_then(Value::as_array);
        all.into_iter().flatten().filter_map(Value::as_str)
    }
}

pub(crate) fn read(value: Value, unknown: &mut BTreeSet<String>) -> Result<Automation, String> {
    let Value::Object(fields) = value else {
        return Err("`automation` should be an object.".to_owned());
    };
    let others = fields
        .keys()
        .filter(|name| !FIELDS.contains(&name.as_str()));
    unknown.extend(others.map(|name| clean(name, false)));
    let mut from = From {
        fields,
        of: String::new(),
    };
    let id = from.exact("id", SHORT)?;
    let mut data = Map::new();
    let title = text(&mut from, "title", TITLE)?;
    let title = title.ok_or("`title` is missing.")?;
    data.insert("title".to_owned(), json!(title));
    for (name, most) in [
        ("word", WORD),
        ("when", LINE),
        ("covers", LINE),
        ("note", LINE),
    ] {
        if let Some(text) = text(&mut from, name, most)? {
            data.insert(name.to_owned(), json!(text));
        }
    }
    if from.fields.get("url").is_some_and(|url| !url.is_null()) {
        data.insert("url".to_owned(), json!(from.address("url")?));
    }
    if let Some(on) = from.take("on") {
        let on = on.as_bool().ok_or("`on` should be true or false.")?;
        data.insert("on".to_owned(), json!(on));
    }
    if let Some(next) = from.time("next")? {
        data.insert("next".to_owned(), next);
    }
    for name in ["days", "more"] {
        if let Some(number) = from.take(name) {
            let number = number.as_u64();
            let number = number.ok_or_else(|| format!("`{name}` should be a whole number."))?;
            data.insert(name.to_owned(), json!(number));
        }
    }
    let mut repositories = Vec::new();
    if let Some(all) = from.take("repositories") {
        let Value::Array(all) = all else {
            return Err("`repositories` should be a list.".to_owned());
        };
        // Only an address that says its host.
        let addresses = all.iter().filter_map(Value::as_str);
        let addresses = addresses.filter_map(repository_address);
        repositories.extend(addresses.take(MOST_REPOSITORIES));
    }
    let mut starts = Vec::new();
    if let Some(all) = from.take("starts") {
        let Value::Array(all) = all else {
            return Err("`starts` should be a list.".to_owned());
        };
        for value in all.into_iter().take(MOST_STARTS) {
            starts.push(start(value)?);
        }
    }
    for one in &starts {
        if let Some(address) = one.get("repository").and_then(Value::as_str)
            && !repositories
                .iter()
                .any(|it| it.eq_ignore_ascii_case(address))
            && repositories.len() < MOST_REPOSITORIES
        {
            repositories.push(address.to_owned());
        }
    }
    if !repositories.is_empty() {
        data.insert("repository".to_owned(), json!(repositories));
    }
    data.insert("starts".to_owned(), Value::Array(starts));
    Ok(Automation { id, data })
}

fn start(value: Value) -> Result<Value, String> {
    let Value::Object(fields) = value else {
        return Err("Each of `starts` should be an object.".to_owned());
    };
    let mut from = From {
        fields,
        of: "starts.".to_owned(),
    };
    let mut start = Map::new();
    let at = from.time("at")?.ok_or("`starts.at` is missing.")?;
    start.insert("at".to_owned(), at);
    if from.fields.get("outcome").is_some_and(|it| !it.is_null()) {
        start.insert(
            "outcome".to_owned(),
            json!(from.need_word("outcome", OUTCOMES)?),
        );
    }
    for (name, most) in [("word", WORD), ("why", TITLE)] {
        if let Some(text) = text(&mut from, name, most)? {
            start.insert(name.to_owned(), json!(text));
        }
    }
    let address = from.take("repository");
    if let Some(address) = address.as_ref().and_then(Value::as_str)
        && let Some(address) = repository_address(address)
    {
        start.insert("repository".to_owned(), json!(address));
    }
    if from.fields.get("url").is_some_and(|url| !url.is_null()) {
        start.insert("url".to_owned(), json!(from.address("url")?));
    }
    if let Some(all) = from.take("left") {
        let Value::Array(all) = all else {
            return Err("`starts.left` should be a list.".to_owned());
        };
        let left = all.into_iter().take(MOST_LEFT).map(|value| {
            let Value::Object(fields) = value else {
                return Err("Each of `starts.left` should be an object.".to_owned());
            };
            let mut from = From {
                fields,
                of: "starts.left.".to_owned(),
            };
            let mut left = Map::new();
            if from.fields.get("url").is_some_and(|url| !url.is_null()) {
                left.insert("url".to_owned(), json!(from.address("url")?));
            }
            if from.fields.get("what").is_some_and(|it| !it.is_null()) {
                left.insert("what".to_owned(), json!(from.need_word("what", WHAT)?));
            }
            Ok(Value::Object(left))
        });
        let left = left.collect::<Result<Vec<_>, String>>()?;
        start.insert("left".to_owned(), Value::Array(left));
    }
    Ok(Value::Object(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_address_with_its_host_is_a_repository() {
        let line = json!({
            "id": "a", "title": "Fix CI", "repositories": ["acme/shop", "github.com/acme/web"],
            "starts": [{"at": "2026-12-24T09:30:00Z", "repository": "https://github.com/acme/api.git"}],
        });
        let read = read(line, &mut BTreeSet::new()).unwrap();
        let named: Vec<_> = read.repositories().collect();
        assert_eq!(named, ["github.com/acme/web", "github.com/acme/api"]);
    }

    #[test]
    fn a_start_has_a_time_and_a_known_outcome() {
        let without = json!({"id": "a", "title": "t", "starts": [{}]});
        assert!(read(without, &mut BTreeSet::new()).is_err());
        let odd = json!({"id": "a", "title": "t",
            "starts": [{"at": "2026-12-24T09:30:00Z", "outcome": "success"}]});
        assert!(read(odd, &mut BTreeSet::new()).is_err());
    }
}
