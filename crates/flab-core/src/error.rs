use std::io;
use std::path::Path;

/// Why an operation wasn't done. The message is for a person.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// It doesn't exist.
    #[error("{0}")]
    NotFound(String),
    /// The request makes no sense, now or later.
    #[error("{0}")]
    Invalid(String),
    /// Not in the current state.
    #[error("{0}")]
    Conflict(String),
    /// The same, because something changed after the revision that was seen. `revision` is the one
    /// that it was refused against, so whoever asked knows how much to read before saying what
    /// changed.
    #[error("{message}")]
    Outdated { message: String, revision: u64 },
    /// The key belongs to this conversation, which was asked for with something else. Nothing
    /// happened.
    #[error("the key was already used in conversation {conversation}, for something else")]
    UsedBefore { conversation: String },
    /// Whoever asks has no right to this.
    #[error("{0}")]
    NotAllowed(String),
    /// The page has to be opened again with `flab` or `flab open`.
    #[error("{0}")]
    NotSignedIn(String),
    /// Flab couldn't do its job.
    #[error("{0}")]
    Failed(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Turns an I/O error into an [`Error`] that names the file.
pub(crate) fn at(path: &Path) -> impl FnOnce(io::Error) -> Error {
    move |error| Error::Failed(format!("{}: {error}", path.display()))
}

impl From<flab_runner::Error> for Error {
    fn from(error: flab_runner::Error) -> Self {
        let message = error.to_string();
        match error {
            flab_runner::Error::Invalid(_) => Self::Invalid(message),
            flab_runner::Error::Outdated(_)
            | flab_runner::Error::Refused(_)
            | flab_runner::Error::AlreadyRunning(_)
            | flab_runner::Error::StillRunning(_) => Self::Conflict(message),
            _ => Self::Failed(message),
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(format!("the index: {error}"))
    }
}
