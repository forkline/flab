//! What "Get ready" says about an engine: its program, how to get it, and why it didn't answer.

use std::env;
use std::path::{Path, PathBuf};

use flab_runner::{Unanswered, Why};

use crate::conversations::{kind_of, missing_of, program_of};

/// The program that an engine needs, by its name.
pub(super) fn program(command: &[String]) -> Option<String> {
    let program = program_of(command)?;
    let name = Path::new(&program).file_name()?.to_str()?;
    Some(name.to_owned())
}

/// Where that program is, if Flab finds it.
pub(super) fn path(command: &[String]) -> Option<PathBuf> {
    if missing_of(command).is_some() {
        return None;
    }
    let program = PathBuf::from(program_of(command)?);
    if program.is_absolute() {
        return Some(program);
    }
    // A relative path is read from the folder of a conversation, so there is none to name here.
    if program.components().count() != 1 {
        return None;
    }
    let all = env::var_os("PATH")?;
    let mut places = env::split_paths(&all).map(|folder| folder.join(&program));
    places.find(|place| place.is_file())
}

/// How to get what is missing.
pub(super) fn install(command: &[String]) -> Option<String> {
    let missing = missing_of(command)?;
    Some(match kind_of(command) {
        Some("claude") => {
            "Install it from https://claude.com/product/claude-code and sign in, then look again."
                .to_owned()
        }
        Some("opencode") => "Install it from https://opencode.ai, then look again.".to_owned(),
        _ => format!("Install “{missing}”, or change its command in settings.json."),
    })
}

/// Words that engines and their adapters say when there is no sign-in, or it has run out.
const SIGNED_OUT: [&str; 10] = [
    "not signed in",
    "not logged in",
    "not authenticated",
    "authentication required",
    "authentication_error",
    "auth_required",
    "unauthorized",
    "invalid api key",
    "please log in",
    "please sign in",
];

/// Why it didn't answer, in one sentence.
pub(super) fn reason(command: &[String], unanswered: &Unanswered) -> String {
    let said = unanswered.details.to_lowercase();
    match &unanswered.why {
        Why::NotStarted => match missing_of(command).and_then(|_| program(command)) {
            Some(program) => format!("“{program}” isn’t installed."),
            None => "Flab couldn’t start it.".to_owned(),
        },
        Why::TimedOut => "It didn’t answer in time.".to_owned(),
        Why::Failed(_) if SIGNED_OUT.iter().any(|words| said.contains(words)) => {
            "It isn’t signed in, or its sign-in has run out.".to_owned()
        }
        Why::Failed(reason)
            if reason.starts_with("the engine exited")
                || reason.starts_with("the engine closed the connection") =>
        {
            "It stopped before it was ready.".to_owned()
        }
        Why::Failed(_) => "It answered with an error.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(why: Why, details: &str) -> String {
        let command = ["sh".to_owned()];
        let details = details.to_owned();
        reason(&command, &Unanswered { why, details })
    }

    #[test]
    fn a_reason_is_one_sentence_that_a_person_understands() {
        let failed = |reason: &str| Why::Failed(reason.to_owned());
        for (why, details, wanted) in [
            (Why::TimedOut, "", "It didn’t answer in time."),
            (Why::NotStarted, "", "Flab couldn’t start it."),
            (
                failed("the engine exited (exit status: 3)"),
                "Error: Not logged in",
                "It isn’t signed in, or its sign-in has run out.",
            ),
            (
                failed("the engine closed the connection (exit status: 1)"),
                "x",
                "It stopped before it was ready.",
            ),
            (failed("no such model"), "x", "It answered with an error."),
        ] {
            assert_eq!(said(why, details), wanted, "{details}");
        }
    }
}
