//! From a conversation to a pull request: commit, push, open it, read its checks and comments, and
//! send what failed to the agent. Each step is a press of a person on Flab's page, and Flab never
//! merges. See `docs/decisions/0055-where-a-conversation-works.md#out-of-your-computer`.
//!
//! What a press does is what the person saw: a look gives a stamp for each step, and the press sends
//! it back. If the branch, the remote or the files changed since, the stamp differs and nothing
//! happens. Each step is written into the conversation's folder when it begins and when it ends.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, OpenOptions};
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flab_runner::asker::{Asker, Through, Who};
use flab_runner::git::outward::{
    self, Differs, Heads, NewCommit, Outgoing, Outward, Remote, Starts,
};
use flab_runner::talk::{self, Card, Place};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::process::Command;

use crate::removal::copy_removed;
use crate::tickets::clean;
use crate::{Conversation, Core, Error, NewMessage, Result};

/// The steps of a conversation, one line when one begins and one when it ends.
const STEPS: &str = "outward.jsonl";
/// Held while a step of the conversation runs.
const LOCK: &str = flab_runner::talk::STEP_LOCK;
/// What the page showed of the checks the last time.
const CHECKS: &str = "checks.json";

const LONGEST_MESSAGE: usize = 20_000;
const LONGEST_TITLE: usize = 250;
const LONGEST_BODY: usize = 60_000;
/// How long `gh` may take to answer a question, and to open a pull request.
const GH: Duration = Duration::from_secs(60);

/// How long the checks of a pull request are read again by themselves, after a press.
const WATCH: i64 = 30 * 60;
/// The first wait, which doubles each time up to the longest.
const FIRST_WAIT: u64 = 30;
const LONGEST_WAIT: u64 = 5 * 60;
/// Two presses closer than this read once.
const BETWEEN_PRESSES: i64 = 5;
const MOST_CHECKS: usize = 100;
const MOST_COMMENTS: usize = 30;
const LONGEST_COMMENT: usize = 4_000;
/// Of a check that failed, the last lines.
const LOG_LINES: usize = 40;
const LONGEST_LINE: usize = 400;
const LONGEST_LOG: usize = 6_000;
/// In bytes, of what goes to the agent about one check or comment.
const LONGEST_CARD: usize = 16 * 1024;
const MOST_LOGS: usize = 5;
/// As many things go to the agent with one press, as there can be cards.
const MOST_ITEMS: usize = 10;

/// Only a person, on Flab's own page: no tool, agent or run, no program with the token, and nothing
/// that Flab does by itself, such as a wish that somebody saved.
fn may_push(by: &Asker) -> Result<()> {
    if by.who == Who::Person && by.through == Some(Through::Page) {
        return Ok(());
    }
    Err(Error::NotAllowed(
        "only a person on Flab's page can commit, push and open a pull request".to_owned(),
    ))
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewGitLook {
    /// By default the one of the last step, and else one that Flab proposes.
    pub branch: Option<String>,
    /// Asks neither the remote nor `gh`, so that a page can do it by itself. It names the remote
    /// as the settings have it. With what it says, only a commit can be pressed.
    pub only_here: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCommitPress {
    pub branch: String,
    /// Some of the `files` of the look.
    pub files: Vec<String>,
    pub message: String,
    /// `seen.commit` of the look.
    pub seen: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPush {
    pub branch: String,
    /// `seen.push` of the look.
    pub seen: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewPullRequest {
    pub branch: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub draft: bool,
    /// `seen.pull_request` of the look.
    pub seen: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewChecks {
    /// The person asked, which reads them again and begins the time in which they are read again by
    /// themselves.
    pub press: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFailures {
    /// The ids of checks and comments, as the last read had them.
    pub items: Vec<String>,
    /// The person's own words. Without any, Flab's short ones.
    #[serde(default)]
    pub text: String,
    /// As for any message.
    pub key: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitLook {
    /// The person's repository on this computer.
    pub folder: PathBuf,
    /// `copy` or `folder`.
    pub place: &'static str,
    /// The branch that a commit goes to and a push sends.
    pub branch: String,
    /// The branch that the checkout is on, for a conversation that works in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current: Option<String>,
    pub new_branch: bool,
    /// The branch has commits from a private copy that the person's checkout hasn't.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bring: bool,
    /// The default branch of the remote, which a pull request goes into.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<RemoteAbout>,
    /// Why the remote couldn't be asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_problem: Option<String>,
    /// What isn't committed to the branch.
    pub files: Vec<Differs>,
    pub more_files: usize,
    /// What a push would send.
    pub outgoing: Outgoing,
    /// The remote's branch has commits that this one hasn't, so a push would be refused.
    pub behind: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<PullRequest>,
    /// Why nobody knows whether there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pull_request_problem: Option<String>,
    /// To begin a commit message and a pull request with.
    pub title: String,
    /// Who a commit would say it is from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    pub signs: bool,
    /// What a commit and a push would start.
    pub hooks: Vec<HookAbout>,
    /// Settings of the repository, not of the person, whose program takes part, such as
    /// `core.sshcommand`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<String>,
    /// Of what is set for each of them, and of its file, so that a change between two steps shows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub program_hashes: Vec<String>,
    /// Why there is no commit, no push or no pull request to press. Missing where there is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_push: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_pull_request: Option<String>,
    pub seen: Seen,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteAbout {
    pub name: String,
    /// Without who signs in there.
    pub address: String,
    /// `owner/name` on GitHub. Missing for another host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<String>,
    /// The settings send a push to `address`, which isn't the repository in `github`.
    #[serde(skip_serializing_if = "is_false")]
    pub pushes_elsewhere: bool,
    /// It has no branch, so the first one that is pushed becomes its default.
    #[serde(skip_serializing_if = "is_false")]
    pub is_empty: bool,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes it so")]
fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HookAbout {
    pub name: &'static str,
    /// The setting that it stands in, such as `hook.lint`. Missing for a file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    /// It is a file of the folder that the agent worked in.
    pub of_the_work: bool,
    /// Of what it runs, so that a hook that was rewritten between two steps shows.
    pub hash: String,
}

/// What a press sends back, so that nothing else happens than what was shown.
#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub commit: String,
    pub push: String,
    pub pull_request: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PullRequest {
    pub number: u64,
    pub url: String,
    pub title: String,
    /// `open`, `closed` or `merged`.
    pub state: String,
    pub draft: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Commit,
    Push,
    PullRequest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    #[default]
    Running,
    Done,
    Failed,
    /// Flab stopped while it ran. Nobody knows how far it came, and Flab doesn't try again.
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: String,
    pub kind: StepKind,
    pub at: Timestamp,
    pub by: Asker,
    pub branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// The files of a commit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    #[serde(default)]
    pub state: StepState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    /// What Git, the hooks, the remote or `gh` answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The pull request, or where the server says one opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// The second line of a step.
#[derive(Serialize, Deserialize)]
struct Ended {
    ends: String,
    at: Timestamp,
    ok: bool,
    #[serde(default)]
    commit: Option<String>,
    #[serde(default)]
    said: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Default)]
struct Outcome {
    ok: bool,
    commit: Option<String>,
    said: String,
    url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Check {
    pub id: String,
    pub name: String,
    /// `passed`, `failed`, `pending` or `skipped`.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The last lines of one that failed. Somebody else's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub author: String,
    /// Somebody else's text, cut.
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Checks {
    /// Missing if the branch has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull_request: Option<PullRequest>,
    pub checks: Vec<Check>,
    /// The newest last.
    pub comments: Vec<Comment>,
    pub more_comments: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_at: Option<Timestamp>,
    /// Read them again in this many seconds. Missing once the time for that is over: only a press
    /// reads then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again_after: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct StoredChecks {
    checks: Checks,
    /// Until when they are read again without a press.
    until: Option<Timestamp>,
    wait: u64,
}

/// A conversation as far as this is about it.
struct Of {
    conversation: Conversation,
    dir: PathBuf,
    git: Outward,
    /// Where a private copy began. None for the person's own folder.
    copy: Option<String>,
    /// The ignored files that went along, which never go back.
    skip: BTreeSet<String>,
    title: String,
}

/// What is known without the remote.
struct Local {
    branch: String,
    current: Option<String>,
    parent: String,
    tip: Option<String>,
    /// This conversation made the branch, or the person's checkout is on it.
    ours: bool,
    status: outward::Status,
    no_commit: Option<String>,
}

struct Far {
    remote: Remote,
    heads: Heads,
    /// The default branch, also as the checkout last saw it.
    base: Option<String>,
    problem: Option<String>,
}

impl Far {
    fn is_default(&self, branch: &str) -> bool {
        self.base.as_deref() == Some(branch)
    }
}

fn stamp(of: &Value) -> String {
    let hash = Sha256::digest(of.to_string().as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What a press would start, so that one that changed since the look isn't started.
fn started(starts: &Starts) -> Value {
    let hooks = starts.hooks.iter();
    let hooks = hooks.map(|one| json!([one.name, one.setting, one.hash]));
    let programs = starts.programs.iter();
    let programs = programs.map(|one| json!([one.setting, one.hash]));
    hooks.chain(programs).collect()
}

fn changed_since() -> Error {
    Error::Conflict(
        "something changed since you looked: the branch, the remote, a hook or the files. Look \
         again"
            .to_owned(),
    )
}

/// A branch name out of a title.
fn slug(title: &str, id: &str) -> String {
    let words = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty());
    let mut name = String::new();
    for word in words {
        if name.len() + word.len() > 40 {
            break;
        }
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(&word.to_ascii_lowercase());
    }
    if name.is_empty() {
        name = format!("conversation-{}", id.chars().take(8).collect::<String>());
    }
    format!("flab/{name}")
}

impl Core {
    async fn outward_of(&self, id: &str) -> Result<Of> {
        let dir = self.conversation_folder(id)?;
        let conversation = self.conversation(id)?;
        let none = |why: &str| Error::Conflict(why.to_owned());
        if conversation.summary.closing.is_some() || copy_removed(&dir).is_some() {
            return Err(none(
                "the conversation is being removed, or its private copy is gone",
            ));
        }
        let Some(more) = &conversation.more else {
            return Err(none("Flab can't read this conversation"));
        };
        let (checkout, work, copy, skip) = match &more.place {
            Place::Copy {
                repository,
                commit,
                included,
                ..
            } => {
                let work = dir.join("worktree");
                if !work.is_dir() {
                    return Err(none("there is no private copy yet"));
                }
                let skip = included.iter().cloned().collect();
                (repository.clone(), work, Some(commit.clone()), skip)
            }
            Place::Folder {
                path,
                top: Some(top),
                git,
                ..
            } => {
                let now = talk::repository_of(path).await;
                if now.map(|(top, git)| (top, Some(git))) != Some((top.clone(), git.clone())) {
                    return Err(none(
                        "the folder isn't the repository any more that it was when the \
                         conversation began",
                    ));
                }
                (top.clone(), top.clone(), None, BTreeSet::new())
            }
            Place::Folder { .. } | Place::Empty => {
                return Err(none("this conversation doesn't work in a Git repository"));
            }
        };
        let git = Outward::open(&checkout, &work).await?;
        let title = conversation.summary.title.clone();
        Ok(Of {
            conversation,
            dir,
            git,
            copy,
            skip,
            title,
        })
    }

    /// The branches that this conversation made, with their commits.
    fn made_here(of: &Of) -> Vec<(String, String)> {
        // Only a commit makes a branch the conversation's: a push or a pull request takes one.
        let steps = steps(&of.dir).into_iter();
        let steps = steps.filter(|step| step.kind == StepKind::Commit);
        let steps = steps.filter_map(|step| Some((step.branch, step.commit?)));
        let kept = of.conversation.more.iter().flat_map(|more| &more.branches);
        let kept = kept.filter_map(|asked| {
            let made = asked.branch.as_ref()?;
            Some((made.name.clone(), made.commit.clone()))
        });
        kept.chain(steps).collect()
    }

    async fn proposed(&self, of: &Of, wanted: Option<&str>) -> Result<String> {
        if let Some(branch) = wanted {
            Outward::check_branch(branch)?;
            return Ok(branch.to_owned());
        }
        let made = Self::made_here(of);
        if let Some((branch, _)) = made.last() {
            return Ok(branch.clone());
        }
        if of.copy.is_none()
            && let Some(current) = of.git.current().await
        {
            let default = match of.git.remote(&current).await {
                Ok(Some(remote)) => of.git.last_default(&remote).await,
                _ => None,
            };
            let is_default = match default {
                Some(default) => default == current,
                None => current == "main" || current == "master",
            };
            if !is_default {
                return Ok(current);
            }
        }
        let name = slug(&of.title, &of.conversation.summary.reference.id);
        for number in 1..10 {
            let name = if number == 1 {
                name.clone()
            } else {
                format!("{name}-{number}")
            };
            if of.git.tip(&name).await.is_none() {
                return Ok(name);
            }
        }
        Ok(name)
    }

    async fn local(of: &Of, branch: String) -> Result<Local> {
        let tip = of.git.tip(&branch).await;
        let made = tip.as_ref().is_some_and(|tip| {
            let made = Self::made_here(of);
            made.iter()
                .any(|(name, commit)| *name == branch && commit == tip)
        });
        let summary = &of.conversation.summary;
        let more = of.conversation.more.as_ref();
        let works = matches!(
            summary.state,
            Some(talk::State::Working | talk::State::Asking)
        ) || more.is_some_and(|more| !more.waiting.is_empty());
        let mut no_commit = None;
        let (current, ours, start) = if let Some(start) = &of.copy {
            if tip.is_some() && !made {
                no_commit = Some(format!(
                    "there is a branch {branch} already, which this conversation didn't make or \
                     which moved since. Choose another name"
                ));
            } else if let Some(folder) = of.git.checked_out(&branch).await? {
                no_commit = Some(format!(
                    "{branch} is checked out in {}, which a commit would change under you",
                    folder.display()
                ));
            }
            (None, made, Some(start.clone()))
        } else {
            let current = of.git.current().await;
            let on_it = current.as_deref() == Some(branch.as_str());
            if let Some(what) = of.git.unfinished() {
                no_commit = Some(format!(
                    "the checkout is in the middle of {what}. Finish that in a terminal"
                ));
            } else if !on_it && tip.is_some() {
                no_commit = Some(format!(
                    "the branch {branch} is there already, and your checkout isn't on it. Choose a \
                     new name"
                ));
            }
            (current, on_it || made, of.git.head().await)
        };
        let Some(start) = start else {
            return Err(Error::Conflict(
                "the repository has no commit yet".to_owned(),
            ));
        };
        // A branch of somebody else is no start to compare with.
        let parent = tip.clone().filter(|_| ours).unwrap_or(start);
        let status = of.git.changed(&parent, &of.skip).await?;
        let no_commit = no_commit.or_else(|| {
            if works {
                Some("the agent works, or a message waits, and the files could change".to_owned())
            } else if status.files.is_empty() {
                Some("there is nothing to commit".to_owned())
            } else {
                None
            }
        });
        Ok(Local {
            branch,
            current,
            parent,
            tip,
            ours,
            status,
            no_commit,
        })
    }

    async fn far(of: &Of, branch: &str) -> Result<Option<Far>> {
        let Some(remote) = of.git.remote(branch).await? else {
            return Ok(None);
        };
        let (heads, problem) = match of.git.heads(&remote, branch).await {
            Ok(heads) => (heads, None),
            Err(error) => (Heads::default(), Some(error.to_string())),
        };
        let base = match &heads.default {
            Some(default) => Some(default.clone()),
            None => of.git.last_default(&remote).await,
        };
        Ok(Some(Far {
            remote,
            heads,
            base,
            problem,
        }))
    }

    fn commit_seen(local: &Local, starts: &Starts) -> String {
        stamp(&json!([
            local.branch,
            local.parent,
            local.current,
            local.status.tree,
            local.status.files,
            started(starts),
        ]))
    }

    fn push_seen(branch: &str, tip: Option<&str>, far: Option<&Far>, starts: &Starts) -> String {
        let far = far.map(|far| {
            let (remote, heads) = (&far.remote, &far.heads);
            json!([
                remote.name,
                remote.url,
                far.base,
                heads.branch,
                heads.is_empty
            ])
        });
        stamp(&json!([branch, tip, far, started(starts)]))
    }

    fn request_seen(branch: &str, tip: Option<&str>, github: Option<&str>, far: &Far) -> String {
        stamp(&json!([branch, tip, github, far.base]))
    }

    fn no_push(local: &Local, far: Option<&Far>) -> Option<String> {
        let branch = &local.branch;
        let Some(far) = far else {
            return Some("the repository has no remote to push to".to_owned());
        };
        if let Some(why) = far.remote.diverted {
            return Some(format!("{why}. Push in a terminal"));
        }
        if let Some(problem) = &far.problem {
            return Some(format!("the remote couldn't be asked: {problem}"));
        }
        let name = &far.remote.name;
        if far.is_default(branch) {
            return Some(format!(
                "{branch} is the default branch of {name}, which Flab never pushes to"
            ));
        }
        if far.base.is_none() && !far.heads.is_empty {
            return Some(format!(
                "{name} doesn't say which branch is its default, and Flab never pushes to that \
                 one. Push {branch} in a terminal"
            ));
        }
        let Some(tip) = &local.tip else {
            return Some("commit first".to_owned());
        };
        if !local.ours {
            return Some(format!(
                "this conversation didn't make {branch}, or it moved since. Push it in a terminal"
            ));
        }
        (far.heads.branch.as_ref() == Some(tip)).then(|| "the remote has all of it".to_owned())
    }

    /// Everything that a press would do, and what keeps it from being pressed. Changes nothing.
    pub async fn git_look(&self, id: &str, new: NewGitLook, by: &Asker) -> Result<GitLook> {
        may_push(by)?;
        let of = self.outward_of(id).await?;
        let branch = self.proposed(&of, new.branch.as_deref()).await?;
        let local = Self::local(&of, branch.clone()).await?;
        let far = match new.only_here {
            true => None,
            false => Self::far(&of, &branch).await?,
        };
        let (remote, base) = match &far {
            Some(far) => (Some(far.remote.clone()), far.base.clone()),
            None if new.only_here => match of.git.remote(&branch).await? {
                Some(remote) => {
                    let base = of.git.last_default(&remote).await;
                    (Some(remote), base)
                }
                None => (None, None),
            },
            None => (None, None),
        };
        let github = match &remote {
            Some(remote) => outward::on_github(remote).await,
            None => None,
        };
        let outgoing = match (&local.tip, &far) {
            (Some(tip), Some(far)) => {
                let name = &far.remote.name;
                let mut known: Vec<_> = far.heads.branch.iter().cloned().collect();
                known.push(format!("refs/remotes/{name}/{branch}"));
                known.extend(
                    far.base
                        .as_ref()
                        .map(|base| format!("refs/remotes/{name}/{base}")),
                );
                of.git.outgoing(tip, &known, of.copy.as_deref()).await?
            }
            (Some(tip), None) if !new.only_here => of.git.outgoing(tip, &[], None).await?,
            _ => Outgoing::default(),
        };
        let behind = match (
            far.as_ref().and_then(|far| far.heads.branch.as_ref()),
            &local.tip,
        ) {
            (Some(there), Some(tip)) => {
                !of.git.has(there).await
                    || of
                        .git
                        .outgoing(there, std::slice::from_ref(tip), None)
                        .await?
                        .count
                        > 0
            }
            _ => false,
        };
        let (pull_request, pull_request_problem) = match &github {
            Some(github) if !new.only_here => {
                match self.pull_request_of(&github.repository, &branch).await {
                    Ok(found) => (found, None),
                    Err(error) => (None, Some(error.to_string())),
                }
            }
            _ => (None, None),
        };
        let not_asked = || Some("the remote wasn't asked".to_owned());
        let no_push = match new.only_here {
            true => not_asked(),
            false => Self::no_push(&local, far.as_ref()),
        };
        let no_pull_request = match (&github, &far) {
            (Some(_), Some(far)) => {
                if pull_request.as_ref().is_some_and(|one| one.state == "open") {
                    Some("there is one already".to_owned())
                } else if let Some(problem) = &pull_request_problem {
                    Some(problem.clone())
                } else if far.base.is_none() || far.is_default(&branch) {
                    Some("there is no other branch to open one into".to_owned())
                } else if local.tip.is_none() || far.heads.branch != local.tip {
                    Some("push first".to_owned())
                } else {
                    None
                }
            }
            _ if new.only_here => not_asked(),
            _ => Some("the remote isn't on GitHub. Push, and open it there".to_owned()),
        };
        let at_commit = of.git.commit_starts().await?;
        let at_push = of.git.push_starts().await?;
        let seen = Seen {
            commit: Self::commit_seen(&local, &at_commit),
            push: Self::push_seen(&branch, local.tip.as_deref(), far.as_ref(), &at_push),
            pull_request: far.as_ref().map_or_else(String::new, |far| {
                let github = github.as_ref().map(|one| one.repository.as_str());
                Self::request_seen(&branch, local.tip.as_deref(), github, far)
            }),
        };
        let mut hooks = Vec::new();
        for hook in at_commit.hooks.into_iter().chain(at_push.hooks) {
            let hook = HookAbout {
                name: hook.name,
                setting: hook.setting,
                of_the_work: hook.of_the_work,
                hash: hook.hash,
            };
            if !hooks.contains(&hook) {
                hooks.push(hook);
            }
        }
        let programs = at_commit.programs.into_iter().chain(at_push.programs);
        // A setting can be there several times, and each value counts.
        let programs = programs.fold(BTreeMap::new(), |mut all, one| {
            *all.entry(one.setting).or_insert_with(String::new) += &one.hash;
            all
        });
        let (programs, program_hashes): (Vec<_>, Vec<_>) = programs.into_iter().unzip();
        let identity = of.git.identity().await;
        let no_commit = local.no_commit.clone().or_else(|| {
            identity.is_none().then(|| {
                "Git doesn't know your name and email. Set `user.name` and `user.email`".to_owned()
            })
        });
        let bring = match &local.tip {
            Some(tip) if of.copy.is_some() && local.ours => !of.git.in_checkout(tip).await,
            _ => false,
        };
        Ok(GitLook {
            bring,
            folder: of.git.top().to_owned(),
            place: if of.copy.is_some() { "copy" } else { "folder" },
            new_branch: local.tip.is_none(),
            current: local.current,
            base,
            remote: remote.map(|remote| RemoteAbout {
                address: outward::address(&remote.url),
                name: remote.name,
                pushes_elsewhere: github.as_ref().is_some_and(|one| one.pushes_elsewhere),
                github: github.map(|one| one.repository),
                is_empty: far.as_ref().is_some_and(|far| far.heads.is_empty),
            }),
            remote_problem: far.as_ref().and_then(|far| far.problem.clone()),
            files: local.status.files,
            more_files: local.status.more,
            outgoing,
            behind,
            pull_request,
            pull_request_problem,
            title: talk::proposal(&of.dir)?,
            identity,
            signs: of.git.signs().await,
            hooks,
            programs,
            program_hashes,
            no_commit,
            no_push,
            no_pull_request,
            seen,
            steps: steps(&of.dir),
            branch,
        })
    }

    /// The steps so far, without asking anybody.
    pub fn git_steps(&self, id: &str, by: &Asker) -> Result<Vec<Step>> {
        may_push(by)?;
        Ok(steps(&self.conversation_folder(id)?))
    }

    pub async fn git_commit(&self, id: &str, new: NewCommitPress, by: &Asker) -> Result<Step> {
        may_push(by)?;
        let lock = lock(&self.conversation_folder(id)?)?;
        let of = self.outward_of(id).await?;
        Outward::check_branch(&new.branch)?;
        let local = Self::local(&of, new.branch.clone()).await?;
        if Self::commit_seen(&local, &of.git.commit_starts().await?) != new.seen {
            return Err(changed_since());
        }
        if let Some(why) = local.no_commit {
            return Err(Error::Conflict(why));
        }
        let message = new.message.trim().to_owned();
        if message.is_empty() || message.len() > LONGEST_MESSAGE || message.contains('\0') {
            return Err(Error::Invalid(
                "write a message for the commit, of at most 20 000 bytes".to_owned(),
            ));
        }
        let wanted: BTreeSet<_> = new.files.iter().collect();
        let listed = local.status.files.iter();
        let files: Vec<_> = listed
            .filter(|file| wanted.contains(&file.path))
            .cloned()
            .collect();
        if files.is_empty() || files.len() < wanted.len() {
            return Err(Error::Invalid(
                "choose at least one file, and only ones that the look listed".to_owned(),
            ));
        }
        let mut step = begun(&of.dir, StepKind::Commit, &new.branch, by);
        step.files = files.iter().map(|file| file.path.clone()).collect();
        let in_place = of.copy.is_none();
        let switch = in_place && local.current.as_deref() != Some(new.branch.as_str());
        let (git, skip) = (of.git, of.skip);
        let work = async move {
            let new = NewCommit {
                branch: &new.branch,
                parent: &local.parent,
                files: &files,
                skip: &skip,
                message: &message,
                in_place,
                switch,
            };
            let done = git.commit(&new, outward::STEP).await?;
            Ok(Outcome {
                ok: done.ok,
                commit: done.commit,
                said: done.said,
                url: None,
            })
        };
        run_step(of.dir, lock, step, work).await
    }

    pub async fn git_push(&self, id: &str, new: NewPush, by: &Asker) -> Result<Step> {
        may_push(by)?;
        let lock = lock(&self.conversation_folder(id)?)?;
        let of = self.outward_of(id).await?;
        Outward::check_branch(&new.branch)?;
        let local = Self::local(&of, new.branch.clone()).await?;
        let far = Self::far(&of, &new.branch).await?;
        let starts = of.git.push_starts().await?;
        let tip = local.tip.as_deref();
        if Self::push_seen(&new.branch, tip, far.as_ref(), &starts) != new.seen {
            return Err(changed_since());
        }
        if let Some(why) = Self::no_push(&local, far.as_ref()) {
            return Err(Error::Conflict(why));
        }
        let (Some(far), Some(tip)) = (far, local.tip) else {
            return Err(changed_since());
        };
        let github = outward::on_github(&far.remote).await;
        let mut step = begun(&of.dir, StepKind::Push, &new.branch, by);
        step.remote = Some(far.remote.name.clone());
        step.address = Some(outward::address(&far.remote.url));
        step.commit = Some(tip.clone());
        let git = of.git;
        let work = async move {
            let done = git
                .push(&far.remote, &new.branch, &tip, outward::STEP)
                .await?;
            let url = github
                .is_none()
                .then(|| outward::address_in(&done.said))
                .flatten();
            Ok(Outcome {
                ok: done.ok,
                commit: done.commit,
                said: done.said,
                url,
            })
        };
        run_step(of.dir, lock, step, work).await
    }

    pub async fn git_pull_request(
        &self,
        id: &str,
        new: NewPullRequest,
        by: &Asker,
    ) -> Result<Step> {
        may_push(by)?;
        let lock = lock(&self.conversation_folder(id)?)?;
        let of = self.outward_of(id).await?;
        Outward::check_branch(&new.branch)?;
        let tip = of.git.tip(&new.branch).await;
        let Some(far) = Self::far(&of, &new.branch).await? else {
            return Err(Error::Conflict("the repository has no remote".to_owned()));
        };
        let Some(github) = outward::on_github(&far.remote).await else {
            return Err(Error::Conflict(
                "the remote isn't on GitHub, so open it at the host".to_owned(),
            ));
        };
        let repository = github.repository;
        let seen = Self::request_seen(&new.branch, tip.as_deref(), Some(&repository), &far);
        if seen != new.seen {
            return Err(changed_since());
        }
        let Some(base) = far.base.clone().filter(|_| !far.is_default(&new.branch)) else {
            return Err(Error::Conflict(
                "there is no other branch to open one into".to_owned(),
            ));
        };
        if tip.is_none() || far.heads.branch != tip {
            return Err(Error::Conflict("push first".to_owned()));
        }
        let existing = self.pull_request_of(&repository, &new.branch).await?;
        if existing.is_some_and(|one| one.state == "open") {
            return Err(changed_since());
        }
        let title = new.title.trim().to_owned();
        let is_line = !title.is_empty() && !title.contains(char::is_control);
        if !is_line || title.chars().count() > LONGEST_TITLE || new.body.len() > LONGEST_BODY {
            return Err(Error::Invalid(
                "give a title of one line, and a text of at most 60 000 bytes".to_owned(),
            ));
        }
        let mut step = begun(&of.dir, StepKind::PullRequest, &new.branch, by);
        step.remote = Some(far.remote.name.clone());
        step.address = Some(format!("https://github.com/{repository}"));
        step.commit = tip;
        let data = self.data().to_owned();
        let work = async move {
            let mut args = vec![
                "pr".to_owned(),
                "create".to_owned(),
                format!("--repo=github.com/{repository}"),
                format!("--head={}", new.branch),
                format!("--base={base}"),
                format!("--title={title}"),
                "--body-file=-".to_owned(),
            ];
            if new.draft {
                args.push("--draft".to_owned());
            }
            let ran = gh(&data, &args, Some(new.body.as_bytes())).await?;
            let url = ran
                .printed()
                .lines()
                .rev()
                .find_map(|line| on_github_com(line.trim()));
            Ok(Outcome {
                ok: ran.is_good(),
                commit: None,
                said: if ran.late {
                    format!(
                        "`gh` didn't answer within {} seconds. Look at GitHub before you try again\
                         \n\n{}",
                        GH.as_secs(),
                        ran.said()
                    )
                } else {
                    ran.said()
                },
                url,
            })
        };
        run_step(of.dir, lock, step, work).await
    }

    /// The open pull request of a branch, and else the newest one that was closed.
    async fn pull_request_of(&self, repository: &str, branch: &str) -> Result<Option<PullRequest>> {
        let args = [
            "pr".to_owned(),
            "list".to_owned(),
            format!("--repo=github.com/{repository}"),
            format!("--head={branch}"),
            "--state=all".to_owned(),
            "--limit=20".to_owned(),
            "--json=number,url,title,state,isDraft,isCrossRepository".to_owned(),
        ];
        let listed = gh_json(self.data(), &args).await?;
        let found = listed.as_array().into_iter().flatten();
        // Anybody's fork can have a branch of the same name.
        let found: Vec<_> = found
            .filter(|one| one["isCrossRepository"] != true)
            .filter_map(pull_request)
            .collect();
        let open = found.iter().find(|one| one.state == "open");
        Ok(open.or(found.first()).cloned())
    }

    /// The checks and comments of the pull request of the conversation's branch. Reads them at a
    /// press, and again by itself for a while after one, less and less often.
    pub async fn git_checks(&self, id: &str, new: NewChecks, by: &Asker) -> Result<Checks> {
        may_push(by)?;
        let dir = self.conversation_folder(id)?;
        let mut stored = stored_checks(&dir);
        let now = Timestamp::now();
        let age = |at: Option<Timestamp>| at.map(|at| now.as_second() - at.as_second());
        let watched = stored.until.is_some_and(|until| now < until);
        let since = age(stored.checks.read_at);
        if new.press {
            if since.is_some_and(|since| since < BETWEEN_PRESSES) {
                return Ok(stored.checks);
            }
        } else if !watched {
            stored.checks.again_after = None;
            return Ok(stored.checks);
        } else if let Some(since) = since
            && let Ok(since) = u64::try_from(since)
            && since < stored.wait
        {
            stored.checks.again_after = Some(stored.wait - since);
            return Ok(stored.checks);
        }
        if new.press {
            let until = now.as_second() + WATCH;
            stored.until = Timestamp::from_second(until).ok();
            stored.wait = FIRST_WAIT;
        } else {
            stored.wait = (stored.wait * 2).clamp(FIRST_WAIT, LONGEST_WAIT);
        }
        let read = self.read_checks(id, &stored.checks).await;
        stored.checks = match read {
            Ok(checks) => checks,
            Err(error @ Error::NotFound(_)) => return Err(error),
            Err(error) => Checks {
                problem: Some(error.to_string()),
                again_after: None,
                ..stored.checks
            },
        };
        stored.checks.read_at = Some(now);
        // Nothing changes any more at one that was merged or closed.
        let over = stored
            .checks
            .pull_request
            .as_ref()
            .is_some_and(|one| one.state != "open");
        if over {
            stored.until = None;
        }
        stored.checks.again_after = (!over).then_some(stored.wait);
        let json = serde_json::to_vec(&stored).expect("it is valid JSON");
        write_whole(&dir.join(CHECKS), &json)?;
        Ok(stored.checks)
    }

    async fn read_checks(&self, id: &str, before: &Checks) -> Result<Checks> {
        let of = self.outward_of(id).await?;
        let branch = self.proposed(&of, None).await?;
        let Some(remote) = of.git.remote(&branch).await? else {
            return Err(Error::Conflict("the repository has no remote".to_owned()));
        };
        let Some(github) = outward::on_github(&remote).await else {
            return Err(Error::Conflict(
                "Flab reads checks and comments only of GitHub".to_owned(),
            ));
        };
        let repository = github.repository;
        let data = self.data();
        let Some(found) = self.pull_request_of(&repository, &branch).await? else {
            return Ok(Checks::default());
        };
        let args = [
            "pr".to_owned(),
            "view".to_owned(),
            found.number.to_string(),
            format!("--repo=github.com/{repository}"),
            "--json=statusCheckRollup,comments,reviews".to_owned(),
        ];
        let view = gh_json(data, &args).await?;
        let args = [
            "api".to_owned(),
            "--hostname=github.com".to_owned(),
            format!(
                "repos/{repository}/pulls/{}/comments?per_page=100",
                found.number
            ),
        ];
        let lines = gh_json(data, &args).await?;
        let mut checks = checks_of(&view["statusCheckRollup"]);
        let known: HashMap<_, _> = before
            .checks
            .iter()
            .filter_map(|check| Some((check.url.as_deref()?, check.log.as_ref()?)))
            .collect();
        let mut logs = 0;
        for check in checks.iter_mut().filter(|check| check.state == "failed") {
            let url = check.url.as_deref().unwrap_or_default();
            if let Some(log) = known.get(url) {
                check.log = Some((*log).clone());
            } else if logs < MOST_LOGS
                && let Some(job) = job_of(url, &repository)
            {
                logs += 1;
                let args = [
                    "run".to_owned(),
                    "view".to_owned(),
                    format!("--repo=github.com/{repository}"),
                    format!("--job={job}"),
                    "--log-failed".to_owned(),
                ];
                let ran = gh(data, &args, None).await?;
                check.log = ran.is_good().then(|| last_lines(&ran.printed()));
            }
            check.id = item_id(
                "check",
                &[&check.name, url, check.log.as_deref().unwrap_or("")],
            );
        }
        let (comments, more_comments) = comments_of(&view, &lines);
        Ok(Checks {
            pull_request: Some(found),
            checks,
            comments,
            more_comments,
            ..Checks::default()
        })
    }

    /// Makes an ordinary message of the person's out of the checks and comments that they chose.
    /// Their text goes as cards, which the engine gets marked as what others wrote.
    pub async fn git_send(&self, id: &str, new: NewFailures, by: &Asker) -> Result<Conversation> {
        may_push(by)?;
        let dir = self.conversation_folder(id)?;
        let stored = stored_checks(&dir).checks;
        let wanted: BTreeSet<_> = new.items.iter().collect();
        if wanted.is_empty() || wanted.len() > MOST_ITEMS {
            return Err(Error::Invalid(format!(
                "choose between 1 and {MOST_ITEMS} checks and comments"
            )));
        }
        let number = stored.pull_request.as_ref().map_or(0, |one| one.number);
        let failed = stored.checks.iter().filter(|check| check.state == "failed");
        let failed = failed
            .filter(|check| wanted.contains(&check.id))
            .map(|check| {
                let mut text = format!(
                    "A check of pull request {number} failed.\n{}",
                    check.url.as_deref().unwrap_or_default()
                );
                if let Some(log) = &check.log {
                    text.push_str("\n\nIts last lines:\n");
                    text.push_str(log);
                }
                card(
                    &format!("Failed check: {}", check.name),
                    text,
                    check.url.clone(),
                )
            });
        let comments = stored.comments.iter();
        let comments = comments
            .filter(|comment| wanted.contains(&comment.id))
            .map(|comment| {
                let place = match (&comment.path, comment.line) {
                    (Some(path), Some(line)) => format!(" on {path}:{line}"),
                    (Some(path), None) => format!(" on {path}"),
                    _ => String::new(),
                };
                let text = format!(
                    "A comment on pull request {number}.\n{}\n\n{}",
                    comment.url.as_deref().unwrap_or_default(),
                    comment.body
                );
                card(
                    &format!("Comment by {}{place}", comment.author),
                    text,
                    comment.url.clone(),
                )
            });
        let along: Vec<_> = failed.chain(comments).collect();
        if along.len() != wanted.len() {
            return Err(Error::Conflict(
                "the checks or comments changed since you read them. Read them again".to_owned(),
            ));
        }
        let text = new.text.trim();
        let text = if text.is_empty() {
            "These are from the pull request. Look at them, and fix what needs fixing."
        } else {
            text
        };
        let message = NewMessage {
            text: text.to_owned(),
            along,
            pictures: Vec::new(),
            key: new.key,
            add: false,
        };
        self.write_message(id, message, by).await
    }
}

fn card(title: &str, mut text: String, url: Option<String>) -> Card {
    let title = clean(title, false).chars().take(200).collect();
    // Also in another script, a card stays within what a message takes.
    if text.len() > LONGEST_CARD {
        text.truncate(text.floor_char_boundary(LONGEST_CARD));
        text.push_str("\n… cut here");
    }
    Card {
        about: None,
        url,
        title,
        text,
        whole: None,
        lost: None,
        comment: None,
    }
}

/// Changes with what it names, so that a press takes nothing that the person didn't see.
fn item_id(kind: &str, of: &[&str]) -> String {
    let hash = stamp(&json!(of));
    format!("{kind}-{}", &hash[..16])
}

/// Only an address of a page on github.com.
fn on_github_com(url: &str) -> Option<String> {
    let is_plain =
        url.len() < 2_000 && !url.contains(|c: char| c.is_whitespace() || c.is_control());
    (url.starts_with("https://github.com/") && is_plain).then(|| url.to_owned())
}

fn web_address(url: &Value) -> Option<String> {
    let url = url.as_str()?;
    let is_web = url.starts_with("https://") || url.starts_with("http://");
    let is_plain =
        url.len() < 2_000 && !url.contains(|c: char| c.is_whitespace() || c.is_control());
    (is_web && is_plain).then(|| outward::without_credentials(url))
}

fn pull_request(one: &Value) -> Option<PullRequest> {
    Some(PullRequest {
        number: one["number"].as_u64()?,
        url: one["url"].as_str().and_then(on_github_com)?,
        title: clean(one["title"].as_str().unwrap_or_default(), false)
            .chars()
            .take(LONGEST_TITLE)
            .collect(),
        state: match one["state"].as_str()? {
            "OPEN" => "open",
            "MERGED" => "merged",
            _ => "closed",
        }
        .to_owned(),
        draft: one["isDraft"] == true,
    })
}

fn checks_of(rollup: &Value) -> Vec<Check> {
    let all = rollup.as_array().into_iter().flatten().take(MOST_CHECKS);
    all.map(|one| {
        let name = one["name"].as_str().or_else(|| one["context"].as_str());
        let name = clean(name.unwrap_or("check"), false);
        let name: String = name.chars().take(200).collect();
        // A check of Actions has a status and a conclusion, another one only a state.
        let conclusion = one["conclusion"]
            .as_str()
            .filter(|it| !it.is_empty())
            .or_else(|| one["state"].as_str())
            .unwrap_or_default();
        let state = match conclusion {
            "SUCCESS" | "NEUTRAL" => "passed",
            "SKIPPED" => "skipped",
            "FAILURE" | "ERROR" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED"
            | "STARTUP_FAILURE" => "failed",
            _ => "pending",
        };
        let url = web_address(&one["detailsUrl"]).or_else(|| web_address(&one["targetUrl"]));
        let id = item_id("check", &[&name, url.as_deref().unwrap_or_default(), state]);
        Check {
            id,
            name,
            state: state.to_owned(),
            url,
            log: None,
        }
    })
    .collect()
}

/// The job of GitHub Actions at an address such as `…/actions/runs/1/job/2` of this repository.
fn job_of(url: &str, repository: &str) -> Option<u64> {
    let start = format!("https://github.com/{repository}/actions/runs/");
    let (_, job) = url.strip_prefix(&start)?.split_once("/job/")?;
    job.split(['?', '#']).next()?.parse().ok()
}

fn last_lines(log: &str) -> String {
    let lines: Vec<_> = log.lines().collect();
    let last = &lines[lines.len().saturating_sub(LOG_LINES)..];
    let last = last
        .iter()
        .map(|line| line.chars().take(LONGEST_LINE).collect::<String>());
    let all = clean(&last.collect::<Vec<_>>().join("\n"), true);
    let start = all.char_indices().rev().nth(LONGEST_LOG);
    all[start.map_or(0, |(at, _)| at)..].to_owned()
}

/// The comments of the conversation of a pull request, of its reviews and on its lines.
fn comments_of(view: &Value, lines: &Value) -> (Vec<Comment>, usize) {
    let mut all: Vec<(String, Comment)> = Vec::new();
    let mut add = |one: &Value, at: &str, author: &Value, path: Option<&str>| {
        let body = one["body"].as_str().unwrap_or_default().trim();
        if body.is_empty() {
            return;
        }
        let mut body = clean(body, true);
        if let Some((cut, _)) = body.char_indices().nth(LONGEST_COMMENT) {
            body.truncate(cut);
            body.push_str("\n… cut here");
        }
        let author = clean(author.as_str().unwrap_or("somebody"), false);
        let author: String = author.chars().take(100).collect();
        let url = web_address(&one["url"]).or_else(|| web_address(&one["html_url"]));
        let path = path.map(|path| clean(path, false).chars().take(300).collect::<String>());
        let line = one["line"].as_u64();
        let id = item_id(
            "comment",
            &[&author, &body, url.as_deref().unwrap_or_default()],
        );
        let comment = Comment {
            id,
            author,
            body,
            path,
            line,
            url,
        };
        all.push((at.to_owned(), comment));
    };
    for one in view["comments"].as_array().into_iter().flatten() {
        let at = one["createdAt"].as_str().unwrap_or_default();
        add(one, at, &one["author"]["login"], None);
    }
    for one in view["reviews"].as_array().into_iter().flatten() {
        let at = one["submittedAt"].as_str().unwrap_or_default();
        add(one, at, &one["author"]["login"], None);
    }
    for one in lines.as_array().into_iter().flatten() {
        let at = one["created_at"].as_str().unwrap_or_default();
        add(one, at, &one["user"]["login"], one["path"].as_str());
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    let more = all.len().saturating_sub(MOST_COMMENTS);
    (
        all.into_iter().skip(more).map(|(_, one)| one).collect(),
        more,
    )
}

/// The person's own `gh`, with their sign-in. It runs in Flab's data folder, so that no settings of a
/// repository count, and it asks nothing.
async fn gh(folder: &Path, args: &[String], input: Option<&[u8]>) -> Result<outward::Ran> {
    let mut command = Command::new("gh");
    command
        .args(args)
        .current_dir(folder)
        .env_remove("GH_REPO")
        .env_remove("GH_HOST")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_PAGER", "cat")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1");
    outward::run(command, input, GH).await.map_err(|error| {
        Error::Conflict(if error.kind() == std::io::ErrorKind::NotFound {
            "`gh` isn't on the PATH. Install it from https://cli.github.com, and sign in with \
             `gh auth login`"
                .to_owned()
        } else {
            format!("`gh` couldn't start: {error}")
        })
    })
}

async fn gh_json(folder: &Path, args: &[String]) -> Result<Value> {
    let ran = gh(folder, args, None).await?;
    if !ran.is_good() {
        return Err(Error::Conflict(if ran.late {
            format!("`gh` didn't answer within {} seconds", GH.as_secs())
        } else {
            format!("`gh` couldn't: {}", ran.said())
        }));
    }
    serde_json::from_slice(&ran.out)
        .map_err(|error| Error::Conflict(format!("`gh` printed something else: {error}")))
}

fn lock_file(dir: &Path) -> Option<File> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    options.open(dir.join(LOCK)).ok()
}

/// Whether a step of this conversation runs right now.
pub(crate) fn step_runs(dir: &Path) -> bool {
    dir.join(LOCK).exists() && lock_file(dir).is_some_and(|file| file.try_lock_shared().is_err())
}

fn lock(dir: &Path) -> Result<File> {
    let file = lock_file(dir).ok_or_else(|| Error::Failed("Flab can't write there".to_owned()))?;
    file.try_lock().map_err(|_| {
        Error::Conflict(
            "a step of this conversation still runs, or Flab is going back in it. Wait for its end"
                .to_owned(),
        )
    })?;
    Ok(file)
}

/// The commits that came out of this conversation, the newest last.
pub(crate) fn commits(dir: &Path) -> Vec<String> {
    steps(dir)
        .into_iter()
        .filter(|step| step.kind == StepKind::Commit)
        .filter_map(|step| step.commit)
        .collect()
}

/// The branches that they are on.
pub(crate) fn committed_to(dir: &Path) -> BTreeSet<String> {
    steps(dir)
        .into_iter()
        .filter(|step| step.kind == StepKind::Commit && step.commit.is_some())
        .map(|step| step.branch)
        .collect()
}

fn steps(dir: &Path) -> Vec<Step> {
    // Looked at first: a step that ends in between then has its line.
    let runs = step_runs(dir);
    let text = fs::read_to_string(dir.join(STEPS)).unwrap_or_default();
    let mut all: Vec<Step> = Vec::new();
    for line in text.lines() {
        if let Ok(ended) = serde_json::from_str::<Ended>(line) {
            let Some(step) = all.iter_mut().find(|step| step.id == ended.ends) else {
                continue;
            };
            step.state = if ended.ok {
                StepState::Done
            } else {
                StepState::Failed
            };
            step.ended = Some(ended.at);
            step.said = ended.said.filter(|said| !said.is_empty());
            step.url = ended.url;
            if step.kind == StepKind::Commit {
                step.commit = ended.commit;
            }
        } else if let Ok(step) = serde_json::from_str::<Step>(line) {
            all.push(step);
        }
    }
    let last = all.len().saturating_sub(1);
    for (number, step) in all.iter_mut().enumerate() {
        if step.state == StepState::Running && !(runs && number == last) {
            step.state = StepState::Interrupted;
        }
    }
    all
}

fn begun(dir: &Path, kind: StepKind, branch: &str, by: &Asker) -> Step {
    Step {
        id: format!("g{}", steps(dir).len() + 1),
        kind,
        at: Timestamp::now(),
        by: by.clone(),
        branch: branch.to_owned(),
        remote: None,
        address: None,
        files: Vec::new(),
        state: StepState::Running,
        commit: None,
        ended: None,
        said: None,
        url: None,
    }
}

fn add_line(dir: &Path, line: &impl Serialize) -> Result<()> {
    let path = dir.join(STEPS);
    let failed = |error: std::io::Error| Error::Failed(format!("{}: {error}", path.display()));
    let mut text = serde_json::to_vec(line).expect("it is valid JSON");
    text.push(b'\n');
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(failed)?;
    file.write_all(&text).map_err(failed)?;
    file.sync_data().map_err(failed)
}

/// Writes that a step begins, does it, and writes how it ended. It goes on also if nobody waits for
/// the answer any more.
async fn run_step(
    dir: PathBuf,
    lock: File,
    step: Step,
    work: impl Future<Output = Result<Outcome>> + Send + 'static,
) -> Result<Step> {
    add_line(&dir, &step)?;
    let done = tokio::spawn(async move {
        let outcome = work.await.unwrap_or_else(|error| Outcome {
            said: outward::without_credentials(&error.to_string()),
            ..Outcome::default()
        });
        let ended = Ended {
            ends: step.id.clone(),
            at: Timestamp::now(),
            ok: outcome.ok,
            commit: outcome.commit,
            said: Some(outcome.said),
            url: outcome.url,
        };
        let written = add_line(&dir, &ended);
        drop(lock);
        written.map(|()| {
            let mut all = steps(&dir).into_iter();
            all.find(|one| one.id == step.id).unwrap_or(step)
        })
    });
    done.await
        .unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
}

fn stored_checks(dir: &Path) -> StoredChecks {
    let json = fs::read(dir.join(CHECKS)).unwrap_or_default();
    serde_json::from_slice(&json).unwrap_or_default()
}

fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let failed = |error: std::io::Error| Error::Failed(format!("{}: {error}", path.display()));
    let folder = path.parent().unwrap_or(path);
    let mut file = tempfile::NamedTempFile::new_in(folder).map_err(failed)?;
    file.write_all(bytes).map_err(failed)?;
    file.persist(path).map_err(|error| failed(error.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_person_on_the_page_may_press() {
        may_push(&Asker::page(None)).unwrap();
        for by in [
            Asker::page(Some("flab/board".to_owned())),
            Asker::api(),
            Asker::command(),
            Asker::conversation("c1"),
            Asker {
                who: Who::Flab,
                through: None,
            },
        ] {
            let error = may_push(&by).unwrap_err();
            assert!(matches!(error, Error::NotAllowed(_)), "{by:?}");
        }
    }

    #[test]
    fn a_title_becomes_a_branch_name_that_git_takes() {
        assert_eq!(
            slug("Round once, at the total!", "c1"),
            "flab/round-once-at-the-total"
        );
        assert_eq!(slug("…", "0123456789"), "flab/conversation-01234567");
        Outward::check_branch(&slug("Ünïcode -- & --x", "c1")).unwrap();
    }

    #[test]
    fn what_a_stranger_wrote_is_cut_and_cleaned() {
        let long = "x".repeat(LONGEST_COMMENT * 2);
        let view = json!({"comments": [
            {"body": format!("\u{1b}[2J{long}"), "author": {"login": "ro\nbin"}, "url": "javascript:x"},
        ], "reviews": [{"body": "  "}]});
        let (comments, more) = comments_of(&view, &json!([]));
        assert_eq!((comments.len(), more), (1, 0));
        assert!(comments[0].body.starts_with("\u{fffd}[2J"));
        assert!(comments[0].body.chars().count() < LONGEST_COMMENT + 20);
        assert_eq!(comments[0].author, "ro\u{fffd}bin");
        assert_eq!(comments[0].url, None);
        let log = (0..100)
            .map(|number| format!("line {number}\n"))
            .collect::<String>();
        assert!(last_lines(&log).starts_with("line 60\n"));
        let card = card("Check", "€".repeat(LONGEST_LOG * 2), None);
        crate::along::check(&[card]).unwrap();
        let mine = "https://github.com/acme/shop/actions/runs/1/job/2?pr=3";
        assert_eq!(job_of(mine, "acme/shop"), Some(2));
        assert_eq!(job_of(mine, "acme/other"), None);
    }
}
