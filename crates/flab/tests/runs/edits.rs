//! Changing tools from the page: what gets into the Flab repository, and what stays as it was. Every
//! repository here is a temporary one.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server};
use crate::tools::{ready, serve, tool, wait_for};

const FILE: &str = "flab/tools/cost/extension.yaml";

/// A bench with a clean Flab repository, `flab serve` and a signed-in page.
pub struct Flab {
    pub bench: Bench,
    pub server: Server,
    key: String,
    /// The Flab repository, or the one around it.
    top: &'static str,
}

impl Flab {
    fn new() -> Self {
        let bench = Bench::simple();
        bench.commit("flab");
        Self::of(bench)
    }

    pub fn of(bench: Bench) -> Self {
        let server = serve(&bench);
        let (_, key) = server.sign_in(&bench.code());
        Self {
            bench,
            server,
            key: key["key"].as_str().unwrap().to_owned(),
            top: "flab",
        }
    }

    pub fn page(&self) -> Page<'_> {
        Page::signed_in(&self.server, &self.key)
    }

    pub fn ask(&self, tool: &str, edit: &Value, agree: Option<&Value>) -> (u16, Value) {
        let body = json!({"edit": edit, "agree": agree});
        let path = format!("/api/tools/{tool}/edit");
        self.page().post(&path, None, &body)
    }

    pub fn plan(&self, tool: &str, edit: &Value) -> Value {
        let (status, answer) = self.ask(tool, edit, None);
        assert_eq!(
            (status, &answer["result"]),
            (200, &json!("plan")),
            "{answer}"
        );
        answer["plan"].clone()
    }

    /// Looks at the plan and agrees to it. Returns the plan.
    pub fn edit(&self, tool: &str, edit: &Value) -> Value {
        let plan = self.plan(tool, edit);
        let (status, answer) = self.ask(tool, edit, Some(&plan["agree"]));
        assert_eq!(
            (status, &answer["result"]),
            (200, &json!("done")),
            "{answer}"
        );
        assert_eq!(answer["commit"], self.git(&["rev-parse", "HEAD"]));
        plan
    }

    fn refused(&self, tool: &str, edit: &Value) -> String {
        let (status, answer) = self.ask(tool, edit, None);
        assert_eq!(status, 409, "{answer}");
        answer["error"].as_str().unwrap().to_owned()
    }

    fn save(&self, draft: &Value) -> Value {
        json!({"do": "save", "draft": draft, "base": self.base("cost")})
    }

    pub fn base(&self, tool: &str) -> Value {
        self.server.get(&format!("/api/tools/{tool}/draft"))["base"].clone()
    }

    pub fn git(&self, args: &[&str]) -> String {
        self.bench.git(self.top, args)
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.bench.path(name)).unwrap()
    }

    /// The commits, the newest first, each with the files that it changed.
    pub fn log(&self) -> Vec<(String, Vec<String>)> {
        let hashes = self.git(&["log", "--format=%H"]);
        let show = |hash: &str| {
            let shown = self.git(&["show", "--format=%s", "--name-only", hash]);
            let mut lines = shown.lines().filter(|line| !line.is_empty());
            let message = lines.next().unwrap().to_owned();
            (message, lines.map(str::to_owned).collect())
        };
        hashes.lines().map(show).collect()
    }
}

fn cost() -> Value {
    json!({
        "kind": "tool",
        "title": "Cost by factory",
        "inputs": {"product": "flab/product"},
        "query": {
            "from": "flab/run",
            "where": {"product": "{product}"},
            "group": "factory",
            "measure": {"sum": "cost"}
        },
        "show": "bars"
    })
}

fn titled(title: &str) -> Value {
    let mut draft = cost();
    draft["title"] = json!(title);
    draft
}

#[test]
fn a_panel_is_added_changed_and_every_state_comes_back() {
    let flab = Flab::new();
    let form = flab.server.get("/api/tools/cost/draft");
    assert_eq!(form["there"], false);
    assert_eq!(form["blocked"], Value::Null);

    let plan = flab.plan("cost", &flab.save(&cost()));
    assert_eq!(
        plan["files"],
        json!([{"path": "tools/cost/extension.yaml", "what": "new"}])
    );
    assert_eq!(plan["commits"], json!(["Add the panel cost"]));
    let diff = plan["diff"].as_str().unwrap();
    let head = "diff --git a/extension.yaml b/extension.yaml\nnew file mode 100644\n";
    assert!(diff.starts_with(head), "{diff}");
    assert!(diff.contains("+title: Cost by factory"));
    // Looking at a plan changes nothing.
    assert!(!flab.bench.path(FILE).exists());
    assert_eq!(flab.git(&["status", "--porcelain"]), "");

    flab.edit("cost", &flab.save(&cost()));
    let first = flab.read(FILE);
    ready(&flab.server, "cost");
    let mut texts = vec![first];
    for title in ["Two", "Three"] {
        flab.edit("cost", &flab.save(&titled(title)));
        texts.push(flab.read(FILE));
    }
    let diff = &flab.plan("cost", &json!({"do": "remove"}))["diff"];
    let head = "diff --git a/extension.yaml b/extension.yaml\ndeleted file mode 100644\n";
    assert!(diff.as_str().unwrap().starts_with(head), "{diff}");
    flab.edit("cost", &json!({"do": "remove"}));
    assert!(!flab.bench.path("flab/tools/cost").exists());
    assert_eq!(
        flab.server.get("/api/removed-tools")["tools"],
        json!(["cost"])
    );

    let history = flab.server.get("/api/tools/cost/changes");
    assert_eq!(history["uncommitted"], false);
    let changes = history["changes"].as_array().unwrap();
    let said: Vec<_> = changes
        .iter()
        .map(|change| {
            (
                change["message"].as_str().unwrap(),
                change["there"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("Remove the tool cost", false),
            ("Change the panel cost", true),
            ("Change the panel cost", true),
            ("Add the panel cost", true),
        ]
    );
    assert_eq!(changes[0]["by"], "Someone");
    for (change, text) in changes[1..].iter().zip(texts.iter().rev()) {
        flab.edit(
            "cost",
            &json!({"do": "go_back", "commit": change["commit"]}),
        );
        assert_eq!(flab.read(FILE), *text);
        assert_eq!(flab.git(&["status", "--porcelain"]), "");
    }
    // Every one is a commit of only that file, and nothing was rewritten.
    let log = flab.log();
    assert_eq!(log.len(), 2 + 4 + 3);
    for (_, files) in &log[..7] {
        assert_eq!(files, &["tools/cost/extension.yaml"]);
    }
    assert_eq!(flab.server.get("/api/removed-tools")["tools"], json!([]));
    let again = json!({"do": "go_back", "commit": flab.git(&["rev-parse", "HEAD"])});
    assert_eq!(flab.ask("cost", &again, None).1, json!({"result": "same"}));
}

#[test]
fn only_the_signed_in_page_itself_may_do_it() {
    let flab = Flab::new();
    let body = json!({"edit": {"do": "save", "draft": cost(), "base": null}});
    for path in ["/api/tools/cost/edit", "/api/tools/cost/preview"] {
        let body = if path.ends_with("preview") {
            json!({"draft": cost()})
        } else {
            body.clone()
        };
        let token = flab.server.request("POST", path, Some(&body));
        let tool = flab.page().post(path, Some("local/cost"), &body);
        for (status, answer) in [token, tool] {
            assert_eq!(status, 403, "{answer}");
        }
    }
    for name in ["..", "a.b", "%2e%2e%2fproducts", ".git"] {
        let (status, _) = flab
            .page()
            .post(&format!("/api/tools/{name}/edit"), None, &body);
        assert!([400, 404].contains(&status), "{name}: {status}");
    }
    assert_eq!(flab.git(&["status", "--porcelain"]), "");
}

#[test]
fn everything_else_stays_as_it_was() {
    let flab = Flab::new();
    let bench = &flab.bench;
    bench.write("flab/notes.md", "one\n");
    bench.write("flab/other.md", "one\n");
    bench.write("flab/tools/cost/readme.md", "mine\n");
    bench.commit("flab");
    bench.write("flab/notes.md", "staged\n");
    bench.write("flab/new.md", "staged\n");
    flab.git(&["add", "notes.md", "new.md"]);
    bench.write("flab/notes.md", "staged and changed\n");
    bench.write("flab/other.md", "changed\n");
    bench.write("flab/untracked.md", "x\n");
    bench.write("flab/tools/cost/more.md", "untracked\n");
    let before = flab.git(&["status", "--porcelain"]);
    let staged = flab.git(&["diff", "--cached"]);

    flab.edit("cost", &flab.save(&cost()));
    flab.edit("cost", &flab.save(&titled("Two")));
    assert_eq!(flab.git(&["status", "--porcelain"]), before);
    assert_eq!(flab.git(&["diff", "--cached"]), staged);
    assert_eq!(flab.read("flab/notes.md"), "staged and changed\n");
    assert_eq!(flab.log()[0].1, ["tools/cost/extension.yaml"]);
    flab.git(&["fsck", "--strict"]);
}

#[test]
fn what_was_changed_by_hand_is_committed_first() {
    let flab = Flab::new();
    flab.edit("cost", &flab.save(&cost()));
    let by_hand = flab.read(FILE).replace("title:", "# By hand\ntitle:");
    flab.bench.write(FILE, &by_hand);
    let history = flab.server.get("/api/tools/cost/changes");
    assert_eq!(history["uncommitted"], true);

    let plan = flab.edit("cost", &flab.save(&titled("Two")));
    assert_eq!(plan["first"], json!(["tools/cost/extension.yaml"]));
    assert_eq!(plan["lost"], json!([]));
    let log = flab.log();
    assert_eq!(log[0].0, "Change the panel cost");
    assert_eq!(log[1].0, "Keep what was changed by hand in cost");
    let kept = flab.git(&["show", "HEAD~1:tools/cost/extension.yaml"]);
    assert_eq!(kept, by_hand.trim_end());
    assert!(flab.read(FILE).contains("# By hand\ntitle: Two\n"));

    // Files that nobody committed yet go into the history before a removal, too.
    flab.bench.write("flab/tools/cost/script.sh", "echo\n");
    flab.edit("cost", &json!({"do": "remove"}));
    assert_eq!(flab.git(&["show", "HEAD~1:tools/cost/script.sh"]), "echo");
    assert!(!flab.bench.path("flab/tools/cost").exists());
}

#[test]
fn a_file_that_changed_meanwhile_is_never_overwritten() {
    let flab = Flab::new();
    flab.edit("cost", &flab.save(&cost()));
    let edit = flab.save(&titled("Mine"));
    let plan = flab.plan("cost", &edit);
    let theirs = flab.read(FILE).replace("Cost by factory", "Theirs");
    flab.bench.write(FILE, &theirs);

    for agree in [None, Some(&plan["agree"])] {
        let (_, answer) = flab.ask("cost", &edit, agree);
        assert_eq!(answer["result"], "changed");
        let diff = answer["diff"].as_str().unwrap();
        assert!(
            diff.contains("-title: Theirs") && diff.contains("+title: Mine"),
            "{diff}"
        );
        assert_eq!(answer["base"], flab.base("cost"));
        assert_eq!(flab.read(FILE), theirs);
    }
    // A plan that was agreed to is only for what it showed.
    let edit = flab.save(&titled("Mine"));
    let plan = flab.plan("cost", &edit);
    let other = flab.save(&titled("Other"));
    let (_, answer) = flab.ask("cost", &other, Some(&plan["agree"]));
    assert_eq!(answer["result"], "plan");
    assert_eq!(flab.read(FILE), theirs);

    // Putting mine over it keeps theirs in the history.
    flab.edit("cost", &edit);
    assert!(
        flab.git(&["show", "HEAD~1:tools/cost/extension.yaml"])
            .contains("Theirs")
    );
}

#[test]
fn a_repository_that_is_not_ready_is_left_alone() {
    let flab = Flab::new();
    flab.edit("cost", &flab.save(&cost()));
    let edit = flab.save(&titled("Two"));
    let git_dir = flab.bench.path("flab/.git");
    let head = flab.git(&["rev-parse", "HEAD"]);

    for (file, what) in [
        ("MERGE_HEAD", "merge"),
        ("CHERRY_PICK_HEAD", "cherry-pick"),
        ("REVERT_HEAD", "revert"),
        ("BISECT_LOG", "bisect"),
    ] {
        fs::write(git_dir.join(file), format!("{head}\n")).unwrap();
        let said = flab.refused("cost", &edit);
        assert!(
            said.contains(&format!("in the middle of a {what}")),
            "{said}"
        );
        let form = flab.server.get("/api/tools/cost/draft");
        assert_eq!(form["blocked"], json!(said));
        fs::remove_file(git_dir.join(file)).unwrap();
    }
    fs::create_dir(git_dir.join("rebase-merge")).unwrap();
    assert!(
        flab.refused("cost", &edit)
            .contains("in the middle of a rebase")
    );
    fs::remove_dir(git_dir.join("rebase-merge")).unwrap();

    flab.git(&["switch", "--quiet", "--detach"]);
    assert!(flab.refused("cost", &edit).contains("on no branch"));
    flab.git(&["switch", "--quiet", "main"]);

    flab.git(&["config", "core.sparseCheckout", "true"]);
    assert!(flab.refused("cost", &edit).contains("sparse"));
    flab.git(&["config", "--unset", "core.sparseCheckout"]);

    // Another Git command is working. Only the last step needs the lock.
    let plan = flab.plan("cost", &edit);
    fs::write(git_dir.join("index.lock"), "").unwrap();
    let (status, answer) = flab.ask("cost", &edit, Some(&plan["agree"]));
    assert_eq!(status, 409);
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("another Git command")
    );
    // It belongs to somebody else.
    assert!(git_dir.join("index.lock").exists());
    fs::remove_file(git_dir.join("index.lock")).unwrap();

    // One of the two contents would get lost.
    flab.bench.write(FILE, "kind: tool\ntitle: Staged\n");
    flab.git(&["add", "."]);
    flab.bench
        .write(FILE, &flab.git(&["show", "HEAD:tools/cost/extension.yaml"]));
    let edit = flab.save(&titled("Two"));
    assert!(flab.refused("cost", &edit).contains("is staged"));
    flab.git(&["restore", "--staged", "."]);

    assert_eq!(flab.git(&["rev-parse", "HEAD"]), head);
    flab.edit("cost", &flab.save(&titled("Two")));
}

#[test]
fn a_file_without_a_way_back_is_refused() {
    let flab = Flab::new();
    flab.bench.write("flab/.gitignore", "# mine\ntools/cost/\n");
    let said = flab.refused("cost", &flab.save(&cost()));
    assert!(
        said.contains("Git ignores tools/cost/extension.yaml"),
        "{said}"
    );
    assert!(
        said.contains("`tools/cost/` in .gitignore, line 2"),
        "{said}"
    );
    fs::remove_file(flab.bench.path("flab/.gitignore")).unwrap();

    // Links lead somewhere else, wherever they are.
    let elsewhere = flab.bench.path("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::create_dir_all(flab.bench.path("flab/tools")).unwrap();
    symlink(&elsewhere, flab.bench.path("flab/tools/cost")).unwrap();
    assert!(
        flab.refused("cost", &flab.save(&cost()))
            .contains("is a link")
    );
    fs::remove_file(flab.bench.path("flab/tools/cost")).unwrap();
    flab.bench.write("elsewhere/extension.yaml", "mine\n");
    fs::create_dir(flab.bench.path("flab/tools/cost")).unwrap();
    symlink(elsewhere.join("extension.yaml"), flab.bench.path(FILE)).unwrap();
    let edit = json!({"do": "save", "draft": cost(), "base": null});
    assert!(flab.refused("cost", &edit).contains("is a link"));
    assert_eq!(flab.read("elsewhere/extension.yaml"), "mine\n");
}

#[test]
fn neither_hooks_nor_signing_run_and_the_plan_says_so() {
    let flab = Flab::new();
    let ran = flab.bench.path("ran");
    let script = format!("#!/bin/sh\necho ran >> '{}'\nexit 1\n", ran.display());
    for hook in [
        "pre-commit",
        "post-commit",
        "reference-transaction",
        "commit-msg",
    ] {
        let path = format!("flab/.git/hooks/{hook}");
        flab.bench.write(&path, &script);
        make_executable(&flab.bench.path(&path));
    }
    flab.bench.write("signer", &script);
    make_executable(&flab.bench.path("signer"));
    let signer = flab.bench.path("signer");
    flab.git(&["config", "commit.gpgSign", "true"]);
    flab.git(&["config", "gpg.program", signer.to_str().unwrap()]);
    let plan = flab.edit("cost", &flab.save(&cost()));
    assert_eq!(plan["notes"].as_array().unwrap().len(), 2, "{plan}");
    assert!(!ran.exists());
}

/// What the repository's settings say isn't the person's own word.
#[test]
fn programs_in_the_settings_of_the_repository_do_not_run() {
    let flab = Flab::new();
    let ran = flab.bench.path("ran");
    let program = format!("touch '{}'; cat", ran.display());
    flab.git(&["config", "core.fsmonitor", &program]);
    flab.git(&["config", "hook.x.event", "reference-transaction"]);
    flab.git(&["config", "hook.x.command", &program]);
    flab.git(&["config", "diff.x.textconv", &program]);
    flab.git(&["config", "filter.x.clean", &program]);
    flab.edit("cost", &flab.save(&cost()));
    assert!(!ran.exists());

    // Nobody can say what a file with this filter would be in Git.
    let attributes = "flab/.git/info/attributes";
    flab.bench.write(attributes, "* diff=x filter=x\n");
    let said = flab.refused("cost", &flab.save(&titled("Two")));
    assert!(said.contains("tools/cost/extension.yaml"), "{said}");
    assert!(said.contains("git config --global"), "{said}");
    let changes = flab.server.get("/api/tools/cost/changes");
    assert_eq!(changes["changes"].as_array().unwrap().len(), 1, "{changes}");
    assert!(!ran.exists());

    // The person's own filter with this name is theirs.
    let clean = "sed s/Two/Three/";
    flab.git(&["config", "--global", "filter.x.clean", clean]);
    flab.edit("cost", &flab.save(&titled("Two")));
    let kept = flab.git(&["cat-file", "-p", "HEAD:tools/cost/extension.yaml"]);
    assert!(kept.contains("Three"), "{kept}");
    assert!(!ran.exists());
}

#[test]
fn settings_that_lead_to_another_folder_are_refused() {
    let flab = Flab::new();
    let other = flab.bench.path("other");
    fs::create_dir(&other).unwrap();
    flab.git(&["config", "core.worktree", other.to_str().unwrap()]);
    let said = flab.refused("cost", &flab.save(&cost()));
    assert!(said.contains("core.worktree"), "{said}");
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
}

/// Agrees to a change that can't be made, and says why.
fn not_done(flab: &Flab, edit: &Value) -> String {
    let plan = flab.plan("cost", edit);
    let (status, answer) = flab.ask("cost", edit, Some(&plan["agree"]));
    assert_eq!(status, 400, "{answer}");
    answer["error"].as_str().unwrap().to_owned()
}

/// Each link leads out of the repository, and is on the way to something that a change writes.
#[test]
fn a_change_is_not_written_through_a_link() {
    let flab = Flab::new();
    let head = flab.git(&["rev-parse", "HEAD"]);
    flab.bench.write("profile", "mine\n");
    fs::create_dir(flab.bench.path("theirs")).unwrap();
    for (name, to) in [
        ("logs/HEAD", "profile"),
        ("logs/refs/heads/main", "profile"),
        ("logs/refs/heads", "theirs"),
        ("refs/heads", "theirs"),
        ("objects/00", "theirs"),
        ("objects/pack", "theirs"),
    ] {
        // Git finds the branch also if its folder is a link.
        flab.git(&["pack-refs", "--all"]);
        let link = flab.bench.path("flab/.git").join(name);
        let aside = flab.bench.path("aside");
        let had_one = fs::rename(&link, &aside).is_ok();
        symlink(flab.bench.path(to), &link).unwrap();
        let said = not_done(&flab, &flab.save(&cost()));
        assert!(said.contains("is a link"), "{name}: {said}");
        assert_eq!(flab.read("profile"), "mine\n", "{name}");
        let theirs = fs::read_dir(flab.bench.path("theirs")).unwrap();
        assert_eq!(theirs.count(), 0, "{name}");
        assert!(!flab.bench.path(FILE).exists(), "{name}");
        fs::remove_file(&link).unwrap();
        if had_one {
            fs::rename(&aside, &link).unwrap();
        }
    }
    assert_eq!(flab.git(&["rev-parse", "HEAD"]), head);
    flab.edit("cost", &flab.save(&cost()));
}

#[test]
fn the_log_of_the_branch_has_only_words_of_flab() {
    let flab = Flab::new();
    flab.edit("cost", &flab.save(&titled("Chosen")));
    for name in ["HEAD", "refs/heads/main"] {
        let log = flab.read(&format!("flab/.git/logs/{name}"));
        let last = log.lines().last().unwrap();
        let (who, reason) = last.split_once('\t').unwrap();
        assert!(who.contains(" Flab <flab@localhost> "), "{name}: {last}");
        assert_eq!(reason, "flab", "{name}: {last}");
    }
    // The commit is the person's.
    let who = flab.git(&["log", "-1", "--format=%an %cn"]);
    assert_eq!(who, "Someone Someone");
}

/// It has settings of its own, and Git would go by them to see what changed in there.
#[test]
fn programs_in_the_settings_of_a_repository_inside_do_not_run() {
    let flab = Flab::new();
    flab.edit("cost", &flab.save(&cost()));
    let inside = "flab/tools/cost/inside";
    flab.bench.write(&format!("{inside}/a"), "a\n");
    flab.bench.git(inside, &["init", "--quiet"]);
    flab.bench.commit(inside);
    flab.bench.commit("flab");
    let ran = flab.bench.path("ran");
    let program = format!("touch '{}'; cat", ran.display());
    let set = ["config", "filter.x.clean", &program];
    flab.bench.git(inside, &set);
    flab.bench
        .write(&format!("{inside}/.git/info/attributes"), "* filter=x\n");
    flab.bench.write(&format!("{inside}/a"), "b\n");

    for path in [
        "/api/tools",
        "/api/tools/cost/draft",
        "/api/tools/other/draft",
        "/api/tools/cost/changes",
    ] {
        flab.server.get(path);
        assert!(!ran.exists(), "{path}");
    }
    for tool in ["cost", "other"] {
        let edit = json!({"do": "save", "draft": titled("Two"), "base": flab.base(tool)});
        let (_, answer) = flab.ask(tool, &edit, None);
        flab.ask(tool, &edit, Some(&answer["plan"]["agree"]));
        assert!(!ran.exists(), "{tool}: {answer}");
    }
    // Git itself does start it, so the test can tell.
    flab.git(&["status", "--porcelain"]);
    assert!(ran.exists());
}

fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_new_repository_and_one_inside_another_work() {
    let bench = Bench::simple();
    fs::remove_dir_all(bench.path("flab/.git")).unwrap();
    let flab = Flab::of(bench);
    let said = flab.refused("cost", &flab.save(&cost()));
    assert!(said.contains("Run `git init` in"), "{said}");
    flab.git(&["init", "--quiet", "--initial-branch=main"]);
    flab.edit("cost", &flab.save(&cost()));
    assert_eq!(flab.log().len(), 1);
    assert_eq!(flab.log()[0].1, ["tools/cost/extension.yaml"]);

    // Now a folder of a bigger one, whose name has special characters for Git.
    let bench = Bench::simple();
    fs::remove_dir_all(bench.path("flab/.git")).unwrap();
    fs::create_dir(bench.path("big")).unwrap();
    fs::rename(bench.path("flab"), bench.path("big/[l]*b é")).unwrap();
    bench.git("big", &["init", "--quiet", "--initial-branch=main"]);
    bench.commit("big");
    bench.settings(&json!({"flab_repository": bench.path("big/[l]*b é")}));
    let mut flab = Flab::of(bench);
    flab.top = "big";
    flab.edit("cost", &flab.save(&cost()));
    flab.edit("cost", &flab.save(&titled("Two")));
    let changes = flab.server.get("/api/tools/cost/changes");
    assert_eq!(changes["changes"].as_array().unwrap().len(), 2);
    flab.edit(
        "cost",
        &json!({"do": "go_back", "commit": changes["changes"][1]["commit"]}),
    );
    assert_eq!(flab.git(&["status", "--porcelain"]), "");
    flab.edit("cost", &json!({"do": "remove"}));
    assert_eq!(
        flab.server.get("/api/removed-tools")["tools"],
        json!(["cost"])
    );
}

#[test]
fn nobody_is_made_up_as_the_author() {
    let bench = Bench::simple();
    bench.commit("flab");
    let ui = bench.ui();
    let empty = [
        "GIT_AUTHOR_NAME",
        "GIT_AUTHOR_EMAIL",
        "GIT_COMMITTER_NAME",
        "GIT_COMMITTER_EMAIL",
    ];
    let empty = empty.map(|name| (name, ""));
    let server = bench.serve_in(&["--ui", &ui], &empty);
    let page = Page::open(&bench, &server);
    let body = json!({"edit": {"do": "save", "draft": cost(), "base": null}});
    let (status, answer) = page.post("/api/tools/cost/edit", None, &body);
    assert_eq!(status, 409, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("who you are"));
}

#[test]
fn a_preview_is_the_same_as_the_saved_panel() {
    let flab = Flab::new();
    let look = |draft: &Value| {
        let path = "/api/tools/cost/preview";
        let (status, answer) = flab.page().post(path, None, &json!({"draft": draft}));
        assert_eq!(status, 200, "{answer}");
        answer
    };
    let preview = look(&cost());
    assert_eq!(preview["mistakes"], json!([]));
    assert!(!flab.bench.path("flab/tools").exists());
    assert_eq!(tool(&flab.server, "cost"), Value::Null);
    flab.edit("cost", &flab.save(&cost()));
    assert_eq!(preview["text"], json!(flab.read(FILE)));
    let saved = ready(&flab.server, "cost");
    // The version stands for every byte of what was built.
    assert_eq!(preview["tool"], saved);

    let mut wrong = cost();
    wrong["query"]["group"] = json!("factroy");
    let preview = look(&wrong);
    assert_eq!(preview["tool"], Value::Null);
    assert_eq!(preview["mistakes"][0]["path"], json!(["query", "group"]));
    assert_eq!(preview["mistakes"][0]["fix"], "Did you mean `factory`?");
    let (status, _) = flab.ask("cost", &flab.save(&wrong), None);
    assert_eq!(status, 400);
}

#[test]
fn a_command_in_a_preview_asks_once_for_the_preview_and_the_panel() {
    let flab = Flab::new();
    let draft = json!({
        "kind": "tool",
        "title": "Pods",
        "commands": {"pods": ["echo", "[{\"name\": \"a\"}]"]},
        "query": {"from": "pods"},
        "show": {"list": {"title": "name"}},
    });
    let (_, preview) = flab
        .page()
        .post("/api/tools/pods/preview", None, &json!({"draft": draft}));
    let version = &preview["tool"]["version"];
    assert!(version.is_string(), "{preview}");
    let path = |what| format!("/api/tools/pods/commands/pods/{what}");
    let body = json!({"values": {}, "preview": version});
    let (_, asked) = flab.page().post(&path("run"), None, &body);
    assert_eq!(asked["result"], "asks", "{asked}");
    let allow = json!({"content": asked["question"]["content"], "preview": version});
    assert_eq!(
        flab.page()
            .post(&path("allow"), Some("local/pods"), &allow)
            .0,
        403
    );
    assert_eq!(flab.page().post(&path("allow"), None, &allow).0, 200);
    let (_, ran) = flab.page().post(&path("run"), None, &body);
    assert_eq!(ran["output"], "[{\"name\": \"a\"}]\n");

    flab.edit("pods", &json!({"do": "save", "draft": draft, "base": null}));
    assert_eq!(ready(&flab.server, "pods")["allowed"], json!(["pods"]));
    let ran = flab.server.post(&path("run"), &json!({"values": {}}));
    assert_eq!(ran["result"], "done");
}

/// The page makes a preview of the form again and again while somebody writes in it.
#[test]
fn a_half_written_command_never_runs_with_the_yes_to_the_tool() {
    let flab = Flab::new();
    let draft = |words: &[&str]| {
        json!({
            "kind": "tool",
            "title": "Pods",
            "commands": {"pods": words},
            "query": {"from": "pods"},
            "show": {"list": {"title": "name"}},
        })
    };
    let path = |what| format!("/api/tools/pods/commands/pods/{what}");
    let run = |words: &[&str]| {
        let look = json!({"draft": draft(words)});
        let (_, preview) = flab.page().post("/api/tools/pods/preview", None, &look);
        let version = preview["tool"]["version"].clone();
        let body = json!({"values": {}, "preview": version});
        let (status, ran) = flab.page().post(&path("run"), None, &body);
        assert_eq!(status, 200, "{ran}");
        (version, ran, preview["tool"]["allowed"].clone())
    };
    let allow = |(version, asked, _): &(Value, Value, Value)| {
        let body = json!({"content": asked["question"]["content"], "preview": version});
        assert_eq!(flab.page().post(&path("allow"), None, &body).0, 200);
    };
    allow(&run(&["echo", "[]"]));
    assert_eq!(run(&["echo", "[]"]).1["result"], "done");
    flab.edit(
        "pods",
        &json!({"do": "save", "draft": draft(&["echo", "[]"]), "base": null}),
    );
    ready(&flab.server, "pods");

    // The tool may run whatever its command becomes, but not while somebody still writes it.
    let half = run(&["echo", "[1]"]);
    assert_eq!((&half.1["result"], &half.2), (&json!("asks"), &json!([])));
    let saved = run(&["echo", "[]"]);
    assert_eq!(
        (&saved.1["result"], &saved.2),
        (&json!("done"), &json!(["pods"]))
    );
    // Only what was on the screen is allowed, and once is enough.
    allow(&half);
    assert_eq!(run(&["echo", "[1]"]).1["result"], "done");
    assert_eq!(run(&["echo", "[1, 2]"]).1["result"], "asks");
    // Taking it back is for both.
    assert_eq!(flab.page().post(&path("withdraw"), None, &json!({})).0, 200);
    assert_eq!(run(&["echo", "[1]"]).1["result"], "asks");
    assert_eq!(run(&["echo", "[]"]).1["result"], "asks");
}

#[test]
fn a_panel_turns_into_code_that_flab_can_build() {
    let flab = Flab::new();
    let mut draft = cost();
    draft["show"] = json!({"line": {"format": "money", "empty": "It's \"nothing\" \u{200b}yet"}});
    draft["query"]["group"] = json!({"started": "day"});
    draft["query"]["since"] = json!("7d");
    flab.edit("cost", &flab.save(&draft));
    let commented = format!("# Why\n{}", flab.read(FILE));
    flab.bench.write(FILE, &commented);
    let plan = flab.edit("cost", &json!({"do": "to_code", "base": flab.base("cost")}));
    assert_eq!(plan["lost"], json!([]));
    assert_eq!(
        flab.read(FILE),
        "# Why\nkind: tool\ntitle: Cost by factory\ninputs: { product: flab/product }\nreads: [flab/run]\n"
    );
    assert_eq!(
        flab.read("flab/tools/cost/main.ts"),
        r#"import { panel } from '@forkline/flab-tool/panel'

await panel({
  title: 'Cost by factory',
  inputs: { product: 'flab/product' },
  query: {
    from: 'flab/run',
    where: { product: ['{product}'] },
    since: '7d',
    group: { started: 'day' },
    measure: { sum: 'cost' },
  },
  show: { line: { format: 'money', empty: 'It\'s "nothing" \u200byet' } },
})
"#
    );
    wait_for(&flab.server, "cost", "code", |tool| {
        tool["panel"] == false && tool["problems"] == json!([]) && tool["version"].is_string()
    });
    // Flab can't see the block of a tool with code, so a board says that it needs room.
    let work = json!({
        "kind": "tool", "title": "Work", "query": {"from": "flab/work"}, "show": "board",
    });
    flab.edit(
        "work",
        &json!({"do": "save", "draft": work, "base": flab.base("work")}),
    );
    flab.edit("work", &json!({"do": "to_code", "base": flab.base("work")}));
    let file = flab.read("flab/tools/work/extension.yaml");
    assert!(file.contains("\nwide: true\n"), "{file}");
    let form = flab.server.get("/api/tools/cost/draft");
    assert_eq!(form["code"], true);
    let changes = flab.server.get("/api/tools/cost/changes");
    flab.edit(
        "cost",
        &json!({"do": "go_back", "commit": changes["changes"][1]["commit"]}),
    );
    assert_eq!(flab.read(FILE), commented);
    assert!(!flab.bench.path("flab/tools/cost/main.ts").exists());
}

#[test]
fn a_copy_takes_the_place_of_the_original_until_it_is_removed() {
    let bench = Bench::simple();
    bench.commit("flab");
    bench.write("ui/tools/runs/src/main.ts", "document.title = 'Runs'\n");
    bench.write("ui/tools/runs/copy/README.md", "Yours\n");
    let flab = Flab::of(bench);
    let host = format!("localhost:{}", flab.server.port());
    let original = || {
        let tools: Value =
            serde_json::from_str(&flab.server.file(&host, "/tools.json").body).unwrap();
        tools[0]["original"].clone()
    };
    assert!(original().is_string());

    let plan = flab.edit("runs", &json!({"do": "copy"}));
    assert_eq!(plan["commits"], json!(["Copy Flab's tool runs"]));
    assert_eq!(plan["files"].as_array().unwrap().len(), 3);
    let copy = ready(&flab.server, "runs");
    assert_eq!(copy["from"], "repository");
    assert_eq!(copy["original"], original());
    assert!(
        flab.refused("runs", &json!({"do": "copy"}))
            .contains("already have")
    );

    // Flab has a newer one, and the copy still says which one it is from.
    flab.bench
        .write("ui/tools/runs/src/main.ts", "document.title = 'New'\n");
    assert_ne!(tool(&flab.server, "runs")["original"], original());
    assert_eq!(
        flab.read("flab/tools/runs/main.ts"),
        "document.title = 'Runs'\n"
    );

    flab.bench.write("flab/.gitignore", "node_modules\n");
    flab.bench
        .write("flab/tools/runs/node_modules/x/index.js", "x\n");
    let plan = flab.edit("runs", &json!({"do": "remove"}));
    assert_eq!(plan["stays"], json!(["tools/runs/node_modules/"]));
    assert!(
        flab.bench
            .path("flab/tools/runs/node_modules/x/index.js")
            .exists()
    );
    assert_eq!(tool(&flab.server, "runs"), Value::Null);

    let changes = flab.server.get("/api/tools/runs/changes");
    flab.edit(
        "runs",
        &json!({"do": "go_back", "commit": changes["changes"][1]["commit"]}),
    );
    assert_eq!(ready(&flab.server, "runs")["original"], copy["original"]);

    // Something else with the same name doesn't take its place.
    flab.edit("runs", &json!({"do": "remove"}));
    flab.bench.write(
        "flab/tools/runs/extension.yaml",
        "kind: tool\ntitle: Else\n",
    );
    flab.bench
        .write("flab/tools/runs/main.ts", "document.title = 'Else'\n");
    assert_eq!(ready(&flab.server, "runs")["original"], Value::Null);
}
