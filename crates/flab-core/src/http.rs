//! The operations as HTTP and JSON, with server-sent events for what changes.
//!
//! | Request | Result |
//! | --- | --- |
//! | `POST /api/here` | Proves to a page that this is Flab, before the page sends anything |
//! | `POST /api/sign-in` | Exchanges the code of a link from `flab open` for a key, once |
//! | `GET /api/products` | Products, by name |
//! | `GET /api/products/{name}` | One product |
//! | `GET /api/notes?q=` | The notes of products |
//! | `GET /api/notes/{product}/{name}` | One note |
//! | `POST /api/notes/{product}/{name}/save` | Shows the plan for writing one, and writes what was agreed to. Only a person |
//! | `GET /api/factories` | The factories of the latest commit of your Flab repository |
//! | `GET /api/tools` | The tools of your Flab repository, as they are now, with their mistakes |
//! | `GET /api/workspaces` | The workspaces that are files there, with their layout, their mistakes and which tools with commands you opened |
//! | `POST /api/workspaces` | Makes a workspace of your own, empty or as a copy: `{"title", "icon", "name", "from", "to", "opened"}`. Answers `{"name"}`. Only for Flab's page |
//! | `POST /api/workspaces-order` | Sets the order and which are hidden: `{"seen": turn, "order", "hidden"}`. Only for Flab's page |
//! | `POST /api/workspaces/{name}/remove` | Removes a workspace that you made and that has no file, or with `{"back": true}` brings it back. Only for Flab's page |
//! | `POST /api/workspaces/{name}/open` | Says that the tool in a place may start, with `{"key": key}` of that panel. Only for Flab's page |
//! | `POST /api/workspaces/{name}/arrange` | Changes what you arranged: `{"seen": turn, "to": {"base", "columns", "phone"}, "opened": [ids]}`, without `to` to go back, or with `"undo": true`. Only for Flab's page |
//! | `POST /api/workspaces/{name}/settings` | Sets your settings of a panel: `{"panel": id, "values": {name: value}}`, with `null` to go back to what is shared. Only for Flab's page |
//! | `POST /api/workspaces/{name}/file` | Writes what you arranged into the file, as one commit: `{"do": "save", "seen": turn}`, or `"go_back"` with a `commit`, or `"remove"`. First answers with a plan, and does it with its `agree`. Never pushes. Only for Flab's page |
//! | `GET /api/workspaces/{name}/history` | The commits of the file. Only for Flab's page |
//! | `POST /api/workspaces/{name}/use` | With `{"use": true}`, a file with the name of one of Flab's own takes its place on this computer. Only for Flab's page |
//! | `GET /api/tools/{name}/source?version=&at=` | The file and line that a place in the built code comes from. `at` is `main.js:1:2`, or several with commas |
//! | `POST /api/tools/{name}/commands/{command}/run` | Runs a command that the tool names, with `{"values": {}}`, and with `preview` from an unsaved version. Closing the connection ends it. With `"follow": true`, the output comes as it is printed, in lines of JSON. The result can be `asks`: then a person has to allow it first |
//! | `POST /api/tools/{name}/commands/{command}/allow` | Allows the `content` of such a question. Only for Flab's page |
//! | `POST /api/tools/{name}/commands/{command}/withdraw` | Takes that back |
//! | `POST /api/products/{name}/prepare/allow` | Allows the commands that prepare a private copy, as `{"repository", "content"}` names them. Only for Flab's page |
//! | `POST /api/products/{name}/prepare/withdraw` | Takes that back |
//! | `GET /api/connections` | The connections and what can be connected, for the form. Not for tools |
//! | `POST /api/connections/look` | What each connection has, with `{"seen": stamp, "again": false}`. This is what makes Flab ask them. Not for tools |
//! | `GET /api/repositories` | The repositories that products, work items and connections have shown. Asks no connection. Not for tools |
//! | `POST /api/agents/look` | The agents that connections give, and how those connections are, with the same body and `within`, a number of seconds: an answer that isn't older is good enough. This is what makes Flab ask them. Not for tools |
//! | `POST /api/automations/look` | What starts without the person: their own end of the day, what connections read elsewhere and what products declare, with `{"again": false}`. This is what makes Flab ask those connections. Flab starts, pauses and changes none of them here. Not for tools |
//! | `GET /api/agents/connections` | The connections that give agents, by name. This asks none of them. Not for tools |
//! | `POST /api/agents/of` | What a conversation started elsewhere, with `{"conversation": id}`, or all agents of one connection, with `{"connection": name}`, as `look` gives them. It asks the connections that this is about, and no others. Not for tools |
//! | `POST /api/connections/{name}/ticket` | One ticket with its text, by its `id` |
//! | `GET /api/connections/{name}/question` | What a person has to see before the connection can run, or `null`. Not for tools |
//! | `POST /api/connections/{name}/allow` | Allows the `content` of such a question. Only for Flab's page |
//! | `POST /api/connections/{name}/withdraw` | Takes that back. Not for tools |
//! | `POST /api/connections/{name}/would-allow` | What saving this `connection` would allow, with the `base` that was seen: a `question` as in `/question`, or nothing. `asks_after` says that Flab asks once it is saved. Writes nothing. Only for Flab's page |
//! | `POST /api/connections/{name}/save` | Keeps a [`crate::tools::NewConnection`] in the person's own file. `saw`, the `content` of what `/would-allow` showed, is the yes to it. Removing a shared one first answers with a plan. Only for Flab's page |
//! | `POST /api/connections/{name}/mine` | Turns a shared one off or on for the person, or keeps theirs when it is gone. Only for Flab's page |
//! | `POST /api/connections/{name}/share` | Writes some of the person's values into the shared file, after a plan. Only for Flab's page |
//! | `POST /api/connections/{name}/change` | Answers, writes to, wakes or cancels an agent of the connection, with [`crate::tools::NewChange`]. Only for Flab's page. See [`connections`] |
//! | `GET /api/connections/{name}/changes?id=` | What was changed so, and how each ended. Not for tools |
//! | `GET /api/panels` | The kinds, fields and blocks that a panel can have |
//! | `GET /api/tools/{name}/draft` | The `extension.yaml` of a tool in its parts, for the form |
//! | `GET /api/tool-maker` | The engine and the model that make a tool when somebody asks for one |
//! | `POST /api/tool-requests` | Has an agent make a tool, or change one, with [`crate::tools::NewAsk`]. Returns its run. Only for Flab's page |
//! | `POST /api/tools/{name}/preview` | Builds `{"draft": {}}`, or what an agent made in `{"run": "..."}` or `{"conversation": {"id": "...", "revision": 1}}`, without saving it. Only for Flab's page |
//! | `POST /api/tools/{name}/edit` | Changes the Flab repository with [`crate::tools::Edit`]. First answers with a plan, and does it when `agree` names that plan. Only for Flab's page |
//! | `GET /api/tools/{name}/changes` | The commits that changed a tool |
//! | `GET /api/removed-tools` | The names of tools that were removed, and what keeps Flab from changing any |
//! | `GET /api/share` | What of the Flab repository can be given away, and the author that a commit would have. Only for Flab's page |
//! | `POST /api/share` | Makes a folder to give away with [`crate::tools::ShareRequest`]. First answers with everything that would be public, and makes it when `agree` names what the person saw. Sends nothing anywhere. See [`share`] |
//! | `GET /api/added` | The extensions of others in the Flab repository and on this computer, and whether they are in use. Not for tools |
//! | `POST /api/added` | Adds, updates, removes or copies one with [`crate::tools::ChangeAdded`]. First answers with the one question, and does it when `agree` names what the person saw. Only for Flab's page. See [`added`] |
//! | `GET /api/work?state=&product=&waiting=&due=&part_of=&time_zone=` | Work items, the newest first. See [`WorkFilter`]. One with others below it says how many are open and closed, in `below` |
//! | `POST /api/work` | Creates one from [`NewWork`], also below another one |
//! | `POST /api/work/read-line` | Finds the date in `{"line": "...", "time_zone": "..."}`, and changes nothing |
//! | `GET /api/work/{id}` | One work item |
//! | `GET /api/work/{id}/history` | Every change, with the values before it |
//! | `POST /api/work/{id}/change` | Changes some fields with [`ChangeWork`]. `part_of` puts it below another one, and `links` is only for a person on Flab's page |
//! | `POST /api/work/{id}/close` | Closes it |
//! | `GET /api/work/{id}/notes?versions=&before=` | The [notes](crate::Notes) of a goal and whether its conversations can write them, and with `versions=true` the last ones, the newest first. A tool needs `flab/work` in its `reads` |
//! | `POST /api/work/{id}/notes/change` | Puts another text in their place, with [`ChangeNotes`]. Going back to a version is this too. Only for Flab's page, as the next two |
//! | `POST /api/work/{id}/notes/allow` | Conversations on this goal may write its notes and add items below it |
//! | `POST /api/work/{id}/notes/withdraw` | Takes that back. After the answer, nothing more is written |
//! | `POST /api/work/{id}/reopen` | Opens it again |
//! | `/api/conversations/{id}/repository...` | Commit, push, a pull request and its checks: see the module `outward` |
//! | `POST /api/branches/look` | Gets a branch or a pull request from elsewhere with [`crate::NewLook`], and says whose it is, what it changes and which commands would run. Runs nothing of it. Only for Flab's page |
//! | `GET /api/runs?product=&work=` | Runs, the newest first |
//! | `POST /api/runs/notes` | The notes of the product that a run would get, from [`crate::NewNotesLook`] |
//! | `POST /api/runs` | Starts one from [`NewRun`]. With `of`, on such a branch, which is only for Flab's page |
//! | `GET /api/runs/{id}` | Everything about a run |
//! | `POST /api/runs/{id}/answer` | Answers its question with [`NewAnswer`] |
//! | `POST /api/runs/{id}/cancel` | Cancels it and waits until it stopped |
//! | `POST /api/runs/{id}/resume` | Continues it if its runner is gone |
//! | `GET /api/runs/{id}/evidence/{attempt}/{name}?offset=&limit=&of=` | A diff or a log, or a part of it. The id can also be that of a conversation, but not with `of=run` |
//! | `GET /api/day/{id}?time_zone=` | What Flab understands of your file for `today`, without where it is |
//! | `GET /api/day-file?time_zone=` | Where that file is, and what is wrong with it. Not for tools |
//! | Conversations, their engines and the models of each engine | See [`talk`] |
//! | A terminal in the folder of a conversation | Only for Flab's page. See [`terminals`] |
//! | `POST /api/local-pages`, `GET /local-page/{id}` | The page of a server on this computer, beside the conversation. Only for Flab's page. See [`local_pages`] |
//! | `POST /api/query` | Answers `{"query": {...}, "time_zone": "..."}`, and changes nothing. The query is like the one of a panel. See [`crate::Answer`] |
//! | Shared records, actions, published events and what tools store | See [`shared`] |
//! | `GET /recovery`, `POST /recovery` | The recovery screen, plain HTML with its own key and no header. See [`recovery`] |
//! | `/api/end-of-day...` | Your own end of the day: see the module `end_of_day` |
//! | `GET /api/events?after=` | What changes from now on, or after a cursor. `notes.changed` names the work item, for a new text and for the right to write one. `conversation.grew` has no cursor: it comes for a conversation that somebody [follows](Core::news). A comment follows 20 ms after the last event of a burst, so that it arrives in WebKit |
//!
//! Every request needs the header `Authorization: Bearer <secret>`, except the one to sign in. The
//! secret is the token of this data folder, or the key of a page. Errors are `{"error": "..."}`.
//!
//! The secret also says who asks, and nothing in a request can change that. Only a page can add the
//! header `Flab-Claimed-Tool: <name>`, if it asks for one of its tools. Flab records that as a claim.
//! The key of an agent is known here, and refused: agents have operations of their own, over MCP.
//!
//! Everything else outside `/api` is Flab's page and the tools. See [`site`].

mod added;
mod branches;
mod commands;
mod connections;
mod day;
mod edits;
mod end_of_day;
mod factories;
pub(crate) mod local_pages;
mod outward;
mod product_notes;
mod ready;
mod recovery;
mod share;
mod shared;
mod site;
mod talk;
mod terminals;
mod workspaces;

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{self, Write};
use std::net::{Ipv4Addr, Ipv6Addr};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{FromRequest, FromRequestParts, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router, extract};
use flab_runner::asker::{Asker, Who};
use futures_util::stream::{self, Stream};
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::attention;
use crate::entries::LOOK;
use crate::error::at;
use crate::interface::Interface;
use crate::model::Changes;
use crate::sign_in::{Question, ThisServe};
use crate::terminals::Terminals;
use crate::tools::Tools;
use crate::{
    ChangeNotes, ChangeWork, Core, Error, Filter, Moment, NewAnswer, NewNotesLook, NewRun, NewWork,
    NotesFilter, Result, WorkFilter, secret,
};
use local_pages::LocalPages;
use site::Site;

const HERE: &str = "/api/here";
const SIGN_IN: &str = "/api/sign-in";
/// The longest one is of somebody else, with its author, its extension and its folder.
const LONGEST_NAME: usize = 160;
const CLAIMED_TOOL: header::HeaderName = header::HeaderName::from_static("flab-claimed-tool");
const MIB: u64 = 1024 * 1024;
/// How much of some evidence is sent unless the client asks for less or more.
const PART: u64 = 4 * MIB;
const LARGEST_PART: u64 = 16 * MIB;
/// How often to look for changes while a client listens. Nothing happens without one.
const POLL: Duration = Duration::from_millis(200);
/// How long after the last of what a stream sends something else follows. WebKit's `fetch` holds
/// the end of a burst back until more data comes, and would otherwise wait for the next thing that
/// happens, or for the keep-alive. See `docs/experiments/0081-can-flab-be-a-desktop-app-with-tauri.md`.
const FLUSH: Duration = Duration::from_millis(20);
/// As many lines of the stack of an error as are looked up.
const MOST_PLACES: usize = 20;

/// The same port on both addresses of this computer.
///
/// Browsers try both for `localhost`. If Flab had only one, another program could answer on the other
/// one, pass for Flab and get the key that the page keeps.
pub struct Listeners {
    port: u16,
    v4: TcpListener,
    /// Missing on a computer without IPv6.
    v6: Option<TcpListener>,
}

impl Listeners {
    /// Port 0 takes any free one.
    pub async fn bind(port: u16) -> io::Result<Self> {
        let mut attempts = 0;
        loop {
            attempts += 1;
            match Self::try_bind(port).await {
                // The one that was free on the first address was taken on the second.
                Err(error)
                    if port == 0 && error.kind() == io::ErrorKind::AddrInUse && attempts < 20 => {}
                result => return result,
            }
        }
    }

    async fn try_bind(port: u16) -> io::Result<Self> {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let port = v4.local_addr()?.port();
        let v6 = match TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
            Ok(v6) => Some(v6),
            Err(error) if no_ipv6(&error) => None,
            Err(error) => return Err(error),
        };
        Ok(Self { port, v4, v6 })
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

fn no_ipv6(error: &io::Error) -> bool {
    const EAFNOSUPPORT: i32 = if cfg!(target_os = "linux") { 97 } else { 47 };
    error.kind() == io::ErrorKind::AddrNotAvailable || error.raw_os_error() == Some(EAFNOSUPPORT)
}

/// Serves requests until the returned future is dropped.
pub async fn serve(
    core: Core,
    listeners: Listeners,
    token: String,
    interface: Interface,
    tools: Tools,
    terminals: Terminals,
) -> io::Result<()> {
    let this = ThisServe::new(listeners.port).map_err(io::Error::other)?;
    let forgetting = core.clone().keep_forgetting_looks();
    let router = router(core, interface, tools.clone(), terminals, this, token);
    tokio::select! {
        served = answer_on(listeners, router) => served,
        () = tools.watch() => Ok(()),
        () = forgetting => Ok(()),
    }
}

/// Answers until the returned future is dropped.
async fn answer_on(listeners: Listeners, router: Router) -> io::Result<()> {
    let Listeners { v4, v6, .. } = listeners;
    // Gone as soon as this future is, which is before the runtime cuts off what still works.
    let serving = Arc::new(());
    let router = failing_only_while(&serving, router);
    let first = axum::serve(v4, router.clone()).into_future();
    let second = async {
        match v6 {
            Some(v6) => axum::serve(v6, router).await,
            None => Ok(()),
        }
    };
    tokio::try_join!(first, second).map(|_| ())
}

/// Holds back that something failed when Flab stops meanwhile.
///
/// Work that is cut off then fails for no reason of its own. A page that is told so takes it for the
/// state of things, such as products that can't be read, and puts away what it shows. Without an
/// answer it knows that Flab is gone, keeps what it has and asks again later.
fn failing_only_while(serving: &Arc<()>, router: Router) -> Router {
    let serving = Arc::downgrade(serving);
    router.layer(middleware::from_fn(move |request: Request, next: Next| {
        let serving = serving.clone();
        async move {
            let response = next.run(request).await;
            if response.status().is_server_error() && serving.strong_count() == 0 {
                // The connection closes with the runtime.
                std::future::pending::<()>().await;
            }
            response
        }
    }))
}

/// The secret that clients of this data folder need, and the file it is in. It is made once.
pub fn token(core: &Core) -> Result<(String, PathBuf)> {
    let path = core.data().join("token");
    if !path.exists() {
        // Complete and private from the start, whoever else is doing the same.
        let mut file = tempfile::NamedTempFile::new_in(core.data()).map_err(at(&path))?;
        file.write_all(secret::new()?.as_bytes())
            .map_err(at(&path))?;
        if let Err(error) = file.persist_noclobber(&path)
            && error.error.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(at(&path)(error.error));
        }
    }
    let token = read_token(&path)?;
    Ok((token, path))
}

fn read_token(path: &Path) -> Result<String> {
    let mode = fs::metadata(path).map_err(at(path))?.permissions().mode();
    let token = fs::read_to_string(path).map_err(at(path))?;
    let token = token.trim();
    if mode & 0o077 != 0 || token.len() < 64 {
        return Err(Error::Failed(format!(
            "{} was readable by other users or is damaged. Delete it, and Flab makes a new one",
            path.display()
        )));
    }
    Ok(token.to_owned())
}

struct Guard {
    core: Core,
    this: ThisServe,
    token: String,
}

fn router(
    core: Core,
    interface: Interface,
    tools: Tools,
    terminals: Terminals,
    this: ThisServe,
    token: String,
) -> Router {
    let local_pages = LocalPages::new(this.port);
    let site = Arc::new(Site {
        interface: interface.clone(),
        tools: tools.clone(),
        local_pages: local_pages.clone(),
        port: this.port,
    });
    let guard = Arc::new(Guard {
        core: core.clone(),
        this: this.clone(),
        token,
    });
    Router::new()
        .route(HERE, post(here))
        .route(SIGN_IN, post(sign_in))
        .route("/api/products", get(list_products))
        .route("/api/products/{name}", get(read_product))
        .route("/api/tools", get(list_tools))
        .route("/api/tools/{name}/source", get(tool_source))
        .merge(added::routes())
        .merge(share::routes())
        .merge(branches::routes())
        .merge(commands::routes())
        .merge(connections::routes())
        .merge(day::routes())
        .merge(edits::routes())
        .merge(end_of_day::routes())
        .merge(factories::routes())
        .merge(local_pages::routes())
        .merge(outward::routes())
        .merge(product_notes::routes())
        .merge(ready::routes())
        .route("/api/work", get(list_work).post(create_work))
        .route("/api/work/read-line", post(read_line))
        .route("/api/work/{id}", get(read_work))
        .route("/api/work/{id}/history", get(work_history))
        .route("/api/work/{id}/change", post(change_work))
        .route("/api/work/{id}/notes", get(read_notes))
        .route("/api/work/{id}/notes/change", post(change_notes))
        .route("/api/work/{id}/notes/allow", post(allow_notes))
        .route("/api/work/{id}/notes/withdraw", post(withdraw_notes))
        .route("/api/work/{id}/close", post(close_work))
        .route("/api/work/{id}/reopen", post(reopen_work))
        .route("/api/runs", get(list_runs).post(start))
        .route("/api/runs/notes", post(notes_before_run))
        .route("/api/runs/{id}", get(read_run))
        .route("/api/runs/{id}/answer", post(answer))
        .route("/api/runs/{id}/cancel", post(cancel))
        .route("/api/runs/{id}/resume", post(resume))
        .route("/api/runs/{id}/evidence/{attempt}/{name}", get(evidence))
        .route("/api/query", post(ask))
        .route("/api/events", get(events))
        .merge(shared::routes())
        .merge(talk::routes())
        .merge(workspaces::routes())
        .merge(terminals::routes())
        .fallback(async || Error::NotFound("there is nothing here".to_owned()))
        .layer(Extension(tools.clone()))
        .layer(Extension(interface))
        .layer(Extension(terminals))
        .layer(Extension(local_pages))
        .layer(Extension(this.clone()))
        .layer(middleware::from_fn_with_state(guard, check))
        // Its forms carry their own key, so it checks each request itself.
        .merge(recovery::routes(core.clone(), tools.clone(), this))
        // The last one is the first to see a request.
        .layer(middleware::from_fn_with_state(site, site::serve))
        .with_state(core)
}

/// Lets a request through only if it comes from a program that this user runs, and says who asks.
///
/// A web page can send requests to this address too. If it uses a name that it made point here, the
/// browser sends that name as the host, and otherwise the page's own address as the origin.
async fn check(State(guard): State<Arc<Guard>>, mut request: Request, next: Next) -> Response {
    let headers = request.headers();
    let hosts = ["127.0.0.1", "localhost"].map(|name| format!("{name}:{}", guard.this.port));
    if !one(headers, header::HOST).is_some_and(|host| hosts.iter().any(|own| own == host)) {
        return refuse(StatusCode::FORBIDDEN, "this host isn't Flab");
    }
    let own_page = |origin: &str| {
        let host = origin.strip_prefix("http://");
        host.is_some_and(|host| hosts.iter().any(|own| own == host))
    };
    if headers.contains_key(header::ORIGIN) && !one(headers, header::ORIGIN).is_some_and(own_page) {
        return refuse(StatusCode::FORBIDDEN, "this web page may not use Flab");
    }
    if [HERE, SIGN_IN].contains(&request.uri().path()) {
        // What is in the body is the secret here. Only Flab's own page has a use for a key, and it is
        // on `localhost`, so its storage is too.
        let page = format!("http://localhost:{}", guard.this.port);
        if one(headers, header::ORIGIN) != Some(page.as_str()) {
            return refuse(StatusCode::FORBIDDEN, "only Flab's own page can sign in");
        }
        return next.run(request).await;
    }
    let given = one(headers, header::AUTHORIZATION);
    let given = given.and_then(|value| value.strip_prefix("Bearer "));
    let Some(given) = given.map(str::to_owned) else {
        return refuse(StatusCode::UNAUTHORIZED, "the token or key is missing");
    };
    let claimed_tool = match claimed_tool(headers) {
        Ok(tool) => tool,
        Err(message) => return refuse(StatusCode::BAD_REQUEST, message),
    };
    let asker = if secret::same(&given, &guard.token) {
        if claimed_tool.is_some() {
            let message = "only Flab's page can ask for a tool, not a program with the token";
            return refuse(StatusCode::BAD_REQUEST, message);
        }
        Asker::api()
    } else {
        let this = guard.this.clone();
        let holder = move |core: &Core| holder(core, &given, &this);
        match reading(guard.core.clone(), holder).await {
            Ok(Holder::Page) => Asker::page(claimed_tool),
            Ok(Holder::Agent) => {
                let message = "an agent can only use the operations that Flab gives it over MCP";
                return refuse(StatusCode::FORBIDDEN, message);
            }
            Ok(Holder::Nobody) => {
                let message = "the token is wrong, or this page isn't signed in any more. Open Flab \
                               again with `flab`";
                return refuse(StatusCode::UNAUTHORIZED, message);
            }
            Err(error) => return error.into_response(),
        }
    };
    request.extensions_mut().insert(asker);
    next.run(request).await
}

/// Whose key it is.
enum Holder {
    Page,
    Agent,
    Nobody,
}

fn holder(core: &Core, key: &str, this: &ThisServe) -> Result<Holder> {
    Ok(if core.page_of(key, this)?.is_some() {
        Holder::Page
    } else if core.known_agent(key)?.is_some() || core.known_talk_agent(key)?.is_some() {
        Holder::Agent
    } else {
        Holder::Nobody
    })
}

/// The tool that a page says it asks for, by its full name, such as `flab/run-viewer`. It is only
/// kept, and never used as a path or a permission.
fn claimed_tool(headers: &HeaderMap) -> std::result::Result<Option<String>, &'static str> {
    if !headers.contains_key(CLAIMED_TOOL) {
        return Ok(None);
    }
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let is_name = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphanumeric()) && part.chars().all(allowed)
    };
    one(headers, CLAIMED_TOOL)
        .filter(|name| name.len() <= LONGEST_NAME && name.split('/').count() <= 2)
        .filter(|name| name.split('/').all(is_name))
        .map(|name| Some(name.to_owned()))
        .ok_or("the name of the tool isn't valid")
}

/// The value of a header that is there exactly once.
fn one(headers: &HeaderMap, name: header::HeaderName) -> Option<&str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, axum::Json(json!({"error": message}))).into_response()
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        if let Self::Outdated { message, revision } = self {
            let body = json!({"error": message, "revision": revision});
            return (StatusCode::CONFLICT, axum::Json(body)).into_response();
        }
        if let Self::UsedBefore { conversation } = &self {
            let body = json!({"error": self.to_string(), "conversation": conversation});
            return (StatusCode::CONFLICT, axum::Json(body)).into_response();
        }
        let status = match self {
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Invalid(_) => StatusCode::BAD_REQUEST,
            Self::NotAllowed(_) => StatusCode::FORBIDDEN,
            Self::NotSignedIn(_) => StatusCode::UNAUTHORIZED,
            Self::Conflict(_) | Self::Outdated { .. } | Self::UsedBefore { .. } => {
                StatusCode::CONFLICT
            }
            Self::Failed(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        refuse(status, &self.to_string())
    }
}

/// Like the ones of axum, but with errors as JSON.
#[derive(FromRequest)]
#[from_request(via(axum::Json), rejection(Error))]
struct Json<T>(T);

#[derive(FromRequestParts)]
#[from_request(via(extract::Query), rejection(Error))]
struct Query<T>(T);

impl<T: serde::Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

impl From<JsonRejection> for Error {
    fn from(rejection: JsonRejection) -> Self {
        Self::Invalid(rejection.body_text())
    }
}

impl From<QueryRejection> for Error {
    fn from(rejection: QueryRejection) -> Self {
        Self::Invalid(rejection.body_text())
    }
}

/// Runs an operation that reads files where it doesn't hold up other requests.
async fn reading<T: Send + 'static>(
    core: Core,
    read: impl FnOnce(&Core) -> Result<T> + Send + 'static,
) -> Result<T> {
    let done = tokio::task::spawn_blocking(move || read(&core)).await;
    done.unwrap_or_else(|error| Err(Error::Failed(error.to_string())))
}

type Reply = Result<Json<Value>>;

fn reply(value: impl serde::Serialize) -> Reply {
    let value = serde_json::to_value(value);
    value
        .map(Json)
        .map_err(|error| Error::Failed(error.to_string()))
}

/// Whoever knows no secret learns nothing here, not even that one exists.
async fn here(
    State(core): State<Core>,
    Extension(this): Extension<ThisServe>,
    Json(question): Json<Question>,
) -> Result<Response> {
    let proof = reading(core, move |core| core.prove(&question, &this)).await?;
    Ok(match proof {
        Some(proof) => axum::Json(proof).into_response(),
        // The page tells this from what any other program answers.
        None => (
            StatusCode::UNAUTHORIZED,
            axum::Json(json!({"known": false})),
        )
            .into_response(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignIn {
    code: String,
}

async fn sign_in(State(core): State<Core>, Json(new): Json<SignIn>) -> Reply {
    reply(reading(core, move |core| core.sign_in(&new.code)).await?)
}

async fn list_products(State(core): State<Core>) -> Reply {
    let products = reading(core, Core::list_products).await?;
    reply(json!({"products": products}))
}

async fn read_product(
    State(core): State<Core>,
    extract::Path(name): extract::Path<String>,
) -> Reply {
    reply(reading(core, move |core| core.product(&name)).await?)
}

async fn list_tools(Extension(tools): Extension<Tools>) -> Reply {
    let listed = tokio::task::spawn_blocking(move || tools.list()).await;
    reply(listed.map_err(|error| Error::Failed(error.to_string()))??)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Built {
    version: String,
    at: String,
}

async fn tool_source(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    extract::Path(name): extract::Path<String>,
    Query(built): Query<Built>,
) -> Reply {
    let places = built.at.split(',').take(MOST_PLACES).map(|place| {
        let mut parts = place.rsplitn(3, ':');
        let (column, line) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        Some((parts.next()?.to_owned(), line, column))
    });
    let places = places.collect::<Option<Vec<_>>>().ok_or_else(|| {
        Error::Invalid("write each place as a file, a line and a column: `main.js:1:2`".to_owned())
    })?;
    let place = reading(core, move |_| tools.source(&name, &built.version, &places)).await?;
    reply(json!({"place": place}))
}

async fn list_work(State(core): State<Core>, Query(filter): Query<WorkFilter>) -> Reply {
    let work = reading(core, move |core| core.list_work(&filter)).await?;
    reply(json!({"work": work}))
}

async fn create_work(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewWork>,
) -> Reply {
    let create = move |core: &Core| {
        tools.check_declared(&by, "requests", "flab/work.create", |tool| &tool.requests)?;
        core.create_work(new, &by)
    };
    reply(reading(core, create).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadLine {
    line: String,
    time_zone: Option<String>,
}

async fn read_line(State(core): State<Core>, Json(new): Json<ReadLine>) -> Reply {
    reply(core.read_line(&new.line, new.time_zone.as_deref())?)
}

async fn work_history(State(core): State<Core>, extract::Path(id): extract::Path<String>) -> Reply {
    let history = reading(core, move |core| core.work_history(&id)).await?;
    reply(json!({"history": history}))
}

async fn change_work(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(change): Json<ChangeWork>,
) -> Reply {
    let change = move |core: &Core| {
        tools.check_declared(&by, "requests", "flab/work.change", |tool| &tool.requests)?;
        core.change_work(&id, change, &by)
    };
    reply(reading(core, change).await?)
}

async fn close_work(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    let close = move |core: &Core| {
        tools.check_declared(&by, "requests", "flab/work.close", |tool| &tool.requests)?;
        core.close_work(&id, &by)
    };
    reply(reading(core, close).await?)
}

async fn reopen_work(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    let reopen = move |core: &Core| {
        tools.check_declared(&by, "requests", "flab/work.reopen", |tool| &tool.requests)?;
        core.reopen_work(&id, &by)
    };
    reply(reading(core, reopen).await?)
}

async fn read_notes(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Query(filter): Query<NotesFilter>,
) -> Reply {
    let read = move |core: &Core| {
        tools.check_declared(&by, "reads", "flab/work", |tool| &tool.reads)?;
        core.notes(&id, &filter)
    };
    reply(reading(core, read).await?)
}

async fn change_notes(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(change): Json<ChangeNotes>,
) -> Reply {
    reply(reading(core, move |core| core.change_notes(&id, &change, &by)).await?)
}

async fn allow_notes(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    reply(reading(core, move |core| core.allow_notes(&id, &by)).await?)
}

async fn withdraw_notes(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    reply(reading(core, move |core| core.withdraw_notes(&id, &by)).await?)
}

async fn read_work(State(core): State<Core>, extract::Path(id): extract::Path<String>) -> Reply {
    reply(reading(core, move |core| core.work(&id)).await?)
}

async fn list_runs(State(core): State<Core>, Query(filter): Query<Filter>) -> Reply {
    let runs = reading(core, move |core| core.list_runs(&filter)).await?;
    reply(json!({"runs": runs}))
}

async fn start(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewRun>,
) -> Reply {
    reply(core.start(new, by).await?)
}

async fn notes_before_run(State(core): State<Core>, Json(new): Json<NewNotesLook>) -> Reply {
    reply(core.notes_before_run(&new).await?)
}

async fn read_run(State(core): State<Core>, extract::Path(id): extract::Path<String>) -> Reply {
    reply(reading(core, move |core| core.run(&id)).await?)
}

async fn answer(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
    Json(new): Json<NewAnswer>,
) -> Reply {
    reply(core.answer(&id, new, &by).await?)
}

async fn cancel(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    reply(core.cancel(&id, &by).await?)
}

async fn resume(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    extract::Path(id): extract::Path<String>,
) -> Reply {
    reply(core.resume(&id, &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    #[serde(default)]
    offset: u64,
    limit: Option<u64>,
    of: Option<Only>,
}

/// What the evidence has to be of.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Only {
    Run,
}

async fn evidence(
    State(core): State<Core>,
    extract::Path((run, attempt, name)): extract::Path<(String, String, String)>,
    Query(part): Query<Part>,
) -> Reply {
    let id = format!("{run}/{attempt}/{name}");
    let limit = part.limit.unwrap_or(PART).clamp(1, LARGEST_PART);
    let read = move |core: &Core| match part.of {
        Some(Only::Run) => core.evidence_of_run(&id, part.offset, limit),
        None => core.evidence(&id, part.offset, limit),
    };
    reply(reading(core, read).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ask {
    query: Value,
    /// Where the person is, such as `Europe/Madrid`. Without it, where this computer is.
    time_zone: Option<String>,
}

async fn ask(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Json(ask): Json<Ask>,
) -> Reply {
    let query = flab_factory::Query::from_json(ask.query).map_err(Error::Invalid)?;
    let moment = Moment::now(ask.time_zone.as_deref())?;
    if query.from == "flab/ticket" {
        return reply(tools.query_tickets(query, moment).await?);
    }
    reply(reading(core, move |core| core.query(&query, &moment)).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    after: Option<String>,
}

/// Each event has a cursor as its id. A client that reconnects sends the last one it got, as `after`
/// or in the `Last-Event-ID` header, and misses nothing. The event `reset` tells it to read
/// everything again. That is also the first one for a client without a cursor.
///
/// What the person did with a conversation is between them and the page, so only the signed-in page
/// hears that it changed.
async fn events(
    State(core): State<Core>,
    Extension(tools): Extension<Tools>,
    Extension(by): Extension<Asker>,
    Query(query): Query<After>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event>>> {
    let last = one(&headers, header::HeaderName::from_static("last-event-id"));
    let listener = Listener {
        after: last.map(str::to_owned).or(query.after),
        of_the_page: by.who == Who::Person,
        news: tools.news(),
        follows: core.follows(),
        core,
        tools,
        look_again: Instant::now(),
        sizes: HashMap::new(),
        waiting: VecDeque::new(),
        flush_at: None,
    };
    let events = stream::try_unfold(listener, async |mut listener| {
        let event = listener.next().await?;
        Ok(Some((event, listener)))
    });
    Sse::new(events).keep_alive(KeepAlive::default())
}

struct Listener {
    core: Core,
    tools: Tools,
    news: watch::Receiver<()>,
    follows: watch::Receiver<()>,
    after: Option<String>,
    of_the_page: bool,
    /// When to look for changes the next time.
    look_again: Instant,
    /// How long the records of followed conversations were when it last said that they grew.
    sizes: HashMap<String, u64>,
    waiting: VecDeque<Event>,
    /// When a comment follows the last event, so that it arrives. Missing while nothing was sent
    /// since the last one, so there is no timer while nothing happens.
    flush_at: Option<Instant>,
}

impl Listener {
    async fn next(&mut self) -> Result<Event> {
        loop {
            if let Some(event) = self.waiting.pop_front() {
                self.flush_at = Some(Instant::now() + FLUSH);
                return Ok(event);
            }
            if self.flush_at.is_some_and(|at| at <= Instant::now()) {
                self.flush_at = None;
                return Ok(Event::default().comment(""));
            }
            if self.look_again <= Instant::now() {
                self.tools.want();
                let cursor = self.after.clone();
                let changes = reading(self.core.clone(), move |core| {
                    core.changes(cursor.as_deref())
                });
                let changes = changes.await?;
                self.after = Some(changes.cursor.clone());
                self.waiting = to_events(changes, self.of_the_page);
                if self.waiting.is_empty() {
                    self.look_again = Instant::now() + POLL;
                }
                continue;
            }
            let grown = self.core.grown();
            // Nobody follows, so there is nothing to do before the next look at everything.
            let mut until = if grown.is_empty() {
                self.look_again
            } else {
                self.look_again.min(Instant::now() + LOOK)
            };
            if let Some(flush_at) = self.flush_at {
                until = until.min(flush_at);
            }
            self.sizes
                .retain(|id, _| grown.iter().any(|(reference, _)| reference.id == *id));
            for (reference, size) in grown {
                // One that is new here may have grown before this look.
                if self.sizes.insert(reference.id.clone(), size) != Some(size) {
                    let data = json!({"ref": reference, "at": Timestamp::now()});
                    // Without an id: whoever missed it asks for what is new anyway.
                    let event = Event::default().event("conversation.grew");
                    self.waiting.push_back(event.data(data.to_string()));
                }
            }
            if self.waiting.is_empty() {
                tokio::select! {
                    // A tool that was just built doesn't wait for the next look.
                    _ = self.news.changed() => self.look_again = Instant::now(),
                    // Somebody just began to follow, so it may be time to look at a file.
                    _ = self.follows.changed() => {}
                    () = tokio::time::sleep_until(until) => {}
                }
            }
        }
    }
}

fn to_events(changes: Changes, of_the_page: bool) -> VecDeque<Event> {
    if changes.reset {
        let reset = Event::default().event("reset").id(changes.cursor);
        return [reset.data("{}")].into();
    }
    let heard = changes.changes.into_iter();
    let heard = heard.filter(|change| of_the_page || change.kind != attention::CHANGED);
    let changes = heard.map(|change| {
        let data = json!({"ref": change.reference, "at": change.at});
        let event = Event::default().event(change.kind).id(change.cursor);
        event.data(data.to_string())
    });
    changes.collect()
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use tokio::sync::Notify;

    use super::*;

    /// What a request is told whose work is cut off, such as a read that the runtime cancels.
    async fn told(stops: bool) -> Option<String> {
        let (begun, cut_off) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let (begins, ends) = (begun.clone(), cut_off.clone());
        let work = async move || -> Reply {
            begins.notify_one();
            ends.notified().await;
            Err(Error::Failed("task 332 was cancelled".to_owned()))
        };
        let listeners = Listeners::bind(0).await.unwrap();
        let address = (Ipv4Addr::LOCALHOST, listeners.port());
        let served = tokio::spawn(answer_on(listeners, Router::new().route("/", get(work))));
        let mut asking = TcpStream::connect(address).await.unwrap();
        let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
        asking.write_all(request).await.unwrap();
        begun.notified().await;
        if stops {
            served.abort();
            assert!(served.await.unwrap_err().is_cancelled());
        }
        cut_off.notify_one();
        let mut answer = String::new();
        let read = asking.read_to_string(&mut answer);
        let read = tokio::time::timeout(Duration::from_secs(1), read).await;
        read.ok().map(|_| answer)
    }

    #[tokio::test]
    async fn what_fails_because_flab_stops_isnt_told() {
        assert_eq!(told(true).await, None);
        let answer = told(false).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 500"), "{answer}");
        assert!(answer.contains("task 332 was cancelled"), "{answer}");
    }
}
