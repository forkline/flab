//! Everything that starts without the person, in one list: their own end of the day, what
//! connections read elsewhere, and the lines that products declare. Flab starts, pauses and changes
//! none of them here. See `docs/decisions/0021-triggers-in-products.md`.

use flab_factory::repository_address;
use flab_runner::asker::{Asker, Who};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::connections::{AUTOMATION, no_tool};
use super::{Tools, lock};
use crate::end_of_day::{Own, OwnDay, OwnPlace};
use crate::{Core, Result};

/// So many starts of the person's own are shown.
const OWN_STARTS: usize = 5;
/// So many declared ones of all products together.
const MOST_DECLARED: usize = 100;
const KIND: &str = "flab/automation";
const OWN: &str = "yours";
const DECLARED: &str = "declared";
const END_OF_DAY: &str = "eod";

/// The automations of every source, and how each source is.
#[derive(Clone, Debug, Serialize)]
pub struct Automations {
    /// Another text whenever anything of this is different.
    pub stamp: String,
    /// Each with its `automations`. A connection says besides how it is.
    pub sources: Vec<Value>,
}

impl Tools {
    /// What starts without the person. This is what makes Flab ask the connections that say it, so
    /// it happens only while somebody looks. `again` asks also those that were asked a while ago.
    pub async fn look_at_automations(&self, again: bool, by: &Asker) -> Result<Automations> {
        no_tool(by)?;
        let connections = self.asked_until_heard_of(AUTOMATION, again).await?;
        let own = own_source(self.core(), by).await;
        let declared = self
            .blocking("", |tools, _| declared_source(tools.core()))
            .await?;
        let mut sources = Vec::new();
        sources.extend(own);
        {
            let state = lock(&self.shared.connections.state);
            for about in connections {
                let mut source = json!(about);
                let held = state.automations.get(&about.name);
                let rows = held.into_iter().flat_map(|held| &held.printed.automations);
                let rows: Vec<_> = rows
                    .map(|one| row(&about.name, &one.id, one.data.clone()))
                    .collect();
                source["from"] = json!("connection");
                source["ref"] = reference(&about.name, &about.name);
                source["automations"] = json!(rows);
                sources.push(source);
            }
        }
        sources.extend(declared);
        let stamp = super::connections::stamp_of(&sources)?;
        Ok(Automations { stamp, sources })
    }
}

fn reference(connection: &str, id: &str) -> Value {
    json!({"connection": connection, "kind": KIND, "id": id})
}

fn row(source: &str, id: &str, mut data: Map<String, Value>) -> Value {
    data.insert("ref".to_owned(), reference(source, id));
    data.insert("id".to_owned(), json!(id));
    Value::Object(data)
}

fn source(from: &str, title: &str, rows: Vec<Value>) -> Value {
    json!({
        "ref": reference(from, from),
        "name": from,
        "from": from,
        "title": title,
        "automations": rows,
    })
}

/// The person's own, if they set one. It says nothing of the message.
async fn own_source(core: &Core, by: &Asker) -> Option<Value> {
    let found = match core.end_of_day(by).await {
        Ok(found) => found,
        Err(error) => {
            let mut source = source(OWN, "Your own", Vec::new());
            source["problem"] = json!(error.to_string());
            return Some(source);
        }
    };
    let own = found.own?;
    let mut data = Map::new();
    data.insert("title".to_owned(), json!("End of the day"));
    data.insert("on".to_owned(), json!(own.time.is_some()));
    if let Some(time) = &own.time {
        // The words of the panel “End of the day”. The page says the zone if it isn't its own.
        let when = format!("{} at {}", days_of(&time.days), time.at);
        data.insert("when".to_owned(), json!(when));
        data.insert("timezone".to_owned(), json!(time.timezone));
    }
    if let Some(next) = found.next {
        data.insert("next".to_owned(), json!(next));
    }
    if let Some(problem) = found.problem {
        data.insert("note".to_owned(), json!(problem));
    }
    let (repositories, covers) = repositories_of(core, &own);
    if !repositories.is_empty() {
        data.insert("repository".to_owned(), json!(repositories));
    }
    if let Some(covers) = covers {
        data.insert("covers".to_owned(), json!(covers));
    }
    let starts = match core.end_of_day_starts(OWN_STARTS) {
        Ok(starts) => starts,
        Err(error) => {
            data.insert("note".to_owned(), json!(error.to_string()));
            Vec::new()
        }
    };
    let starts: Vec<_> = starts
        .into_iter()
        .map(|start| {
            let by_flab = start.by.as_ref().is_some_and(|by| by.who == Who::Flab);
            let mut row = json!({"at": start.at});
            if let Some(conversation) = start.conversation {
                row["word"] = json!(if by_flab {
                    "Started at its time"
                } else {
                    "Started by your press"
                });
                row["conversation"] = json!(conversation);
            } else if let Some(why) = start.why {
                row["outcome"] = json!("skipped");
                row["why"] = json!(why);
            } else {
                row["word"] = json!("Flab doesn’t know whether it started");
            }
            row
        })
        .collect();
    data.insert("starts".to_owned(), json!(starts));
    Some(source(OWN, "Your own", vec![row(OWN, END_OF_DAY, data)]))
}

/// The repository that it works in, and a line where no address says which.
fn repositories_of(core: &Core, own: &Own) -> (Vec<String>, Option<&'static str>) {
    let none = |why| (Vec::new(), Some(why));
    let Some(product) = &own.product else {
        return none("No repository: it has no product.");
    };
    if own.place == OwnPlace::Empty {
        return none("It works in an empty folder.");
    }
    let Ok(product) = core
        .settings()
        .and_then(|settings| settings.product(product))
    else {
        return none("Its product can’t be read, so its repository isn’t known.");
    };
    let named = match (&own.repository, product.repositories.as_slice()) {
        (Some(repository), _) | (None, [repository]) => repository_address(repository),
        _ => None,
    };
    match named {
        Some(address) => (vec![address], None),
        None => none("Its repository has no address with a host."),
    }
}

fn days_of(days: &[OwnDay]) -> String {
    let weekdays = [
        OwnDay::Mon,
        OwnDay::Tue,
        OwnDay::Wed,
        OwnDay::Thu,
        OwnDay::Fri,
    ];
    let week = [OwnDay::Sat, OwnDay::Sun];
    let has = |day: &OwnDay| days.contains(day);
    if weekdays.iter().all(has) && !week.iter().any(has) {
        "Monday to Friday".to_owned()
    } else if weekdays.iter().all(has) && week.iter().all(has) {
        "every day".to_owned()
    } else {
        let all = weekdays.iter().chain(&week).filter(|day| has(day));
        let all: Vec<_> = all.map(|day| format!("{day:?}")).collect();
        format!("on {}", all.join(", "))
    }
}

/// The lines of every product. Nothing without one.
fn declared_source(core: &Core) -> Result<Option<Value>> {
    let settings = core.settings()?;
    if settings.flab_folder().is_none() {
        return Ok(None);
    }
    let (mut rows, mut broken, mut more) = (Vec::new(), Vec::new(), 0);
    for name in settings.products()? {
        let product = match settings.product(&name) {
            Ok(product) => product,
            Err(_) => {
                broken.push(name);
                continue;
            }
        };
        let repositories: Vec<_> = product
            .repositories
            .iter()
            .filter_map(|one| repository_address(one))
            .collect();
        for (place, one) in product.elsewhere.iter().enumerate() {
            if rows.len() >= MOST_DECLARED {
                more += 1;
                continue;
            }
            let mut data = Map::new();
            data.insert("title".to_owned(), json!(one.title));
            data.insert("url".to_owned(), json!(one.elsewhere));
            data.insert("when".to_owned(), json!(one.starts));
            data.insert("product".to_owned(), json!(name));
            if let Some(branches) = &one.branches {
                data.insert("branches".to_owned(), json!(branches));
            }
            if !repositories.is_empty() {
                data.insert("repository".to_owned(), json!(repositories));
            }
            if repositories.len() > 1 {
                let covers = format!(
                    "Of a product with {} repositories: the line doesn’t say which one.",
                    repositories.len()
                );
                data.insert("covers".to_owned(), json!(covers));
            }
            rows.push(row(DECLARED, &format!("{name}/{place}"), data));
        }
    }
    if rows.is_empty() && broken.is_empty() {
        return Ok(None);
    }
    let mut source = source(DECLARED, "Declared", rows);
    if !broken.is_empty() {
        let names = broken.join("`, `");
        source["notes"] = json!([format!(
            "Flab can’t read the product `{names}`, so what it declares isn’t here. \
             `flab check` says why."
        )]);
    }
    if more > 0 {
        source["more"] = json!(more);
    }
    Ok(Some(source))
}
