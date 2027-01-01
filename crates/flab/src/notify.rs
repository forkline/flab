//! Shows on this computer's desktop that a conversation asks or came back, and opens Flab when
//! somebody presses it. See `docs/decisions/0061-a-conversation.md#when-it-tells-you` and
//! `docs/decisions/0108-the-desktop-app.md#a-notification-besides-the-window`.
//!
//! What is told, when and in which words is decided in [`flab_core::telling`]. Here is only how it
//! gets to the service of the desktop, `org.freedesktop.Notifications`, and how a press comes back.
//! Every call has a time limit, and nothing else of Flab waits for this.

use std::collections::HashMap;
use std::fs::{File, TryLockError};
use std::io;
use std::num::NonZeroUsize;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::thread;
use std::time::Duration;

use flab_core::desktop::why_no_desktop;
use flab_core::telling::{Action, Now, Says, Spot, Standing, Telling};
use flab_core::{Core, Looking};
use flab_local::app::ConversationId;
use futures_util::StreamExt;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::{Instant, sleep, timeout, timeout_at};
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
/// Between two looks at the conversations while one works.
const SOON: Duration = Duration::from_secs(1);
/// The same while none does.
const LATER: Duration = Duration::from_secs(5);
/// What the service said and nobody has read yet. More isn't kept: Flab connects anew then.
const MOST_SIGNALS: usize = 1024;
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
                let lost = tokio::select! {
                    _ = &mut ended => None,
                    lost = desktop.tell(&core, port, &mut told) => Some(lost),
                };
                let Some(lost) = lost else {
                    let _ = desktop.close_all().await;
                    return;
                };
                lost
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

/// What the service, or the bus about it, said.
enum Signal {
    /// This program is the service now, or there is none.
    Service(Option<String>),
    /// With what the desktop allows whoever opens something for the press that comes next.
    Token(u32, String),
    Pressed(u32),
    Closed(u32),
}

struct Desktop {
    bus: Connection,
    service: Option<Service>,
    signals: mpsc::Receiver<Signal>,
    listening: JoinHandle<()>,
    /// The number that the service gave each notification.
    shown: HashMap<Spot, u32>,
    token: Option<(u32, String)>,
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.listening.abort();
    }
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
        let most = NonZeroUsize::new(MOST_SIGNALS);
        let changes = MessageStream::for_match_rule(changes.map_err(lost)?, &bus, most);
        let changes = changes.await.map_err(lost)?;
        let signals = MessageStream::for_match_rule(signals.map_err(lost)?, &bus, most);
        let signals = signals.await.map_err(lost)?;
        let service = Service::find(&bus).await?;
        let (sender, heard) = mpsc::channel(MOST_SIGNALS);
        let listening = listen(changes, signals, service.name.clone(), sender);
        Ok(Self {
            bus,
            service: Some(service),
            signals: heard,
            listening: tokio::spawn(listening),
            shown: HashMap::new(),
            token: None,
        })
    }

    /// Goes on until nothing can be shown any more, and returns why.
    async fn tell(&mut self, core: &Core, port: u16, told: &mut Option<Telling>) -> Lost {
        match self.keep_telling(core, port, told).await {
            Err(lost) => lost,
        }
    }

    async fn keep_telling(
        &mut self,
        core: &Core,
        port: u16,
        told: &mut Option<Telling>,
    ) -> Result<std::convert::Infallible, Lost> {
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
            let seen = Seen::read(core).await;
            // Settings that can't be read are as they were.
            is_wanted = seen.is_wanted.unwrap_or(is_wanted);
            let mut pause = LATER;
            if !is_wanted {
                if told.take().is_some() {
                    self.close_all().await?;
                }
            } else if let Some((all, looking)) = seen.all {
                let now = Now::read();
                let telling = told.get_or_insert_with(|| Telling::new(now));
                for action in telling.step(&all, &looking, now) {
                    self.act(core, telling, action).await?;
                }
                if telling.is_about_to_tell() || all.iter().any(Standing::works) {
                    pause = SOON;
                }
            }
            self.heed(core, port, told, pause).await?;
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
        // It only changes one that is there.
        if quiet && before.is_none() {
            return Err(Failed::Refused);
        }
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
        if number == 0 {
            return Err(Failed::Refused);
        }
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
        while Instant::now() < until {
            let signal = match timeout_at(until, self.signals.recv()).await {
                Err(_) => break,
                Ok(None) => return Err(Lost(NO_BUS)),
                Ok(Some(signal)) => signal,
            };
            match signal {
                Signal::Service(name) => {
                    let now = self.service.as_ref().map(|service| &service.name);
                    if now != name.as_ref() {
                        // The next one doesn't know these numbers. It is asked what it can do when
                        // there is something to show.
                        self.service = None;
                        self.shown.clear();
                        if let Some(told) = told {
                            told.all_are_gone();
                        }
                    }
                }
                Signal::Token(number, token) => self.token = Some((number, token)),
                Signal::Closed(number) => {
                    self.take(number, told);
                }
                Signal::Pressed(number) => {
                    let token = self.token.take().filter(|(of, _)| *of == number);
                    // Any other number isn't one of Flab's, or was pressed already.
                    if let Some(spot) = self.take(number, told) {
                        open_flab(core.clone(), port, spot, token.map(|(_, token)| token));
                        self.close_number(number).await?;
                    }
                }
            }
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

/// Passes on what the service says. It reads all the time, because what nobody reads would hold up
/// the answers to the calls too. Where too much comes, it ends, and with it the connection.
async fn listen(
    mut changes: MessageStream,
    mut signals: MessageStream,
    service: String,
    sender: mpsc::Sender<Signal>,
) {
    let mut service = Some(service);
    loop {
        // A new service first, and then what it says.
        let signal = tokio::select! {
            biased;
            change = changes.next() => match change {
                Some(Ok(change)) => new_service(&change).inspect(|new| service.clone_from(new))
                    .map(Signal::Service),
                _ => return,
            },
            said = signals.next() => match said {
                Some(Ok(said)) => {
                    let header = said.header();
                    let from = header.sender().map(|from| from.as_str());
                    // The bus sees to it too. This holds also where a name just went to another.
                    let is_its_own = from.is_some() && from == service.as_deref();
                    is_its_own.then(|| heard(&said)).flatten()
                }
                _ => return,
            },
        };
        if let Some(signal) = signal
            && sender.try_send(signal).is_err()
        {
            return;
        }
    }
}

fn new_service(change: &Message) -> Option<Option<String>> {
    let body = change.body();
    let (_, _, new): (String, String, String) = body.deserialize().ok()?;
    Some(Some(new).filter(|new| !new.is_empty()))
}

fn heard(said: &Message) -> Option<Signal> {
    let header = said.header();
    let body = said.body();
    match header.member()?.as_str() {
        "ActivationToken" => {
            let (number, token) = body.deserialize::<(u32, String)>().ok()?;
            Some(Signal::Token(number, token))
        }
        "ActionInvoked" => {
            let (number, pressed) = body.deserialize::<(u32, String)>().ok()?;
            (pressed == PRESS).then_some(Signal::Pressed(number))
        }
        "NotificationClosed" => {
            let (number, _why) = body.deserialize::<(u32, u32)>().ok()?;
            Some(Signal::Closed(number))
        }
        _ => None,
    }
}

/// What is read before each decision.
struct Seen {
    is_wanted: Option<bool>,
    all: Option<(Vec<Standing>, Looking)>,
}

impl Seen {
    async fn read(core: &Core) -> Self {
        let core = core.clone();
        let read = spawn_blocking(move || Self {
            is_wanted: core.wants_to_be_told().ok(),
            all: core.standings().ok().map(|all| (all, core.looking())),
        });
        read.await.unwrap_or(Self {
            is_wanted: None,
            all: None,
        })
    }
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
