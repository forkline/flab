//! The files of one commit of a repository that somebody else wrote, for a person who may add it.
//! See `docs/decisions/0072-what-an-extension-is-made-of.md#what-gets-onto-your-computer`.
//!
//! There is never a checkout. Git gets one commit into a new repository that only Flab wrote, and Flab
//! reads its files out of there itself. So no hook, filter, attribute, link or submodule of it means
//! anything. Whoever wrote it also chose its size and its names, so everything here has an end.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::Path;
use std::time::Duration;

use tokio::process::Command;

use super::REPOSITORY;
use super::elsewhere::{ASKING, LARGEST_IN_MEMORY, Limits, Remote, THREADS, is_hash, outside};
use crate::{Error, Result, at};

/// What may come over the network for it.
const LARGEST_FETCH: u64 = 100_000_000;
const FETCHING: Duration = Duration::from_secs(2 * 60);
/// Of what is taken out of it.
pub const MOST_FILES: usize = 2_000;
pub const LARGEST_FILE: u64 = 20_000_000;
pub const LARGEST: u64 = 50_000_000;
const LONGEST_PATH: usize = 200;
/// A few hundred bytes can stand for millions of files, so the list of them has an end too.
const LARGEST_LIST: u64 = 5_000_000;
/// Of the names of tags.
const LARGEST_TAGS: u64 = 5_000_000;
/// The folder that packages are in. An extension brings what it needs already built in.
const PACKAGES: &str = "node_modules";
/// How the name of a folder begins that this makes and takes away again.
pub const PLACE: &str = ".get-";

/// Which commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// What the repository begins with now.
    Newest,
    /// The name of a tag, without `refs/tags/`.
    Tag(String),
    /// The whole hash.
    Commit(String),
}

/// What there is of it that Flab may take.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Files {
    pub files: BTreeMap<String, Vec<u8>>,
    /// Links and repositories inside of it, which stay out, with what each is.
    pub left: Vec<(String, &'static str)>,
}

/// Gets one commit. `folder` is where this may write, and stays as it was.
pub async fn get(url: &str, which: &Which, folder: &Path) -> Result<(String, Files)> {
    let limits = Limits {
        time: FETCHING,
        bytes: LARGEST_FETCH,
        memory: LARGEST_IN_MEMORY,
    };
    let place = new_place(folder)?;
    let remote = Remote::new(url, place.path()).await?;
    drop(place);
    get_from(remote, which, folder, limits).await
}

fn new_place(folder: &Path) -> Result<tempfile::TempDir> {
    let place = tempfile::Builder::new().prefix(PLACE).tempdir_in(folder);
    place.map_err(at(folder))
}

async fn get_from(
    remote: Remote,
    which: &Which,
    folder: &Path,
    limits: Limits,
) -> Result<(String, Files)> {
    let place = new_place(folder)?;
    let place = place.path();
    let (from, format) = match which {
        Which::Commit(commit) => (commit.clone(), commit.len()),
        Which::Newest | Which::Tag(_) => tip(&remote, which, place).await?,
    };

    let repository = place.join(REPOSITORY);
    let mut init = remote.reach(outside(place));
    let format = if format == 64 { "sha256" } else { "sha1" };
    init.args(["init", "--quiet", "--bare", "--template="]);
    init.arg(format!("--object-format={format}"))
        .arg(&repository);
    limits.run(init, place).await?.or_else(String::new)?;

    let git = || {
        let mut command = outside(place);
        command
            .env("GIT_DIR", &repository)
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("GIT_NO_LAZY_FETCH", "1");
        command
    };
    let mut fetch = git();
    fetch.args(["-c", "gc.auto=0", "-c", "maintenance.auto=false"]);
    // Git itself refuses a tree with `..`, `.git` or a name twice.
    fetch.args(["-c", THREADS, "-c", "fetch.fsckObjects=true"]);
    fetch.args(["fetch", "--quiet", "--depth=1", "--no-tags"]);
    fetch.args(["--no-recurse-submodules", "--no-write-fetch-head"]);
    fetch.args(["--no-auto-maintenance", "--end-of-options", &remote.url]);
    fetch.arg(format!("+{from}:refs/flab/commit"));
    let fetched = limits.run(remote.reach(fetch), place).await?;
    fetched.or_said(&remote)?;

    // From here on, nothing asks the other side.
    let git = || remote.reach(git());
    let commit = commit_in(git(), place, &remote, which).await?;
    let files = files_of(git, &commit, place).await?;
    Ok((commit, files))
}

/// What a name of the repository stands for now, and how long its hashes are.
async fn tip(remote: &Remote, which: &Which, place: &Path) -> Result<(String, usize)> {
    let name = match which {
        Which::Tag(tag) => format!("refs/tags/{tag}"),
        _ => "HEAD".to_owned(),
    };
    let mut ask = outside(place);
    ask.args(["ls-remote", "--end-of-options", &remote.url, &name]);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_LIST,
        memory: LARGEST_IN_MEMORY,
    };
    let answer = limits
        .run(remote.reach(ask), place)
        .await?
        .or_said(remote)?;
    let answer = String::from_utf8_lossy(&answer);
    let hash = answer.lines().find_map(|line| {
        // Git also lists names that only end like this one.
        let (hash, listed) = line.split_once('\t')?;
        (listed == name && is_hash(hash)).then_some(hash.len())
    });
    let address = &remote.address;
    let hash = hash.ok_or_else(|| {
        Error::Invalid(match which {
            Which::Tag(tag) => {
                format!("{address} has no tag {tag:?}. A commit needs all its 40 or 64 characters")
            }
            _ => format!("{address} is empty"),
        })
    })?;
    Ok((name, hash))
}

async fn commit_in(
    mut parse: Command,
    place: &Path,
    remote: &Remote,
    which: &Which,
) -> Result<String> {
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_LIST,
        memory: LARGEST_IN_MEMORY,
    };
    parse.args(["rev-parse", "--verify", "--quiet"]);
    parse.arg("refs/flab/commit^{commit}");
    let address = &remote.address;
    let commit = limits.run(parse, place).await?.or_else(String::new);
    let commit = commit
        .map_err(|_| Error::Invalid(format!("what {address} has under this name is no commit")))?;
    let commit = String::from_utf8_lossy(&commit).trim().to_owned();
    match which {
        // A tag has a hash of its own, and could be shown as one thing and be another.
        Which::Commit(asked) if *asked != commit => Err(Error::Invalid(format!(
            "{asked} in {address} is a tag and not a commit. The commit is {commit}"
        ))),
        _ => Ok(commit),
    }
}

/// The names of the tags that a repository has.
pub async fn tags(url: &str, folder: &Path) -> Result<Vec<String>> {
    let place = new_place(folder)?;
    let place = place.path();
    let remote = Remote::new(url, place).await?;
    let mut ask = outside(place);
    ask.args(["ls-remote", "--tags", "--refs", "--end-of-options"]);
    ask.arg(&remote.url);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_TAGS,
        memory: LARGEST_IN_MEMORY,
    };
    let answer = limits
        .run(remote.reach(ask), place)
        .await?
        .or_said(&remote)?;
    let answer = String::from_utf8_lossy(&answer);
    let names = answer.lines().filter_map(|line| {
        let (_, name) = line.split_once('\t')?;
        name.strip_prefix("refs/tags/").map(str::to_owned)
    });
    Ok(names.collect())
}

/// The commit that a tag stands for now, if it's there and stands for one.
pub async fn commit_of_tag(url: &str, tag: &str, folder: &Path) -> Result<Option<String>> {
    let place = new_place(folder)?;
    let remote = Remote::new(url, place.path()).await?;
    let name = format!("refs/tags/{tag}");
    // A tag with a message has a hash of its own, and this one is of what it names.
    let named = format!("{name}^{{}}");
    let mut ask = outside(place.path());
    ask.args(["ls-remote", "--end-of-options", &remote.url, &name, &named]);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_LIST,
        memory: LARGEST_IN_MEMORY,
    };
    let answer = limits.run(remote.reach(ask), place.path()).await?;
    let answer = answer.or_said(&remote)?;
    let answer = String::from_utf8_lossy(&answer);
    let find = |wanted: &str| {
        let lines = answer.lines().filter_map(|line| line.split_once('\t'));
        let mut found = lines.filter(|(hash, listed)| *listed == wanted && is_hash(hash));
        found.next().map(|(hash, _)| hash.to_owned())
    };
    Ok(find(&named).or_else(|| find(&name)))
}

/// Whether a branch or a tag of the repository has this commit now. A host with many repositories can
/// also give out one that somebody else put into a copy of it, under the address of the original.
pub async fn is_named(url: &str, commit: &str, folder: &Path) -> Result<bool> {
    let place = new_place(folder)?;
    let remote = Remote::new(url, place.path()).await?;
    is_named_by(&remote, commit, folder).await
}

async fn is_named_by(remote: &Remote, commit: &str, folder: &Path) -> Result<bool> {
    let place = new_place(folder)?;
    let mut ask = outside(place.path());
    // Without those of pull requests, which anybody can open.
    ask.args(["ls-remote", "--heads", "--tags", "--end-of-options"]);
    ask.arg(&remote.url);
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_TAGS,
        memory: LARGEST_IN_MEMORY,
    };
    let answer = limits.run(remote.reach(ask), place.path()).await?;
    let answer = answer.or_said(remote)?;
    let answer = String::from_utf8_lossy(&answer);
    let mut hashes = answer.lines().filter_map(|line| line.split_once('\t'));
    Ok(hashes.any(|(hash, _)| hash == commit))
}

/// The files of a commit, byte for byte as they are in it.
async fn files_of(git: impl Fn() -> Command, commit: &str, place: &Path) -> Result<Files> {
    let limits = Limits {
        time: ASKING,
        bytes: LARGEST_LIST,
        memory: LARGEST_IN_MEMORY,
    };
    let mut list = git();
    list.args(["ls-tree", "-r", "-z", "-l", "--full-tree", commit]);
    let listed = limits.run(list, place).await?;
    let listed = listed.or_else(too_many)?;

    let mut found = Files::default();
    let mut names = Names::default();
    let mut wanted = Vec::new();
    let mut whole = 0;
    for entry in listed.split(|byte| *byte == 0).filter(|it| !it.is_empty()) {
        let broken = || Error::Git("it listed the files of a commit in an odd way".to_owned());
        let tab = entry.iter().position(|byte| *byte == b'\t');
        let (about, path) = entry.split_at(tab.ok_or_else(broken)?);
        let about = String::from_utf8_lossy(about);
        let mut about = about.split_ascii_whitespace();
        let (Some(mode), Some(_), Some(hash), Some(size)) =
            (about.next(), about.next(), about.next(), about.next())
        else {
            return Err(broken());
        };
        let path = names.take(&path[1..])?;
        if is_left_out(&path) {
            continue;
        }
        match mode {
            "100644" | "100755" | "100664" => {}
            "120000" => {
                found.left.push((path, "a link"));
                continue;
            }
            _ => {
                found.left.push((path, "another repository"));
                continue;
            }
        }
        let size: u64 = size.parse().map_err(|_| broken())?;
        whole += size;
        check_size(&path, size, whole, wanted.len() + 1)?;
        wanted.push((path, hash.to_owned(), size));
    }
    if wanted.is_empty() {
        return Ok(found);
    }

    let asked = place.join("asked");
    let hashes: String = wanted
        .iter()
        .map(|(_, hash, _)| format!("{hash}\n"))
        .collect();
    fs::write(&asked, hashes).map_err(at(&asked))?;
    let mut read = git();
    read.args(["cat-file", "--batch"]);
    let limits = Limits {
        // With a line about each.
        bytes: LARGEST + LARGEST_LIST,
        ..limits
    };
    let input = File::open(&asked).map_err(at(&asked))?;
    let answer = limits.run_with(read, place, Some(input)).await?;
    let answer = answer.or_else(String::new)?;
    let mut rest = answer.as_slice();
    for (path, hash, size) in wanted {
        let broken = || Error::Git(format!("{path} in the commit can't be read"));
        let head = format!("{hash} blob {size}\n");
        let size = usize::try_from(size).map_err(|_| broken())?;
        rest = rest.strip_prefix(head.as_bytes()).ok_or_else(broken)?;
        let bytes = rest.get(..size).ok_or_else(broken)?;
        // A line ends each of them.
        rest = rest.get(size + 1..).ok_or_else(broken)?;
        found.files.insert(path, bytes.to_vec());
    }
    Ok(found)
}

fn too_many() -> String {
    format!("it has more than {MOST_FILES} files, or very long names, so Flab doesn't take it")
}

/// Fails if this file is too large, or all of them with it.
pub fn check_size(path: &str, size: u64, whole: u64, count: usize) -> Result<()> {
    let mb = |bytes: u64| bytes / 1_000_000;
    let why = if count > MOST_FILES {
        too_many()
    } else if size > LARGEST_FILE {
        format!(
            "{path} has {} MB, and Flab takes files up to {} MB",
            mb(size),
            mb(LARGEST_FILE)
        )
    } else if whole > LARGEST {
        format!(
            "its files have more than {} MB together, so Flab doesn't take it",
            mb(LARGEST)
        )
    } else {
        return Ok(());
    };
    Err(Error::Invalid(why))
}

/// Hidden files are of no use to Flab, and other programs do what some of them say. Packages would be
/// code that nobody was shown.
pub fn is_left_out(path: &str) -> bool {
    path.split('/')
        .any(|part| part.starts_with('.') || part == PACKAGES)
}

/// The paths that were taken so far.
#[derive(Default)]
pub struct Names {
    /// In small letters, with every folder.
    seen: BTreeMap<String, String>,
    files: BTreeSet<String>,
}

impl Names {
    /// The path, if it can only mean one file, inside of the folder that it gets into, and is what
    /// it looks like.
    pub fn take(&mut self, path: &[u8]) -> Result<String> {
        let shown = String::from_utf8_lossy(path);
        let refused = |why: &str| Err(Error::Invalid(format!("the path {shown:?} {why}")));
        let Ok(path) = str::from_utf8(path) else {
            return refused("isn't text");
        };
        if path.len() > LONGEST_PATH {
            return refused("is too long");
        }
        if path.split('/').any(|part| matches!(part, "" | "." | "..")) {
            return refused("could lead out of its folder");
        }
        // Other letters are welcome in what a file says. In its name they can look like others.
        if path
            .bytes()
            .any(|byte| !(0x20..0x7f).contains(&byte) || byte == b'\\')
        {
            return refused("has a character that isn't plain");
        }
        let ends = path.match_indices('/').map(|(end, _)| end);
        for end in ends.chain([path.len()]) {
            let part = &path[..end];
            let first = self.seen.entry(part.to_ascii_lowercase());
            let first = first.or_insert_with(|| part.to_owned());
            // On some systems both would be the same file.
            if first != part {
                return refused(&format!("differs from {first:?} only in capital letters"));
            }
            let is_file = self.files.contains(part);
            if is_file || end == path.len() && !self.files.insert(part.to_owned()) {
                return refused("is there twice");
            }
        }
        Ok(path.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use super::*;

    const URL: &str = "git@example.com:acme/tasks.git";

    /// Somebody's repository `there`, and a program instead of SSH that finds it on this computer.
    struct Bench(tempfile::TempDir);

    impl Bench {
        fn new() -> Self {
            let bench = Self(tempfile::tempdir().unwrap());
            bench.run(
                "mkdir look && git init -q -b main there && cd there && mkdir -p tools/board \
                 && echo 'title: Board' > tools/board/extension.yaml \
                 && git add . && git commit -qm start",
            );
            bench
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.path().canonicalize().unwrap().join(name)
        }

        fn run(&self, line: &str) -> String {
            let mut shell = std::process::Command::new("bash");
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

        fn remote(&self) -> Remote {
            let script = "#!/bin/sh\necho \"$*\" >> \"${0%/*}/asked\"\n\
                          cd \"${0%/*}\" && unset GIT_ALLOC_LIMIT && exec git-upload-pack there\n";
            let path = self.path("fake-ssh");
            fs::write(&path, script).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            Remote::for_tests(URL, path.to_str().unwrap())
        }
    }

    async fn get(bench: &Bench, which: Which) -> Result<(String, Files)> {
        let limits = Limits {
            time: FETCHING,
            bytes: LARGEST_FETCH,
            memory: LARGEST_IN_MEMORY,
        };
        let look = bench.path("look");
        let got = get_from(bench.remote(), &which, &look, limits).await;
        // Whatever happens, nothing of it stays.
        assert_eq!(fs::read_dir(&look).unwrap().count(), 0);
        got
    }

    async fn refused(bench: &Bench, which: Which) -> String {
        get(bench, which).await.unwrap_err().to_string()
    }

    fn tag(name: &str) -> Which {
        Which::Tag(name.to_owned())
    }

    #[tokio::test]
    async fn the_files_of_one_commit_come_and_nothing_runs() {
        let bench = Bench::new();
        bench.run(
            "git init -q sub && git -C sub commit -qm s --allow-empty && cd there \
             && mkdir -p .githooks node_modules/x src && echo x > node_modules/x/index.js \
             && printf '#!/bin/sh\\ntouch ../../ran\\n' | tee .githooks/post-checkout > run.sh \
             && chmod +x .githooks/post-checkout run.sh \
             && printf '* filter=trap diff=trap export-ignore ident text eol=crlf\\n' > .gitattributes \
             && printf '$Id$\\n\\0\\377' > src/odd && ln -s /etc/passwd out && ln -s run.sh src/in \
             && git add -f . && git -c protocol.file.allow=always submodule --quiet add ../sub sub \
             && git commit -qm traps",
        );
        let head = bench.run("git -C there rev-parse HEAD");
        let (commit, files) = get(&bench, Which::Newest).await.unwrap();
        assert_eq!(commit, head);
        let names: Vec<_> = files.files.keys().map(String::as_str).collect();
        assert_eq!(names, ["run.sh", "src/odd", "tools/board/extension.yaml"]);
        // As they are in the commit, whatever its attributes say.
        assert_eq!(files.files["src/odd"], b"$Id$\n\0\xff");
        let left = [
            ("out", "a link"),
            ("src/in", "a link"),
            ("sub", "another repository"),
        ];
        assert_eq!(files.left, left.map(|(path, what)| (path.to_owned(), what)));
        assert!(!bench.path("ran").exists());

        // An older one, by its hash.
        let first = bench.run("git -C there rev-parse HEAD~1");
        let (commit, files) = get(&bench, Which::Commit(first.clone())).await.unwrap();
        assert_eq!(commit, first);
        assert_eq!(files.files.len(), 1);
    }

    #[tokio::test]
    async fn a_tag_leads_to_a_commit_and_a_commit_is_one() {
        let bench = Bench::new();
        bench.run(
            "cd there && git tag light && git tag -a v1 -m one && git tag -a twice -m two v1 \
             && git tag -a tree -m tree HEAD^{tree} && git tag 0123456789012345678901234567890123456789",
        );
        let head = bench.run("git -C there rev-parse HEAD");
        for name in ["light", "v1", "twice"] {
            assert_eq!(get(&bench, tag(name)).await.unwrap().0, head, "{name}");
        }
        assert!(refused(&bench, tag("tree")).await.contains("no commit"));
        assert!(refused(&bench, tag("ight")).await.contains("has no tag"));
        // The hash of the tag itself, which names the commit in it.
        let object = bench.run("git -C there rev-parse v1");
        let why = refused(&bench, Which::Commit(object)).await;
        assert!(why.contains("is a tag") && why.contains(&head), "{why}");
        // A tag that looks like a commit is never found by asking for that commit.
        let looks = Which::Commit("0123456789012345678901234567890123456789".to_owned());
        get(&bench, looks).await.unwrap_err();
        // A tag can be moved, and a commit can't.
        bench.run(
            "cd there && echo more > more && git add . && git commit -qm more && git tag -f light",
        );
        let moved = get(&bench, tag("light")).await.unwrap().0;
        assert_ne!(moved, head);
        assert_eq!(
            get(&bench, Which::Commit(head.clone())).await.unwrap().0,
            head
        );
    }

    #[tokio::test]
    async fn a_tree_with_odd_names_is_refused() {
        // Git itself wouldn't make these, and refuses to take them.
        for (name, line) in [
            (
                "dots",
                "printf '40000 ..\\0'; git rev-parse HEAD^{tree} | xxd -r -p",
            ),
            (
                "slash",
                "printf '100644 a/../../x\\0'; echo x | git hash-object -w --stdin | xxd -r -p",
            ),
            (
                "git",
                "printf '40000 .git\\0'; git rev-parse HEAD^{tree} | xxd -r -p",
            ),
        ] {
            let bench = Bench::new();
            bench.run(&format!(
                "cd there && tree=$( ({line}) | git hash-object -t tree -w --stdin --literally) \
                 && git update-ref refs/heads/main $(git commit-tree -m x $tree)"
            ));
            let why = refused(&bench, Which::Newest).await;
            assert!(!why.is_empty(), "{name}");
        }
        let mut names = Names::default();
        for path in ["a/b", "a/c", "readme.md", "a b/$x;y"] {
            assert_eq!(names.take(path.as_bytes()).unwrap(), path);
        }
        for path in [
            &b"../x"[..],
            b"a/../../x",
            b"/etc/x",
            b"a//x",
            b"./x",
            b"",
            b"a\\x",
            b"a\nb",
            b"a\0b",
            b"\xff",
            "\u{202e}gpj.x".as_bytes(),
            // One of them is a Cyrillic letter.
            "tools/bo\u{430}rd/extension.yaml".as_bytes(),
            b"README.md",
            b"A/d",
            b"a/b",
            b"a/b/c",
            &[b'x'; 201],
        ] {
            let shown = String::from_utf8_lossy(path).into_owned();
            assert!(names.take(path).is_err(), "{shown:?}");
        }
    }

    #[tokio::test]
    async fn what_is_too_much_has_an_end() {
        // Millions of files from a few hundred bytes.
        let bench = Bench::new();
        bench.run(
            "cd there && tree=$(git rev-parse HEAD^{tree}) && for i in 1 2 3 4 5 6; do \
             tree=$(for n in 0 1 2 3 4 5 6 7 8 9; do printf '040000 tree %s\\t%s\\n' $tree $n; done \
             | git mktree); done && git update-ref refs/heads/main $(git commit-tree -m x $tree)",
        );
        let why = refused(&bench, Which::Newest).await;
        assert!(why.contains("more than 2000 files"), "{why}");
        // Gigabytes would be the same: the size is known before anything is read.
        let bench = Bench::new();
        bench.run("cd there && truncate -s 21000000 zeros && git add . && git commit -qm zeros");
        let why = refused(&bench, Which::Newest).await;
        assert!(why.contains("zeros has 21 MB"), "{why}");
        bench.run(
            "cd there && git rm -q --cached zeros && for n in 1 2 3; do truncate -s 19000000 z$n; \
             git add z$n; done && git commit -qm three",
        );
        let why = refused(&bench, Which::Newest).await;
        assert!(why.contains("50 MB together"), "{why}");
    }

    /// Some hosts, such as GitHub, give out a commit of anybody's copy under the address of the
    /// original.
    #[tokio::test]
    async fn a_commit_that_no_branch_or_tag_has_is_told_apart() {
        let bench = Bench::new();
        bench.run(
            "cd there && git tag -a v1 -m one && git config uploadpack.allowAnySHA1InWant true \
             && echo evil > evil && git add . && git commit -qm evil \
             && git update-ref refs/pull/1/head HEAD && git reset -q --hard HEAD~1",
        );
        let head = bench.run("git -C there rev-parse HEAD");
        let strangers = bench.run("git -C there rev-parse refs/pull/1/head");
        let got = get(&bench, Which::Commit(strangers.clone())).await;
        assert!(got.unwrap().1.files.contains_key("evil"));
        let look = bench.path("look");
        let named = async |commit: &str| is_named_by(&bench.remote(), commit, &look).await;
        assert!(!named(&strangers).await.unwrap());
        assert!(named(&head).await.unwrap());
        // Only the tag still has it.
        bench.run("cd there && echo more > more && git add . && git commit -qm more");
        assert!(named(&head).await.unwrap());
    }

    #[tokio::test]
    async fn what_the_other_side_says_controls_no_terminal() {
        let bench = Bench::new();
        let remote = bench.remote();
        let script = "#!/bin/sh\nprintf 'no \\033]0;evil\\007\\033[2J\\302\\233 \\342\\200\\256x' >&2; exit 1\n";
        fs::write(bench.path("fake-ssh"), script).unwrap();
        let look = bench.path("look");
        let limits = Limits {
            time: FETCHING,
            bytes: LARGEST_FETCH,
            memory: LARGEST_IN_MEMORY,
        };
        let got = get_from(remote, &Which::Newest, &look, limits).await;
        let why = got.unwrap_err().to_string();
        assert!(why.contains("no ") && why.contains("[2J"), "{why:?}");
        assert!(!why.contains(flab_factory::hides_text), "{why:?}");
    }

    #[tokio::test]
    async fn the_other_side_can_answer_what_it_likes_only_for_so_long() {
        let bench = Bench::new();
        let limits = Limits {
            time: Duration::from_millis(300),
            bytes: LARGEST_FETCH,
            memory: LARGEST_IN_MEMORY,
        };
        let remote = bench.remote();
        // It ends by itself, also if nobody stops it.
        fs::write(bench.path("fake-ssh"), "#!/bin/sh\nexec sleep 3\n").unwrap();
        let started = std::time::Instant::now();
        let commit = Which::Commit("a".repeat(40));
        let got = get_from(remote, &commit, &bench.path("look"), limits).await;
        let why = got.unwrap_err().to_string();
        assert!(why.contains("didn't answer"), "{why}");
        assert!(started.elapsed() < Duration::from_secs(3));
    }
}
