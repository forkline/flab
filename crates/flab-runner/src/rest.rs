//! When the work of a turn has ended. See `docs/decisions/0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more`.
//!
//! An engine can end the turn while agents that it started still work. When they are done, the main
//! agent often goes on by itself. No engine tells a client when that is over, and a model can think
//! for a long time without a sign. So the runner asks an engine that can be asked, and waits for a
//! long silence with the others.
//!
//! Nothing here has a limit of its own for agents that work. The limits of the stage and of the run
//! count, and "cancel".

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use agent_client_protocol::v1::schema::UsageUpdate;
use jiff::Timestamp;
use serde_json::Value;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep, timeout};

use crate::Tokens;
use crate::agents::{self, Agents, Speaker};
use crate::record::Settled;

/// How often the engine is asked.
const POLL: Duration = Duration::from_millis(200);
/// How long the engine has to say that nothing works, one time after the other. Between two agents
/// there can be a moment in which nobody works yet.
const SETTLED: Duration = Duration::from_secs(1);
/// The same, if nobody reacted to the end of the latest agent yet.
const OWED: Duration = Duration::from_secs(5);
/// How long an engine that can't be asked has to be silent after the main agent's last words.
const QUIET: Duration = Duration::from_secs(10);
/// The same, if something more should have come. A model can think for that long.
const SILENT: Duration = Duration::from_secs(60);

/// What a turn has shown so far.
#[derive(Default)]
pub struct Live {
    seen: Mutex<Seen>,
    changed: Notify,
}

#[derive(Default)]
struct Seen {
    agents: Agents,
    usage: Option<UsageUpdate>,
    tokens: Option<Tokens>,
    /// The latest message of any kind.
    heard: Option<Instant>,
    /// The latest thing that any agent did.
    sign: Option<Instant>,
    /// An agent ended, and nobody else did anything since.
    owed: bool,
    /// The same, but only the main agent counts, because it is the one that hears of the end.
    told: Option<Instant>,
    /// The main agent's latest sign were words, and not a thought or a tool call.
    words: bool,
    /// Tool calls that the main agent started after the turn, and that didn't end.
    calls: HashSet<String>,
    /// The engine closed its side, and all that it said before was handled.
    closed: bool,
}

/// What counts for the decision, at one moment.
struct Look {
    works: bool,
    background: Vec<String>,
    sign: Option<Instant>,
    owed: bool,
    /// The engine doesn't know how one of them is doing.
    unsure: bool,
    /// The main agent runs a tool.
    calls: bool,
    words: bool,
}

impl Live {
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().expect("no panic while locked")
    }

    /// The engine closed its side, after which nothing comes any more.
    pub fn closed(&self) {
        self.seen().closed = true;
    }

    /// Whether nothing that the engine said can have been missed.
    pub fn heard_all(&self) -> bool {
        self.seen().closed
    }

    pub fn open(&self, session: &str) {
        self.seen().agents.open(session);
    }

    pub fn hear(&self, method: &str, params: &Value) {
        let mut seen = self.seen();
        seen.heard = Some(Instant::now());
        let ended = |seen: &Seen| {
            let ended = seen.agents.list().filter(|agent| agent.ended.is_some());
            ended.count()
        };
        let before = ended(&seen);
        let speaker = seen.agents.hear(Timestamp::now(), method, params);
        let update = &params["update"];
        let kind = update["sessionUpdate"].as_str().unwrap_or_default();
        let is_sign = match &speaker {
            Speaker::Main => {
                let words = kind == "agent_message_chunk";
                let works = matches!(
                    kind,
                    "agent_thought_chunk" | "tool_call" | "tool_call_update"
                );
                if words || works {
                    seen.words = words;
                }
                if let (true, Some(call)) = (works, update["toolCallId"].as_str()) {
                    match update["status"].as_str() {
                        Some("completed" | "failed") => {
                            seen.calls.remove(call);
                        }
                        Some(_) => {
                            seen.calls.insert(call.to_owned());
                        }
                        None => {}
                    }
                }
                if kind == "usage_update" {
                    let update = serde_json::from_value(update.clone()).ok();
                    seen.usage = update.or(seen.usage.take());
                }
                words || works
            }
            Speaker::Agent(_) => true,
            Speaker::Nobody => agents::is_about_agents(method, params),
        };
        if is_sign {
            seen.sign = Some(Instant::now());
            seen.owed = ended(&seen) > before;
            if seen.owed {
                seen.told = seen.sign;
            } else if speaker == Speaker::Main {
                seen.told = None;
            }
            self.changed.notify_one();
        }
    }

    /// An agent wants an answer, which is a sign that it works.
    pub fn asks(&self, params: &Value) {
        self.seen().agents.asks(Timestamp::now(), params);
        self.expect();
    }

    /// Somebody has a reason to go on now, such as an answer that it waited for.
    pub fn expect(&self) {
        let mut seen = self.seen();
        let now = Some(Instant::now());
        (seen.heard, seen.sign, seen.words) = (now, now, false);
        self.changed.notify_one();
    }

    /// The turn ended. Returns whether there were other agents since the engine started.
    pub fn end(&self, tokens: Option<Tokens>) -> bool {
        let mut seen = self.seen();
        seen.tokens = tokens;
        seen.calls.clear();
        seen.agents.helped()
    }

    /// The tokens of the latest turn, and what the engine last said about the session.
    pub fn usage(&self) -> (Option<Tokens>, Option<UsageUpdate>) {
        let seen = self.seen();
        (seen.tokens.clone(), seen.usage.clone())
    }

    /// When any agent last did something.
    pub fn sign(&self) -> Option<Instant> {
        self.seen().sign
    }

    /// Waits until an agent does something after that moment.
    pub async fn wakes(&self, last: Option<Instant>) {
        while self.sign() <= last {
            self.changed.notified().await;
        }
    }

    /// Other agents were heard of, and it isn't certain that they are done.
    pub fn may_work(&self) -> bool {
        let agents = &self.seen().agents;
        agents.work() || agents.in_background().next().is_some()
    }

    /// Whether there were other agents since the engine started.
    pub fn helped(&self) -> bool {
        self.seen().agents.helped()
    }

    /// Whether the main agent is about to go on by itself, because another one just ended.
    pub fn is_told(&self) -> bool {
        let told = self.seen().told;
        told.is_some_and(|told| told.elapsed() < OWED)
    }

    /// The main agent was seen at work, so it isn't about to begin any more.
    pub fn reacts(&self) {
        self.seen().told = None;
    }

    /// When the engine last wrote anything.
    pub fn heard(&self) -> Option<Instant> {
        self.seen().heard
    }

    fn look(&self) -> Look {
        let seen = self.seen();
        Look {
            works: seen.agents.work(),
            background: seen.agents.in_background().map(str::to_owned).collect(),
            sign: seen.sign,
            owed: seen.owed,
            unsure: seen.agents.is_unsure(),
            calls: !seen.calls.is_empty(),
            words: seen.words,
        }
    }

    /// Waits until no agent works any more, the main one included. `works` asks the engine whether
    /// a session does, and gives nothing if the engine can't say it.
    ///
    /// It can wait for ever, so the caller needs a limit.
    pub async fn settle<A>(&self, main: &str, works: impl Fn(String) -> A) -> Settled
    where
        A: Future<Output = Option<bool>>,
    {
        let mut can_ask = true;
        let mut idle_since: Option<Instant> = None;
        loop {
            let look = self.look();
            if look.works {
                idle_since = None;
                self.changed.notified().await;
                continue;
            }
            if !can_ask {
                if let Some(left) = look.silence_left() {
                    let _ = timeout(left, self.changed.notified()).await;
                    continue;
                }
                return Settled::Silence;
            }

            // The main agent comes last, because it goes on when another one ends.
            let mut someone = false;
            for agent in look.background {
                match works(agent.clone()).await {
                    Some(true) => someone = true,
                    Some(false) => {
                        let mut seen = self.seen();
                        seen.agents.lose(&agent);
                        seen.owed = true;
                    }
                    None => can_ask = false,
                }
            }
            match works(main.to_owned()).await {
                Some(true) => {
                    self.seen().owed = false;
                    someone = true;
                }
                Some(false) => {}
                None => can_ask = false,
            }
            if !can_ask {
                continue;
            }
            // Something may have happened while the engine answered.
            let look = self.look();
            if someone || look.works {
                idle_since = None;
            } else {
                let now = Instant::now();
                let since = (*idle_since.get_or_insert(now)).max(look.sign.unwrap_or(now));
                let enough = if look.owed { OWED } else { SETTLED };
                if since.elapsed() >= enough {
                    return Settled::Engine;
                }
            }
            sleep(POLL).await;
        }
    }
}

impl Look {
    /// How much longer an engine that can't be asked has to be silent. Nothing if that is over.
    fn silence_left(&self) -> Option<Duration> {
        // A command can take long without a sign, and its end will be told.
        if self.calls {
            return Some(Duration::MAX);
        }
        let expects_more = self.owed || !self.words || self.unsure || !self.background.is_empty();
        let enough = if expects_more { SILENT } else { QUIET };
        let left = enough.saturating_sub(self.sign?.elapsed());
        (!left.is_zero()).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::future::{Ready, ready};

    use super::*;
    use crate::agents::AgentState;
    use serde_json::json;

    fn status(live: &Live, id: &str, status: &str) {
        let params = json!({
            "childSessionId": id, "parentSessionId": "main", "type": "status", "status": status,
        });
        live.hear("opencode/session/child_update", &params);
    }

    fn main(live: &Live, update: &Value) {
        let params = json!({"sessionId": "main", "update": update});
        live.hear("session/update", &params);
    }

    fn say(live: &Live) {
        let update = json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "x"}});
        main(live, &update);
    }

    fn live() -> Live {
        let live = Live::default();
        live.open("main");
        status(&live, "a", "running");
        say(&live);
        assert!(live.end(None));
        live
    }

    /// Something that happens after so many seconds.
    type Happens<'a> = (u64, &'a dyn Fn(&Live));

    /// How many seconds it waits while these things happen.
    async fn waits(
        live: &Live,
        works: impl Fn(String) -> Ready<Option<bool>>,
        script: &[Happens<'_>],
    ) -> (u64, Settled) {
        let start = Instant::now();
        let happen = async {
            for (after, what) in script {
                tokio::time::sleep_until(start + Duration::from_secs(*after)).await;
                what(live);
            }
            std::future::pending::<()>().await;
        };
        tokio::select! {
            settled = live.settle("main", works) => (start.elapsed().as_secs(), settled),
            () = happen => unreachable!(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_engine_that_can_be_asked_decides() {
        let live = live();
        let busy = RefCell::new(false);
        let works = |_| ready(Some(*busy.borrow()));
        // It thinks for ten minutes without a word.
        let (waited, by) = waits(
            &live,
            works,
            &[
                (100, &|live| {
                    *busy.borrow_mut() = true;
                    status(live, "a", "completed");
                }),
                (700, &|live| {
                    say(live);
                    *busy.borrow_mut() = false;
                }),
            ],
        )
        .await;
        assert_eq!((waited, by), (701, Settled::Engine));
    }

    #[tokio::test(start_paused = true)]
    async fn a_short_pause_between_two_agents_is_not_the_end() {
        let live = live();
        let works = |_| ready(Some(false));
        let (waited, _) = waits(
            &live,
            works,
            &[
                (10, &|live| status(live, "a", "completed")),
                // Nobody reacted to its end yet, so a longer pause is fine too.
                (14, &|live| status(live, "b", "running")),
                (50, &|live| status(live, "b", "completed")),
            ],
        )
        .await;
        assert_eq!(waited, 55);
    }

    #[tokio::test(start_paused = true)]
    async fn an_agent_that_nobody_tells_about_is_asked_for_too() {
        let live = Live::default();
        live.open("main");
        main(
            &live,
            &json!({
                "sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed",
                "rawOutput": {"metadata": {"sessionID": "old", "status": "running"}},
            }),
        );
        say(&live);
        assert!(live.end(None));
        let start = Instant::now();
        let works = |session: String| {
            let time = start.elapsed().as_secs();
            ready(Some(match session.as_str() {
                "old" => time < 30,
                _ => (30..40).contains(&time),
            }))
        };
        let (waited, by) = waits(&live, works, &[]).await;
        assert_eq!((waited, by), (41, Settled::Engine));
        assert_eq!(live.seen().agents.in_background().count(), 0);
        let seen = live.seen();
        let old = seen.agents.list().next().unwrap();
        assert_eq!(old.state, AgentState::Unknown);
    }

    #[tokio::test(start_paused = true)]
    async fn an_engine_that_cannot_be_asked_has_to_be_silent() {
        let works = |_| ready(None);
        let one = live();
        let (waited, by) = waits(
            &one,
            works,
            &[
                (5, &|live| status(live, "a", "completed")),
                // The model thinks for a while. Then the main agent runs a long command.
                (50, &|live| {
                    main(
                        live,
                        &json!({"sessionUpdate": "tool_call", "toolCallId": "c", "status": "pending"}),
                    );
                }),
                (500, &|live| {
                    main(
                        live,
                        &json!({"sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed"}),
                    );
                }),
                (550, &say),
            ],
        )
        .await;
        assert_eq!((waited, by), (560, Settled::Silence));

        // The main agent never says anything about it.
        let two = live();
        let ends: &dyn Fn(&Live) = &|live| status(live, "a", "failed");
        assert_eq!(waits(&two, works, &[(5, ends)]).await.0, 65);
    }
}
