//! Shows on this computer's desktop that a conversation waits, and opens it when somebody presses
//! that. See `docs/decisions/0061-a-conversation.md#when-it-tells-you` and
//! `docs/decisions/0108-the-desktop-app.md#a-notification-besides-the-window`.
//!
//! What is told and in which words is decided in [`flab_core::telling`]. Here is only how it gets to
//! the service of the desktop, `org.freedesktop.Notifications`, and how a press comes back. Every
//! call has a time limit, and nothing else of Flab waits for this.

use std::collections::HashMap;
use std::env;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use flab_core::Core;
use flab_core::desktop::has_desktop;
use flab_core::telling::{Action, Kind, Telling};
use flab_local::app::place_of_conversation;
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
/// Until Flab tries again, where there is no message bus or no service to show anything.
const AGAIN: Duration = Duration::from_secs(60);
/// Between two looks at the conversations.
const PACE: Duration = Duration::from_secs(2);
/// What a press on all of a notification is called.
const PRESS: &str = "default";

/// Tells the person until `ended` says something or is dropped, and takes its notifications away
/// then.
pub async fn run(core: Core, port: u16, mut ended: oneshot::Receiver<()>) {
    // Only on a message bus that is named. Without a name the library looks for the person's own,
    // also where whoever started Flab took everything of the desktop away.
    if !has_desktop() || env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        return;
    }
    let mut telling = Telling::new(Timestamp::now());
    loop {
        let desktop = tokio::select! {
            _ = &mut ended => return,
            desktop = timeout(TO_ANSWER, Desktop::reach()) => desktop,
        };
        if let Ok(Ok(mut desktop)) = desktop {
            tokio::select! {
                _ = &mut ended => return desktop.close_all().await,
                () = desktop.keep_telling(&core, port, &mut telling) => {}
            }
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
    /// The program that shows notifications now, by its own name on the bus, which no other program
    /// can take.
    service: String,
    /// The number that the service gave the notification of each conversation.
    shown: HashMap<String, u32>,
    /// What the desktop allows whoever opens something for the press that comes next.
    token: Option<(u32, String)>,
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
            service: ask(&bus).await?.0,
            bus,
            shown: HashMap::new(),
            token: None,
        })
    }

    /// Goes on as long as the connection to the message bus is there. A call that fails, or is
    /// answered too late, loses only what it was for: the notifications that stand can still be
    /// pressed and closed.
    async fn keep_telling(&mut self, core: &Core, port: u16, telling: &mut Telling) {
        loop {
            let read = {
                let core = core.clone();
                let read = move || (core.wants_to_be_told(), core.standings(), core.looking());
                spawn_blocking(read).await
            };
            match read {
                Ok((Ok(true), Ok(all), looking)) => {
                    for action in telling.step(&all, &looking, Instant::now()) {
                        match action {
                            // What it couldn't show isn't told once more.
                            Action::Tell { id, kind } => drop(self.show(core, id, kind).await),
                            Action::Close(id) => self.close(&id).await,
                        }
                    }
                }
                Ok((Ok(false), ..)) => {
                    *telling = Telling::new(Timestamp::now());
                    self.close_all().await;
                }
                // What can't be read is as it was.
                _ => {}
            }
            let next = sleep(PACE);
            tokio::pin!(next);
            loop {
                tokio::select! {
                    biased;
                    () = &mut next => break,
                    // It ends, or says an error and then ends, once the connection is gone.
                    said = self.signals.next() => match said {
                        Some(Ok(said)) => self.hear(&said, core, port).await,
                        _ => return,
                    },
                }
            }
        }
    }

    async fn show(&mut self, core: &Core, id: String, kind: Kind) -> zbus::Result<()> {
        let words = {
            let (core, id) = (core.clone(), id.clone());
            spawn_blocking(move || core.words(&id, kind)).await
        };
        // Such as one that was deleted just now.
        let Ok(Ok(words)) = words else {
            return Ok(());
        };
        let (service, can) = ask(&self.bus).await?;
        if service != self.service {
            // A new one doesn't know these numbers.
            self.shown.clear();
            self.service = service;
        }
        let can = |what: &str| can.iter().any(|can| can == what);
        let words = match can("body-markup") {
            true => words.escaped(),
            false => words,
        };
        let presses = match can("actions") {
            true => vec![PRESS, "Open"],
            false => Vec::new(),
        };
        let hints = HashMap::from([
            ("desktop-entry", Variant::from("flab-app")),
            ("suppress-sound", Variant::from(true)),
        ]);
        let notification = (
            "Flab",
            0_u32,
            "flab",
            words.title.as_str(),
            words.body.as_str(),
            presses,
            hints,
            // It stays as long as the desktop has it set.
            -1_i32,
        );
        let shown = call(&self.bus, &self.service, "Notify", &notification).await?;
        self.shown.insert(id, shown.body().deserialize()?);
        Ok(())
    }

    async fn close(&mut self, id: &str) {
        if let Some(number) = self.shown.remove(id) {
            // One that is gone already is refused, which is fine.
            let _ = call(&self.bus, &self.service, "CloseNotification", &number).await;
        }
    }

    async fn close_all(&mut self) {
        let all: Vec<String> = self.shown.keys().cloned().collect();
        for id in all {
            self.close(&id).await;
        }
    }

    async fn hear(&mut self, said: &Message, core: &Core, port: u16) {
        let header = said.header();
        // Any program of the bus can send this to Flab itself.
        if header.sender().map(|from| from.as_str()) != Some(self.service.as_str()) {
            return;
        }
        let body = said.body();
        match header.member().map(|member| member.as_str()) {
            Some("ActivationToken") => self.token = body.deserialize().ok(),
            Some("ActionInvoked") => {
                let Ok((number, PRESS)) = body.deserialize::<(u32, &str)>() else {
                    return;
                };
                // Any other number isn't one of Flab's, or was pressed already.
                let mut all = self.shown.iter();
                let pressed = all.find(|(_, shown)| **shown == number);
                let Some(id) = pressed.map(|(id, _)| id.clone()) else {
                    return;
                };
                let token = self.token.take().filter(|(of, _)| *of == number);
                let token = token.map(|(_, token)| token);
                let (core, of) = (core.clone(), id.clone());
                // Not with tokio, which would wait for this when the program ends.
                thread::spawn(move || {
                    if let Err(error) = open_flab(&core, port, of, token) {
                        eprintln!("flab: a press on a notification opened nothing: {error:#}");
                    }
                });
                self.close(&id).await;
            }
            _ => {}
        }
    }
}

/// The name of the service that shows notifications, and what it says it can do. The bus starts it if
/// it knows how.
async fn ask(bus: &Connection) -> zbus::Result<(String, Vec<String>)> {
    let answer = call(bus, SERVICE, "GetCapabilities", &()).await?;
    let name = answer.header().sender().map(ToString::to_string);
    Ok((name.unwrap_or_default(), answer.body().deserialize()?))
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

/// Opens Flab as `flab` does, at this conversation: in its window, or in the browser with a link that
/// leads there.
fn open_flab(core: &Core, port: u16, id: String, token: Option<String>) -> anyhow::Result<()> {
    let place = place_of_conversation(&id).context("this isn't the id of a conversation")?;
    if let Shown::Not(_) = window::show_with(core, Some(port), None, Some(id), token)? {
        let mut link = core.new_link(port)?;
        link.url = format!("{}/{place}", link.url);
        open::browser(core.data(), &link)?.wait()?;
    }
    Ok(())
}
