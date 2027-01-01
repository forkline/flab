//! Shows on this computer's desktop that a conversation asks or came back, and opens Flab when
//! somebody presses it. See `docs/decisions/0061-a-conversation.md#when-it-tells-you` and
//! `docs/decisions/0108-the-desktop-app.md#a-notification-besides-the-window`.
//!
//! What is told, when and in which words is decided in [`flab_core::telling`]. Here is only how it
//! gets to the service of the desktop, `org.freedesktop.Notifications`, and how a press comes back.
//! Every call has a time limit, and nothing else of Flab waits for this.

use std::collections::HashMap;
use std::convert::Infallible;
use std::fs::{File, TryLockError};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::thread;
use std::time::Duration;

use flab_core::Core;
use flab_core::desktop::why_no_desktop;
use flab_core::telling::{Action, Now, Says, Spot, Telling};
use flab_local::app::ConversationId;
use futures_util::StreamExt;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep, sleep_until, timeout};
use zbus::address::Transport;
use zbus::message::Type;
use zbus::{Address, Connection, DynamicType, MatchRule, Message, MessageStream, Variant, fdo};

use crate::open;
use crate::window::{self, About, Shown};

const SERVICE: &str = "org.freedesktop.Notifications";
const SERVICE_PATH: &str = "/org/freedesktop/Notifications";
const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";
/// For each call, and for all of connecting.
const TO_ANSWER: Duration = Duration::from_secs(5);
/// Until Flab tries again, where it couldn't show anything or another Flab does it.
const AGAIN: Duration = Duration::from_secs(60);
/// Between two looks at the conversations.
const PACE: Duration = Duration::from_secs(2);
/// What a press on all of a notification is called.
const PRESS: &str = "default";

const NO_BUS: &str = "The desktop has no message bus that Flab can reach.";
const NOBODY: &str = "No program on this desktop shows notifications.";
const SLOW: &str = "The program that shows notifications on this desktop doesn't answer.";

/// Tells the person until `ended` says something or is dropped, and takes its notifications away
/// then.
pub async fn run(core: Core, port: u16, mut ended: oneshot::Receiver<()>) {
    if let Some(why) = why_no_desktop() {
        core.cannot_notify(Some(why.to_owned()));
        return;
    }
    let mut told = None;
    loop {
        let desktop = tokio::select! {
            _ = &mut ended => return,
            desktop = Desktop::reach() => desktop,
        };
        let lost = match desktop {
            Ok(mut desktop) => {
                core.cannot_notify(None);
                tokio::select! {
                    _ = &mut ended => {
                        let _ = desktop.close_all().await;
                        return;
                    }
                    Err(lost) = desktop.keep_telling(&core, port, &mut told) => lost,
                }
            }
            Err(lost) => lost,
        };
        // Nobody can take away or press what is still there, and it isn't told once more.
        if let Some(told) = &mut told {
            told.all_are_gone();
        }
        core.cannot_notify(Some(lost.0.to_owned()));
        tokio::select! {
            _ = &mut ended => return,
            () = sleep(AGAIN) => {}
        }
    }
}

/// Nothing can be shown at the moment, and why, in a sentence.
#[derive(Debug)]
struct Lost(&'static str);

/// Why a call came to nothing.
#[derive(Debug)]
enum Failed {
    /// Only this one: the other side refused it.
    Refused,
    /// The others would too.
    Lost(Lost),
}

impl From<zbus::Error> for Failed {
    fn from(error: zbus::Error) -> Self {
        let why = match &error {
            zbus::Error::InputOutput(error) if error.kind() == io::ErrorKind::TimedOut => SLOW,
            zbus::Error::InputOutput(_) => NO_BUS,
            zbus::Error::FDO(error) => match **error {
                fdo::Error::ServiceUnknown(_) | fdo::Error::NameHasNoOwner(_) => NOBODY,
                fdo::Error::NoReply(_) => SLOW,
                _ => return Self::Refused,
            },
            _ => return Self::Refused,
        };
        Self::Lost(Lost(why))
    }
}

/// Only the end of everything counts. What was refused was for one notification.
fn unless_lost<T>(done: Result<T, Failed>) -> Result<Option<T>, Lost> {
    match done {
        Ok(done) => Ok(Some(done)),
        Err(Failed::Refused) => Ok(None),
        Err(Failed::Lost(lost)) => Err(lost),
    }
}

/// The program that shows notifications now.
struct Service {
    /// Its own name on the bus, which no other program can take.
    name: String,
    /// It says when somebody presses one.
    hears_presses: bool,
    /// It reads markup in what is below the title.
    reads_markup: bool,
}

struct Desktop {
    bus: Connection,
    /// Who has the name of the service, and what the service says. Both have to be read before too
    /// much waits in them, because that would hold up the answers to the calls.
    changes: MessageStream,
    signals: MessageStream,
    service: Option<Service>,
    /// The number that the service gave each notification.
    shown: HashMap<Spot, u32>,
    /// What the desktop allows whoever opens something for the press that comes next.
    token: Option<(u32, String)>,
}

impl Desktop {
    async fn reach() -> Result<Self, Lost> {
        let lost = |error| match Failed::from(error) {
            Failed::Lost(Lost(why)) if why == SLOW => Lost(SLOW),
            _ => Lost(NO_BUS),
        };
        let address = Address::session().map_err(lost)?;
        // Anything else would be another computer.
        if !matches!(address.transport(), Transport::Unix(_)) {
            return Err(Lost(NO_BUS));
        }
        let bus = zbus::connection::Builder::address(address).method_timeout(TO_ANSWER);
        let bus = timeout(TO_ANSWER, bus.build()).await;
        let bus = bus.map_err(|_| Lost(NO_BUS))?.map_err(lost)?;
        let changes = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(BUS)
            .interface(BUS)
            .member("NameOwnerChanged")
            .arg(0, SERVICE)
            .build();
        // The bus sends only what comes from whoever has that name.
        let signals = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(SERVICE)
            .interface(SERVICE)
            .build();
        let changes = MessageStream::for_match_rule(changes.map_err(lost)?, &bus, None);
        let changes = changes.await.map_err(lost)?;
        let signals = MessageStream::for_match_rule(signals.map_err(lost)?, &bus, None);
        let signals = signals.await.map_err(lost)?;
        let service = Service::find(&bus).await?;
        Ok(Self {
            bus,
            changes,
            signals,
            service: Some(service),
            shown: HashMap::new(),
            token: None,
        })
    }

    /// Goes on until nothing can be shown any more.
    async fn keep_telling(
        &mut self,
        core: &Core,
        port: u16,
        told: &mut Option<Telling>,
    ) -> Result<Infallible, Lost> {
        let _lock = loop {
            if let Some(lock) = only_teller(core.data()) {
                break lock;
            }
            // The other one tells it meanwhile.
            *told = None;
            self.heed(core, port, told, AGAIN).await?;
        };
        let mut is_wanted = true;
        loop {
            let read = {
                let core = core.clone();
                let read = move || (core.wants_to_be_told(), core.standings(), core.looking());
                spawn_blocking(read).await
            };
            // What can't be read is as it was.
            if let Ok((wanted, all, looking)) = read {
                is_wanted = wanted.unwrap_or(is_wanted);
                if !is_wanted {
                    if told.take().is_some() {
                        self.close_all().await?;
                    }
                } else if let Ok(all) = all {
                    let now = Now::read();
                    let telling = told.get_or_insert_with(|| Telling::new(now));
                    for action in telling.step(&all, &looking, now) {
                        self.act(core, telling, action).await?;
                    }
                }
            }
            self.heed(core, port, told, PACE).await?;
        }
    }

    async fn act(
        &mut self,
        core: &Core,
        telling: &mut Telling,
        action: Action,
    ) -> Result<(), Lost> {
        match action {
            Action::Close(spot) => self.close(&spot).await,
            Action::Show { says, quiet } => {
                let spot = says.spot();
                let shown = self.show(core, &spot, says, quiet).await;
                if unless_lost(shown)?.is_none() {
                    self.shown.remove(&spot);
                    telling.is_gone(&spot);
                }
                Ok(())
            }
        }
    }

    async fn show(
        &mut self,
        core: &Core,
        spot: &Spot,
        says: Says,
        quiet: bool,
    ) -> Result<(), Failed> {
        let before = self.shown.get(spot).copied();
        let stays = matches!(says, Says::Others { last: true, .. });
        let words = {
            let core = core.clone();
            let words = spawn_blocking(move || core.words(&says)).await;
            words.ok().and_then(Result::ok).ok_or(Failed::Refused)?
        };
        let service = match self.service.take() {
            Some(service) => service,
            None => Service::find(&self.bus).await.map_err(Failed::Lost)?,
        };
        let service = self.service.insert(service);
        let words = match service.reads_markup {
            true => words.escaped(),
            false => words,
        };
        let presses = match service.hears_presses {
            true => vec![PRESS, "Open"],
            false => Vec::new(),
        };
        let mut hints = HashMap::from([("desktop-entry", Variant::from("flab-app"))]);
        if quiet {
            hints.insert("suppress-sound", Variant::from(true));
            hints.insert("urgency", Variant::from(0_u8));
        }
        // As the desktop has it set, or until somebody closes it.
        let until: i32 = if stays { 0 } else { -1 };
        let notification = (
            "Flab",
            before.unwrap_or(0),
            "flab",
            words.title.as_str(),
            words.body.as_str(),
            presses,
            hints,
            until,
        );
        let name = service.name.clone();
        let to = (name.as_str(), SERVICE_PATH, SERVICE);
        let shown = call(&self.bus, to, "Notify", &notification);
        let number: u32 = shown.await?.body().deserialize()?;
        self.shown.insert(spot.clone(), number);
        Ok(())
    }

    async fn close(&mut self, spot: &Spot) -> Result<(), Lost> {
        match self.shown.remove(spot) {
            Some(number) => self.close_number(number).await,
            None => Ok(()),
        }
    }

    async fn close_number(&self, number: u32) -> Result<(), Lost> {
        let Some(service) = &self.service else {
            return Ok(());
        };
        let to = (service.name.as_str(), SERVICE_PATH, SERVICE);
        // One that is gone already is refused.
        unless_lost(call(&self.bus, to, "CloseNotification", &(number,)).await).map(drop)
    }

    async fn close_all(&mut self) -> Result<(), Lost> {
        for (_, number) in std::mem::take(&mut self.shown) {
            self.close_number(number).await?;
        }
        Ok(())
    }

    /// Does what the signals say, for so long.
    async fn heed(
        &mut self,
        core: &Core,
        port: u16,
        told: &mut Option<Telling>,
        long: Duration,
    ) -> Result<(), Lost> {
        let until = Instant::now() + long;
        loop {
            // A new service first, and then what it says.
            let (signal, is_change) = tokio::select! {
                biased;
                () = sleep_until(until) => return Ok(()),
                change = self.changes.next() => (change, true),
                said = self.signals.next() => (said, false),
            };
            let Some(Ok(signal)) = signal else {
                return Err(Lost(NO_BUS));
            };
            if is_change {
                self.change_service(&signal, told);
            } else {
                self.hear(&signal, core, port, told).await?;
            }
        }
    }

    /// Another program is the service now, or none.
    fn change_service(&mut self, change: &Message, told: &mut Option<Telling>) {
        let body = change.body();
        let Ok((_, _, new)) = body.deserialize::<(&str, &str, &str)>() else {
            return;
        };
        if self.service.as_ref().is_some_and(|now| now.name == new) {
            return;
        }
        // The next one doesn't know these numbers. It is asked what it can do when there is something
        // to show.
        self.service = None;
        self.shown.clear();
        if let Some(told) = told {
            told.all_are_gone();
        }
    }

    async fn hear(
        &mut self,
        said: &Message,
        core: &Core,
        port: u16,
        told: &mut Option<Telling>,
    ) -> Result<(), Lost> {
        let header = said.header();
        let from = header.sender().map(|from| from.as_str());
        // Any program of the bus can send this to Flab itself.
        if from.is_none() || from != self.service.as_ref().map(|service| service.name.as_str()) {
            return Ok(());
        }
        let body = said.body();
        match header.member().map(|member| member.as_str()) {
            Some("ActivationToken") => self.token = body.deserialize().ok(),
            Some("NotificationClosed") => {
                if let Ok((number, _why)) = body.deserialize::<(u32, u32)>() {
                    self.take(number, told);
                }
            }
            Some("ActionInvoked") => {
                // Any other number isn't one of Flab's, or was pressed already.
                if let Ok((number, PRESS)) = body.deserialize::<(u32, &str)>()
                    && let Some(spot) = self.take(number, told)
                {
                    let token = self.token.take().filter(|(of, _)| *of == number);
                    open_flab(core.clone(), port, spot, token.map(|(_, token)| token));
                    self.close_number(number).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Forgets the notification of this number, and says what it was about if there was one.
    fn take(&mut self, number: u32, told: &mut Option<Telling>) -> Option<Spot> {
        let of = self.shown.iter().find(|(_, shown)| **shown == number);
        let spot = of.map(|(spot, _)| spot.clone())?;
        self.shown.remove(&spot);
        if let Some(told) = told {
            told.is_gone(&spot);
        }
        Some(spot)
    }
}

impl Service {
    /// The one that has the name. The bus starts it if it knows how.
    async fn find(bus: &Connection) -> Result<Self, Lost> {
        let to_bus = (BUS, BUS_PATH, BUS);
        let owner = async || -> Result<String, Failed> {
            let owner = call(bus, to_bus, "GetNameOwner", &(SERVICE,)).await?;
            Ok(owner.body().deserialize()?)
        };
        let name = match owner().await {
            Ok(name) => name,
            Err(Failed::Lost(Lost(why))) if why != NOBODY => return Err(Lost(why)),
            Err(_) => {
                let start = call(bus, to_bus, "StartServiceByName", &(SERVICE, 0_u32));
                unless_lost(start.await)?.ok_or(Lost(NOBODY))?;
                unless_lost(owner().await)?.ok_or(Lost(NOBODY))?
            }
        };
        let to = (name.as_str(), SERVICE_PATH, SERVICE);
        let can = call(bus, to, "GetCapabilities", &());
        // One that doesn't say gets plain text.
        let can = unless_lost(can.await)?.and_then(|can| {
            let can = can.body();
            can.deserialize::<Vec<String>>().ok()
        });
        let can = can.unwrap_or_default();
        let has = |what: &str| can.iter().any(|can| can == what);
        Ok(Self {
            hears_presses: has("actions"),
            reads_markup: has("body-markup"),
            name,
        })
    }
}

async fn call<B: serde::Serialize + DynamicType>(
    bus: &Connection,
    (name, path, interface): (&str, &str, &str),
    method: &str,
    body: &B,
) -> Result<Message, Failed> {
    let answer = bus.call_method(Some(name), path, Some(interface), method, body);
    Ok(answer.await?)
}

/// Several can serve the same data folder. Only whoever holds this tells. It's gone with the program.
fn only_teller(data: &Path) -> Option<File> {
    let mut private = File::options();
    let file = private.create(true).append(true).mode(0o600);
    let file = file.open(data.join("telling")).ok()?;
    match file.try_lock() {
        Ok(()) => Some(file),
        Err(TryLockError::WouldBlock | TryLockError::Error(_)) => None,
    }
}

/// Opens Flab as `flab` does, at the conversation that the notification was about.
fn open_flab(core: Core, port: u16, spot: Spot, token: Option<String>) {
    // Not with tokio, which would wait for this when the program ends.
    thread::spawn(move || {
        if let Err(error) = open_here(&core, port, spot, token) {
            eprintln!("flab: a press on a notification opened nothing: {error:#}");
        }
    });
}

fn open_here(core: &Core, port: u16, spot: Spot, token: Option<String>) -> anyhow::Result<()> {
    let conversation = match spot {
        Spot::One(id) => Some(ConversationId::try_from(id).map_err(anyhow::Error::msg)?),
        // The list has those that need somebody at its top.
        Spot::Others => None,
    };
    let about = conversation
        .as_ref()
        .map_or(About::Flab, About::Conversation);
    if let Shown::Not(_) = window::show(core, Some(port), &about, token.clone())? {
        let mut link = core.new_link(port)?;
        if let Some(conversation) = &conversation {
            link = link.at(&conversation.place());
        }
        open::browser(core.data(), &link, token.as_deref())?.wait()?;
    }
    Ok(())
}
