//! The one place that starts Git, and how its answers are read. See
//! `docs/decisions/0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing`.
//!
//! In a folder that somebody else could have changed, a command comes from [`super::View::git`],
//! which begins here too. A test below fails when anything else starts Git.

use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::{Error, Result, process};

/// What Git does here takes seconds, also with files of hundreds of MB. Much longer means that
/// something keeps it from going on, such as a named pipe where it expects a file.
pub(super) const LIMIT: Duration = Duration::from_secs(5 * 60);

/// Who writes, in the log that Git keeps of each branch. It is Flab, whatever the settings say.
const LOGGED: [(&str, &str); 2] = [
    ("GIT_COMMITTER_NAME", "Flab"),
    ("GIT_COMMITTER_EMAIL", "flab@localhost"),
];
/// What that log says of each change. What changed is in the commit.
pub const REASON: &str = "flab";

/// Git in a folder, without hooks, helpers in the background, questions, or a way to another
/// computer. What `git gc` would remove isn't replaced either, so a hash means one thing.
///
/// It reads the settings of the repository that it finds from `dir`, so this is only for a folder
/// that Flab made. For others, there are [`super::Place`] and [`outside`].
pub(super) fn git(dir: &Path) -> Command {
    let mut command = bare(dir);
    for setting in [
        "core.hooksPath=/dev/null",
        "core.fsmonitor=false",
        // Older versions of Git can't read the others.
        "worktree.useRelativePaths=false",
    ] {
        command.args(["-c", setting]);
    }
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        // A replacement would change what a hash stands for.
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        // What a partial clone doesn't have isn't fetched by the way.
        .env("GIT_NO_LAZY_FETCH", "1")
        // For versions of Git that don't know the one above.
        .env("GIT_ALLOW_PROTOCOL", "")
        .envs(LOGGED)
        .stdin(Stdio::null());
    command
}

/// Git in a folder, with nothing decided about it yet.
fn bare(dir: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(dir).env("PWD", dir);
    for name in process::GIT_VARIABLES {
        command.env_remove(name);
    }
    command.stdin(Stdio::null());
    command
}

/// Git as the person's own `git` works in this folder: with their settings and those of the
/// repository, their hooks, their signing and their name. Nothing asks them anything.
///
/// Only for what a person pressed on Flab's page to commit or to push, and for questions about what
/// that press would do that start nothing. See
/// `docs/decisions/0055-where-a-conversation-works.md#out-of-your-computer`.
pub(super) fn as_the_person(dir: &Path) -> Command {
    let mut command = bare(dir);
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        // SSH asks their program for passwords, if they have one, and never a terminal. Without
        // one it fails at once.
        .env("SSH_ASKPASS_REQUIRE", "force")
        // GnuPG would ask on the terminal that `flab serve` was started in.
        .env_remove("GPG_TTY");
    if std::env::var_os("SSH_ASKPASS").is_none_or(|program| program.is_empty()) {
        command.env("SSH_ASKPASS", "false");
    }
    command
}

/// Git without any repository, whatever there is in the folder or above it. Only the person's own
/// settings count.
pub fn outside(folder: &Path) -> Command {
    let mut command = git(folder);
    command.env("GIT_DIR", "/dev/null");
    command
}

/// Git in a folder that has no repository yet, to make one there, and then for that one. Never one
/// from further up.
pub fn in_a_new(folder: &Path) -> Command {
    let mut command = git(folder);
    command.env("GIT_CEILING_DIRECTORIES", folder.parent().unwrap_or(folder));
    command
}

/// For a commit, or a question about who makes it: the person commits, and not Flab. Everything else
/// that writes does it as Flab.
pub fn in_the_persons_name(command: &mut Command) {
    for (name, _) in LOGGED {
        match std::env::var_os(name) {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// Refuses a command that could go into a repository inside the folder, or that would write under
/// another name than Flab's. Everything that runs Git asks this first.
pub(super) fn check(command: &Command) -> Result<()> {
    let mut words = command.get_args();
    let name = loop {
        match words.next() {
            Some(word) if word == "-c" => drop(words.next()),
            Some(word) if word.as_encoded_bytes().starts_with(b"-") => {}
            other => break other.unwrap_or_default().to_string_lossy().into_owned(),
        }
    };
    let options: Vec<_> = words.take_while(|word| *word != "--").collect();
    let has = |option: &str| options.iter().any(|word| *word == option);
    // Git asks a repository inside this one whether its files have changed, and goes by its settings
    // there. `.gitmodules` is stronger than a setting, and weaker than this option.
    let compares = matches!(
        name.as_str(),
        "status" | "diff" | "diff-files" | "diff-index"
    );
    let leaves_out = ["--cached", "--no-index"].into_iter().any(has)
        || ["dirty", "all"]
            .into_iter()
            .any(|what| has(&format!("--ignore-submodules={what}")));
    if compares && !leaves_out {
        return Err(Error::Git(format!(
            "Flab doesn't start `git {name}` without `--ignore-submodules`"
        )));
    }
    let value = |wanted: &str| {
        let mut set = command.get_envs();
        set.find_map(|(name, value)| (name == wanted).then_some(value).flatten())
    };
    // Only a view has this.
    if value("GIT_COMMON_DIR").is_none() {
        return Ok(());
    }
    let goes_inside = [
        "add",
        "am",
        "checkout",
        "cherry-pick",
        "commit",
        "merge",
        "pull",
        "rebase",
        "reset",
        "restore",
        "revert",
        "rm",
        "stash",
        "submodule",
        "switch",
    ];
    if goes_inside.contains(&name.as_str()) {
        return Err(Error::Git(format!(
            "Flab doesn't start `git {name}` in a folder of somebody else"
        )));
    }
    let is_flab = LOGGED
        .iter()
        .all(|(name, who)| value(name) == Some(OsStr::new(who)));
    if !is_flab && !matches!(name.as_str(), "commit-tree" | "var") {
        return Err(Error::Git(format!(
            "Flab starts `git {name}` only in its own name"
        )));
    }
    Ok(())
}

fn too_long(limit: Duration) -> Error {
    Error::Git(format!(
        "Git didn't finish within {} seconds, so Flab stopped it. Something in the folder may keep \
         it from going on, such as a named pipe",
        limit.as_secs()
    ))
}

fn failed(said: &[u8]) -> Error {
    Error::Git(String::from_utf8_lossy(said).trim().to_owned())
}

fn not_started(error: &io::Error, folder: Option<&Path>) -> Error {
    // The same error says that the folder to start in is missing.
    if error.kind() == io::ErrorKind::NotFound && folder.is_none_or(Path::is_dir) {
        Error::Git("it isn't on the PATH of the runner".into())
    } else {
        Error::Git(error.to_string())
    }
}

/// What it prints, as text.
pub(super) async fn output(command: impl Into<tokio::process::Command>) -> Result<String> {
    let printed = printed(command).await?;
    Ok(String::from_utf8_lossy(&printed).into_owned())
}

/// What it prints. It fails if Git does, with its words.
pub(super) async fn printed(command: impl Into<tokio::process::Command>) -> Result<Vec<u8>> {
    printed_within(command, LIMIT).await
}

/// The same. A command that takes too long is stopped: that process, which Flab started, and no
/// other.
pub(super) async fn printed_within(
    command: impl Into<tokio::process::Command>,
    limit: Duration,
) -> Result<Vec<u8>> {
    let mut command = command.into();
    check(command.as_std())?;
    // Dropping what waits for it stops it.
    command.kill_on_drop(true);
    let Ok(output) = tokio::time::timeout(limit, command.output()).await else {
        return Err(too_long(limit));
    };
    let output = output.map_err(|error| not_started(&error, command.as_std().get_current_dir()))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(failed(&output.stderr))
}

/// Gives a command a list of names, each with a zero after it, and returns what it prints.
pub(super) async fn fed(
    command: impl Into<tokio::process::Command>,
    names: &[impl AsRef<[u8]>],
    good: &[i32],
) -> Result<Vec<u8>> {
    use tokio::io::AsyncWriteExt;
    let mut command = command.into();
    check(command.as_std())?;
    command.kill_on_drop(true).stdin(Stdio::piped());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command
        .spawn()
        .map_err(|error| not_started(&error, command.as_std().get_current_dir()))?;
    let mut stdin = child.stdin.take().expect("it was piped");
    let write = async move {
        for name in names {
            stdin.write_all(name.as_ref()).await?;
            stdin.write_all(b"\0").await?;
        }
        stdin.shutdown().await
    };
    // Both at once, because it may print while it still reads. If it ended early, it says why.
    let both = async { tokio::join!(write, child.wait_with_output()).1 };
    let Ok(output) = tokio::time::timeout(LIMIT, both).await else {
        return Err(too_long(LIMIT));
    };
    let output = output.map_err(|error| Error::Git(error.to_string()))?;
    let code = output.status.code();
    if code.is_some_and(|code| good.contains(&code)) {
        return Ok(output.stdout);
    }
    Err(failed(&output.stderr))
}

/// How a command ended.
#[derive(Debug)]
pub struct Answer {
    /// None if a signal ended it.
    pub code: Option<i32>,
    pub printed: Vec<u8>,
    /// What it complained about.
    pub said: Vec<u8>,
}

impl Answer {
    /// What it printed, if it succeeded.
    pub fn good(self) -> Result<Vec<u8>> {
        if self.code == Some(0) {
            return Ok(self.printed);
        }
        Err(failed(&self.said))
    }
}

/// Runs a command to its end, and blocks for as long. It gets `input` if there is one.
pub fn ask(command: Command, input: Option<&[u8]>) -> Result<Answer> {
    ask_within(command, input, LIMIT)
}

fn ask_within(mut command: Command, input: Option<&[u8]>, limit: Duration) -> Result<Answer> {
    check(&command)?;
    let end = Instant::now() + limit;
    let broken = |error: io::Error| Error::Git(error.to_string());
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    if input.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command
        .spawn()
        .map_err(|error| not_started(&error, command.get_current_dir()))?;
    if let Some((mut stdin, input)) = child.stdin.take().zip(input.map(<[u8]>::to_vec)) {
        // If Git doesn't want all of it, it says why.
        thread::spawn(move || stdin.write_all(&input));
    }
    // Nobody waits for these threads: something that Git left behind could hold a pipe open.
    let (send, receive) = mpsc::channel();
    let read = |is_error: bool, pipe: Option<Box<dyn Read + Send>>| {
        let send = send.clone();
        thread::spawn(move || {
            let mut bytes = Vec::new();
            let done = pipe.map_or(Ok(0), |mut pipe| pipe.read_to_end(&mut bytes));
            let _ = send.send((is_error, done.map(|_| bytes)));
        });
    };
    read(false, child.stdout.take().map(|pipe| Box::new(pipe) as _));
    read(true, child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let (mut printed, mut said) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        let left = end.saturating_duration_since(Instant::now());
        let Ok((is_error, bytes)) = receive.recv_timeout(left) else {
            return Err(stop(&mut child, limit));
        };
        *(if is_error { &mut said } else { &mut printed }) = bytes.map_err(broken)?;
    }
    // It has closed both, so it's about to end.
    let status = loop {
        if let Some(status) = child.try_wait().map_err(broken)? {
            break status;
        }
        if Instant::now() > end {
            return Err(stop(&mut child, limit));
        }
        thread::sleep(Duration::from_millis(1));
    };
    Ok(Answer {
        code: status.code(),
        printed,
        said,
    })
}

/// Stops this process, which Flab started, and no other.
fn stop(child: &mut std::process::Child, limit: Duration) -> Error {
    let id = child.id();
    match child.kill().and_then(|()| child.wait()) {
        Ok(_) => too_long(limit),
        Err(source) => Error::Unstoppable { id, source },
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// They show a command to the person, and don't start it.
    const SHOWN: [&str; 3] = [
        "flab-core/src/http/recovery/screens.rs",
        "flab-core/src/tools/share.rs",
        "flab-runner/src/talk/copy.rs",
    ];

    /// Files that have this word for something else than a program to start.
    const OTHER_USES: [&str; 2] = [
        // The scheme of an address.
        "flab-factory/src/address.rs",
        // What an engine asks to run.
        "flab-runner/src/talk/wide.rs",
    ];

    fn sources(folder: &Path, all: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, all);
            } else if path.extension().is_some_and(|end| end == "rs") {
                all.push(path);
            }
        }
    }

    /// A file without its tests, which come last.
    fn without_tests(text: &str) -> &str {
        text.split("\n#[cfg(test)]\nmod tests {").next().unwrap()
    }

    /// Everything else goes through [`git`], and so through a view in a folder of somebody else.
    #[test]
    fn git_is_started_in_one_place() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = Vec::new();
        for entry in fs::read_dir(crates).unwrap() {
            let source = entry.unwrap().path().join("src");
            if source.is_dir() {
                sources(&source, &mut files);
            }
        }
        assert!(files.len() > 50, "{files:?}");
        let mut found = Vec::new();
        for file in files {
            let name = file.strip_prefix(crates).unwrap().display().to_string();
            let is_test = file.file_name().is_some_and(|name| name == "tests.rs");
            if is_test || OTHER_USES.contains(&name.as_str()) {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap();
            for (number, line) in without_tests(&text).lines().enumerate() {
                // Also with a path, in a line for a shell, and by the name of a part of Git.
                let starts = line.contains("\"git\"")
                    || line.contains("/git\"")
                    || line.contains("exec git")
                    || line.contains("\"git-")
                    || (line.contains("\"git ") && !SHOWN.contains(&name.as_str()));
                if starts && !line.trim_start().starts_with("//") {
                    found.push(format!("{name}:{}", number + 1));
                }
            }
        }
        let own = "flab-runner/src/git/start.rs:";
        let [one] = found.as_slice() else {
            panic!("only `git` in {own} may start Git, but there are {found:#?}");
        };
        assert!(one.starts_with(own), "{one}");
    }

    /// The calls of this function in a file, and not those of a method or its own line. Each of them
    /// needs a folder or a command, so `git()` is something else: a closure with that name.
    fn calls(text: &str, function: &str) -> usize {
        let found = text.match_indices(function);
        found
            .filter(|(at, _)| {
                let before = &text[..*at];
                let part_of_a_name =
                    |one: char| one.is_alphanumeric() || one == '_' || one == '.' || one == '"';
                let has_none = text[at + function.len()..].starts_with(')');
                !before.ends_with(part_of_a_name) && !before.ends_with("fn ") && !has_none
            })
            .count()
    }

    /// Without a view, Git reads what the folder says, or it has no repository at all. Each of these
    /// calls was looked at.
    #[test]
    fn a_command_without_a_view_is_only_for_flabs_own_folders() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = Vec::new();
        for name in ["flab-core", "flab-factory", "flab-runner", "flab"] {
            sources(&crates.join(name).join("src"), &mut files);
        }
        let mut found = Vec::new();
        for file in files {
            let name = file.strip_prefix(crates).unwrap().display().to_string();
            let text = fs::read_to_string(&file).unwrap();
            let text = without_tests(&text);
            let in_git = name.starts_with("flab-runner/src/git");
            for function in [
                "git(",
                "outside(",
                "in_a_new(",
                "in_the_persons_name(",
                "as_the_person(",
            ] {
                // Others have a function with this name, which takes one of these.
                if function == "git(" && !in_git {
                    continue;
                }
                let count = calls(text, function);
                if count > 0 {
                    found.push(format!("{name} {function} {count}"));
                }
            }
        }
        found.sort();
        assert_eq!(
            found,
            [
                "flab-core/src/ready.rs in_a_new( 1",
                "flab-core/src/ready.rs in_the_persons_name( 2",
                "flab-core/src/ready.rs outside( 1",
                "flab-core/src/repository.rs in_a_new( 3",
                "flab-core/src/repository.rs in_the_persons_name( 1",
                "flab-core/src/repository.rs outside( 1",
                // For the private repository right after Flab made it, before an engine starts.
                "flab-runner/src/git.rs git( 4",
                "flab-runner/src/git.rs in_the_persons_name( 1",
                "flab-runner/src/git.rs outside( 1",
                // With the run's private repository, and its settings as Flab made them.
                "flab-runner/src/git/checkout.rs git( 2",
                "flab-runner/src/git/elsewhere.rs outside( 5",
                // What a person pressed to commit and to push.
                "flab-runner/src/git/outward.rs as_the_person( 1",
                "flab-runner/src/git/own.rs git( 1",
                "flab-runner/src/git/start.rs git( 2",
                "flab-runner/src/git/strange.rs in_a_new( 1",
                "flab-runner/src/git/strange.rs outside( 5",
                "flab-runner/src/git/trees.rs git( 1",
                "flab-runner/src/git/view.rs git( 1",
                "flab-runner/src/git/view.rs outside( 1",
            ]
        );
    }

    #[test]
    fn a_command_that_goes_into_a_repository_inside_is_refused() {
        let asked = |args: &[&str], is_view: bool| {
            let mut command = git(Path::new("/"));
            command.args(args);
            if is_view {
                command.env("GIT_COMMON_DIR", "/");
            }
            check(&command)
        };
        for args in [
            &["status"][..],
            &["-c", "a.b=c", "--no-pager", "diff", "a", "b"],
            &["diff-files", "--", "--ignore-submodules=dirty"],
            &["diff-index", "--ignore-submodules=untracked", "HEAD"],
        ] {
            asked(args, false).unwrap_err();
            asked(args, true).unwrap_err();
        }
        for args in [
            &["status", "--ignore-submodules=dirty"][..],
            &["diff", "--ignore-submodules=all"],
            &["diff-index", "--cached", "HEAD"],
            &["rev-parse", "status"],
        ] {
            asked(args, false).unwrap();
            asked(args, true).unwrap();
        }
        asked(&["add", "--all"], false).unwrap();
        asked(&["add", "--all"], true).unwrap_err();
    }

    #[test]
    fn what_writes_to_a_log_does_so_as_flab() {
        let check_with = |args: &[&str]| {
            let mut command = git(Path::new("/"));
            command.args(args).env("GIT_COMMON_DIR", "/");
            in_the_persons_name(&mut command);
            check(&command)
        };
        check_with(&["commit-tree", "x"]).unwrap();
        check_with(&["var", "GIT_AUTHOR_IDENT"]).unwrap();
        check_with(&["update-ref", "HEAD", "x"]).unwrap_err();
    }

    #[test]
    fn a_command_that_cannot_go_on_is_stopped() {
        let folder = tempfile::tempdir().unwrap();
        let pipe = folder.path().join("pipe");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &pipe,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
            0,
        )
        .unwrap();
        let mut command = outside(folder.path());
        command.args(["config", "--list", "--file"]).arg(&pipe);
        let error = ask_within(command, None, Duration::from_millis(300)).unwrap_err();
        assert!(error.to_string().contains("didn't finish"), "{error}");
    }

    #[test]
    fn an_answer_has_both_what_was_printed_and_what_was_said() {
        let folder = tempfile::tempdir().unwrap();
        let mut command = outside(folder.path());
        command.args(["hash-object", "--stdin"]);
        let answer = ask(command, Some(b"")).unwrap();
        assert_eq!(answer.code, Some(0));
        assert_eq!(
            answer.printed,
            b"e69de29bb2d1d6434b8b29ae775ad8c2e48c5391\n"
        );
        let mut command = outside(folder.path());
        command.args(["rev-parse", "HEAD"]);
        let error = ask(command, None).unwrap().good().unwrap_err();
        assert!(
            error.to_string().contains("not a git repository"),
            "{error}"
        );
    }
}
