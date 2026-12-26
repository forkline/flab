//! Your own end of the day.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/end-of-day` | [`crate::EndOfDay`]: what is set, and what came of it. Not for a tool or an agent |
//! | `POST /api/end-of-day` | Sets it, with [`SetOwn`]. Starts nothing |
//! | `POST /api/end-of-day/remove` | Back to Flab's own draft |
//! | `POST /api/end-of-day/start` | The button, with [`Press`]. Gives the conversation |
//! | `POST /api/end-of-day/dismiss` | Takes away the line about a `day` that ended without it |
//! | `POST /api/end-of-day/dismiss-start` | Takes a start that came to nothing out of “Needs you” |
//! | `GET /api/end-of-day/commands?engine=&product=&place=` | What the engine listed there the last time. `null` if Flab doesn't know |
//!
//! Everything that changes something is only for a person on Flab's page.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::Asker;
use jiff::civil::Date;
use serde::Deserialize;

use super::{Json, Query, Reply, reading, reply};
use crate::{Core, OwnPlace, Press, SetOwn};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/end-of-day", get(read).post(set))
        .route("/api/end-of-day/remove", post(remove))
        .route("/api/end-of-day/start", post(start))
        .route("/api/end-of-day/dismiss", post(dismiss))
        .route("/api/end-of-day/dismiss-start", post(dismiss_start))
        .route("/api/end-of-day/commands", get(commands))
}

async fn read(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reply(core.end_of_day(&by).await?)
}

async fn set(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(new): Json<SetOwn>,
) -> Reply {
    reading(core, move |core| core.set_end_of_day(new, &by)).await?;
    reply(())
}

async fn remove(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reading(core, move |core| core.remove_end_of_day(&by)).await?;
    reply(())
}

async fn start(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(press): Json<Press>,
) -> Reply {
    reply(core.start_end_of_day(press, &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Missed {
    day: Date,
}

async fn dismiss(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(missed): Json<Missed>,
) -> Reply {
    reading(core, move |core| core.dismiss_missed_day(missed.day, &by)).await?;
    reply(())
}

async fn dismiss_start(State(core): State<Core>, Extension(by): Extension<Asker>) -> Reply {
    reading(core, move |core| core.dismiss_refused_start(&by)).await?;
    reply(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Where {
    engine: String,
    product: Option<String>,
    place: OwnPlace,
}

async fn commands(State(core): State<Core>, Query(at): Query<Where>) -> Reply {
    let read = move |core: &Core| core.engine_commands(&at.engine, at.product.as_deref(), at.place);
    reply(reading(core, read).await?)
}
