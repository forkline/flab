//! What a form asks for. Whatever it names is compared with what is there now: a button says what
//! was on the screen, and if that isn't so any more, nothing is done and the screen shows what is.

use std::sync::Arc;

use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use flab_runner::asker::Asker;
use flab_runner::run::State;
use flab_runner::talk::{Choice, Kind};

use super::screens::{self, Notice, Screen};
use super::{Fields, Recovery, page};
use crate::http::reading;
use crate::{Error, Extension, NewAnswer, Reply, Result, Stop};

/// The most that one download has.
const MOST_DOWNLOADED: usize = 64 * 1024 * 1024;

pub async fn act(recovery: Arc<Recovery>, key: String, fields: Fields) -> Response {
    let by = Asker::page(None);
    let outcome = match fields.action.as_str() {
        "download" => return download(recovery, fields.evidence).await,
        "answer-run" => Some((
            Screen::Run(fields.run.clone()),
            answer_run(&recovery, &fields, &by).await,
        )),
        "cancel" => Some((
            Screen::Run(fields.run.clone()),
            cancel(&recovery, &fields.run, &by).await,
        )),
        "allow" | "deny" | "skip" => Some((
            Screen::Talk(fields.conversation.clone()),
            reply(&recovery, &fields, &by).await,
        )),
        "stop" => Some((
            Screen::Talk(fields.conversation.clone()),
            stop(&recovery, &fields, &by).await,
        )),
        "off" | "on" => Some((
            Screen::Extension(fields.kind.clone(), fields.name.clone()),
            turn(&recovery, &fields, &by).await,
        )),
        _ => None,
    };
    let (screen, notice) = match outcome {
        Some((screen, Ok(said))) => (screen, Some(Notice::Done(said))),
        Some((screen, Err(error))) => (screen, Some(Notice::Refused(error.to_string()))),
        None => (Screen::of(&fields), None),
    };
    screens::show(recovery, key, screen, notice).await
}

fn changed(what: &str) -> Error {
    Error::Conflict(format!("{what} Nothing was done. This is how it is now."))
}

async fn answer_run(recovery: &Recovery, fields: &Fields, by: &Asker) -> Result<String> {
    let core = recovery.core.clone();
    let id = fields.run.clone();
    let run = reading(core.clone(), move |core| core.run(&id)).await?;
    let State::Waiting { question } = &run.summary.state else {
        return Err(changed("That question isn't open any more."));
    };
    if question.id.to_string() != fields.question
        || screens::seen_question(&fields.run, question) != fields.seen
        || !question.options.contains(&fields.answer)
    {
        return Err(changed("The run asks something else now."));
    }
    let message = fields.message.trim();
    let answer = NewAnswer {
        question: question.id,
        answer: fields.answer.clone(),
        message: (!message.is_empty()).then(|| message.to_owned()),
    };
    core.answer(&fields.run, answer, by).await?;
    Ok(format!("You answered “{}”.", fields.answer))
}

async fn cancel(recovery: &Recovery, id: &str, by: &Asker) -> Result<String> {
    let core = recovery.core.clone();
    let of = id.to_owned();
    let run = reading(core.clone(), move |core| core.run(&of)).await?;
    if matches!(run.summary.state, State::Finished { .. }) {
        return Err(changed("This run had ended already."));
    }
    core.cancel(id, by).await?;
    Ok("The run is cancelled.".to_owned())
}

async fn reply(recovery: &Recovery, fields: &Fields, by: &Asker) -> Result<String> {
    let core = recovery.core.clone();
    let id = fields.conversation.clone();
    let conversation = reading(core.clone(), move |core| core.conversation(&id)).await?;
    let open = conversation.more.iter().flat_map(|more| &more.open);
    let open = open
        .filter(|open| open.id == fields.request)
        .find(|open| screens::seen_request(&fields.conversation, open) == fields.seen)
        .ok_or_else(|| changed("That request isn't open any more, or it asks something else."))?;
    let message = fields.message.trim();
    let mut reply = Reply {
        request: open.id.clone(),
        answer: None,
        message: None,
        values: None,
    };
    let said = match (fields.action.as_str(), open.kind) {
        ("skip", Kind::Form) => {
            reply.values = Some(None);
            "You skipped the form."
        }
        ("allow", Kind::Permission) if screens::may_allow(open) => {
            reply.answer = Some(Choice::Once);
            "You allowed it once."
        }
        ("deny", Kind::Permission) => {
            reply.answer = Some(Choice::No);
            reply.message = (!message.is_empty()).then(|| message.to_owned());
            "You said no."
        }
        _ => {
            let message = "this screen doesn't offer that answer. Use Flab's page";
            return Err(Error::NotAllowed(message.to_owned()));
        }
    };
    core.reply(&fields.conversation, reply, by).await?;
    Ok(said.to_owned())
}

async fn stop(recovery: &Recovery, fields: &Fields, by: &Asker) -> Result<String> {
    let core = recovery.core.clone();
    let id = fields.conversation.clone();
    let conversation = reading(core.clone(), move |core| core.conversation(&id)).await?;
    let turn = conversation.more.as_ref().map(|more| more.turn);
    let turn = turn
        .filter(|turn| screens::can_stop(&conversation.summary) && turn.to_string() == fields.turn);
    let Some(turn) = turn else {
        return Err(changed("What you wanted to stop isn't working any more."));
    };
    let stopped = core
        .stop(&fields.conversation, Stop { turn, send: false }, by)
        .await?;
    let back: Vec<_> = stopped
        .taken_back
        .iter()
        .map(|waiting| format!("“{}”", waiting.text))
        .collect();
    Ok(if back.is_empty() {
        "Stopping.".to_owned()
    } else {
        format!(
            "Stopping. These messages weren’t sent, so copy what you want to keep: {}",
            back.join(" ")
        )
    })
}

async fn turn(recovery: &Recovery, fields: &Fields, by: &Asker) -> Result<String> {
    let kind = match fields.kind.as_str() {
        "tool" => Extension::Tool,
        "connector" => Extension::Connector,
        "workspace" => Extension::Workspace,
        "extension" => Extension::Added,
        _ => return Err(Error::Invalid("there is no such kind".to_owned())),
    };
    let off = fields.action == "off";
    let (name, by) = (fields.name.clone(), by.clone());
    reading(recovery.core.clone(), move |core| {
        core.set_off(kind, &name, off, &by)
    })
    .await?;
    let now = if off { "off" } else { "on again" };
    Ok(format!(
        "{} is {now} on this computer. Nothing in Git changed.",
        fields.name
    ))
}

/// Some evidence as a file, which no browser shows as a page of Flab's.
async fn download(recovery: Arc<Recovery>, evidence: String) -> Response {
    let port = recovery.port;
    let id = evidence.clone();
    let text = reading(recovery.core.clone(), move |core| {
        let (mut all, mut offset) = (String::new(), 0);
        loop {
            let part = core.evidence(&id, offset, 4 * 1024 * 1024)?;
            all.push_str(&part.body.into_text());
            match part.next {
                Some(next) if all.len() < MOST_DOWNLOADED => offset = next,
                Some(_) => {
                    all.push_str("\n[Flab cut it here. The whole file is in the run's folder.]\n");
                    return Ok(all);
                }
                None => return Ok(all),
            }
        }
    })
    .await;
    let text = match text {
        Ok(text) => text,
        Err(error) => {
            let problem = format!(
                "<h1>Flab recovery screen</h1><p>{}</p>",
                page::text(&error.to_string())
            );
            return page::page(port, StatusCode::NOT_FOUND, "Flab recovery", &problem);
        }
    };
    // Nothing of the id can end the header or name a folder.
    let plain = |c: char| {
        if c.is_ascii_alphanumeric() || "-_".contains(c) {
            c
        } else {
            '-'
        }
    };
    let name: String = evidence.chars().take(100).map(plain).collect();
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{name}.txt\""),
        ),
    ];
    (headers, text).into_response()
}
