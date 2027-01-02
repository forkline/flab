//! One look at a page on this computer, in a browser that is there already. See
//! `docs/decisions/0111` and `docs/experiments/0174`.
//!
//! The browser is a child of this process, with an empty profile in a temporary folder and without a
//! window. It is told what to do over two pipes, in the DevTools protocol, so no port is opened for
//! it. It ends by itself when the pipes close, also if this process is gone.

use std::env;
use std::fmt::Write as _;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flab_runner::talk::LARGEST_PICTURE;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;
use tokio::time::{Instant, sleep, timeout, timeout_at};

use crate::http::local_pages::Address;
use crate::{Error, Result};

/// Names a browser for this, in place of those that Flab finds. Empty: there is none. `FLAB_BROWSER`
/// is another one, in which the person signs in.
pub const LOOK_BROWSER: &str = "FLAB_LOOK_BROWSER";
/// Those that can be told to stay with one server. Firefox can't be over pipes.
const PROGRAMS: [&str; 8] = [
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
    "microsoft-edge-stable",
    "microsoft-edge",
    "brave-browser",
    "brave",
];
/// Where they are on a Mac, which has none of them on the `PATH`.
const APPLICATIONS: [&str; 4] = [
    "Google Chrome",
    "Chromium",
    "Microsoft Edge",
    "Brave Browser",
];

/// An engine waits for about half a minute, and these together stay below that.
const TO_START: Duration = Duration::from_secs(8);
const TO_LOAD: Duration = Duration::from_secs(10);
/// Once it is loaded, for what it still asks its server.
const TO_SETTLE: Duration = Duration::from_secs(3);
const TO_DRAW: Duration = Duration::from_secs(6);
const TO_END: Duration = Duration::from_secs(2);
/// One message of the browser. A picture is the largest.
const LARGEST_MESSAGE: usize = 64 * 1024 * 1024;
/// As high a part of a page goes into one picture, in pixels. Claude refuses a request that has many
/// pictures if one is higher.
pub const HIGHEST: f64 = 2_000.0;
const MOST_ERRORS: usize = 20;
const LONGEST_ERROR: usize = 300;

/// One at a time. Each takes a moment and a few hundred megabytes.
static ONE: Mutex<()> = Mutex::const_new(());

pub struct View<'a> {
    pub address: &'a Address,
    /// The ports of Flab, which the browser never reaches.
    pub flab: &'a [u16],
    pub width: u32,
    pub height: u32,
    pub phone: bool,
    /// The whole page from so many pixels below its top, or what is in sight first.
    pub whole: Option<u32>,
}

pub struct Seen {
    pub picture: Vec<u8>,
    /// Where the page is now. It can have gone to another place on its server.
    pub address: String,
    pub still_loads: bool,
    /// Of the whole page, in pixels.
    pub height: u32,
    /// Each once, in the words of the page and the browser.
    pub errors: Vec<String>,
    pub more_errors: usize,
}

/// Opens the page and takes a picture of it. `inside` is where somebody else may have put programs.
pub async fn see(view: &View<'_>, inside: Option<&Path>) -> Result<Seen> {
    let _turn = ONE.lock().await;
    let mut kept_from = None;
    // For all of them together.
    let until = Instant::now() + TO_START;
    for program in programs(inside) {
        match Browser::start(&program, view.flab, until).await {
            Ok(mut browser) => {
                let seen = browser.see(view).await;
                browser.end().await;
                return seen;
            }
            Err(error) => kept_from = kept_from.or(Some((program, error))),
        }
    }
    Err(Error::Failed(match kept_from {
        Some((program, error)) => format!(
            "{} is on this computer, but it doesn't start for this: {error}. Go on without a \
             picture, and tell the person",
            program.display()
        ),
        None => "there is no browser on this computer that Flab can use for this. Chromium, \
                 Chrome, Edge and Brave can, and Firefox can't. Go on without a picture, and tell \
                 the person that you could look at the page yourself if one of them was installed"
            .to_owned(),
    }))
}

/// From the `PATH`, never one that a repository brought along.
fn programs(inside: Option<&Path>) -> Vec<PathBuf> {
    if let Some(given) = env::var_os(LOOK_BROWSER) {
        let given = Some(PathBuf::from(given)).filter(|path| !path.as_os_str().is_empty());
        return given.into_iter().collect();
    }
    let path = env::var_os("PATH").unwrap_or_default();
    let folders: Vec<_> = env::split_paths(&path).collect();
    let named = PROGRAMS
        .iter()
        .flat_map(|name| folders.iter().map(move |folder| folder.join(name)));
    let applications = APPLICATIONS
        .iter()
        .map(|name| PathBuf::from(format!("/Applications/{name}.app/Contents/MacOS/{name}")));
    let is_theirs = |one: &PathBuf| {
        let about = one.metadata();
        let for_a_project = one
            .components()
            .any(|part| part.as_os_str() == "node_modules");
        one.is_absolute()
            && !for_a_project
            && !inside.is_some_and(|folder| one.starts_with(folder))
            && about.is_ok_and(|about| about.is_file() && about.permissions().mode() & 0o111 != 0)
    };
    named.chain(applications).filter(is_theirs).collect()
}

struct Browser {
    child: Child,
    /// Closing it ends the browser.
    to: Option<ChildStdin>,
    from: BufReader<ChildStdout>,
    /// What came of the next message.
    part: Vec<u8>,
    asked: u64,
    /// The one page, and how the browser calls what is said about it.
    page: String,
    session: String,
    /// The one server that the page may be on.
    server: Option<Address>,
    heard: Heard,
    /// It is removed after the browser has ended.
    profile: TempDir,
}

#[derive(Default)]
struct Heard {
    address: Option<String>,
    /// The page wanted to go there, which isn't on its server.
    led: Option<String>,
    loaded: Option<Instant>,
    is_quiet: bool,
    errors: Vec<String>,
    more_errors: usize,
}

impl Browser {
    async fn start(program: &Path, flab: &[u16], until: Instant) -> Result<Self> {
        let failed = |error: std::io::Error| Error::Failed(error.to_string());
        let profile = tempfile::Builder::new().prefix("flab-look-").tempdir();
        let profile = profile.map_err(failed)?;
        // It takes the pipes as 3 and 4. The shell becomes the browser, so that is still the child.
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", "exec \"$@\" 3<&0 4>&1 </dev/null >/dev/null", "flab"])
            .arg(program)
            .args([
                "--headless=new",
                "--remote-debugging-pipe",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-background-networking",
                "--disable-component-update",
                "--disable-default-apps",
                "--disable-extensions",
                "--disable-sync",
                "--hide-scrollbars",
                "--mute-audio",
                // No question about the keys of the person's desktop, which an empty profile needs none of.
                "--password-store=basic",
                "--use-mock-keychain",
            ]);
        let mut folder = std::ffi::OsString::from("--user-data-dir=");
        folder.push(profile.path());
        command.arg(folder);
        // Whatever a page asks for, by any name of this computer: Flab isn't there.
        let rules: Vec<_> = flab
            .iter()
            .map(|port| format!("MAP *:{port} ~NOTFOUND"))
            .collect();
        if !rules.is_empty() {
            command.arg(format!("--host-resolver-rules={}", rules.join(",")));
        }
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().starts_with("FLAB_") {
                command.env_remove(name);
            }
        }
        command
            .arg("about:blank")
            .current_dir(profile.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(failed)?;
        let to = child.stdin.take();
        let from = child.stdout.take().expect("it was asked for");
        let mut browser = Self {
            child,
            to,
            from: BufReader::new(from),
            part: Vec::new(),
            asked: 0,
            page: String::new(),
            session: String::new(),
            server: None,
            heard: Heard::default(),
            profile,
        };
        let opened = timeout_at(until, browser.open()).await;
        let opened = opened.unwrap_or_else(|_| Err(Error::Failed("it didn't answer".to_owned())));
        match opened {
            Ok(()) => Ok(browser),
            Err(error) => {
                browser.end().await;
                Err(error)
            }
        }
    }

    async fn open(&mut self) -> Result<()> {
        self.ask("Browser.getVersion", json!({})).await?;
        let page = json!({"url": "about:blank"});
        let page = self.ask("Target.createTarget", page).await?;
        self.page = text(&page["targetId"]);
        let attach = json!({"targetId": self.page, "flatten": true});
        let session = self.ask("Target.attachToTarget", attach).await?;
        self.session = text(&session["sessionId"]);
        Ok(())
    }

    async fn see(&mut self, view: &View<'_>) -> Result<Seen> {
        self.server = Some(view.address.clone());
        let wanted = view.address.to_string();
        let until = Instant::now() + TO_LOAD;
        let loads = timeout_at(until, async {
            self.prepare(view).await?;
            let went = self.ask("Page.navigate", json!({"url": wanted})).await?;
            if let Some(error) = went["errorText"].as_str()
                && self.heard.led.is_none()
            {
                return Err(Error::Failed(format!(
                    "{wanted} can't be opened: {error}. See whether the server runs"
                )));
            }
            while !self.is_settled() {
                self.hear_next(until).await?;
            }
            Ok(())
        });
        let still_loads = match loads.await {
            Ok(result) => result.map(|()| false)?,
            Err(_) => true,
        };
        self.stays()?;
        if self.heard.address.is_none() {
            return Err(Error::Failed(format!(
                "{wanted} gave no page within {} seconds",
                TO_LOAD.as_secs()
            )));
        }
        let drawn = timeout(TO_DRAW, self.draw(view)).await;
        let (picture, height) = drawn.unwrap_or_else(|_| {
            Err(Error::Failed(format!(
                "no picture can be taken of {wanted}: the page is so busy that it doesn't draw. \
                 Look for a loop in its script that doesn't end"
            )))
        })?;
        // It could have gone on while it was drawn.
        self.stays()?;
        let heard = std::mem::take(&mut self.heard);
        Ok(Seen {
            picture,
            address: heard.address.unwrap_or(wanted),
            still_loads,
            height,
            errors: heard.errors,
            more_errors: heard.more_errors,
        })
    }

    /// Refuses what the page led to, if that isn't on its server.
    fn stays(&self) -> Result<()> {
        let Some(led) = &self.heard.led else {
            return Ok(());
        };
        let server = self
            .server
            .as_ref()
            .map(Address::server)
            .unwrap_or_default();
        Err(Error::NotAllowed(format!(
            "the page wants to go to {}, and you can only look at what is at {server}. So there is \
             no picture",
            short(led)
        )))
    }

    async fn prepare(&mut self, view: &View<'_>) -> Result<()> {
        let sized = json!({
            "width": view.width, "height": view.height, "deviceScaleFactor": 1, "mobile": view.phone,
        });
        // Every page that the frame goes to is asked about first, each step of a redirect too.
        let documents = json!({"patterns": [{"urlPattern": "*", "resourceType": "Document"}]});
        for (method, params) in [
            ("Browser.setDownloadBehavior", json!({"behavior": "deny"})),
            ("Page.enable", json!({})),
            ("Page.setLifecycleEventsEnabled", json!({"enabled": true})),
            ("Runtime.enable", json!({})),
            ("Log.enable", json!({})),
            ("Fetch.enable", documents),
            ("Emulation.setDeviceMetricsOverride", sized),
            (
                "Emulation.setTouchEmulationEnabled",
                json!({"enabled": view.phone}),
            ),
        ] {
            self.ask(method, params).await?;
        }
        self.heard = Heard::default();
        Ok(())
    }

    fn is_settled(&self) -> bool {
        let heard = &self.heard;
        let since = heard.loaded.map(|loaded| loaded.elapsed());
        heard.led.is_some() || since.is_some_and(|since| heard.is_quiet || since >= TO_SETTLE)
    }

    /// The next thing that the browser says, or nothing for a moment.
    async fn hear_next(&mut self, until: Instant) -> Result<()> {
        let settled = self.heard.loaded.map(|loaded| loaded + TO_SETTLE);
        let until = settled.map_or(until, |settled| settled.min(until));
        match timeout_at(until, self.next()).await {
            Ok(said) => self.hear(&said?).await,
            Err(_) => Ok(()),
        }
    }

    /// The picture, and how high the whole page is.
    async fn draw(&mut self, view: &View<'_>) -> Result<(Vec<u8>, u32)> {
        let size = self.ask("Page.getLayoutMetrics", json!({})).await?;
        let number = |value: &Value| value.as_f64().unwrap_or_default();
        let height = number(&size["cssContentSize"]["height"]);
        // A page that says nothing about phones is laid out wider there, and shown smaller.
        let width = number(&size["cssLayoutViewport"]["clientWidth"]).max(1.0);
        let scale = (f64::from(view.width) / width).min(1.0);
        let mut how = json!({});
        if let Some(from) = view.whole {
            let from = f64::from(from) / scale;
            if from > 0.0 && from >= height {
                return Err(Error::Invalid(format!(
                    "the page is only {} pixels high",
                    pixels(height * scale)
                )));
            }
            let part = (height - from).min(HIGHEST / scale).max(1.0);
            how["captureBeyondViewport"] = true.into();
            how["clip"] =
                json!({"x": 0, "y": from, "width": width, "height": part, "scale": scale});
        }
        // A page full of photos can be too large as the first one.
        for (format, quality) in [("png", None), ("jpeg", Some(80)), ("jpeg", Some(40))] {
            how["format"] = format.into();
            if let Some(quality) = quality {
                how["quality"] = quality.into();
            }
            let drawn = self.ask("Page.captureScreenshot", how.clone()).await?;
            let picture = BASE64.decode(drawn["data"].as_str().unwrap_or_default());
            let picture = picture.unwrap_or_default();
            if (1..=LARGEST_PICTURE).contains(&picture.len()) {
                return Ok((picture, pixels(height * scale)));
            }
        }
        let message = "the browser gave no picture that can be used: try what is in sight only";
        Err(Error::Failed(message.to_owned()))
    }

    /// Asks the browser for something, and hears what else it says until the answer.
    async fn ask(&mut self, method: &str, params: Value) -> Result<Value> {
        let id = self.tell(method, params).await?;
        loop {
            let said = self.next().await?;
            if said["id"] != id {
                self.hear(&said).await?;
                continue;
            }
            if let Some(why) = said["error"]["message"].as_str() {
                return Err(Error::Failed(format!(
                    "the browser refused {method}: {why}"
                )));
            }
            return Ok(said["result"].clone());
        }
    }

    async fn tell(&mut self, method: &str, params: Value) -> Result<u64> {
        self.asked += 1;
        let mut message = json!({"id": self.asked, "method": method, "params": params});
        if !method.starts_with("Browser.") && !method.starts_with("Target.") {
            message["sessionId"] = self.session.as_str().into();
        }
        let message = format!("{message}\0");
        let to = self.to.as_mut().ok_or_else(ended)?;
        let sent = to.write_all(message.as_bytes()).await;
        sent.map_err(|_| ended())?;
        Ok(self.asked)
    }

    /// Nothing is lost if this is dropped before the end of a message.
    async fn next(&mut self) -> Result<Value> {
        loop {
            let came = self.from.fill_buf().await.map_err(|_| ended())?;
            if came.is_empty() {
                return Err(ended());
            }
            let end = came.iter().position(|byte| *byte == 0);
            let used = end.unwrap_or(came.len());
            self.part.extend_from_slice(&came[..used]);
            self.from.consume(used + usize::from(end.is_some()));
            if self.part.len() > LARGEST_MESSAGE {
                return Err(Error::Failed("the browser said too much".to_owned()));
            }
            if end.is_some() {
                let said = serde_json::from_slice(&std::mem::take(&mut self.part));
                return said.map_err(|_| Error::Failed("the browser can't be read".to_owned()));
            }
        }
    }

    async fn hear(&mut self, said: &Value) -> Result<()> {
        let params = &said["params"];
        let is_main = |id: &Value| *id == self.page.as_str();
        match said["method"].as_str().unwrap_or_default() {
            "Fetch.requestPaused" => {
                let to = params["request"]["url"].as_str().unwrap_or_default();
                let at = Address::read(to.split('#').next().unwrap_or_default());
                let is_there = at.zip(self.server.as_ref());
                let is_there = is_there.is_some_and(|(at, server)| at.server() == server.server());
                let id = &params["requestId"];
                if is_there || !is_main(&params["frameId"]) {
                    self.tell("Fetch.continueRequest", json!({"requestId": id}))
                        .await?;
                } else {
                    self.heard.led.get_or_insert_with(|| to.to_owned());
                    let refused = json!({"requestId": id, "errorReason": "Aborted"});
                    self.tell("Fetch.failRequest", refused).await?;
                }
            }
            "Page.frameNavigated" => {
                let frame = &params["frame"];
                if is_main(&frame["id"]) && frame["unreachableUrl"].is_null() {
                    let rest = frame["urlFragment"].as_str().unwrap_or_default();
                    self.heard.address = Some(format!("{}{rest}", text(&frame["url"])));
                }
            }
            "Page.navigatedWithinDocument" if is_main(&params["frameId"]) => {
                self.heard.address = Some(text(&params["url"]));
            }
            "Page.lifecycleEvent" if is_main(&params["frameId"]) => match &params["name"] {
                name if name == "init" => {
                    self.heard.loaded = None;
                    self.heard.is_quiet = false;
                }
                name if name == "load" => self.heard.loaded = Some(Instant::now()),
                name if name == "networkIdle" => self.heard.is_quiet = true,
                _ => {}
            },
            // It would wait for somebody to press a button.
            "Page.javascriptDialogOpening" => {
                self.tell("Page.handleJavaScriptDialog", json!({"accept": false}))
                    .await?;
            }
            "Runtime.exceptionThrown" => {
                let about = &params["exceptionDetails"];
                let what = about["exception"]["description"].as_str();
                self.note(&text(
                    &what.map_or_else(|| about["text"].clone(), Value::from),
                ));
            }
            "Runtime.consoleAPICalled" if params["type"] == "error" => {
                let mut words = String::new();
                for one in params["args"].as_array().into_iter().flatten() {
                    let plain = one["value"].as_str();
                    let word = plain.or_else(|| one["description"].as_str());
                    let other = || one["value"].to_string();
                    let _ = write!(words, "{} ", word.map_or_else(other, str::to_owned));
                }
                self.note(&words);
            }
            "Log.entryAdded" if params["entry"]["level"] == "error" => {
                let entry = &params["entry"];
                let (what, at) = (text(&entry["text"]), text(&entry["url"]));
                self.note(&format!("{what} {at}"));
            }
            _ => {}
        }
        Ok(())
    }

    fn note(&mut self, error: &str) {
        // The second line of an exception says where it was.
        let lines: Vec<_> = error.lines().map(str::trim).take(2).collect();
        let error: String = lines.join(" ").chars().take(LONGEST_ERROR).collect();
        let error = error.trim();
        let heard = &mut self.heard;
        if error.is_empty() || heard.errors.iter().any(|one| one == error) {
            return;
        }
        if heard.errors.len() < MOST_ERRORS {
            heard.errors.push(error.to_owned());
        } else {
            heard.more_errors += 1;
        }
    }

    /// It ends by itself once nobody speaks with it. If it doesn't, it is stopped through its handle.
    async fn end(mut self) {
        self.to = None;
        // It may still be saying something, and would wait for somebody who reads it.
        drop(self.from);
        if timeout(TO_END, self.child.wait()).await.is_err() {
            let _ = self.child.start_kill();
            let _ = self.child.wait().await;
        }
        // Its helpers can still be writing for a moment.
        let folder = self.profile.keep();
        for _ in 0..10 {
            if std::fs::remove_dir_all(&folder).is_ok() || !folder.exists() {
                return;
            }
            sleep(Duration::from_millis(100)).await;
        }
        eprintln!("flab: {} can't be removed", folder.display());
    }
}

fn ended() -> Error {
    Error::Failed("the browser ended before it was done".to_owned())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// An address, without what comes after `?`, which can hold a word that signs in.
fn short(address: &str) -> String {
    let plain = address.split(['?', '#']).next().unwrap_or_default();
    plain.chars().take(200).collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a height is above 0, and far below the limit"
)]
fn pixels(length: f64) -> u32 {
    length.round().clamp(0.0, 1e9) as u32
}
