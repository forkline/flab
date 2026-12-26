//! The issues of a project, page by page: the same as `../typescript/main.ts`.

use flab_connector::{Flab, Problem, State, Ticket, connector};
use serde::Deserialize;

#[derive(Deserialize)]
struct Page {
    issues: Vec<Issue>,
    total: u64,
    more: bool,
}

#[derive(Deserialize)]
struct Issue {
    key: String,
    title: String,
    link: String,
    done: bool,
    who: Option<String>,
}

connector!(tickets);

fn tickets(flab: &Flab) -> Result<(), Problem> {
    let (server, project) = (flab.setting("server"), flab.setting("project"));
    // It goes into an address, so it has to be exactly what it looks like.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "_-".contains(c);
    if project.is_empty() || !project.chars().all(is_plain) {
        return Err(Problem::new(
            "The project can’t be used.",
            "Write it like “shop” in the connection.",
        ));
    }
    for page in 1..=10 {
        let answer = flab.fetch(format!("{server}/api/issues?project={project}&page={page}"))?;
        if answer.status == 401 {
            return Err(Problem::new(
                "The server wants a sign-in.",
                "Add a file with a token to the connection.",
            ));
        }
        if answer.status != 200 {
            return Err(Problem::new(
                "The server didn’t give the tickets.",
                format!("It answered {}.", answer.status),
            ));
        }
        let found: Page = answer.json()?;
        for issue in found.issues {
            let state = if issue.done {
                State::Closed
            } else {
                State::Open
            };
            flab.ticket(Ticket {
                people: Some(issue.who.into_iter().collect()),
                ..Ticket::new(issue.key, issue.title, issue.link, state)
            });
        }
        if page == 1 {
            flab.count(found.total);
        }
        if !found.more {
            return Ok(());
        }
    }
    flab.note("There are more than 10 pages, and only these are shown.");
    Ok(())
}
