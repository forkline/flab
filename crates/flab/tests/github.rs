//! Flab's connector for GitHub, asked as Flab asks it, with a `gh` that prints what a file says. No
//! test reaches GitHub or uses a real `gh`.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::Duration;

use flab_build::Builder;
use flab_core::tickets::Printed;
use flab_extension::{Code, Host, Job, Limits, Programs, Reach, Settings};
use flab_factory::{By, Connector};
use serde_json::{Map, Value, json};

/// Asks the connector about these issues, and gives what Flab keeps of each.
async fn ask(team: &str, issues: &[Value]) -> Vec<Map<String, Value>> {
    asked("issues", team, issues).await
}

/// `gh` answers every question with these.
async fn asked(give: &str, team: &str, issues: &[Value]) -> Vec<Map<String, Value>> {
    let flab = env!("CARGO_BIN_EXE_flab");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors/github");
    let connector = Connector::load(&folder).unwrap();
    let By::Code { main, .. } = &connector.provides["flab/ticket"].by else {
        panic!("it is code");
    };
    let out = tempfile::tempdir().unwrap();
    Builder::new(vec![flab.into(), "build-tool".into()])
        .build_connector(&folder, main, Some(out.path()))
        .await
        .unwrap();

    let search = json!({
        "issueCount": issues.len(), "pageInfo": { "hasNextPage": false, "endCursor": "" },
        "nodes": issues,
    });
    let answer = json!({"data": {"viewer": {"login": "ana"}, "search": search}});
    fs::write(out.path().join("answer"), answer.to_string()).unwrap();
    let gh = out.path().join("gh");
    fs::write(&gh, "#!/bin/sh\nexec /bin/cat answer\n").unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o700)).unwrap();

    let by_person = [
        ("filter", "is:open"),
        ("give", give),
        ("projects", "no"),
        ("team", team),
    ];
    let settings = Settings {
        by_person: by_person
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        by_author: BTreeMap::new(),
    };
    let job = Job {
        code: Code::TypeScript {
            code: fs::read_to_string(out.path().join("main.js")).unwrap(),
            map: None,
        },
        give: "flab/ticket".to_owned(),
        reach: Reach::new(&connector.talks_to, &settings).unwrap(),
        settings,
        secrets: Vec::new(),
        changes: false,
        programs: Programs {
            found: BTreeMap::from([("gh".to_owned(), gh)]),
            folder: out.path().to_owned(),
            environment: Vec::new(),
        },
        limits: Limits {
            time: Duration::from_secs(120),
            output: 16_000_000,
            ..Limits::default()
        },
        kept: None,
        about: None,
        find: Vec::new(),
        change: None,
    };
    let host = Host::new(vec![flab.into(), "sandbox".into()]);
    let mut printed = Printed::default();
    let finished = host.ask(&job, |line| printed.line(line)).await;
    assert!(finished.end.is_ok(), "{:?} {}", finished.end, finished.log);
    assert_eq!(printed.wrong, []);
    printed.tickets.into_iter().map(|it| it.data).collect()
}

/// Something that somebody wrote: `login` is nothing for an account that was deleted.
fn written(login: Option<&str>, association: &str, day: u64) -> Value {
    let kind = if login == Some("stale") {
        "Bot"
    } else {
        "User"
    };
    json!({
        "author": login.map(|login| json!({"login": login, "__typename": kind})),
        "authorAssociation": association,
        "createdAt": format!("2026-12-{day:02}T10:00:00Z"),
    })
}

fn issue(number: u64, opening: Value, comments: &[Value], count: usize) -> Value {
    let mut issue = opening;
    let more = json!({
        "number": number, "title": "T", "url": format!("https://example.com/{number}"),
        "state": "OPEN", "updatedAt": "2026-12-23T09:00:00Z",
        "repository": {"nameWithOwner": "acme/shop"}, "labels": {"nodes": []},
        "assignees": {"nodes": []},
        "comments": {"totalCount": count, "nodes": comments},
    });
    for (name, value) in more.as_object().unwrap() {
        issue[name] = value.clone();
    }
    issue
}

const FACTS: [&str; 9] = [
    "type",
    "author",
    "opened",
    "from",
    "last_from",
    "last_by",
    "last_at",
    "answered",
    "unanswered_since",
];

#[tokio::test]
async fn an_issue_says_who_wrote_and_only_what_was_seen() {
    let at = |day: u64| format!("2026-12-{day:02}T10:00:00Z");
    let out = || written(Some("out"), "NONE", 1);
    let says = |login, association, day| written(login, association, day);
    let ten: Vec<_> = (2..=11).map(|day| says(Some("out"), "NONE", day)).collect();
    let bot_last = [
        says(Some("noor"), "NONE", 2),
        says(Some("out"), "NONE", 3),
        says(Some("stale"), "NONE", 4),
    ];
    let mut no_comments = issue(9, out(), &[], 0);
    no_comments.as_object_mut().unwrap().remove("comments");
    let issues = [
        issue(1, out(), &[], 0),
        issue(2, out(), &bot_last, 3),
        issue(3, out(), &ten, 10),
        // More than the ten that were looked at.
        issue(4, out(), &ten, 11),
        issue(5, says(None, "NONE", 1), &[], 0),
        issue(6, out(), &[says(None, "NONE", 2)], 1),
        issue(
            7,
            says(Some("stale"), "NONE", 1),
            &[says(Some("kim"), "MEMBER", 2)],
            1,
        ),
        issue(
            8,
            says(Some("ana"), "OWNER", 1),
            &[says(Some("out"), "NONE", 2), Value::Null],
            2,
        ),
        no_comments,
    ];
    let of: Vec<Value> = ask("Noor", &issues)
        .await
        .into_iter()
        .map(|data| {
            let said = data.into_iter();
            Value::Object(
                said.filter(|(name, _)| FACTS.contains(&name.as_str()))
                    .collect(),
            )
        })
        .collect();
    let outside = |more: Value| {
        let mut all = json!({"type": "issue", "author": "out", "opened": at(1), "from": "outside"});
        for (name, value) in more.as_object().unwrap() {
            all[name] = value.clone();
        }
        all
    };
    let last = |day| json!({"last_from": "outside", "last_by": "out", "last_at": at(day)});
    let and = |day, more: Value| {
        let mut all = outside(last(day));
        for (name, value) in more.as_object().unwrap() {
            all[name] = value.clone();
        }
        all
    };
    assert_eq!(
        of[0],
        outside(json!({"answered": "no", "unanswered_since": at(1)}))
    );
    // A bot wrote last, and before the one from outside one of the team by name.
    assert_eq!(
        of[1],
        and(3, json!({"answered": "yes", "unanswered_since": at(3)}))
    );
    assert_eq!(
        of[2],
        and(11, json!({"answered": "no", "unanswered_since": at(1)}))
    );
    assert_eq!(of[3], and(11, json!({"unanswered_since": at(2)})));
    // Nobody knows who a deleted account was.
    let unknown = json!({"type": "issue", "opened": at(1), "answered": "no"});
    assert_eq!(of[4], unknown);
    assert_eq!(of[5], outside(json!({})));
    assert_eq!(
        of[6],
        json!({
            "type": "issue", "author": "stale", "opened": at(1), "from": "bot", "answered": "yes",
            "last_from": "team", "last_by": "kim", "last_at": at(2),
        })
    );
    // One that may not be seen could be anybody's.
    assert_eq!(
        of[7],
        json!({"type": "issue", "author": "ana", "opened": at(1), "from": "you"})
    );
    assert_eq!(of[8], outside(json!({})));
}

/// A review, which is a word too. One that isn't submitted has no time.
fn review(login: &str, association: &str, state: &str, day: Option<u64>) -> Value {
    let mut review = written(Some(login), association, day.unwrap_or(1));
    review["state"] = json!(state);
    review["submittedAt"] = json!(day.map(|day| format!("2026-12-{day:02}T10:00:00Z")));
    review
}

#[tokio::test]
async fn a_pull_request_is_a_ticket_with_itself_as_its_change() {
    let mut whole = written(Some("out"), "NONE", 1);
    let fields = json!({
        "number": 7, "title": "Round it", "url": "https://example.com/pull/7",
        "pullState": "OPEN", "isDraft": false, "updatedAt": "2026-12-23T09:00:00Z",
        "body": "Closes #3", "repository": {"nameWithOwner": "acme/shop"},
        "labels": {"nodes": []}, "assignees": {"nodes": []}, "milestone": null,
        "headRefName": "claude/round", "headRepository": {"nameWithOwner": "out/shop"},
        "reviewDecision": "REVIEW_REQUIRED", "viewerDidAuthor": false,
        "reviewRequests": {"nodes": [{"requestedReviewer": {"login": "ana"}}]},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": null}}]},
        "closingIssuesReferences": {"nodes": [{"number": 3, "repository": {"nameWithOwner": "acme/shop"}}]},
        "comments": {"totalCount": 1, "nodes": [written(Some("out"), "NONE", 4)]},
        "reviews": {"totalCount": 2, "nodes": [
            review("kim", "MEMBER", "COMMENTED", Some(2)),
            review("ana", "OWNER", "PENDING", None),
        ]},
    });
    for (name, value) in fields.as_object().unwrap() {
        whole[name] = value.clone();
    }
    // Its branch is gone, only the last of many reviews came, and GitHub said no review is needed.
    let mut less = whole.clone();
    less["number"] = json!(8);
    less["url"] = json!("https://example.com/pull/8");
    less["pullState"] = json!("MERGED");
    less["headRepository"] = json!(null);
    less["reviewDecision"] = json!(null);
    less["closingIssuesReferences"] = json!({"nodes": []});
    less["reviews"] =
        json!({"totalCount": 30, "nodes": [review("out", "NONE", "COMMENTED", Some(5))]});
    let found = asked("pull requests", "", &[whole, less]).await;

    let one = &found[0];
    assert_eq!(one["type"], "change");
    assert_eq!(one["state"], "open");
    assert_eq!(one["branch"], "claude/round");
    assert_eq!(one["branch_repository"], "out/shop");
    assert_eq!(one["closes"], json!(["acme/shop#3"]));
    // The team answered in a review, and the one from outside wrote after that.
    assert_eq!(one["answered"], "yes");
    assert_eq!(one["last_from"], "outside");
    assert_eq!(one["unanswered_since"], "2026-12-04T10:00:00Z");
    assert_eq!(
        one["changes"],
        json!([{"id": "acme/shop#7", "url": "https://example.com/pull/7", "state": "open",
            "draft": false, "review": "waiting", "checks": "none", "mine": false, "asks_me": true}])
    );
    let other = &found[1];
    assert_eq!(other["state"], "closed");
    assert_eq!(other["reason"], "done");
    assert_eq!(other["closes"], json!([]));
    assert_eq!(other.get("branch_repository"), None);
    assert_eq!(other["changes"][0].get("review"), None);
    // Not all reviews came, so nobody can say that the team never wrote.
    assert_eq!(other.get("answered"), None);
    assert_eq!(other["last_from"], "outside");
}
