//! Actions that tools add: who may ask, what is written down, and who does it. See
//! `docs/decisions/0017` and `0003`.

use std::future::Future;

use flab_factory::{Command, Registry, Tool};
use flab_runner::asker::{Asker, Through, Who};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::journal::{ActionResult, Asked, Ended, check_ref};
use crate::model::Ref;
use crate::tools::{Question, Ran, Tools, Values, text_of};
use crate::{Core, Error, Result, may_change, new_id};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAction {
    /// Such as `acme/note.send`.
    pub action: String,
    pub on: Ref,
    /// What the command needs besides the thing itself.
    #[serde(default)]
    pub values: Map<String, Value>,
    /// A person was asked, and agreed to exactly this. Only Flab's page can say so.
    #[serde(default)]
    pub agreed: bool,
}

/// What has to be done, after every check and after it was written down.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// The one of the action in the journal.
    pub id: String,
    pub action: String,
    /// The tool whose command this is, such as `local/pods`.
    pub from: String,
    /// The name of that command.
    pub run: String,
    pub on: Ref,
    /// What the command needs: fields of the record, its `id`, and what the asker added. Any tool can
    /// have written them. A command keeps each apart from its own words.
    pub values: Values,
    pub by: Asker,
}

/// What came of asking for an action.
#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Answer {
    /// Nothing happened, and nothing was written down. A person has to allow the command first. That is
    /// apart from agreeing to the action.
    Asks {
        question: Box<Question>,
        /// What the command would get this time.
        values: Values,
        /// The tool whose command it is.
        from: String,
    },
    #[serde(untagged)]
    Acted(Acted),
}

/// How it ended, with a reason for a person if it wasn't done.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Done,
    Refused(String),
    Failed(String),
    Unknown(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Acted {
    pub id: String,
    pub result: ActionResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Does what an action says, with the command of the tool that brings it.
pub async fn perform(tools: Tools, order: Order) -> Outcome {
    let mut by = order.by;
    // A tool runs only its own commands. The journal knows who really asked.
    if let Who::Tool { claimed_name } = &mut by.who {
        claimed_name.clone_from(&order.from);
    }
    let ran = tools.run(folder_of(&order.from), &order.run, &order.values, None, &by);
    match ran.await {
        Ok(Ran::Done { .. }) => Outcome::Done,
        Ok(Ran::Failed { reason, .. }) => Outcome::Failed(reason),
        // It was in the middle of something.
        Ok(Ran::Stopped { reason, .. }) => {
            Outcome::Unknown(format!("{reason} Nobody knows how far it came."))
        }
        Ok(Ran::Asks { .. }) => Outcome::Refused(format!(
            "the command `{}` has just changed, so a person has to allow it again",
            order.run
        )),
        // Everything that can go wrong here comes before the command starts.
        Err(error) => Outcome::Refused(error.to_string()),
    }
}

/// Of a tool from the Flab repository. One of somebody else keeps its whole name.
fn folder_of(name: &str) -> &str {
    name.strip_prefix("local/").unwrap_or(name)
}

impl Tools {
    /// Checks an action, writes it down, does it with `perform`, and writes down how it ended.
    ///
    /// Nobody can stop it half way by going away. If a person hasn't allowed its command as it is now,
    /// nothing happens, and the answer is the question for them.
    pub async fn act<F>(
        &self,
        new: NewAction,
        by: Asker,
        perform: impl FnOnce(Order) -> F + Send + 'static,
    ) -> Result<Answer>
    where
        F: Future<Output = Outcome> + Send + 'static,
    {
        may_change(&by)?;
        let tools = self.clone();
        let done = tokio::spawn(async move {
            let core = tools.core().clone();
            let checking = tools.clone();
            let checked = tokio::task::spawn_blocking(move || checking.check(new, by)).await;
            let (order, asked) = checked.map_err(|error| Error::Failed(error.to_string()))??;
            if let Some(question) = tools.asks(folder_of(&order.from), &order.run).await? {
                return Ok(Answer::Asks {
                    question: Box::new(question),
                    values: order.values,
                    from: order.from,
                });
            }
            let journal = core.clone();
            let written = tokio::task::spawn_blocking(move || journal.log_asked(asked)).await;
            written.map_err(|error| Error::Failed(error.to_string()))??;
            let id = order.id.clone();
            // If it panics, it may have done something already.
            let outcome = tokio::spawn(perform(order)).await;
            let outcome = outcome.unwrap_or_else(|_| {
                Outcome::Unknown("Flab made a mistake while it did this".to_owned())
            });
            let (result, reason) = match outcome {
                Outcome::Done => (ActionResult::Done, None),
                Outcome::Refused(reason) => (ActionResult::Refused, Some(reason)),
                Outcome::Failed(reason) => (ActionResult::Failed, Some(reason)),
                Outcome::Unknown(reason) => (ActionResult::Unknown, Some(reason)),
            };
            let acted = Acted {
                id: id.clone(),
                result,
                reason: reason.clone(),
            };
            let ended = Ended {
                at: Timestamp::now(),
                result,
                // It has to fit into a line, whatever a command said.
                reason: reason.map(|reason| reason.chars().take(1000).collect()),
            };
            let written = tokio::task::spawn_blocking(move || core.log_ended(&id, ended)).await;
            written.map_err(|error| Error::Failed(error.to_string()))??;
            Ok(Answer::Acted(acted))
        });
        done.await
            .unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
    }

    /// Refuses what can't be done, before anything is written down. Gives back what to do and what to
    /// write down.
    fn check(&self, new: NewAction, by: Asker) -> Result<(Order, Asked)> {
        let (registry, _) = self.registry()?;
        let action = registry.action(&new.action).ok_or_else(|| {
            Error::NotFound(format!("no tool here brings the action {:?}", new.action))
        })?;
        self.check_declared(&by, "requests", &new.action, |tool| &tool.requests)?;
        check_ref(&new.on)?;
        if new.on.kind != action.what.on {
            let message = format!(
                "{} is for {}, not for {}",
                new.action, action.what.on, new.on.kind
            );
            return Err(Error::Invalid(message));
        }
        if must_ask(&registry, &new.action, &by) && !new.agreed {
            let message = format!("{} needs a person who agrees first", new.action);
            return Err(Error::NotAllowed(message));
        }
        if new.agreed && by.through != Some(Through::Page) {
            let message = "only Flab's page can ask a person, so this works only there";
            return Err(Error::NotAllowed(message.to_owned()));
        }
        let tool = self.tool(&action.from)?;
        let mut commands = tool.into_iter().flat_map(|tool| tool.commands);
        let command = commands.find(|(name, _)| *name == action.what.run);
        let (_, command) = command.ok_or_else(|| {
            let (from, run) = (&action.from, &action.what.run);
            Error::NotFound(format!("the tool {from} has no command `{run}`"))
        })?;
        let order = Order {
            id: new_id()?,
            action: new.action,
            from: action.from.clone(),
            run: action.what.run.clone(),
            values: values(self.core(), &new.on, &new.values, &command)?,
            on: new.on,
            by,
        };
        let asked = Asked {
            id: order.id.clone(),
            at: Timestamp::now(),
            by: Some(order.by.clone()),
            action: order.action.clone(),
            title: action.what.title.clone(),
            from: order.from.clone(),
            on: order.on.clone(),
            values: new.values,
            ended: None,
        };
        Ok((order, asked))
    }

    /// Refuses what a tool didn't declare. The page checks this too, and knows for sure which tool
    /// asks. Here it is only a claim, so this catches mistakes and not a page that lies.
    pub fn check_declared(
        &self,
        by: &Asker,
        field: &str,
        name: &str,
        declared: impl FnOnce(&Tool) -> &Vec<String>,
    ) -> Result<()> {
        let Who::Tool { claimed_name } = &by.who else {
            return Ok(());
        };
        // Flab's own came with it.
        if claimed_name.starts_with("flab/") {
            return Ok(());
        }
        let tool = self.tool(claimed_name)?;
        if tool.is_some_and(|tool| declared(&tool).iter().any(|known| known == name)) {
            return Ok(());
        }
        Err(Error::NotAllowed(format!(
            "{claimed_name} doesn't have {name} under `{field}` in its extension.yaml"
        )))
    }
}

/// `confirm` always asks. So does a tool that uses what another one brings: whoever wrote that action
/// didn't expect it.
fn must_ask(registry: &Registry, action: &str, by: &Asker) -> bool {
    registry.action(action).is_some_and(|action| {
        let other = match &by.who {
            Who::Tool { claimed_name } => *claimed_name != action.from,
            _ => false,
        };
        action.what.confirm || other
    })
}

/// What the command gets: the fields of the thing that it names, and everything that the asker added.
/// An asker can't replace what the thing itself says.
fn values(core: &Core, on: &Ref, more: &Map<String, Value>, command: &Command) -> Result<Values> {
    let mut known = match core.record(&on.kind, &on.id) {
        Ok(record) => record.data,
        // One of Flab's own things, or something that Flab only knows by its name.
        Err(Error::NotFound(_) | Error::Invalid(_)) => Map::new(),
        Err(error) => return Err(error),
    };
    known.insert("id".to_owned(), on.id.clone().into());
    let mut values = Values::new();
    for name in command.values() {
        // Without a value, `fill` says that it's missing.
        if let Some(value) = known.get(name).filter(|value| !value.is_null()) {
            values.insert(name.to_owned(), text_of(name, value)?);
        }
    }
    for (name, value) in more {
        if known.contains_key(name) {
            let message = format!(
                "{name:?} comes from the {} itself, so leave it out",
                on.kind
            );
            return Err(Error::Invalid(message));
        }
        values.insert(name.clone(), text_of(name, value)?);
    }
    let filled = command.fill(&values);
    filled.map_err(|why| Error::Invalid(format!("the action didn't start: {why}")))?;
    Ok(values)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use flab_build::Builder;
    use serde_json::json;
    use tokio::sync::oneshot;

    use super::*;
    use crate::records::NewRecord;
    use flab_extension::Host;

    const VERSION: &str = "0123456789abcdef";

    /// Puts a tool there as if Flab had built it.
    fn install(root: &Path, name: &str, yaml: &str) {
        let folder = root.join("more").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("extension.yaml"), yaml).unwrap();
        let tool = Tool::load(&folder).unwrap();
        let kept = root.join("flab/tools").join(name);
        fs::create_dir_all(kept.join(VERSION)).unwrap();
        let write = |file: &str, content: Value| {
            fs::write(kept.join(file), content.to_string()).unwrap();
        };
        write("state.json", json!({"folder": folder, "version": VERSION}));
        write(&format!("{VERSION}/tool.json"), json!(tool));
    }

    /// `notes` brings two actions, and `other` asks for one of them without knowing who brings it.
    async fn tools() -> (tempfile::TempDir, Tools) {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::open(&dir.path().join("flab"), vec!["unused".into()]).unwrap();
        install(
            dir.path(),
            "notes",
            "kind: tool\ntitle: Notes\nrequests: [acme/note.send, acme/note.pass]\nactions:\n  \
             acme/note.send: { title: Send, run: send }\n  \
             acme/note.pass: { title: Pass on, run: pass }\n  \
             acme/note.burn: { title: Burn, run: burn, confirm: true }\n\
             commands:\n  send: echo {id} {text}\n  pass: echo {id} {to}\n  burn: echo {id}\n",
        );
        install(
            dir.path(),
            "other",
            "kind: tool\ntitle: Other\nrequests: [acme/note.send, acme/note.gone]\n",
        );
        let data = json!({"text": "Hi", "id": "not this one"});
        let new = NewRecord {
            id: Some("n1".to_owned()),
            data: data.as_object().unwrap().clone(),
        };
        core.create_record("acme/note", new, &Asker::page(None))
            .unwrap();
        let builder = Builder::new(vec!["unused".into()]);
        let more = vec![dir.path().join("more")];
        let tools = Tools::new(
            core,
            builder,
            Host::new(Vec::new()),
            String::new(),
            more,
            "token".to_owned(),
            false,
        )
        .unwrap();
        for command in ["send", "pass", "burn"] {
            allow(&tools, command).await;
        }
        (dir, tools)
    }

    /// What a person does on Flab's page.
    async fn allow(tools: &Tools, command: &str) {
        let question = tools.asks("notes", command).await.unwrap().unwrap();
        let person = Asker::page(None);
        let allowed = tools.allow("notes", command, &question.content, None, &person);
        allowed.await.unwrap();
    }

    fn acted(answer: Result<Answer>) -> Acted {
        match answer.unwrap() {
            Answer::Acted(acted) => acted,
            Answer::Asks { .. } => panic!("the command is allowed"),
        }
    }

    fn ask(action: &str, agreed: bool, values: Value) -> NewAction {
        NewAction {
            action: action.to_owned(),
            on: Ref::local("acme/note", "n1".to_owned()),
            values: values.as_object().unwrap().clone(),
            agreed,
        }
    }

    fn tool(name: &str) -> Asker {
        Asker::page(Some(name.to_owned()))
    }

    async fn never(order: Order) -> Outcome {
        panic!("this must not be done: {order:?}")
    }

    #[tokio::test]
    async fn an_action_is_written_down_before_it_is_done() {
        let (_dir, tools) = tools().await;
        let core = tools.core().clone();
        let (seen, order) = (Arc::new(Mutex::new(None)), Arc::new(Mutex::new(None)));
        let (note, keep) = (seen.clone(), order.clone());
        let answer = tools
            .act(
                ask("acme/note.pass", false, json!({"to": "kim"})),
                tool("local/notes"),
                async move |order: Order| {
                    *note.lock().unwrap() = Some(core.asked(None).unwrap());
                    *keep.lock().unwrap() = Some(order);
                    Outcome::Done
                },
            )
            .await;
        let acted = acted(answer);
        assert_eq!((acted.result, acted.reason), (ActionResult::Done, None));

        let seen = seen.lock().unwrap().take().unwrap();
        assert_eq!((seen.len(), &seen[0].ended), (1, &None));
        let order = order.lock().unwrap().take().unwrap();
        assert_eq!(
            (order.from.as_str(), order.run.as_str()),
            ("local/notes", "pass")
        );
        // The id is the one of the record, whatever the record says.
        assert_eq!(json!(order.values), json!({"id": "n1", "to": "kim"}));

        let after = tools.core().asked(Some(("acme/note", "n1"))).unwrap();
        assert_eq!(after[0].ended.as_ref().unwrap().result, ActionResult::Done);
        assert_eq!(Value::Object(after[0].values.clone()), json!({"to": "kim"}));
        assert!(
            tools
                .core()
                .asked(Some(("acme/note", "n2")))
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn every_end_is_kept_and_a_panic_is_unknown() {
        let (_dir, tools) = tools().await;
        let send = || ask("acme/note.send", false, json!({}));
        let because = |what: &str| what.to_owned();
        for (outcome, expected) in [
            (Outcome::Refused(because("a")), ActionResult::Refused),
            (Outcome::Failed(because("a")), ActionResult::Failed),
            (Outcome::Unknown(because("a")), ActionResult::Unknown),
        ] {
            let answer = tools
                .act(send(), Asker::page(None), async move |_| outcome)
                .await;
            assert_eq!(acted(answer).result, expected);
            let last = tools.core().asked(None).unwrap()[0].ended.clone().unwrap();
            assert_eq!((last.result, last.reason.as_deref()), (expected, Some("a")));
        }
        let answer = tools.act(send(), Asker::page(None), never).await;
        assert_eq!(acted(answer).result, ActionResult::Unknown);
    }

    #[tokio::test]
    async fn an_action_never_runs_a_command_that_nobody_allowed() {
        let (_dir, tools) = tools().await;
        let person = Asker::page(None);
        tools.withdraw("notes", "burn", &person).await.unwrap();
        let burn = || ask("acme/note.burn", true, json!({}));
        let answer = tools.act(burn(), person.clone(), never).await.unwrap();
        // Agreeing to the action isn't enough, and the journal knows nothing about it.
        assert!(
            matches!(&answer, Answer::Asks { from, .. } if from == "local/notes"),
            "{answer:?}"
        );
        assert_eq!(json!(answer)["result"], "asks");
        assert_eq!(tools.core().asked(None).unwrap(), []);

        // If it's taken back at the last moment, it doesn't run either.
        allow(&tools, "burn").await;
        let performing = tools.clone();
        let answer = tools
            .act(burn(), person, async move |order| {
                let by = Asker::page(None);
                performing.withdraw("notes", "burn", &by).await.unwrap();
                perform(performing, order).await
            })
            .await;
        let acted = acted(answer);
        assert_eq!(acted.result, ActionResult::Refused);
        assert!(acted.reason.unwrap().contains("allow it again"));
    }

    #[tokio::test]
    async fn whoever_asked_can_go_away() {
        let (_dir, tools) = tools().await;
        let (go, wait) = oneshot::channel::<()>();
        let (begun, begins) = oneshot::channel::<()>();
        let asking = tools.clone();
        let asks = tokio::spawn(async move {
            let perform = async move |_| {
                begun.send(()).unwrap();
                wait.await.unwrap();
                Outcome::Done
            };
            let send = ask("acme/note.send", false, json!({}));
            asking.act(send, Asker::page(None), perform).await
        });
        begins.await.unwrap();
        // As if the page was closed. Without an end, nobody can say how it went.
        asks.abort();
        assert!(asks.await.unwrap_err().is_cancelled());
        assert_eq!(tools.core().asked(None).unwrap()[0].ended, None);
        go.send(()).unwrap();
        while tools.core().asked(None).unwrap()[0].ended.is_none() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }

    #[tokio::test]
    async fn what_nobody_may_do_leaves_no_trace() {
        let (_dir, tools) = tools().await;
        let person = Asker::page(None);
        let mut elsewhere = ask("acme/note.send", false, json!({}));
        elsewhere.on.kind = "flab/run".to_owned();
        for (new, by, expected) in [
            // Not in its `requests`, or no tool at all.
            (
                ask("acme/note.burn", true, json!({})),
                tool("local/notes"),
                "doesn't have",
            ),
            (
                ask("acme/note.send", true, json!({})),
                tool("local/ghost"),
                "doesn't have",
            ),
            // Nobody brings it.
            (
                ask("acme/note.gone", true, json!({})),
                tool("local/other"),
                "no tool here",
            ),
            // Someone has to agree: always, or because it's another tool's.
            (
                ask("acme/note.burn", false, json!({})),
                person.clone(),
                "agrees first",
            ),
            (
                ask("acme/note.send", false, json!({})),
                tool("local/other"),
                "agrees first",
            ),
            // A program can't say that a person did.
            (
                ask("acme/note.burn", true, json!({})),
                Asker::api(),
                "only Flab's page",
            ),
            (
                ask("acme/note.burn", true, json!({})),
                Asker::command(),
                "only Flab's page",
            ),
            (elsewhere, person.clone(), "is for acme/note"),
            (
                ask("acme/note.send", false, json!({"id": "n2"})),
                person.clone(),
                "leave it out",
            ),
            (
                ask("acme/note.send", false, json!({"text": "x"})),
                person.clone(),
                "leave it out",
            ),
            // The command has to fit.
            (
                ask("acme/note.pass", false, json!({})),
                person.clone(),
                "needs a value for `to`",
            ),
            (
                ask("acme/note.pass", false, json!({"to": "--all"})),
                person.clone(),
                "begins with a dash",
            ),
            (
                ask("acme/note.pass", false, json!({"to": ["kim"]})),
                person,
                "a text or a number",
            ),
        ] {
            let what = format!("{new:?}");
            let error = tools.act(new, by, never).await.unwrap_err().to_string();
            assert!(error.contains(expected), "{what}: {error}");
        }
        assert_eq!(tools.core().asked(None).unwrap(), []);
        // With a person who agreed, the other tool's request works.
        let send = ask("acme/note.send", true, json!({}));
        let performing = tools.clone();
        // Its command runs in the name of the tool that has it, and the journal says who asked.
        let answer = tools
            .act(send, tool("local/other"), |order| {
                perform(performing, order)
            })
            .await;
        assert_eq!(acted(answer).result, ActionResult::Done);
        let asked = tools.core().asked(None).unwrap();
        assert_eq!(asked[0].by, Some(tool("local/other")));
    }
}
