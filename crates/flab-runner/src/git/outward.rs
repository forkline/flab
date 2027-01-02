//! What leaves a conversation at a person's press: a commit in their repository and a push to its
//! remote. See `docs/decisions/0055-where-a-conversation-works.md#out-of-your-computer`.
//!
//! Two kinds of Git work here. A look reads through a [`View`], so nothing of the repository's
//! settings starts. It writes nothing into the repository: what Git writes goes into a folder of its
//! own. A commit and a push are what the person's own `git` would do, with hooks and signing.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::process::Command;

use super::start::{as_the_person, fed, output};
use super::{View, elsewhere};
use crate::{Error, Result, at};

/// How long a commit or a push may take, with the hooks and the signing.
pub const STEP: Duration = Duration::from_secs(5 * 60);
/// How long a question that starts nothing may take.
const QUESTION: Duration = Duration::from_secs(30);
/// Of what a command says, the end that is kept.
const SAID: usize = 8_000;
/// Of what a command prints, as much as is read.
const PRINTED: u64 = 8 * 1024 * 1024;
/// As many changed files are named.
pub const MOST_FILES: usize = 2_000;
/// As many commits of a push are named.
const MOST_COMMITS: usize = 50;
/// What Git runs hooks for when it does what [`Outward::commit`] does.
const COMMIT_HOOKS: &[&str] = &[
    "pre-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "post-index-change",
    "reference-transaction",
];
/// The same for [`Outward::push`]. The last one runs when Git notes what the remote has.
const PUSH_HOOKS: &[&str] = &["pre-push", "reference-transaction"];

/// How a program ended that Flab ran with a limit.
#[derive(Debug)]
pub struct Ran {
    /// None if a signal ended it, also the one that ended it here.
    pub code: Option<i32>,
    /// Flab stopped it, because its time was over.
    pub late: bool,
    pub out: Vec<u8>,
    /// The end of what it said.
    pub err: Vec<u8>,
}

impl Ran {
    pub fn is_good(&self) -> bool {
        self.code == Some(0) && !self.late
    }

    pub fn printed(&self) -> String {
        String::from_utf8_lossy(&self.out).into_owned()
    }

    /// The end of all that it said and printed, without credentials and without what a page or a
    /// terminal could obey.
    pub fn said(&self) -> String {
        let mut all = String::from_utf8_lossy(&self.err).into_owned();
        let printed = String::from_utf8_lossy(&self.out);
        if !printed.trim().is_empty() {
            if !all.is_empty() && !all.ends_with('\n') {
                all.push('\n');
            }
            all.push_str(&printed);
        }
        let all = without_credentials(all.trim());
        let start = all.char_indices().rev().nth(SAID).map_or(0, |(at, _)| at);
        all[start..].replace(
            |c| c != '\n' && c != '\t' && flab_factory::hides_text(c),
            " ",
        )
    }
}

/// Runs a program to its end, or until its time is over. Then it stops that program, which Flab
/// started, and no other. What it started itself may still run.
///
/// It writes into files, so that nobody waits for a program that stays behind and holds a pipe. It
/// leads a group of its own, so that it can't ask a question on Flab's terminal. Flab never signals
/// that group.
pub async fn run(mut command: Command, input: Option<&[u8]>, limit: Duration) -> io::Result<Ran> {
    let mut out = tempfile::tempfile()?;
    let mut err = tempfile::tempfile()?;
    command.stdout(out.try_clone()?).stderr(err.try_clone()?);
    if let Some(input) = input {
        let mut file = tempfile::tempfile()?;
        file.write_all(input)?;
        file.seek(SeekFrom::Start(0))?;
        command.stdin(file);
    } else {
        command.stdin(Stdio::null());
    }
    command.process_group(0).kill_on_drop(true);
    let mut child = spawn(&mut command).await?;
    let (code, late) = if let Ok(status) = tokio::time::timeout(limit, child.wait()).await {
        (status?.code(), false)
    } else {
        // It can only fail for one that has ended by itself meanwhile.
        let _ = child.start_kill();
        child.wait().await?;
        (None, true)
    };
    let mut printed = Vec::new();
    out.seek(SeekFrom::Start(0))?;
    (&mut out).take(PRINTED).read_to_end(&mut printed)?;
    Ok(Ran {
        code,
        late,
        out: printed,
        err: end_of(&mut err, 8 * SAID as u64)?,
    })
}

/// A script that was just written can't be started while another new process still has it open.
async fn spawn(command: &mut Command) -> io::Result<tokio::process::Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(error) if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                tries += 1;
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            started => return started,
        }
    }
}

fn end_of(file: &mut File, most: u64) -> io::Result<Vec<u8>> {
    let length = file.metadata()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(most)))?;
    let mut end = Vec::new();
    file.take(most).read_to_end(&mut end)?;
    Ok(end)
}

/// An address without who signs in there. Of an SSH address, the user stays, who is no secret.
pub fn address(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let scheme_is = |name: &str| scheme.eq_ignore_ascii_case(name);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end);
    // A token can also stand after the path.
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let host = match host.rsplit_once('@') {
        Some((user, host)) if scheme_is("ssh") || scheme_is("git+ssh") => {
            let user = user.split(':').next().unwrap_or_default();
            format!("{user}@{host}")
        }
        Some((_, host)) => host.to_owned(),
        None => host.to_owned(),
    };
    format!("{scheme}://{host}{path}")
}

/// The same for every address in a longer text, such as what a program said.
pub fn without_credentials(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        all.push_str(before);
        let ends = |c: char| c.is_whitespace() || "/?#'\"<>`".contains(c);
        let host = &after[..after.find(ends).unwrap_or(after.len())];
        match host.rsplit_once('@') {
            Some((user, name)) => {
                let ssh = before.ends_with("ssh://");
                let user = user.split(':').next().unwrap_or_default();
                if ssh && !user.is_empty() {
                    all.push_str(user);
                    all.push('@');
                }
                all.push_str(name);
            }
            None => all.push_str(host),
        }
        rest = &after[host.len()..];
    }
    all.push_str(rest);
    all
}

/// The first address of a web page in what a server said, which is where one opens a pull request
/// at most hosts.
pub fn address_in(said: &str) -> Option<String> {
    let of_remote = said.lines().filter_map(|line| line.strip_prefix("remote:"));
    let mut words = of_remote.flat_map(str::split_whitespace);
    words
        .find(|word| {
            let is_web = word.starts_with("https://") || word.starts_with("http://");
            is_web && word.len() < 2_000 && !word.contains(|c: char| "<>\"'`\\".contains(c))
        })
        .map(str::to_owned)
}

/// A repository on GitHub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnGithub {
    /// `owner/name`.
    pub repository: String,
    /// The settings write this one, but send a push to another address.
    pub pushes_elsewhere: bool,
}

/// The repository on GitHub that a push to this remote goes to. Also where its host is only a name
/// in the person's settings of SSH, and where their settings put another address in its place.
pub async fn on_github(remote: &Remote) -> Option<OnGithub> {
    let found = match github_at(&remote.url).await {
        Some(repository) => (repository, false),
        None => (github_at(&remote.written).await?, true),
    };
    Some(OnGithub {
        repository: found.0,
        pushes_elsewhere: found.1,
    })
}

async fn github_at(url: &str) -> Option<String> {
    const HOST: &str = "github.com";
    let address = elsewhere::address_of(url)?;
    let (host, path) = address.split_once('/')?;
    let plain = |part: &str| {
        !matches!(part, "" | "." | "..")
            && !part.starts_with('-')
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let mut parts = path.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if !plain(owner) || !plain(name) {
        return None;
    }
    let github = format!("{HOST}/{path}");
    let is_it =
        host.eq_ignore_ascii_case(HOST) || elsewhere::is_alias(url, &address, &github).await;
    is_it.then(|| format!("{owner}/{name}"))
}

/// A file that is different in the folder.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Differs {
    /// From the top of the repository.
    pub path: String,
    /// `added`, `changed` or `removed`.
    pub change: &'static str,
    /// It is there and its name is one of those that usually hold a secret.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// Its mode and its hash, as Git writes them.
    #[serde(skip)]
    pub content: String,
}

#[derive(Debug, Clone, Default)]
pub struct Status {
    pub files: Vec<Differs>,
    /// How many more there are, which nobody can choose.
    pub more: usize,
    /// The tree that a commit of all of them would have, to tell whether anything changed.
    pub tree: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Commit {
    pub commit: String,
    /// The first line of its message.
    pub title: String,
}

/// What a push would send.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct Outgoing {
    /// How many commits.
    pub count: usize,
    /// The newest first, not all of a long list.
    pub commits: Vec<Commit>,
    /// What they change.
    pub files: Vec<Differs>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remote {
    pub name: String,
    /// Where a push goes, as Git would use it. It can have credentials: never show it.
    pub url: String,
    /// The same as the settings write it, before they put another one in its place.
    pub written: String,
    /// Why a push wouldn't go where `url` says, by the settings. None if it would.
    pub diverted: Option<&'static str>,
}

/// What a remote has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Heads {
    /// Its default branch, if it says one.
    pub default: Option<String>,
    /// The commit of the branch that was asked for, if it has one.
    pub branch: Option<String>,
    /// It has no branch at all, so the first one that is pushed becomes its default.
    pub is_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    /// What Git runs it for, such as `pre-commit`.
    pub name: &'static str,
    /// The setting that it stands in, such as `hook.lint`. None for a file.
    pub setting: Option<String>,
    /// It is a file of the folder that the agent worked in.
    pub of_the_work: bool,
    /// Of its file, or of its settings. Empty for a file that can be started and not read.
    pub hash: String,
}

/// A setting of the repository that names a program which takes part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub setting: String,
    /// Of the value.
    pub hash: String,
}

/// What of the settings a commit or a push would start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Starts {
    pub hooks: Vec<Hook>,
    pub programs: Vec<Program>,
}

/// The repository of a checkout, and the folder whose files would go into it.
pub struct Outward {
    view: View,
    work: PathBuf,
    /// A home of its own, so that a test never reads the settings of whoever runs it.
    #[cfg(test)]
    home: Option<PathBuf>,
}

impl Outward {
    /// `checkout` is a folder of the person's repository. `work` is the top of the files.
    pub async fn open(checkout: &Path, work: &Path) -> Result<Self> {
        let view = View::get(checkout).await?;
        if view.place().top().is_none() {
            return Err(Error::Refused("this repository has no files".into()));
        }
        Ok(Self {
            view,
            work: work.to_owned(),
            #[cfg(test)]
            home: None,
        })
    }

    /// The top of the person's checkout.
    pub fn top(&self) -> &Path {
        self.view.place().folder()
    }

    /// Git as the person has it, in a folder.
    fn person(&self, dir: &Path) -> std::process::Command {
        #[cfg_attr(not(test), expect(unused_mut, reason = "only a test changes it"))]
        let mut command = as_the_person(dir);
        #[cfg(test)]
        if let Some(home) = &self.home {
            command
                .env("HOME", home)
                .env("XDG_CONFIG_HOME", home)
                .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
                .env("GIT_CONFIG_SYSTEM", "/dev/null");
        }
        command
    }

    /// The same at the top of their checkout.
    fn theirs(&self) -> std::process::Command {
        self.person(self.top())
    }

    /// Runs a command of the person's Git that starts nothing, and gives what it printed.
    async fn asks(&self, args: &[&str]) -> Result<Option<String>> {
        let mut command = Command::from(self.theirs());
        command.args(args);
        let ran = run(command, None, QUESTION).await;
        let ran = ran.map_err(|error| Error::Git(error.to_string()))?;
        Ok(ran.is_good().then(|| ran.printed().trim_end().to_owned()))
    }

    async fn reads(&self, args: &[&str]) -> Result<String> {
        let mut command = self.view.git();
        command.args(args);
        output(command).await
    }

    async fn commit_of(&self, name: &str) -> Option<String> {
        let name = format!("{name}^{{commit}}");
        let args = [
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &name,
        ];
        let found = self.reads(&args).await.ok()?;
        Some(found.trim().to_owned())
    }

    /// The commit that the checkout is on.
    pub async fn head(&self) -> Option<String> {
        self.commit_of("HEAD").await
    }

    /// The branch that the checkout is on, if it is on one.
    pub async fn current(&self) -> Option<String> {
        let args = ["symbolic-ref", "--quiet", "--short", "HEAD"];
        let name = self.reads(&args).await.ok()?;
        Some(name.trim().to_owned()).filter(|name| !name.is_empty())
    }

    /// Whether what the checkout is on has this commit already.
    pub async fn in_checkout(&self, commit: &str) -> bool {
        let args = [
            "merge-base",
            "--is-ancestor",
            "--end-of-options",
            commit,
            "HEAD",
        ];
        self.reads(&args).await.is_ok()
    }

    pub async fn tip(&self, branch: &str) -> Option<String> {
        self.commit_of(&format!("refs/heads/{branch}")).await
    }

    pub async fn has(&self, commit: &str) -> bool {
        self.commit_of(commit).await.is_some()
    }

    /// Fails unless this can be the name of a branch.
    pub fn check_branch(branch: &str) -> Result<()> {
        if branch.starts_with('-') || branch == "HEAD" {
            return Err(Error::Invalid(format!(
                "{branch:?} isn't the name of a branch"
            )));
        }
        elsewhere::check_ref(&format!("refs/heads/{branch}"))
    }

    /// The folder in which this branch is checked out, if it is anywhere.
    pub async fn checked_out(&self, branch: &str) -> Result<Option<PathBuf>> {
        let listed = self
            .reads(&["worktree", "list", "--porcelain", "-z"])
            .await?;
        let wanted = format!("branch refs/heads/{branch}");
        let mut folder = None;
        for line in listed.split('\0') {
            if let Some(path) = line.strip_prefix("worktree ") {
                folder = Some(PathBuf::from(path));
            } else if line == wanted {
                return Ok(folder);
            }
        }
        Ok(None)
    }

    /// What the checkout is in the middle of, if anything.
    pub fn unfinished(&self) -> Option<&'static str> {
        let git_dir = self.view.place().git_dir();
        let all = [
            ("MERGE_HEAD", "a merge"),
            ("CHERRY_PICK_HEAD", "a cherry-pick"),
            ("REVERT_HEAD", "a revert"),
            ("rebase-merge", "a rebase"),
            ("rebase-apply", "a rebase"),
        ];
        let found = all.into_iter().find(|(name, _)| {
            let path = git_dir.join(name);
            fs::symlink_metadata(path).is_ok()
        });
        found.map(|(_, what)| what)
    }

    /// What is different in the folder from `parent`, without the files in `skip`.
    pub async fn changed(&self, parent: &str, skip: &BTreeSet<String>) -> Result<Status> {
        let place = tempfile::tempdir().map_err(|error| Error::Git(error.to_string()))?;
        let objects = place.path().join("objects");
        fs::create_dir(&objects).map_err(at(&objects))?;
        let index = place.path().join("index");
        let real = self.view.place().common_dir().join("objects");
        let here = || {
            let mut command = self.view.git_in(&self.work);
            command
                .env("GIT_WORK_TREE", &self.work)
                .env("GIT_INDEX_FILE", &index)
                // A look leaves the repository as it is.
                .env("GIT_OBJECT_DIRECTORY", &objects)
                .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &real);
            command
        };
        let mut read = here();
        read.args(["read-tree", "--end-of-options", parent]);
        output(read).await?;
        let mut refresh = here();
        refresh.args(["update-index", "-q", "--refresh", "--ignore-submodules"]);
        output(refresh).await?;
        let mut differ = here();
        differ.args(["diff-files", "-z", "--name-only", "--no-renames"]);
        differ.arg("--ignore-submodules=all");
        let mut names: BTreeSet<String> = zeros(&output(differ).await?);
        let mut others = here();
        others.args(["ls-files", "-z", "--others", "--exclude-standard"]);
        names.extend(zeros(&output(others).await?));
        // A repository inside this one is listed as a folder.
        names.retain(|name| !name.ends_with('/') && !name.contains('\u{fffd}'));
        names.retain(|name| !skip.contains(name));
        let names: Vec<_> = names.into_iter().collect();
        if !names.is_empty() {
            let mut add = here();
            add.args(["update-index", "--add", "--remove", "-z", "--stdin"]);
            fed(add, &names, &[0]).await?;
        }
        let mut list = here();
        list.args(["diff-index", "--cached", "-z", "--raw", "--no-renames"]);
        list.args(["--ignore-submodules=all", "--end-of-options", parent]);
        let mut files = differences(&output(list).await?);
        let mut write = here();
        write.arg("write-tree");
        let tree = output(write).await?.trim().to_owned();
        let more = files.len().saturating_sub(MOST_FILES);
        files.truncate(MOST_FILES);
        Ok(Status { files, more, tree })
    }

    /// What `tip` has and none of `known` has. Those of them that aren't here are left out. `base`
    /// is where the files are compared from.
    pub async fn outgoing(
        &self,
        tip: &str,
        known: &[String],
        base: Option<&str>,
    ) -> Result<Outgoing> {
        let mut not = Vec::new();
        for name in known {
            if let Some(commit) = self.commit_of(name).await {
                not.push(format!("^{commit}"));
            }
        }
        if not.is_empty()
            && let Some(base) = base
        {
            not.push(format!("^{base}"));
        }
        let mut count = self.view.git();
        count.args(["rev-list", "--count", "--end-of-options", tip]);
        count.args(&not);
        let count = output(count).await?.trim().parse().unwrap_or(0);
        let mut list = self.view.git();
        list.args(["rev-list", "--no-commit-header", "--format=%H%x09%s"]);
        list.arg(format!("--max-count={MOST_COMMITS}"));
        list.args(["--end-of-options", tip]);
        list.args(&not);
        let commits = output(list).await?;
        let commits = commits.lines().filter_map(|line| {
            let (commit, title) = line.split_once('\t')?;
            Some(Commit {
                commit: commit.to_owned(),
                title: title.to_owned(),
            })
        });
        let commits = commits.collect();
        let mut files = Vec::new();
        // The last commit of theirs that is also in the branch.
        let mut from = None;
        for name in not.iter().filter_map(|name| name.strip_prefix('^')) {
            let args = ["merge-base", "--end-of-options", name, tip];
            if let Ok(found) = self.reads(&args).await {
                from = Some(found.trim().to_owned());
                break;
            }
        }
        if let Some(from) = from.filter(|_| count > 0) {
            let mut list = self.view.git();
            list.args(["diff-tree", "-r", "-z", "--raw", "--no-renames"]);
            list.args(["--ignore-submodules=all", "--end-of-options", &from, tip]);
            files = differences(&output(list).await?);
            files.truncate(MOST_FILES);
        }
        Ok(Outgoing {
            count,
            commits,
            files,
        })
    }

    /// Where a push of this branch goes, by the person's settings. None if there is no remote.
    pub async fn remote(&self, branch: &str) -> Result<Option<Remote>> {
        let names = self.asks(&["remote"]).await?.unwrap_or_default();
        let names: Vec<_> = names
            .lines()
            .filter(|name| !name.starts_with('-'))
            .collect();
        let mut wanted = None;
        for key in [
            format!("branch.{branch}.pushRemote"),
            "remote.pushDefault".to_owned(),
            format!("branch.{branch}.remote"),
        ] {
            let found = self.asks(&["config", "--get", &key]).await?;
            if let Some(found) = found.filter(|found| names.contains(&found.as_str())) {
                wanted = Some(found);
                break;
            }
        }
        let name = match wanted {
            Some(name) => name,
            None if names.contains(&"origin") => "origin".to_owned(),
            None => match names.as_slice() {
                [only] => (*only).to_owned(),
                [] => return Ok(None),
                _ => {
                    let message = "the repository has several remotes and none is `origin`. Say \
                                   which one a push goes to with `git config remote.pushDefault`";
                    return Err(Error::Refused(message.into()));
                }
            },
        };
        let urls = self
            .asks(&["remote", "get-url", "--push", "--all", &name])
            .await?
            .unwrap_or_default();
        let mut urls = urls.lines();
        let (Some(url), None) = (urls.next(), urls.next()) else {
            return Err(Error::Refused(format!(
                "the remote {name} doesn't have exactly one address to push to"
            )));
        };
        // An address only for pushes counts instead of the other one.
        let mut written = None;
        for key in ["pushurl", "url"] {
            let key = format!("remote.{name}.{key}");
            written = written.or(self.asks(&["config", "--get", &key]).await?);
        }
        Ok(Some(Remote {
            diverted: self.diverted(url).await?,
            url: url.to_owned(),
            name,
            written: written.unwrap_or_default(),
        }))
    }

    /// The default branch of a remote and what it has under `branch`. Only what signs the person in
    /// counts of their settings, so that a look starts nothing else.
    pub async fn heads(&self, remote: &Remote, branch: &str) -> Result<Heads> {
        Self::check_branch(branch)?;
        let scratch = tempfile::tempdir().map_err(|error| Error::Git(error.to_string()))?;
        let heads = elsewhere::heads(&self.view, &remote.url, scratch.path(), branch).await;
        heads.map_err(|error| Error::Git(without_credentials(&error.to_string())))
    }

    /// The default branch as the checkout last saw it.
    pub async fn last_default(&self, remote: &Remote) -> Option<String> {
        let name = format!("refs/remotes/{}/HEAD", remote.name);
        let args = ["symbolic-ref", "--quiet", "--end-of-options", &name];
        let found = self.reads(&args).await.ok()?;
        let start = format!("refs/remotes/{}/", remote.name);
        found.trim().strip_prefix(&start).map(str::to_owned)
    }

    /// Name and email as a commit would say them. None if Git doesn't know.
    pub async fn identity(&self) -> Option<String> {
        let line = self.asks(&["var", "GIT_COMMITTER_IDENT"]).await.ok()??;
        let end = line.rfind('>')?;
        Some(line[..=end].to_owned())
    }

    /// Whether the person's settings sign each commit.
    pub async fn signs(&self) -> bool {
        let args = ["config", "--type=bool", "--get", "commit.gpgSign"];
        self.asks(&args).await.ok().flatten().as_deref() == Some("true")
    }

    /// What a commit would start, of hooks and of programs that the repository's settings name.
    pub async fn commit_starts(&self) -> Result<Starts> {
        self.starts(COMMIT_HOOKS, &self.work, |setting, signs| {
            let name = setting.name.as_str();
            let of_signing = name.starts_with("gpg.") && ends_with(name, &["program", "command"]);
            is_program(&setting.value)
                && (name == "core.fsmonitor"
                    || (name.starts_with("filter.") && ends_with(name, &["clean", "process"]))
                    || (signs && of_signing))
        })
        .await
    }

    /// What a push would start, and what else the repository's settings say about where it goes,
    /// how, and with whose credentials. The table is in
    /// `docs/decisions/0055-where-a-conversation-works.md#what-the-settings-of-a-repository-can-do-to-a-push`.
    pub async fn push_starts(&self) -> Result<Starts> {
        let args = ["config", "--get", "push.gpgSign"];
        let signs = self.asks(&args).await?;
        let signs = signs.is_some_and(|value| !reads_as_false(&value));
        self.starts(PUSH_HOOKS, self.top(), move |setting, _| {
            let name = setting.name.as_str();
            let of_signing = name.starts_with("gpg.") && ends_with(name, &["program", "command"]);
            matches!(
                name,
                "core.sshcommand"
                    | "core.askpass"
                    | "core.gitproxy"
                    | "ssh.variant"
                    | "push.pushoption"
            ) || name.starts_with("credential.")
                || name.starts_with("protocol.") && name != "protocol.version"
                || name.starts_with("http.") && !is_harmless(setting)
                || signs && of_signing
        })
        .await
    }

    /// Git runs them in `top`. `takes_part` says of a setting whether it does, if commits are
    /// signed or not.
    async fn starts(
        &self,
        events: &[&'static str],
        top: &Path,
        takes_part: impl Fn(&Setting, bool) -> bool,
    ) -> Result<Starts> {
        use std::os::unix::fs::PermissionsExt;
        let set = self
            .asks(&["config", "--type=path", "--get", "core.hooksPath"])
            .await?;
        let folder = match &set {
            Some(path) => top.join(path),
            None => self.view.place().common_dir().join("hooks"),
        };
        let signs = self.signs().await;
        let settings = self.settings().await?;
        let mut starts = Starts::default();
        for &name in events {
            starts.hooks.extend(hooks_in(&settings, name, top));
            let file = folder.join(name);
            let runs = fs::metadata(&file)
                .is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0);
            if runs {
                starts.hooks.push(Hook {
                    name,
                    setting: None,
                    of_the_work: file.starts_with(&self.work),
                    hash: fs::read(&file).map_or_else(|_| String::new(), |bytes| hash(&bytes)),
                });
            }
        }
        for setting in settings {
            if setting.of_the_repository && takes_part(&setting, signs) {
                starts.programs.push(Program {
                    hash: hash_of_started(&setting.value, &setting.value, top),
                    // A name can hold an address, and that can hold who signs in.
                    setting: without_credentials(&setting.name),
                });
            }
        }
        Ok(starts)
    }

    /// Why the settings would take a push to `url` somewhere else than it says. Git puts other
    /// addresses in its place, and takes it for the name of a remote too: its settings
    /// `remote.<url>.*` and, for one without a slash, a file of that name. And a repository can
    /// say which machine stands behind a name, or ask a server for another site.
    async fn diverted(&self, url: &str) -> Result<Option<&'static str>> {
        let settings = self.settings().await?;
        let named = format!("remote.{url}.");
        let common = self.view.place().common_dir();
        let file = !url.contains('/')
            && ["remotes", "branches"]
                .iter()
                .any(|folder| common.join(folder).join(url).exists());
        if file
            || pushed_to(&settings, url) != url
            || settings.iter().any(|one| one.name.starts_with(&named))
        {
            return Ok(Some(
                "the settings of Git would send this push to another address than the one that \
                 was shown",
            ));
        }
        // Only what the repository sets: what the person set for themselves is theirs.
        let of_http = |key: &'static str| {
            settings
                .iter()
                .filter(move |one| one.of_the_repository && is_of_http(&one.name, key))
        };
        if of_http("curloptresolve").next().is_some() {
            return Ok(Some(
                "this repository sets `http.curloptResolve`, which connects to another machine \
                 than the address says",
            ));
        }
        let asks_for_another = of_http("extraheader").any(|one| {
            let name = one.value.split([':', ';']).next().unwrap_or_default();
            name.trim().eq_ignore_ascii_case("host")
        });
        Ok(asks_for_another.then_some(
            "this repository sets a `Host` header with `http.extraHeader`, which asks the server \
             for another site than the address says",
        ))
    }

    /// All settings as the person's Git has them in this repository, in their order.
    async fn settings(&self) -> Result<Vec<Setting>> {
        let args = ["config", "--list", "-z", "--includes", "--show-scope"];
        let listed = self.asks(&args).await?.unwrap_or_default();
        let mut words = listed.split_terminator('\0');
        let mut all = Vec::new();
        while let (Some(scope), Some(setting)) = (words.next(), words.next()) {
            // One without a value counts as on.
            let (name, value) = setting.split_once('\n').unwrap_or((setting, "true"));
            all.push(Setting {
                name: name.to_owned(),
                value: value.to_owned(),
                of_the_repository: matches!(scope, "local" | "worktree"),
            });
        }
        Ok(all)
    }

    /// Commits the files of the work onto `branch`, as the person's `git commit` would. `parent` is
    /// the tip of the branch, or where a new one begins. `switch` puts the checkout on the branch
    /// afterwards, and `in_place` says that the work is the checkout itself.
    pub async fn commit(&self, new: &NewCommit<'_>, limit: Duration) -> Result<Done> {
        Self::check_branch(new.branch)?;
        let place = self.view.place();
        place.still()?;
        let scratch = tempfile::tempdir().map_err(|error| Error::Git(error.to_string()))?;
        let git_dir = scratch.path().join("gitdir");
        fs::create_dir(&git_dir).map_err(at(&git_dir))?;
        let head = git_dir.join("HEAD");
        let branch = format!("refs/heads/{}", new.branch);
        fs::write(&head, format!("ref: {branch}\n")).map_err(at(&head))?;
        // With this, Git takes the rest from the repository, as for a worktree.
        let common = git_dir.join("commondir");
        fs::write(&common, place.common_dir().as_os_str().as_encoded_bytes())
            .map_err(at(&common))?;
        let message = scratch.path().join("message");
        fs::write(&message, new.message).map_err(at(&message))?;
        // The files of the work, with an index of its own and this branch, but everything else is
        // the repository: its settings, hooks, branches and objects. So a hook that takes long, or
        // one that Flab stops, leaves no lock on the checkout.
        let there = |args: &[&str]| {
            let mut command = self.person(&self.work);
            command
                .env("GIT_DIR", &git_dir)
                .env("GIT_WORK_TREE", &self.work)
                .env("GIT_INDEX_FILE", git_dir.join("index"))
                .env("GIT_LITERAL_PATHSPECS", "1")
                .args(args);
            Command::from(command)
        };
        let zero = "0".repeat(new.parent.len());
        let tip = self.tip(new.branch).await;
        match &tip {
            Some(tip) if tip != new.parent => {
                return Err(Error::Refused(format!(
                    "the branch {} moved since you looked",
                    new.branch
                )));
            }
            Some(_) => {}
            None => {
                must(
                    there(&["update-ref", &branch, new.parent, &zero]),
                    None,
                    limit,
                )
                .await?;
            }
        }
        // A branch that was made for this goes again if nothing is committed.
        let forget = async || {
            if tip.is_none() {
                let args = ["update-ref", "-d", &branch, new.parent];
                let _ = run(there(&args), None, QUESTION).await;
            }
        };
        let names: Vec<_> = new.files.iter().map(|file| file.path.clone()).collect();
        let prepared = async {
            must(there(&["read-tree", "HEAD"]), None, limit).await?;
            let mut add = there(&["add", "--all", "--pathspec-from-file=-"]);
            add.arg("--pathspec-file-nul");
            must(add, Some(&zero_ended(&names)), limit).await?;
            let mut list = there(&["diff-index", "--cached", "-z", "--raw", "--no-renames"]);
            list.args(["--ignore-submodules=all", "--end-of-options", new.parent]);
            let listed = run(list, None, QUESTION).await;
            let listed = listed.map_err(|error| Error::Git(error.to_string()))?;
            if !listed.is_good() {
                return Err(Error::Git(listed.said()));
            }
            self.is_as_seen(new, &differences(&listed.printed())).await
        };
        if let Err(error) = prepared.await {
            forget().await;
            return Err(error);
        }
        // Git's housekeeping would go on in the background, in a folder that goes away.
        let mut commit = there(&["-c", "maintenance.auto=false", "-c", "gc.auto=0"]);
        commit.args(["commit", "--quiet"]);
        commit.arg("--file").arg(&message);
        let ran = run(commit, None, limit).await;
        let ran = ran.map_err(|error| Error::Git(error.to_string()));
        let now = self.tip(new.branch).await;
        let made = now.clone().filter(|now| now != new.parent);
        let ran = match ran {
            Ok(ran) => ran,
            Err(error) => {
                forget().await;
                return Err(error);
            }
        };
        let Some(made) = made else {
            forget().await;
            let said = ran.said();
            let why = if ran.late {
                format!(
                    "The commit didn't finish within {}, so Flab stopped Git. This happens when a \
                     signing asks for a password or for a key to be touched, and when a hook waits \
                     for something. What they started may still run. Nothing was committed",
                    words(limit)
                )
            } else {
                "Git made no commit".to_owned()
            };
            return Ok(Done {
                ok: false,
                commit: None,
                said: if said.is_empty() {
                    why
                } else {
                    format!("{why}\n\n{said}")
                },
            });
        };
        let mut said = ran.said();
        if ran.late {
            said = format!("The commit is made. A hook after it didn't finish in time\n\n{said}");
        }
        if new.in_place {
            let mut follow = Vec::new();
            if new.switch {
                let mut command = Command::from(self.theirs());
                command.args(["symbolic-ref", "HEAD", &branch]);
                follow.push(must(command, None, QUESTION).await);
            }
            // The checkout's own index still has the files as they were before.
            let mut command = Command::from(self.theirs());
            command.env("GIT_LITERAL_PATHSPECS", "1");
            command.args(["reset", "--quiet", "--pathspec-from-file=-"]);
            command.arg("--pathspec-file-nul");
            follow.push(must(command, Some(&zero_ended(&names)), QUESTION).await);
            for error in follow.into_iter().filter_map(Result::err) {
                said = format!(
                    "The commit is made, but your checkout didn't follow: {error}\n\n{said}"
                );
            }
        }
        place.still()?;
        Ok(Done {
            ok: true,
            commit: Some(made),
            said: said.trim().to_owned(),
        })
    }

    /// Fails if Git added something else than what was looked at, so that nothing goes along that
    /// was written into the folder meanwhile.
    async fn is_as_seen(&self, new: &NewCommit<'_>, added: &[Differs]) -> Result<()> {
        let changed = || {
            let message = "the files changed while the commit was made. Look again";
            Err(Error::Refused(message.to_owned()))
        };
        let seen = |path: &str| new.files.iter().find(|file| file.path == path);
        let mut odd = Vec::new();
        for file in added {
            match seen(&file.path) {
                None => return changed(),
                Some(seen) if seen.content != file.content => odd.push(seen),
                Some(_) => {}
            }
        }
        if odd.is_empty() {
            return Ok(());
        }
        // The person's Git may write a file in another way than it is in the folder, such as one
        // that Git LFS keeps. Then the folder is what has to be as it was.
        let now = self.changed(new.parent, new.skip).await?.files;
        let is_same = |seen: &&Differs| now.contains(*seen);
        if odd.iter().all(is_same) {
            Ok(())
        } else {
            changed()
        }
    }

    /// Pushes `commit` to `branch` of the remote, as the person's `git push` would. Never with
    /// force, and to the address in `remote`, whatever the settings say by now.
    pub async fn push(
        &self,
        remote: &Remote,
        branch: &str,
        commit: &str,
        limit: Duration,
    ) -> Result<Done> {
        Self::check_branch(branch)?;
        // Again right before: what was looked at may be old.
        if let Some(why) = self.diverted(&remote.url).await? {
            return Err(Error::Refused(format!("{why}. Push in a terminal")));
        }
        let mut command = Command::from(self.theirs());
        command.args(["push", "--porcelain", "--no-follow-tags"]);
        command.args(["--no-recurse-submodules", "--end-of-options", &remote.url]);
        command.arg(format!("{commit}:refs/heads/{branch}"));
        let ran = run(command, None, limit).await;
        let ran = ran.map_err(|error| Error::Git(error.to_string()))?;
        let said = ran.said().replace(&remote.url, &address(&remote.url));
        let said = if ran.late {
            format!(
                "The push didn't finish within {}, so Flab stopped Git. This happens when signing in \
                 asks for something, and when a hook waits. Look at the remote before you try again: \
                 it may have arrived\n\n{said}",
                words(limit)
            )
        } else {
            said
        };
        if ran.is_good() {
            self.note(remote, branch, commit).await;
        }
        Ok(Done {
            ok: ran.is_good(),
            commit: Some(commit.to_owned()),
            said,
        })
    }

    /// Notes what the remote has now, as Git does after a push to a remote by its name. Nothing
    /// depends on it: the next fetch says the same.
    async fn note(&self, remote: &Remote, branch: &str, commit: &str) {
        let name = &remote.name;
        let fetched = format!("remote.{name}.fetch");
        let usual = format!("+refs/heads/*:refs/remotes/{name}/*");
        let fetched = self.asks(&["config", "--get-all", &fetched]).await;
        if fetched.is_ok_and(|found| found.as_deref() == Some(&usual)) {
            let of_remote = format!("refs/remotes/{name}/{branch}");
            let args = ["update-ref", "-m", "update by push", &of_remote, commit];
            let _ = self.asks(&args).await;
        }
    }
}

struct Setting {
    name: String,
    value: String,
    /// Not of the person or the computer.
    of_the_repository: bool,
}

/// The address that Git puts in the place of `url` for a push.
fn pushed_to(settings: &[Setting], url: &str) -> String {
    let put = |end: &str| {
        let all = settings.iter().filter_map(|one| {
            let base = one.name.strip_prefix("url.")?.strip_suffix(end)?;
            Some((base, url.strip_prefix(one.value.as_str())?))
        });
        // The longest one counts.
        let found = all.min_by_key(|(_, rest)| rest.len())?;
        Some(format!("{}{}", found.0, found.1))
    };
    let found = put(".pushinsteadof").or_else(|| put(".insteadof"));
    found.unwrap_or_else(|| url.to_owned())
}

/// Whether a setting is `http.<key>` or `http.<url>.<key>`, without regard to case.
fn is_of_http(name: &str, key: &str) -> bool {
    let (section, rest) = name.split_once('.').unwrap_or_default();
    let last = rest.rsplit('.').next().unwrap_or_default();
    section.eq_ignore_ascii_case("http") && last.eq_ignore_ascii_case(key)
}

/// As Git reads a setting that says yes or no, where an empty one says no.
fn reads_as_false(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    matches!(value.as_str(), "" | "false" | "no" | "off" | "0")
}

/// The few settings under `http.` that change nothing of where a push goes or who gets what.
fn is_harmless(setting: &Setting) -> bool {
    let checks = matches!(
        setting.value.to_ascii_lowercase().as_str(),
        "true" | "yes" | "on" | "1"
    );
    is_of_http(&setting.name, "postbuffer") || is_of_http(&setting.name, "sslverify") && checks
}

/// Whether a value that can name a program does.
fn is_program(value: &str) -> bool {
    !matches!(value, "" | "true" | "false")
}

/// A hash of what is set, and of the file that the command begins with, if there is one in `top`
/// or by its whole path. So a file that is rewritten counts as another one.
fn hash_of_started(set: &str, command: &str, top: &Path) -> String {
    let first = command.trim_start_matches('!').split_whitespace().next();
    let file = first.map(|first| top.join(first));
    let file = file.filter(|file| file.is_file());
    let mut all = set.as_bytes().to_vec();
    if let Some(bytes) = file.and_then(|file| fs::read(file).ok()) {
        all.push(0);
        all.extend(bytes);
    }
    hash(&all)
}

fn ends_with(name: &str, ends: &[&str]) -> bool {
    let end = name.rsplit('.').next().unwrap_or_default();
    ends.iter().any(|one| end.ends_with(one))
}

/// The hooks that settings name for `event`: `hook.<name>.event` and `hook.<name>.command`. Only a
/// newer Git knows them.
fn hooks_in(settings: &[Setting], event: &'static str, top: &Path) -> Vec<Hook> {
    let mut all: Vec<Hook> = Vec::new();
    for setting in settings {
        let Some(name) = setting.name.strip_suffix(".event") else {
            continue;
        };
        let is_known = all.iter().any(|one| one.setting.as_deref() == Some(name));
        if !name.starts_with("hook.") || setting.value != event || is_known {
            continue;
        }
        let its_own = settings.iter().filter_map(|one| {
            let end = one.name.strip_prefix(name)?.strip_prefix('.')?;
            Some((end, one.value.as_str()))
        });
        let its_own: Vec<_> = its_own.collect();
        let last = |wanted: &str| {
            let found = its_own.iter().rfind(|(end, _)| *end == wanted);
            found.map(|(_, value)| value.to_lowercase())
        };
        // An empty one takes back those before it.
        let events = its_own.iter().filter(|(end, _)| *end == "event");
        let events: Vec<_> = events.map(|(_, value)| *value).collect();
        let events = events.rsplit(|value| value.is_empty()).next();
        let is_on = events.is_some_and(|events| events.contains(&event));
        let enabled = last("enabled").unwrap_or_default();
        if is_on && !matches!(enabled.as_str(), "false" | "no" | "off" | "0") {
            all.push(Hook {
                name: event,
                setting: Some(name.to_owned()),
                of_the_work: false,
                hash: {
                    let command = its_own.iter().rfind(|(end, _)| *end == "command");
                    let command = command.map_or("", |(_, value)| *value);
                    hash_of_started(&format!("{its_own:?}"), command, top)
                },
            });
        }
    }
    all
}

/// What [`Outward::commit`] is to do.
pub struct NewCommit<'a> {
    pub branch: &'a str,
    pub parent: &'a str,
    /// As [`Outward::changed`] found them, which leaves out `skip`.
    pub files: &'a [Differs],
    pub skip: &'a BTreeSet<String>,
    pub message: &'a str,
    /// The work is the person's own checkout, whose index has to follow.
    pub in_place: bool,
    /// The checkout is on another branch, and goes to this one.
    pub switch: bool,
}

/// How a commit or a push ended.
#[derive(Debug, Clone)]
pub struct Done {
    pub ok: bool,
    pub commit: Option<String>,
    /// What Git, the hooks and the remote said.
    pub said: String,
}

async fn must(command: Command, input: Option<&[u8]>, limit: Duration) -> Result<()> {
    let ran = run(command, input, limit).await;
    let ran = ran.map_err(|error| Error::Git(error.to_string()))?;
    if ran.is_good() {
        return Ok(());
    }
    Err(Error::Git(if ran.late {
        format!("it didn't finish within {}", words(limit))
    } else {
        ran.said()
    }))
}

fn words(limit: Duration) -> String {
    match limit.as_secs() {
        seconds if seconds >= 120 => format!("{} minutes", seconds / 60),
        1 => "1 second".to_owned(),
        seconds => format!("{seconds} seconds"),
    }
}

fn zero_ended(names: &[String]) -> Vec<u8> {
    let mut all = Vec::new();
    for name in names {
        all.extend_from_slice(name.as_bytes());
        all.push(0);
    }
    all
}

fn zeros(listed: &str) -> BTreeSet<String> {
    listed.split_terminator('\0').map(str::to_owned).collect()
}

/// The answer of `--raw -z` without renames: `:<mode> <mode> <hash> <hash> <letter>`, and the path.
fn differences(listed: &str) -> Vec<Differs> {
    let mut words = listed.split_terminator('\0');
    let mut all = Vec::new();
    while let (Some(about), Some(path)) = (words.next(), words.next()) {
        let mut about = about.split(' ').skip(1);
        let mode = about.next().unwrap_or_default();
        let hash = about.nth(1).unwrap_or_default();
        let change = match about.next().and_then(|letter| letter.chars().next()) {
            Some('A') => "added",
            Some('D') => "removed",
            _ => "changed",
        };
        let name = path.rsplit('/').next().unwrap_or(path);
        all.push(Differs {
            path: path.to_owned(),
            change,
            private: change != "removed" && flab_factory::is_private_name(name),
            content: format!("{mode} {hash}"),
        });
    }
    all
}

fn hash(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests;
