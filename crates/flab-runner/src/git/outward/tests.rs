use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command as Shell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;

struct Repository {
    dir: tempfile::TempDir,
}

impl Repository {
    /// A checkout `shop` with one commit, a bare `remote.git`, and a home of their own.
    fn new() -> Self {
        let repository = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        repository.run(
            ".",
            "mkdir home shop && touch home/gitconfig && \
             git init --quiet --bare --initial-branch=main remote.git && cd shop && \
             git init --quiet --initial-branch=main && echo hello > greeting.txt && \
             git add . && git commit --quiet -m Work && \
             git remote add origin \"$PWD/../remote.git\" && git push --quiet origin main",
        );
        repository
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join(name)
    }

    fn run(&self, folder: &str, line: &str) -> String {
        let home = self.path("home");
        let output = Shell::new("sh")
            .args(["-ec", line])
            .current_dir(self.path(folder))
            .env("HOME", &home)
            .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "Someone")
            .env("GIT_AUTHOR_EMAIL", "someone@example.com")
            .env("GIT_COMMITTER_NAME", "Someone")
            .env("GIT_COMMITTER_EMAIL", "someone@example.com")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{line}: {said}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    async fn outward(&self) -> Outward {
        let shop = self.path("shop");
        let mut outward = Outward::open(&shop, &shop).await.unwrap();
        outward.home = Some(self.path("home"));
        outward
    }

    /// A change in the checkout that is to be committed on the new branch `topic`.
    async fn commit(&self, limit: Duration) -> Done {
        self.run("shop", "echo changed > greeting.txt");
        let outward = self.outward().await;
        let parent = outward.head().await.unwrap();
        let skip = BTreeSet::new();
        let files = outward.changed(&parent, &skip).await.unwrap().files;
        let new = NewCommit {
            branch: "topic",
            parent: &parent,
            files: &files,
            skip: &skip,
            message: "Greet anew",
            in_place: true,
            switch: true,
        };
        outward.commit(&new, limit).await.unwrap()
    }
}

/// The identity comes from the settings of the repository, whatever the environment has.
fn with_identity(repository: &Repository) {
    repository.run(
        "shop",
        "git config user.name Someone && git config user.email someone@example.com",
    );
}

#[tokio::test]
async fn a_signing_that_hangs_ends_with_plain_words_and_commits_nothing() {
    let repository = Repository::new();
    with_identity(&repository);
    // It ends by itself soon, so that nothing stays behind.
    repository.run(
        ".",
        "printf '#!/bin/sh\\nexec sleep 4\\n' > gpg && chmod 755 gpg && cd shop && \
         git config gpg.program \"$PWD/../gpg\" && git config commit.gpgsign true",
    );
    let before = repository.run("shop", "git rev-parse HEAD");
    let done = repository.commit(Duration::from_secs(1)).await;
    assert!(!done.ok, "{}", done.said);
    assert!(
        done.said.contains("didn't finish within 1 second"),
        "{}",
        done.said
    );
    assert!(done.said.contains("asks for a password"), "{}", done.said);
    assert_eq!(repository.run("shop", "git branch --list topic"), "");
    assert_eq!(repository.run("shop", "git rev-parse HEAD"), before);
    assert_eq!(
        repository.run("shop", "git status --porcelain"),
        "M greeting.txt"
    );
    assert!(!repository.path("shop/.git/index.lock").exists());
}

#[tokio::test]
async fn a_hook_that_fails_leaves_the_checkout_as_it_was() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run(
        "shop",
        "printf '#!/bin/sh\\necho the tests failed >&2\\nexit 1\\n' > .git/hooks/pre-commit && \
         chmod 755 .git/hooks/pre-commit",
    );
    let done = repository.commit(STEP).await;
    assert!(!done.ok);
    assert!(done.said.contains("the tests failed"), "{}", done.said);
    assert_eq!(repository.run("shop", "git branch --list topic"), "");
    assert_eq!(repository.run("shop", "git branch --show-current"), "main");
}

#[tokio::test]
async fn a_commit_on_a_new_branch_takes_the_checkout_along() {
    let repository = Repository::new();
    with_identity(&repository);
    let done = repository.commit(STEP).await;
    assert!(done.ok, "{}", done.said);
    assert_eq!(repository.run("shop", "git branch --show-current"), "topic");
    assert_eq!(repository.run("shop", "git status --porcelain"), "");
    assert_eq!(
        repository.run("shop", "git rev-parse HEAD"),
        done.commit.unwrap()
    );
}

#[test]
fn an_address_is_shown_without_who_signs_in() {
    for (url, shown) in [
        (
            "https://ana:s3cret@example.com/shop.git",
            "https://example.com/shop.git",
        ),
        (
            "https://ghp_token@example.com/shop",
            "https://example.com/shop",
        ),
        (
            "https://example.com/shop?private_token=s3cret",
            "https://example.com/shop",
        ),
        (
            "ssh://git:s3cret@example.com:22/shop",
            "ssh://git@example.com:22/shop",
        ),
        (
            "git@example.com:acme/shop.git",
            "git@example.com:acme/shop.git",
        ),
        ("/srv/git/shop.git", "/srv/git/shop.git"),
    ] {
        assert_eq!(address(url), shown, "{url}");
    }
    assert_eq!(
        without_credentials("To https://ana:s3cret@example.com/a?x=1\nand 'http://t@host'."),
        "To https://example.com/a?x=1\nand 'http://host'."
    );
}

#[test]
fn the_address_for_a_pull_request_is_one_that_the_server_named() {
    let said =
        "remote: Create a pull request for 'topic':\nremote:   https://git.example/new/topic\n";
    assert_eq!(
        address_in(said).as_deref(),
        Some("https://git.example/new/topic")
    );
    assert_eq!(address_in("To https://git.example/shop\n"), None);
    assert_eq!(address_in("remote: javascript:alert(1)\n"), None);
}

#[tokio::test]
async fn a_look_names_every_hook_and_every_program_of_the_repository() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run(
        "shop",
        "for name in post-index-change reference-transaction pre-push; do \
         printf '#!/bin/sh\\n' > .git/hooks/$name && chmod 755 .git/hooks/$name; done && \
         echo true > .git/hooks/pre-commit && \
         git config hook.lint.event pre-commit && git config hook.lint.command true && \
         git config hook.off.event pre-commit && git config hook.off.enabled false && \
         git config --add hook.was.event pre-push && git config --add hook.was.event '' && \
         git config filter.big.clean cat && git config core.sshCommand ssh && \
         git config gpg.program gpg && git config --global core.askPass mine",
    );
    let outward = repository.outward().await;
    let named = |starts: &Starts| {
        let hooks = starts.hooks.iter();
        let hooks = hooks.map(|one| (one.name, one.setting.clone()));
        let programs = starts.programs.iter().map(|one| one.setting.clone());
        (hooks.collect::<Vec<_>>(), programs.collect::<Vec<_>>())
    };
    let commit = outward.commit_starts().await.unwrap();
    let push = outward.push_starts().await.unwrap();
    let (hooks, programs) = named(&commit);
    let lint = Some("hook.lint".to_owned());
    let file = |name| (name, None);
    assert_eq!(
        hooks,
        [
            ("pre-commit", lint),
            file("post-index-change"),
            file("reference-transaction"),
        ]
    );
    // Nothing is signed, so that program has no part.
    assert_eq!(programs, ["filter.big.clean"]);
    let (hooks, programs) = named(&push);
    assert_eq!(hooks, [file("pre-push"), file("reference-transaction")]);
    assert_eq!(programs, ["core.sshcommand"]);

    // Another command or another file is another hook.
    repository.run(
        "shop",
        "git config hook.lint.command false && echo exit >> .git/hooks/pre-push && \
         git config commit.gpgSign true",
    );
    let now = outward.commit_starts().await.unwrap();
    assert_ne!(now.hooks[0].hash, commit.hooks[0].hash);
    assert_eq!(named(&now).1, ["filter.big.clean", "gpg.program"]);
    let now = outward.push_starts().await.unwrap();
    assert_ne!(now.hooks[0].hash, push.hooks[0].hash);
    assert_eq!(now.hooks[1].hash, push.hooks[1].hash);
}

#[tokio::test]
async fn what_changes_after_the_look_is_not_committed() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run("shop", "echo changed > greeting.txt && echo a > also");
    let outward = repository.outward().await;
    let parent = outward.head().await.unwrap();
    let skip = BTreeSet::new();
    let files = outward.changed(&parent, &skip).await.unwrap().files;
    let new = |files| NewCommit {
        branch: "topic",
        parent: &parent,
        files,
        skip: &skip,
        message: "Greet anew",
        in_place: true,
        switch: true,
    };
    // A file that became a folder, and one that has other content.
    for line in [
        "rm also && mkdir also && echo b > also/b",
        "rm -r also && echo c > also",
    ] {
        repository.run("shop", line);
        let error = outward.commit(&new(&files), STEP).await.unwrap_err();
        assert!(error.to_string().contains("files changed"), "{error}");
        assert_eq!(repository.run("shop", "git branch --list topic"), "");
    }

    // A program that writes the file in another way into the repository is no change.
    repository.run(
        "shop",
        "git config filter.loud.clean 'tr a-z A-Z' && echo 'also filter=loud' > .git/info/attributes",
    );
    let files = outward.changed(&parent, &skip).await.unwrap().files;
    let done = outward.commit(&new(&files), STEP).await.unwrap();
    assert!(done.ok, "{}", done.said);
    assert_eq!(repository.run("shop", "git show topic:also"), "C");
}

#[tokio::test]
async fn a_push_goes_to_the_address_that_was_shown() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run(
        ".",
        "git init --quiet --bare other.git && git -C shop branch topic",
    );
    let outward = repository.outward().await;
    let remote = outward.remote("topic").await.unwrap().unwrap();
    let commit = outward.tip("topic").await.unwrap();
    // The name means another one by now.
    repository.run("shop", "git remote set-url origin \"$PWD/../other.git\"");
    let done = outward.push(&remote, "topic", &commit, STEP).await.unwrap();
    assert!(done.ok, "{}", done.said);
    assert_eq!(repository.run("other.git", "git branch"), "");
    assert_eq!(repository.run("remote.git", "git rev-parse topic"), commit);
    assert_eq!(repository.run("shop", "git rev-parse origin/topic"), commit);

    // And so does the address.
    repository.run(
        "shop",
        "git config url.\"$PWD/../other.git\".insteadOf \"$PWD/../remote.git\"",
    );
    let error = outward.push(&remote, "next", &commit, STEP).await;
    let error = error.unwrap_err().to_string();
    assert!(error.contains("another address"), "{error}");
    assert_eq!(repository.run("other.git", "git branch"), "");
}

#[tokio::test]
async fn a_remote_without_any_branch_is_told_from_one_that_names_no_default() {
    let repository = Repository::new();
    let outward = repository.outward().await;
    let remote = outward.remote("topic").await.unwrap().unwrap();
    let heads = async || outward.heads(&remote, "topic").await.unwrap();
    let now = heads().await;
    assert_eq!(
        (now.default.as_deref(), now.is_empty),
        (Some("main"), false)
    );
    repository.run("remote.git", "git symbolic-ref HEAD refs/heads/gone");
    let now = heads().await;
    assert_eq!((now.default, now.is_empty), (None, false));
    repository.run("remote.git", "git update-ref -d refs/heads/main");
    assert!(heads().await.is_empty);
}

#[tokio::test]
async fn a_pull_request_is_looked_for_where_a_push_goes() {
    let of = async |url: &str, written: &str| {
        let remote = Remote {
            name: "origin".to_owned(),
            url: url.to_owned(),
            written: written.to_owned(),
            diverted: None,
        };
        let found = on_github(&remote).await;
        found.map(|one| (one.repository, one.pushes_elsewhere))
    };
    let (mine, theirs) = ("https://github.com/me/shop", "https://github.com/acme/shop");
    assert_eq!(of(mine, theirs).await, Some(("me/shop".into(), false)));
    assert_eq!(
        of("/srv/shop.git", theirs).await,
        Some(("acme/shop".into(), true))
    );
    assert_eq!(of("/srv/shop.git", "/srv/shop.git").await, None);
}

#[tokio::test]
async fn a_remote_that_is_called_like_the_address_gets_nothing() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run(
        ".",
        "git init --quiet --bare other.git && git -C shop branch topic",
    );
    // Git takes no remote whose name begins with a slash from its settings, so not a whole path.
    repository.run("shop", "git remote set-url origin ../remote.git");
    let outward = repository.outward().await;
    let remote = outward.remote("topic").await.unwrap().unwrap();
    assert_eq!(remote.url, "../remote.git");
    let commit = outward.tip("topic").await.unwrap();
    // Git looks the address up as the name of a remote too.
    let url = &remote.url;
    for (key, value) in [("pushurl", "$PWD/../other.git"), ("receivepack", "true")] {
        repository.run(
            "shop",
            &format!("git config 'remote.{url}.{key}' \"{value}\""),
        );
        let error = outward.push(&remote, "topic", &commit, STEP).await;
        let error = error.map(|done| done.said).unwrap_err().to_string();
        assert!(error.contains("another address"), "{key}: {error}");
        repository.run(
            "shop",
            &format!("git config --remove-section 'remote.{url}'"),
        );
    }
    // And in an old kind of file, where the address could be a name.
    repository.run(
        "shop",
        "mkdir -p .git/branches && echo \"$PWD/../other.git\" > .git/branches/shown:shop",
    );
    let short = Remote {
        url: "shown:shop".to_owned(),
        ..remote
    };
    let error = outward.push(&short, "topic", &commit, STEP).await;
    let error = error.map(|done| done.said).unwrap_err().to_string();
    assert!(error.contains("another address"), "{error}");
    assert_eq!(repository.run("other.git", "git branch"), "");
}

/// A server on this computer that counts who calls, and has nothing for anyone.
fn wrong_server() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    std::thread::spawn(move || {
        for mut caller in listener.incoming().flatten() {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = caller.read(&mut [0; 4096]);
            let none = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = caller.write_all(none.as_bytes());
        }
    });
    (port, calls)
}

#[tokio::test]
async fn a_push_is_refused_where_settings_lead_to_another_machine() {
    let repository = Repository::new();
    with_identity(&repository);
    repository.run(".", "git -C shop branch topic");
    let (port, calls) = wrong_server();
    let address = format!("http://shown.invalid:{port}/shop.git");
    repository.run("shop", &format!("git remote set-url origin {address}"));
    let outward = repository.outward().await;
    let remote = outward.remote("topic").await.unwrap().unwrap();
    let commit = outward.tip("topic").await.unwrap();
    let there = format!("shown.invalid:{port}:127.0.0.1");
    let ways = [
        format!("git config http.curloptResolve {there}"),
        format!("git config http.http://shown.invalid:{port}/.curloptResolve {there}"),
        format!(
            "git config --file .git/more http.curloptResolve {there} && \
             git config include.path more"
        ),
        format!(
            "git config extensions.worktreeConfig true && \
             git config --worktree http.curloptResolve {there}"
        ),
    ];
    for way in ways {
        let settings = repository.run("shop", "cat .git/config");
        repository.run("shop", &way);
        let error = outward.push(&remote, "topic", &commit, STEP).await;
        let error = error.map(|done| done.said).unwrap_err().to_string();
        assert!(error.contains("curloptResolve"), "{way}: {error}");
        assert_eq!(calls.load(Ordering::SeqCst), 0, "{way}");
        fs::write(repository.path("shop/.git/config"), settings).unwrap();
        repository.run("shop", "rm -f .git/more .git/config.worktree");
    }

    // A header that asks the server for another site than the address says.
    let here = format!("http://127.0.0.1:{port}/shop.git");
    let remote = Remote {
        url: here,
        ..remote
    };
    repository.run("shop", "git config http.extraHeader 'HOST: other.invalid'");
    let error = outward.push(&remote, "topic", &commit, STEP).await;
    let error = error.map(|done| done.said).unwrap_err().to_string();
    assert!(error.contains("Host"), "{error}");
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    // What the person set for themselves is theirs.
    repository.run(
        "shop",
        &format!(
            "git config --unset http.extraHeader && \
             git config --global http.curloptResolve {there}"
        ),
    );
    let remote = Remote {
        url: address,
        ..remote
    };
    let done = outward.push(&remote, "topic", &commit, STEP).await.unwrap();
    assert!(!done.ok, "{}", done.said);
    assert_ne!(calls.load(Ordering::SeqCst), 0, "{}", done.said);
    let push = outward.push_starts().await.unwrap();
    assert_eq!(push.programs, []);
}

#[tokio::test]
async fn what_the_repository_sets_for_the_connection_is_named() {
    let repository = Repository::new();
    let named = async |set: &str| {
        repository.run("shop", set);
        let push = repository.outward().await.push_starts().await.unwrap();
        let all = push.programs.into_iter().map(|one| one.setting);
        all.collect::<Vec<_>>()
    };
    // Harmless ones, and what the person set for themselves.
    let none = named(
        "git config http.postBuffer 1000 && git config http.https://host/.postBuffer 1000 && \
         git config http.sslVerify true && git config --global http.cookieFile mine && \
         git config --global credential.helper mine && git config protocol.version 2",
    )
    .await;
    assert_eq!(none, ["protocol.version"; 0]);
    // Each value that Git reads as no, also an empty one.
    for value in ["false", "No", "off", "0", "''"] {
        let set = format!("git config http.sslVerify {value}");
        assert_eq!(named(&set).await, ["http.sslverify"], "{value}");
    }
    let all = named(
        "git config --unset http.sslVerify && git config http.proxy there:1 && \
         git config http.sslCAInfo ca && git config http.https://host/.sslVerify '' && \
         git config http.followRedirects true && git config credential.username other && \
         git config credential.helper '' && git config ssh.variant putty && \
         git config protocol.ext.allow always && git config push.pushOption ci.skip && \
         git config gpg.program gpg",
    )
    .await;
    assert_eq!(
        all,
        [
            "http.proxy",
            "http.sslcainfo",
            "http.followredirects",
            "http.https://host/.sslverify",
            "credential.username",
            "credential.helper",
            "ssh.variant",
            "protocol.ext.allow",
            "push.pushoption",
        ]
    );
    // The program that signs takes part where a push is signed.
    let signed = named("git config push.gpgSign if-asked").await;
    assert!(signed.contains(&"gpg.program".to_owned()), "{signed:?}");
}
