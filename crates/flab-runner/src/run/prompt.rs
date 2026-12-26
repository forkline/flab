//! What Flab tells a worker, and how a worker tells Flab which outcome it chose.

use std::fs;
use std::path::Path;

use flab_factory::Work;

use super::progress::Progress;
use super::report::Visit;
use super::request::Request;
use crate::{Outcome, Result, at};

/// A worker without checks ends its last message with this and the name of an outcome.
const OUTCOME: &str = "Outcome:";
/// A longer diff is cut. The worker has the files, so it can look at the rest.
const DIFF_LIMIT: usize = 100_000;
/// Of a longer output only the end is kept, where commands sum up what went wrong.
const OUTPUT_LIMIT: usize = 10_000;

/// The outcome that a worker without checks chose with its last message.
///
/// It has to be the exact last line, so a worker that only talks about an outcome doesn't choose
/// it. With a single way forward there is nothing to choose.
pub fn chosen_outcome<'a>(stage: &'a flab_factory::Stage, message: &str) -> Option<&'a str> {
    if let [only] = stage.next.as_slice() {
        return Some(&only.outcome);
    }
    let line = message.trim_end().lines().last()?;
    let name = line.trim().strip_prefix(OUTCOME)?.trim();
    let route = stage.next.iter().find(|route| route.outcome == name)?;
    Some(&route.outcome)
}

/// The prompt for the next attempt at the current stage.
pub fn write(progress: &Progress, run_dir: &Path) -> Result<String> {
    let Some((visit, earlier)) = progress.visits.split_last() else {
        return Ok(String::new());
    };
    let request = progress.request;
    let stage = request.stage(&visit.stage);
    let Work::Worker { worker, checks } = &stage.work else {
        return Ok(String::new());
    };
    let worker = request.worker(worker);
    let advice = progress.advice.as_ref();
    let advice = advice.map(|advice| format!("## A person added\n\n{advice}"));

    let last = progress.current.last.as_ref().and_then(Option::as_ref);
    if let Some((Outcome::Unchecked, _)) = last {
        let reminder = "Your last message didn't end with a valid outcome, so Flab doesn't know \
            how this stage ended. If the work is finished, don't repeat it.";
        let parts = [Some(reminder.to_owned()), advice, choose(stage)];
        return Ok(join(parts));
    }

    let mut prompt = String::new();
    if progress.current.prompted {
        prompt += &crate::interruption(&progress.attempt);
    }
    let previous = earlier
        .last()
        .map(|previous| report(previous, request, run_dir))
        .transpose()?;
    let choose = choose(stage).filter(|_| checks.is_empty());
    // One that looks at a branch from elsewhere may have no work item.
    let about = if request.is_fetched {
        "## What this is about"
    } else {
        "## Work item"
    };
    let continues = progress
        .session()
        .is_some_and(|session| session.visit < earlier.len());
    prompt += &if continues {
        let feedback = previous.map(|report| format!("Your work came back.\n\n{report}"));
        join([feedback, advice, choose])
    } else {
        join([
            Some(worker.prompt.clone()),
            Some(format!("{about}\n\n{}", request.work_item.trim())),
            request.goal.clone(),
            request.notes.clone(),
            changes(progress, run_dir)?,
            previous.map(|report| format!("## The previous stage\n\n{report}")),
            advice,
            choose,
        ])
    };
    Ok(prompt)
}

fn join(parts: impl IntoIterator<Item = Option<String>>) -> String {
    let parts: Vec<_> = parts.into_iter().flatten().collect();
    parts.join("\n\n")
}

/// Asks for an outcome, unless there is only one.
fn choose(stage: &flab_factory::Stage) -> Option<String> {
    if stage.next.len() < 2 {
        return None;
    }
    let lines = stage.next.iter();
    let lines: Vec<_> = lines
        .map(|route| format!("{OUTCOME} {}", route.outcome))
        .collect();
    Some(format!(
        "## Outcome\n\nWhen you have finished, end your last message with exactly one of these \
         lines, without any formatting and with nothing after it:\n\n{}",
        lines.join("\n")
    ))
}

fn changes(progress: &Progress, run_dir: &Path) -> Result<Option<String>> {
    let Some(path) = &progress.diff else {
        return Ok(None);
    };
    let path = run_dir.join(path);
    let diff = fs::read(&path).map_err(at(&path))?;
    if diff.is_empty() {
        return Ok(None);
    }
    let commit = &progress.request.commit;
    let mut text = format!(
        "## Changes so far\n\nYour working copy already has these changes since commit {commit}. \
         All of them become part of the result, also new files that Git shows as untracked:\n\n"
    );
    let diff = without_binary(&diff);
    let shown = &diff[..diff.len().min(DIFF_LIMIT)];
    text += &format!(
        "<diff>\n{}\n</diff>",
        String::from_utf8_lossy(shown).trim_end()
    );
    if shown.len() < diff.len() {
        text += &format!(
            "\n\nThis is only the first part: {} of {} bytes. Look at the rest in your working copy.",
            shown.len(),
            diff.len()
        );
    }
    Ok(Some(text))
}

/// Replaces the content of binary files with their size.
///
/// A model can't read it, and it may be something that nobody meant to send anywhere, such as the
/// memory of a program that crashed.
fn without_binary(diff: &[u8]) -> Vec<u8> {
    let mut kept = Vec::with_capacity(diff.len());
    let mut lines = diff.split_inclusive(|byte| *byte == b'\n').peekable();
    while let Some(line) = lines.next() {
        // A line of a text file has a sign or a space before it.
        if line.trim_ascii_end() != b"GIT binary patch" {
            kept.extend(line);
            continue;
        }
        let first = lines.next_if(|line| !line.starts_with(b"diff --git "));
        let size = first
            .and_then(|line| line.strip_prefix(b"literal "))
            .map(|size| String::from_utf8_lossy(size.trim_ascii()).into_owned());
        let size = size.map_or(String::new(), |size| format!(" of {size} bytes"));
        kept.extend(format!("Binary file{size}. Its content is left out here.\n").bytes());
        // The content has no spaces, so this can't be a part of it.
        while lines
            .next_if(|line| !line.starts_with(b"diff --git "))
            .is_some()
        {}
    }
    kept
}

/// What a finished stage has to say to the next one.
fn report(visit: &Visit, request: &Request, run_dir: &Path) -> Result<String> {
    let outcome = visit.outcome.as_deref().unwrap_or_default();
    let mut parts = vec![format!("Stage `{}` ended with `{outcome}`.", visit.stage)];
    match &request.stage(&visit.stage).work {
        Work::Ask { question } => {
            parts.push(format!("A person was asked: {question}"));
            let message = visit
                .answer
                .as_ref()
                .and_then(|given| given.message.as_ref());
            parts.extend(message.map(|message| format!("They added: {message}")));
        }
        Work::Run { command } => parts.push(format!("It ran `{command}`.")),
        // What each of them said comes below.
        Work::Checks { .. } => {}
        Work::Worker { .. } | Work::Foreman { .. } => {
            if !visit.said.is_empty() {
                let said = visit.said.join("\n\n");
                parts.push(format!("It reported:\n\n<report>\n{said}\n</report>"));
            }
        }
    }
    for check in &visit.checks {
        let ended = match (check.exit_code, check.stopped) {
            (_, Some(_)) => "took too long and was stopped".to_owned(),
            (Some(code), None) => format!("ended with exit code {code}"),
            (None, None) => "was ended by a signal".to_owned(),
        };
        if check.passed() {
            parts.push(format!("`{}` passed.", check.name));
        } else {
            let output = end_of(&run_dir.join(&check.output))?;
            let name = &check.name;
            parts.push(format!(
                "`{name}` {ended}. Its output:\n\n<output>\n{output}\n</output>"
            ));
        }
    }
    Ok(parts.join("\n\n"))
}

fn end_of(path: &Path) -> Result<String> {
    let output = fs::read(path).map_err(at(path))?;
    let start = output.len().saturating_sub(OUTPUT_LIMIT);
    let end = String::from_utf8_lossy(&output[start..]);
    let end = end.trim_end();
    Ok(if start == 0 {
        end.to_owned()
    } else {
        format!("(only the end)\n{end}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flab_factory::{Route, Target};

    #[test]
    fn the_content_of_binary_files_is_left_out() {
        let diff = "diff --git a/core.1 b/core.1\nnew file mode 100644\nindex 000..47a\n\
                    GIT binary patch\nliteral 8556544\nzcmb<-^>JfjWMqH=76v\nzFiR{5MN\n\n\
                    literal 0\nHcmV?d00001\n\n\
                    diff --git a/logo.png b/logo.png\nindex 1..2 100644\n\
                    GIT binary patch\ndelta 12\nTcmZ3\n\ndelta 9\nQcmZ\n\n\
                    diff --git a/notes b/notes\nindex 1..2 100644\n--- a/notes\n+++ b/notes\n\
                    @@ -1,2 +1,2 @@\n GIT binary patch\n-old\n+literal 5\n";
        assert_eq!(
            String::from_utf8(without_binary(diff.as_bytes())).unwrap(),
            "diff --git a/core.1 b/core.1\nnew file mode 100644\nindex 000..47a\n\
             Binary file of 8556544 bytes. Its content is left out here.\n\
             diff --git a/logo.png b/logo.png\nindex 1..2 100644\n\
             Binary file. Its content is left out here.\n\
             diff --git a/notes b/notes\nindex 1..2 100644\n--- a/notes\n+++ b/notes\n\
             @@ -1,2 +1,2 @@\n GIT binary patch\n-old\n+literal 5\n"
        );
    }

    #[test]
    fn only_an_exact_last_line_chooses_an_outcome() {
        let route = |outcome: &str| Route {
            outcome: outcome.into(),
            to: Target::Done,
        };
        let mut stage = flab_factory::Stage {
            name: "review".into(),
            work: Work::Ask {
                question: "x".into(),
            },
            next: vec![route("approved"), route("changes")],
        };
        for (message, outcome) in [
            ("Fine.\n\nOutcome: approved", Some("approved")),
            ("  Outcome:  changes \r\n\n", Some("changes")),
            ("Outcome: approved\nBut fix the typo", None),
            ("I would say Outcome: approved", None),
            ("Outcome: Approved", None),
            ("Outcome: approved or changes", None),
            ("Outcome: rejected", None),
            ("approved", None),
            ("", None),
        ] {
            assert_eq!(chosen_outcome(&stage, message), outcome, "{message:?}");
        }
        stage.next.pop();
        assert_eq!(chosen_outcome(&stage, "Done!"), Some("approved"));
    }
}
