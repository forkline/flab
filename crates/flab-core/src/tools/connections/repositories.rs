//! The repositories that Flab knows, for the list at the top of the page: those that products and
//! work items name, and those that connections have shown. See
//! `docs/decisions/0103-a-repository-is-an-address.md`.
//!
//! Asking for them asks no connection. What one showed is kept in the data folder, because its
//! answer is forgotten soon after nobody looks.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use flab_factory::repository_address;
use flab_runner::asker::Asker;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Can, Tools, lock, no_tool};
use crate::error::at;
use crate::places::of_page;
use crate::tickets::Printed;
use crate::{Error, Result};

const FILE: &str = "repositories.json";
/// So long one is kept after a connection showed it the last time.
const KEPT: i64 = 30 * 24 * 60 * 60;
/// So many of one connection.
const MOST: usize = 2_000;
const DAY: i64 = 24 * 60 * 60;

/// One repository that Flab knows.
#[derive(Debug, PartialEq, Serialize)]
pub struct Repository {
    pub repository: String,
    /// The products that name it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub products: Vec<String>,
    /// The titles of the connections that have shown something of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<String>,
}

/// Of each connection, its repositories by their address in small letters.
type Seen = BTreeMap<String, BTreeMap<String, SeenAt>>;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct SeenAt {
    address: String,
    /// Seconds since 1970.
    at: i64,
}

/// The repositories of what a connection answered.
fn in_answer(printed: &Printed) -> BTreeSet<String> {
    let tickets = printed.tickets.iter().filter_map(|ticket| {
        let container = ticket.data.get("container").and_then(Value::as_str)?;
        of_page(&ticket.url, Some(container))
    });
    let automations = printed
        .automations
        .iter()
        .flat_map(crate::automations::Automation::repositories)
        .map(str::to_owned);
    let agents = printed.agents.iter().filter_map(|agent| {
        let all = agent.data.get("repository")?.as_array()?;
        all.first()?.as_str().and_then(repository_address)
    });
    tickets.chain(agents).chain(automations).collect()
}

impl Tools {
    fn seen_file(&self) -> PathBuf {
        self.shared.core.data().join(FILE)
    }

    /// A file that can't be read only costs what is in it.
    fn seen(&self) -> Seen {
        let json = fs::read(self.seen_file()).ok();
        json.and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default()
    }

    /// Keeps what a connection showed. The file is only written if it says something new, or once
    /// a day.
    pub(super) fn remember_repositories(&self, connection: &str, printed: &Printed) -> Result<()> {
        let shown = in_answer(printed);
        let _one = lock(&self.shared.connections.remembering);
        let mut all = self.seen();
        let now = Timestamp::now().as_second();
        let mine = all.entry(connection.to_owned()).or_default();
        let mut is_new = false;
        for address in shown {
            let key = address.to_ascii_lowercase();
            let old = mine.get(&key).is_none_or(|one| now - one.at > DAY);
            if old {
                is_new = true;
                mine.insert(key, SeenAt { address, at: now });
            }
        }
        if !is_new {
            return Ok(());
        }
        mine.retain(|_, one| now - one.at <= KEPT);
        while mine.len() > MOST {
            let oldest = mine.iter().min_by_key(|(_, one)| one.at);
            let Some(key) = oldest.map(|(key, _)| key.clone()) else {
                break;
            };
            mine.remove(&key);
        }
        all.retain(|_, of| of.values().any(|one| now - one.at <= KEPT));
        let file = self.seen_file();
        let folder = file.parent().expect("it is in a folder");
        let new = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
        serde_json::to_writer(&new, &all).map_err(|error| Error::Failed(error.to_string()))?;
        new.persist(&file).map_err(|error| at(&file)(error.error))?;
        Ok(())
    }

    /// In order of their addresses. Asks no connection. A tool sees repositories only in what it
    /// may read, so it doesn't get this list.
    pub fn repositories(&self, by: &Asker) -> Result<Vec<Repository>> {
        no_tool(by)?;
        let places = self.shared.core.places()?;
        let mut found: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
        let mut add = |address: &str, from: Option<&str>| {
            let key = address.to_ascii_lowercase();
            let one = found
                .entry(key)
                .or_insert_with(|| (address.to_owned(), BTreeSet::new()));
            one.1.extend(from.map(str::to_owned));
        };
        // A product writes it first, as a person did.
        for address in places.all() {
            add(address, None);
        }
        let works = self.shared.core.index()?.plain_works()?;
        for work in &works {
            for address in places.of_work(work) {
                add(&address, None);
            }
        }
        let seen = self.seen();
        let now = Timestamp::now().as_second();
        // One that was removed, or that may not be asked any more, says nothing.
        for one in self.known_connections()?.0 {
            let Can::Run(_) = one.state else {
                continue;
            };
            let shown = seen.get(&one.name).into_iter().flatten();
            for (_, shown) in shown.filter(|(_, shown)| now - shown.at <= KEPT) {
                add(&shown.address, Some(&one.title));
            }
        }
        let all = found
            .into_values()
            .map(|(repository, connections)| Repository {
                products: places.products_of(&repository),
                repository,
                connections: connections.into_iter().collect(),
            });
        Ok(all.collect())
    }
}
