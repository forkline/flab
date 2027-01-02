use std::process::Command as Shell;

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
        let files = ["greeting.txt".to_owned()];
        let new = NewCommit {
            branch: "topic",
            parent: &parent,
            files: &files,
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
