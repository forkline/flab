//! Flab's connector for Forkline, asked as Flab asks it, with a fake Forkline on this computer that
//! answers in the shapes of the public OpenAPI file. The tokens are made up, and no test reaches
//! another computer.

#[path = "forkline/about.rs"]
mod about;
#[path = "forkline/changes.rs"]
mod changes;
mod elsewhere;
#[path = "forkline/review.rs"]
mod review;
#[path = "forkline/routines.rs"]
mod routines;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use elsewhere::{Asked, Flab, Said, Server, agent, ok, path, said};
use flab_core::tools::Agents;
use serde_json::{Value, json};

const TOKEN: &str = "made-up-write-0123456789";
const CONNECTOR: &str = include_str!("../../../connectors/forkline/extension.yaml");
const ABOUT: &str = include_str!("../../../connectors/forkline/about.ts");
const CHANGE: &str = include_str!("../../../connectors/forkline/change.ts");
const TYPES: &str = include_str!("../../../connectors/forkline/forkline.ts");
const MAIN: &str = include_str!("../../../connectors/forkline/main.ts");
const ROUTINES: &str = include_str!("../../../connectors/forkline/routines.ts");

#[derive(Default)]
struct Fake {
    /// As the list has them. `detail` holds what only the run alone says.
    runs: Vec<Value>,
    detail: BTreeMap<String, Value>,
    workers: BTreeMap<String, Vec<Value>>,
    tasks: BTreeMap<String, Value>,
    events: Vec<Value>,
    entries: Vec<Value>,
    more_runners: bool,
    /// What was written to each run, the oldest first, and the turn of each key and question.
    turns: BTreeMap<String, Vec<Value>>,
    known: BTreeMap<String, String>,
    /// How many seconds its clock is ahead, if it says its time.
    ahead: i64,
    routines: Vec<Value>,
    /// The starts and the tasks of each routine, by its id.
    starts: BTreeMap<String, Vec<Value>>,
    routine_tasks: BTreeMap<String, Vec<Value>>,
    /// What an address answers instead, by the start of its path.
    instead: Vec<(&'static str, Said)>,
}

impl Fake {
    fn answer(&mut self, asked: &Asked) -> Said {
        let mut said = self.what(asked);
        if self.ahead != 0 {
            let at = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(self.ahead);
            let date = jiff::fmt::rfc2822::DateTimePrinter::new();
            let date = date.timestamp_to_rfc9110_string(&at).unwrap();
            said.headers.push(("date", date));
        }
        said
    }

    fn what(&mut self, asked: &Asked) -> Said {
        let found = self
            .instead
            .iter()
            .find(|(path, _)| asked.path.starts_with(path));
        if let Some((_, said)) = found {
            return said.clone();
        }
        let missing = || said(404, r#"{"error":"Not found","code":"NOT_FOUND"}"#);
        let states = |name: &str| asked.query.get(name).cloned().unwrap_or_default();
        let parts: Vec<_> = asked.path.split('/').skip(2).collect();
        if asked.method == "POST" {
            return match parts[..] {
                ["foreman-runs", id, what] => self.change(id, what, &asked.body),
                _ => missing(),
            };
        }
        match parts[..] {
            ["routines"] => ok(&json!({ "routines": self.routines })),
            ["routines", id, "runs"] => {
                ok(&json!({ "runs": self.starts.get(id).cloned().unwrap_or_default() }))
            }
            ["routines", id, "tasks"] => {
                ok(&json!({ "tasks": self.routine_tasks.get(id).cloned().unwrap_or_default() }))
            }
            ["foreman-runs", id, "turns"] => {
                let turns = self.turns.get(id).cloned().unwrap_or_default();
                let from = states("cursor").parse().unwrap_or(0);
                let to = turns.len().min(from + 100);
                let next = (to < turns.len()).then(|| to.to_string());
                ok(&json!({ "turns": &turns[from..to], "next_cursor": next }))
            }
            ["foreman-runs"] => {
                let wanted = states("state");
                let of = |run: &&Value| wanted.split(',').any(|state| run["state"] == state);
                let mut listed: Vec<_> = self.runs.iter().filter(of).cloned().collect();
                // As the OpenAPI file says: only the run itself names its foreman.
                for run in &mut listed {
                    if let Some(run) = run.as_object_mut() {
                        run.remove("foreman");
                    }
                }
                ok(&json!({ "runs": listed }))
            }
            ["foreman-runs", id] => match self.runs.iter().find(|run| run["id"] == id) {
                Some(run) => ok(&merged(run.clone(), self.detail.get(id))),
                None => missing(),
            },
            ["foreman-runs", id, "workers"] => {
                let all = self.workers.get(id).cloned().unwrap_or_default();
                let some: Vec<_> = all.iter().take(200).collect();
                ok(&json!({ "workers": some, "total": all.len() }))
            }
            ["tasks", id] => self.tasks.get(id).map_or_else(missing, ok),
            ["events"] => {
                // The cursor is how many were handed over.
                let from = states("cursor").parse().unwrap_or(0);
                let to = self.events.len().min(from + 200);
                let mut page = json!({"events": &self.events[from..to], "truncated": false});
                // Without a cursor and with nothing yet, there is none.
                if to > 0 {
                    page["next_cursor"] = json!(to.to_string());
                }
                ok(&page)
            }
            ["runners", id] if id != "list" => self
                .entries
                .iter()
                .find(|entry| entry["id"] == id)
                .map_or_else(missing, |entry| ok(&entry["runner"])),
            ["runners", "list"] => {
                let wanted = states("status");
                let entries: Vec<_> = self
                    .entries
                    .iter()
                    .filter(|entry| wanted.is_empty() || entry["status"] == wanted.as_str())
                    .collect();
                let more = self.more_runners;
                ok(&json!({ "entries": entries, "has_more": more, "page": 1, "per_page": 100 }))
            }
            _ => missing(),
        }
    }
}

fn merged(mut one: Value, more: Option<&Value>) -> Value {
    for (name, value) in more.and_then(Value::as_object).into_iter().flatten() {
        one[name] = value.clone();
    }
    one
}

/// A time so many hours ago.
fn ago(hours: i64) -> String {
    let now = jiff::Timestamp::now();
    (now - jiff::SignedDuration::from_hours(hours)).to_string()
}

fn run(id: &str, state: &str, more: Value) -> Value {
    let run = json!({
        "id": id, "title": format!("Run {id}"), "state": state, "state_since": ago(1),
        "created_at": ago(3), "repository": {"id": "r1", "full_name": "acme/shop", "provider": "github"},
        "routine": {"name": "Foreman"},
        "counts": {"queued": 0, "starting": 0, "running": 0, "on_hold": 0, "finished": 0,
            "failed": 0, "cancelled": 0},
    });
    merged(run, Some(&more))
}

fn worker(id: &str, status: &str, more: Value) -> Value {
    let worker = json!({
        "task_id": id, "first_task_id": id, "title": format!("Worker {id}"), "status": status,
        "turns": 1, "read_by_foreman": false,
    });
    merged(worker, Some(&more))
}

fn task(id: &str, status: &str, more: Value) -> Value {
    let done = matches!(status, "completed" | "failed" | "cancelled");
    let task = json!({
        "task_id": id, "status": status, "origin": "mcp", "repository_id": "r1",
        "created_at": ago(3), "completed_at": done.then(|| ago(1)), "attempt_count": 1,
    });
    merged(task, Some(&more))
}

fn event(kind: &str, task: &str, more: Value) -> Value {
    let event = json!({
        "id": format!("e-{task}-{kind}"), "type": kind, "occurred_at": ago(1), "task_id": task,
        "origin": "mcp", "outcome": {},
    });
    merged(event, Some(&more))
}

fn queued(task: &str, title: &str) -> Value {
    json!({
        "id": task, "kind": "queued", "status": "queued", "repository_id": "r1",
        "repository_owner": "acme", "repository_name": "shop", "created_at": ago(1),
        "queued": {"task_id": task, "title": title, "wait_reason": "queued"},
    })
}

fn runner(id: &str, status: &str, more: Value) -> Value {
    let runner = json!({
        "id": id, "name": format!("Runner {id}"), "status": status, "source": "autonomous",
        "repository_id": "r1", "created_at": ago(2), "started_at": ago(2),
    });
    json!({
        "id": id, "kind": "runner", "status": status, "repository_id": "r1",
        "repository_owner": "acme", "repository_name": "shop", "created_at": ago(2),
        "runner": merged(runner, Some(&more)),
    })
}

/// Flab with the connector as it comes with Flab, but for the address of its server.
struct Bench {
    flab: Flab,
    server: Server,
    fake: Arc<Mutex<Fake>>,
}

impl Bench {
    async fn new(fake: Fake) -> Self {
        Self::changed(fake, |_, _| {}).await
    }

    async fn changed(fake: Fake, change: impl FnOnce(&mut String, &mut String)) -> Self {
        let fake = Arc::new(Mutex::new(fake));
        let answers = fake.clone();
        let server = Server::new(move |asked| answers.lock().unwrap().answer(asked));
        let flab = Flab::new();
        let (mut about, mut main) = (CONNECTOR.to_owned(), MAIN.to_owned());
        let real = "const API = 'https://api.forkline.dev/v1'";
        assert!(main.contains(real));
        main = main.replace(real, &format!("const API = '{}/v1'", server.url));
        about = about.replace("\"https://api.forkline.dev\"", "\"{server}\"");
        about = about.replace("settings:\n", "settings:\n  server: { title: Server }\n");
        change(&mut about, &mut main);
        for (file, text) in [
            ("extension.yaml", about.as_str()),
            ("main.ts", &main),
            ("routines.ts", ROUTINES),
            ("about.ts", ABOUT),
            ("change.ts", CHANGE),
            ("forkline.ts", TYPES),
        ] {
            flab.write(&format!("connectors/forkline/{file}"), text);
        }
        let token = path(&flab.token("token", TOKEN));
        let settings = json!({"server": server.url, "token": token});
        flab.connect("fl", "forkline", "Forkline", &settings).await;
        Self { flab, server, fake }
    }

    fn fake(&self) -> MutexGuard<'_, Fake> {
        self.fake.lock().unwrap()
    }

    async fn look(&self) -> Agents {
        self.flab.look(true).await
    }

    /// Looks, and says what that asked for, without the address in front.
    async fn cost(&self) -> (Agents, Vec<String>) {
        let before = self.server.asked().len();
        let look = self.look().await;
        let asked = self.server.asked().split_off(before);
        let paths = asked.iter().map(|one| one.path["/v1/".len()..].to_owned());
        (look, paths.collect())
    }
}

/// Without the time of the look.
fn unseen(mut agents: Vec<Value>) -> Vec<Value> {
    for one in &mut agents {
        one.as_object_mut().unwrap().remove("seen");
    }
    agents
}

/// How many of these begin so.
fn of(paths: &[String], start: &str) -> usize {
    paths.iter().filter(|path| path.starts_with(start)).count()
}

/// What Flab says about the connection.
fn connection(look: &Agents) -> Value {
    serde_json::to_value(&look.connections[0]).unwrap()
}

fn ids(look: &Agents) -> Vec<&str> {
    let ids = look.agents.iter().map(|one| one["id"].as_str().unwrap());
    let mut ids: Vec<_> = ids.collect();
    ids.sort_unstable();
    ids
}

#[tokio::test(flavor = "multi_thread")]
async fn the_connector_inside_flab_names_its_one_server_and_the_token_file() {
    let flab = Flab::new();
    let token = path(&flab.token("token", TOKEN));
    let read = path(&flab.token("read", "made-up-read-0123456789"));
    let settings = json!({"token": token, "read_token": read});
    let asked = flab.connect("fl", "forkline", "Forkline", &settings).await;
    let says = asked["says"].to_string();
    for part in [
        "It talks to: https://api.forkline.dev.",
        &token,
        &read,
        "GET and HEAD",
        "Flab also reads what starts by itself there, such as your routines",
    ] {
        assert!(says.contains(part), "{says}");
    }
    // Each request that changes something, with everything in it, and the code that asks for it.
    for part in [
        "only when you press a button",
        "The connector decides what you see there",
        "POST https://api.forkline.dev/v1/foreman-runs/{id}/answer with question_id, text",
        "POST https://api.forkline.dev/v1/foreman-runs/{id}/reply with text, idempotency_key",
        "POST https://api.forkline.dev/v1/foreman-runs/{id}/wake\"",
        "POST https://api.forkline.dev/v1/foreman-runs/{id}/cancel with expected_open_workers",
    ] {
        assert!(says.contains(part), "{part}: {says}");
    }
    let files = asked["files"].as_object().unwrap();
    assert!(files.contains_key("change.ts") && files.contains_key("extension.yaml"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_look_with_nothing_there_is_five_requests_and_two_more_for_each_open_run() {
    let bench = Bench::new(Fake::default()).await;
    assert!(bench.server.asked().is_empty());
    let look = bench.look().await;
    assert_eq!(connection(&look)["state"], "ready", "{}", connection(&look));
    assert!(look.agents.is_empty());
    let asked = bench.server.asked();
    assert_eq!(asked.len(), 5, "{asked:#?}");
    for one in &asked {
        assert_eq!(one.method, "GET");
        assert_eq!(one.authorization, Some(format!("Bearer {TOKEN}")));
    }
    for (open, ended, requests) in [(1, 0, 7), (20, 0, 45), (0, 1, 5)] {
        let open = (0..open).map(|n| run(&format!("o{n}"), "working", json!({})));
        let ended =
            (0..ended).map(|n| run(&format!("e{n}"), "finished", json!({"ended_at": ago(1)})));
        bench.fake().runs = open.chain(ended).collect();
        let before = bench.server.asked().len();
        bench.look().await;
        assert_eq!(bench.server.asked().len() - before, requests);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_ended_is_not_read_again() {
    let mut fake = Fake::default();
    for n in 0..3 {
        let open = run(&format!("o{n}"), "working", json!({}));
        fake.runs.push(open);
    }
    for n in 0..17 {
        let state = if n % 2 == 0 { "finished" } else { "stopped" };
        let ended = run(&format!("e{n:02}"), state, json!({"ended_at": ago(1)}));
        fake.runs.push(ended);
    }
    for n in 0..50 {
        let id = format!("t{n:02}");
        fake.events.push(event("task.completed", &id, json!({})));
        fake.tasks
            .insert(id.clone(), task(&id, "completed", json!({})));
    }
    let bench = Bench::new(fake).await;

    let (first, asked) = bench.cost().await;
    assert_eq!(first.agents.len(), 70);
    // 2 lists of runs, 3 open runs with their workers, 2 lists of runners, the events, 50 tasks.
    assert_eq!((asked.len(), of(&asked, "tasks/")), (61, 50), "{asked:#?}");

    let (second, asked) = bench.cost().await;
    assert_eq!((asked.len(), of(&asked, "tasks/")), (11, 0), "{asked:#?}");
    assert_eq!(unseen(second.agents.clone()), unseen(first.agents));
    let ended = agent(&second, "e00");
    assert_eq!(ended["unread"], "Select it to see its workers");
    assert!(agent(&second, "o0").get("unread").is_none());

    // One goes on in a follow-up, which ends.
    {
        let mut fake = bench.fake();
        let again = task(
            "again",
            "failed",
            json!({"parent_task_id": "t00", "created_at": ago(0)}),
        );
        fake.tasks.insert("again".into(), again);
        fake.events.push(event("task.failed", "again", json!({})));
    }
    let (third, asked) = bench.cost().await;
    assert_eq!((asked.len(), of(&asked, "tasks/")), (12, 1), "{asked:#?}");
    assert_eq!(third.agents.len(), 70);
    assert_eq!(agent(&third, "t00")["task"], "again");
    assert_eq!(agent(&third, "t00")["state"], "failed");
}

/// A map finds a run by this task, also after it ended and isn't read any more.
#[tokio::test(flavor = "multi_thread")]
async fn a_run_keeps_the_task_of_its_foreman_after_it_ended() {
    let mut fake = Fake::default();
    let foreman = json!({"foreman": {"root_task_id": "t1"}});
    fake.runs.push(run("r1", "working", foreman));
    let bench = Bench::new(fake).await;
    let (first, _) = bench.cost().await;
    assert_eq!(agent(&first, "r1")["task"], "t1");

    bench.fake().runs[0]["state"] = json!("finished");
    bench.fake().runs[0]["ended_at"] = json!(ago(0));
    for _ in 0..2 {
        let (later, asked) = bench.cost().await;
        assert_eq!(agent(&later, "r1")["task"], "t1");
        assert_eq!(of(&asked, "foreman-runs/"), 0, "{asked:#?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_a_connection_again_and_again_asks_no_more_often() {
    let mut fake = Fake::default();
    fake.runs.push(run("r1", "working", json!({})));
    let bench = Bench::new(fake).await;
    bench.look().await;
    let before = bench.server.asked().len();
    // What a tool gets when it reads a `flab/connection`, as often as it likes.
    for _ in 0..50 {
        let by = elsewhere::person();
        let one = bench.flab.tools.look_at_agents_of("fl", &by);
        one.await.unwrap();
    }
    assert_eq!(bench.server.asked().len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_times_of_a_service_whose_clock_is_wrong_are_put_onto_this_one() {
    let mut fake = Fake {
        ahead: 3600,
        ..Fake::default()
    };
    // It began a minute ago, by the clock of the service.
    let began = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(3540);
    fake.runs
        .push(run("r1", "working", json!({"created_at": began})));
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    let started: jiff::Timestamp = agent(&look, "r1")["started"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let ago = jiff::Timestamp::now().duration_since(started).as_secs();
    assert!((50..90).contains(&ago), "{ago}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_can_have_changed_is_read_again() {
    let mut fake = Fake {
        entries: vec![queued("q", "Waits for room")],
        ..Fake::default()
    };
    fake.tasks
        .insert("q".into(), task("q", "pending", json!({})));
    let held = task("h", "suspended", json!({"runner_id": "r"}));
    fake.tasks.insert("h".into(), held);
    fake.events = vec![event("task.suspended", "h", json!({}))];
    let bench = Bench::new(fake).await;
    bench.look().await;
    // Both as they were.
    let (_, asked) = bench.cost().await;
    assert_eq!(of(&asked, "tasks/"), 0, "{asked:#?}");

    // One leaves the queue, and the other one goes on, which only its runner says.
    {
        let mut fake = bench.fake();
        let turns = json!([{"session_id": "s", "state": "busy", "changed_at": ago(0)}]);
        fake.entries = vec![runner("r", "running", json!({"session_turns": turns}))];
        for id in ["q", "h"] {
            let now = task(id, "running", json!({"runner_id": "r"}));
            fake.tasks.insert(id.into(), now);
        }
    }
    let (look, asked) = bench.cost().await;
    assert_eq!(of(&asked, "tasks/"), 2, "{asked:#?}");
    for id in ["q", "h"] {
        assert_eq!(agent(&look, id)["state"], "working", "{id}");
    }
    assert_eq!(
        agent(&look, "q")["title"],
        "Waits for room",
        "held from the queue"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_50_tasks_are_read_at_once_and_the_rest_the_next_time() {
    let mut fake = Fake::default();
    for n in 0..70 {
        let id = format!("t{n:02}");
        fake.events.push(event("task.completed", &id, json!({})));
        fake.tasks
            .insert(id.clone(), task(&id, "completed", json!({})));
    }
    let bench = Bench::new(fake).await;
    let (look, asked) = bench.cost().await;
    assert_eq!((look.agents.len(), of(&asked, "tasks/")), (50, 50));
    assert_eq!(connection(&look)["more"], 20);
    let (look, asked) = bench.cost().await;
    assert_eq!((look.agents.len(), of(&asked, "tasks/")), (70, 20));
    assert_eq!(connection(&look)["more"], 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runner_that_is_gone_is_not_listed_as_an_agent() {
    // The list has them too, the newest first.
    let fake = Fake {
        entries: vec![
            runner("on", "running", json!({})),
            runner("off", "stopped", json!({"stopped_at": ago(1)})),
            runner("broke", "failed", json!({"stopped_at": ago(1)})),
        ],
        ..Fake::default()
    };
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    let ids: Vec<_> = look.agents.iter().map(|agent| &agent["id"]).collect();
    assert_eq!(ids, ["on"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn pages_of_events_and_runners_are_capped_and_flab_says_so() {
    let mut fake = Fake {
        more_runners: true,
        ..Fake::default()
    };
    fake.events = vec![event("task.completed", "one", json!({})); 2001];
    let bench = Bench::new(fake).await;
    let (look, asked) = bench.cost().await;
    assert_eq!(of(&asked, "events"), 10);
    let notes = connection(&look)["notes"].to_string();
    assert!(notes.contains("more events than Flab has read"), "{notes}");
    assert!(notes.contains("more runners"), "{notes}");
    // It goes on where it was.
    let (look, asked) = bench.cost().await;
    assert_eq!(of(&asked, "events"), 1);
    let notes = connection(&look)["notes"].to_string();
    assert!(!notes.contains("more events"), "{notes}");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_2_minutes_without_a_look_nothing_is_held_any_more() {
    let mut fake = Fake {
        events: vec![event("task.completed", "one", json!({}))],
        ..Fake::default()
    };
    fake.tasks
        .insert("one".into(), task("one", "completed", json!({})));
    let bench = Bench::new(fake).await;
    bench.look().await;
    bench.flab.tools.later(Duration::from_secs(110));
    let (_, asked) = bench.cost().await;
    assert_eq!(of(&asked, "tasks/"), 0, "{asked:#?}");
    bench.flab.tools.later(Duration::from_secs(121));
    let (look, asked) = bench.cost().await;
    assert_eq!(of(&asked, "tasks/"), 1, "{asked:#?}");
    assert_eq!(ids(&look), ["one"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_long_look_is_not_doubled_and_the_next_one_begins_5_seconds_after_its_end() {
    let fake = Fake {
        runs: vec![run("a", "working", json!({}))],
        ..Fake::default()
    };
    let bench = Bench::new(fake).await;
    let slow = Said {
        after: Duration::from_secs(6),
        ..ok(&json!({"runs": []}))
    };
    bench.fake().instead = vec![("/v1/foreman-runs", slow)];
    let by = elsewhere::person();
    let tools = &bench.flab.tools;
    let look = async || tools.look_at_agents(None, false, None, &by).await.unwrap();
    let start = bench.server.asked().len();
    assert!(look().await.connections[0].asking);
    // As if it took 5 seconds and more already: still not a second time.
    tools.later(Duration::from_secs(6));
    assert!(look().await.connections[0].asking);
    bench.flab.look(false).await;
    let once = bench.server.asked().len() - start;
    assert_eq!(of_runs(&bench, start), 2);
    bench.fake().instead = vec![];
    tools.later(Duration::from_secs(4));
    bench.flab.look(false).await;
    assert_eq!(bench.server.asked().len() - start, once, "not yet due");
    // Nothing works any more, so this is the 30 seconds of an idle one.
    tools.later(Duration::from_secs(27));
    bench.flab.look(false).await;
    assert!(bench.server.asked().len() - start > once);
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_looks_seldom_is_given_what_is_not_older_than_it_says() {
    let fake = Fake {
        runs: vec![run("a", "working", json!({}))],
        ..Fake::default()
    };
    let bench = Bench::new(fake).await;
    let by = elsewhere::person();
    let tools = &bench.flab.tools;
    let within = Some(Duration::from_secs(300));
    let look = async || {
        tools
            .look_at_agents(None, false, within, &by)
            .await
            .unwrap()
    };
    // The first one waits for the answer.
    assert!(look().await.connections[0].at.is_some());
    let once = bench.server.asked().len();
    // Long after the 30 seconds of an idle one, and after the 2 minutes of what is forgotten.
    tools.later(Duration::from_secs(250));
    let again = look().await;
    assert!(!again.connections[0].asking);
    assert_eq!(again.connections[0].back_days, Some(2));
    assert_eq!(bench.server.asked().len(), once);
    // Older than that, it is asked again, and the answer is waited for.
    tools.later(Duration::from_secs(60));
    assert!(!look().await.connections[0].asking);
    assert!(bench.server.asked().len() > once);
}

fn of_runs(bench: &Bench, start: usize) -> usize {
    let asked = bench.server.asked().split_off(start);
    asked
        .iter()
        .filter(|one| one.path == "/v1/foreman-runs")
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn runs_and_their_workers_say_what_forkline_says() {
    let mut fake = Fake {
        runs: vec![
            run("asks", "needs_you", json!({"question_excerpt": "Which…"})),
            run("held", "working", json!({})),
            run("broke", "stopped", json!({"stop_reason": "failed"})),
            run("idle", "stopped", json!({"stop_reason": "inactive"})),
            run("done", "finished", json!({"ended_at": ago(2)})),
            run("gone", "cancelled", json!({"ended_at": ago(47)})),
            run("old", "finished", json!({"ended_at": ago(49)})),
            run("waits", "waiting", json!({"client_session_id": "ses_1"})),
        ],
        ..Fake::default()
    };
    let question =
        json!({"id": "q1", "text": "Which database?", "options": ["Staging"], "asked_at": ago(1)});
    fake.detail.insert(
        "asks".into(),
        json!({"question": question, "runner_seconds": 90}),
    );
    fake.detail.insert("held".into(), json!({"on_hold": true}));
    let pull = json!({"number": 7, "url": "https://git.example/acme/shop/pull/7", "state": "open"});
    fake.workers.insert(
        "held".into(),
        vec![
            worker("w1", "pending", json!({})),
            worker("w2", "claimed", json!({})),
            worker(
                "w3",
                "running",
                json!({"started_at": ago(1), "role": "tester"}),
            ),
            worker("w4", "suspended", json!({})),
            worker(
                "w5",
                "completed",
                json!({"answer_excerpt": "Fixed.", "pull_request": pull,
                "ended_at": ago(1), "task_id": "w5-again"}),
            ),
            worker("w6", "failed", json!({"error": "It ran out."})),
            worker("w7", "cancelled", json!({})),
            worker("w8", "melting", json!({})),
        ],
    );
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    for (id, state, word) in [
        ("asks", "asking", "needs_you"),
        ("held", "working", "on hold"),
        ("broke", "failed", "stopped"),
        ("idle", "stopped", "stopped"),
        ("done", "done", "finished"),
        ("gone", "stopped", "cancelled"),
        ("waits", "waiting", "waiting"),
        ("w1", "queued", "pending"),
        ("w2", "starting", "claimed"),
        ("w3", "working", "running"),
        ("w4", "waiting", "suspended"),
        ("w5", "done", "completed"),
        ("w6", "failed", "failed"),
        ("w7", "stopped", "cancelled"),
        ("w8", "unknown", "melting"),
    ] {
        let one = agent(&look, id);
        assert_eq!(
            (one["state"].as_str(), one["word"].as_str()),
            (Some(state), Some(word)),
            "{id}"
        );
    }
    assert_eq!(
        look.agents.len(),
        15,
        "not the one that ended three days ago"
    );
    let asks = agent(&look, "asks");
    assert_eq!(asks["asks"], "Which database?");
    assert_eq!(
        (&asks["seconds"], &asks["role"]),
        (&json!(90), &json!("Foreman"))
    );
    assert_eq!(asks["container"], "acme/shop");
    assert_eq!(asks["place"], "Forkline");
    // What isn't open is only what the list says.
    for id in ["broke", "idle", "done", "gone"] {
        assert_eq!(
            agent(&look, id)["unread"],
            "Select it to see its workers",
            "{id}"
        );
    }
    let asked = bench.server.asked();
    assert!(
        !asked
            .iter()
            .any(|one| one.path.starts_with("/v1/foreman-runs/done"))
    );
    assert_eq!(agent(&look, "waits")["session"], "ses_1");
    let done = agent(&look, "w5");
    assert_eq!(done["parent"]["id"], "held");
    assert_eq!(done["task"], "w5-again");
    assert_eq!(
        done["reports"][0],
        json!({"what": "result", "text": "Fixed."})
    );
    assert_eq!(done["reports"][1]["what"], "pull_request");
    assert_eq!(agent(&look, "w6")["why"], "It ran out.");
    assert_eq!(agent(&look, "w3")["role"], "tester");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_agent_says_its_repository_only_with_the_host_that_forkline_says() {
    let mut entry = queued("t1", "Repair the total");
    let mut fake = Fake {
        runs: vec![run("r", "working", json!({}))],
        entries: vec![entry.clone()],
        ..Fake::default()
    };
    fake.workers
        .insert("r".into(), vec![worker("w", "running", json!({}))]);
    fake.tasks
        .insert("t1".into(), task("t1", "pending", json!({})));
    let bench = Bench::new(fake).await;
    // An answer without the address of the repository: `acme/shop` alone has no host.
    let look = bench.look().await;
    assert_eq!(agent(&look, "r")["container"], "acme/shop");
    for id in ["r", "w", "t1"] {
        assert_eq!(agent(&look, id).get("repository"), None, "{id}");
    }
    entry["repository_url"] = json!("https://robin:hunter2@Forge.example:8443/acme/shop.git");
    bench.fake().entries = vec![entry];
    bench.flab.tools.later(Duration::from_secs(60));
    let look = bench.look().await;
    for id in ["r", "w", "t1"] {
        let repository = &agent(&look, id)["repository"];
        assert_eq!(repository, &json!(["forge.example:8443/acme/shop"]), "{id}");
    }
    assert!(
        !serde_json::to_string(&look.agents)
            .unwrap()
            .contains("hunter2")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn tasks_of_agents_and_programs_show_and_others_do_not() {
    let mut fake = Fake::default();
    for one in [
        task("queued", "pending", json!({})),
        task("web", "pending", json!({"origin": "web"})),
        task(
            "ok",
            "completed",
            json!({"result": {"body": "Done.", "truncated": false, "partial": false},
            "pull_request": {"url": "https://git.example/1"}, "pr_number": 3}),
        ),
        task(
            "bad",
            "failed",
            json!({"origin": "api", "error": {"message": "No."}}),
        ),
        task(
            "held",
            "suspended",
            json!({"issue_number": 4, "client_session_id": "ses_2"}),
        ),
        task("forge", "completed", json!({"origin": "forge"})),
        task("liar", "completed", json!({"origin": "routine"})),
        task("old", "completed", json!({"completed_at": ago(72)})),
        task("first", "completed", json!({})),
        task(
            "again",
            "completed",
            json!({"parent_task_id": "first", "created_at": ago(2)}),
        ),
        task("merged", "completed", json!({"merged_into": "ok"})),
    ] {
        fake.tasks
            .insert(one["task_id"].as_str().unwrap().to_owned(), one);
    }
    fake.entries = vec![queued("queued", "Repair the total"), queued("web", "Typed")];
    fake.events = vec![
        event("task.completed", "ok", json!({})),
        event("task.failed", "bad", json!({})),
        event("task.suspended", "held", json!({})),
        // Its origin says enough, so it isn't even read.
        event("task.completed", "forge", json!({"origin": "forge"})),
        event("task.completed", "liar", json!({})),
        event("task.completed", "old", json!({})),
        event("task.completed", "first", json!({})),
        event("task.completed", "again", json!({})),
        event("task.completed", "merged", json!({})),
        event("task.completed", "deleted", json!({})),
    ];
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    assert_eq!(ids(&look), ["bad", "first", "held", "ok", "queued"]);
    let queued = agent(&look, "queued");
    assert_eq!(
        (&queued["title"], &queued["state"]),
        (&json!("Repair the total"), &json!("queued"))
    );
    assert_eq!(queued["container"], "acme/shop");
    let ok = agent(&look, "ok");
    assert_eq!(ok["title"], "Task for pull request #3");
    assert_eq!(ok["reports"][0]["text"], "Done.");
    assert_eq!(ok["reports"][1]["url"], "https://git.example/1");
    assert_eq!(agent(&look, "bad")["why"], "No.");
    let held = agent(&look, "held");
    assert_eq!(
        (&held["state"], &held["session"]),
        (&json!("waiting"), &json!("ses_2"))
    );
    assert!(held["since"].is_string());
    // A follow-up is the same line of work, under the first one.
    assert_eq!(agent(&look, "first")["task"], "again");
    let read = bench.server.asked();
    assert!(!read.iter().any(|one| one.path == "/v1/tasks/forge"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runner_shows_as_itself_until_its_task_is_named() {
    let turns = |state: &str| json!([{"session_id": "s", "state": state, "changed_at": ago(0)}]);
    let mut fake = Fake {
        entries: vec![
            runner("new", "starting", json!({})),
            runner("busy", "running", json!({"session_turns": turns("busy")})),
            runner("idle", "running", json!({"session_turns": turns("idle")})),
            runner("fresh", "running", json!({})),
            runner("hand", "running", json!({"source": "manual"})),
            runner(
                "routine",
                "running",
                json!({"routine_id": "x", "routine_name": "Nightly"}),
            ),
            runner(
                "foreman",
                "running",
                json!({"foreman": {"kind": "foreman", "run_id": "r"}}),
            ),
            runner("ended", "running", json!({"session_turns": turns("idle")})),
            runner("reused", "running", json!({"session_turns": turns("busy")})),
            runner(
                "named",
                "running",
                json!({"task_id": "t-named", "client_session_id": "ses_3"}),
            ),
            runner("theirs", "running", json!({"task_id": "t-web"})),
        ],
        ..Fake::default()
    };
    for one in [
        task("t-ended", "completed", json!({"runner_id": "ended"})),
        task("t-reused", "completed", json!({"runner_id": "reused"})),
        task("t-named", "running", json!({"runner_id": "named"})),
        task(
            "t-web",
            "running",
            json!({"origin": "web", "runner_id": "theirs"}),
        ),
    ] {
        fake.tasks
            .insert(one["task_id"].as_str().unwrap().to_owned(), one);
    }
    fake.events = vec![
        event("task.completed", "t-ended", json!({})),
        event("task.completed", "t-reused", json!({})),
    ];
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    assert_eq!(
        ids(&look),
        [
            "busy", "fresh", "idle", "new", "reused", "t-ended", "t-named", "t-reused"
        ]
    );
    for (id, state) in [
        ("new", "starting"),
        ("fresh", "starting"),
        ("busy", "working"),
        ("idle", "waiting"),
        ("reused", "working"),
        ("t-named", "working"),
    ] {
        assert_eq!(agent(&look, id)["state"], state, "{id}");
    }
    assert_eq!(agent(&look, "busy")["title"], "Runner busy");
    assert_eq!(agent(&look, "t-named")["title"], "Runner named");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_ends_or_goes_between_two_requests_is_no_problem() {
    let mut fake = Fake {
        runs: vec![
            run("ends", "working", json!({})),
            run("deleted", "working", json!({})),
            run("closed", "working", json!({})),
        ],
        ..Fake::default()
    };
    fake.detail.insert(
        "ends".into(),
        json!({"state": "finished", "ended_at": ago(0)}),
    );
    fake.instead = vec![
        ("/v1/foreman-runs/deleted", said(404, "{}")),
        (
            "/v1/foreman-runs/closed/workers",
            said(403, r#"{"code":"FOREMAN_STEER_REACH"}"#),
        ),
    ];
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    assert_eq!(connection(&look)["state"], "ready", "{}", connection(&look));
    assert_eq!(ids(&look), ["closed", "ends"]);
    assert_eq!(agent(&look, "ends")["state"], "done");
    let notes = connection(&look)["notes"].to_string();
    assert!(notes.contains("workers of some runs"), "{notes}");
}

#[tokio::test(flavor = "multi_thread")]
async fn many_are_cut_to_20_runs_and_200_agents_and_flab_says_how_many_more() {
    let mut runs: Vec<_> = (0..25)
        .map(|n| run(&format!("r{n:02}"), "working", json!({})))
        .collect();
    // The last of the list, and the one that needs you.
    runs.push(run("asks", "needs_you", json!({})));
    let mut fake = Fake {
        runs,
        ..Fake::default()
    };
    let workers = (0..250).map(|n| worker(&format!("w{n:03}"), "running", json!({})));
    fake.workers.insert("asks".into(), workers.collect());
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    assert_eq!(look.agents.len(), 200);
    assert_eq!(agent(&look, "asks")["state"], "asking");
    let connection = connection(&look);
    assert!(
        connection["notes"].to_string().contains("6 more runs"),
        "{connection}"
    );
    // Its 200 and itself, the other 19 runs, and the 50 workers that weren't sent.
    assert_eq!(connection["more"], 270 - 200, "{connection}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_of_events_that_is_empty_but_has_a_cursor_is_followed() {
    let mut fake = Fake::default();
    fake.tasks
        .insert("late".into(), task("late", "completed", json!({})));
    let bench = Bench::new(fake).await;
    bench.fake().instead = Vec::new();
    let page = |events: Value, next: &str| {
        ok(&json!({"events": events, "next_cursor": next, "truncated": false}))
    };
    let answers = bench.fake.clone();
    let (first, second) = (
        page(json!([]), "one"),
        page(json!([event("task.completed", "late", json!({}))]), "two"),
    );
    let server = Server::new(
        move |asked| match asked.query.get("cursor").map(String::as_str) {
            _ if asked.path != "/v1/events" => answers.lock().unwrap().answer(asked),
            None => first.clone(),
            Some("one") => second.clone(),
            _ => said(500, "{}"),
        },
    );
    let token = path(&bench.flab.token("token", TOKEN));
    let file = bench
        .flab
        .dir
        .path()
        .join("flab/connectors/forkline/main.ts");
    let main = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, main.replace(&bench.server.url, &server.url)).unwrap();
    let settings = json!({"server": server.url, "token": token});
    bench
        .flab
        .connect("fl", "forkline", "Forkline", &settings)
        .await;
    let look = bench.look().await;
    assert_eq!(ids(&look), ["late"], "{}", connection(&look));
}

#[tokio::test(flavor = "multi_thread")]
async fn each_way_that_forkline_can_fail_says_what_to_do_and_changes_no_state() {
    let fake = Fake {
        runs: vec![run("a", "working", json!({}))],
        ..Fake::default()
    };
    let bench = Bench::changed(fake, |about, _| {
        *about = about.replace("seconds: 30", "seconds: 5");
    })
    .await;
    let before = bench.look().await;
    let other = Server::new(|_| ok(&json!({})));
    let echo = format!(r#"{{"error":"Bad token {TOKEN}","code":"X"}}"#);
    let huge = format!(r#"{{"runs":[],"pad":"{}"}}"#, "x".repeat(17_000_000));
    let redirect = Said {
        headers: vec![("location", format!("{}/v1/foreman-runs", other.url))],
        ..said(302, "")
    };
    let slow = Said {
        after: Duration::from_secs(8),
        ..ok(&json!({"runs": []}))
    };
    for (instead, problem) in [
        (said(401, echo.clone()), "doesn’t accept the token"),
        (said(403, echo.clone()), "doesn’t allow this"),
        (said(404, echo.clone()), "mistake 404"),
        (said(409, echo.clone()), "mistake 409"),
        (said(500, echo.clone()), "mistake 500"),
        (redirect, "mistake 302"),
        (said(200, "{\"runs\": ["), "can’t read"),
        (said(200, "[1]"), "can’t read"),
        (said(200, "{\"rums\": []}"), "can’t read"),
        (said(200, huge), "didn’t answer"),
        (slow, ""),
        (said(429, echo.clone()), "asked too often"),
    ] {
        bench.fake().instead = vec![("/v1/foreman-runs", instead)];
        // Not `again`: after 429 Flab wouldn't ask.
        let look = bench.look().await;
        let about = connection(&look);
        assert_eq!(about["state"], "failed", "{problem}: {about}");
        let said = about["problem"].as_str().unwrap();
        assert!(said.contains(problem), "{problem}: {said}");
        assert!(!format!("{about}{:?}", look.agents).contains(TOKEN));
        assert_eq!(look.agents, before.agents, "{problem}");
    }
    assert!(other.asked().is_empty(), "nothing went to another server");
}

#[tokio::test(flavor = "multi_thread")]
async fn hostile_texts_stay_texts() {
    let title = format!(
        "<img src=x onerror=alert(1)>\u{1b}[2J\u{202e}{}",
        "x".repeat(20_000)
    );
    let mut fake = Fake {
        runs: vec![run(
            "a",
            "needs_you",
            json!({"title": title, "question_excerpt": title, "created_at": "yesterday",
                "repository": {"full_name": title}}),
        )],
        ..Fake::default()
    };
    fake.workers.insert(
        "a".into(),
        vec![
            worker(
                "w",
                "completed",
                json!({"title": title, "answer_excerpt": title,
                "pull_request": {"url": "javascript:alert(1)"}}),
            ),
            json!({"title": "No id", "status": "running"}),
        ],
    );
    let bench = Bench::new(fake).await;
    let look = bench.look().await;
    assert_eq!(connection(&look)["left_out"], 0, "{}", connection(&look));
    assert_eq!(ids(&look), ["a", "w"]);
    let one = agent(&look, "a");
    let shown = one["title"].as_str().unwrap();
    assert!(
        shown.starts_with("<img src=x onerror=alert(1)>\u{fffd}[2J\u{fffd}x"),
        "{shown:.50}"
    );
    assert_eq!(shown.chars().count(), 500);
    assert_eq!(one["asks"].as_str().unwrap().chars().count(), 300);
    // A time that can't be read is only not there.
    assert!(one.get("started").is_none());
    let worker = agent(&look, "w");
    assert_eq!(worker["reports"].as_array().unwrap().len(), 1);
    assert!(connection(&look)["notes"].to_string().contains("has no id"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_post_without_a_press_is_refused_by_flabs_core() {
    for changes in ["", "changes: true\n"] {
        let bench = Bench::changed(Fake::default(), |about, main| {
            about.push_str(changes);
            let start = "const notes = new Set<string>()";
            assert!(main.contains(start));
            let post = "await fetch(`${API}/foreman-runs/a/cancel`, { method: 'POST', body: '{}' })\n  \
                        .catch((error) => { throw new Problem(error.message) })\n  ";
            *main = main.replace(start, &format!("{post}{start}"));
        })
        .await;
        let look = bench.look().await;
        let problem = connection(&look)["problem"].to_string();
        assert!(problem.contains("can only read"), "{problem}");
        assert!(bench.server.asked().is_empty());
    }
}
