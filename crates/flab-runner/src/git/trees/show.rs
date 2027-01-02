//! What is different between two trees that were kept.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::Path;

use tokio::process::Command;

use super::{LARGEST, LINKED, Store, WORK, lends, list_of};
use crate::git::{folder::Folder, start};
use crate::{Result, at};

/// A path that isn't the same in two trees.
pub(crate) struct Difference {
    pub path: Vec<u8>,
    /// Git's letter for how: `A`, `D`, `M` or `T`.
    pub letter: char,
    /// The contents on both sides, as far as there are any.
    contents: Vec<String>,
    /// The one of the second tree, if it is a file or a link there.
    pub new: Option<String>,
}

/// What `git diff` says of two trees, without some paths.
pub(crate) struct Shown {
    /// The lines that are new and gone in each file. None for a binary one.
    pub lines: HashMap<Vec<u8>, Option<(u64, u64)>>,
    pub patch: String,
    /// There is more than that.
    pub cut: bool,
}

impl Store {
    /// The paths that differ between two trees. Needs no content.
    pub(crate) async fn differing(
        &self,
        borrowed: Option<&Path>,
        from: &str,
        to: &str,
    ) -> Result<Vec<Difference>> {
        self.check()?;
        let mut command = self.git(borrowed);
        command.args(["diff-tree", "-r", "-z", "--no-renames", "--no-abbrev"]);
        command.args(["--end-of-options", from, to]);
        let printed = start::printed(command).await?;
        let mut parts = printed.split(|byte| *byte == 0);
        let mut all = Vec::new();
        while let (Some(about), Some(path)) = (parts.next(), parts.next()) {
            // `:<mode> <mode> <hash> <hash> <letter>`
            let about = String::from_utf8_lossy(about);
            let words: Vec<_> = about.trim_start_matches(':').split(' ').collect();
            let &[old_mode, new_mode, old, new, letter] = words.as_slice() else {
                continue;
            };
            let there = |mode: &str, hash: &str| {
                (!matches!(mode, "000000" | LINKED)).then(|| hash.to_owned())
            };
            let new = there(new_mode, new);
            all.push(Difference {
                path: path.to_vec(),
                letter: letter.chars().next().unwrap_or('M'),
                contents: there(old_mode, old)
                    .into_iter()
                    .chain(new.clone())
                    .collect(),
                new,
            });
        }
        Ok(all)
    }

    /// The paths of which a content isn't anywhere any more.
    pub(crate) async fn gone(
        &self,
        borrowed: Option<&Path>,
        differing: &[Difference],
    ) -> Result<BTreeSet<Vec<u8>>> {
        let hashes: BTreeSet<&str> = differing
            .iter()
            .flat_map(|one| one.contents.iter().map(String::as_str))
            .collect();
        let there = self.sizes(borrowed, hashes).await?;
        let gone = differing
            .iter()
            .filter(|one| one.contents.iter().any(|hash| !there.contains_key(hash)));
        Ok(gone.map(|one| one.path.clone()).collect())
    }

    /// The bytes of one content, as they are. None if it isn't there or is larger than a file of a
    /// tree can be, which one that the commit has can be.
    pub(crate) async fn content(
        &self,
        borrowed: Option<&Path>,
        hash: &str,
    ) -> Result<Option<Vec<u8>>> {
        self.check()?;
        let size = self.sizes(borrowed, [hash]).await?.get(hash).copied();
        if size.is_none_or(|size| size > LARGEST) {
            return Ok(None);
        }
        let mut command = self.git(borrowed);
        command.args(["cat-file", "blob", hash]);
        Ok(Some(start::printed(command).await?))
    }

    /// The change between two trees as `git diff` shows it, without the paths in `except`. If the
    /// patch is longer than `most`, it has the files that fit.
    pub(crate) async fn show(
        &self,
        borrowed: Option<&Path>,
        from: &str,
        to: &str,
        except: &BTreeSet<Vec<u8>>,
        most: usize,
    ) -> Result<Shown> {
        self.check()?;
        let work = Folder::new_in(&self.path, WORK)?;
        // Without it, Git takes none of this for a repository.
        let objects = work.path().join("objects");
        fs::create_dir(&objects).map_err(at(&objects))?;
        let (mut from, mut to) = (from.to_owned(), to.to_owned());
        if !except.is_empty() {
            for tree in [&mut from, &mut to] {
                *tree = self.without(borrowed, work.path(), tree, except).await?;
            }
        }
        let diff = |args: &[&str]| {
            let mut command = self.reading(borrowed, work.path());
            command.args(["diff-tree", "-r", "--no-renames", "--no-ext-diff"]);
            command.args(["--no-textconv", "--no-color", "--submodule=short"]);
            command.args(args);
            command
        };
        let mut numbers = diff(&["-z", "--numstat"]);
        numbers.args(["--end-of-options", &from, &to]);
        let printed = start::printed(numbers).await?;
        let lines = printed.split(|byte| *byte == 0).filter_map(|entry| {
            let mut parts = entry.splitn(3, |byte| *byte == b'\t');
            let mut number = || str::from_utf8(parts.next()?).ok()?.parse().ok();
            let (added, removed): (Option<u64>, Option<u64>) = (number(), number());
            Some((parts.next()?.to_vec(), added.zip(removed)))
        });
        let lines = lines.collect();

        // Into a file, because it can be much longer than what is read of it.
        let path = work.path().join("patch");
        let mut command = diff(&["-p", "--src-prefix=a/", "--dst-prefix=b/"]);
        command.arg("--output").arg(&path);
        command.args(["--end-of-options", &from, &to]);
        start::printed(command).await?;
        let mut patch = Vec::new();
        let file = fs::File::open(&path).map_err(at(&path))?;
        let read = file.take(most as u64 + 1).read_to_end(&mut patch);
        read.map_err(at(&path))?;
        let cut = patch.len() > most;
        if cut {
            let next = b"\ndiff --git ";
            patch.truncate(most);
            let last = patch.windows(next.len()).rposition(|window| window == next);
            patch.truncate(last.map_or(0, |end| end + 1));
        }
        Ok(Shown {
            lines,
            patch: String::from_utf8_lossy(&patch).into_owned(),
            cut,
        })
    }

    /// Git that reads the objects of the trees, and writes its own into `work`.
    fn reading(&self, borrowed: Option<&Path>, work: &Path) -> Command {
        let mut command = self.git(None);
        let own = self.path.join("objects");
        let from: Vec<_> = [Some(own.as_path()), borrowed]
            .into_iter()
            .flatten()
            .collect();
        lends(&mut command, &from);
        command.env("GIT_OBJECT_DIRECTORY", work.join("objects"));
        command
    }

    /// The tree without these paths. They aren't named in a command, because there can be more of
    /// them than fit.
    async fn without(
        &self,
        borrowed: Option<&Path>,
        work: &Path,
        tree: &str,
        except: &BTreeSet<Vec<u8>>,
    ) -> Result<String> {
        let on_index = |args: &[&str]| {
            let mut command = self.reading(borrowed, work);
            command.env("GIT_INDEX_FILE", work.join("index")).args(args);
            command
        };
        start::printed(on_index(&["read-tree", "--end-of-options", tree])).await?;
        // The mode 0 takes one away.
        let lines = except.iter().map(|path| {
            let about = format!("0 {}\t", "0".repeat(tree.len()));
            [about.as_bytes(), path].concat()
        });
        let lines: Vec<_> = lines.collect();
        let lines = list_of(lines.iter().map(Vec::as_slice));
        self.fed(on_index(&["update-index", "-z", "--index-info"]), lines)
            .await?;
        let written = start::output(on_index(&["write-tree", "--missing-ok"])).await?;
        Ok(written.trim().to_owned())
    }
}
