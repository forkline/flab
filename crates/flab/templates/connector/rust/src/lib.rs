//! The issues of a project in a tracker. Change it so that it fits your server, record what the
//! server answers in `recorded.json`, and build it with `sh build.sh` in this folder.

use flab_connector::{Flab, Problem, State, Ticket, connector, encode};
use serde::Deserialize;

/// What your server sends.
#[derive(Deserialize)]
struct Issue {
    number: u64,
    title: String,
    link: String,
    done: bool,
}

connector!(tickets);

fn tickets(flab: &Flab) -> Result<(), Problem> {
    let (server, project) = (flab.setting("server"), flab.setting("project"));
    let address = format!("{server}/api/issues?project={}", encode(project));
    let answer = flab.fetch(address)?;
    if answer.status == 401 {
        return Err(Problem::new(
            "The server wants a sign-in.",
            "Add a file with a token to the connection.",
        ));
    }
    if !answer.ok() {
        return Err(Problem::new(
            format!("The server answered {}.", answer.status),
            "Look at the connection.",
        ));
    }
    let issues: Vec<Issue> = answer.json()?;
    for issue in issues {
        let id = format!("{project}#{}", issue.number);
        let state = if issue.done {
            State::Closed
        } else {
            State::Open
        };
        flab.ticket(Ticket::new(id, issue.title, issue.link, state));
    }
    Ok(())
}
