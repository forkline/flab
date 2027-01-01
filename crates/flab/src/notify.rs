//! Shows on this computer's desktop that a conversation waits, and opens it when somebody presses
//! that. See `docs/decisions/0061-a-conversation.md#when-it-tells-you` and
//! `docs/decisions/0108-the-desktop-app.md#a-notification-besides-the-window`.
//!
//! What is told and in which words is decided in [`flab_core::telling`]. Here is only how it gets to
//! the service of the desktop, `org.freedesktop.Notifications`, and how a press comes back. Every
//! call has a time limit, and nothing else of Flab waits for this.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use flab_core::Core;
use flab_core::desktop::has_desktop;
use flab_core::telling::{Action, Kind, Telling};
use flab_local::app::ConversationId;
use futures_util::StreamExt;
use jiff::Timestamp;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;
use tokio::time::{sleep, timeout};
use zbus::connection::Builder;
use zbus::message::Type;
use zbus::{Connection, MatchRule, Message, MessageStream, Variant};

use crate::open;
use crate::window::{self, Shown};

const SERVICE: &str = "org.freedesktop.Notifications";
const SERVICE_PATH: &str = "/org/freedesktop/Notifications";
/// For each call, and for all of connecting.
const TO_ANSWER: Duration = Duration::from_secs(5);
/// Until Flab tries again, where it couldn't show anything.
const AGAIN: Duration = Duration::from_secs(60);
/// Between two looks at the conversations.
const PACE: Duration = Duration::from_secs(2);
/// What a press on all of a notification is called.
const PRESS: &str = "default";

/// Tells the person until `ended` says something or is dropped, and takes its notifications away
/// then.
pub async fn run(core: Core, port: u16, mut ended: oneshot::Receiver<()>) {
    if !has_desktop() {
        return;
    }
    let mut telling = Telling::new(Timestamp::now());
    loop {
        let desktop = tokio::select! {
            _ = &mut ended => return,
            desktop = timeout(TO_ANSWER, Desktop::reach()) => desktop,
        };
        if let Ok(Ok(mut desktop)) = desktop {
            core.can_notify(true);
            tokio::select! {
                _ = &mut ended => return desktop.close_all().await,
                // What it couldn't show isn't told once more.
                _ = desktop.keep_telling(&core, port, &mut telling) => {}
            }
            core.can_notify(false);
        }
        tokio::select! {
            _ = &mut ended => return,
            () = sleep(AGAIN) => {}
        }
    }
}

struct Desktop {
    bus: Connection,
    signals: MessageStream,
    service: Service,
    /// The number that the service gave the notification of each conversation.
    shown: HashMap<String, u32>,
    /// What the desktop allows whoever opens something for the press that comes next.
    token: Option<(u32, String)>,
}

/// The program that shows notifications now.
struct Service {
    /// Its own name on the bus, which no other program can take.
    name: String,
    /// What it says it can do.
    can: Vec<String>,
}

impl Service {
    /// The bus starts it if it knows how.
    async fn find(bus: &Connection) -> zbus::Result<Self> {
        let answer = call(bus, SERVICE, "GetCapabilities", &()).await?;
        let name = answer.header().sender().map(ToString::to_string);
        Ok(Self {
            name: name.unwrap_or_default(),
            can: answer.body().deserialize()?,
        })
    }

    fn can(&self, what: &str) -> bool {
        self.can.iter().any(|can| can == what)
    }
}

impl Desktop {
    async fn reach() -> zbus::Result<Self> {
        let bus = Builder::session().method_timeout(TO_ANSWER).build().await?;
        // The bus sends only what comes from whoever has that name.
        let signals = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(SERVICE)
            .interface(SERVICE)
            .build()?;
        Ok(Self {
            signals: MessageStream::for_match_rule(signals, &bus, None).await?,
            service: Service::find(&bus).await?,
            bus,
            shown: HashMap::new(),
            token: None,
        })
    }

    /// Goes on until something can't be shown.
    async fn keep_telling(
        &mut self,
        core: &Core,
        port: u16,
        telling: &mut Telling,
    ) -> zbus::Result<()> {
        loop {
            let read = {
                let core = core.clone();
                let read = move || (core.wants_to_be_told(), core.standings(), core.looking());
                spawn_blocking(read).await
            };
            match read {
                Ok((Ok(true), Ok(all), looking)) => {
                    for action in telling.step(&all, &looking, Instant::now()) {
                        self.act(core, action).await?;
                    }
                }
                Ok((Ok(false), ..)) => {
                    *telling = Telling::new(Timestamp::now());
                    self.close_all().await;
                }
                // What can't be read is as it was.
                _ => {}
            }
            self.heed(core, port).await?;
        }
    }

    async fn act(&mut self, core: &Core, action: Action) -> zbus::Result<()> {
        match action {
            Action::Tell { id, kind } => self.show(core, id, kind, false).await,
            Action::Change { id, kind } if self.shown.contains_key(&id) => {
                self.show(core, id, kind, true).await
            }
            // The person closed it.
            Action::Change { .. } => Ok(()),
            Action::Close(id) => {
                if let Some(number) = self.shown.remove(&id) {
                    self.close(number).await;
                }
                Ok(())
            }
        }
    }

    async fn show(
        &mut self,
        core: &Core,
        id: String,
        kind: Kind,
        is_quiet: bool,
    ) -> zbus::Result<()> {
        let words = {
            let (core, id) = (core.clone(), id.clone());
            spawn_blocking(move || core.words(&id, kind)).await
        };
        // Such as one that was deleted just now.
        let Ok(Ok(words)) = words else {
            return Ok(());
        };
        let service = Service::find(&self.bus).await?;
        if service.name != self.service.name {
            // A new one doesn't know these numbers.
            self.shown.clear();
        }
        self.service = service;
        let words = match self.service.can("body-markup") {
            true => words.escaped(),
            false => words,
        };
        let presses = match self.service.can("actions") {
            true => vec![PRESS, "Open"],
            false => Vec::new(),
        };
        let mut hints = HashMap::from([("desktop-entry", Variant::from("flab-app"))]);
        if is_quiet {
            hints.insert("suppress-sound", Variant::from(true));
        }
        let notification = (
            "Flab",
            self.shown.get(&id).copied().unwrap_or(0),
            "flab",
            words.title.as_str(),
            words.body.as_str(),
            presses,
            hints,
            // It stays as long as the desktop has it set.
            -1_i32,
        );
        let shown = call(&self.bus, &self.service.name, "Notify", &notification).await?;
        self.shown.insert(id, shown.body().deserialize()?);
        Ok(())
    }

    /// One that is gone already is refused, which is fine.
    async fn close(&self, number: u32) {
        let _ = call(&self.bus, &self.service.name, "CloseNotification", &number).await;
    }

    async fn close_all(&mut self) {
        for (_, number) in std::mem::take(&mut self.shown) {
            self.close(number).await;
        }
    }

    /// Does what the service says, until it is time to look at the conversations again.
    async fn heed(&mut self, core: &Core, port: u16) -> zbus::Result<()> {
        let until = tokio::time::Instant::now() + PACE;
        loop {
            tokio::select! {
                biased;
                () = tokio::time::sleep_until(until) => return Ok(()),
                said = self.signals.next() => {
                    let gone = || zbus::Error::Failure("the message bus is gone".to_owned());
                    self.hear(&said.ok_or_else(gone)??, core, port).await;
                }
            }
        }
    }

    async fn hear(&mut self, said: &Message, core: &Core, port: u16) {
        let header = said.header();
        // Any program of the bus can send this to Flab itself.
        if header.sender().map(|from| from.as_str()) != Some(self.service.name.as_str()) {
            return;
        }
        let body = said.body();
        match header.member().map(|member| member.as_str()) {
            Some("ActivationToken") => self.token = body.deserialize().ok(),
            Some("NotificationClosed") => {
                if let Ok((number, _why)) = body.deserialize::<(u32, u32)>() {
                    self.take(number);
                }
            }
            Some("ActionInvoked") => {
                // Any other number isn't one of Flab's, or was pressed already.
                if let Ok((number, PRESS)) = body.deserialize::<(u32, &str)>()
                    && let Some(id) = self.take(number)
                {
                    let token = self.token.take().filter(|(of, _)| *of == number);
                    open_flab(core.clone(), port, id, token.map(|(_, token)| token));
                    self.close(number).await;
                }
            }
            _ => {}
        }
    }

    /// Forgets the notification of this number, and says which conversation it was about.
    fn take(&mut self, number: u32) -> Option<String> {
        let of = self.shown.iter().find(|(_, shown)| **shown == number);
        let id = of.map(|(id, _)| id.clone())?;
        self.shown.remove(&id);
        Some(id)
    }
}

async fn call<B: serde::Serialize + zbus::DynamicType>(
    bus: &Connection,
    name: &str,
    method: &str,
    body: &B,
) -> zbus::Result<Message> {
    bus.call_method(Some(name), SERVICE_PATH, Some(SERVICE), method, body)
        .await
}

/// Opens Flab as `flab` does, at this conversation.
fn open_flab(core: Core, port: u16, id: String, token: Option<String>) {
    // Not with tokio, which would wait for this when the program ends.
    thread::spawn(move || {
        if let Err(error) = open_here(&core, port, id, token) {
            eprintln!("flab: a press on a notification opened nothing: {error:#}");
        }
    });
}

fn open_here(core: &Core, port: u16, id: String, token: Option<String>) -> anyhow::Result<()> {
    let id = ConversationId::try_from(id).map_err(anyhow::Error::msg)?;
    let place = id.place();
    if let Shown::Not(_) = window::show_conversation(core, port, id, token)? {
        open::browser(core.data(), &core.new_link(port)?.at(&place))?.wait()?;
    }
    Ok(())
}
