//! The person's own file of a day. See `docs/decisions/0019-today.md#the-daily-file`.

use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Extension, Router, extract};
use flab_runner::asker::{Asker, Who};
use serde::{Deserialize, Serialize};

use super::{Json, Query, State, reading};
use crate::{Core, Error, Result, day, when};

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/day/{id}", get(read))
        .route("/api/day-file", get(file))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    /// Where the person is, such as `Europe/Madrid`. It says which day is today.
    time_zone: Option<String>,
}

async fn read(
    State(core): State<Core>,
    extract::Path(id): extract::Path<String>,
    Query(place): Query<Place>,
) -> Result<impl IntoResponse> {
    let now = when::now(place.time_zone.as_deref())?;
    day::check_id(&id, &now)?;
    let read = reading(core, move |core| Ok(core.day(&now))).await?;
    Ok(kept_nowhere(read))
}

async fn file(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Query(place): Query<Place>,
) -> Result<impl IntoResponse> {
    if matches!(by.who, Who::Tool { .. } | Who::Agent(_)) {
        let message = "where the daily file is, is only for the person";
        return Err(Error::NotAllowed(message.to_owned()));
    }
    let now = when::now(place.time_zone.as_deref())?;
    let about = reading(core, move |core| Ok(core.day_file(&now))).await?;
    Ok(kept_nowhere(about))
}

/// A browser could write any other answer to the disk.
fn kept_nowhere(value: impl Serialize) -> impl IntoResponse {
    ([(header::CACHE_CONTROL, "no-store")], Json(value))
}
