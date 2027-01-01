//! The files of one tool in the Flab repository, or of another folder in it, and changing them with a commit. Everything else in
//! the repository stays as it is. See `docs/decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first`.
//!
//! All of this blocks, for some hundredths of a second.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Write as _};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use flab_runner::git::{Place, REASON, View, ask, in_a_new, in_the_persons_name, outside};
use serde::Serialize;

use crate::error::at;
use crate::{Error, Result};

/// As many as the page shows of the history of a tool.
const MOST_CHANGES: &str = "--max-count=200";
/// What a new commit replaces if there is none yet.
const NOTHING: &str = "0000000000000000000000000000000000000000";
const TOOLS: &str = "tools";

/// Files by their path in the folder of a tool.
pub type Files = BTreeMap<String, File>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub bytes: Vec<u8>,
    /// Somebody may start it.
    pub runs: bool,
}

/// What to do with some files of a tool. Without a file, it goes away.
pub type Edits = BTreeMap<String, Option<File>>;

/// A commit that changed a tool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    pub commit: String,
    pub by: String,
    pub at: String,
    pub message: String,
    /// Whether the tool was there afterwards.
    pub there: bool,
}

/// The state of a tool in the folder.
pub struct Now {
    /// Those that are in Git, or would be with `git add`.
    pub files: Files,
    /// Those that aren't in the latest commit like this, or are missing.
    pub uncommitted: BTreeSet<String>,
    /// Those that are staged, and then changed again.
    half_staged: BTreeSet<String>,
}

impl Now {
    /// Several of them as one, each file under the name of its folder.
    pub(crate) fn of_all<'a>(all: impl IntoIterator<Item = (&'a str, &'a Now)>) -> Self {
        let mut whole = Self {
            files: Files::new(),
            uncommitted: BTreeSet::new(),
            half_staged: BTreeSet::new(),
        };
        for (folder, now) in all {
            let under = |name: &String| format!("{folder}/{name}");
            let files = now.files.iter();
            whole
                .files
                .extend(files.map(|(name, file)| (under(name), file.clone())));
            whole.uncommitted.extend(now.uncommitted.iter().map(under));
            whole.half_staged.extend(now.half_staged.iter().map(under));
        }
        whole
    }
}

pub struct Repository {
    /// The Flab repository, which can be a folder inside a bigger one.
    flab: PathBuf,
    top: PathBuf,
    /// How Git sees it, without the programs that its settings name.
    view: View,
    /// Where the Flab repository is in the bigger one, such as `flab/`, or nothing.
    prefix: String,
    index: PathBuf,
    /// Where the folders are that this is about: `tools`, or nothing for the top.
    root: &'static str,
}

/// Keeps every other Git command from changing the index, and so from making a commit.
pub struct Held(PathBuf);

impl Held {
    /// Makes the file that Git makes for this. `busy` says what to do if there is one.
    pub(crate) fn at(lock: PathBuf, busy: impl FnOnce(&Path) -> String) -> Result<Self> {
        match OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => Ok(Self(lock)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(refused(busy(&lock))),
            Err(error) => Err(at(&lock)(error)),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn refused(message: impl Into<String>) -> Error {
    Error::Conflict(message.into())
}

/// See [`Repository::last_change_of`].
#[derive(Debug)]
pub struct LastChange {
    /// The top of the Git repository, which `place` and the files are relative to.
    pub top: PathBuf,
    pub place: String,
    pub not_committed: Vec<String>,
    pub commit: Option<Commit>,
}

#[derive(Debug)]
pub struct Commit {
    pub hash: String,
    pub by: String,
    pub at: String,
    pub message: String,
    pub files: Vec<String>,
    /// There was something in this place before it.
    pub was_before: bool,
}

impl Repository {
    pub fn open(flab: &Path) -> Result<Self> {
        Self::open_for(flab, TOOLS)
    }

    /// For a folder at the top, such as `connections`, instead of the tools.
    pub fn open_at_top(flab: &Path) -> Result<Self> {
        Self::open_for(flab, "")
    }

    /// For the factories instead of the tools.
    pub fn open_factories(flab: &Path) -> Result<Self> {
        Self::open_for(flab, "factories")
    }

    /// For the products instead of the tools.
    pub fn open_products(flab: &Path) -> Result<Self> {
        Self::open_for(flab, "products")
    }

    /// The hash of the latest commit, and the folders that it has in the folder that this is about.
    pub fn in_head(&self) -> Result<Option<(String, BTreeSet<String>)>> {
        let Some(head) = self.head() else {
            return Ok(None);
        };
        let place = format!("{}{}/", self.prefix, self.root);
        let listed = self.at_top(&["ls-tree", "-d", "-z", "--name-only", &head, "--", &place])?;
        let names = parts(&listed).filter_map(|path| path.strip_prefix(&place));
        let names = names.map(str::to_owned).collect();
        Ok(Some((head, names)))
    }

    /// Those folders in it that have something that isn't committed.
    pub fn changed(&self) -> Result<BTreeSet<String>> {
        let place = format!("{}{}/", self.prefix, self.root);
        let status = self.at_top(&[
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            // Not into a repository inside this one.
            "--ignore-submodules=dirty",
            "--",
            &place,
        ])?;
        let names = parts(&status).filter_map(|entry| {
            let (_, path) = entry.split_at_checked(3)?;
            let (name, _) = path.strip_prefix(&place)?.split_once('/')?;
            Some(name.to_owned())
        });
        Ok(names.collect())
    }

    fn open_for(flab: &Path, root: &'static str) -> Result<Self> {
        if !flab.is_dir() {
            return Err(refused(format!("there is no folder {}", flab.display())));
        }
        let place = Place::of(flab).map_err(|error| refused(error.to_string()))?;
        let found = place.and_then(|place| Some((place.top()?.to_owned(), place)));
        let (top, place) = found.ok_or_else(|| {
            refused(format!(
                "your Flab repository isn't a Git repository yet, so there would be no way back. Run \
                 `git init` in {}",
                flab.display()
            ))
        })?;
        let real = fs::canonicalize(flab).map_err(at(flab))?;
        let inside = real.strip_prefix(&top).unwrap_or(Path::new(""));
        let inside = inside.to_str().ok_or_else(|| {
            let shown = flab.display();
            Error::Invalid(format!("the path of {shown} isn't text"))
        })?;
        Ok(Self {
            root,
            flab: flab.to_owned(),
            prefix: match inside {
                "" => String::new(),
                inside => format!("{inside}/"),
            },
            index: place.git_dir().join("index"),
            view: View::open(place)?,
            top,
        })
    }

    /// The Flab repository.
    pub fn flab(&self) -> &Path {
        &self.flab
    }

    /// Fails if this isn't a moment or a place for a commit.
    pub fn check(&self) -> Result<()> {
        for (file, what) in [
            ("MERGE_HEAD", "merge"),
            ("rebase-merge", "rebase"),
            ("rebase-apply", "rebase"),
            ("CHERRY_PICK_HEAD", "cherry-pick"),
            ("REVERT_HEAD", "revert"),
            ("BISECT_LOG", "bisect"),
        ] {
            if self.view.place().git_dir().join(file).exists() {
                return Err(refused(format!(
                    "your Flab repository is in the middle of a {what}. Finish it first"
                )));
            }
        }
        if self.at_top(&["symbolic-ref", "--quiet", "HEAD"]).is_err() {
            return Err(refused(
                "your Flab repository is on no branch, so a commit would belong to nothing. Switch to \
                 a branch first. `git switch -c <new name>` makes one here and keeps all. \
                 `git switch main` goes back, and leaves behind the commits that are on no branch",
            ));
        }
        let is_on = |name| {
            let value = self.at_top(&["config", "--type=bool", "--get", name]);
            value.is_ok_and(|value| line(value) == "true")
        };
        if is_on("core.sparseCheckout") {
            return Err(refused(
                "your Flab repository is a sparse checkout, and Flab can't tell which files are missing",
            ));
        }
        for who in ["GIT_AUTHOR_IDENT", "GIT_COMMITTER_IDENT"] {
            let who = self.at_top(&["-c", "user.useConfigOnly=true", "var", who]);
            if who.is_err() {
                return Err(refused(
                    "Git doesn't know who you are, and a commit needs that. Run `git config --global \
                     user.name \"Your name\"` and `git config --global user.email you@example.com`",
                ));
            }
        }
        Ok(())
    }

    /// The name and the e-mail that a commit of yours would have, if Git knows them.
    pub fn author(&self) -> Option<(String, String)> {
        let ident = self.at_top(&["var", "GIT_AUTHOR_IDENT"]).ok()?;
        let (name, rest) = ident.split_once(" <")?;
        let email = rest.split_once('>')?.0;
        Some((name.to_owned(), email.to_owned()))
    }

    /// The same, only if somebody told it to Git: no address that it makes up from the names of the
    /// user and the computer.
    pub fn configured_author(&self) -> Option<(String, String)> {
        self.at_top(&["-c", "user.useConfigOnly=true", "var", "GIT_AUTHOR_IDENT"])
            .ok()?;
        self.author()
    }

    /// Where it is pushed to and fetched from, as the settings have it.
    pub fn remotes(&self) -> Vec<String> {
        let settings = self.view.place().settings();
        let is_it = |name: &str| name.starts_with("remote.") && name.ends_with("url");
        let own = settings.iter().filter(|(name, _)| is_it(name));
        let mut all: Vec<_> = own.map(|(_, url)| url.to_owned()).collect();
        // The person's own settings can have some too.
        let listed = self.at_top(&["config", "--get-regexp", r"^remote\..*url$"]);
        let listed = listed.unwrap_or_default();
        for (_, url) in listed.lines().filter_map(|line| line.split_once(' ')) {
            if !all.iter().any(|known| known == url) {
                all.push(url.to_owned());
            }
        }
        all
    }

    /// The folder with the hooks that `git commit` would run here.
    fn hooks(&self) -> Option<PathBuf> {
        let place = self.view.place();
        if let Some(named) = place.settings().get("core.hookspath") {
            let home = named.strip_prefix("~/").zip(std::env::home_dir());
            return Some(match home {
                Some((rest, home)) => home.join(rest),
                None => self.top.join(named),
            });
        }
        // Each with where it's from, because Flab's own is among them.
        let all = [
            "config",
            "-z",
            "--show-scope",
            "--type=path",
            "--get-all",
            "core.hooksPath",
        ];
        let all = self.at_top(&all).unwrap_or_default();
        let all: Vec<_> = parts(&all).collect();
        let own = all.as_chunks::<2>().0.iter();
        let mut own = own.filter(|one| matches!(one[0], "system" | "global"));
        let own = own.next_back().map(|one| self.top.join(one[1]));
        Some(own.unwrap_or_else(|| place.common_dir().join("hooks")))
    }

    /// What `git commit` would do in this repository, and Flab doesn't.
    pub fn left_out(&self) -> Vec<&'static str> {
        let mut left_out = Vec::new();
        let hooks = self.hooks();
        let is_there = |name| {
            let about = hooks.as_ref().map(|hooks| fs::metadata(hooks.join(name)));
            about.is_some_and(|about| {
                about.is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
            })
        };
        let names = [
            "pre-commit",
            "prepare-commit-msg",
            "commit-msg",
            "post-commit",
        ];
        if names.into_iter().any(is_there) {
            left_out.push("Your repository has hooks for commits. Flab doesn’t run them.");
        }
        let settings = self.view.place().settings();
        let signs = match settings.get("commit.gpgsign") {
            Some(_) => settings.is_on("commit.gpgsign"),
            None => {
                let own = self.at_top(&["config", "--type=bool", "--get", "commit.gpgSign"]);
                own.is_ok_and(|value| line(value) == "true")
            }
        };
        if signs {
            left_out.push("Your commits are signed. The ones that Flab makes aren’t.");
        }
        left_out
    }

    /// Until what this returns is dropped, no other Git command can commit.
    pub fn hold(&self) -> Result<Held> {
        Held::at(with_ending(&self.index, ".lock"), |lock| {
            format!(
                "another Git command is working in your Flab repository. Try again. If there is none, \
                 one that crashed has left {} behind, and you can remove it",
                lock.display()
            )
        })
    }

    /// The files of a tool as they are in the folder.
    pub fn now(&self, tool: &str) -> Result<Now> {
        let root = self.flab.join(self.root);
        let folder = root.join(tool);
        for path in [&root, &folder] {
            check_no_link(path)?;
        }
        let place = self.place(tool);
        let listed = self.at_top(&[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
            "--",
            &place,
        ])?;
        let mut files = Files::new();
        for path in parts(&listed) {
            let Some(name) = path.strip_prefix(&format!("{place}/")) else {
                return Err(refused(format!(
                    "{path} is a file or a link, and not a folder"
                )));
            };
            if name.ends_with('/') {
                return Err(refused(format!(
                    "{path} is a Git repository of its own, and Flab doesn't change those"
                )));
            }
            if let Some(file) = read_file(&folder, name)? {
                files.insert(name.to_owned(), file);
            }
        }
        let mut now = Now {
            files,
            uncommitted: BTreeSet::new(),
            half_staged: BTreeSet::new(),
        };
        self.add_state(&mut now, std::slice::from_ref(&place), &format!("{place}/"))?;
        Ok(now)
    }

    /// Adds what isn't committed in these places. The names come after `start`.
    fn add_state(&self, now: &mut Now, places: &[String], start: &str) -> Result<()> {
        let mut arguments = vec![
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=dirty",
            "--",
        ];
        arguments.extend(places.iter().map(String::as_str));
        let status = self.at_top(&arguments)?;
        for entry in parts(&status) {
            let (state, path) = entry.split_at_checked(3).unwrap_or_default();
            let Some(name) = path.strip_prefix(start) else {
                continue;
            };
            now.uncommitted.insert(name.to_owned());
            let state = state.as_bytes();
            let is_plain = matches!(state, [b' ', ..] | [_, b' ', _] | [b'?', b'?', _]);
            if !is_plain || state.contains(&b'U') {
                now.half_staged.insert(name.to_owned());
            }
        }
        Ok(())
    }

    /// What is in the folder of a tool and not in Git, such as `node_modules`.
    pub fn ignored(&self, tool: &str) -> Result<Vec<String>> {
        let place = self.place(tool);
        let listed = self.at_top(&[
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "--",
            &place,
        ])?;
        let paths = parts(&listed).filter_map(|path| path.strip_prefix(&self.prefix));
        Ok(paths.map(str::to_owned).collect())
    }

    /// The files of a tool as they were after a commit. None if it wasn't there.
    pub fn then(&self, tool: &str, commit: &str) -> Result<Files> {
        let commit = self.commit(commit)?;
        let place = format!("{}/", self.place(tool));
        let listed = self.at_top(&["ls-tree", "-r", "-z", &commit, "--", &place])?;
        let mut files = Files::new();
        for entry in parts(&listed) {
            let (about, path) = entry.split_once('\t').unwrap_or_default();
            let name = path.strip_prefix(&place).unwrap_or(path).to_owned();
            let runs = match about.split(' ').next() {
                Some("100644") => false,
                Some("100755") => true,
                _ => {
                    return Err(refused(format!(
                        "{path} was a link or a repository of its own then, and Flab doesn't bring \
                         those back"
                    )));
                }
            };
            // As a checkout would write it.
            self.check_filters(&[path.to_owned()])?;
            let object = format!("{commit}:{path}");
            let bytes = self.command(&["cat-file", "--filters", &object]);
            let bytes = run(bytes, None)?;
            files.insert(name, File { bytes, runs });
        }
        Ok(files)
    }

    /// The files of a tool as they were right before a commit, which are none if it was the first.
    pub(crate) fn before(&self, tool: &str, commit: &str) -> Result<Files> {
        let commit = self.commit(commit)?;
        let parent = format!("{commit}^^{{commit}}");
        match self.at_top(&["rev-parse", "--verify", "--quiet", &parent]) {
            Ok(parent) => self.then(tool, &line(parent)),
            Err(_) => Ok(Files::new()),
        }
    }

    /// The plain files of one folder as a commit has them, byte for byte, in the order of their
    /// names. Links are left out.
    pub fn plain_files_of(
        &self,
        folder: &str,
        commit: &str,
        most: usize,
    ) -> Result<Vec<(String, Vec<u8>)>> {
        let commit = self.commit(commit)?;
        let place = format!("{}/", self.place(folder));
        let listed = self.at_top(&["ls-tree", "-z", &commit, "--", &place])?;
        let (names, objects): (Vec<_>, Vec<_>) = parts(&listed)
            .filter_map(|entry| {
                let (about, path) = entry.split_once('\t')?;
                let mut about = about.split(' ');
                let (mode, object) = (about.next()?, about.nth(1)?);
                let name = path.strip_prefix(&place)?;
                matches!(mode, "100644" | "100755").then(|| (name.to_owned(), object))
            })
            .take(most)
            .unzip();
        if names.is_empty() {
            return Ok(Vec::new());
        }
        // One process for all of them.
        let mut asked = objects.join("\n");
        asked.push('\n');
        let bytes = self.command(&["cat-file", "--batch"]);
        let answer = run(bytes, Some(asked.as_bytes()))?;
        let mut rest = answer.as_slice();
        let broken = || Error::Failed("Git didn't answer as expected".to_owned());
        let mut files = Vec::with_capacity(names.len());
        for name in names {
            let end = rest
                .iter()
                .position(|&byte| byte == b'\n')
                .ok_or_else(broken)?;
            let size = String::from_utf8_lossy(&rest[..end]);
            let size = size.rsplit(' ').next().and_then(|size| size.parse().ok());
            let size: usize = size.ok_or_else(broken)?;
            let content = rest.get(end + 1..end + 1 + size).ok_or_else(broken)?;
            files.push((name, content.to_vec()));
            rest = rest.get(end + 2 + size..).ok_or_else(broken)?;
        }
        Ok(files)
    }

    /// A file in the folder of one tool or factory as the latest commit has it, as a checkout would
    /// write it. Nothing if that commit doesn't have it.
    pub fn committed(&self, tool: &str, file: &str) -> Result<Option<Vec<u8>>> {
        let Some(head) = self.head() else {
            return Ok(None);
        };
        let path = self.path_of(tool, file);
        let listed = self.at_top(&["ls-tree", "-z", &head, "--", &path])?;
        if parts(&listed).next().is_none() {
            return Ok(None);
        }
        let object = format!("{head}:{path}");
        self.check_filters(&[path])?;
        let bytes = self.command(&["cat-file", "--filters", &object]);
        run(bytes, None).map(Some)
    }

    /// Fails if only the settings of the repository name the program that Git sends one of these
    /// files through. Flab starts none that is named there, so it would take one content for another.
    fn check_filters(&self, paths: &[String]) -> Result<()> {
        if let Some(path) = self.view.unfiltered(paths)?.first() {
            return Err(refused(format!(
                "Git sends {path} through a program that only the settings of your Flab repository \
                 name, and Flab starts none that is named there. If you trust the program, name it in \
                 your own settings, with `git config --global`"
            )));
        }
        Ok(())
    }

    fn commit(&self, commit: &str) -> Result<String> {
        let is_hash = commit.len() >= 7 && commit.bytes().all(|b| b.is_ascii_hexdigit());
        let known = is_hash
            .then(|| {
                let name = format!("{commit}^{{commit}}");
                self.at_top(&["rev-parse", "--verify", "--quiet", &name])
                    .ok()
            })
            .flatten();
        known
            .map(line)
            .ok_or_else(|| Error::NotFound(format!("there is no commit {commit:?}")))
    }

    fn head(&self) -> Option<String> {
        let head = self.at_top(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"]);
        head.ok().map(line)
    }

    /// The commits that changed a tool, the newest first.
    pub fn changes(&self, tool: &str) -> Result<Vec<Change>> {
        if self.head().is_none() {
            return Ok(Vec::new());
        }
        let place = self.place(tool);
        let log = self.at_top(&[
            "-c",
            "log.follow=false",
            "log",
            "-z",
            "--no-show-signature",
            MOST_CHANGES,
            "--format=%H%x1f%an%x1f%aI%x1f%s",
            "--",
            &place,
        ])?;
        let mut changes: Vec<_> = parts(&log)
            .filter_map(|entry| {
                let mut fields = entry.trim_start_matches('\n').splitn(4, '\x1f');
                let mut next = || fields.next().map(str::to_owned);
                Some(Change {
                    commit: next()?,
                    by: next()?,
                    at: next()?,
                    message: next()?,
                    there: false,
                })
            })
            .collect();
        let asked: String = changes
            .iter()
            .map(|change| format!("{}:{place}\n", change.commit))
            .collect();
        let kinds = self.command(&["cat-file", "--batch-check=%(objecttype)"]);
        let kinds = text(run(kinds, Some(asked.as_bytes()))?);
        for (change, kind) in changes.iter_mut().zip(kinds.lines()) {
            // A folder of a tool, or one file.
            change.there = matches!(kind, "tree" | "blob");
        }
        Ok(changes)
    }

    /// The last commit that changed a folder or a file of the Flab repository, and what in there
    /// isn't committed. `path` is from the Flab repository, such as `tools/notes`.
    pub fn last_change_of(&self, path: &str) -> Result<LastChange> {
        let place = format!("{}{path}", self.prefix);
        let status = self.at_top(&[
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=all",
            "--ignore-submodules=dirty",
            "--",
            &place,
        ])?;
        let not_committed = parts(&status)
            .filter_map(|entry| Some(entry.split_at_checked(3)?.1.to_owned()))
            .collect();
        let mut about = LastChange {
            top: self.top.clone(),
            place,
            not_committed,
            commit: None,
        };
        if self.head().is_none() {
            return Ok(about);
        }
        let log = self.at_top(&[
            "log",
            "-z",
            "-1",
            "--no-show-signature",
            "--no-renames",
            "--diff-merges=first-parent",
            "--name-only",
            "--format=%H%x1f%an%x1f%aI%x1f%s%x1f",
            "--",
            &about.place,
        ])?;
        let mut fields = log.splitn(5, '\x1f');
        let (Some(hash), Some(by), Some(at), Some(message), Some(files)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Ok(about);
        };
        let hash = hash.trim_matches(['\0', '\n']).to_owned();
        let files = parts(files).map(|file| file.trim_start_matches('\n'));
        // What there was before it. Nothing if this commit added it, so there is no way back.
        let earlier = format!("{hash}^");
        let listed = self.at_top(&["ls-tree", "-z", &earlier, "--", &about.place]);
        about.commit = Some(Commit {
            files: files
                .filter(|file| !file.is_empty())
                .map(str::to_owned)
                .collect(),
            was_before: listed.is_ok_and(|listed| parts(&listed).next().is_some()),
            by: by.to_owned(),
            at: at.to_owned(),
            message: message.to_owned(),
            hash,
        });
        Ok(about)
    }

    /// The tools that a commit removed and that aren't there now, by name.
    pub fn removed(&self) -> Result<BTreeSet<String>> {
        if self.head().is_none() {
            return Ok(BTreeSet::new());
        }
        let place = format!("{}{TOOLS}/", self.prefix);
        let log = self.at_top(&[
            "log",
            "-z",
            "--no-show-signature",
            "--no-renames",
            "--diff-filter=D",
            "--name-only",
            "--format=",
            "--",
            &place,
        ])?;
        let names = parts(&log).filter_map(|path| {
            let name = path.trim_start_matches('\n').strip_prefix(&place)?;
            name.strip_suffix("/extension.yaml")
        });
        let file = |name: &str| self.flab.join(TOOLS).join(name).join("extension.yaml");
        let gone = names.filter(|name| !name.contains('/') && !file(name).exists());
        Ok(gone.map(str::to_owned).collect())
    }

    /// Fails if these files can't be changed so that there is a way back.
    pub fn check_edits(&self, tool: &str, now: &Now, edits: &Edits) -> Result<()> {
        let mut new = Vec::new();
        for (name, file) in edits {
            if !is_inside(name) {
                return Err(Error::Invalid(format!("{name:?} isn't a path in a tool")));
            }
            let path = self.path_of(tool, name);
            if now.half_staged.contains(name) {
                return Err(refused(format!(
                    "{path} is staged, and different from the file in the folder. One of the two \
                     would get lost, so commit it first, or drop the staged one with \
                     `git restore --staged`, which keeps the file in the folder"
                )));
            }
            if file.is_some() {
                new.push(path);
            }
        }
        if new.is_empty() {
            return Ok(());
        }
        self.check_filters(&new)?;
        let asked = new.join("\0");
        let mut ignored = self.command(&["check-ignore", "--verbose", "-z", "--stdin"]);
        // This command takes paths as they are, and refuses to be told so.
        ignored.env_remove("GIT_LITERAL_PATHSPECS");
        let answer = ask(ignored, Some(asked.as_bytes()))?;
        // 1 means that there are none.
        let ignored = match answer.code {
            Some(1) => String::new(),
            _ => text(answer.good()?),
        };
        let mut fields = ignored.split('\0');
        if let (Some(file), Some(line), Some(rule), Some(path)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        {
            return Err(refused(format!(
                "Git ignores {path}, so there would be no way back. The reason is `{rule}` in \
                 {file}, line {line}"
            )));
        }
        Ok(())
    }

    /// Commits what these files are now, if they aren't committed yet, and then the edits. Returns
    /// the last commit.
    pub fn change(
        &self,
        _held: &Held,
        tool: &str,
        now: &Now,
        edits: &Edits,
        [keep, message]: [&str; 2],
    ) -> Result<String> {
        self.view.check_for_writing("HEAD")?;
        let folder = self.flab.join(self.root).join(tool);
        let git_dir = self.index.parent().expect("it is a file in a folder");
        let scratch = tempfile::Builder::new().prefix("flab-").tempdir_in(git_dir);
        let scratch = scratch.map_err(at(git_dir))?;
        let head = self.head();

        let own = scratch.path().join("commit");
        let start = head.as_deref().unwrap_or("--empty");
        self.with_index(&own, &["read-tree", start], None)?;
        let mut last = head.clone();
        let mut commit = |entries: &str, message: &str| -> Result<()> {
            self.with_index(&own, &["update-index", "-z", "--index-info"], Some(entries))?;
            let tree = line(self.with_index(&own, &["write-tree"], None)?);
            let mut arguments = vec!["commit-tree", "--no-gpg-sign", &tree];
            if let Some(parent) = &last {
                let before = self.at_top(&["rev-parse", &format!("{parent}^{{tree}}")])?;
                if line(before) == tree {
                    return Ok(());
                }
                arguments.extend(["-p", parent]);
            }
            let made = run(self.command(&arguments), Some(message.as_bytes()))?;
            last = Some(line(text(made)));
            Ok(())
        };
        let kept: Edits = edits
            .keys()
            .filter(|name| now.uncommitted.contains(*name))
            .map(|name| (name.clone(), now.files.get(name).cloned()))
            .collect();
        if !kept.is_empty() {
            commit(&self.entries(tool, &kept)?, keep)?;
        }
        let entries = self.entries(tool, edits)?;
        commit(&entries, message)?;
        let last = last.ok_or_else(|| Error::Failed("there is nothing to commit".to_owned()))?;

        // The person's own, with everything that they staged.
        let theirs = scratch.path().join("index");
        if self.index.exists() {
            fs::copy(&self.index, &theirs).map_err(at(&self.index))?;
        }
        self.with_index(
            &theirs,
            &["update-index", "-z", "--index-info"],
            Some(&entries),
        )?;

        self.view.check_for_writing("HEAD")?;
        let done = write_files(&folder, edits).and_then(|()| {
            let old = head.as_deref().unwrap_or(NOTHING);
            self.at_top(&["update-ref", "-m", REASON, "HEAD", &last, old])
        });
        if let Err(error) = done {
            let before = edits.keys().map(|name| {
                let file = now.files.get(name).cloned();
                (name.clone(), file)
            });
            write_files(&folder, &before.collect())?;
            return Err(error);
        }
        fs::rename(&theirs, &self.index).map_err(at(&self.index))?;
        self.view.place().still()?;
        Ok(last)
    }

    /// Stores the files, and returns the lines that put them into an index.
    fn entries(&self, tool: &str, edits: &Edits) -> Result<String> {
        let stored = edits.iter().filter(|(_, file)| file.is_some());
        let stored: Vec<_> = stored.map(|(name, _)| self.path_of(tool, name)).collect();
        self.check_filters(&stored)?;
        self.view.prepare_filters(&stored)?;
        let mut entries = String::new();
        for (name, file) in edits {
            let path = self.path_of(tool, name);
            match file {
                Some(File { bytes, runs }) => {
                    let at = format!("--path={path}");
                    let store = self.command(&["hash-object", "-w", "--stdin", &at]);
                    let hash = line(text(run(store, Some(bytes))?));
                    let mode = if *runs { "100755" } else { "100644" };
                    entries += &format!("{mode} {hash}\t{path}\0");
                }
                None => entries += &format!("0 {NOTHING}\t{path}\0"),
            }
        }
        Ok(entries)
    }

    /// The path of a tool from the top of the repository.
    fn place(&self, tool: &str) -> String {
        match self.root {
            "" => format!("{}{tool}", self.prefix),
            root => format!("{}{root}/{tool}", self.prefix),
        }
    }

    /// The path of a file from the top of the repository. With no tool, the file is at the top of the
    /// Flab repository.
    fn path_of(&self, tool: &str, name: &str) -> String {
        match (self.root, tool) {
            ("", "") => format!("{}{name}", self.prefix),
            _ => format!("{}/{name}", self.place(tool)),
        }
    }

    /// Some files from the top of the Flab repository as they are in the folder, also if Git doesn't
    /// have them. Only for a repository that was opened at its top.
    pub fn now_of(&self, names: &[&str]) -> Result<Now> {
        let mut now = Now {
            files: Files::new(),
            uncommitted: BTreeSet::new(),
            half_staged: BTreeSet::new(),
        };
        let places: Vec<_> = names.iter().map(|name| self.path_of("", name)).collect();
        for name in names {
            if let Some(file) = read_file(&self.flab, name)? {
                now.files.insert((*name).to_owned(), file);
            }
        }
        self.add_state(&mut now, &places, &self.prefix)?;
        Ok(now)
    }

    pub(crate) fn at_top(&self, arguments: &[&str]) -> Result<String> {
        run(self.command(arguments), None).map(text)
    }

    fn with_index(&self, index: &Path, arguments: &[&str], input: Option<&str>) -> Result<String> {
        let mut command = self.command(arguments);
        let input = input.map(str::as_bytes);
        command.env("GIT_INDEX_FILE", index);
        run(command, input).map(text)
    }

    fn command(&self, arguments: &[&str]) -> Command {
        let mut command = self.view.git();
        command.args(arguments).env("GIT_LITERAL_PATHSPECS", "1");
        // A commit has the name of the person, and the log of a branch has Flab's.
        if arguments.contains(&"commit-tree") || arguments.contains(&"var") {
            in_the_persons_name(&mut command);
        }
        command
    }
}

/// Makes a repository of the files in a folder, with one commit in the name of Flab.
pub fn begin(folder: &Path) -> Result<()> {
    init(folder)?;
    let config = folder.join(".git/config");
    for (name, value) in [
        ("user.name", "Flab"),
        ("user.email", "flab@localhost"),
        ("commit.gpgSign", "false"),
        ("core.autocrlf", "false"),
    ] {
        let mut set = outside(folder);
        set.args(["config", "--file"]).arg(&config);
        set.args([name, value]);
        run(set, None)?;
    }
    for arguments in [
        // Whatever the person's own settings leave out belongs to it too.
        ["add", "--all", "--force"].as_slice(),
        &["commit", "--quiet", "--no-gpg-sign", "--message=Start"],
    ] {
        let mut command = in_a_new(folder);
        command.args(arguments);
        run(command, None)?;
    }
    Ok(())
}

fn init(folder: &Path) -> Result<()> {
    let mut init = in_a_new(folder);
    init.args(["init", "--quiet", "--initial-branch=main", "--template="]);
    run(init, None).map(drop)
}

/// Makes a repository of the files in a folder that is given away, with one commit by this author,
/// and returns its hash. Nothing of this computer's settings of Git goes into it: no signature, no
/// attributes, no time zone and no other name.
pub(crate) fn begin_shared(
    folder: &Path,
    name: &str,
    email: &str,
    message: &str,
) -> Result<String> {
    let date = format!("{} +0000", jiff::Timestamp::now().as_second());
    let git = |arguments: &[&str]| {
        let mut command = in_a_new(folder);
        command.env_clear();
        if let Some(path) = std::env::var_os("PATH") {
            command.env("PATH", path);
        }
        command
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", name)
            .env("GIT_AUTHOR_EMAIL", email)
            .env("GIT_COMMITTER_NAME", name)
            .env("GIT_COMMITTER_EMAIL", email)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date);
        for setting in [
            "core.hooksPath=/dev/null",
            "core.fsmonitor=false",
            "core.attributesFile=/dev/null",
            "core.excludesFile=/dev/null",
            "core.autocrlf=false",
            "commit.gpgSign=false",
        ] {
            command.args(["-c", setting]);
        }
        command.args(arguments);
        run(command, None).map(|printed| line(text(printed)))
    };
    git(&["init", "--quiet", "--initial-branch=main", "--template="])?;
    git(&["add", "--all", "--force"])?;
    let message = format!("--message={message}");
    git(&["commit", "--quiet", "--no-verify", &message])?;
    git(&["rev-parse", "HEAD"])
}

/// Runs a git command that has to succeed, and gives back what it printed.
fn run(command: Command, input: Option<&[u8]>) -> Result<Vec<u8>> {
    Ok(ask(command, input)?.good()?)
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

/// Without the end of the line. A path can end with a space.
fn line(mut text: String) -> String {
    if text.ends_with('\n') {
        text.pop();
    }
    text
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split('\0').filter(|part| !part.is_empty())
}

pub(crate) fn with_ending(path: &Path, ending: &str) -> PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(ending);
    path.into()
}

/// A path that stays in the folder of its tool, and out of Git's own.
pub fn is_inside(name: &str) -> bool {
    let is_part = |part: &str| {
        !matches!(part, "" | "." | "..")
            && !part.eq_ignore_ascii_case(".git")
            && !part.contains('\0')
    };
    name.split('/').all(is_part)
}

fn check_no_link(path: &Path) -> Result<()> {
    if path.is_symlink() {
        return Err(refused(format!(
            "{} is a link, and Flab only changes files that are really in your Flab repository",
            path.display()
        )));
    }
    Ok(())
}

/// Every folder on the way to a file, from the folder of its tool.
fn folders(folder: &Path, name: &str) -> impl Iterator<Item = PathBuf> {
    let ends = name.match_indices('/').map(|(end, _)| end);
    let inside: Vec<_> = ends.map(|end| folder.join(&name[..end])).collect();
    inside.into_iter()
}

fn read_file(folder: &Path, name: &str) -> Result<Option<File>> {
    for path in folders(folder, name) {
        check_no_link(&path)?;
    }
    let path = folder.join(name);
    check_no_link(&path)?;
    match fs::metadata(&path) {
        // A folder has the place of a file that was removed.
        Ok(about) if about.is_dir() => Ok(None),
        Ok(about) => Ok(Some(File {
            bytes: fs::read(&path).map_err(at(&path))?,
            runs: about.permissions().mode() & 0o100 != 0,
        })),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(at(&path)(error)),
    }
}

/// Removes first, so that a file can take the place of a folder.
fn write_files(folder: &Path, edits: &Edits) -> Result<()> {
    for (name, _) in edits.iter().filter(|(_, file)| file.is_none()) {
        for path in folders(folder, name) {
            check_no_link(&path)?;
        }
        let path = folder.join(name);
        match fs::remove_file(&path) {
            Err(error)
                if !matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Err(at(&path)(error));
            }
            _ => {}
        }
        // Only the empty ones go.
        let mut around: Vec<_> = folders(folder, name).collect();
        around.insert(0, folder.to_owned());
        for path in around.iter().rev() {
            if fs::remove_dir(path).is_err() {
                break;
            }
        }
    }
    for (name, file) in edits {
        let Some(File { bytes, runs }) = file else {
            continue;
        };
        fs::create_dir_all(folder).map_err(at(folder))?;
        for path in folders(folder, name) {
            check_no_link(&path)?;
            if !path.is_dir() {
                fs::create_dir(&path).map_err(at(&path))?;
            }
        }
        let path = folder.join(name);
        let place = path.parent().expect("it is in a folder");
        let mode = if *runs { 0o777 } else { 0o666 };
        let new = tempfile::Builder::new()
            .prefix(".flab-")
            .permissions(Permissions::from_mode(mode))
            .tempfile_in(place);
        let mut new = new.map_err(at(place))?;
        new.write_all(bytes).map_err(at(&path))?;
        new.persist(&path).map_err(|error| at(&path)(error.error))?;
    }
    Ok(())
}
