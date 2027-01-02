//! A branch from elsewhere, for somebody who wants to see it before anything of it runs. See
//! `docs/decisions/0008-one-runner-per-run.md#a-branch-that-somebody-else-may-have-written`.
//!
//! It gets into a private repository that borrows the objects of the person's checkout. There is no
//! working copy yet, so no hook, filter, link or submodule of the branch means anything, and Git only
//! compares what it has. The checkout is asked where the branch comes from and how the person signs
//! in there, and nothing is written into it.
//!
//! Whoever wrote the branch also chose its size and its names. So each command here has an end: of its
//! time, of what it may write, and of what it may take into memory.

use std::collections::{BTreeSet, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use flab_factory::{repository_address, same_repository};
use tokio::process::Command;

use super::own::Own;
use super::view::Settings;
use super::{REPOSITORY, View, clone, output, printed, start};
use crate::{Error, Result, at, process};

/// What a branch may bring along.
const LARGEST: u64 = 1_000_000_000;
/// How long it may take to get it.
const FETCHING: Duration = Duration::from_secs(5 * 60);
/// How long a short question may take, to the remote or about what was fetched.
pub(super) const ASKING: Duration = Duration::from_secs(60);
/// What Git may answer to such a question. This is a million files or so.
const LARGEST_ANSWER: u64 = 50_000_000;
/// The largest single thing that Git may take into memory. A few thousand bytes can stand for
/// gigabytes. Git writes files above 512 MiB to the disk piece by piece, so those still get here.
pub(super) const LARGEST_IN_MEMORY: &str = "600m";
/// How many of them at once, when it puts together what was fetched.
pub(super) const THREADS: &str = "pack.threads=2";
/// How often to see how much there is.
const POLL: Duration = Duration::from_millis(50);
/// As much of what the other side said as a message has.
const SAID: usize = 500;
/// So many authors of commits are read.
const MOST_COMMITS: &str = "--max-count=500";
const MOST_AUTHORS: usize = 20;

/// The sections of the person's Git settings that say how to get to a remote. Nothing else of their
/// settings counts for a fetch, such as what else to get along with it.
const WAYS_IN: [&str; 2] = ["http.", "credential."];
const SSH_COMMAND: &str = "core.sshcommand";
const SSH_VARIANT: &str = "ssh.variant";
/// Otherwise SSH also tries the keys of an agent.
const ONLY_THIS_KEY: &str = "-o IdentitiesOnly=yes";
/// So many settings that weren't used are named.
const MOST_UNUSED: usize = 10;

/// A repository elsewhere, and how the person signs in there. It can hold secrets, so nothing shows
/// it but [`Remote::address`].
pub struct Remote {
    /// Such as `github.com/acme/shop`.
    pub address: String,
    /// What the checkout calls it, such as `origin`.
    name: String,
    pub(super) url: String,
    /// The person's own, as they count in the checkout, and the key that the checkout names.
    settings: Vec<(String, String)>,
    said: Said,
}

/// What a remote has now.
#[derive(Debug, PartialEq, Eq)]
pub struct Tips {
    /// The commit of the branch, or nothing if it isn't there.
    pub commit: Option<String>,
    /// The name of the default branch, if the remote says it.
    pub default: Option<String>,
}

/// A branch that is in the private repository now.
#[derive(Debug, PartialEq, Eq)]
pub struct Fetched {
    pub commit: String,
    /// The branch that people of that repository begin with, and the last commit that both have.
    pub base: Option<Base>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    /// The name of the default branch.
    pub branch: String,
    pub commit: String,
}

/// What a branch adds to its [`Base`].
#[derive(Debug, PartialEq, Eq)]
pub struct Difference {
    /// Git's letter for how, such as `A`, `M`, `D` or `T`, and the path. Without a base, all files.
    pub files: Vec<(char, Vec<u8>)>,
    /// As much as was asked for.
    pub patch: Vec<u8>,
    /// There is more of it.
    pub is_cut: bool,
    /// The names that the new commits say. Anybody can write any name there.
    pub authors: Vec<String>,
}

/// The address of a repository that a branch can be fetched from, which takes `https` or `ssh`, or
/// Git's short form of SSH. It's read as every address is, by [`repository_address`].
pub fn address_of(url: &str) -> Option<String> {
    if url.contains("::") {
        return None;
    }
    // Git reads `host:1234/shop` as SSH too, where an address alone would have a port.
    let url = if url.starts_with("https://") || url.starts_with("ssh://") {
        url.to_owned()
    } else {
        let short = url.split_once(':').filter(|_| !url.contains("://"));
        // A path on this computer can have a colon too, but only after a slash.
        let (at, path) = short.filter(|(at, _)| !at.contains('/'))?;
        format!("ssh://{at}/{}", path.trim_start_matches('/'))
    };
    let address = repository_address(&url)?;
    // Nothing that a program could take for an option.
    let (_, rest) = url.split_once("://")?;
    let (host, path) = address.split_once('/')?;
    (!rest.starts_with('-') && !host.starts_with('-') && !path.starts_with('-')).then_some(address)
}

/// Takes only the full name of a branch or of a pull request, and nothing in it that Git or a program
/// could take for something else.
pub fn check_ref(name: &str) -> Result<()> {
    let wrong = |why: &str| Err(Error::Invalid(format!("{name:?} {why}")));
    if let Some(number) = name
        .strip_prefix("refs/pull/")
        .and_then(|rest| rest.strip_suffix("/head"))
    {
        let is_number = !number.is_empty() && number.len() < 12;
        return if is_number && number.bytes().all(|byte| byte.is_ascii_digit()) {
            Ok(())
        } else {
            wrong("doesn't name a pull request by its number")
        };
    }
    let Some(branch) = name.strip_prefix("refs/heads/") else {
        return wrong("has to begin with refs/heads/, or be refs/pull/<number>/head");
    };
    // As `git check-ref-format` has it.
    let bad = |c: char| c.is_control() || " ~^:?*[\\\u{7f}".contains(c);
    let bad_part = |part: &str| {
        part.is_empty()
            || part.starts_with('.')
            || Path::new(part)
                .extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("lock"))
    };
    if name.len() > 1000
        || branch.chars().any(bad)
        || branch.contains("..")
        || branch.contains("@{")
        || branch.ends_with('.')
        || branch.split('/').any(bad_part)
    {
        return wrong("isn't the name of a branch");
    }
    Ok(())
}

/// The remote of a checkout that is the repository at this address. Asks nobody but the checkout, and
/// SSH for the name that a host has in the person's own settings.
pub async fn remote(checkout: &Path, address: &str) -> Result<Remote> {
    let read = repository_address(address);
    let address = read.as_deref().unwrap_or(address);
    let view = View::get(checkout).await?;
    let mut names = view.git();
    names.arg("remote");
    let names = output(names).await?;
    let mut found = None;
    let mut others = Vec::new();
    for name in names.lines() {
        let mut ask = view.git();
        // This also does what `insteadOf` in the person's settings says.
        ask.args(["remote", "get-url", "--end-of-options", name]);
        let Ok(url) = output(ask).await else {
            continue;
        };
        let url = url.trim_end_matches('\n').to_owned();
        let Some(actual) = address_of(&url) else {
            others.push(format!("{name}, which has no address with https or ssh"));
            continue;
        };
        if same_repository(&actual, address) || is_alias(&url, &actual, address).await {
            found = Some((name.to_owned(), url));
            break;
        }
        others.push(format!("{name}, which is {actual}"));
    }
    let Some((name, url)) = found else {
        let others = if others.is_empty() {
            "It has none".to_owned()
        } else {
            format!("It has {}", others.join("; "))
        };
        return Err(Error::Invalid(format!(
            "no remote of {} is {address}, so Flab doesn't know how you get to it. {others}",
            checkout.display()
        )));
    };
    let said = Said::by(view.place().settings());
    // Of the settings of the checkout, the view has none of this kind.
    let mut settings = settings_in(view.git()).await?;
    settings.extend_from_slice(&said.used);
    Ok(Remote {
        address: address.to_owned(),
        name,
        url,
        settings,
        said,
    })
}

/// The commits that this one contains and the default branch of its repository doesn't, as the
/// checkout last saw it. `defaults` are names that the branch may have, and the remote's own word for
/// it counts too. Without any of them, all commits.
pub async fn unmerged(
    checkout: &Path,
    addresses: &[String],
    defaults: &BTreeSet<String>,
    commit: &str,
) -> Result<HashSet<String>> {
    let view = View::get(checkout).await?;
    let mut list = view.git();
    list.args(["rev-list", "--end-of-options", commit]);
    for address in addresses {
        let Ok(remote) = remote(checkout, address).await else {
            continue;
        };
        for branch in defaults.iter().map(String::as_str).chain(["HEAD"]) {
            let name = format!("refs/remotes/{}/{branch}", remote.name);
            let mut ask = view.git();
            ask.args(["rev-parse", "--verify", "--quiet", "--end-of-options"]);
            ask.arg(format!("{name}^{{commit}}"));
            if output(ask).await.is_ok() {
                list.arg(format!("^{name}"));
            }
        }
    }
    Ok(output(list).await?.lines().map(str::to_owned).collect())
}

/// The default branch of the repository at `url`, and the commit of its `branch`. Of the person's
/// settings, only those that sign them in count, as for a fetch. `folder` is a new folder, for what
/// Git writes meanwhile.
pub(super) async fn heads(
    view: &View,
    url: &str,
    folder: &Path,
    branch: &str,
) -> Result<super::outward::Heads> {
    let said = Said::by(view.place().settings());
    let mut settings = settings_in(view.git()).await?;
    settings.extend_from_slice(&said.used);
    let remote = Remote {
        address: super::outward::address(url),
        name: String::new(),
        url: url.to_owned(),
        settings,
        said,
    };
    let name = format!("refs/heads/{branch}");
    let answer = listed(&remote, folder, &["HEAD", &name]).await?;
    let mut heads = super::outward::Heads::default();
    for line in answer.lines() {
        let Some((left, right)) = line.split_once('\t') else {
            continue;
        };
        if right == "HEAD" {
            if let Some(default) = left.strip_prefix("ref: refs/heads/") {
                heads.default = Some(default.to_owned());
            }
        } else if right == name && is_hash(left) {
            heads.branch = Some(left.to_owned());
        }
    }
    if heads.default.is_none() && heads.branch.is_none() {
        // A long answer is one of a remote that has something.
        let all = listed(&remote, folder, &["refs/heads/*"]).await;
        heads.is_empty = all.is_ok_and(|all| all.is_empty());
    }
    Ok(heads)
}

/// What the person's own remote has under these names.
async fn listed(remote: &Remote, folder: &Path, names: &[&str]) -> Result<String> {
    let mut ask = outside(folder);
    ask.args(["ls-remote", "--symref", "--end-of-options", &remote.url]);
    ask.args(names);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_ANSWER,
        memory: LARGEST_IN_MEMORY,
    };
    let mut ask = remote.reach(ask);
    // It can also be a folder on this computer.
    ask.env("GIT_ALLOW_PROTOCOL", "https:http:ssh:git:file");
    let answer = limits.run(ask, folder).await?;
    let answer = answer.or_said(remote)?;
    Ok(String::from_utf8_lossy(&answer).into_owned())
}

/// Whether the host is only a name in the person's settings of SSH, such as `git@work:acme/shop`.
pub(super) async fn is_alias(url: &str, actual: &str, address: &str) -> bool {
    let (Some((alias, path)), Some((host, wanted))) =
        (actual.split_once('/'), address.split_once('/'))
    else {
        return false;
    };
    if url.starts_with("https://") || !path.eq_ignore_ascii_case(wanted) {
        return false;
    }
    let mut ask = Command::new("ssh");
    // It prints what it would do, and connects to nobody.
    ask.args(["-G", "--", alias]).kill_on_drop(true);
    ask.stdin(std::process::Stdio::null());
    let Ok(Ok(said)) = tokio::time::timeout(ASKING, ask.output()).await else {
        return false;
    };
    let said = String::from_utf8_lossy(&said.stdout);
    let real = said.lines().find_map(|line| line.strip_prefix("hostname "));
    real.is_some_and(|real| real.trim().eq_ignore_ascii_case(host))
}

/// Of the person's own settings, those that say how to get to a remote.
async fn settings_in(mut list: std::process::Command) -> Result<Vec<(String, String)>> {
    list.args(["config", "--list", "-z", "--includes"]);
    let all = Settings::parse(&printed(list).await?);
    let ways = all.iter().filter(|(name, _)| is_way_in(name));
    Ok(ways
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect())
}

/// The one place that says which settings are about getting to a remote.
pub fn is_way_in(name: &str) -> bool {
    name == SSH_COMMAND || name == SSH_VARIANT || WAYS_IN.iter().any(|way| name.starts_with(way))
}

/// The file with a key, if this command for SSH says nothing but to use it: `ssh -i <file>`, also
/// with `-o IdentitiesOnly=yes`. Nothing else that a folder says about signing in counts, and no
/// shell ever gets its words.
pub fn key_in(command: &str) -> Option<PathBuf> {
    let rest = command.trim().strip_prefix("ssh ")?.trim_start();
    let rest = rest.strip_prefix(ONLY_THIS_KEY).unwrap_or(rest);
    let rest = rest.trim_start().strip_prefix("-i ")?.trim_start();
    let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''));
    let (file, after) = match quote {
        Some(quote) => rest[1..].split_once(quote)?,
        None => rest.split_at(rest.find(' ').unwrap_or(rest.len())),
    };
    let is_end = after.is_empty() || after.starts_with(' ');
    if !is_end || !matches!(after.trim(), "" | ONLY_THIS_KEY) {
        return None;
    }
    // SSH and a shell would read something else into other signs, such as `%` and `$`.
    let is_plain =
        |c: char| c.is_alphanumeric() || "/._-+@,:=~".contains(c) || (c == ' ' && quote.is_some());
    if !file.chars().all(is_plain) {
        return None;
    }
    let path = match file.strip_prefix("~/") {
        Some(rest) => std::env::home_dir()?.join(rest),
        None => PathBuf::from(file),
    };
    let is_file = || fs::metadata(&path).is_ok_and(|about| about.is_file());
    (path.is_absolute() && is_file()).then_some(path)
}

/// What the settings of a checkout say about getting to a remote.
#[derive(Default)]
struct Said {
    /// The only thing that counts, as settings that Flab wrote.
    used: Vec<(String, String)>,
    /// The names of the others. Without the address in the middle, which can have a password.
    unused: BTreeSet<String>,
    /// They name other files, which Flab doesn't read.
    has_more: bool,
}

impl Said {
    fn by(settings: &Settings) -> Self {
        let key = settings.get(SSH_COMMAND).and_then(key_in);
        // Only its own signs are in there, so it is one word.
        let command = key.map(|key| format!("ssh -i {} {ONLY_THIS_KEY}", quoted(&key)));
        let used: Vec<_> = command
            .into_iter()
            .flat_map(|command| [(SSH_COMMAND, command), (SSH_VARIANT, "ssh".to_owned())])
            .map(|(name, value)| (name.to_owned(), value))
            .collect();
        let is_used = |name: &str| used.iter().any(|(one, _)| one == name);
        let names = settings.iter().map(|(name, _)| name);
        let unused = names.filter(|name| is_way_in(name) && !is_used(name));
        let short = unused.filter_map(|name| {
            let (section, rest) = name.split_once('.')?;
            let key = rest.rsplit_once('.').map_or(rest, |(_, key)| key);
            Some(format!("{section}.{key}"))
        });
        Self {
            unused: short.collect(),
            has_more: settings.has_more_elsewhere(),
            used,
        }
    }

    fn words(&self, also_others: bool) -> Option<String> {
        let mut names: Vec<_> = self.unused.iter().map(|name| format!("`{name}`")).collect();
        let more = names.len().saturating_sub(MOST_UNUSED);
        names.truncate(MOST_UNUSED);
        if more > 0 {
            names.push(format!("{more} more"));
        }
        if also_others && self.has_more {
            names.push("the files that they include".to_owned());
        }
        if names.is_empty() {
            return None;
        }
        Some(format!(
            "From the Git settings of this checkout, Flab doesn't use {}. What you need of it for \
             signing in belongs in your own settings, with `git config --global`. Of the checkout's, \
             only an SSH key counts: `core.sshCommand` with `ssh -i <file>`",
            names.join(", ")
        ))
    }
}

/// One word for a shell.
fn quoted(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', r"'\''"))
}

/// What the remote has now. `folder` is for what Git writes meanwhile, and stays as it was.
pub async fn tips(remote: &Remote, folder: &Path, name: &str) -> Result<Tips> {
    check_ref(name)?;
    let place = tempfile::tempdir_in(folder).map_err(at(folder))?;
    // It works without a repository, and one around the folder isn't asked for its settings.
    let mut ask = outside(place.path());
    ask.args(["ls-remote", "--symref", "--end-of-options"]);
    ask.args([&remote.url, "HEAD", name]);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_ANSWER,
        memory: LARGEST_IN_MEMORY,
    };
    let answer = limits.run(remote.reach(ask), place.path()).await?;
    let answer = answer.or_said(remote)?;
    let answer = String::from_utf8_lossy(&answer);
    let mut tips = Tips {
        commit: None,
        default: None,
    };
    for line in answer.lines() {
        let Some((left, right)) = line.split_once('\t') else {
            continue;
        };
        if right == "HEAD" {
            if let Some(branch) = left.strip_prefix("ref: refs/heads/") {
                tips.default = Some(branch.to_owned());
            }
        } else if right == name && is_hash(left) {
            // Git also lists names that only end like this one.
            tips.commit = Some(left.to_owned());
        }
    }
    let is_valid = |branch: &String| check_ref(&format!("refs/heads/{branch}")).is_ok();
    tips.default = tips.default.filter(is_valid);
    Ok(tips)
}

pub(super) fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Whether the checkout was cloned without some of its objects, to be fetched when they are needed.
pub async fn is_partial(checkout: &Path) -> bool {
    let view = View::get(checkout).await;
    view.is_ok_and(|view| view.place().settings().is_partial())
}

/// Gets a branch into a new private repository in `folder`, which has to be empty. The checkout is
/// only read, and its objects are borrowed.
pub async fn fetch(folder: &Path, checkout: &Path, remote: &Remote, name: &str) -> Result<Fetched> {
    let limits = Limits {
        time: FETCHING,
        bytes: LARGEST,
        memory: LARGEST_IN_MEMORY,
    };
    fetch_within(folder, checkout, remote, name, limits).await
}

async fn fetch_within(
    folder: &Path,
    checkout: &Path,
    remote: &Remote,
    name: &str,
    limits: Limits,
) -> Result<Fetched> {
    let tips = tips(remote, folder, name).await?;
    let gone = || Error::Invalid(format!("{} has no {name} any more", remote.address));
    tips.commit.ok_or_else(gone)?;
    clone(checkout, folder, &folder.join("worktree")).await?;
    let view = View::for_run(folder, checkout).await?;
    let format = view.place().settings().get("extensions.objectformat");
    let zeros = if format == Some("sha256") { 64 } else { 40 };
    let own = Own::new(folder, &"0".repeat(zeros))?;

    let mut fetch = own.owned(folder);
    fetch.args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"]);
    fetch.args(["-c", THREADS]);
    fetch.args(["fetch", "--quiet", "--no-tags", "--no-recurse-submodules"]);
    fetch.args([
        "--no-prune",
        "--no-write-fetch-head",
        "--no-auto-maintenance",
    ]);
    fetch.args(["--end-of-options", &remote.url]);
    fetch.arg(format!("+{name}:refs/flab/commit"));
    if let Some(default) = &tips.default {
        fetch.arg(format!("+refs/heads/{default}:refs/flab/default"));
    }
    let fetched = limits.run(remote.reach(fetch), folder).await?;
    fetched.or_said(remote)?;

    let parse = async |name: &str| {
        let mut parse = own.owned(folder);
        parse.args(["rev-parse", "--verify", "--quiet"]);
        parse.arg(format!("{name}^{{commit}}"));
        Ok::<_, Error>(own.output(parse).await?.trim().to_owned())
    };
    let commit = parse("refs/flab/commit").await?;
    let mut base = None;
    if let Some(branch) = tips.default {
        let mut both = own.owned(folder);
        both.args(["merge-base", "refs/flab/default", "refs/flab/commit"]);
        // It fails if they have nothing in common.
        if let Ok(commit) = own.output(both).await {
            let commit = commit.trim().to_owned();
            base = Some(Base { branch, commit });
        }
    }
    Ok(Fetched { commit, base })
}

/// How a branch in the private repository differs from its base. At most `most` bytes of the patch.
pub async fn difference(
    folder: &Path,
    commit: &str,
    base: Option<&str>,
    most: u64,
) -> Result<Difference> {
    let own = Own::new(folder, commit)?.with_large_files_from("1m");
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_ANSWER,
        memory: LARGEST_IN_MEMORY,
    };
    let list_of = async |mut list: Command, how: &[&str]| {
        list.args(how);
        let listed = limits.run(list, own.folder()).await?;
        listed.or_else(|| {
            "it has more files than Flab can list, so nobody could see what it does".to_owned()
        })
    };
    // First, because a few hundred bytes can stand for millions of files. This lists them one by one,
    // and what compares them would hold all of them.
    let whole = ["ls-tree", "-r", "-z", "--name-only", "--full-tree", commit];
    let all = list_of(own.owned(folder), &whole).await?;

    let mut files = Vec::new();
    if let Some(base) = base {
        let changed = [
            "diff-tree",
            "-r",
            "-z",
            "--no-renames",
            "--name-status",
            base,
            commit,
        ];
        let listed = list_of(own.owned(folder), &changed).await?;
        let mut parts = listed.split(|byte| *byte == 0);
        while let (Some(letter), Some(path)) = (parts.next(), parts.next()) {
            let letter = letter.first().map_or('M', |byte| char::from(*byte));
            files.push((letter, path.to_vec()));
        }
    } else {
        let paths = all.split(|byte| *byte == 0).filter(|it| !it.is_empty());
        files.extend(paths.map(|path| ('A', path.to_vec())));
    }

    let (mut patch, mut is_cut) = (Vec::new(), false);
    let mut authors = BTreeSet::new();
    if let Some(base) = base {
        let mut diff = own.owned(folder);
        diff.args(["diff-tree", "-r", "-p", "--full-index", "--no-renames"]);
        diff.args(["--no-color", "--no-ext-diff", "--no-textconv"]);
        diff.args(["--src-prefix=a/", "--dst-prefix=b/", "--submodule=short"]);
        diff.args([base, commit]);
        let limits = Limits {
            bytes: most,
            ..limits
        };
        let ended = limits.run(diff, own.folder()).await?;
        is_cut = !ended.is_whole();
        patch = if is_cut {
            ended.printed
        } else {
            ended.or_else(String::new)?
        };
        if patch.len() as u64 > most {
            patch.truncate(usize::try_from(most).unwrap_or(usize::MAX));
            is_cut = true;
        }

        let mut list = own.owned(folder);
        list.args(["rev-list", "--no-commit-header", "--format=%an%x00"]);
        list.args([MOST_COMMITS, commit, &format!("^{base}")]);
        let limits = Limits {
            time: ASKING,
            bytes: LARGEST_ANSWER,
            memory: LARGEST_IN_MEMORY,
        };
        let named = limits.run(list, own.folder()).await?.or_else(String::new)?;
        let named = named.split(|byte| *byte == 0);
        let named = named.map(|name| String::from_utf8_lossy(name).trim().to_owned());
        authors.extend(named.filter(|name| !name.is_empty()));
    }
    Ok(Difference {
        files,
        patch,
        is_cut,
        authors: authors.into_iter().take(MOST_AUTHORS).collect(),
    })
}

impl Remote {
    /// One that no checkout knows, at an address that [`address_of`] takes. `folder` is outside of
    /// every repository, so only the person's own settings count, also what they say to use in the
    /// place of an address.
    pub(super) async fn new(url: &str, folder: &Path) -> Result<Self> {
        let refused = || {
            Error::Invalid(
                "Flab gets this only from an address with https or SSH, and your Git's settings \
                 (`insteadOf`) count too"
                    .to_owned(),
            )
        };
        let address = address_of(url).ok_or_else(refused)?;
        let mut ask = outside(folder);
        ask.args(["ls-remote", "--get-url", "--end-of-options", url]);
        let url = output(ask).await?.trim_end_matches('\n').to_owned();
        address_of(&url).ok_or_else(refused)?;
        Ok(Self {
            address,
            name: String::new(),
            url,
            settings: settings_in(start::outside(folder)).await?,
            said: Said::default(),
        })
    }

    /// With this program in the place of SSH.
    #[cfg(test)]
    pub(super) fn for_tests(url: &str, ssh: &str) -> Self {
        Self {
            address: address_of(url).unwrap(),
            name: String::new(),
            url: url.to_owned(),
            settings: vec![(SSH_COMMAND.to_owned(), ssh.to_owned())],
            said: Said::default(),
        }
    }

    /// What the checkout says about signing in and Flab doesn't use, in words that say what to do.
    pub fn unused(&self) -> Option<String> {
        self.said.words(false)
    }

    /// Makes a command of Git reach this remote as the person would, but without a question, and with
    /// nothing else of their settings.
    pub(super) fn reach(&self, mut command: Command) -> Command {
        for name in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
            command.env(name, "/dev/null");
        }
        command.env("GIT_CONFIG_NOSYSTEM", "1");
        // In variables, because every user of this computer can read arguments.
        command.env("GIT_CONFIG_COUNT", self.settings.len().to_string());
        for (number, (name, value)) in self.settings.iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{number}"), name);
            command.env(format!("GIT_CONFIG_VALUE_{number}"), value);
        }
        command.env("GIT_ALLOW_PROTOCOL", "https:ssh");
        // Nobody sees a question of Git, of SSH or of the program that keeps the passwords.
        command.env("GIT_TERMINAL_PROMPT", "0");
        command.env("GIT_ASKPASS", "").env("SSH_ASKPASS", "");
        command.env("SSH_ASKPASS_REQUIRE", "never");
        command.env("GCM_INTERACTIVE", "never");
        command.env("GIT_SSH_COMMAND", self.ssh());
        // Some of the words are looked at below.
        command.env("LC_ALL", "C").env("LANGUAGE", "C");
        command
    }

    /// The person's own command for SSH, told not to ask.
    fn ssh(&self) -> OsString {
        let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        let mut settings = self.settings.iter().rev();
        let own = settings.find(|(name, _)| name == SSH_COMMAND);
        let command = set("GIT_SSH_COMMAND")
            .or_else(|| own.map(|(_, command)| command.into()))
            .or_else(|| {
                // This one is a program and not a line for a shell.
                let program = set("GIT_SSH")?.into_string().ok()?;
                Some(quoted(Path::new(&program)).into())
            });
        let mut command = command.unwrap_or_else(|| "ssh".into());
        // Another program may not know the option.
        let first = command.as_bytes().split(|byte| *byte == b' ').next();
        let program = first.map(|first| Path::new(OsStr::from_bytes(first)).file_name());
        if program.flatten() == Some(OsStr::new("ssh")) {
            command.push(" -o BatchMode=yes");
        }
        command
    }

    /// Why Git couldn't, in words that say what to do.
    fn trouble(&self, said: &str) -> Error {
        let address = &self.address;
        let has = |all: &[&str]| all.iter().any(|one| said.contains(one));
        // A password can be in the address of the remote.
        let said = said.replace(&self.url, address);
        let said: Vec<_> = said.lines().map(str::trim).collect();
        let said = said.join(" ");
        let said = match said.char_indices().nth_back(SAID) {
            Some((at, _)) => &said[at..],
            None => &said,
        };
        let why = if has(&["Host key verification failed"]) {
            format!(
                "your SSH doesn't know the host of {address} yet, and Flab doesn't answer that for \
                 you. Connect to it once in a terminal, such as with `git fetch` in your checkout"
            )
        } else if has(&[
            "terminal prompts disabled",
            "could not read Username",
            "could not read Password",
            "Authentication failed",
            "Permission denied",
        ]) {
            format!(
                "{address} needs a sign-in that your Git doesn't have without a question. Sign in \
                 once in a terminal, such as with `git fetch` in your checkout, and look again. It \
                 said: {said}"
            )
        } else {
            format!("Git can't get it from {address}: {said}")
        };
        Error::Git(match self.said.words(true) {
            Some(unused) => format!("{why}. {unused}"),
            None => why,
        })
    }
}

/// Git in a folder that is no repository, whatever there is above it.
pub(super) fn outside(folder: &Path) -> Command {
    let mut command = Command::from(start::outside(folder));
    command.env(process::RUN_DIR, folder).kill_on_drop(true);
    command
}

/// How much one command may take.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub time: Duration,
    /// Of what it prints and writes.
    pub bytes: u64,
    /// Of any one thing that Git takes into memory.
    pub memory: &'static str,
}

/// How a command ended, with what it printed until then.
pub(super) struct Ended {
    printed: Vec<u8>,
    end: End,
}

enum End {
    Done,
    Failed(String),
    /// It was stopped, because it reached this limit.
    Stopped(String),
}

impl Ended {
    fn is_whole(&self) -> bool {
        !matches!(self.end, End::Stopped(_))
    }

    /// What it printed, or why the remote couldn't.
    pub(super) fn or_said(self, remote: &Remote) -> Result<Vec<u8>> {
        match self.end {
            End::Done => Ok(self.printed),
            End::Failed(said) => Err(remote.trouble(&said)),
            End::Stopped(why) => Err(Error::Git(format!("{} {why}", remote.address))),
        }
    }

    /// What it printed. If it was stopped, `why` says more than the limit.
    pub(super) fn or_else(self, why: impl FnOnce() -> String) -> Result<Vec<u8>> {
        match self.end {
            End::Done => Ok(self.printed),
            End::Failed(said) => Err(Error::Git(said.trim().to_owned())),
            End::Stopped(reason) => {
                let why = why();
                let why = if why.is_empty() { reason } else { why };
                Err(Error::Invalid(why))
            }
        }
    }
}

impl Limits {
    /// The same command, with limits that also hold for what it starts itself, such as the helper of
    /// `git fetch` that puts together what came. Flab doesn't stop that one, and it goes on when `git
    /// fetch` is stopped. So the system ends whatever has worked for as long as two threads can.
    fn confined(self, command: &Command) -> Command {
        let command = command.as_std();
        let folder = command.get_current_dir().unwrap_or(Path::new("/"));
        let mut confined = Command::new("sh");
        confined
            .current_dir(folder)
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        // If the limit is lower already, that one stays. None at all would end it at once.
        let line = format!(
            "ulimit -t {} 2>/dev/null; exec \"$@\"",
            2 * self.time.as_secs().max(1)
        );
        confined.args(["-c", &line, "sh"]);
        confined.arg(command.get_program()).args(command.get_args());
        for (name, value) in command.get_envs() {
            match value {
                Some(value) => confined.env(name, value),
                None => confined.env_remove(name),
            };
        }
        confined.env("GIT_ALLOC_LIMIT", self.memory);
        confined
    }

    /// Runs a command that may write into `folder`. One that reaches a limit is stopped: that process,
    /// which Flab started, and no other.
    ///
    /// What it says goes into files there, so that it counts too, and so that nobody waits for a
    /// helper of SSH that stays behind and still holds a pipe.
    pub(super) async fn run(self, command: Command, folder: &Path) -> Result<Ended> {
        self.run_with(command, folder, None).await
    }

    /// The same, for a command that reads what there is in a file.
    pub(super) async fn run_with(
        self,
        command: Command,
        folder: &Path,
        input: Option<File>,
    ) -> Result<Ended> {
        start::check(command.as_std())?;
        let place = tempfile::Builder::new().prefix(".said-").tempdir_in(folder);
        let place = place.map_err(at(folder))?;
        let file = |name: &str| {
            let path = place.path().join(name);
            let file = File::create(&path).map_err(at(&path))?;
            Ok::<_, Error>((path, file))
        };
        let ((printed, out), (said, err)) = (file("printed")?, file("said")?);
        let mut command = self.confined(&command);
        command.stdout(out).stderr(err);
        if let Some(input) = input {
            command.stdin(input);
        }
        let before = size_of(folder);
        let broken = |error: std::io::Error| Error::Git(error.to_string());
        let mut child = process::Process::spawn(command).map_err(broken)?;
        // It would hold the files open.
        let too_large = async {
            loop {
                tokio::time::sleep(POLL).await;
                let folder = folder.to_owned();
                let now = tokio::task::spawn_blocking(move || size_of(&folder)).await;
                if now.is_ok_and(|now| now.saturating_sub(before) > self.bytes) {
                    break;
                }
            }
        };
        let is_too_large = || size_of(folder).saturating_sub(before) > self.bytes;
        let large = || {
            format!(
                "answers with more than {} MB",
                self.bytes.div_ceil(1_000_000)
            )
        };
        let end = tokio::select! {
            status = child.wait() => match status.map_err(broken)? {
                _ if is_too_large() => End::Stopped(large()),
                status if status.success() => End::Done,
                _ => End::Failed(plain(&end_of(&said)?)),
            },
            () = too_large => End::Stopped(large()),
            () = tokio::time::sleep(self.time) => {
                End::Stopped(format!("didn't answer within {} seconds", self.time.as_secs()))
            }
        };
        if let End::Stopped(_) = end {
            let id = child.id();
            let stopped = child.stop(Duration::ZERO).await;
            stopped.map_err(|source| Error::Unstoppable { id, source })?;
        }
        Ok(Ended {
            printed: fs::read(&printed).map_err(at(&printed))?,
            end,
        })
    }
}

/// Somebody else chose most of these words, and they get onto a page and into a terminal.
fn plain(said: &[u8]) -> String {
    let said = String::from_utf8_lossy(said);
    said.replace(|c| c != '\n' && flab_factory::hides_text(c), " ")
}

/// The end of a file, which is as much as a message needs.
fn end_of(path: &PathBuf) -> Result<Vec<u8>> {
    let text = fs::read(path).map_err(at(path))?;
    Ok(text[text.len().saturating_sub(8 * SAID)..].to_vec())
}

/// How much is in a folder. Links aren't followed, so what the private repository borrows doesn't
/// count.
fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    let sizes = entries.flatten().map(|entry| match entry.metadata() {
        Ok(about) if about.is_dir() => size_of(&entry.path()),
        Ok(about) => about.len(),
        Err(_) => 0,
    });
    sizes.sum()
}

/// The place of the private repository in the folder that [`fetch`] was given.
pub fn repository_in(folder: &Path) -> PathBuf {
    folder.join(REPOSITORY)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::program;

    const ADDRESS: &str = "example.com/acme/shop";
    const BRANCH: &str = "refs/heads/feature";

    /// Somebody's repository `there`, a checkout `here` with older content, and a program instead of
    /// SSH that finds the repository on this computer.
    struct Bench(tempfile::TempDir);

    impl Bench {
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.run(
                "git init -q -b main there && cd there && echo a > a && git add a \
                 && git commit -qm start && cd .. && git clone -q there here && cd there \
                 && echo b > a && git commit -qam newer && git checkout -qb feature",
            );
            let script = "#!/bin/sh\ncase \"$1\" in -G) exit 1;; esac\n\
                          echo \"$*\" >> \"${0%/*}/asked\"\n\
                          cd \"${0%/*}\" && unset GIT_ALLOC_LIMIT && exec git-upload-pack there\n";
            bench.ssh(script);
            bench.run("git -C here remote set-url origin git@example.com:acme/shop.git");
            bench
        }

        fn ssh(&self, script: &str) {
            let path = self.path("fake-ssh");
            program::write(&path, script);
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.path().canonicalize().unwrap().join(name)
        }

        fn run(&self, line: &str) -> String {
            let mut shell = std::process::Command::new("sh");
            shell.current_dir(self.path("")).args(["-ec", line]);
            for who in ["AUTHOR", "COMMITTER"] {
                shell.env(format!("GIT_{who}_NAME"), "robin");
                shell.env(format!("GIT_{who}_EMAIL"), "robin@example.com");
            }
            shell.env("GIT_CONFIG_GLOBAL", "/dev/null");
            let output = shell.output().unwrap();
            let said = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{line}: {said}");
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        }

        /// As if the program in the place of SSH was in the person's own settings.
        async fn remote(&self) -> Remote {
            let mut remote = remote(&self.path("here"), ADDRESS).await.unwrap();
            let ssh = self.path("fake-ssh").display().to_string();
            remote.settings.push((SSH_COMMAND.to_owned(), ssh));
            remote
        }

        /// A new folder with what was fetched into it.
        async fn fetch(&self, name: &str) -> (PathBuf, Result<Fetched>) {
            // What people of that repository begin with.
            self.run("git -C there symbolic-ref HEAD refs/heads/main");
            let folder = self.path("look");
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir(&folder).unwrap();
            let fetched = fetch(&folder, &self.path("here"), &self.remote().await, name).await;
            (folder, fetched)
        }

        /// Every file of the checkout and of its `.git`, with what is in it and when it changed.
        fn here(&self) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
            fn add(all: &mut BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)>, folder: &Path) {
                for entry in fs::read_dir(folder).unwrap() {
                    let path = entry.unwrap().path();
                    let about = fs::symlink_metadata(&path).unwrap();
                    if about.is_dir() {
                        add(all, &path);
                    }
                    let bytes = if about.is_file() {
                        fs::read(&path).unwrap()
                    } else {
                        Vec::new()
                    };
                    all.insert(path, (bytes, about.modified().unwrap()));
                }
            }
            let mut all = BTreeMap::new();
            add(&mut all, &self.path("here"));
            all
        }
    }

    #[test]
    fn an_address_is_read_from_the_forms_of_a_remote() {
        for (url, address) in [
            ("https://github.com/acme/shop.git", "github.com/acme/shop"),
            (
                "https://robin:secret@github.com/acme/shop/",
                "github.com/acme/shop",
            ),
            ("https://github.com:443/acme/shop", "github.com/acme/shop"),
            (
                "https://git.example.com:3000/a/b/c",
                "git.example.com:3000/a/b/c",
            ),
            ("git@github.com:acme/shop.git", "github.com/acme/shop"),
            ("github.com:/acme/shop", "github.com/acme/shop"),
            (
                "ssh://git@example.com:2222/acme/shop.git",
                "example.com/acme/shop",
            ),
        ] {
            assert_eq!(address_of(url).as_deref(), Some(address), "{url}");
        }
        for url in [
            "",
            "/srv/git/shop.git",
            "../shop",
            "./a:b",
            "file:///srv/shop",
            "http://github.com/acme/shop",
            "git://github.com/acme/shop",
            "ext::sh -c touch% x",
            "ext::sh",
            "https://github.com",
            "https://github.com/",
            "-oProxyCommand=x:acme/shop",
            "ssh://-oProxyCommand=x/acme/shop",
            "git@github.com:-acme",
            "git@-github.com:acme/shop",
            "https://github.com/acme/shop\n--upload-pack=x",
        ] {
            assert_eq!(address_of(url), None, "{url}");
        }
    }

    #[test]
    fn a_name_that_git_could_take_for_something_else_is_refused() {
        for name in [
            "refs/heads/main",
            "refs/heads/robin/fix-1.2",
            // The whole name is given to Git, so this one is only a branch.
            "refs/heads/--upload-pack=x",
            "refs/pull/7/head",
        ] {
            check_ref(name).unwrap();
        }
        for name in [
            "",
            "main",
            "HEAD",
            "--upload-pack=touch",
            "-refs/heads/main",
            "+refs/heads/main",
            "refs/heads/",
            "refs/heads/a:refs/heads/main",
            "refs/heads/../../config",
            "refs/heads/a/../b",
            "refs/heads/.git",
            "refs/heads/a.lock",
            "refs/heads/a.lock/b",
            "refs/heads/a//b",
            "refs/heads/a/",
            "refs/heads/*",
            "refs/heads/a b",
            "refs/heads/a\nb",
            "refs/heads/@{1}",
            "refs/heads/a.",
            "refs/tags/v1",
            "refs/pull/7/merge",
            "refs/pull//head",
            "refs/pull/x/head",
            "refs/pull/7/head/head",
        ] {
            assert!(check_ref(name).is_err(), "{name}");
        }
    }

    #[tokio::test]
    async fn a_branch_is_fetched_and_the_checkout_stays_as_it_was() {
        let bench = Bench::new();
        // Traps for whoever checks it out or reads its configuration.
        bench.run(
            "git init -q sub && git -C sub commit -qm s --allow-empty && cd there \
             && mkdir -p .githooks .claude && printf '#!/bin/sh\\ntouch ../../ran\\n' > .githooks/post-checkout \
             && chmod +x .githooks/post-checkout && echo '{}' > .claude/settings.json \
             && printf '* filter=trap diff=trap\\n' > .gitattributes && ln -s ../../here/a out \
             && git add . && git -c protocol.file.allow=always submodule --quiet add ../sub sub \
             && git commit -qm traps && git tag -a v1 -m v1",
        );
        // These would run, if Flab let them.
        bench.run(
            "mkdir -p here/.git/hooks && for hook in reference-transaction post-checkout post-merge; do \
             printf '#!/bin/sh\\ntouch %s/ran\\n' \"$PWD\" > here/.git/hooks/$hook; \
             chmod +x here/.git/hooks/$hook; done; cd here \
             && git config filter.trap.smudge \"touch $PWD/../ran\" \
             && git config diff.trap.textconv \"touch $PWD/../ran; cat\" \
             && git config diff.trap.command \"touch $PWD/../ran\" \
             && git config core.fsmonitor \"touch $PWD/../ran\" \
             && git config core.alternateRefsCommand \"touch $PWD/../ran\" \
             && git config core.sshCommand \"touch $PWD/../ran\" \
             && git config credential.helper \"!touch $PWD/../ran\" \
             && git config core.askPass \"$PWD/../ran\" \
             && git config remote.origin.uploadpack \"touch $PWD/../ran\" \
             && git config fetch.prune true && git config fetch.recurseSubmodules true \
             && echo mine > a && echo new > untracked",
        );
        let before = bench.here();
        let (folder, fetched) = bench.fetch(BRANCH).await;
        let fetched = fetched.unwrap();
        assert_eq!(fetched.commit, bench.run("git -C there rev-parse feature"));
        // The checkout is older than the branch began, and what others did since doesn't count.
        let base = fetched.base.unwrap();
        assert_eq!(base.branch, "main");
        assert_eq!(base.commit, bench.run("git -C there rev-parse main"));

        let difference = difference(&folder, &fetched.commit, Some(&base.commit), 1_000_000);
        let difference = difference.await.unwrap();
        let files = difference.files.iter();
        let files: Vec<_> = files
            .map(|(letter, path)| format!("{letter} {}", String::from_utf8_lossy(path)))
            .collect();
        assert_eq!(
            files,
            [
                "A .claude/settings.json",
                "A .gitattributes",
                "A .githooks/post-checkout",
                "A .gitmodules",
                "A out",
                "A sub",
            ]
        );
        assert_eq!(difference.authors, ["robin"]);
        let patch = String::from_utf8(difference.patch).unwrap();
        assert!(patch.contains("+* filter=trap diff=trap"), "{patch}");
        assert!(!difference.is_cut);

        assert_eq!(bench.here(), before);
        assert!(!bench.path("ran").exists());
        let tags = bench.run("git -C look/repo.git tag; git -C here tag");
        assert_eq!(tags, "");
        // Without a base, all of it is new to whoever looks.
        let all = super::difference(&folder, &fetched.commit, None, 10)
            .await
            .unwrap();
        assert!(all.files.iter().any(|(_, path)| path == b"a"));
        assert!(all.patch.is_empty() && all.authors.is_empty());
    }

    #[tokio::test]
    async fn a_checkout_that_is_a_linked_worktree_or_shallow_is_only_read_too() {
        for made in [
            "mv here main && git -C main worktree add -q --detach ../here",
            "mv here main && ln -s main here",
            "git clone -q --depth 1 file://$PWD/there cut && cp here/.git/config cut/.git/config \
             && mv here main && mv cut here",
        ] {
            let bench = Bench::new();
            bench.run("cd there && echo c > c && git add c && git commit -qm c");
            bench.run(made);
            let list = "find main here -printf '%p %T@ %s\\n' | sort";
            let before = bench.run(list);
            let (folder, fetched) = bench.fetch(BRANCH).await;
            let fetched = fetched.unwrap();
            assert_eq!(fetched.commit, bench.run("git -C there rev-parse feature"));
            let all = difference(&folder, &fetched.commit, None, 10).await;
            assert_eq!(all.unwrap().files.len(), 2, "{made}");
            assert_eq!(bench.run(list), before, "{made}");
        }
    }

    #[tokio::test]
    async fn a_checkout_without_all_objects_does_not_get_them_by_this() {
        let bench = Bench::new();
        bench.run(
            "git -C there config uploadpack.allowFilter true && seq 2000 > there/long \
             && git -C there add long && git -C there commit -qm long \
             && git clone -q --no-checkout --filter=blob:none file://$PWD/there cut \
             && git -C cut remote set-url origin git@example.com:acme/shop.git \
             && rm -r here && mv cut here \
             && echo more >> there/long && git -C there commit -qam more",
        );
        let before = bench.here();
        let (_, fetched) = bench.fetch(BRANCH).await;
        // Git would go and get them, if it knew where from. So this fails, and says so.
        assert!(fetched.is_err());
        assert_eq!(bench.here(), before);
    }

    #[tokio::test]
    async fn the_name_of_a_branch_is_never_an_option() {
        let bench = Bench::new();
        bench.run("git -C there update-ref refs/heads/--upload-pack=touch feature");
        let (_, fetched) = bench.fetch("refs/heads/--upload-pack=touch").await;
        assert_eq!(
            fetched.unwrap().commit,
            bench.run("git -C there rev-parse feature")
        );
        let (_, refused) = bench.fetch("--upload-pack=touch ran").await;
        assert!(refused.is_err());
        assert!(!bench.path("look/ran").exists() && !bench.path("ran").exists());
    }

    #[tokio::test]
    async fn a_remote_says_what_it_has_now() {
        let bench = Bench::new();
        let remote = bench.remote().await;
        let folder = bench.path("here/..").canonicalize().unwrap();
        let tips = async |name: &str| super::tips(&remote, &folder, name).await.unwrap();
        let first = tips(BRANCH).await;
        assert_eq!(
            first.commit.unwrap(),
            bench.run("git -C there rev-parse feature")
        );
        // The one that the other side is on.
        assert_eq!(first.default.as_deref(), Some("feature"));
        bench.run("git -C there commit -qm more --allow-empty");
        let second = tips(BRANCH).await;
        assert_eq!(
            second.commit.unwrap(),
            bench.run("git -C there rev-parse feature")
        );
        assert_eq!(tips("refs/heads/gone").await.commit, None);
        // One that only ends like the wanted one is another one.
        bench.run("git -C there update-ref refs/other/refs/pull/7/head feature");
        assert_eq!(tips("refs/pull/7/head").await.commit, None);
        let (_, gone) = bench.fetch("refs/heads/gone").await;
        let gone = gone.unwrap_err().to_string();
        assert!(gone.contains("has no refs/heads/gone any more"), "{gone}");
    }

    #[tokio::test]
    async fn only_a_remote_with_the_same_address_counts() {
        let bench = Bench::new();
        let here = bench.path("here");
        for url in [
            "https://example.com/acme/shop2",
            "http://example.com/acme/shop",
        ] {
            bench.run(&format!("git -C here remote set-url origin {url}"));
            let error = remote(&here, ADDRESS).await.err().unwrap().to_string();
            assert!(error.contains("no remote of"), "{error}");
        }
        // What the person's settings make of an address is what is used.
        bench.run(
            "cd here && git remote set-url origin https://user:secret@short/shop \
             && git config url.git@example.com:acme/.insteadOf https://user:secret@short/",
        );
        let found = remote(&here, ADDRESS).await.unwrap();
        assert_eq!(found.url, "git@example.com:acme/shop");
        bench.run("cd here && git config --unset url.git@example.com:acme/.insteadOf");
        let error = remote(&here, ADDRESS).await.err().unwrap().to_string();
        assert!(error.contains("origin, which is short/shop"), "{error}");
        assert!(!error.contains("secret"), "{error}");
    }

    #[test]
    fn only_a_key_is_read_from_a_command_for_ssh() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let key = folder.join("id_work");
        let spaced = folder.join("my key");
        fs::write(&key, "").unwrap();
        fs::write(&spaced, "").unwrap();
        let (file, spaced_file) = (key.display(), spaced.display());
        for command in [
            format!("ssh -i {file}"),
            format!(" ssh  -i  {file} "),
            format!("ssh -i '{file}'"),
            format!("ssh -i \"{file}\" -o IdentitiesOnly=yes"),
            format!("ssh -o IdentitiesOnly=yes -i {file}"),
        ] {
            assert_eq!(key_in(&command).as_ref(), Some(&key), "{command}");
        }
        let command = format!("ssh -i '{spaced_file}'");
        assert_eq!(key_in(&command), Some(spaced.clone()));
        fs::write(folder.join("a$b"), "").unwrap();
        fs::write(folder.join("a%h"), "").unwrap();
        for command in [
            "ssh".to_owned(),
            String::new(),
            "ssh -i".to_owned(),
            "ssh -i ''".to_owned(),
            format!("ssh -i {file}x"),
            format!("ssh -i {}", folder.display()),
            "ssh -i id_work".to_owned(),
            format!("ssh -i {spaced_file}"),
            format!("ssh -i '{file}"),
            format!("ssh -i '{file}'x"),
            format!("ssh -i {file}; touch x"),
            format!("ssh -i {file};touch x"),
            format!("ssh -i {file}\ntouch x"),
            format!("ssh -i {file} -i {file}"),
            format!("ssh -i {file} -o ProxyCommand=x"),
            format!("ssh -i {file} -o IdentitiesOnly=yes -v"),
            format!("ssh -i {file} -F /dev/null"),
            format!("ssh -i '{}/a$b'", folder.display()),
            format!("ssh -i {}/a%h", folder.display()),
            format!("ssh -i $(echo {file})"),
            format!("/usr/bin/ssh -i {file}"),
            format!("./ssh -i {file}"),
            format!("x ssh -i {file}"),
            format!("sshx -i {file}"),
        ] {
            assert_eq!(key_in(&command), None, "{command}");
        }
    }

    #[tokio::test]
    async fn of_a_checkout_only_a_key_counts_and_the_rest_is_named() {
        let bench = Bench::new();
        let here = bench.path("here");
        assert_eq!(remote(&here, ADDRESS).await.unwrap().unused(), None);

        bench.run("touch 'my key' && git -C here config core.sshCommand \"ssh -i '$PWD/my key'\"");
        let found = remote(&here, ADDRESS).await.unwrap();
        let key = bench.path("my key");
        let command = format!("ssh -i '{}' -o IdentitiesOnly=yes", key.display());
        let settings = [(SSH_COMMAND.to_owned(), command.clone())];
        assert!(found.settings.ends_with(&[
            settings[0].clone(),
            (SSH_VARIANT.to_owned(), "ssh".to_owned())
        ]));
        assert_eq!(found.unused(), None);

        bench.run(
            "cd here && git config core.sshCommand 'ssh -v' && git config http.proxy http://x \
             && git config http.sslVerify false && git config http.sslCAInfo x \
             && git config http.https://robin:secret@example.com/.extraHeader 'A: secret' \
             && git config http.cookieFile x && git config http.curloptResolve x \
             && git config credential.helper x && git config credential.https://example.com.helper x",
        );
        let found = remote(&here, ADDRESS).await.unwrap();
        let of_checkout = ["x", "http://x", "A: secret", "ssh -v", "false"];
        for (name, value) in &found.settings {
            assert!(!of_checkout.contains(&value.as_str()), "{name}");
        }
        let said = found.unused().unwrap();
        for name in [
            "core.sshcommand",
            "http.proxy",
            "http.sslverify",
            "http.sslcainfo",
            "http.extraheader",
            "http.cookiefile",
            "http.curloptresolve",
            "credential.helper",
        ] {
            assert!(said.contains(&format!("`{name}`")), "{name}: {said}");
        }
        assert!(said.contains("git config --global"), "{said}");
        assert!(!said.contains("secret"), "{said}");
        // Who doesn't get in reads it too.
        let why = found.trouble("Permission denied (publickey).").to_string();
        assert!(
            why.contains("needs a sign-in") && why.contains(&said),
            "{why}"
        );
    }

    /// Git asks the helpers that it gets, in their order.
    #[tokio::test]
    async fn the_persons_own_helper_signs_in_and_the_one_of_the_checkout_does_not() {
        let bench = Bench::new();
        bench.run(
            "git -C here config credential.helper \"!touch $PWD/ran; echo password=theirs; :\"",
        );
        let mut found = remote(&bench.path("here"), ADDRESS).await.unwrap();
        let own = "!f() { test \"$1\" = get && echo username=robin && echo password=mine; }; f";
        let own = ("credential.helper".to_owned(), own.to_owned());
        found.settings.insert(0, own);
        let asked = bench.path("asked-for");
        fs::write(&asked, "protocol=https\nhost=example.com\n\n").unwrap();
        let mut fill = found.reach(outside(&bench.path("")));
        fill.args(["credential", "fill"]);
        fill.stdin(File::open(&asked).unwrap());
        let answer = output(fill).await.unwrap();
        assert!(answer.contains("password=mine"), "{answer}");
        assert!(!bench.path("ran").exists());
    }

    #[tokio::test]
    async fn a_remote_that_asks_gets_no_answer_and_the_reason_says_so() {
        let bench = Bench::new();
        // It would ask on the terminal, or with a window.
        bench.ssh(
            "#!/bin/sh\ncase \"$1\" in -G) exit 1;; esac\n\
             test -z \"$SSH_ASKPASS$GIT_ASKPASS\" && test \"$GIT_TERMINAL_PROMPT\" = 0 \
             && echo 'robin@example.com: Permission denied (publickey).' >&2; exit 255\n",
        );
        let (_, refused) = bench.fetch(BRANCH).await;
        let refused = refused.unwrap_err().to_string();
        assert!(refused.contains("needs a sign-in"), "{refused}");
        assert!(refused.contains("git fetch"), "{refused}");
    }

    #[tokio::test]
    async fn an_answer_without_an_end_is_stopped() {
        let bench = Bench::new();
        let limits = |seconds, bytes| Limits {
            time: Duration::from_secs(seconds),
            bytes,
            memory: LARGEST_IN_MEMORY,
        };
        let run = async |line: &str, limits: Limits| {
            let mut command = process::command("sh", &bench.path(""), &bench.path(""));
            command.args(["-c", line]);
            limits.run(command, &bench.path("")).await.unwrap()
        };
        let slow = run("exec sleep 30", limits(1, 1_000)).await;
        let End::Stopped(why) = slow.end else {
            panic!("it went on");
        };
        assert!(why.contains("within 1 seconds"), "{why}");
        for line in [
            "exec cat /dev/zero",
            "exec cat /dev/zero >&2",
            "exec cat /dev/zero > file",
        ] {
            let large = run(line, limits(20, 100_000)).await;
            assert!(!large.is_whole(), "{line}");
        }
        let _ = fs::remove_file(bench.path("file"));
        // A helper that stays behind and holds what was said keeps nobody waiting.
        let left = run("(sleep 5; echo late) & echo now", limits(3, 1_000)).await;
        assert!(left.is_whole() && left.printed == b"now\n");

        let folder = bench.path("look");
        fs::create_dir(&folder).unwrap();
        bench.run(
            "cd there && head -c 300000 /dev/urandom > big && git add big && git commit -qm big",
        );
        let (here, remote) = (bench.path("here"), bench.remote().await);
        let large = fetch_within(&folder, &here, &remote, BRANCH, limits(20, 1_000)).await;
        let large = large.unwrap_err().to_string();
        assert!(large.contains("answers with more than"), "{large}");
    }

    #[tokio::test]
    async fn what_a_stopped_command_left_behind_comes_to_an_end() {
        let bench = Bench::new();
        let limits = Limits {
            time: Duration::from_secs(1),
            bytes: 1_000,
            memory: LARGEST_IN_MEMORY,
        };
        // The one behind works without an end, and Flab knows only the one that started it.
        let line = "(while :; do :; done; ) & echo $! > ../helper; exec sleep 30";
        let place = bench.path("place");
        fs::create_dir(&place).unwrap();
        let mut command = process::command("sh", &place, &place);
        command.args(["-c", line]);
        assert!(!limits.run(command, &place).await.unwrap().is_whole());
        let helper = fs::read_to_string(bench.path("helper")).unwrap();
        let helper = Path::new("/proc").join(helper.trim());
        // Two seconds of work can take long on a busy machine.
        for _ in 0..1200 {
            let state = fs::read_to_string(helper.join("stat")).unwrap_or_default();
            if state.is_empty() || state.contains(") Z ") {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("it goes on");
    }

    #[tokio::test]
    async fn a_few_bytes_that_stand_for_gigabytes_are_refused() {
        let bench = Bench::new();
        // They take almost no space on the way, and Git reads a commit as a whole.
        bench.run(
            "cd there && commit=$({ git cat-file commit HEAD; head -c 20000000 /dev/zero | tr '\\0' a; } \
             | git hash-object -t commit -w --stdin) && git update-ref refs/heads/feature $commit",
        );
        let folder = bench.path("look");
        let (here, remote) = (bench.path("here"), bench.remote().await);
        for (memory, fits) in [("10m", false), (LARGEST_IN_MEMORY, true)] {
            fs::create_dir(&folder).unwrap();
            let limits = Limits {
                time: Duration::from_secs(60),
                bytes: 1_000_000,
                memory,
            };
            let fetched = fetch_within(&folder, &here, &remote, BRANCH, limits).await;
            let said = fetched.as_ref().err().map(ToString::to_string);
            assert_eq!(fetched.is_ok(), fits, "{said:?}");
            assert!(fits || said.unwrap().contains("over limit"));
            fs::remove_dir_all(&folder).unwrap();
        }
    }

    #[tokio::test]
    async fn a_few_bytes_that_stand_for_millions_of_files_are_refused() {
        let bench = Bench::new();
        // Each folder has the next one 32 times.
        bench.run(
            "cd there && tree=$(printf x | git hash-object -w --stdin) && kind='100644 blob' \
             && for level in 1 2 3 4 5; do tree=$(for name in $(seq 32); do \
             printf '%s %s\\t%s\\n' \"$kind\" $tree $name; done | git mktree); kind='040000 tree'; done \
             && git update-ref refs/heads/feature $(git commit-tree $tree -p main -m bomb)",
        );
        let (folder, fetched) = bench.fetch(BRANCH).await;
        let fetched = fetched.unwrap();
        let base = fetched.base.map(|base| base.commit);
        for base in [base.as_deref(), None] {
            let refused = difference(&folder, &fetched.commit, base, 1_000).await;
            let refused = refused.unwrap_err().to_string();
            assert!(
                refused.contains("more files than Flab can list"),
                "{refused}"
            );
        }
    }
}
