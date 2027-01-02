//! Conversations with an engine.
//!
//! | Request | Result |
//! | --- | --- |
//! | `GET /api/products/{name}/place?repository=` | Where a conversation about it could work, what isn't committed, and what is going on there: [`crate::Where`] |
//! | `GET /api/flab-place` | The same for your Flab repository, in which a conversation without a product can work |
//! | `GET /api/files?text=&conversation=` | The files of its folder that fit these letters of their name or path, the best one first, at most 50: [`flab_runner::git::files::Found`]. Instead of `conversation`, `product` and `repository` name the folder of a new one, and with none of them it is your Flab repository. What Git ignores and what lies outside the folder is left out. Not for a page that names a tool |
//! | `GET /api/engines` | The names of the engines, which one is the default, and what is known about each, also if its program isn't there: [`crate::Engines`] |
//! | `GET /api/engines/{name}` | For an engine that Flab can ask, which is OpenCode and Claude Code, its version, how well it was tried and whether somebody is signed in: [`flab_runner::harness::Check`]. It starts no server of an engine: for OpenCode, the sign-in is what the last `POST /api/ready/engine` found, with `signed_in_at`. `null` for others |
//! | `GET /api/engine-models` | The models that each engine offers, as Flab last heard them, and the usual one of each: [`crate::engine_models::AllModels`]. Starts nothing |
//! | `POST /api/engine-models` | Asks the engine `name` anew: opens a session, deletes it again, and asks nothing of a model. Answers [`crate::engine_models::AskedModels`], and 409 while that engine is being asked. Only for Flab's page |
//! | `GET /api/agent-blocks` | Whether agents are told about blocks in answers, and what to copy: [`crate::blocks::AgentBlocks`] |
//! | `POST /api/agent-blocks` | Says whether they are, with `tell`. From the next start of an engine |
//! | `GET /api/conversations?product=&state=&work=&text=&makes=&before=&limit=` | The newest first. See [`ConversationFilter`]. `work` is for those that work on a work item, or on one below it, and `makes` for those that make a tool, or don't |
//! | `GET /api/conversations?sizes=true` | Also says what each takes on the disk |
//! | `GET /api/conversations/search?text=&product=` | Where the words are: [`crate::Found`] |
//! | `POST /api/conversations/{id}/remove-copy` | Says what would be lost, and with its `sure` removes the private copy: [`crate::Removal`] |
//! | `POST /api/conversations/{id}/delete` | The same for all of the conversation |
//! | `POST /api/pictures?name=` | Takes the picture that is the body, so that a message can name it: its [`Picture`](flab_runner::talk::Picture), with the `id`. A PNG, JPEG, GIF or WebP, known by its first bytes. One that no message names is kept for a day |
//! | `POST /api/pictures/{picture}/remove` | Lets go of one that no message names |
//! | `POST /api/conversations` | Makes one with its first message, from [`NewConversation`]. It needs a `key`. The same request with the same key gives the one that is there. Another one with that key gets 409 with its id in `conversation`, and nothing starts. So does one whose place has a folder in `seen` that the settings no longer name, without an id. `works_on` is only for a person on Flab's page |
//! | `GET /api/conversations/{id}` | Everything about one but its entries: [`crate::Conversation`] |
//! | `GET /api/attention` | What you did with each conversation: [`crate::Attention`]. Only for Flab's page |
//! | `POST /api/conversations/{id}/attention` | Writes one [`crate::Fact`] about one, and returns its [`crate::Attended`]. Only for Flab's page |
//! | `POST /api/looking` | What the person looks at, from [`crate::NewLooking`], so that no notification tells them of it. Only for Flab's page |
//! | `GET /api/conversations/{id}/entries?before=&limit=&agent=` | A page of entries: [`crate::Page`] |
//! | `GET /api/conversations/{id}/entries?since=&agent=` | What is new since the `end` of an earlier answer: [`crate::News`] |
//! | `GET /api/conversations/{id}/pictures/{picture}` | The bytes of a picture of a message, or of a page that its agent looked at, with its content type, never run as a page |
//! | `POST /api/along` | A card with the exact text for each thing of [`NewAlong`]. Changes nothing |
//! | `POST /api/conversations/{id}/messages` | Another message, from [`NewMessage`]. It needs a `key`, as above. With `add` it goes into the turn that works. If it can't, it waits for the end of that, and `why` in its [`crate::Waiting`] says the reason. What became of one that went in is `added` in its entry |
//! | `POST /api/conversations/{id}/answer` | Answers an open request with [`Reply`] |
//! | `GET /api/editors` | The editors that are on this computer, the `usual` one, and in `problem` why none can open: [`crate::Editors`]. Starts none. Only for Flab's page |
//! | `POST /api/conversations/{id}/open-in-editor` | Opens the folder of the conversation in the person's editor, on the computer that runs Flab, and with `file` this file in it, by its path inside the folder. `editor` is the id of the one that the person pressed for, and without it the one of the settings opens. Answers [`crate::Opened`] once the editor is there, after two seconds at most. Only for a press on Flab's own surface, never for a tool that asks |
//! | `POST /api/conversations/{id}/stop` | Ends the turn that [`Stop`] names. What was added to it and didn't reach the model is taken back, if the engine can: then `added` in its entry is `taken_back`, otherwise `kept` |
//! | `POST /api/conversations/{id}/stop-agent` | Stops the one agent that [`StopAgent`] names, and those below it. The others go on, and so does the main one. `stop` of that agent says how far it is. It says that it stopped only once the engine has. A second request while the first is under way changes nothing |
//! | `POST /api/conversations/{id}/prepare` | Where the private copy isn't prepared: runs the commands that the product names, or with `{"without": true}` goes on without them. The result is [`crate::Chosen`]. `asks` means that a person has to allow the commands first. Only for Flab's page |
//! | `POST /api/conversations/{id}/back` | The conversation goes on from before a message, `before`, with its files as they were then: [`crate::GoBack`]. Answers at once, and `backs` says how far it is, which files stayed as they are, and why. Only for Flab's page |
//! | `POST /api/conversations/{id}/back/undo` | Undoes the latest going back, named in `back`: [`crate::UndoBack`]. Only for Flab's page |
//! | `POST /api/conversations/{id}/aside` | Begins a second conversation from [`crate::GoAside`], with the history up to a point and its own copy of the files as they were then. Answers the new one, whose `aside_of` says how far it is. The first one isn't changed. Only for Flab's page |
//! | `POST /api/conversations/{id}/change` | Another title or model, taking something back, or the work item that it works on, with [`ChangeConversation`]. Says what was taken back |
//! | `POST /api/conversations/{id}/put-tool-away` | Says that the person doesn't want a tool that its agent shows, with its `tool` and `revision` |
//! | `POST /api/conversations/{id}/branch` | Makes a branch out of the private copy, with [`NewBranch`] |
//! | `GET /api/conversations/{id}/copy` | How much the private copy holds that no branch has: [`crate::InCopy`]. It counts when it's asked |
//! | `GET /api/conversations/{id}/changes?turn=` | What the folder changed in a turn, or with no `turn` in the conversation: [`crate::Change`], with the patch as evidence. Not for a page that names a tool |
//! | `GET /api/conversations/{id}/next` | What "Next step" begins with: [`crate::NextLook`] |
//! | `POST /api/conversations/{id}/next` | Makes a work item, a run or a branch, from [`NewNext`] |
//! | `POST /api/conversations/{id}/summary` | Asks the engine for a summary, with a `key` |
//! | `GET /api/conversations/{id}/summary/{message}` | How far the engine is with it: [`crate::NextSummary`] |
//!
//! Everything that changes something is only for a person or a program with the token. A page that
//! names one of its tools gets 403.

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use flab_runner::asker::Asker;
use flab_runner::talk::{LARGEST_PICTURE, megabytes};
use serde::Deserialize;
use serde_json::json;

use super::{Json, Query, Reply as Answer, reading, reply};
use crate::terminals::Terminals;
use crate::tools::{InTalk, Tools};
use crate::{
    ChangeConversation, ChoosePreparing, ConversationFilter, Core, EntryFilter, Error, Fact,
    FileFilter, GoAside, GoBack, NewAlong, NewBranch, NewConversation, NewLooking, NewMessage,
    NewNext, NewSummary, Reply, Result, SearchFilter, Stop, StopAgent, Sure, UndoBack, cards,
    may_talk,
};

/// A message with all its cards.
const LARGEST_MESSAGE: usize = 8 * 1024 * 1024;
/// A picture as it is given. More than one can have, so that Flab says why it's too large.
const LARGEST_UPLOAD: usize = 8 * 1024 * 1024;

pub fn routes() -> Router<Core> {
    Router::new()
        .route("/api/products/{name}/place", get(place))
        .route("/api/files", get(files))
        .route("/api/engines", get(engines))
        .route("/api/engines/{name}", get(engine_check))
        .route("/api/engine-models", get(engine_models).post(ask_models))
        .route("/api/along", post(along))
        .route(
            "/api/pictures",
            post(add_picture).layer(DefaultBodyLimit::max(LARGEST_UPLOAD)),
        )
        .route("/api/pictures/{picture}/remove", post(remove_picture))
        .route(
            "/api/conversations/{id}/pictures/{picture}",
            get(read_picture),
        )
        .route("/api/flab-place", get(flab_place))
        .route("/api/agent-blocks", get(agent_blocks).post(tell_blocks))
        .route(
            "/api/conversations",
            get(list)
                .post(talk)
                .layer(DefaultBodyLimit::max(LARGEST_MESSAGE)),
        )
        .route("/api/conversations/search", get(search))
        .route("/api/conversations/{id}", get(read))
        .route("/api/attention", get(attention))
        .route("/api/conversations/{id}/attention", post(attend))
        .route("/api/looking", post(looking))
        .route("/api/conversations/{id}/remove-copy", post(remove_copy))
        .route("/api/conversations/{id}/delete", post(delete))
        .route("/api/conversations/{id}/entries", get(entries))
        .route(
            "/api/conversations/{id}/messages",
            post(write).layer(DefaultBodyLimit::max(LARGEST_MESSAGE)),
        )
        .route("/api/conversations/{id}/answer", post(answer))
        .route("/api/editors", get(editors))
        .route(
            "/api/conversations/{id}/open-in-editor",
            post(open_in_editor),
        )
        .route("/api/conversations/{id}/stop", post(stop))
        .route("/api/conversations/{id}/stop-agent", post(stop_agent))
        .route("/api/conversations/{id}/prepare", post(prepare))
        .route("/api/conversations/{id}/back", post(back))
        .route("/api/conversations/{id}/back/undo", post(undo_back))
        .route(
            "/api/conversations/{id}/aside",
            post(aside).layer(DefaultBodyLimit::max(LARGEST_MESSAGE)),
        )
        .route("/api/conversations/{id}/change", post(change))
        .route("/api/conversations/{id}/put-tool-away", post(put_tool_away))
        .route("/api/conversations/{id}/branch", post(branch))
        .route("/api/conversations/{id}/copy", get(in_copy))
        .route("/api/conversations/{id}/changes", get(changes))
        .route("/api/conversations/{id}/next", get(next_look).post(next))
        .route("/api/conversations/{id}/summary", post(ask_for_summary))
        .route("/api/conversations/{id}/summary/{message}", get(summary))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Repository {
    repository: Option<String>,
    /// The commit that a private copy would start from, if not the one of the checkout.
    from: Option<String>,
}

async fn place(
    State(core): State<Core>,
    Path(name): Path<String>,
    Query(wanted): Query<Repository>,
) -> Answer {
    let from = wanted.from.as_deref();
    reply(
        core.place_from(&name, wanted.repository.as_deref(), from)
            .await?,
    )
}

async fn files(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Query(filter): Query<FileFilter>,
) -> Answer {
    reply(core.find_files(&filter, &by).await?)
}

async fn flab_place(State(core): State<Core>) -> Answer {
    reply(core.flab_place().await?)
}

async fn engine_check(
    State(core): State<Core>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Answer {
    reply(core.engine_check(&name).await?)
}

async fn engines(State(core): State<Core>) -> Answer {
    reply(reading(core, Core::engines).await?)
}

async fn engine_models(State(core): State<Core>) -> Answer {
    reply(reading(core, Core::engine_models).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OfEngine {
    name: String,
}

async fn ask_models(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(OfEngine { name }): Json<OfEngine>,
) -> Answer {
    reply(core.ask_engine_models(&name, &by).await?)
}

async fn agent_blocks(State(core): State<Core>) -> Answer {
    reply(reading(core, Core::agent_blocks).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tell {
    tell: bool,
}

async fn tell_blocks(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(Tell { tell }): Json<Tell>,
) -> Answer {
    core.tell_agents_about_blocks(tell, &by)?;
    reply(json!({}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    turn: Option<u32>,
}

async fn changes(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Query(Turn { turn }): Query<Turn>,
) -> Answer {
    reply(core.conversation_changes(&id, turn, &by).await?)
}

async fn list(State(core): State<Core>, Query(filter): Query<ConversationFilter>) -> Answer {
    finish_removals(&core);
    reply(reading(core, move |core| core.list_conversations(&filter)).await?)
}

async fn search(State(core): State<Core>, Query(filter): Query<SearchFilter>) -> Answer {
    finish_removals(&core);
    reply(reading(core, move |core| core.search(&filter)).await?)
}

/// What was decided and not done is finished at the next look, beside it.
pub(crate) fn finish_removals(core: &Core) {
    let core = core.clone();
    tokio::spawn(async move {
        let found = reading(core.clone(), |core| Ok(core.has_removals())).await;
        if found.unwrap_or(false)
            && let Err(error) = core.finish_removals().await
        {
            eprintln!("flab: something isn't removed yet: {error}");
        }
    });
}

async fn editors(State(core): State<Core>, Extension(by): Extension<Asker>) -> Answer {
    reply(reading(core, move |core| core.editors(&by)).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ToOpen {
    editor: Option<String>,
    file: Option<String>,
}

async fn open_in_editor(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(ToOpen { editor, file }): Json<ToOpen>,
) -> Answer {
    let open = move |core: &Core| core.open_in_editor(&id, editor.as_deref(), file, &by);
    reply(reading(core, open).await?)
}

async fn remove_copy(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Extension(terminals): Extension<Terminals>,
    Path(id): Path<String>,
    Json(sure): Json<Sure>,
) -> Answer {
    let removal = core.remove_copy(&id, sure, &by).await;
    terminals.close_without_a_folder(&id).await;
    reply(removal?)
}

async fn delete(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Extension(terminals): Extension<Terminals>,
    Path(id): Path<String>,
    Json(sure): Json<Sure>,
) -> Answer {
    let removal = core.delete_conversation(&id, sure, &by).await;
    terminals.close_without_a_folder(&id).await;
    reply(removal?)
}

async fn read(State(core): State<Core>, Path(id): Path<String>) -> Answer {
    reply(reading(core, move |core| core.conversation(&id)).await?)
}

async fn attention(State(core): State<Core>, Extension(by): Extension<Asker>) -> Answer {
    reply(reading(core, move |core| core.attention(&by)).await?)
}

async fn attend(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(fact): Json<Fact>,
) -> Answer {
    reply(reading(core, move |core| core.attend(&id, fact, &by)).await?)
}

async fn looking(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewLooking>,
) -> Answer {
    core.looks_at(new, &by)?;
    reply(json!({}))
}

async fn entries(
    State(core): State<Core>,
    Path(id): Path<String>,
    Query(filter): Query<EntryFilter>,
) -> Answer {
    let look = move |core: &Core| match &filter.since {
        None => Ok(json!(core.entries(&id, &filter)?)),
        Some(_) if filter.before.is_some() || filter.limit.is_some() => {
            let message = "`since` can't be used together with `before` or `limit`";
            Err(Error::Invalid(message.to_owned()))
        }
        Some(since) => Ok(json!(core.news(&id, &filter, since)?)),
    };
    reply(reading(core, look).await?)
}

/// Whoever may not write learns that first, and not what is wrong with the request.
fn check(by: &Asker, key: Option<&String>) -> Result<()> {
    may_talk(by)?;
    if key.is_none() {
        let message = "give a `key`: any text that is new for each message you want to send";
        return Err(Error::Invalid(message.to_owned()));
    }
    Ok(())
}

async fn along(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Extension(tools): Extension<Tools>,
    Json(wanted): Json<NewAlong>,
) -> Answer {
    may_talk(&by)?;
    reply(cards(&tools, &core, wanted).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileName {
    name: Option<String>,
}

async fn add_picture(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Query(FileName { name }): Query<FileName>,
    body: std::result::Result<Bytes, BytesRejection>,
) -> Answer {
    may_talk(&by)?;
    let body = body.map_err(|rejection| {
        Error::Invalid(if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE {
            let most = megabytes(LARGEST_PICTURE as u64);
            format!("a picture can have {most}: make it smaller first")
        } else {
            rejection.body_text()
        })
    })?;
    let add = move |core: &Core| core.add_picture(name.as_deref(), &body, &by);
    reply(reading(core, add).await?)
}

async fn remove_picture(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(picture): Path<String>,
) -> Answer {
    reading(core, move |core| core.remove_picture(&picture, &by)).await?;
    reply(json!({}))
}

/// What a person gave can be anything, so a browser is told its type and to take nothing else for
/// it, and that it is no page: nothing in it runs or loads, also if somebody opens the address.
async fn read_picture(
    State(core): State<Core>,
    Path((id, picture)): Path<(String, String)>,
) -> Result<Response> {
    let read = move |core: &Core| core.picture(&id, &picture);
    let (bytes, kind) = reading(core, read).await?;
    let headers = [
        (header::CONTENT_TYPE, kind),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; sandbox",
        ),
        (header::CACHE_CONTROL, "no-store"),
        (
            header::HeaderName::from_static("cross-origin-resource-policy"),
            "same-origin",
        ),
    ];
    Ok((headers, bytes).into_response())
}

async fn talk(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Json(new): Json<NewConversation>,
) -> Answer {
    check(&by, new.key.as_ref())?;
    reply(core.talk(new, &by).await?)
}

async fn write(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewMessage>,
) -> Answer {
    check(&by, new.key.as_ref())?;
    reply(core.write_message(&id, new, &by).await?)
}

async fn answer(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<Reply>,
) -> Answer {
    reply(core.reply(&id, new, &by).await?)
}

async fn stop(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<Stop>,
) -> Answer {
    reply(core.stop(&id, new, &by).await?)
}

async fn stop_agent(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<StopAgent>,
) -> Answer {
    reply(core.stop_agent(&id, new, &by).await?)
}

async fn prepare(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<ChoosePreparing>,
) -> Answer {
    reply(core.prepare_copy(&id, new, &by).await?)
}

async fn back(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<GoBack>,
) -> Answer {
    reply(core.go_back(&id, new, &by).await?)
}

async fn undo_back(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<UndoBack>,
) -> Answer {
    reply(core.undo_back(&id, new, &by).await?)
}

async fn aside(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<GoAside>,
) -> Answer {
    reply(core.go_aside(&id, new, &by).await?)
}

async fn change(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<ChangeConversation>,
) -> Answer {
    reply(core.change_conversation(&id, new, &by).await?)
}

async fn branch(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewBranch>,
) -> Answer {
    reply(core.branch(&id, new, &by).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PutAway {
    tool: String,
    revision: u64,
}

async fn put_tool_away(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(PutAway { tool, revision }): Json<PutAway>,
) -> Answer {
    reply(core.put_tool_away(&tool, &InTalk { id, revision }, &by)?)
}

async fn in_copy(State(core): State<Core>, Path(id): Path<String>) -> Answer {
    reply(core.in_copy(&id).await?)
}

async fn next_look(State(core): State<Core>, Path(id): Path<String>) -> Answer {
    reply(core.next_look(&id).await?)
}

async fn next(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewNext>,
) -> Answer {
    reply(core.next(&id, new, &by).await?)
}

async fn ask_for_summary(
    State(core): State<Core>,
    Extension(by): Extension<Asker>,
    Path(id): Path<String>,
    Json(new): Json<NewSummary>,
) -> Answer {
    reply(core.ask_for_summary(&id, new, &by).await?)
}

async fn summary(State(core): State<Core>, Path((id, message)): Path<(String, String)>) -> Answer {
    reply(reading(core, move |core| core.summary(&id, &message)).await?)
}
