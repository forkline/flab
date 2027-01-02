//! The operations on conversations with an engine. See `docs/decisions/0061-a-conversation.md`.
//!
//! Whoever writes to an engine, or allows it something, can run commands with your user account. So
//! every operation here that changes something begins with [`may_talk`].

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, Weak};

use flab_factory::Product;
use flab_runner::asker::{self, Asker, Through, Who};
use flab_runner::git::{self, StartBranch};
use flab_runner::harness::{self, Check, InRepository, RepositoryFiles, Starts};
use flab_runner::run::StopState;
use flab_runner::talk::{
    self, Allowed, Asks, BeginsIn, Card, Changed, Choice, Closing, Included, Limited, Long, Look,
    Makes, Open, Picture, Place, Said, ShownMode, Started, State, Usage, What, WithBytes,
};
use flab_runner::{Begins, FULL_ACCESS, ForPerson, Mode, Preparation, Spot, is_model, offered};
use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};
use tokio::sync::{OnceCell, watch};

use crate::chosen_modes::LastChoice;
use crate::definitions::{Settings, checked_model};
use crate::entries::{EntryFilter, News, Page};
use crate::error::at;
use crate::folder::{Limit, end_of_part};
use crate::map::{self, MapAgent};
use crate::model::{About, Content, Ref};
use crate::pictures::about as about_pictures;
use crate::ready::BeginsWith;
use crate::removal::{self, CopyRemoved, LeftOver};
use crate::tools::{self, ShownTool, TalkWorkspace, WorkspaceWish};
use crate::work::WorkFilter;
use crate::{Core, Error, Preparing, Result, along, new_id, runner, works_on};

/// The engines that are being asked about themselves, by their command, each with the answer that
/// all who ask meanwhile get.
pub(crate) type AskingAbout = HashMap<Vec<String>, Weak<OnceCell<Option<Check>>>>;

/// How many conversations or entries there are in an answer, unless somebody asks for another number.
const PAGE: usize = 50;
const LARGEST_PAGE: usize = 500;
const LONGEST_KEY: usize = 200;
/// A conversation, as shown in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConversationSummary {
    #[serde(rename = "ref")]
    pub reference: Ref,
    pub title: String,
    /// Missing if its folder can't be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// The conversation that it went on aside from, by which a list puts it below that one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside_of: Option<talk::AsideOf>,
    /// The address of the repository that it works in. See [`crate::places`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repository: Vec<String>,
    /// The person's own folder, if it works in there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    /// What the engine says it uses, or else what was asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The mode that the engine says it uses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<flab_runner::Mode>,
    /// What the engine of its latest session is, and what it can do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness: Option<flab_runner::Description>,
    /// The mode that its latest session was opened with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<flab_runner::Opened>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<Timestamp>,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub started_by: Option<Asker>,
    /// What started it, if nobody did at that moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<talk::Automation>,
    /// When something was last said or happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Timestamp>,
    /// Since when it is in this state: the oldest open question, the start of the work, or else
    /// the end of it. Missing if its folder can't be read, as are the next four.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<Timestamp>,
    /// The first 300 characters of the person's last message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted: Option<String>,
    /// The open question, or the end of the latest answer, in at most 1,000 characters. Missing
    /// while it works.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came: Option<String>,
    /// The beginning of the first message, by which a list finds it also under another title. The
    /// index keeps it apart, and nobody is shown it.
    #[serde(skip)]
    pub(crate) beginning: Option<String>,
    /// The latest turn ended without an answer, and why. Not if the person stopped it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// A limit of the engine is why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<Limited>,
    /// Why a message that waits can't be sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<String>,
    /// How far the record was when something last came for the person: an answer, a question, an
    /// interruption or a message that is held. It only grows, so what has a larger one than the
    /// person dealt with is new. Zero before the first, and if the folder can't be read.
    #[serde(default)]
    pub mark: u64,
    /// When the latest turn ended with an answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answered: Option<Timestamp>,
    /// How many files that turn edited, as far as the engine showed it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub files: usize,
    pub turns: u32,
    /// How often a person wrote, answered or stopped it, on the page or with the command.
    #[serde(default)]
    pub replies: usize,
    /// A runner is there, and so is the engine or it is about to be.
    pub runner: bool,
    pub usage: Usage,
    /// It works in a private copy that is still there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub copy: bool,
    /// The person asked to remove its copy or all of it. Nothing more can be said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<Closing>,
    /// What its folder takes on the disk, in bytes. Only in a list that asks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    /// The addresses of the tickets that a person sent to it on a card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub works_on: Vec<String>,
    /// The work item that a person said it works on. One at most, and so one goal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<Ref>,
    /// The person began it to make a tool. Only shown: it gives no right to anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makes: Option<Makes>,
    /// The tools that its agent made, for the person to look at.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ShownTool>,
    /// The workspace that it is about, which its agent and the person change as a draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<TalkWorkspace>,
    /// What is wrong with the folder, so that nobody mistakes the rest for the whole truth.
    pub problems: Vec<String>,
}

/// Everything about a conversation, without its entries.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    #[serde(flatten)]
    pub summary: ConversationSummary,
    /// Missing if its folder can't be read.
    #[serde(flatten)]
    pub more: Option<Details>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Details {
    /// Why it was interrupted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The latest turn, which "Stop" has to name. Zero before the first.
    pub turn: u32,
    /// The model that was chosen for it, from the next message on. The summary's `model` is the one
    /// that the engine says it uses, which can still be the one before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_model: Option<String>,
    /// How much effort the model takes, as the engine says. Nothing if that model has no levels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The level that was chosen for it, from the next message on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_effort: Option<String>,
    /// The mode that was chosen for it, if the engine only gets it with the next message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen_mode: Option<String>,
    /// What the person read about its mode before the first message, if they chose none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown_mode: Option<ShownMode>,
    /// The messages that weren't sent yet, and one that is just on its way into the turn. They
    /// aren't entries before they are in it.
    pub waiting: Vec<Waiting<Named>>,
    pub open: Vec<Open>,
    pub allowed: Vec<Allowed>,
    pub place: Place,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    /// Why the private copy waits for a person before it is prepared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unprepared: Option<talk::Unprepared>,
    pub branches: Vec<Asks>,
    pub unsure: Vec<String>,
    /// How many lines of what was said this version of Flab can't read.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unread: usize,
    /// The main one first.
    pub agents: Vec<MapAgent>,
    /// The work that its agents started at a service, as far as the record has it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub started_elsewhere: Vec<Started>,
    /// The engine's names for this conversation, if something was started elsewhere. A service
    /// that says which session started its work names one of these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<String>,
    /// Why the engine couldn't load it, the last time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
    /// What runs although no turn is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runs_on: Option<flab_runner::talk::RunsOn>,
    /// The engine can't say whether agents of the latest turn still work.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
    /// What a message can begin with after a `/`, as its engine last listed it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    /// What the engine says that each of these does, by its name. One that it says nothing about
    /// isn't in here. The text is the engine's, cut and cleaned.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub command_descriptions: BTreeMap<String, String>,
    /// The main agent's list of tasks, the latest one. Missing while there is none.
    #[serde(default, skip_serializing_if = "flab_runner::talk::Tasks::is_empty")]
    pub tasks: flab_runner::talk::Tasks,
    /// Working copies that the engine made beside Flab's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elsewhere: Vec<flab_runner::talk::Elsewhere>,
    /// Each time that the person went back or undid that, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backs: Vec<talk::Went>,
    /// What going back and going on aside didn't do, if one of them happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<String>,
    /// Since when the private copy is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy_removed: Option<CopyRemoved>,
    /// The changes that the copy had, as a patch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_diff: Option<Ref>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde asks with a reference"
)]
fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// A card by its name only, without its text. Flab's own tools get this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Value>,
    pub title: String,
}

/// A message that wasn't sent yet. A conversation names its cards only. Who takes it back gets
/// all of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting<C = Card> {
    pub id: String,
    pub at: Timestamp,
    #[serde(
        default,
        deserialize_with = "asker::if_known",
        skip_serializing_if = "Option::is_none"
    )]
    pub by: Option<Asker>,
    pub text: String,
    /// The cards that go with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub along: Vec<C>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// It is to go into the turn that works, and not to wait for its end.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub add: bool,
    /// Why it waits although it is to be added, in words to show. Without this, it goes in soon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// Which conversations to list. Without a filter, the newest of all.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConversationFilter {
    pub product: Option<String>,
    pub state: Option<String>,
    /// Only those that work on the work item with this id, or on one below it.
    pub work: Option<String>,
    /// Somewhere in the title, or in the beginning of the first message, in small or capital
    /// letters.
    pub text: Option<String>,
    /// Only those that began before this one.
    pub before: Option<String>,
    /// Only those that a person began to make something, or only the others.
    pub makes: Option<bool>,
    pub limit: Option<usize>,
    /// Say what each takes on the disk, which needs a look at all its files after a change.
    #[serde(default)]
    pub sizes: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Conversations {
    /// The newest first.
    pub conversations: Vec<ConversationSummary>,
    pub more: bool,
    /// What a removal couldn't remove.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<LeftOver>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewConversation {
    /// The first message.
    pub text: String,
    /// What goes along with it: cards as [`cards`](crate::cards) made them and the person saw them.
    pub along: Vec<Card>,
    /// The ids of the pictures that go with it, as [`Core::add_picture`] gave them.
    pub pictures: Vec<String>,
    /// Without one, it is about nothing in particular.
    pub product: Option<String>,
    /// By default a private copy for a product, and an empty folder without one.
    pub place: Option<NewPlace>,
    /// One of `engines` in the settings.
    pub engine: Option<String>,
    /// As the engine calls it. By default, the usual one of the engine in the settings, and without
    /// one the engine picks.
    pub model: Option<String>,
    /// How much effort that model takes, as the engine calls the level. By default the engine picks.
    pub effort: Option<String>,
    /// One that the engine offers, as it calls it. By default the engine's own.
    pub mode: Option<String>,
    /// What the person read about the mode of the settings, if they chose none. If the engine then
    /// begins in another one, the message waits.
    pub shown_mode: Option<ShownMode>,
    /// One that counts as yours. Without one, the engine's title, or the beginning of the message.
    pub title: Option<String>,
    /// Any text that is new for each conversation a person wants. Asking twice with the same key
    /// makes one, so a client that got no reply can safely ask again. With another message, place,
    /// engine, model, effort, mode or workspace it is refused, and the refusal names the
    /// conversation that is there.
    pub key: Option<String>,
    /// The id of the work item that it works on. Only a person on Flab's page can say that.
    pub works_on: Option<String>,
    /// It is to make a tool, or to change this one. Then the engine and the model of `tool_maker`
    /// in the settings are the usual ones. Nothing else follows from it.
    pub makes: Option<Makes>,
    /// It is about this workspace. Only a person on Flab's page can say that. Its engine and model
    /// are those of `tool_maker` too.
    pub workspace: Option<WorkspaceWish>,
}

/// What begins a conversation.
pub(crate) enum Begun {
    /// A first message, in Flab's field or from elsewhere.
    Talk,
    /// What a person set for the end of their day, with the automation if its time began it.
    EndOfDay(Option<talk::Automation>),
}

/// See `docs/decisions/0055-where-a-conversation-works.md`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum NewPlace {
    /// A private copy.
    Copy {
        /// One of the product's repositories. By default the first.
        #[serde(default)]
        repository: Option<String>,
        /// The commit that the person saw. By default, the one that the checkout is on.
        #[serde(default)]
        commit: Option<String>,
        /// The files to take along that aren't committed. By default none.
        #[serde(default)]
        taken: Vec<String>,
        /// The ignored files that the person saw in the list. By default, all that
        /// `.worktreeinclude` names.
        #[serde(default)]
        included: Option<Vec<String>>,
        /// The folder of the repository that the person saw, if somebody did. It is only compared:
        /// if the settings name another one now, nothing starts.
        #[serde(default)]
        seen: Option<PathBuf>,
        /// Go on without the commands that the product names to prepare the copy.
        #[serde(default)]
        unprepared: bool,
    },
    /// The person's own checkout.
    Folder {
        #[serde(default)]
        repository: Option<String>,
        /// As for a copy.
        #[serde(default)]
        seen: Option<PathBuf>,
    },
    /// The person's Flab repository itself, only without a product. The folder is always the one that
    /// the settings name.
    Flab {
        /// As for a copy.
        #[serde(default)]
        seen: Option<PathBuf>,
    },
    Empty {},
}

/// How to go on with a private copy that isn't prepared.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoosePreparing {
    /// Without the commands.
    #[serde(default)]
    pub without: bool,
}

/// What became of that choice.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Chosen {
    Goes,
    /// The product's commands aren't allowed as they are now, so a person has to allow them first.
    Asks {
        prepare: Preparing,
    },
}

/// Where a conversation about a product could work, or without one in the Flab repository.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Where {
    /// The names of all repositories of the product, as it writes them. None for the Flab
    /// repository.
    pub repositories: Vec<String>,
    /// The one that the rest is about. Empty for the Flab repository.
    pub repository: String,
    /// Where it is on this machine.
    pub folder: PathBuf,
    /// The commit that the checkout is on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The branch that the checkout is on, if it is on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// The files that aren't committed.
    pub changed: Vec<Changed>,
    /// The ignored files that go along. They can be secrets.
    pub included: Vec<Included>,
    /// Why there can't be a private copy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_copy: Option<String>,
    /// The branches that a private copy can start from, besides what the checkout is on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<StartBranch>,
    /// What would prepare a private copy, and whether a person allowed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prepare: Option<Preparing>,
    /// The conversations that work in the folder itself, or can at any moment.
    pub in_folder: Vec<ConversationSummary>,
    /// What a harness would start or use from this repository without asking, by its files as they
    /// are now and as they were committed. A copy can have either. One entry for each harness that
    /// has something.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<RepositoryStarts>,
    /// How the latest new session of each engine began here, by the name of the engine.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub begins: BTreeMap<String, BeginsHere>,
}

/// The mode of an engine's own settings in one repository, as its latest sessions there had it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BeginsHere {
    /// In a private copy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub copy: Option<Begins>,
    /// In the folder itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<Begins>,
}

/// The same for where no settings of a project count.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BeginsElsewhere {
    /// Its latest new session, wherever that was.
    pub last: Begins,
    /// The latest one in an empty folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty: Option<Begins>,
}

impl Where {
    /// What the harness of this id would start.
    pub(crate) fn starts_of(&self, kind: &str) -> &[Starts] {
        let found = self.starts.iter().find(|one| one.kind == kind);
        found.map_or(&[], |one| &one.starts)
    }
}

/// What one harness would start or use from a repository without asking.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RepositoryStarts {
    /// The [`EngineAbout::kind`] of an engine that would.
    pub kind: &'static str,
    /// To show to a person.
    pub name: String,
    pub starts: Vec<Starts>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct NewMessage {
    pub text: String,
    /// As in [`NewConversation`].
    pub along: Vec<Card>,
    /// As in [`NewConversation`].
    pub pictures: Vec<String>,
    /// As in [`NewConversation`].
    pub key: Option<String>,
    /// If a turn works, add the message to it. Without this, or if the engine can't do that, it waits
    /// for the end of the turn. Then [`Waiting::why`] says why.
    pub add: bool,
}

/// An answer to an open request for permission or to a form.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    /// Its id, such as `r1`, so that a late answer can't end up at another one.
    pub request: String,
    /// For a request for permission.
    pub answer: Option<Choice>,
    /// For the engine, after a `no`. That ends its turn, so this is the next message.
    pub message: Option<String>,
    /// For a form. `null` skips it.
    #[serde(default, deserialize_with = "given")]
    pub values: Option<Option<Map<String, Value>>>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    /// The turn that the person saw, so that a late click can't stop the next one.
    pub turn: u32,
    /// Send the messages that wait afterwards, instead of taking them back.
    #[serde(default)]
    pub send: bool,
}

/// Which agent below the main one is to stop. The others go on.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StopAgent {
    /// Its `id`, as in the agents of the conversation.
    pub agent: String,
}

/// What came of a [`Stop`], or of taking back one message.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stopping {
    #[serde(flatten)]
    pub conversation: Conversation,
    /// The messages that aren't sent any more.
    pub taken_back: Vec<Waiting>,
}

/// Go on in the same conversation from before a message.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoBack {
    /// The id of a message of the person that was sent, such as `m2`.
    pub before: String,
}

/// Undo the latest going back.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UndoBack {
    /// Its id, such as `g1`.
    pub back: String,
}

/// Go on in a second conversation.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, default)]
pub struct GoAside {
    /// The same request with the same key gives the conversation that it made.
    pub key: String,
    /// The message before which it leaves off. Without one, it goes on from where the
    /// conversation is, and while a turn runs from before that turn.
    pub before: Option<String>,
    /// The first message of the new one. It can begin without.
    pub text: String,
    pub along: Vec<Card>,
    pub pictures: Vec<String>,
}

/// All of it is done, or nothing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeConversation {
    /// Yours, which the engine never replaces. An empty one gives the title back to the engine, or
    /// to your first message.
    pub title: Option<String>,
    /// From the next message on, as the engine calls it. With `null`, Flab chooses none any more,
    /// and the engine goes on with what it has.
    #[serde(default, deserialize_with = "given")]
    pub model: Option<Option<String>>,
    /// How much effort the model takes, from the next message on, as the engine calls the level. It is
    /// for the model that is given with it, or for the one before. Another model takes it back.
    pub effort: Option<String>,
    /// How much the engine does without a question, from the next message on, as it calls it.
    pub mode: Option<String>,
    /// The id of a message that waits.
    pub take_back: Option<String>,
    /// The id of an answer that allowed something for the whole conversation.
    pub forget: Option<String>,
    /// The id of the work item that it works on from now on, or `null` for none. Only a person on
    /// Flab's page can say that, and nothing else changes with it.
    #[serde(default, deserialize_with = "given")]
    pub works_on: Option<Option<String>>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewBranch {
    /// By default the title of the conversation.
    pub name: Option<String>,
}

/// The engines that a conversation can be with.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Engines {
    /// Their names, in order. What starts them stays in the settings.
    pub engines: Vec<String>,
    /// The one unless somebody chooses another.
    pub default: String,
    /// The model to begin with on that engine, if it isn't the usual one, and its effort.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// What is known about each.
    pub about: BTreeMap<String, EngineAbout>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EngineAbout {
    /// To show in place of the name in the settings.
    pub title: String,
    /// The id of the harness that the command starts, if Flab knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<&'static str>,
    /// Whether Flab can look for what a repository starts by itself with this engine. Only then
    /// does a place without an entry of its `kind` in [`Where::starts`] mean that nothing was found.
    pub looks_in_repository: bool,
    /// The mode that it had when it last opened a session for a conversation on this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_mode: Option<flab_runner::Mode>,
    /// What could be chosen then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<flab_runner::Mode>,
    /// The mode in which it begins by its own settings, as far as Flab heard it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub begins: Option<BeginsElsewhere>,
    /// The mode that the person chose last in a conversation with it, for the next one. They see it
    /// at the field before they send anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen_mode: Option<String>,
    /// They may have chosen one, and nobody knows which. Then the next one begins in the engine's own.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub choice_lost: bool,
    /// What a conversation that the person begins has before Flab ever heard it, if Flab knows.
    pub at_first: ForPerson,
    /// The program that it needs, if that isn't on this computer, so that the page can say it
    /// before anything is written. An engine that is here can still fail to start or to sign in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// What it is and can do, as the latest conversation with its command of today found it, or else
    /// as far as that command says. Nothing for a command that Flab doesn't know and hasn't talked to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<flab_runner::Description>,
}

/// What a harness would start or use from a repository by itself, by its files as they are now and
/// as they were committed.
pub(crate) async fn starts_of(
    files: RepositoryFiles,
    folder: &Path,
    commit: Option<&str>,
) -> Vec<Starts> {
    let mut all = (files.in_folder)(folder);
    if let Some(commit) = commit {
        for one in committed_starts(files, folder, commit).await {
            if !all.contains(&one) {
                all.push(one);
            }
        }
    }
    all
}

/// What would be started from the files of a commit.
async fn committed_starts(files: RepositoryFiles, repository: &Path, commit: &str) -> Vec<Starts> {
    let mut all = Vec::new();
    for file in files.names {
        let (folder, name) = file.rsplit_once('/').unwrap_or((".", file));
        // The folder isn't there, or it is something else, such as a link.
        let names = git::list(repository, &format!("{commit}:./{folder}")).await;
        let is_link = match &names {
            Ok(names) if !names.iter().any(|one| one == name) => continue,
            Ok(_) => false,
            Err(_) => {
                let top = git::list(repository, &format!("{commit}:./")).await;
                if top.is_ok_and(|top| !top.iter().any(|one| one == folder)) {
                    continue;
                }
                true
            }
        };
        let text = git::read(repository, &format!("{commit}:./{file}")).await;
        let text = text.ok().filter(|_| !is_link);
        all.extend((files.in_file)(file, text.as_deref()));
    }
    all
}

/// [`starts_of`] for each of these harnesses that has something.
async fn repository_starts(
    looked: Vec<InRepository>,
    folder: &Path,
    commit: Option<&str>,
) -> Vec<RepositoryStarts> {
    let mut all = Vec::new();
    for one in looked {
        let starts = starts_of(one.files, folder, commit).await;
        if !starts.is_empty() {
            all.push(RepositoryStarts {
                kind: one.kind,
                name: one.name,
                starts,
            });
        }
    }
    all
}

/// Tells `null` from a field that is missing.
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

const ONLY_A_PERSON: &str = "only a person can choose the mode that asks nothing, on Flab's page";

/// Fails for a mode that asks nothing, and for one that the engine didn't offer, unless that says
/// enough.
fn asks_something(
    engine: &talk::Engine,
    mode: &str,
    offered: impl Iterator<Item = Mode>,
    is_enough: bool,
) -> Result<()> {
    let known = harness::by_command(&engine.command).before_it_is_heard();
    let all = known.modes.into_iter().chain(offered);
    let all: Vec<Mode> = all.filter(|one| one.mode == mode).collect();
    let asks_nothing = |one: &Mode| one.asks.as_deref() == Some("never");
    if mode == FULL_ACCESS || all.iter().any(asks_nothing) {
        return Err(Error::NotAllowed(ONLY_A_PERSON.to_owned()));
    }
    if all.is_empty() && !is_enough {
        let message = "Flab doesn't know this mode of the engine yet, so only a person can choose it, \
                       on Flab's page";
        return Err(Error::NotAllowed(message.to_owned()));
    }
    Ok(())
}

/// For what only a person on Flab's page can ask for.
pub(crate) fn only_the_person(by: &Asker) -> Result<()> {
    if by.who == Who::Person && by.through == Some(Through::Page) {
        return Ok(());
    }
    let message = "only a person can choose that, on Flab's page";
    Err(Error::NotAllowed(message.to_owned()))
}

/// Only you: on Flab's page, with a command, or with a program that has the token. No tool, no agent,
/// and nothing that Flab does by itself.
pub fn may_talk(by: &Asker) -> Result<()> {
    let who = match &by.who {
        Who::Person | Who::Account => return Ok(()),
        Who::Tool { .. } => "a tool",
        Who::Agent(_) => "an agent",
        Who::Flab => "Flab itself",
    };
    Err(Error::NotAllowed(format!(
        "{who} can't write in a conversation, allow, stop or start anything there. Only a person can"
    )))
}

impl Core {
    /// A conversation is made out of sight first. What a crash left there, with its first message
    /// and its pictures, goes after a day.
    pub(crate) fn forget_unfinished_conversations(&self) {
        let Ok(all) = fs::read_dir(self.conversations_dir()) else {
            return;
        };
        for one in all.flatten() {
            let name = one.file_name();
            let unfinished = name.to_str().is_some_and(|name| name.starts_with(".new-"));
            let changed = one.metadata().and_then(|about| about.modified());
            let age = changed.ok().and_then(|changed| changed.elapsed().ok());
            let day = std::time::Duration::from_secs(24 * 60 * 60);
            // What doesn't go now goes another time.
            if unfinished && age.is_some_and(|age| age > day) {
                let _ = fs::remove_dir_all(one.path());
            }
        }
    }

    pub(crate) fn conversations_dir(&self) -> PathBuf {
        self.data().join("conversations")
    }

    pub fn engines(&self) -> Result<Engines> {
        let settings = self.settings()?;
        let mut about: BTreeMap<String, EngineAbout> = settings
            .engines
            .iter()
            .map(|(name, command)| {
                let about = EngineAbout {
                    title: harness::title_of(name),
                    kind: harness::id_of(command),
                    looks_in_repository: harness::by_command(command).repository().is_some(),
                    last_mode: None,
                    modes: Vec::new(),
                    begins: offered(self.data(), command).and_then(|offered| {
                        Some(BeginsElsewhere {
                            empty: offered.begins_in(&Spot::Empty).cloned(),
                            last: offered.begins?,
                        })
                    }),
                    chosen_mode: None,
                    choice_lost: false,
                    at_first: harness::by_command(command).before_it_is_heard(),
                    missing: harness::by_command(command).missing(),
                    harness: harness::of_command(command),
                };
                (name.clone(), about)
            })
            .collect();
        let mut opened: Vec<_> = self
            .index()?
            .conversations()?
            .into_iter()
            .filter_map(|one| Some((one.engine?, one.opened?)))
            .collect();
        opened.sort_by_key(|(_, opened)| opened.at);
        for (engine, opened) in opened {
            if let Some(about) = about.get_mut(&engine) {
                about.last_mode = Some(opened.mode);
                about.modes = opened.modes;
            }
        }
        self.add_harnesses(&settings.engines, &mut about)?;
        for (name, about) in &mut about {
            match self.chosen_last(name)? {
                LastChoice::Mode(mode) => about.chosen_mode = Some(mode),
                LastChoice::Never => {}
                LastChoice::Lost => about.choice_lost = true,
            }
        }
        let begins = self.begins_with(&settings)?;
        Ok(Engines {
            engines: about.keys().cloned().collect(),
            default: begins.engine,
            model: begins.model,
            effort: begins.effort,
            about,
        })
    }

    /// Puts what the latest conversation with each engine found in place of what its command says.
    /// Only one that had the command which the engine has now counts: another one can be another
    /// program under the same name.
    fn add_harnesses(
        &self,
        commands: &BTreeMap<String, Vec<String>>,
        about: &mut BTreeMap<String, EngineAbout>,
    ) -> Result<()> {
        let mut all = self.index()?.conversations()?;
        all.sort_by_key(|one| {
            let opened = one.opened.as_ref().map(|opened| opened.at);
            opened.or(one.changed)
        });
        let mut found = HashSet::new();
        for one in all.into_iter().rev() {
            let (Some(name), Some(harness)) = (one.engine, one.harness) else {
                continue;
            };
            let (Some(command), Some(about)) = (commands.get(&name), about.get_mut(&name)) else {
                continue;
            };
            if found.contains(&name) {
                continue;
            }
            let folder = self.conversations_dir().join(&one.reference.id);
            let had = talk::Conversation::load(&folder);
            if had.is_ok_and(|had| had.engine.command == *command) {
                about.harness = Some(harness);
                found.insert(name);
            }
        }
        Ok(())
    }

    /// The version of an installed engine, how well it was tried, and whether somebody is signed
    /// in. Nothing for one that can't be asked. It asks nothing that has to wait for a press: that
    /// is what the last try of the engine found.
    pub async fn engine_check(&self, name: &str) -> Result<Option<Check>> {
        let Some(command) = self.settings()?.engines.remove(name) else {
            return Ok(None);
        };
        let Some(mut check) = self.ask_about(&command).await? else {
            return Ok(None);
        };
        if check.signed_in.is_none()
            && let Some((signed_in, at)) = self.kept_sign_in(name, &command)?
        {
            check.signed_in = Some(signed_in);
            check.signed_in_at = Some(at);
        }
        Ok(Some(check))
    }

    /// What the engine that `command` starts says about itself. It is asked once at a time: who
    /// asks meanwhile waits for that answer.
    async fn ask_about(&self, command: &[String]) -> Result<Option<Check>> {
        let asked = {
            let asking = self.shared.asking_about.lock();
            let mut asking = asking.unwrap_or_else(PoisonError::into_inner);
            asking.retain(|_, one| one.strong_count() > 0);
            asking
                .get(command)
                .and_then(Weak::upgrade)
                .unwrap_or_else(|| {
                    let new = Arc::default();
                    asking.insert(command.to_vec(), Arc::downgrade(&new));
                    new
                })
        };
        let answer = asked.get_or_try_init(|| async {
            // An empty folder of Flab's, as for a try of the engine.
            let folder = self.empty_folder()?;
            Ok::<_, Error>(match harness::by_command(command).check(folder.path()) {
                Some(check) => Some(check.await),
                None => None,
            })
        });
        Ok(answer.await?.clone())
    }

    /// The folder of a conversation, which holds everything about it.
    pub fn conversation_folder(&self, id: &str) -> Result<PathBuf> {
        // Only a name that was found in the folder is used as a path.
        if self.index()?.has_conversation(id)? {
            Ok(self.conversations_dir().join(id))
        } else {
            Err(Error::NotFound(format!("there is no conversation {id:?}")))
        }
    }

    pub fn list_conversations(&self, filter: &ConversationFilter) -> Result<Conversations> {
        let mut all = self.index()?.conversations()?;
        if let Some(before) = &filter.before {
            let place = all.iter().position(|one| one.reference.id == *before);
            let place = place.ok_or_else(|| {
                Error::Conflict(format!("there is no conversation {before} any more"))
            })?;
            all.drain(..=place);
        }
        let text = filter.text.as_ref().map(|text| text.trim().to_lowercase());
        let on = filter.work.as_ref().map(|id| self.with_below(id));
        let on = on.transpose()?;
        let beginnings = match text {
            Some(_) => self.unsynced_index().beginnings()?,
            None => HashMap::new(),
        };
        all.retain(|one| {
            let state = one.state.map(state_name);
            let same = |wanted: &Option<String>, actual: Option<&str>| {
                wanted
                    .as_deref()
                    .is_none_or(|wanted| actual == Some(wanted))
            };
            same(&filter.product, one.product.as_deref())
                && same(&filter.state, state)
                && filter
                    .makes
                    .is_none_or(|makes| one.makes.is_some() == makes)
                && on.as_ref().is_none_or(|on| {
                    let work = one.work.as_ref();
                    work.is_some_and(|work| on.contains(&work.id))
                })
                && text.as_ref().is_none_or(|text| {
                    let beginning = beginnings.get(&one.reference.id);
                    let mut words = [Some(&one.title), beginning].into_iter().flatten();
                    words.any(|words| words.to_lowercase().contains(text))
                })
        });
        let limit = limit_of(filter.limit);
        let more = all.len() > limit;
        let left = self.left_over(&all)?;
        all.truncate(limit);
        self.place_conversations(&mut all)?;
        self.unsynced_index().add_words(&mut all)?;
        if filter.sizes {
            for one in &mut all {
                let id = &one.reference.id;
                let dir = self.conversations_dir().join(id);
                // Files of a copy only change while something works, which the record shows.
                let stamp = format!("{:?} {:?} {}", one.changed, one.closing, one.runner);
                one.size = Some(self.search_index()?.size(id, &stamp, &dir)?);
            }
        }
        Ok(Conversations {
            conversations: all,
            more,
            left,
        })
    }

    /// The id of a work item, and those of the items below it.
    pub(crate) fn with_below(&self, id: &str) -> Result<HashSet<String>> {
        let filter = WorkFilter {
            part_of: Some(id.to_owned()),
            ..WorkFilter::default()
        };
        let below = self.list_work(&filter)?;
        let below = below.into_iter().map(|work| work.reference.id);
        Ok(below.chain([id.to_owned()]).collect())
    }

    pub fn conversation(&self, id: &str) -> Result<Conversation> {
        let found = self.index()?.conversation(id)?;
        let mut found =
            found.ok_or_else(|| Error::NotFound(format!("there is no conversation {id:?}")))?;
        self.place_conversations(std::slice::from_mut(&mut found.summary))?;
        if let Some(more) = &mut found.more {
            for agent in &mut more.agents {
                agent.repository.clone_from(&found.summary.repository);
            }
        }
        Ok(found)
    }

    /// A page of entries, the last ones unless the filter says otherwise.
    pub fn entries(&self, id: &str, filter: &EntryFilter) -> Result<Page> {
        let dir = self.conversation_folder(id)?;
        let limit = limit_of(filter.limit);
        self.entry_index()?.page(&dir, id, filter, limit)
    }

    /// The entries that are new or changed since an earlier look. Whoever asks for that follows the
    /// conversation for a few seconds: see [`Core::grown`].
    pub fn news(&self, id: &str, filter: &EntryFilter, since: &str) -> Result<News> {
        let works = {
            let index = self.unsynced_index();
            index.conversation_state(id)?
        };
        let dir = match works {
            // It was there at the last look, which is a moment ago. This happens many times a second.
            Some(_) => self.conversations_dir().join(id),
            None => self.conversation_folder(id)?,
        };
        let mut news = self.entry_index()?.since(&dir, id, filter, since)?;
        // Nothing grows in one where nothing works.
        news.working = matches!(works.flatten(), Some(State::Working | State::Asking));
        if news.working {
            if self.followed().add(id) {
                self.shared.follows.send_replace(());
            }
        } else {
            self.followed().remove(id);
        }
        Ok(news)
    }

    /// The conversations that somebody follows, and how long their records are now. This is one look
    /// at the size of a file for each, and nothing at all if nobody follows.
    pub fn grown(&self) -> Vec<(Ref, u64)> {
        let followed = self.followed().now().into_iter();
        let sizes = followed.filter_map(|id| {
            let record = self.conversations_dir().join(&id).join("events.jsonl");
            Some((Ref::conversation(&id), fs::metadata(record).ok()?.len()))
        });
        sizes.collect()
    }

    /// Changes when somebody follows a conversation that nobody followed before.
    pub(crate) fn follows(&self) -> watch::Receiver<()> {
        self.shared.follows.subscribe()
    }

    /// A part of something that is too long for an entry, by the id in its reference.
    pub(crate) fn long(&self, id: &str, offset: u64, limit: u64) -> Result<Content> {
        let missing = || Error::NotFound(format!("there is no evidence {id:?}"));
        let mut parts = id.splitn(3, '/');
        let mut part = || parts.next().ok_or_else(missing);
        let (conversation, place, name) = (part()?, part()?, part()?);
        let dir = self.conversation_folder(conversation)?;
        let (about, text) = match talk::evidence(&dir, place, name) {
            Ok(Long::Change(patch)) => (About::Diff, patch),
            Ok(Long::Text { name, text }) => (About::Log { name }, text),
            Err(flab_runner::Error::Invalid(_)) => return Err(missing()),
            Err(error) => return Err(error.into()),
        };
        let bytes = text.as_bytes();
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let limit = Limit {
            bytes: limit,
            lines: usize::MAX,
        };
        let most = usize::try_from(limit.bytes).unwrap_or(usize::MAX);
        let mut end = start.saturating_add(most).min(bytes.len());
        if end < bytes.len() {
            end = start + end_of_part(&bytes[start..end]);
        }
        Ok(Content {
            reference: Ref::local("flab/evidence", id.to_owned()),
            body: about.with(String::from_utf8_lossy(&bytes[start..end]).into_owned()),
            size: bytes.len() as u64,
            offset: start as u64,
            next: (end < bytes.len() && end > start).then_some(end as u64),
        })
    }

    /// Where a conversation about this product could work, and what would go along.
    pub async fn place_of(&self, product: &str, repository: Option<&str>) -> Result<Where> {
        self.place_from(product, repository, None).await
    }

    /// The same for a private copy that starts from the commit `from` and not from the one that
    /// the checkout is on.
    pub(crate) async fn place_from(
        &self,
        product: &str,
        repository: Option<&str>,
        from: Option<&str>,
    ) -> Result<Where> {
        let settings = self.settings()?;
        let product = settings.product(product)?;
        let (repository, folder) = settings.one_repository_of(&product, repository)?;
        let folder = folder.to_owned();
        if !folder.is_dir() {
            let message = format!("there is no folder {}", folder.display());
            return Err(Error::Conflict(message));
        }
        let (checkout, no_copy) = match talk::checkout(&folder).await {
            Ok(checkout) => (Some(checkout), None),
            Err(error) => (None, Some(error.to_string())),
        };
        let branch = git::branch_of(&folder).await;
        let in_folder = self.working_in(&folder)?;
        let top = checkout.as_ref().map(|one| one.repository.clone());
        let begins = self.begins_here(&settings, &folder, top);
        let (commit, changed, included) = match checkout {
            Some(checkout) => (Some(checkout.commit), checkout.changed, checkout.included),
            None => (None, Vec::new(), Vec::new()),
        };
        let from = match from {
            Some(from) => Some(git::resolve(&folder, from).await?),
            None => commit.clone(),
        };
        let starts = repository_starts(harness::repositories(), &folder, from.as_deref()).await;
        let branches = git::start_branches(&folder).await.unwrap_or_default();
        Ok(Where {
            branches,
            prepare: self.preparing(&product, repository, &folder),
            starts,
            begins,
            repository: repository.to_owned(),
            repositories: product.repositories.clone(),
            folder,
            commit,
            branch,
            changed,
            included,
            no_copy,
            in_folder,
        })
    }

    /// How each engine began in this folder, and in private copies of the repository `top`.
    fn begins_here(
        &self,
        settings: &Settings,
        folder: &Path,
        top: Option<PathBuf>,
    ) -> BTreeMap<String, BeginsHere> {
        let copy = top.map(|repository| Spot::Copy { repository });
        let folder = folder.canonicalize().ok();
        let folder = folder.map(|path| Spot::Folder { path });
        let mut all = BTreeMap::new();
        for (name, command) in &settings.engines {
            let Some(offered) = offered(self.data(), command) else {
                continue;
            };
            let begins = |spot: &Option<Spot>| offered.begins_in(spot.as_ref()?).cloned();
            let (copy, folder) = (begins(&copy), begins(&folder));
            if copy.is_some() || folder.is_some() {
                all.insert(name.clone(), BeginsHere { copy, folder });
            }
        }
        all
    }

    /// The conversations that work in this folder itself, or can at any moment.
    fn working_in(&self, folder: &Path) -> Result<Vec<ConversationSummary>> {
        let own = folder.canonicalize().ok();
        let mut all = self.index()?.conversations()?;
        all.retain(|one| {
            // It is still there if the engine is, which can go on by itself.
            one.folder.is_some() && one.folder == own && one.runner
        });
        Ok(all)
    }

    /// Where a conversation in the person's Flab repository works, as [`Self::place_of`] says it for
    /// a product.
    pub async fn flab_place(&self) -> Result<Where> {
        let settings = self.settings()?;
        let folder = flab_folder_of(&settings)?;
        let begins = self.begins_here(&settings, &folder, None);
        let checkout = talk::checkout(&folder).await.ok();
        let (commit, changed) = checkout.map(|one| (one.commit, one.changed)).unzip();
        let starts = repository_starts(harness::repositories(), &folder, commit.as_deref()).await;
        Ok(Where {
            branches: Vec::new(),
            prepare: None,
            starts,
            begins,
            repositories: Vec::new(),
            repository: String::new(),
            branch: git::branch_of(&folder).await,
            in_folder: self.working_in(&folder)?,
            folder,
            commit,
            changed: changed.unwrap_or_default(),
            included: Vec::new(),
            no_copy: None,
        })
    }

    /// Makes a conversation with its first message, and returns once a runner works on it.
    pub async fn talk(&self, new: NewConversation, by: &Asker) -> Result<Conversation> {
        may_talk(by)?;
        self.begin_talk(new, by, Begun::Talk).await
    }

    /// The same, for whoever was already let in: a person, or an automation that one set.
    pub(crate) async fn begin_talk(
        &self,
        new: NewConversation,
        by: &Asker,
        begun: Begun,
    ) -> Result<Conversation> {
        if new.works_on.is_some() {
            self.may_work_on(new.works_on.as_deref(), by)?;
        }
        if new.workspace.is_some() {
            tools::may_edit(by)?;
        }
        check_key(new.key.as_deref())?;
        along::check_message(&new.text, &new.along)?;
        if let Some(tool) = new.makes.as_ref().and_then(|makes| makes.tool.as_deref()) {
            tools::check_name(tool)?;
        }
        let existing = match &new.key {
            Some(key) => self.index()?.conversation_of(key)?,
            None => None,
        };
        if let Some(existing) = existing {
            return self.same_conversation(&existing, &new).await;
        }
        let pictures = match self.pictures_for(&new.pictures, None) {
            Ok(pictures) => pictures,
            Err(error) => {
                // Another request with the same key may have sent them just now.
                let made = match &new.key {
                    Some(key) => self.index()?.conversation_of(key)?,
                    None => None,
                };
                return match made {
                    Some(made) => self.same_conversation(&made, &new).await,
                    None => Err(error),
                };
            }
        };
        let id = new_id()?;
        let mut about = self.about(&id, &new, by).await?;
        if let Begun::EndOfDay(automation) = begun {
            // Also if the person pressed the button: there is no field that says the mode.
            about.engine.begins = None;
            about.automation = automation;
        }
        if let Some(mode) = &about.engine.mode {
            self.may_begin_in(&about.engine, mode, by)?;
        }
        if about.engine.mode.as_deref() == Some(FULL_ACCESS) && !about.may_ask_nothing() {
            return Err(Error::NotAllowed(ONLY_A_PERSON.to_owned()));
        }

        // Prepared out of sight, so that one is either complete with its message or not there.
        let all = self.conversations_dir();
        let hidden = tempfile::Builder::new().prefix(".new-").tempdir_in(&all);
        let hidden = hidden.map_err(at(&all))?;
        let prepared = hidden.path().join("conversation");
        talk::create(&prepared, &about)?;
        let message = message(
            new.text.clone(),
            new.along.clone(),
            about_pictures(&pictures),
        );
        let title = new.title.clone().map(|title| What::Title { title });
        let said = [message].into_iter().chain(title).collect();
        talk::say_with_pictures(&prepared, by, new.key.as_deref(), said, &pictures)?;
        if let Some(work) = &new.works_on {
            works_on::write(&prepared, Some(work), by)?;
        }
        if let Some(wish) = &new.workspace {
            tools::set_workspace_in(self, &prepared, wish, &[])?;
        }
        let added = self
            .index()?
            .add_conversation(&id, &prepared, new.key.as_deref())?;
        if added != id {
            return self.same_conversation(&added, &new).await;
        }
        if new.mode.is_some() && only_the_person(by).is_ok() {
            self.remember_choice(&id);
        }
        self.sent_pictures(&new.pictures);
        let begun = self.have_runner(&id).await;
        begun.map_err(|error| {
            Error::Failed(format!(
                "conversation {id} was created, but nobody works on it: {error}"
            ))
        })?;
        self.conversation(&id)
    }

    /// The one that an earlier request with the same key made.
    async fn same_conversation(&self, id: &str, new: &NewConversation) -> Result<Conversation> {
        let dir = self.conversation_folder(id)?;
        let first = talk::said(&dir)?.into_iter().next().map(|said| said.what);
        let conversation = self.conversation(id)?;
        let pictures = self.pictures_for(&new.pictures, Some(&dir));
        let pictures = pictures.map_err(|_| used_before(id))?;
        let wanted = message(
            new.text.clone(),
            new.along.clone(),
            about_pictures(&pictures),
        );
        if first != Some(wanted)
            || conversation.summary.product != new.product
            || conversation.summary.makes != new.makes
            // What was asked for, and not what came of it: a default or the checkout can have
            // moved on since, and the same request is still the same.
            || talk::Conversation::load(&dir)?.asked != Some(asked(new))
        {
            return Err(used_before(id));
        }
        self.sent_pictures(&new.pictures);
        // The earlier one may have ended before it came to this. A new runner would also send what
        // is held, and asking once more doesn't ask for that.
        if self.conversation(id)?.summary.held.is_none() {
            self.have_runner(id).await?;
        }
        self.conversation(id)
    }

    /// What a new conversation is started with.
    async fn about(
        &self,
        id: &str,
        new: &NewConversation,
        by: &Asker,
    ) -> Result<talk::Conversation> {
        let settings = self.settings()?;
        let (chosen, begins) = if new.makes.is_some() || new.workspace.is_some() {
            let chosen = settings.tool_maker.clone();
            let begins = BeginsWith {
                engine: self.engine_for(&settings, &chosen)?,
                model: None,
                effort: None,
            };
            (chosen, begins)
        } else {
            let begins = self.begins_with(&settings)?;
            (settings.conversation.clone(), begins)
        };
        let engine = new.engine.as_deref().unwrap_or(&begins.engine);
        // Who names one of them has chosen, and without a word the rest is as usual.
        let names_none = new.engine.is_none() && new.model.is_none() && new.effort.is_none();
        let (last_model, last_effort) = if names_none {
            (begins.model, begins.effort)
        } else {
            (None, None)
        };
        let command = settings.engines.get(engine).ok_or_else(|| {
            let known: Vec<_> = settings.engines.keys().map(String::as_str).collect();
            let known = known.join(", ");
            Error::Invalid(format!("there is no engine `{engine}`. There is: {known}"))
        })?;
        let model = match &new.model {
            Some(model) => Some(checked_model(model)?),
            None => last_model.or_else(|| settings.model_for(engine, &chosen)),
        };
        let place = self.place(&settings, new).await?;
        Ok(talk::Conversation {
            prepare: self.preparation_for(new, &place).await?,
            id: id.to_owned(),
            at: Timestamp::now(),
            by: Some(by.clone()),
            product: new.product.clone(),
            place,
            automation: None,
            engine: talk::Engine {
                name: engine.to_owned(),
                command: command.clone(),
                model,
                effort: checked_effort(new.effort.as_deref())?.or(last_effort),
                mode: new.mode.clone(),
                shown_mode: new.shown_mode.clone(),
                begins: self.first_mode(engine, by)?,
            },
            makes: new.makes.clone(),
            asked: Some(asked(new)),
            from: None,
        })
    }

    /// Where the first mode comes from if the person begins it in Flab's field. Nothing for what a
    /// program, a tool or an agent begins: those begin as the engine does.
    fn first_mode(&self, engine: &str, by: &Asker) -> Result<Option<BeginsIn>> {
        if only_the_person(by).is_err() {
            return Ok(None);
        }
        Ok(Some(match self.chosen_last(engine)? {
            LastChoice::Mode(mode) => BeginsIn::Last { mode },
            LastChoice::Never => BeginsIn::Usual {},
            LastChoice::Lost => BeginsIn::Own {},
        }))
    }

    /// Fails for a program that wants the mode that asks nothing, Flab's own or one of the engine, or
    /// one of which nobody knows yet how much it asks: only the person gives that, in Flab's field.
    fn may_choose_mode(&self, id: &str, mode: &str, by: &Asker) -> Result<()> {
        if only_the_person(by).is_ok() {
            return Ok(());
        }
        let about = talk::Conversation::load(&self.conversation_folder(id)?)?;
        let opened = self.conversation(id)?.summary.opened;
        // What it doesn't offer here, it refuses itself.
        let is_heard = opened.is_some();
        let offered = opened.into_iter().flat_map(|opened| opened.modes);
        asks_something(&about.engine, mode, offered, is_heard)
    }

    /// The same for a new conversation. What the engine offers there is only heard later, so the mode
    /// has to be one that it had in another conversation.
    fn may_begin_in(&self, engine: &talk::Engine, mode: &str, by: &Asker) -> Result<()> {
        if only_the_person(by).is_ok() {
            return Ok(());
        }
        let all = self.index()?.conversations()?.into_iter();
        let with_it = all.filter(|one| one.engine.as_ref() == Some(&engine.name));
        let opened = with_it.filter_map(|one| one.opened);
        let offered = opened.flat_map(|opened| opened.modes);
        asks_something(engine, mode, offered, false)
    }

    /// What runs in a new private copy before the first turn. Refused while a person hasn't
    /// allowed it, unless the conversation is to go on without it.
    async fn preparation_for(
        &self,
        new: &NewConversation,
        place: &Place,
    ) -> Result<Option<Preparation>> {
        let (
            Some(product),
            Place::Copy {
                repository: top,
                commit,
                ..
            },
        ) = (&new.product, place)
        else {
            return Ok(None);
        };
        let (repository, skips) = match &new.place {
            Some(NewPlace::Copy {
                repository,
                unprepared,
                ..
            }) => (repository.as_deref(), *unprepared),
            _ => (None, false),
        };
        if skips {
            return Ok(None);
        }
        let (product, _, folder) = self.product_folder(product, repository)?;
        self.prepares(&product, &folder, top, commit).await
    }

    /// The commands of the product for a copy of `top` at `commit`, as a person allows them now.
    async fn prepares(
        &self,
        product: &Product,
        folder: &Path,
        top: &Path,
        commit: &str,
    ) -> Result<Option<Preparation>> {
        let Some(mut preparation) = self.preparation(product, folder)? else {
            return Ok(None);
        };
        // The commands run what is in the repository, and this may be somebody else's.
        if !git::is_own(top, commit).await {
            preparation.ask = Some(
                "this commit is on none of your own branches, so the commands would run what \
                 somebody else may have written"
                    .to_owned(),
            );
        }
        Ok(Some(preparation))
    }

    /// What prepares the copy of a conversation that goes on aside from `first`. One that began
    /// without stays without. The rest is what a person allows now, not what they allowed then.
    async fn preparation_aside(
        &self,
        first: &talk::Conversation,
        place: &Place,
    ) -> Result<Option<Preparation>> {
        let (
            Some(product),
            Place::Copy {
                repository: top,
                commit,
                ..
            },
        ) = (&first.product, place)
        else {
            return Ok(None);
        };
        if first.prepare.is_none() && matches!(first.place, Place::Copy { .. }) {
            return Ok(None);
        }
        let product = self.settings()?.product(product)?;
        self.prepares(&product, top, top, commit).await
    }

    async fn place(&self, settings: &Settings, new: &NewConversation) -> Result<Place> {
        let Some(product) = &new.product else {
            return match &new.place {
                None | Some(NewPlace::Empty {}) => Ok(Place::Empty),
                Some(NewPlace::Flab { seen }) => {
                    let folder = flab_folder_of(settings)?;
                    still_there("your Flab repository", &folder, seen.as_deref())?;
                    own_folder(folder, true).await
                }
                Some(_) => Err(Error::Invalid(
                    "without a `product`, a conversation works in an empty folder or in your Flab \
                     repository"
                        .to_owned(),
                )),
            };
        };
        let product = settings.product(product)?;
        let copy = NewPlace::Copy {
            repository: None,
            commit: None,
            taken: Vec::new(),
            included: None,
            seen: None,
            unprepared: false,
        };
        let (repository, commit, taken, included, seen) = match new.place.clone().unwrap_or(copy) {
            NewPlace::Empty {} => return Ok(Place::Empty),
            NewPlace::Flab { .. } => {
                let message = "your Flab repository is chosen without a `product`";
                return Err(Error::Invalid(message.to_owned()));
            }
            NewPlace::Folder { repository, seen } => {
                let (name, folder) = settings.one_repository_of(&product, repository.as_deref())?;
                still_there(name, folder, seen.as_deref())?;
                let path = folder.canonicalize().map_err(at(folder))?;
                return own_folder(path, false).await;
            }
            NewPlace::Copy {
                repository,
                commit,
                taken,
                included,
                seen,
                unprepared: _,
            } => (repository, commit, taken, included, seen),
        };
        let (name, folder) = settings.one_repository_of(&product, repository.as_deref())?;
        still_there(name, folder, seen.as_deref())?;
        let now = talk::checkout(folder).await?;
        let now_included = || now.included.iter().map(|one| one.path.as_str());
        for path in &taken {
            match now.changed.iter().find(|one| one.path == *path) {
                Some(one) if one.stays.is_none() => {}
                Some(_) => return Err(Error::Invalid(format!("{path} can't be taken along"))),
                None => return Err(Error::Conflict(format!("{path} hasn't changed any more"))),
            }
        }
        for path in included.iter().flatten() {
            if !now_included().any(|one| one == path) {
                let message = format!("{path} isn't one of the ignored files that go along");
                return Err(Error::Conflict(message));
            }
        }
        let commit = match commit {
            Some(commit) => git::resolve(&now.repository, &commit).await?,
            None => now.commit.clone(),
        };
        Ok(Place::Copy {
            commit,
            taken,
            included: included.unwrap_or_else(|| now_included().map(str::to_owned).collect()),
            repository: now.repository,
        })
    }

    /// Another message. If a turn works, it is added to it or waits for its end, as the person says.
    pub async fn write_message(
        &self,
        id: &str,
        new: NewMessage,
        by: &Asker,
    ) -> Result<Conversation> {
        may_talk(by)?;
        check_key(new.key.as_deref())?;
        along::check_message(&new.text, &new.along)?;
        let dir = self.conversation_folder(id)?;
        let pictures = self.pictures_for(&new.pictures, Some(&dir))?;
        let wanted = vec![What::Message {
            text: new.text,
            along: new.along,
            pictures: about_pictures(&pictures),
            add: new.add,
        }];
        let key = new.key.as_deref();
        let said = self.say_with(id, key, &wanted, pictures, by).await?;
        if said.into_iter().map(|said| said.what).ne(wanted) {
            return Err(used_before(id));
        }
        self.sent_pictures(&new.pictures);
        self.after_message(id).await
    }

    /// Answers something that an agent asked for.
    pub async fn reply(&self, id: &str, reply: Reply, by: &Asker) -> Result<Conversation> {
        may_talk(by)?;
        let request = reply.request;
        let all = match (reply.answer, reply.values, reply.message) {
            (Some(answer), None, None) => vec![What::Answer { request, answer }],
            (Some(answer @ Choice::No), None, Some(text)) => {
                along::check_message(&text, &[])?;
                let instead = message(text, Vec::new(), Vec::new());
                vec![What::Answer { request, answer }, instead]
            }
            (None, Some(values), None) => vec![What::Form { request, values }],
            _ => {
                let message = "give an `answer`, which is `once`, `conversation` or `no`, or the \
                               `values` of a form. Only a `no` can have a `message`";
                return Err(Error::Invalid(message.to_owned()));
            }
        };
        self.say(id, None, &all, by).await?;
        self.after(id).await
    }

    /// Ends everything that works in this turn. The messages that wait are taken back in the same
    /// step, unless it says otherwise. Returns before everything has ended.
    pub async fn stop(&self, id: &str, stop: Stop, by: &Asker) -> Result<Stopping> {
        may_talk(by)?;
        let mut tries = 0;
        let taken_back = loop {
            tries += 1;
            let (waiting, adding) = if stop.send {
                Default::default()
            } else {
                let look = talk::Watch::default().look(&self.conversation_folder(id)?)?;
                (look.waiting, look.adding)
            };
            let mut all = vec![What::Stop { turn: stop.turn }];
            // One that is on its way never goes out later, if the turn doesn't take it.
            let back = waiting.iter().chain(&adding);
            all.extend(back.map(|one| What::TakeBack {
                message: one.id.clone(),
            }));
            match self.say(id, None, &all, by).await {
                Ok(_) => break waiting,
                // One of them went out since then, or somebody took it back.
                Err(Error::Conflict(_)) if tries < 3 && all.len() > 1 => {}
                Err(error) => return Err(error),
            }
        };
        // One can have gone into the turn in the moment before. Its entry says what became of it.
        let taken_back = if taken_back.is_empty() {
            Vec::new()
        } else {
            let sent = talk::Watch::default()
                .look(&self.conversation_folder(id)?)?
                .sent;
            let back = taken_back.into_iter().filter(|one| !sent.contains(&one.id));
            back.filter_map(waiting_of).collect()
        };
        Ok(Stopping {
            conversation: self.after(id).await?,
            taken_back,
        })
    }

    /// Asks the engine to stop one agent, and those below it. Returns before it has: `stop` of the
    /// agent says how far that is.
    pub async fn stop_agent(&self, id: &str, stop: StopAgent, by: &Asker) -> Result<Conversation> {
        may_talk(by)?;
        let all = [What::StopAgent {
            agent: stop.agent.clone(),
        }];
        if let Err(error) = self.say(id, None, &all, by).await {
            // A second press while the first is under way changes nothing.
            let report = talk::inspect(&self.conversation_folder(id)?)?;
            let is_asked = report.agents.iter().any(|one| {
                let state = one.stop.as_ref().map(|stop| stop.state);
                one.id == stop.agent && state == Some(StopState::Stopping)
            });
            if !matches!(error, Error::Conflict(_)) || !is_asked {
                return Err(error);
            }
        }
        self.after(id).await
    }

    pub async fn change_conversation(
        &self,
        id: &str,
        change: ChangeConversation,
        by: &Asker,
    ) -> Result<Stopping> {
        may_talk(by)?;
        if let Some(work) = &change.works_on {
            let others = (
                &change.title,
                &change.model,
                &change.effort,
                &change.mode,
                &change.take_back,
                &change.forget,
            );
            if others != (&None, &None, &None, &None, &None, &None) {
                let message = "change `works_on` alone, and the rest with another request";
                return Err(Error::Invalid(message.to_owned()));
            }
            return Ok(Stopping {
                conversation: self.work_on(id, work.as_deref(), by)?,
                taken_back: Vec::new(),
            });
        }
        if let Some(mode) = &change.mode {
            self.may_choose_mode(id, mode, by)?;
        }
        let mut taken_back = match &change.take_back {
            Some(_) => self.waiting(id)?,
            None => Vec::new(),
        };
        taken_back.retain(|one| Some(&one.id) == change.take_back.as_ref());
        // Another model, effort or mode can be what a message needs that couldn't be sent.
        let tries_again =
            change.model.is_some() || change.effort.is_some() || change.mode.is_some();
        let is_choice = change.mode.is_some() && only_the_person(by).is_ok();
        let effort = checked_effort(change.effort.as_deref())?;
        let model = match change.model {
            Some(Some(model)) => Some(Some(checked_model(&model)?)),
            model => model,
        };
        let all = [
            change.title.map(|title| What::Title { title }),
            model.map(|model| What::Model { model }),
            effort.map(|effort| What::Effort { effort }),
            change.mode.map(|mode| What::Mode { mode }),
            change.take_back.map(|message| What::TakeBack { message }),
            change.forget.map(|answer| What::Forget { answer }),
        ];
        let all: Vec<_> = all.into_iter().flatten().collect();
        if all.is_empty() {
            let message = "give a `title`, a `model`, an `effort`, a `mode`, `take_back`, `forget` \
                 or `works_on`";
            return Err(Error::Invalid(message.to_owned()));
        }
        self.say(id, None, &all, by).await?;
        if is_choice {
            self.remember_choice(id);
        }
        let conversation = if tries_again {
            self.after(id).await?
        } else {
            // A new runner would also send what waits, and nobody asked for that.
            self.conversation(id)?
        };
        Ok(Stopping {
            conversation,
            taken_back,
        })
    }

    /// The messages that wait, with all of their cards.
    fn waiting(&self, id: &str) -> Result<Vec<Waiting>> {
        let dir = self.conversation_folder(id)?;
        let look = talk::Watch::default().look(&dir)?;
        Ok(look.waiting.into_iter().filter_map(waiting_of).collect())
    }

    /// Takes the conversation back to before a message, with its files. Returns at once: `backs`
    /// says how far it is.
    pub async fn go_back(&self, id: &str, new: GoBack, by: &Asker) -> Result<Conversation> {
        only_the_person(by)?;
        let all = [What::Back { before: new.before }];
        self.say(id, None, &all, by).await?;
        self.after(id).await
    }

    /// Undoes the latest going back.
    pub async fn undo_back(&self, id: &str, new: UndoBack, by: &Asker) -> Result<Conversation> {
        only_the_person(by)?;
        let all = [What::Undo { back: new.back }];
        self.say(id, None, &all, by).await?;
        self.after(id).await
    }

    /// Begins a second conversation with the history up to a point and its own copy of the files
    /// as they were then. The first one isn't changed. Returns once a runner works on the new one,
    /// and `aside_of` says how far it is.
    pub async fn go_aside(&self, id: &str, new: GoAside, by: &Asker) -> Result<Conversation> {
        only_the_person(by)?;
        check_key(Some(&new.key))?;
        let says = !new.text.is_empty() || !new.along.is_empty() || !new.pictures.is_empty();
        if says {
            along::check_message(&new.text, &new.along)?;
        }
        let mut wanted = serde_json::to_value(&new).expect("it is valid JSON");
        wanted["aside"] = id.into();
        let made = self.index()?.conversation_of(&new.key)?;
        if let Some(made) = made {
            return self.made_aside(&made, &wanted).await;
        }
        let source = self.conversation_folder(id)?;
        let first = talk::Conversation::load(&source)?;
        let pictures = self.pictures_for(&new.pictures, None)?;
        let look = talk::Watch::default().look(&source)?;
        let new_id = new_id()?;

        // Prepared out of sight, so that one is either complete or not there.
        let all = self.conversations_dir();
        let hidden = tempfile::Builder::new().prefix(".new-").tempdir_in(&all);
        let hidden = hidden.map_err(at(&all))?;
        let work = hidden.path().join("aside");
        fs::create_dir(&work).map_err(at(&work))?;
        let went = talk::go_aside(&source, &work, new.before.as_deref()).await?;

        let report = look.report;
        let mut engine = first.engine.clone();
        engine.model = report.chosen_model.or(report.model).or(engine.model);
        let mode = report.chosen_mode.or(report.mode.map(|mode| mode.mode));
        engine.mode = mode.or(engine.mode);
        engine.shown_mode = None;
        engine.begins = None;
        let about = talk::Conversation {
            prepare: self.preparation_aside(&first, &went.place).await?,
            id: new_id.clone(),
            at: Timestamp::now(),
            by: Some(by.clone()),
            product: first.product,
            place: went.place,
            engine,
            automation: None,
            makes: first.makes,
            asked: Some(wanted.clone()),
            from: Some(Box::new(went.from)),
        };
        let prepared = hidden.path().join("conversation");
        talk::create(&prepared, &about)?;
        let trees = prepared.join(talk::TREES);
        fs::rename(work.join(talk::TREES), &trees).map_err(at(&trees))?;
        let mut said = Vec::new();
        if says {
            let cards = about_pictures(&pictures);
            said.push(message(new.text.clone(), new.along.clone(), cards));
        }
        said.push(What::Title {
            title: report.title,
        });
        talk::say_with_pictures(&prepared, by, Some(&new.key), said, &pictures)?;
        let added = self
            .index()?
            .add_conversation(&new_id, &prepared, Some(&new.key))?;
        if added != new_id {
            return self.made_aside(&added, &wanted).await;
        }
        self.sent_pictures(&new.pictures);
        self.after(&new_id).await
    }

    /// The one that an earlier request with the same key made.
    async fn made_aside(&self, id: &str, wanted: &Value) -> Result<Conversation> {
        let dir = self.conversation_folder(id)?;
        if talk::Conversation::load(&dir)?.asked.as_ref() != Some(wanted) {
            return Err(used_before(id));
        }
        self.have_runner(id).await?;
        self.conversation(id)
    }

    /// Asks for a branch out of the private copy. It is there when `branches` says so.
    pub async fn branch(&self, id: &str, new: NewBranch, by: &Asker) -> Result<Conversation> {
        may_talk(by)?;
        let all = [What::Branch {
            name: new.name,
            tree: None,
        }];
        self.say(id, None, &all, by).await?;
        self.after(id).await
    }

    pub(crate) async fn say(
        &self,
        id: &str,
        key: Option<&str>,
        all: &[What],
        by: &Asker,
    ) -> Result<Vec<Said>> {
        self.say_with(id, key, all, Vec::new(), by).await
    }

    /// The same for messages with pictures.
    async fn say_with(
        &self,
        id: &str,
        key: Option<&str>,
        all: &[What],
        pictures: Vec<WithBytes>,
        by: &Asker,
    ) -> Result<Vec<Said>> {
        // Once more, right before the only place that writes.
        may_talk(by)?;
        let dir = self.conversation_folder(id)?;
        let (key, all, by) = (key.map(str::to_owned), all.to_vec(), by.clone());
        let said = tokio::task::spawn_blocking(move || {
            talk::say_with_pictures(&dir, &by, key.as_deref(), all, &pictures)
        });
        let said = said
            .await
            .map_err(|error| Error::Failed(error.to_string()))?;
        Ok(said?)
    }

    /// For a request that writes a message. One that only comes again wrote nothing, and a new
    /// runner would send what is held, which nobody asked to try again. A message that is new ends
    /// a hold by being written.
    pub(crate) async fn after_message(&self, id: &str) -> Result<Conversation> {
        let conversation = self.conversation(id)?;
        if conversation.summary.held.is_some() {
            return Ok(conversation);
        }
        self.after(id).await
    }

    /// Runs the commands that prepare the private copy, as the product names them now, or goes on
    /// without them. Only for a conversation that waits for one of the two.
    pub async fn prepare_copy(
        &self,
        id: &str,
        choice: ChoosePreparing,
        by: &Asker,
    ) -> Result<Chosen> {
        only_the_person(by)?;
        let run = if choice.without {
            None
        } else {
            let conversation = self.conversation(id)?;
            let place = conversation.more.map(|more| more.place);
            let (
                Some(product),
                Some(Place::Copy {
                    repository: top, ..
                }),
            ) = (conversation.summary.product, place)
            else {
                let message = "this conversation has no private copy of a product";
                return Err(Error::Invalid(message.to_owned()));
            };
            match self.preparing_of(&product, &top)? {
                Some(preparing) if !preparing.allowed => {
                    return Ok(Chosen::Asks { prepare: preparing });
                }
                // Nothing if the product names none any more.
                preparing => preparing.map(|preparing| preparing.preparation()),
            }
        };
        self.say(id, None, &[What::Prepare { run }], by).await?;
        self.after(id).await?;
        Ok(Chosen::Goes)
    }

    /// What prepares a copy of the repository at `top`, as the product names it now.
    fn preparing_of(&self, product: &str, top: &Path) -> Result<Option<Preparing>> {
        let settings = self.settings()?;
        let product = settings.product(product)?;
        for name in &product.repositories {
            let (_, folder) = settings.one_repository_of(&product, Some(name))?;
            let within = folder
                .canonicalize()
                .is_ok_and(|folder| folder.starts_with(top));
            if within {
                return Ok(self.preparing(&product, name, folder));
            }
        }
        Err(Error::Conflict(format!(
            "no repository of `{}` is in {} any more",
            product.name,
            top.display()
        )))
    }

    pub(crate) async fn after(&self, id: &str) -> Result<Conversation> {
        let begun = self.have_runner(id).await;
        begun.map_err(|error| {
            Error::Failed(format!(
                "it is written down, but nobody works on it: {error}"
            ))
        })?;
        self.conversation(id)
    }

    /// Starts a runner if there is none. Only after everything is written down: then either the
    /// runner that is there sees it, or this sees that there is none.
    async fn have_runner(&self, id: &str) -> Result<()> {
        let dir = self.conversation_folder(id)?;
        // Whoever removes something starts its own.
        if talk::has_runner(&dir)? || self.conversation(id)?.summary.closing.is_some() {
            return Ok(());
        }
        let settings = self.settings()?;
        let idle = match settings.idle_minutes {
            Some(minutes) => (minutes * 60.0).to_string(),
            None => "never".to_owned(),
        };
        let mut args = vec!["talk", "--idle", &idle];
        if !settings.lists_tasks() {
            args.push("--no-task-lists");
        }
        // If another one is faster, this one leaves it alone and ends.
        runner::launch(&self.shared.runner, &dir, &args, "").await
    }
}

/// The Flab repository as a full path without links, if it is there.
pub(crate) fn flab_folder_of(settings: &Settings) -> Result<PathBuf> {
    let folder = settings.flab_folder().ok_or_else(|| {
        let message = "Flab doesn't know your Flab repository yet. Choose one on Flab's page, or \
                       write `flab_repository` into settings.json";
        Error::Conflict(message.to_owned())
    })?;
    match folder.canonicalize() {
        Ok(path) if path.is_dir() => Ok(path),
        _ => Err(Error::Conflict(format!(
            "your Flab repository isn't there: there is no folder {}",
            folder.display()
        ))),
    }
}

/// Refuses if the person saw another folder than the one that the settings name.
fn still_there(what: &str, folder: &Path, seen: Option<&Path>) -> Result<()> {
    match seen {
        Some(seen) if seen != folder => Err(Error::Conflict(format!(
            "the folder of {what} isn't {} any more. It is {} now, so nothing began",
            seen.display(),
            folder.display()
        ))),
        _ => Ok(()),
    }
}

/// A folder of the person's own, in which an engine works.
async fn own_folder(path: PathBuf, flab: bool) -> Result<Place> {
    // It doesn't have to be a repository.
    let checkout = talk::checkout(&path).await.ok();
    let (commit, changed) = checkout.map(|one| (one.commit, one.changed)).unzip();
    let changed = changed.unwrap_or_default().into_iter();
    let (top, git) = talk::repository_of(&path).await.unzip();
    Ok(Place::Folder {
        path,
        commit,
        changed: changed.map(|one| one.path).collect(),
        top,
        git,
        flab,
    })
}

fn waiting_of(said: Said) -> Option<Waiting> {
    match said.what {
        What::Message {
            text,
            along,
            pictures,
            add,
        } => Some(Waiting {
            id: said.id,
            at: said.at,
            by: said.by,
            text,
            along,
            pictures,
            add,
            why: None,
        }),
        _ => None,
    }
}

fn named(Card { about, title, .. }: Card) -> Named {
    Named { about, title }
}

fn message(text: String, along: Vec<Card>, pictures: Vec<Picture>) -> What {
    What::Message {
        text,
        along,
        pictures,
        add: false,
    }
}

/// The choices of a request. Files are the same ones in any order. What the field said about a mode
/// that nobody chose isn't one: the page can have learned it between two tries.
fn asked(new: &NewConversation) -> Value {
    let sorted = |paths: &[String]| paths.iter().cloned().collect::<BTreeSet<_>>();
    let place = new.place.as_ref().map(|place| match place {
        NewPlace::Copy {
            repository,
            commit,
            taken,
            included,
            seen,
            unprepared,
        } => {
            let mut copy = json!({
                "type": "copy",
                "repository": repository,
                "commit": commit,
                "taken": sorted(taken),
                "included": included.as_deref().map(sorted),
                "seen": seen,
            });
            // Only if it is so, to keep what was asked before this choice the same.
            if *unprepared {
                copy["unprepared"] = true.into();
            }
            copy
        }
        NewPlace::Folder { repository, seen } => {
            json!({"type": "folder", "repository": repository, "seen": seen})
        }
        NewPlace::Flab { seen } => json!({"type": "flab", "seen": seen}),
        NewPlace::Empty {} => json!({"type": "empty"}),
    });
    let mut asked = json!({
        "place": place,
        "engine": new.engine,
        "model": new.model,
        "mode": new.mode,
        "workspace": new.workspace,
    });
    // Conversations from before there was a choice don't say it.
    if let Some(effort) = &new.effort {
        asked["effort"] = effort.as_str().into();
    }
    asked
}

fn checked_effort(effort: Option<&str>) -> Result<Option<String>> {
    match effort {
        Some(effort) if !is_model(effort) => Err(Error::Invalid(
            "an `effort` is the engine's name for a level, on one line".to_owned(),
        )),
        effort => Ok(effort.map(str::to_owned)),
    }
}

fn used_before(id: &str) -> Error {
    Error::UsedBefore {
        conversation: id.to_owned(),
    }
}

fn check_key(key: Option<&str>) -> Result<()> {
    match key {
        Some(key) if key.is_empty() || key.len() > LONGEST_KEY => Err(Error::Invalid(format!(
            "a `key` has 1 to {LONGEST_KEY} characters"
        ))),
        _ => Ok(()),
    }
}

fn limit_of(wanted: Option<usize>) -> usize {
    wanted.unwrap_or(PAGE).clamp(1, LARGEST_PAGE)
}

pub fn state_name(state: State) -> &'static str {
    match state {
        State::Asking => "asking",
        State::Working => "working",
        State::Ready => "ready",
        State::Interrupted => "interrupted",
    }
}

/// What the index keeps about a conversation. `look` says what the runner's side knows.
pub(crate) fn read(
    look: flab_runner::Result<Look>,
    dir: &Path,
    id: &str,
) -> (Conversation, Option<String>) {
    let look = match look {
        Ok(look) => look,
        Err(error) => {
            let summary = ConversationSummary {
                repository: Vec::new(),
                reference: Ref::conversation(id),
                title: "Unreadable conversation".to_owned(),
                state: None,
                product: None,
                aside_of: None,
                folder: None,
                engine: None,
                model: None,
                mode: None,
                harness: None,
                opened: None,
                started: None,
                started_by: None,
                automation: None,
                changed: None,
                since: None,
                wanted: None,
                came: None,
                beginning: None,
                failed: None,
                limit: None,
                held: None,
                mark: 0,
                answered: None,
                files: 0,
                turns: 0,
                replies: 0,
                runner: false,
                usage: Usage::default(),
                copy: false,
                closing: None,
                size: None,
                works_on: Vec::new(),
                work: None,
                makes: None,
                tools: Vec::new(),
                workspace: None,
                problems: vec![error.to_string()],
            };
            let more = None;
            return (Conversation { summary, more }, None);
        }
    };
    let Look {
        about,
        key,
        mut waiting,
        mut why_they_wait,
        adding,
        sent: _,
        report,
        beginning,
        // Only a notification needs it, and asks for it then.
        named: _,
    } = look;
    waiting.extend(adding);
    waiting.sort_by_key(|said| said.at);
    let waiting = waiting
        .into_iter()
        .filter_map(waiting_of)
        .map(|one| Waiting {
            why: why_they_wait.remove(&one.id),
            add: one.add,
            id: one.id,
            at: one.at,
            by: one.by,
            text: one.text,
            along: one.along.into_iter().map(named).collect(),
            pictures: one.pictures,
        });
    let folder = match &report.place {
        Place::Folder { path, .. } => Some(path.clone()),
        _ => None,
    };
    let open: Vec<_> = report
        .open
        .iter()
        .map(|one| (one.agent.as_str(), &one.request))
        .collect();
    let works = matches!(report.state, talk::State::Working | talk::State::Asking);
    let over = report.closing.map(|closing| match closing {
        Closing::RemoveCopy => "Its copy was removed, so this conversation can't go on",
        Closing::Delete => "This conversation is being deleted",
    });
    let agents = map::of_conversation(id, report.agents, &open, works, report.last, over);
    let summary = ConversationSummary {
        repository: Vec::new(),
        // The name of the folder counts, and not what is in it.
        reference: Ref::conversation(id),
        title: report.title,
        state: Some(report.state),
        product: about.product,
        aside_of: report.aside_of.clone(),
        folder,
        engine: Some(about.engine.name),
        model: report.model.or(about.engine.model),
        mode: report.mode,
        harness: report.harness,
        opened: report.opened,
        started: Some(about.at),
        started_by: about.by,
        automation: about.automation,
        changed: Some(report.last),
        since: Some(report.since),
        wanted: report.wanted,
        came: report.came,
        beginning,
        failed: report.failed,
        limit: report.limit,
        held: report.held,
        mark: report.mark,
        answered: report.answered,
        files: report.files,
        turns: report.turn,
        replies: report.replies,
        runner: report.runner,
        usage: report.usage,
        copy: matches!(report.place, Place::Copy { .. })
            && report.closing != Some(Closing::RemoveCopy),
        closing: report.closing,
        size: None,
        works_on: report.on,
        work: works_on::read(dir).map(|work| Ref::work(&work)),
        makes: about.makes,
        tools: tools::shown_in(dir),
        workspace: tools::draft_summary(dir),
        problems: Vec::new(),
    };
    let more = Details {
        reason: report.reason,
        turn: report.turn,
        chosen_model: report.chosen_model,
        effort: report.effort,
        chosen_effort: report.chosen_effort,
        chosen_mode: report.chosen_mode,
        shown_mode: report.shown_mode,
        waiting: waiting.collect(),
        open: report.open,
        allowed: report.allowed,
        place: report.place,
        base: report.base,
        unprepared: report.unprepared,
        branches: report.branches,
        unsure: report.unsure,
        unread: report.unread,
        agents,
        sessions: if report.started.is_empty() {
            Vec::new()
        } else {
            report.sessions
        },
        started_elsewhere: report.started,
        lost: report.lost,
        runs_on: report.runs_on,
        unasked: report.unasked,
        commands: report.commands,
        command_descriptions: report.command_descriptions,
        tasks: report.tasks,
        backs: report.backs,
        limits: report.limits.into_iter().map(str::to_owned).collect(),
        elsewhere: flab_runner::talk::elsewhere(dir),
        copy_removed: removal::copy_removed_so_far(dir),
        kept_diff: removal::kept_diff(dir, id),
    };
    let more = Some(more);
    (Conversation { summary, more }, key)
}

/// Looks at conversations again without reading all of them again.
#[derive(Default)]
pub(crate) struct Watches(BTreeMap<String, talk::Watch>);

/// More than these don't work at the same time.
const MOST_WATCHES: usize = 20;

impl Watches {
    pub fn look(&mut self, dir: &Path, id: &str) -> flab_runner::Result<Look> {
        if self.0.len() >= MOST_WATCHES && !self.0.contains_key(id) {
            self.0.clear();
        }
        self.0.entry(id.to_owned()).or_default().look(dir)
    }

    pub fn forget(&mut self, id: &str) {
        self.0.remove(id);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_person_on_the_page_goes_back_or_aside() {
        use flab_runner::asker::{Asker, Through, Who};
        assert!(super::only_the_person(&Asker::page(None)).is_ok());
        for through in [Some(Through::Api), Some(Through::Command), None] {
            let who = Who::Person;
            let other = Asker { who, through };
            assert!(super::only_the_person(&other).is_err(), "{other:?}");
        }
    }

    use std::os::unix::fs::DirBuilderExt as _;

    use flab_runner::harness::StartKind;

    use super::*;

    #[tokio::test]
    async fn each_harness_that_finds_something_has_its_own_entry() {
        let third = || InRepository {
            kind: "third",
            name: "Third".to_owned(),
            files: RepositoryFiles {
                names: &["third.json"],
                in_folder: |_| {
                    vec![Starts {
                        file: "third.json".to_owned(),
                        kind: StartKind::Unknown,
                        name: String::new(),
                        runs: None,
                    }]
                },
                in_file: |_, _| Vec::new(),
            },
        };
        let looked = || {
            let mut all = harness::repositories();
            all.push(third());
            all
        };
        let dir = tempfile::tempdir().unwrap();
        let kinds = |all: &[RepositoryStarts]| all.iter().map(|one| one.kind).collect::<Vec<_>>();

        let starts = repository_starts(looked(), dir.path(), None).await;
        assert_eq!(kinds(&starts), ["third"]);

        fs::write(
            dir.path().join(".mcp.json"),
            r#"{"mcpServers": {"db": {}}}"#,
        )
        .unwrap();
        let starts = repository_starts(looked(), dir.path(), None).await;
        assert_eq!(kinds(&starts), ["claude", "third"]);
        assert_eq!(starts[1].name, "Third");
        assert_eq!(starts[1].starts[0].file, "third.json");
        assert_eq!(starts[0].starts[0].file, ".mcp.json");
    }

    #[test]
    fn a_new_conversation_begins_with_what_the_person_chose_last() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
        let settings = |more: Value| {
            let engines = json!({"opencode": ["true"], "mine": ["true"], "gone": ["no-such-one"]});
            let mut all = json!({"engines": engines});
            for (name, value) in more.as_object().unwrap() {
                all[name] = value.clone();
            }
            fs::write(data.join("settings.json"), all.to_string()).unwrap();
        };
        settings(json!({}));
        let core = Core::open(&data, vec!["true".into()]).unwrap();
        let mut second = 0;
        let mut began = |by: Asker, engine: &str, model: Option<&str>, effort: Option<&str>| {
            second += 1;
            let id = format!("c{second}");
            let about = talk::Conversation {
                from: None,
                prepare: None,
                id: id.clone(),
                at: Timestamp::from_second(second).unwrap(),
                by: Some(by),
                product: None,
                place: Place::Empty,
                engine: talk::Engine {
                    name: engine.to_owned(),
                    command: vec!["true".to_owned()],
                    model: model.map(str::to_owned),
                    effort: effort.map(str::to_owned),
                    mode: Some("free".to_owned()),
                    shown_mode: None,
                    begins: None,
                },
                automation: None,
                makes: None,
                asked: None,
            };
            let dir = core.conversations_dir().join(&id);
            talk::create(&dir, &about).unwrap();
            dir
        };
        let begins = || {
            let all = core.engines().unwrap();
            (all.default, all.model, all.effort)
        };
        let of = |engine: &str, model: Option<&str>, effort: Option<&str>| {
            let own = |it: Option<&str>| it.map(str::to_owned);
            (engine.to_owned(), own(model), own(effort))
        };
        let person = || Asker::page(None);

        let nothing = begins();
        assert_eq!((nothing.1, nothing.2), (None, None));
        began(person(), "mine", None, None);
        assert_eq!(begins(), of("mine", None, None));
        let chosen = began(person(), "mine", Some("large"), Some("high"));
        assert_eq!(begins(), of("mine", Some("large"), Some("high")));
        // What others began, and what can't begin now, isn't what the person chose last.
        began(Asker::conversation("c1"), "opencode", Some("small"), None);
        began(
            Asker::page(Some("a-tool".to_owned())),
            "opencode",
            None,
            None,
        );
        began(person(), "gone", None, None);
        assert_eq!(begins(), of("mine", Some("large"), Some("high")));
        // Chosen later, in the same conversation. Another model takes the level back.
        let model = What::Model {
            model: Some("small".to_owned()),
        };
        talk::say(&chosen, &person(), None, vec![model]).unwrap();
        assert_eq!(begins(), of("mine", Some("small"), None));

        // What the settings say goes first.
        settings(json!({"models": {"mine": "usual"}}));
        assert_eq!(begins(), of("mine", None, None));
        settings(json!({"conversation": {"engine": "opencode"}}));
        assert_eq!(begins(), of("opencode", None, None));
        settings(json!({"conversation": {"engine": "mine"}}));
        assert_eq!(begins(), of("mine", Some("small"), None));
    }

    #[test]
    fn a_new_conversation_begins_in_the_mode_that_the_person_chose_last_for_its_engine() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
        let engines = json!({"engines": {"one": ["true"], "two": ["true"]}});
        fs::write(data.join("settings.json"), engines.to_string()).unwrap();
        let core = Core::open(&data, vec!["true".into()]).unwrap();
        let person = || Asker::page(None);
        let mut second = 0;
        // As the core writes it, and then changed.
        let mut began = |engine: &str, mode: Option<&str>, change: fn(&mut talk::Conversation)| {
            second += 1;
            let id = format!("c{second}");
            let mut about = talk::Conversation {
                from: None,
                prepare: None,
                id: id.clone(),
                at: Timestamp::from_second(second).unwrap(),
                by: Some(person()),
                product: None,
                place: Place::Empty,
                engine: talk::Engine {
                    name: engine.to_owned(),
                    command: vec!["true".to_owned()],
                    model: None,
                    effort: None,
                    mode: mode.map(str::to_owned),
                    shown_mode: None,
                    begins: core.first_mode(engine, &person()).unwrap(),
                },
                automation: None,
                makes: None,
                asked: None,
            };
            change(&mut about);
            let dir = core.conversations_dir().join(&id);
            talk::create(&dir, &about).unwrap();
            dir
        };
        let last = |engine: &str| {
            let first = core.first_mode(engine, &person()).unwrap();
            let chosen = core.engines().unwrap().about[engine].chosen_mode.clone();
            // The page says what the conversation then gets.
            match first.expect("the person begins it") {
                BeginsIn::Last { mode } => assert_eq!(chosen, Some(mode)),
                BeginsIn::Usual {} => assert_eq!(chosen, None),
                BeginsIn::Own {} => panic!("nothing is lost"),
            }
            chosen
        };
        let choose = |dir: &Path, mode: &str, by: &Asker| {
            let mode = mode.to_owned();
            talk::say(dir, by, None, vec![What::Mode { mode }]).unwrap();
        };
        let some = |mode: &str| Some(mode.to_owned());

        assert_eq!(last("one"), None);
        began("one", None, |_| {});
        assert_eq!(last("one"), None);
        let first = began("one", Some("ask"), |_| {});
        assert_eq!(last("one"), some("ask"));
        assert_eq!(last("two"), None, "another engine has other modes");
        // One that begins with it hands it on.
        let second = began("one", None, |_| {});
        fs::remove_dir_all(first).unwrap();
        assert_eq!(last("one"), some("ask"));
        choose(&second, "free", &person());
        assert_eq!(last("one"), some("free"));
        // What is chosen last counts, also in a conversation that isn't the newest.
        let newer = began("one", None, |_| {});
        choose(&newer, "free", &person());
        began("one", None, |_| {});
        choose(&second, "ask", &person());
        assert_eq!(last("one"), some("ask"));
        began("one", None, |_| {});
        assert_eq!(last("one"), some("ask"));
        choose(&newer, "free", &person());
        assert_eq!(last("one"), some("free"));
        // A plan is one step of a task.
        choose(&second, "plan", &person());
        assert_eq!(last("one"), some("free"));
        began("one", Some("plan"), |_| {});
        assert_eq!(last("one"), some("free"));

        // What nobody chose in Flab's field.
        for by in [
            Asker::command(),
            Asker::api(),
            Asker::conversation("c1"),
            Asker::page(Some("a-tool".to_owned())),
        ] {
            choose(&second, "odd", &by);
            assert_eq!(last("one"), some("free"), "{by:?}");
            let none = core.first_mode("one", &by).unwrap();
            assert!(none.is_none(), "{by:?}");
        }
        began("one", Some("odd"), |about| {
            about.by = Some(Asker::page(Some("a-tool".to_owned())));
        });
        began("one", Some("odd"), |about| {
            about.by = Some(Asker::command());
        });
        began("one", Some("odd"), |about| {
            about.automation = Some(talk::Automation {
                name: "eod".to_owned(),
                set_by: Some(Asker::page(None)),
                set_at: Timestamp::UNIX_EPOCH,
            });
        });
        assert_eq!(last("one"), some("free"));
        // One that went on aside has the mode of the other one, which nobody chose for it.
        began("one", Some("odd"), |about| {
            about.from = Some(Box::new(talk::Aside {
                conversation: "c1".to_owned(),
                before: None,
                turns: 0,
                tree: String::new(),
                left: Vec::new(),
                history: None,
                harness: None,
            }));
        });
        assert_eq!(last("one"), some("free"));

        // One of an earlier version says nothing of what was chosen before.
        began("one", None, |about| about.engine.begins = None);
        assert_eq!(last("one"), some("free"));

        // What makes a tool is one of theirs.
        let making = began("one", None, |about| {
            about.makes = Some(Makes::default());
        });
        choose(&making, "edits", &person());
        assert_eq!(last("one"), some("edits"));
    }

    /// The conversation is there, and its message waits. It must not begin where nobody wants it now.
    #[tokio::test]
    async fn another_place_starts_nothing_where_an_earlier_request_found_no_runner() {
        let dir = tempfile::tempdir().unwrap();
        let (data, shop) = (dir.path().join("data"), dir.path().join("shop"));
        let product = dir.path().join("flab/products/shop");
        for folder in [&shop, &product] {
            fs::create_dir_all(folder).unwrap();
        }
        let about = "name: shop\nrepositories: [example.com/shop]\n";
        fs::write(product.join("product.yaml"), about).unwrap();
        fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
        let settings = json!({
            "flab_repository": dir.path().join("flab"),
            "repositories": {"example.com/shop": shop},
            "engines": {"opencode": ["true"]},
        });
        fs::write(data.join("settings.json"), settings.to_string()).unwrap();
        // Counts its starts, and fails until `works` is there.
        let script = format!(
            "cd '{}'; echo x >> starts; test -e works",
            dir.path().display()
        );
        let runner = ["sh", "-c", &script].map(Into::into).to_vec();
        let core = Core::open(&data, runner).unwrap();
        let starts = || fs::read_to_string(dir.path().join("starts")).unwrap();

        let ask = |place: NewPlace| {
            let new = NewConversation {
                text: "Go".to_owned(),
                product: Some("shop".to_owned()),
                place: Some(place),
                key: Some("once".to_owned()),
                ..NewConversation::default()
            };
            let core = &core;
            async move { core.talk(new, &Asker::page(None)).await }
        };
        let folder = || NewPlace::Folder {
            repository: None,
            seen: None,
        };
        let failed = ask(folder()).await.unwrap_err();
        assert!(matches!(failed, Error::Failed(_)), "{failed}");
        assert_eq!(starts(), "x\n");
        let list = core
            .list_conversations(&ConversationFilter::default())
            .unwrap();
        let [there] = list.conversations.as_slice() else {
            panic!("{list:?}")
        };

        fs::write(dir.path().join("works"), "").unwrap();
        match ask(NewPlace::Empty {}).await {
            Err(Error::UsedBefore { conversation }) => assert_eq!(conversation, there.reference.id),
            other => panic!("{other:?}"),
        }
        assert_eq!(starts(), "x\n");

        let same = ask(folder()).await.unwrap();
        assert_eq!(same.summary.reference.id, there.reference.id);
        assert_eq!(starts(), "x\nx\n");
    }

    /// Said before anything is looked up, as for "Stop".
    #[tokio::test]
    async fn only_a_person_stops_one_agent() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
        let core = Core::open(&data, vec!["true".into()]).unwrap();
        let tool = Asker::page(Some("board".to_owned()));
        for by in [tool, Asker::conversation("c1")] {
            let stop = StopAgent {
                agent: "a".to_owned(),
            };
            let refused = core.stop_agent("c1", stop, &by).await.unwrap_err();
            assert!(matches!(refused, Error::NotAllowed(_)), "{refused}");
        }
    }

    #[tokio::test]
    async fn who_asks_about_an_engine_while_it_is_asked_gets_the_same_answer() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("opencode");
        let starts = folder.path().join("starts");
        let script = "#!/bin/sh\necho x >> \"$(dirname \"$0\")/starts\"\necho 'opencode v2.6.6'\n";
        // A process of its own writes it: one that this process holds open for writing can't be
        // started.
        let written = std::process::Command::new("sh")
            .args(["-c", "printf %s \"$1\" > \"$0\" && chmod +x \"$0\""])
            .arg(&program)
            .arg(script)
            .status()
            .unwrap();
        assert!(written.success());
        // Closed to others, as Flab makes it: an open one is refused.
        let data = folder.path().join("data");
        fs::DirBuilder::new().mode(0o700).create(&data).unwrap();
        let settings = serde_json::json!({"engines": {"mine": [program, "acp"]}});
        fs::write(data.join("settings.json"), settings.to_string()).unwrap();
        let core = Core::open(&data, vec!["true".into()]).unwrap();

        let ask = || async { core.engine_check("mine").await.unwrap().unwrap() };
        let (first, second) = tokio::join!(ask(), ask());
        assert_eq!(first.version.as_deref(), Some("2.6.6"));
        assert_eq!(second.version, first.version);
        assert_eq!(fs::read_to_string(&starts).unwrap(), "x\n");
        // The answer isn't kept for who asks later.
        ask().await;
        assert_eq!(fs::read_to_string(&starts).unwrap(), "x\nx\n");
    }
}
