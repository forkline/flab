//! What the screens show. Each part is read on its own, so that one that can't be read costs only
//! itself.

use std::fmt::Write;
use std::sync::Arc;

use axum::http::StatusCode;
use axum::response::Response;
use flab_runner::run::{About, Question, RunResult, State};
use flab_runner::talk::{self, Kind, Open, Place};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::page::{self, Button, block, button, form, text};
use super::{Fields, Recovery, asked};
use crate::http::reading;
use crate::model::{self, Run, Summary};
use crate::repository::Repository;
use crate::{ConversationFilter, ConversationSummary, Extension, Filter, Result};

/// How many of a list the first screen shows, and how many a screen of one list.
const FIRST: usize = 5;
const PAGE: usize = 20;
/// How much of some evidence one screen shows.
const PART: u64 = 200 * 1024;
/// How many files of a commit, or that aren't in one, a screen names.
const FILES: usize = 200;
/// How many mistakes of one extension a screen shows.
const WRONG: usize = 10;
/// How many questions of one conversation a screen shows at once.
const ASKED: usize = 50;

#[derive(Debug)]
pub enum Screen {
    Home,
    /// The name of a list, and the last one of the screen before.
    List(String, String),
    Run(String),
    Talk(String),
    Confirm(String),
    Evidence(String, u64),
    Extension(String, String),
}

impl Screen {
    pub fn of(fields: &Fields) -> Self {
        match fields.action.as_str() {
            "list" => Self::List(fields.what.clone(), fields.after.clone()),
            "run" => Self::Run(fields.run.clone()),
            "talk" => Self::Talk(fields.conversation.clone()),
            "ask-cancel" => Self::Confirm(fields.run.clone()),
            "evidence" => Self::Evidence(
                fields.evidence.clone(),
                fields.offset.parse().unwrap_or_default(),
            ),
            "extension" => Self::Extension(fields.kind.clone(), fields.name.clone()),
            _ => Self::Home,
        }
    }
}

/// What became of what was asked for.
pub enum Notice {
    Done(String),
    Refused(String),
}

/// What a button says was on the screen.
fn hash(value: &Value) -> String {
    let hash = Sha256::digest(value.to_string());
    hash.iter()
        .take(16)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn seen_question(run: &str, question: &Question) -> String {
    hash(&json!([run, question]))
}

pub fn seen_request(conversation: &str, open: &Open) -> String {
    hash(&json!([
        conversation,
        open.id,
        open.request,
        open.answers,
        open.covers
    ]))
}

/// Whether this screen offers "Allow once": the engine offers it, and Flab can show all of it.
pub fn may_allow(open: &Open) -> bool {
    open.answers.contains(&talk::Choice::Once)
        && !asked::is_hidden(&open.request)
        && asked::size(&open.request) <= asked::MOST
}

pub fn can_stop(conversation: &ConversationSummary) -> bool {
    matches!(
        conversation.state,
        Some(talk::State::Working | talk::State::Asking)
    )
}

pub async fn show(
    recovery: Arc<Recovery>,
    key: String,
    screen: Screen,
    notice: Option<Notice>,
) -> Response {
    let port = recovery.port;
    let status = match notice {
        Some(Notice::Refused(_)) => StatusCode::CONFLICT,
        _ => StatusCode::OK,
    };
    let written = reading(recovery.core.clone(), move |_| {
        Ok(Writer {
            recovery: &recovery,
            key: &key,
        }
        .screen(&screen, notice.as_ref()))
    })
    .await;
    let body = written.unwrap_or_else(|error| {
        format!(
            "<h1>Flab recovery screen</h1><p>{}</p>",
            text(&error.to_string())
        )
    });
    page::page(port, status, "Flab recovery", &body)
}

struct Writer<'a> {
    recovery: &'a Recovery,
    key: &'a str,
}

/// A list of one part, and the last one in it if there are more.
struct Listed {
    html: Vec<String>,
    more: Option<String>,
}

/// Those after `after`, at most `most`.
fn part<T>(
    all: Vec<T>,
    name: impl Fn(&T) -> String,
    after: &str,
    most: usize,
    show: impl Fn(&T) -> String,
) -> Listed {
    let from = all
        .iter()
        .position(|one| name(one) == after)
        .map_or(0, |at| at + 1);
    let shown: Vec<_> = all.iter().skip(from).take(most).collect();
    let more = (from + shown.len() < all.len()).then(|| shown.last().map(|one| name(one)));
    Listed {
        html: shown.into_iter().map(show).collect(),
        more: more.flatten(),
    }
}

impl Writer<'_> {
    fn screen(&self, screen: &Screen, notice: Option<&Notice>) -> String {
        let mut html = String::from("<h1>Flab recovery screen</h1>");
        if self.recovery.tools.is_safe() {
            html.push_str(
                "<p class=\"notice\">Flab runs with <code>--safe</code>: only its own tools, \
                 connectors, themes and workspaces are loaded.</p>",
            );
        }
        match notice {
            Some(Notice::Done(said)) => {
                let _ = write!(
                    html,
                    "<p class=\"notice\" role=\"status\">{}</p>",
                    text(said)
                );
            }
            Some(Notice::Refused(why)) => {
                let _ = write!(html, "<p class=\"notice\" role=\"alert\">{}</p>", text(why));
            }
            None => {}
        }
        let _ = write!(
            html,
            "<div class=\"buttons\">{}</div>",
            self.button(
                if matches!(screen, Screen::Home) {
                    "Look again"
                } else {
                    "Back to all"
                },
                "home",
                &[]
            )
        );
        let body = match screen {
            Screen::Home => Ok(self.home()),
            Screen::List(what, after) => Ok(self.one_list(what, after)),
            Screen::Run(id) => self.run(id),
            Screen::Talk(id) => self.talk(id),
            Screen::Confirm(id) => self.confirm(id),
            Screen::Evidence(id, offset) => self.evidence(id, *offset),
            Screen::Extension(kind, name) => self.extension(kind, name),
        };
        html.push_str(&body.unwrap_or_else(|error| {
            format!("<p class=\"notice\">{}</p>", text(&error.to_string()))
        }));
        // A link holds no key.
        html.push_str("<p><a href=\"/\">Open Flab’s page</a></p>");
        html
    }

    fn button(&self, label: &str, action: &str, fields: &[(&str, &str)]) -> String {
        button(
            self.key,
            &Button {
                label,
                action,
                fields,
            },
        )
    }

    fn home(&self) -> String {
        let mut html = String::from("<h2>Needs you</h2>");
        let runs = self.list("asking-runs", "", FIRST);
        let talks = self.list("asking-talks", "", FIRST);
        if [&runs, &talks]
            .iter()
            .all(|one| matches!(one, Ok(listed) if listed.html.is_empty()))
        {
            html.push_str("<p>Nothing that Flab knows of.</p>");
        }
        html.push_str(&self.section("asking-runs", runs, ""));
        html.push_str(&self.section("asking-talks", talks, ""));
        html.push_str(
            "<p class=\"quiet\">To allow a tool’s command or a connection, or to answer an agent \
             that runs elsewhere, use Flab’s page.</p>",
        );
        for (title, lists, none) in [
            ("Runs that go on or wait", &["runs"][..], "None."),
            ("Conversations that work", &["talks"], "None."),
            (
                "What failed lately",
                &["failed-runs", "failed-talks"],
                "Nothing.",
            ),
            ("Your extensions and workspaces", &["extensions"], "None."),
            ("All runs, with their evidence", &["all-runs"], "None."),
        ] {
            let _ = write!(html, "<h2>{title}</h2>");
            let listed: Vec<_> = lists
                .iter()
                .map(|name| (*name, self.list(name, "", FIRST)))
                .collect();
            if listed
                .iter()
                .all(|(_, one)| matches!(one, Ok(listed) if listed.html.is_empty()))
            {
                let _ = write!(html, "<p class=\"quiet\">{none}</p>");
            }
            if lists == ["extensions"] {
                html.push_str(&self.about_extensions());
            }
            for (name, listed) in listed {
                html.push_str(&self.section(name, listed, ""));
            }
        }
        html
    }

    fn one_list(&self, what: &str, after: &str) -> String {
        let title = match what {
            "asking-runs" => "Runs that ask you",
            "asking-talks" => "Conversations that ask you",
            "runs" => "Runs that go on or wait",
            "talks" => "Conversations that work",
            "failed-runs" => "Runs that failed or stopped half way",
            "failed-talks" => "Conversations that stopped half way",
            "extensions" => "Your extensions and workspaces",
            _ => "All runs",
        };
        let mut html = format!("<h2>{title}</h2>");
        html.push_str(&self.section(what, self.list(what, after, PAGE), after));
        html
    }

    fn section(&self, name: &str, listed: Result<Listed>, after: &str) -> String {
        let listed = match listed {
            Ok(listed) => listed,
            Err(error) => {
                return format!(
                    "<p class=\"notice\">This can’t be read: {}</p>",
                    text(&error.to_string())
                );
            }
        };
        let mut html = listed.html.concat();
        if let Some(more) = listed.more {
            html.push_str(&self.button("Show more", "list", &[("what", name), ("after", &more)]));
        } else if !after.is_empty() {
            html.push_str(&self.button("From the start", "list", &[("what", name)]));
        }
        html
    }

    fn list(&self, what: &str, after: &str, most: usize) -> Result<Listed> {
        let core = &self.recovery.core;
        Ok(match what {
            "extensions" => self.extensions(after, most),
            "asking-talks" | "talks" | "failed-talks" => {
                let state = match what {
                    "asking-talks" => "asking",
                    "talks" => "working",
                    _ => "interrupted",
                };
                let found = core.list_conversations(&ConversationFilter {
                    state: Some(state.to_owned()),
                    before: (!after.is_empty()).then(|| after.to_owned()),
                    limit: Some(most),
                    ..ConversationFilter::default()
                })?;
                let last = found.conversations.last();
                let more = last
                    .filter(|_| found.more)
                    .map(|one| one.reference.id.clone());
                let shown = found.conversations.iter().map(|one| {
                    if what == "asking-talks" {
                        let id = &one.reference.id;
                        let asked = self.requests(id).and_then(|asked| {
                            let stop = self.stop_button(id)?;
                            Ok(format!("{asked}<div class=\"buttons\">{stop}</div>"))
                        });
                        asked.unwrap_or_else(|error| format!("<p>{}</p>", text(&error.to_string())))
                    } else {
                        self.talk_row(one)
                    }
                });
                Listed {
                    html: shown.collect(),
                    more,
                }
            }
            _ => {
                let mut runs = core.list_runs(&Filter::default())?;
                runs.retain(|run| match what {
                    "asking-runs" => matches!(run.state, State::Waiting { .. }),
                    "runs" => matches!(
                        run.state,
                        State::Queued | State::Running | State::Waiting { .. }
                    ),
                    "failed-runs" => matches!(
                        run.state,
                        State::Unknown
                            | State::Finished {
                                result: RunResult::Failed,
                                ..
                            }
                    ),
                    _ => true,
                });
                part(
                    runs,
                    |run| run.reference.id.clone(),
                    after,
                    most,
                    |run| {
                        if what == "asking-runs" {
                            self.asking_run(run)
                        } else {
                            self.run_row(run)
                        }
                    },
                )
            }
        })
    }

    fn run_row(&self, run: &Summary) -> String {
        let id = &run.reference.id;
        let mut html = format!(
            "<section class=\"card\"><h3>{}</h3><p class=\"quiet\">{}{}</p><div class=\"buttons\">{}",
            text(&run.title),
            text(&state_words(&run.state)),
            run.product
                .as_deref()
                .map(|product| format!(" · {}", text(product)))
                .unwrap_or_default(),
            self.button("Look", "run", &[("run", id)]),
        );
        if !matches!(run.state, State::Finished { .. }) {
            html.push_str(&self.button("Cancel the run", "ask-cancel", &[("run", id)]));
        }
        html + "</div></section>"
    }

    fn asking_run(&self, run: &Summary) -> String {
        match self.recovery.core.run(&run.reference.id) {
            Ok(run) => self.question(&run, true),
            Err(error) => format!("<p>{}</p>", text(&error.to_string())),
        }
    }

    /// The question of a run with its answers.
    fn question(&self, run: &Run, with_look: bool) -> String {
        let State::Waiting { question } = &run.summary.state else {
            return String::new();
        };
        let id = &run.summary.reference.id;
        let mut html = format!(
            "<section class=\"card\"><h3>{}</h3><p class=\"quiet\">The stage {} asks</p>{}",
            text(&run.summary.title),
            text(&question.stage),
            block("Question", &question.text)
        );
        if let About::Limits(limits) = &question.about {
            let used = json!(run.usage);
            let _ = write!(
                html,
                "{}{}{}",
                block("Limits that are reached", &lines(&json!(limits))),
                block("Used", &lines(&used)),
                block("Allowed", &lines(&json!(run.allowed))),
            );
        }
        for warning in &run.warning {
            let what = match (warning.binary, warning.size) {
                (true, _) => "a binary file".to_owned(),
                (false, Some(size)) => format!("large, {size} bytes"),
                (false, None) => "large".to_owned(),
            };
            let _ = write!(
                html,
                "<p class=\"notice\">{} is {}.</p>",
                text(&warning.name),
                text(&what)
            );
        }
        let number = question.id.to_string();
        let seen = seen_question(id, question);
        html.push_str(&form(
            self.key,
            "answer-run",
            &[("run", id), ("question", &number), ("seen", &seen)],
        ));
        let _ = write!(
            html,
            "<label class=\"label\" for=\"m-{id}\">A message for the next worker, if you like</label>\
             <textarea id=\"m-{id}\" name=\"message\" rows=\"2\" autocomplete=\"off\"></textarea>\
             <div class=\"buttons\">",
            id = text(id)
        );
        for option in &question.options {
            let _ = write!(
                html,
                "<button name=\"answer\" value=\"{option}\">{option}</button>",
                option = text(option)
            );
        }
        html.push_str("</div></form>");
        if with_look {
            html.push_str(&self.button("Read its evidence", "run", &[("run", id)]));
        }
        html + "</section>"
    }

    fn run(&self, id: &str) -> Result<String> {
        let run = self.recovery.core.run(id)?;
        let mut html = format!(
            "<h2>{}</h2><p class=\"quiet\">{}</p>",
            text(&run.summary.title),
            text(&state_words(&run.summary.state))
        );
        if let State::Finished {
            reason: Some(reason),
            ..
        } = &run.summary.state
        {
            html.push_str(&block("Why", reason));
        }
        html.push_str(&self.question(&run, false));
        if !matches!(run.summary.state, State::Finished { .. }) {
            html.push_str(&self.button("Cancel the run", "ask-cancel", &[("run", id)]));
        }
        let work = run.summary.work.as_ref();
        let work = work.and_then(|work| self.recovery.core.work(&work.id).ok());
        if let Some(work) = work.filter(|work| !work.text.is_empty()) {
            html.push_str(&block("What it is about", &work.text));
        }
        if let Some(of) = &run.summary.of {
            let name = of.url.as_ref().unwrap_or(&of.reference);
            let what = format!("{} at {}, in {}", name, of.commit, of.repository);
            html.push_str(&block("What it checks", &what));
        }
        for problem in &run.summary.problems {
            let _ = write!(html, "<p class=\"notice\">{}</p>", text(problem));
        }
        if let Some(branch) = &run.branch {
            html.push_str(&block("Branch", &branch.name));
        }
        for visit in &run.visits {
            let _ = write!(
                html,
                "<section class=\"card\"><h3>{}</h3><p class=\"quiet\">{}</p>",
                text(&visit.stage),
                text(visit.outcome.as_deref().unwrap_or("not finished"))
            );
            for said in &visit.said {
                html.push_str(&block("The agent said", said));
            }
            html.push_str("<div class=\"buttons\">");
            for evidence in &visit.evidence {
                let label = match &evidence.about {
                    model::About::Diff => "Diff".to_owned(),
                    model::About::Check { name, status, .. } => {
                        format!("Check {name}: {}", lines(&json!(status)))
                    }
                    model::About::Log { name } => format!("Log {name}"),
                };
                let id = &evidence.reference.id;
                html.push_str(&self.button(&label, "evidence", &[("evidence", id)]));
            }
            html.push_str("</div></section>");
        }
        Ok(html)
    }

    fn confirm(&self, id: &str) -> Result<String> {
        let run = self.recovery.core.run(id)?;
        if matches!(run.summary.state, State::Finished { .. }) {
            return self.run(id);
        }
        Ok(format!(
            "<h2>Cancel this run?</h2><p><strong>{}</strong></p><p>This ends the work of its agent, \
             and can’t be undone.</p><div class=\"buttons\">{}{}</div>",
            text(&run.summary.title),
            self.button("No, go back", "run", &[("run", id)]),
            self.button("Yes, cancel the run", "cancel", &[("run", id)]),
        ))
    }

    fn evidence(&self, id: &str, offset: u64) -> Result<String> {
        let content = self.recovery.core.evidence(id, offset, PART)?;
        let (run, _) = id.split_once('/').unwrap_or((id, ""));
        let (size, next) = (content.size, content.next);
        let mut html = format!(
            "<h2>Evidence</h2>{}<p class=\"quiet\">{size} bytes, from byte {offset}</p>{}<div \
             class=\"buttons\">",
            self.button("Back to the run", "run", &[("run", run)]),
            block("As it is", &content.body.into_text()),
        );
        if let Some(next) = next {
            let next = next.to_string();
            html.push_str(&self.button(
                "Next part",
                "evidence",
                &[("evidence", id), ("offset", &next)],
            ));
        }
        html.push_str(&self.button("Download", "download", &[("evidence", id)]));
        Ok(html + "</div>")
    }

    fn talk_row(&self, one: &ConversationSummary) -> String {
        let id = &one.reference.id;
        let mut html = format!("<section class=\"card\"><h3>{}</h3>", text(&one.title));
        if let Some(product) = &one.product {
            let _ = write!(html, "<p class=\"quiet\">{}</p>", text(product));
        }
        let _ = write!(
            html,
            "<div class=\"buttons\">{}",
            self.button("Look", "talk", &[("conversation", id)])
        );
        if can_stop(one) {
            html.push_str(&self.stop_button(id).unwrap_or_default());
        }
        html + "</div></section>"
    }

    fn stop_button(&self, id: &str) -> Result<String> {
        let conversation = self.recovery.core.conversation(id)?;
        let turn = conversation.more.map(|more| more.turn).unwrap_or_default();
        let turn = turn.to_string();
        Ok(self.button("Stop", "stop", &[("conversation", id), ("turn", &turn)]))
    }

    fn talk(&self, id: &str) -> Result<String> {
        let conversation = self.recovery.core.conversation(id)?;
        let summary = &conversation.summary;
        let mut html = format!("<h2>{}</h2>", text(&summary.title));
        let state = summary.state.map_or("can’t be read", crate::state_name);
        let _ = write!(html, "<p class=\"quiet\">It is {state}.</p>");
        for problem in &summary.problems {
            let _ = write!(html, "<p class=\"notice\">{}</p>", text(problem));
        }
        if can_stop(summary) {
            html.push_str(&self.stop_button(id)?);
        }
        html.push_str(&self.requests(id)?);
        html.push_str(
            "<p class=\"quiet\">To read it all or to write in it, open it on Flab’s page.</p>",
        );
        Ok(html)
    }

    /// What the agents of a conversation ask, each with all of it and its answers.
    fn requests(&self, id: &str) -> Result<String> {
        let conversation = self.recovery.core.conversation(id)?;
        let title = &conversation.summary.title;
        let Some(more) = &conversation.more else {
            return Ok(String::new());
        };
        let place = match &more.place {
            Place::Copy { repository, .. } => {
                format!("In a private copy of {}", repository.display())
            }
            Place::Folder {
                path, flab: true, ..
            } => format!("In your Flab repository {}", path.display()),
            Place::Folder { path, .. } => format!("In your own folder {}", path.display()),
            Place::Empty => "In an empty folder of its own".to_owned(),
        };
        let mut html = String::new();
        let mut left = asked::MOST;
        for (at, open) in more.open.iter().enumerate() {
            let size = asked::size(&open.request);
            // One that is too long takes only a line here.
            let too_long = size > asked::MOST;
            if at == ASKED || !too_long && size > left {
                let _ = write!(
                    html,
                    "<p class=\"notice\">There are {} more questions in this conversation. They \
                     come here when you have answered these.</p>",
                    more.open.len() - at
                );
                break;
            }
            if !too_long {
                left -= size;
            }
            let agent = more.agents.iter().find(|agent| agent.id == open.agent);
            let who = match agent.and_then(|agent| agent.title.as_deref()) {
                _ if open.agent == "main" => "The agent".to_owned(),
                Some(title) => format!("The agent “{title}”"),
                None => "An agent that another one started".to_owned(),
            };
            let seen = seen_request(id, open);
            let fields = [
                ("conversation", id),
                ("request", open.id.as_str()),
                ("seen", seen.as_str()),
            ];
            let asks = if open.kind == Kind::Form {
                "asks you to fill in a form"
            } else {
                "asks for permission"
            };
            let _ = write!(
                html,
                "<section class=\"card\"><h3>{}: {} {asks}</h3>{}",
                text(title),
                text(&who),
                block("Where it works", &place)
            );
            if too_long {
                html.push_str(
                    "<p class=\"notice\">This is too long for this screen. Read it on Flab’s page, \
                     in its conversation. Here you can’t allow it.</p>",
                );
            } else {
                html.push_str(&asked::write(&open.request));
            }
            if open.kind == Kind::Form {
                html.push_str(
                    "<p>Answer this form on Flab’s page, in its conversation. Here you can only skip \
                     it.</p>",
                );
                html.push_str(&self.button("Skip the form", "skip", &fields));
            } else {
                self.answers(&mut html, open, &fields);
            }
            html.push_str("</section>");
        }
        Ok(html)
    }

    /// They come after all of what is asked, so that nobody gets to them without passing it.
    fn answers(&self, html: &mut String, open: &Open, fields: &[(&str, &str)]) {
        if asked::is_hidden(&open.request) {
            html.push_str(
                "<p>Flab can’t show all of it, such as a picture or a sound, so it doesn’t offer to \
                 allow it, here or on its page.</p>",
            );
        } else if !open.answers.contains(&talk::Choice::Once) {
            html.push_str(
                "<p>The engine offers no way to allow only this, so you can only say no.</p>",
            );
        }
        if open.answers.contains(&talk::Choice::Conversation) {
            html.push_str("<p>To allow it for the whole conversation, answer on Flab’s page.</p>");
        }
        let id = text(fields[1].1);
        let of = text(fields[0].1);
        html.push_str(&form(self.key, "deny", fields));
        let _ = write!(
            html,
            "<label class=\"label\" for=\"m-{of}-{id}\">What to do instead, if you say no</label>\
             <textarea id=\"m-{of}-{id}\" name=\"message\" rows=\"2\" autocomplete=\"off\"></textarea>\
             <div class=\"buttons\"><button>No</button></div></form>"
        );
        if may_allow(open) {
            let _ = write!(
                html,
                "<div class=\"buttons\">{}</div>",
                self.button("Allow once", "allow", fields)
            );
        }
    }

    fn about_extensions(&self) -> String {
        let found = self.recovery.tools.extensions();
        let mut html = String::from(
            "<p class=\"quiet\">Off is for you, on this computer. Nothing in Git changes.</p>",
        );
        for problem in found.problems {
            let _ = write!(html, "<p class=\"notice\">{}</p>", text(&problem));
        }
        if found.flab.is_none() {
            html.push_str("<p class=\"quiet\">Flab knows no Flab repository here.</p>");
        }
        html
    }

    fn extensions(&self, after: &str, most: usize) -> Listed {
        let found = self.recovery.tools.extensions();
        let name = |one: &crate::tools::InstalledExtension| {
            format!("{}/{}", kind_name(one.kind), one.name)
        };
        part(found.list, name, after, most, |one| {
            let kind = kind_name(one.kind);
            let off = if one.off { ", off" } else { "" };
            let mut html = format!(
                "<section class=\"card\"><h3>{}</h3><p class=\"quiet\">{kind}{off}</p>",
                text(&one.name)
            );
            html.push_str(&wrong(&one.problems));
            let fields = [("kind", kind), ("name", one.name.as_str())];
            let (label, action) = if one.off {
                ("Turn on", "on")
            } else {
                ("Turn off", "off")
            };
            let _ = write!(
                html,
                "<div class=\"buttons\">{}{}</div></section>",
                self.button(label, action, &fields),
                self.button("Last change", "extension", &fields),
            );
            html
        })
    }

    fn extension(&self, kind: &str, name: &str) -> Result<String> {
        let found = self.recovery.tools.extensions();
        let one = found
            .list
            .iter()
            .find(|one| kind_name(one.kind) == kind && one.name == name);
        let mut html = format!("<h2>{}</h2>", text(name));
        let Some(one) = one else {
            html.push_str("<p>There is no such one now.</p>");
            return Ok(html);
        };
        let fields = [("kind", kind), ("name", name)];
        let (label, action, is) = if one.off {
            ("Turn on", "on", "off")
        } else {
            ("Turn off", "off", "on")
        };
        let _ = write!(
            html,
            "<p class=\"quiet\">A {kind}. On this computer it is {is}.</p>{}",
            self.button(label, action, &fields)
        );
        html.push_str(&wrong(&one.problems));
        let (Some(flab), Some(place)) = (&found.flab, &one.place) else {
            html.push_str(
                "<p>It isn’t in your Flab repository, so Flab knows no history of it.</p>",
            );
            return Ok(html);
        };
        match Repository::open_at_top(flab).and_then(|repository| repository.last_change_of(place))
        {
            Ok(last) => html.push_str(&last_change(&last)),
            Err(error) => {
                let _ = write!(html, "<p class=\"notice\">{}</p>", text(&error.to_string()));
            }
        }
        Ok(html)
    }
}

fn kind_name(kind: Extension) -> &'static str {
    match kind {
        Extension::Tool => "tool",
        Extension::Connector => "connector",
        Extension::Workspace => "workspace",
        Extension::Added => "extension",
    }
}

/// One word in a command for a shell.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// The first of what is wrong with something. One file can have thousands of mistakes.
fn wrong(problems: &[String]) -> String {
    let shown = problems.iter().take(WRONG);
    let mut html: String = shown.map(|one| block("What is wrong", one)).collect();
    if problems.len() > WRONG {
        let _ = write!(html, "<p>And {} more.</p>", problems.len() - WRONG);
    }
    html
}

/// The first of many files, one in a line.
fn some_of(files: &[String]) -> String {
    let mut lines: Vec<_> = files.iter().take(FILES).cloned().collect();
    if files.len() > FILES {
        lines.push(format!("and {} more", files.len() - FILES));
    }
    lines.join("\n")
}

fn last_change(last: &crate::repository::LastChange) -> String {
    let mut html = String::new();
    let top = last.top.display().to_string();
    // Flab asked Git about this one place, so the command names only it, also if its name has a
    // `*` or starts with `:`.
    let git = format!("git --literal-pathspecs -C {}", quoted(&top));
    let place = quoted(&last.place);
    // A command with a character that doesn't show would be another one when copied. In fish, a `\`
    // before the end of a quoted text keeps it open, and the name could go on as a command.
    let is_plain = |text: &str| page::is_plain(text) && !text.contains('\\');
    let can_say = is_plain(&top) && is_plain(&last.place);
    if !can_say {
        html.push_str(
            "<p>Its name has a character that a shell can read as something else, so Flab shows no \
             command for it.</p>",
        );
    }
    if !last.not_committed.is_empty() {
        html.push_str(&block("Not committed", &some_of(&last.not_committed)));
        if can_say {
            html.push_str(&block(
                "To set that aside (git stash pop brings it back)",
                &format!("{git} stash push --include-untracked -- {place}"),
            ));
        }
    }
    let Some(commit) = &last.commit else {
        html.push_str("<p>Git has no commit of it.</p>");
        return html;
    };
    let about = format!(
        "{}\n{} · {}\n{}",
        commit.message, commit.by, commit.at, commit.hash
    );
    html.push_str(&block("Last commit", &about));
    html.push_str(&block("Files", &some_of(&commit.files)));
    if !commit.was_before {
        html.push_str(
            "<p>This commit added it, so there is no earlier version. Turn it off instead.</p>",
        );
    } else if can_say {
        let short: String = commit.hash.chars().take(12).collect();
        html.push_str(&block(
            "To go back to before this commit",
            &format!(
                "{git} restore --source={} --staged --worktree -- {place} && {git} commit -m \
                 'Go back to before {short}' -- {place}",
                // Without quotes, `^` can be a pattern for zsh.
                quoted(&format!("{}^", commit.hash))
            ),
        ));
    }
    html
}

/// A value as lines that a person reads.
fn lines(value: &Value) -> String {
    match value {
        Value::Object(all) => all
            .iter()
            .filter(|(_, value)| !value.is_null())
            .map(|(name, value)| format!("{name}: {}", lines(value)))
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Array(all) => all.iter().map(lines).collect::<Vec<_>>().join(", "),
        Value::String(one) => one.clone(),
        other => other.to_string(),
    }
}

fn state_words(state: &State) -> String {
    match state {
        State::Queued => "It hasn’t started".to_owned(),
        State::Running => "Running".to_owned(),
        State::Waiting { .. } => "Waiting for you".to_owned(),
        State::Finished { result, .. } => match result {
            RunResult::Succeeded => "Succeeded",
            RunResult::Failed => "Failed",
            RunResult::Cancelled => "Cancelled",
        }
        .to_owned(),
        State::Unknown => "Stopped half way".to_owned(),
    }
}
