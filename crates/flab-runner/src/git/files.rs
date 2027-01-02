//! The files of a folder that somebody could mean by a few letters. See
//! `docs/decisions/0057-the-field-is-flabs.md#commands-and-files`.
//!
//! Only names come out of here, and none of a file outside the folder. In a repository they are
//! those that Git knows or would take, asked for anew each time: nothing is kept that could be old.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;

use flab_factory::is_unseen;
use serde::Serialize;

use super::{Place, View, apart, printed};
use crate::{Result, at};

/// As many as one answer has.
const MOST_FOUND: usize = 50;
/// Of the names that fit, so many are looked for on the disk. The others were all deleted.
const MOST_LOOKS: usize = 5_000;
/// Files and folders that are read in a folder without Git.
const MOST_WALKED: usize = 100_000;

/// The files that fit, the best one first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Found {
    /// Their paths from the folder.
    pub files: Vec<String>,
    /// Others fit too.
    pub more: bool,
}

/// Finds files of this folder by letters of their name or path. First come those whose name begins
/// with the letters.
pub async fn find(folder: &Path, text: &str) -> Result<Found> {
    let real = folder.canonicalize().map_err(at(folder))?;
    let view = {
        let real = real.clone();
        apart(move || Place::of(&real)?.map(View::open).transpose()).await?
    };
    let listed = match view {
        Some(view) => {
            let mut command = view.git_in(&real);
            command.args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ]);
            Some(printed(command).await?)
        }
        None => None,
    };
    let text = text.to_lowercase();
    apart(move || {
        let paths = match listed {
            Some(listed) => listed
                .split(|&byte| byte == 0)
                .filter_map(|path| str::from_utf8(path).ok().map(str::to_owned))
                .collect(),
            None => walk(&real),
        };
        Ok(best(&real, paths, &text))
    })
    .await
}

/// The files of a folder that isn't in a repository, without following a link. Those further up come
/// first, so a large folder has at least these.
fn walk(top: &Path) -> Vec<String> {
    let (mut files, mut seen) = (Vec::new(), 0);
    let mut folders = VecDeque::from([String::new()]);
    while let Some(folder) = folders.pop_front() {
        // A folder that can't be read has no files for anybody.
        for entry in fs::read_dir(top.join(&folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            seen += 1;
            if seen > MOST_WALKED {
                return files;
            }
            let (Ok(kind), Ok(name)) = (entry.file_type(), entry.file_name().into_string()) else {
                continue;
            };
            let path = match folder.as_str() {
                "" => name.clone(),
                folder => format!("{folder}/{name}"),
            };
            if kind.is_dir() && name != ".git" {
                folders.push_back(path);
            } else if !kind.is_dir() {
                files.push(path);
            }
        }
    }
    files
}

/// How well a path fits, the smallest first. `text` is in small letters.
fn rank(path: &str, text: &str) -> Option<u8> {
    let path = path.to_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    if text.contains('/') {
        let begins = path.starts_with(text);
        return (begins || path.contains(text)).then_some(u8::from(!begins));
    }
    if name.starts_with(text) {
        Some(0)
    } else if name.contains(text) {
        Some(1)
    } else {
        path.contains(text).then_some(2)
    }
}

fn best(top: &Path, paths: Vec<String>, text: &str) -> Found {
    let fits = |path: String| {
        // Git names another repository inside by its folder.
        let is_odd = path.is_empty() || path.ends_with('/') || path.chars().any(is_unseen);
        let rank = rank(&path, text).filter(|_| !is_odd)?;
        let is_hidden = path.split('/').any(|part| part.starts_with('.'));
        Some((rank, is_hidden, path.matches('/').count(), path))
    };
    let mut fitting: Vec<_> = paths.into_iter().filter_map(fits).collect();
    fitting.sort_unstable();
    // A file with a conflict is in Git's list more than once.
    fitting.dedup();
    let mut all = fitting
        .into_iter()
        .map(|(.., path)| path)
        .take(MOST_LOOKS)
        .filter(|path| is_inside(top, path));
    let files = all.by_ref().take(MOST_FOUND).collect();
    Found {
        files,
        more: all.next().is_some(),
    }
}

/// It is there, and it is a file of this folder, also where a link leads to it.
fn is_inside(top: &Path, path: &str) -> bool {
    let real = top.join(path).canonicalize();
    real.is_ok_and(|real| {
        let inside = real.strip_prefix(top);
        inside.is_ok_and(|path| path.iter().all(|part| part != ".git")) && real.is_file()
    })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;
    use std::process::Command;
    use std::time::Instant;

    use tempfile::TempDir;

    use super::*;

    /// A folder with these files, and next to it one that isn't its own.
    fn folder(files: &[&str]) -> TempDir {
        let all = TempDir::new().unwrap();
        fs::create_dir(all.path().join("other")).unwrap();
        fs::write(all.path().join("other/secret.txt"), "x").unwrap();
        for file in files {
            let path = all.path().join("here").join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }
        all
    }

    fn git(all: &TempDir, arguments: &[&str]) {
        let mut git = Command::new("git");
        git.args(arguments).current_dir(all.path().join("here"));
        assert!(git.output().unwrap().status.success(), "{arguments:?}");
    }

    async fn found(all: &TempDir, text: &str) -> Vec<String> {
        find(&all.path().join("here"), text).await.unwrap().files
    }

    #[tokio::test]
    async fn a_name_that_begins_with_the_letters_comes_first() {
        let all = folder(&[
            "src/list/deep/Listing.rs",
            "src/list/other.rs",
            "a/checklist.md",
            "LIST.md",
            ".config/list.toml",
        ]);
        git(&all, &["init", "-q"]);
        let wanted = [
            "LIST.md",
            "src/list/deep/Listing.rs",
            ".config/list.toml",
            "a/checklist.md",
            "src/list/other.rs",
        ];
        assert_eq!(found(&all, "list").await, wanted);
        assert_eq!(found(&all, "src/list/o").await, ["src/list/other.rs"]);
        assert_eq!(found(&all, "").await[0], "LIST.md");
        assert!(found(&all, "nothing").await.is_empty());
    }

    #[tokio::test]
    async fn only_files_of_the_folder_are_found_that_git_does_not_ignore() {
        let all = folder(&[
            "kept.txt",
            "new.txt",
            "gone.txt",
            "built/out.txt",
            "a/in.txt",
        ]);
        let here = all.path().join("here");
        fs::write(here.join(".gitignore"), "built/\n").unwrap();
        symlink(all.path().join("other/secret.txt"), here.join("link.txt")).unwrap();
        symlink(all.path().join("other"), here.join("linked")).unwrap();
        symlink("kept.txt", here.join("same.txt")).unwrap();
        symlink(".git/HEAD", here.join("head.txt")).unwrap();
        // Without Git, nothing is ignored, and links lead out of it just the same.
        let wanted = [
            "gone.txt",
            "kept.txt",
            "new.txt",
            "same.txt",
            "a/in.txt",
            "built/out.txt",
        ];
        assert_eq!(found(&all, ".txt").await, wanted);

        git(&all, &["init", "-q"]);
        git(&all, &["add", "kept.txt", "gone.txt", "link.txt", "linked"]);
        fs::remove_file(here.join("gone.txt")).unwrap();
        let wanted = ["kept.txt", "new.txt", "same.txt", "a/in.txt"];
        assert_eq!(found(&all, ".txt").await, wanted);
        assert!(found(&all, "secret").await.is_empty());

        // A tracked folder that somebody replaced with a link leads out of it too.
        git(&all, &["add", "a/in.txt"]);
        fs::remove_dir_all(here.join("a")).unwrap();
        fs::write(all.path().join("other/in.txt"), "x").unwrap();
        symlink(all.path().join("other"), here.join("a")).unwrap();
        assert!(found(&all, "in.txt").await.is_empty());
        // In a folder of the repository, only what is below it.
        fs::create_dir(here.join("part")).unwrap();
        fs::write(here.join("part/mine.txt"), "x").unwrap();
        let part = find(&here.join("part"), "").await.unwrap();
        assert_eq!(part.files, ["mine.txt"]);
    }

    /// Slow to set up, so only on request: `cargo test -p flab-runner --lib -- --ignored --nocapture 50_000`.
    #[tokio::test]
    #[ignore = "it measures"]
    async fn in_50_000_files() {
        let names: Vec<_> = (0..50_000)
            .map(|one| format!("part{}/sub{}/file-{one}.txt", one % 50, one % 1000))
            .collect();
        let all = folder(&names.iter().map(String::as_str).collect::<Vec<_>>());
        for state in ["without Git", "untracked", "tracked"] {
            match state {
                "untracked" => git(&all, &["init", "-q"]),
                "tracked" => git(&all, &["add", "."]),
                _ => {}
            }
            for text in ["", "file-4", "nothing"] {
                let begin = Instant::now();
                let count = found(&all, text).await.len();
                println!("{state}, {text:?}: {count} in {:?}", begin.elapsed());
            }
        }
    }
}
