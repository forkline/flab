//! Whether the files that a note is about changed since somebody said that it is right. Flab fetches
//! nothing and never says that a note is wrong. See
//! `docs/decisions/0106-notes-of-a-product.md#possibly-outdated`.

use std::collections::HashMap;

use flab_factory::{Product, ProductNote, about_in, matches_path};
use flab_runner::git::elsewhere;
use jiff::Timestamp;
use serde::Serialize;

use crate::definitions::Settings;
use crate::repository::Repository;

/// What is known of a note in the checkouts here.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Standing {
    /// When the oldest commit that it was confirmed at was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Timestamp>,
    /// The files that it is about that changed since.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<ChangedFile>,
    /// The entries of `about` that match no file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unmatched: Vec<String>,
    /// Why Flab can't tell whether files changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsure: Option<String>,
}

impl Standing {
    /// Nothing if Flab can't tell.
    pub fn count(&self) -> Option<usize> {
        self.confirmed.map(|_| self.changed.len())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChangedFile {
    pub repository: String,
    pub path: String,
    /// Its name now, if it was renamed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
}

/// A path before and after. Only a renamed file has two.
type Change = (String, Option<String>);

struct Checkout {
    git: Repository,
    /// The default branch of the remote, as the checkout last saw it. Without a remote, `HEAD`.
    branch: String,
    /// Those of the branch.
    files: Option<Vec<String>>,
    since: HashMap<String, Option<(Timestamp, Vec<Change>)>>,
}

/// The checkouts of this computer, looked at once for many notes.
pub(crate) struct Checkouts<'a> {
    settings: &'a Settings,
    seen: HashMap<String, Option<Checkout>>,
}

/// The remote of the checkout that is at this address, or `origin`. Asks nobody.
fn remote_of(git: &Repository, address: &str) -> Option<String> {
    let names = git.at_top(&["remote"]).ok()?;
    let is_it = |name: &&str| {
        let url = git.at_top(&["remote", "get-url", "--end-of-options", name]);
        let actual = url.ok().and_then(|url| elsewhere::address_of(url.trim()));
        actual.is_some_and(|actual| actual.eq_ignore_ascii_case(address))
    };
    let found = names.lines().find(is_it);
    let found = found.or_else(|| names.lines().find(|name| *name == "origin"));
    found.map(str::to_owned)
}

fn exists(git: &Repository, commit: &str) -> bool {
    let commit = format!("{commit}^{{commit}}");
    let found = git.at_top(&[
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        &commit,
    ]);
    found.is_ok()
}

fn open(settings: &Settings, address: &str) -> Option<Checkout> {
    let git = Repository::open_at_top(settings.folder_of(address)?).ok()?;
    let branch = remote_of(&git, address).and_then(|remote| {
        let names = ["HEAD", "main", "master"];
        let names = names.map(|name| format!("refs/remotes/{remote}/{name}"));
        names.into_iter().find(|name| exists(&git, name))
    });
    Some(Checkout {
        git,
        branch: branch.unwrap_or_else(|| "HEAD".to_owned()),
        files: None,
        since: HashMap::new(),
    })
}

impl Checkout {
    fn files(&mut self) -> &[String] {
        let (git, branch) = (&self.git, &self.branch);
        self.files.get_or_insert_with(|| {
            let listed = ["ls-tree", "-r", "-z", "--name-only", "--full-tree", branch];
            let listed = git.at_top(&listed).unwrap_or_default();
            listed.split_terminator('\0').map(str::to_owned).collect()
        })
    }

    /// When `commit` was made, and what the branch has changed since it left it. Nothing if the
    /// commit isn't here.
    fn since(&mut self, commit: &str) -> Option<&(Timestamp, Vec<Change>)> {
        let (git, branch) = (&self.git, &self.branch);
        let found = self.since.entry(commit.to_owned()).or_insert_with(|| {
            let made = git.at_top(&[
                "log",
                "-1",
                "--format=%cI",
                "--end-of-options",
                commit,
                "--",
            ]);
            let made = made.ok()?.trim().parse().ok()?;
            let range = format!("{commit}...{branch}");
            let listed = git.at_top(&[
                "diff",
                "--name-status",
                "-z",
                "-M",
                "--ignore-submodules=dirty",
                "--no-ext-diff",
                "--no-textconv",
                "--end-of-options",
                &range,
                "--",
            ]);
            let listed = listed.ok()?;
            let mut parts = listed.split_terminator('\0');
            let mut changes = Vec::new();
            while let (Some(letter), Some(path)) = (parts.next(), parts.next()) {
                let now = match letter.starts_with(['R', 'C']) {
                    true => parts.next(),
                    false => None,
                };
                changes.push((path.to_owned(), now.map(str::to_owned)));
            }
            Some((made, changes))
        });
        found.as_ref()
    }

    /// The newest commit of the checkout that is also on the branch, so that colleagues have it.
    fn newest_shared(&self) -> Option<String> {
        let found = self.git.at_top(&["merge-base", "HEAD", &self.branch]);
        found.ok().map(|commit| commit.trim().to_owned())
    }
}

impl<'a> Checkouts<'a> {
    pub fn new(settings: &'a Settings) -> Self {
        let seen = HashMap::new();
        Self { settings, seen }
    }

    fn checkout(&mut self, address: &str) -> Option<&mut Checkout> {
        let settings = self.settings;
        let found = self.seen.entry(address.to_owned());
        found.or_insert_with(|| open(settings, address)).as_mut()
    }

    /// What `confirmed` of a note of this product gets when a person says that it is right now.
    pub fn commits_now(&mut self, product: &Product) -> Vec<(String, String)> {
        let all = product.repositories.iter();
        all.filter_map(|address| {
            let commit = self.checkout(address)?.newest_shared()?;
            Some((address.clone(), commit))
        })
        .collect()
    }

    pub fn standing(&mut self, product: &Product, note: &ProductNote) -> Standing {
        let mut standing = Standing::default();
        if note.about.is_empty() {
            standing.unsure = Some("It names no file that it is about.".to_owned());
            return standing;
        }
        let repositories = &product.repositories;
        // Each entry, and whether a repository that could be looked at has a file for it.
        let mut entries: Vec<_> = note.about.iter().map(|one| (one, false, false)).collect();
        let mut here = false;
        let mut missing = false;
        for address in repositories {
            let Some(checkout) = self.checkout(address) else {
                continue;
            };
            here = true;
            let patterns: Vec<_> = note
                .about
                .iter()
                .map(|entry| about_in(entry, repositories, address))
                .collect();
            let files = checkout.files();
            for ((_, looked, found), pattern) in entries.iter_mut().zip(&patterns) {
                if let Some(pattern) = pattern {
                    *looked = true;
                    *found |= files.iter().any(|file| matches_path(pattern, file));
                }
            }
            let confirmed = note.confirmed.iter().find(|(one, _)| one == address);
            let Some((_, commit)) = confirmed else {
                continue;
            };
            let Some((made, changes)) = checkout.since(commit) else {
                missing = true;
                continue;
            };
            let made = *made;
            standing.confirmed = Some(standing.confirmed.map_or(made, |was| was.min(made)));
            let is_about = |path: &str| {
                let mut all = patterns.iter().flatten();
                all.any(|pattern| matches_path(pattern, path))
            };
            let about = changes
                .iter()
                .filter(|(was, now)| is_about(was) || now.as_deref().is_some_and(is_about));
            standing.changed.extend(about.map(|(was, now)| ChangedFile {
                repository: address.to_string(),
                path: was.clone(),
                now: now.clone(),
            }));
        }
        let changed = &mut standing.changed;
        changed.sort_by(|a, b| (&a.repository, &a.path).cmp(&(&b.repository, &b.path)));
        let unmatched = entries
            .into_iter()
            .filter(|(_, looked, found)| *looked && !found);
        standing.unmatched = unmatched.map(|(entry, _, _)| entry.clone()).collect();
        if standing.confirmed.is_none() {
            let why = if !here {
                "No repository of the product is on this computer."
            } else if missing {
                "The commit that it was confirmed at isn’t in your checkout."
            } else {
                "Nobody has confirmed it yet."
            };
            standing.unsure = Some(why.to_owned());
        }
        standing
    }
}
