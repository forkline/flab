//! One window on Flab's page: how it opens, signs in, stops answering and closes.

use std::cell::{Cell, RefCell};
use std::process::Stdio;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use flab_local::app::place_of;
use futures_channel::oneshot;
use gdkx11::X11Window;
use gtk::glib::{self, Variant, VariantDict};
use gtk::prelude::*;
use javascriptcore::ValueExt as _;
use tauri::webview::WebviewWindow;
use tauri::{Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use webkit2gtk::{
    LoadEvent, NavigationAction, NavigationPolicyDecision, NavigationPolicyDecisionExt as _,
    PermissionRequestExt as _, PolicyDecisionExt as _, PolicyDecisionType, ScriptDialogType,
    URIRequestExt as _, URIResponseExt as _, WebProcessTerminationReason, WebResourceExt as _,
    WebView, WebViewExt as _,
};

use crate::app::{App, aside, spawn};
use crate::memory::Process;
use crate::{engine, features, guard, notice};

/// For a page of this computer. WebKit has to start its processes first.
const TO_LOAD: Duration = Duration::from_secs(20);
/// A page that still answers says at once whether it may close.
const TO_LET_GO: Duration = Duration::from_secs(3);
/// How often the app asks the page whether it still answers. WebKit does so only after a key or the
/// wheel, and not after a press of the mouse.
const TO_LOOK: Duration = Duration::from_secs(2);
/// A page that is silent for longer hangs.
const TO_ANSWER: Duration = Duration::from_secs(3);
/// How long somebody who pressed "Wait" is left alone.
const TO_WAIT: Duration = Duration::from_secs(20);
/// A page that hangs again within this time is taken for one that will always do so.
const IN_A_ROW: Duration = Duration::from_secs(300);
/// Signing in more often than this within a minute doesn't help.
const SIGN_INS: usize = 3;
const IN_RECOVERY: &str =
    "The same tool would probably do it once more. In the recovery screen you can turn it off.";

/// The scripts of the app run in a world of their own: the page doesn't see them, and no tool's frame
/// has them. The words are those of `ui/shell/src/SignIn.svelte` and `session.svelte.ts`.
const WORLD: Option<&str> = Some("flab-app");

/// Signs the page in and leaves it where it was, or at `to`. The page takes the code out of the
/// address before it does anything else.
const SIGN_IN: &str = r"
const until = async (is) => {
  for (let i = 0; i < 500 && !is(); i++) await new Promise((next) => setTimeout(next, 20))
  return is()
}
const now = location.hash.slice(1)
const back = to || (now.startsWith('sign-in=') ? '' : now)
if (code) location.hash = 'sign-in=' + code
if (!(await until(() => !location.hash.startsWith('#sign-in=')))) return false
if (back) location.hash = back
return await until(() => document.getElementById('sign-in') === null)
";

/// For a page that is signed in, or is about to be. It doesn't load anew, so what was typed stays.
const GO: &str = "location.hash = to; return true";

/// Returns once the page asks somebody to sign in.
const ASKS_TO_SIGN_IN: &str = r"
const is = () => document.getElementById('sign-in') !== null
if (is()) return true
return await new Promise((done) => {
  new MutationObserver((_, watching) => {
    if (!is()) return
    watching.disconnect()
    done(true)
  }).observe(document, { childList: true, subtree: true })
})
";

/// The recovery screen takes a link in its form.
const SIGN_IN_TO_RECOVERY: &str = r"
if (document.readyState === 'loading')
  await new Promise((done) => document.addEventListener('DOMContentLoaded', done, { once: true }))
const field = document.getElementById('code')
if (!field) return false
field.value = code
field.form.submit()
return true
";

/// What a window was opened for.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    /// Flab, wherever it begins.
    Plain,
    /// The full path of a folder.
    Folder(String),
    /// What follows `#` in an address that a page opened in a new window.
    Address(String),
}

impl Shows {
    fn place(&self) -> String {
        match self {
            Self::Plain => String::new(),
            Self::Folder(folder) => place_of(folder),
            Self::Address(place) => place.clone(),
        }
    }
}

pub struct Window {
    app: Rc<App>,
    pub shows: Shows,
    tauri: WebviewWindow,
    pub shell: gtk::ApplicationWindow,
    view: WebView,
    bar: RefCell<Option<gtk::InfoBar>>,
    /// Who waits for the page that is loading.
    loading: RefCell<Option<oneshot::Sender<Result<(), String>>>>,
    /// Since when a question to the page has no answer, and which one it is.
    asked: Cell<Option<Instant>>,
    question: Cell<u64>,
    hangs: Cell<bool>,
    /// The bar is about that, and nothing else was said since.
    is_said: Cell<bool>,
    /// When the page was started again because of a tool.
    restarted: Cell<Option<Instant>>,
    /// Usually the one that runs the page. WebKit takes another one for some pages, such as the
    /// recovery screen, and keeps the last one for a while. None if the page was ended.
    processes: RefCell<Vec<Process>>,
    signed_in: RefCell<Vec<Instant>>,
    /// The page gets a code or is about to, which goes through its address.
    signs_in: Cell<bool>,
    /// Where somebody wants the page to go after that.
    wanted: RefCell<Option<String>>,
    /// The page asks something in a dialog of WebKit, and answers nothing until that is closed.
    has_dialog: Cell<bool>,
    /// It is the question whether to stay.
    asks_to_stay: Cell<bool>,
    is_closing: Cell<bool>,
    /// An empty page comes next, and then the end.
    is_leaving: Cell<bool>,
    is_closed: Cell<bool>,
}

// Tauri hands the view to a function that could run on any thread.
thread_local!(static GIVEN: RefCell<Option<WebView>> = const { RefCell::new(None) });

impl Window {
    pub fn name(&self) -> &str {
        self.tauri.label()
    }

    /// Gives back the window once Flab's page is in it.
    pub async fn open(app: &Rc<App>, shows: Shows) -> Result<Rc<Self>, String> {
        let port = app.port();
        let code = code(app).await?;
        let turn = app.turn().await;
        let name = app.next_name();
        let blank = Url::parse("about:blank").map_err(|error| error.to_string())?;
        let tauri = WebviewWindowBuilder::new(&app.tauri, name, WebviewUrl::External(blank))
            .title("Flab")
            .inner_size(1360.0, 860.0)
            .visible(false)
            .with_related_view(app.engine.relative())
            // Tauri makes a context besides, which nothing uses. It keeps nothing, and gets no folder
            // of its own.
            .data_directory(app.flab.place.storage())
            .incognito(!cfg!(feature = "automation"))
            // The page's own dragging needs what Tauri would take for itself.
            .disable_drag_drop_handler()
            .devtools(false)
            .build()
            .map_err(|error| error.to_string())?;
        let opened = async {
            // This is the main thread, so it happens at once.
            let given = tauri.with_webview(|webview| GIVEN.set(Some(webview.inner())));
            given.map_err(|error| error.to_string())?;
            let view = GIVEN.take().ok_or("Tauri has no view of WebKit")?;
            let questions = app.engine.harden(&view)?;
            let window = Rc::new(Self {
                app: app.clone(),
                shows,
                shell: tauri.gtk_window().map_err(|error| error.to_string())?,
                tauri: tauri.clone(),
                view,
                bar: RefCell::default(),
                loading: RefCell::default(),
                asked: Cell::default(),
                question: Cell::default(),
                hangs: Cell::default(),
                is_said: Cell::default(),
                restarted: Cell::default(),
                processes: RefCell::default(),
                signed_in: RefCell::default(),
                signs_in: Cell::new(true),
                wanted: RefCell::default(),
                has_dialog: Cell::default(),
                asks_to_stay: Cell::default(),
                is_closing: Cell::default(),
                is_leaving: Cell::default(),
                is_closed: Cell::default(),
            });
            window.connect();
            // The process that will run Flab's page, with nothing in it yet.
            window.load_empty(port).await?;
            questions.ask(&window.view).await?;
            if window.is_ended() {
                return Err("WebKit's process of this window can't be found".to_owned());
            }
            drop(turn);
            let _ = window.tauri.show();
            window
                .load(&format!("http://localhost:{port}/#sign-in={code}"))
                .await?;
            Ok(window)
        };
        match opened.await {
            Ok(window) => {
                let it = window.clone();
                spawn(async move { it.arrive("").await });
                spawn(Self::watch(Rc::downgrade(&window)));
                Ok(window)
            }
            Err(problem) => {
                let _ = tauri.destroy();
                Err(problem)
            }
        }
    }

    fn connect(self: &Rc<Self>) {
        #[cfg(feature = "automation")]
        engine::automation::steer(&self.view);

        let it = Rc::downgrade(self);
        self.view.connect_load_changed(move |view, event| {
            if let (LoadEvent::Committed, Some(it)) = (event, it.upgrade()) {
                it.committed(view);
            }
        });
        let it = Rc::downgrade(self);
        self.view.connect_load_failed(move |_, _, _, error| {
            // A page that is left for the next one has failed too, in WebKit's words.
            if let Some(loading) = it.upgrade().and_then(|it| it.loading.take()) {
                let _ = loading.send(Err(error.to_string()));
            }
            false
        });
        let it = Rc::downgrade(self);
        self.view.connect_title_notify(move |view| {
            let Some(it) = it.upgrade() else { return };
            let title = view.title().filter(|title| !title.is_empty());
            let _ = it.tauri.set_title(title.as_deref().unwrap_or("Flab"));
        });
        // No page of Flab asks for the camera, the place or notifications.
        self.view.connect_permission_request(|_, request| {
            request.deny();
            true
        });

        // It is asked for the page and for each frame. A link with `target=_blank` asks here too, and
        // `window.open` below. None gets a window that it could write into.
        let it = Rc::downgrade(self);
        let port = self.app.engine.port();
        features::forget_policy(&self.view);
        self.view.connect_decide_policy(move |_, decision, kind| {
            let action = decision
                .dynamic_cast_ref::<NavigationPolicyDecision>()
                .and_then(|decision| decision.navigation_action());
            match kind {
                PolicyDecisionType::NavigationAction => {
                    let address = action.and_then(|action| action.request()?.uri());
                    if guard::may_load_address(address.as_deref(), port.get()) {
                        decision.use_();
                    } else {
                        decision.ignore();
                    }
                }
                PolicyDecisionType::NewWindowAction => {
                    if let (Some(it), Some(action)) = (it.upgrade(), action) {
                        it.wants_window(&action);
                    }
                    decision.ignore();
                }
                _ => return false,
            }
            true
        });
        let it = Rc::downgrade(self);
        self.view.connect_create(move |_, action| {
            if let Some(it) = it.upgrade() {
                it.wants_window(action);
            }
            None
        });

        let it = Rc::downgrade(self);
        self.view.connect_web_process_terminated(move |_, why| {
            let Some(it) = it.upgrade() else { return };
            match why {
                // The app itself ends it for one that hangs, and loads the next one.
                WebProcessTerminationReason::TerminatedByApi => return,
                WebProcessTerminationReason::ExceededMemoryLimit => it.say_that_it_took_too_much(),
                _ => it.has_crashed(),
            }
            it.processes.take();
        });

        let it = Rc::downgrade(self);
        self.view.connect_script_dialog(move |_, dialog| {
            if let Some(it) = it.upgrade() {
                it.has_dialog.set(true);
                if dialog.dialog_type() == ScriptDialogType::BeforeUnloadConfirm {
                    it.asks_to_stay.set(true);
                }
            }
            // WebKit draws it.
            false
        });
        let it = Rc::downgrade(self);
        // The page let go. wry destroys the view for that, before anybody else hears of it.
        self.view.connect_destroy(move |_| {
            if let Some(it) = it.upgrade() {
                it.close_now();
            }
        });
        let name = self.tauri.label().to_owned();
        self.tauri.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                App::close(&name);
            }
        });
    }

    /// Something else is shown from now on. It has to be Flab, in a process with a sandbox.
    fn committed(self: &Rc<Self>, view: &WebView) {
        let address = view.uri().and_then(|uri| Url::parse(&uri).ok());
        let is_blank = address
            .as_ref()
            .is_some_and(|it| it.as_str() == "about:blank");
        if is_blank && self.is_leaving.get() {
            return self.close_ended();
        }
        let is_page = address.is_some_and(|it| guard::is_page(&it, self.app.port()));
        let status = view
            .main_resource()
            .and_then(|page| page.response())
            .map_or(0, |response| response.status_code());
        let problem = if !is_blank && !is_page {
            Some("this isn’t Flab’s page".to_owned())
        } else if status == 404 {
            Some("this Flab has no page inside".to_owned())
        } else {
            match engine::pages() {
                Ok(running) => {
                    let mut its = self.processes.borrow_mut();
                    its.retain(|one| running.contains(one));
                    its.extend(self.app.take_new(&running));
                    None
                }
                Err(problem) => Some(problem),
            }
        };
        if let Some(loading) = self.loading.take() {
            let _ = loading.send(problem.map_or(Ok(()), Err));
        } else if let Some(problem) = problem {
            // Nobody waits for it, so it isn't one that the app loaded.
            self.app
                .flab
                .log
                .say(&format!("a page was closed: {problem}"));
            self.view.load_uri("about:blank");
        } else if is_page {
            // Such as "Back to Flab" on the recovery screen.
            let it = self.clone();
            spawn(async move { it.stay_signed_in().await });
        }
    }

    async fn load(&self, address: &str) -> Result<(), String> {
        let _turn = self.app.turn().await;
        self.load_now(address).await
    }

    async fn load_now(&self, address: &str) -> Result<(), String> {
        self.loaded(|| self.view.load_uri(address)).await
    }

    /// A page of Flab's address that nothing was asked for. What WebKit has can depend on the address.
    async fn load_empty(&self, port: u16) -> Result<(), String> {
        let address = format!("http://localhost:{port}/empty");
        self.loaded(|| self.view.load_html("", Some(&address)))
            .await
    }

    async fn loaded(&self, load: impl FnOnce()) -> Result<(), String> {
        let (sender, loaded) = oneshot::channel();
        self.loading.replace(Some(sender));
        load();
        match glib::future_with_timeout(TO_LOAD, loaded).await {
            Ok(Ok(loaded)) => loaded,
            Ok(Err(_)) => Err("another page was loaded".to_owned()),
            Err(_) => Err("Flab’s page didn’t load in time".to_owned()),
        }
    }

    /// Runs one of the scripts above. It is an error if the page goes away meanwhile.
    async fn ask_page(&self, script: &str, values: &[(&str, &str)]) -> Result<bool, String> {
        let given = VariantDict::new(None);
        for (name, value) in values {
            given.insert(name, *value);
        }
        let given: Variant = given.end();
        let answer =
            self.view
                .call_async_javascript_function_future(script, Some(&given), WORLD, None);
        let answer = answer.await.map_err(|error| error.to_string())?;
        Ok(answer.to_boolean())
    }

    /// A page that was opened with a link goes to its place, and stays signed in from then on.
    async fn arrive(self: &Rc<Self>, code: &str) {
        let place = self.shows.place();
        if let Err(problem) = self.sign_in(code, &place).await {
            self.app.flab.log.say(&format!("not signed in: {problem}"));
        }
        self.stay_signed_in().await;
    }

    async fn sign_in(&self, code: &str, to: &str) -> Result<bool, String> {
        self.signs_in.set(true);
        let is_in = self.ask_page(SIGN_IN, &[("code", code), ("to", to)]).await;
        self.signs_in.set(false);
        if let Some(place) = self.wanted.take() {
            self.ask_page(GO, &[("to", &place)]).await?;
        }
        is_in
    }

    /// Has the page go to this address of its own. Nobody waits for a page that is busy or was ended.
    pub fn go_to(self: &Rc<Self>, place: String) {
        if self.signs_in.get() {
            self.wanted.replace(Some(place));
            return;
        }
        let it = self.clone();
        if self.is_ended() {
            self.say_nothing();
            spawn(async move { it.load_again(&place).await });
            return;
        }
        spawn(async move {
            if let Err(problem) = it.ask_page(GO, &[("to", &place)]).await {
                let problem = format!("the page didn’t go to a conversation: {problem}");
                it.app.flab.log.say(&problem);
            }
        });
    }

    /// The key of a page ends after 30 days, or with Flab's database. The person never meets the page
    /// that says so. Returns when the page goes away.
    async fn stay_signed_in(self: &Rc<Self>) {
        while let Ok(true) = self.ask_page(ASKS_TO_SIGN_IN, &[]).await {
            let now = Instant::now();
            let mut before = self.signed_in.take();
            before.retain(|then| now - *then < Duration::from_secs(60));
            let often = before.len() >= SIGN_INS;
            before.push(now);
            self.signed_in.replace(before);
            let again = if often {
                Err("the page doesn’t stay signed in".to_owned())
            } else {
                match code(&self.app).await {
                    Ok(code) => self.sign_in(&code, "").await,
                    Err(problem) => Err(problem),
                }
            };
            if let Err(problem) = again {
                let it = self.clone();
                let text = format!("This window isn’t signed in: {problem}");
                self.say(&text, &["Try again"], move |_| {
                    it.say_nothing();
                    it.signed_in.take();
                    let it = it.clone();
                    spawn(async move { it.stay_signed_in().await });
                });
                return;
            }
        }
    }

    /// Loads Flab's page again, such as in a new process or from another port.
    async fn load_again(self: &Rc<Self>, place: &str) {
        let port = self.app.port();
        self.signs_in.set(true);
        let loaded = match code(&self.app).await {
            Ok(code) => {
                let link = format!("http://localhost:{port}/#sign-in={code}");
                self.load(&link).await
            }
            Err(problem) => Err(problem),
        };
        match loaded {
            Ok(()) => {
                let _ = self.sign_in("", place).await;
                self.stay_signed_in().await;
            }
            Err(problem) => self.has_failed(&format!("Flab’s page didn’t load: {problem}")),
        }
    }

    /// Where the page is, without anything that signs somebody in.
    pub fn here(&self) -> String {
        let address = self.view.uri().and_then(|uri| Url::parse(&uri).ok());
        let place = address.and_then(|url| url.fragment().map(str::to_owned));
        let place = place.filter(|place| !place.starts_with("sign-in="));
        place.unwrap_or_else(|| self.shows.place())
    }

    pub fn start_again(self: &Rc<Self>) {
        self.say_nothing();
        let (it, place) = (self.clone(), self.here());
        spawn(async move { it.load_again(&place).await });
    }

    /// A page asks for a new window. Only what a person just pressed counts.
    fn wants_window(&self, action: &NavigationAction) {
        let request = action.request().and_then(|request| request.uri());
        let Some(url) = request.and_then(|uri| Url::parse(&uri).ok()) else {
            return;
        };
        if !action.is_user_gesture() {
            return;
        }
        let port = self.app.port();
        if guard::is_page(&url, port) && url.path() == "/" {
            let place = url.fragment().unwrap_or_default();
            if !place.starts_with("sign-in=") {
                self.app.open_address(place.to_owned());
            }
        } else if guard::is_outside(&url, port) {
            self.open_outside(&url);
        }
    }

    fn open_outside(&self, url: &Url) {
        let browser = std::env::var_os("FLAB_BROWSER").filter(|browser| !browser.is_empty());
        let browser = browser.unwrap_or_else(|| "xdg-open".into());
        let mut command = self.app.flab.for_others(&browser);
        command.arg(url.as_str());
        command.stdin(Stdio::null());
        match command.stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            // Somebody has to take note of its end.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(error) => {
                let text = format!("Couldn’t start {}: {error}", browser.display());
                self.has_failed(&text);
            }
        }
    }

    /// Asks the page again and again, one question at a time, for as long as there is a window.
    async fn watch(window: Weak<Self>) {
        loop {
            glib::timeout_future(TO_LOOK).await;
            let Some(it) = window.upgrade().filter(|it| !it.is_closed.get()) else {
                return;
            };
            match it.asked.get() {
                None => it.ask_whether_it_answers(),
                Some(then) if then.elapsed() >= TO_ANSWER && !it.has_dialog.get() => {
                    if !it.hangs.replace(true) {
                        it.say_that_it_hangs();
                    }
                }
                Some(_) => {}
            }
        }
    }

    fn ask_whether_it_answers(self: &Rc<Self>) {
        let question = self.question.get() + 1;
        self.question.set(question);
        self.asked.set(Some(Instant::now()));
        let it = self.clone();
        spawn(async move {
            // An error is an answer too: the page went away.
            let _ = it.ask_page("return true", &[]).await;
            if it.question.get() == question {
                it.forget_the_silence();
                if it.is_said.get() {
                    it.say_nothing();
                }
            }
        });
    }

    /// It answered, or it is gone.
    fn forget_the_silence(&self) {
        self.asked.set(None);
        self.hangs.set(false);
        self.has_dialog.set(false);
    }

    /// Ends the process of the page, and with it the tool that keeps it busy.
    fn end_the_page(&self) {
        self.question.set(self.question.get() + 1);
        self.forget_the_silence();
        self.processes.take();
        self.view.terminate_web_process();
    }

    fn is_ended(&self) -> bool {
        self.processes.borrow().is_empty()
    }

    pub fn has(&self, process: Process) -> bool {
        self.processes.borrow().contains(&process)
    }

    /// Ends the page, because it takes too much memory.
    pub fn took_too_much(self: &Rc<Self>) {
        if !self.is_ended() {
            self.end_the_page();
            self.say_that_it_took_too_much();
        }
    }

    fn say_that_it_took_too_much(self: &Rc<Self>) {
        self.app.flab.log.say("a page took too much memory");
        let (text, buttons) = if self.is_again() {
            (
                format!(
                    "A tool used too much memory again, so Flab stopped this page. {IN_RECOVERY}"
                ),
                &["Open the recovery screen", "Start this window again"][..],
            )
        } else {
            (
                "A tool used too much memory, so Flab stopped this page before your computer ran \
                 out of it. What the agents do goes on."
                    .to_owned(),
                &["Start this window again"][..],
            )
        };
        let it = self.clone();
        self.say(&text, buttons, move |pressed| {
            it.say_nothing();
            if buttons.len() == 2 && pressed == 0 {
                it.recover();
            } else {
                it.end_and_start_again();
            }
        });
    }

    /// Whether the page was started again a short time ago.
    fn is_again(&self) -> bool {
        let recently = |then: Instant| then.elapsed() < IN_A_ROW;
        self.restarted.get().is_some_and(recently)
    }

    fn end_and_start_again(self: &Rc<Self>) {
        self.restarted.set(Some(Instant::now()));
        let place = self.here();
        self.end_the_page();
        let it = self.clone();
        spawn(async move { it.load_again(&place).await });
    }

    fn say_that_it_hangs(self: &Rc<Self>) {
        let is_again = self.is_again();
        let (text, buttons) = if is_again {
            (
                format!(
                    "A tool keeps Flab busy again, so this window doesn’t answer. {IN_RECOVERY}"
                ),
                &[
                    "Open the recovery screen",
                    "Wait",
                    "Start this window again",
                ][..],
            )
        } else {
            (
                "A tool keeps Flab busy, so this window doesn’t answer. What the agents do goes \
                 on. Starting the window again drops what you typed and didn’t send."
                    .to_owned(),
                &["Wait", "Start this window again"][..],
            )
        };
        let it = self.clone();
        self.say(&text, buttons, move |pressed| {
            it.say_nothing();
            match pressed + usize::from(!is_again) {
                0 => it.recover(),
                1 => {
                    let it = it.clone();
                    spawn(async move {
                        glib::timeout_future(TO_WAIT).await;
                        let is_free = it.bar.borrow().is_none() && !it.is_closed.get();
                        if is_free && it.hangs.get() {
                            it.say_that_it_hangs();
                        }
                    });
                }
                _ => it.end_and_start_again(),
            }
        });
        self.is_said.set(true);
    }

    /// The recovery screen has no script and shows no tool, so nothing can hang there.
    fn recover(self: &Rc<Self>) {
        self.restarted.set(None);
        self.end_the_page();
        let it = self.clone();
        spawn(async move {
            let address = format!("http://localhost:{}/recovery", it.app.port());
            let opened = async {
                let code = code(&it.app).await?;
                it.load(&address).await?;
                it.ask_page(SIGN_IN_TO_RECOVERY, &[("code", &code)]).await
            };
            if let Err(problem) = opened.await {
                // The form went away with the page that it was on.
                let there = it.view.uri().is_some_and(|uri| uri.ends_with("/recovery"));
                if !there {
                    it.has_failed(&format!("The recovery screen didn’t load: {problem}"));
                }
            }
        });
    }

    fn has_crashed(self: &Rc<Self>) {
        self.has_failed("The page of this window ended unexpectedly. What the agents do goes on.");
    }

    fn has_failed(&self, text: &str) {
        if let Some(it) = self.app.window_of(self) {
            let window = it.clone();
            it.say(text, &["Start this window again"], move |_| {
                window.start_again();
            });
        }
    }

    /// Says something at the top of the window, in place of what was said there before.
    pub fn say(&self, text: &str, buttons: &[&str], pressed: impl Fn(usize) + 'static) {
        self.say_nothing();
        #[cfg(feature = "automation")]
        let pressed = engine::automation::press(buttons.len(), pressed);
        let bar = notice::bar(&self.shell, text, buttons, pressed);
        self.bar.replace(Some(bar));
    }

    pub fn say_nothing(&self) {
        self.is_said.set(false);
        if let Some(bar) = self.bar.take() {
            // Not from inside of its own button.
            glib::idle_add_local_once(move || {
                if let Some(all) = bar
                    .parent()
                    .and_then(|all| all.downcast::<gtk::Container>().ok())
                {
                    all.remove(&bar);
                }
            });
        }
    }

    /// As far as the desktop allows it. `token` is what the desktop gave to whoever asks.
    pub fn to_front(&self, token: Option<&str>) {
        let _ = self.tauri.unminimize();
        let _ = self.tauri.show();
        if let Some(token) = token {
            self.shell.set_startup_id(token);
        }
        // X11 lets a window come forward with the time of something recent.
        let window = self.shell.window();
        let time = window.and_then(|window| window.downcast::<X11Window>().ok());
        let time = time.map_or(0, |window| gdkx11::x11_get_server_time(&window));
        self.shell.present_with_time(time);
    }

    pub async fn wants_to_close(self: Rc<Self>) {
        // A second press while the page makes up its mind changes nothing. One while the end of the
        // day runs closes the window now.
        if self.is_closing.replace(true) && !self.app.end_of_day_runs() {
            return;
        }
        if !self.app.may_close(&self).await {
            self.is_closing.set(false);
            return;
        }
        if self.hangs.get() || self.is_ended() {
            return self.close_ended();
        }
        self.asks_to_stay.set(false);
        self.is_leaving.set(true);
        // The page asks first if there is something that wasn't sent.
        self.view.load_uri("about:blank");
        glib::timeout_future(TO_LET_GO).await;
        if self.asks_to_stay.get() {
            self.is_closing.set(false);
        } else {
            self.close_ended();
        }
    }

    /// Ends the process of the page first. WebKit would let one that is still at work go on for ten
    /// seconds, and nobody would see how much memory it takes.
    fn close_ended(self: &Rc<Self>) {
        if !self.is_closed.get() {
            self.end_the_page();
            self.close_now();
        }
    }

    fn close_now(self: &Rc<Self>) {
        if !self.is_closed.replace(true) {
            // Not from inside of a signal of the view.
            let it = self.clone();
            glib::idle_add_local_once(move || {
                let _ = it.tauri.destroy();
                it.app.closed(&it);
            });
        }
    }
}

async fn code(app: &Rc<App>) -> Result<String, String> {
    let (flab, port) = (app.flab.clone(), app.port());
    aside(move || flab.code(port)).await?
}
