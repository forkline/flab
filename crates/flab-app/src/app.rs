//! All windows, the Flab that they show, and who asks for another one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use flab_local::app::{Claim, ConversationId, Reply, Wish};
use flab_local::serving;
use gtk::gio;
use gtk::glib::{self, MainContext, Priority};
use tauri::AppHandle;

use crate::engine::{self, Engine};
use crate::memory::{self, Process};
use crate::server::{Flab, Server};
use crate::window::{Shows, Window};
use crate::{notice, report};

/// A Flab that somebody else runs, such as a service, can start again by itself.
const GRACE: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_secs(1);
/// For a process with gigabytes.
const TO_END: Duration = Duration::from_secs(2);

pub struct App {
    pub tauri: AppHandle,
    pub flab: Flab,
    pub engine: Engine,
    server: RefCell<Server>,
    windows: RefCell<Vec<Rc<Window>>>,
    /// The processes of pages that a window has taken for its own.
    processes: RefCell<Vec<Process>>,
    /// Whether WebKit is starting a process for a window.
    begins: Cell<bool>,
    claim: Arc<Claim>,
    /// How many windows there were, for their names.
    opened: Cell<usize>,
    /// Flab has ended and nobody started it again yet.
    is_gone: Cell<bool>,
    end_of_day_runs: Cell<bool>,
    /// Told to `flab eod` if somebody doesn't want to wait for it.
    end_of_day_stops: Arc<AtomicBool>,
    leaving: Cell<bool>,
}

// GTK and WebKit have one thread, and what comes from others finds the app here.
thread_local!(static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) });

fn app() -> Option<Rc<App>> {
    APP.with_borrow(Clone::clone)
}

/// See [`App::turn`]. It ends when this goes.
pub struct Turn(Rc<App>);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.begins.set(false);
    }
}

/// A conversation is shown in the window without a folder, unless another one has it open.
fn window_for(wish: &Wish) -> Shows {
    match &wish.folder {
        Some(folder) if wish.conversation.is_none() => Shows::Folder(folder.clone()),
        _ => Shows::Plain,
    }
}

pub fn spawn(work: impl Future<Output = ()> + 'static) {
    MainContext::default().spawn_local(work);
}

/// For what waits for another program or the disk.
pub async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let done = gio::spawn_blocking(work).await;
    done.map_err(|_| "something went wrong inside the app".to_owned())
}

impl App {
    pub fn begin(
        tauri: AppHandle,
        flab: Flab,
        server: Server,
        engine: Engine,
        claim: Arc<Claim>,
        wish: Wish,
    ) {
        let app = Rc::new(Self {
            tauri,
            flab,
            engine,
            server: RefCell::new(server),
            windows: RefCell::default(),
            processes: RefCell::default(),
            begins: Cell::new(false),
            claim,
            opened: Cell::new(0),
            is_gone: Cell::new(false),
            end_of_day_runs: Cell::new(false),
            end_of_day_stops: Arc::default(),
            leaving: Cell::new(false),
        });
        APP.set(Some(app.clone()));
        app.watch_server();
        memory::watch_app(|| engine::pages().unwrap_or_default(), Self::took_too_much);
        spawn(async move {
            match app.open(window_for(&wish)).await {
                Ok(window) => {
                    app.lead(&window, wish.conversation);
                    report(&Reply::Opened { port: app.port() });
                    app.quiet();
                    app.listen();
                }
                Err(problem) => {
                    report(&Reply::Problem(problem));
                    app.end(1).await;
                }
            }
        });
    }

    pub fn port(&self) -> u16 {
        self.server.borrow().port
    }

    pub fn next_name(&self) -> String {
        self.opened.set(self.opened.get() + 1);
        format!("window-{}", self.opened.get())
    }

    /// `flab` has its answer and is gone, so from now on all that is printed goes to the log.
    fn quiet(&self) {
        let Ok((writer, _)) = self.flab.log.pipe() else {
            return;
        };
        let _ = rustix::stdio::dup2_stdout(&writer);
        let _ = rustix::stdio::dup2_stderr(&writer);
    }

    /// The window as it is kept here. A closed one isn't any more.
    pub fn window_of(&self, window: &Window) -> Option<Rc<Window>> {
        let windows = self.windows.borrow();
        windows
            .iter()
            .find(|one| std::ptr::eq(&***one, window))
            .cloned()
    }

    /// Somebody wants to close the window with this name.
    pub fn close(name: &str) {
        let windows = app().map(|app| app.windows.borrow().clone());
        let window = windows.into_iter().flatten().find(|one| one.name() == name);
        if let Some(window) = window {
            spawn(window.wants_to_close());
        }
    }

    async fn open(self: &Rc<Self>, shows: Shows) -> Result<Rc<Window>, String> {
        let window = Window::open(self, shows).await?;
        self.windows.borrow_mut().push(window.clone());
        Ok(window)
    }

    /// WebKit doesn't say which process belongs to a window. So the windows load their pages one after
    /// the other, and a new process is that of the window whose page comes up.
    pub async fn turn(self: &Rc<Self>) -> Turn {
        while self.begins.replace(true) {
            glib::timeout_future(Duration::from_millis(10)).await;
        }
        Turn(self.clone())
    }

    /// Those of all the `running` processes that no window has yet. From now on they are watched.
    pub fn take_new(&self, running: &[Process]) -> Vec<Process> {
        let mut known = self.processes.borrow_mut();
        known.retain(|one| running.contains(one));
        let new = running.iter().filter(|one| !known.contains(one)).copied();
        let new: Vec<_> = new.collect();
        for process in &new {
            let process = *process;
            memory::watch(process, move || Self::took_too_much(process));
        }
        known.extend(&new);
        new
    }

    /// The page of this process takes too much memory. From any thread.
    fn took_too_much(process: Process) {
        // Before what WebKit has to tell, because that may be what takes the memory.
        MainContext::default().invoke_with_priority(Priority::HIGH, move || {
            let Some(app) = app() else { return };
            let windows = app.windows.borrow().clone();
            let (its, others): (Vec<_>, Vec<_>) =
                windows.into_iter().partition(|window| window.has(process));
            for window in &its {
                window.took_too_much();
            }
            // A page can move to another process while a window opens, and then the wrong window can
            // have it. The memory goes first.
            spawn(async move {
                if !its.is_empty() {
                    glib::timeout_future(TO_END).await;
                }
                if process.runs() {
                    others.iter().for_each(Window::took_too_much);
                }
            });
        });
    }

    /// For an address of Flab that a page opens in a new window.
    pub fn open_address(self: &Rc<Self>, place: String) {
        let app = self.clone();
        spawn(async move {
            if let Err(problem) = app.open(Shows::Address(place)).await {
                app.flab.log.say(&format!("no new window: {problem}"));
            }
        });
    }

    /// Hears those who ask for a window, one after the other.
    fn listen(&self) {
        let claim = self.claim.clone();
        let log = self.flab.log.clone();
        thread::spawn(move || {
            loop {
                let (wish, asked) = match claim.next() {
                    Ok(next) => next,
                    Err(error) => {
                        log.say(&format!("nobody can ask for a window: {error}"));
                        thread::sleep(Duration::from_secs(1));
                        continue;
                    }
                };
                let (sender, reply) = mpsc::channel();
                MainContext::default().invoke(move || {
                    let Some(app) = app().filter(|app| !app.leaving.get()) else {
                        return;
                    };
                    spawn(async move {
                        let _ = sender.send(app.show(wish).await);
                    });
                });
                // Without an answer, whoever asked finds out that the app is ending, and starts it
                // again.
                if let Ok(reply) = reply.recv() {
                    asked.answer(&reply);
                }
            }
        });
    }

    fn window_that(&self, shows: &Shows) -> Option<Rc<Window>> {
        let windows = self.windows.borrow();
        windows.iter().find(|one| one.shows == *shows).cloned()
    }

    async fn show(self: &Rc<Self>, wish: Wish) -> Reply {
        let token = wish.token.as_deref();
        let port = self.port();
        if let Some(conversation) = &wish.conversation {
            let windows = self.windows.borrow();
            let has_it = windows
                .iter()
                .find(|one| conversation.is_at(&one.here()))
                .cloned();
            drop(windows);
            if let Some(window) = has_it {
                window.to_front(token);
                return Reply::Focused { port };
            }
        }
        let shows = window_for(&wish);
        let (window, reply) = match self.window_that(&shows) {
            Some(window) => (window, Reply::Focused { port }),
            None => match self.open(shows).await {
                Ok(window) => (window, Reply::Opened { port }),
                Err(problem) => return Reply::Problem(problem),
            },
        };
        window.to_front(token);
        self.lead(&window, wish.conversation);
        reply
    }

    /// To the conversation, if somebody asked for one. One that this Flab doesn't have changes nothing
    /// on the page.
    fn lead(&self, window: &Rc<Window>, conversation: Option<ConversationId>) {
        let known = conversation.filter(|it| it.is_in(&self.flab.data));
        if let Some(conversation) = known {
            window.go_to(conversation.place());
        }
    }

    /// Waits for the end of the Flab that is shown, whoever started it. The page may reach its port
    /// from now on, and no longer than that Flab has it.
    fn watch_server(&self) {
        let running = serving::on_port(&self.flab.data, self.port());
        let running = running.ok().flatten();
        if running.is_some() {
            self.engine.only_reach(self.port());
        }
        thread::spawn(move || {
            while let Some(Err(_)) = running.as_ref().map(serving::Running::wait) {
                thread::sleep(LOOK);
            }
            MainContext::default().invoke(|| {
                if let Some(app) = app().filter(|app| !app.leaving.get()) {
                    // At once: whoever has the port next could keep a connection.
                    app.engine.reach_nothing();
                    spawn(app.server_is_gone());
                }
            });
        });
    }

    async fn server_is_gone(self: Rc<Self>) {
        self.is_gone.set(true);
        let own = self.server.borrow_mut().own.take();
        let text = if let Some(own) = own {
            let why = aside(move || own.stop()).await.unwrap_or_default();
            self.flab.log.say(&format!("Flab ended by itself: {why}"));
            "Flab stopped unexpectedly. Runs and conversations go on without it."
        } else {
            glib::timeout_future(GRACE).await;
            "Flab was stopped. Runs and conversations go on without it."
        };
        let mut is_said = false;
        // Until somebody starts it, here or elsewhere.
        while self.is_gone.get() && !self.leaving.get() {
            let ports = serving::ports(&self.flab.data).unwrap_or_default();
            if ports.contains(&self.port()) {
                return self.server_is_back(None);
            }
            if !is_said {
                is_said = true;
                for window in self.windows.borrow().iter() {
                    self.offer_to_start(window, text);
                }
            }
            glib::timeout_future(LOOK).await;
        }
    }

    fn offer_to_start(self: &Rc<Self>, window: &Rc<Window>, text: &str) {
        let app = self.clone();
        window.say(text, &["Start it again"], move |_| {
            let app = app.clone();
            spawn(async move { app.start_server().await });
        });
    }

    async fn start_server(self: Rc<Self>) {
        for window in self.windows.borrow().iter() {
            window.say("Starting Flab…", &[], |_| {});
        }
        let (flab, port) = (self.flab.clone(), self.port());
        // The page belongs to its port. Another program can have it by now.
        let started = aside(move || {
            let server = flab.find_or_start(Some(port));
            server.or_else(|_| flab.find_or_start(None))
        });
        match started.await.and_then(|started| started) {
            Ok(server) => self.server_is_back(Some(server)),
            Err(problem) => {
                let text = format!("Flab didn’t start: {problem}");
                for window in self.windows.borrow().iter() {
                    self.offer_to_start(window, &text);
                }
            }
        }
    }

    fn server_is_back(self: &Rc<Self>, server: Option<Server>) {
        let before = self.port();
        if let Some(server) = server {
            self.server.replace(server);
        }
        self.is_gone.set(false);
        self.watch_server();
        for window in self.windows.borrow().iter() {
            window.say_nothing();
            // Otherwise the page finds Flab again by itself, with all that is typed in it.
            if before != self.port() {
                window.start_again();
            }
        }
    }

    /// Whether a window may close. The last one asks about the end of the day first, if Flab ends with
    /// it, as Ctrl+C does in a terminal.
    pub async fn may_close(self: &Rc<Self>, window: &Rc<Window>) -> bool {
        let ends_flab = self.windows.borrow().len() == 1 && self.server.borrow().own.is_some();
        // Somebody who closes it a second time doesn't want to wait.
        if !ends_flab || self.end_of_day_runs.get() {
            return true;
        }
        let flab = self.flab.clone();
        if !aside(move || flab.end_of_day_is_due())
            .await
            .unwrap_or(false)
        {
            return true;
        }
        let answer = notice::ask(
            &window.shell,
            "eod hasn’t run today",
            "Run your end of the day before Flab stops? The window closes when it is done.",
            &["Run it first", "Close without it", "Stay here"],
        );
        match answer.await {
            Some(0) => {}
            Some(1) => return true,
            _ => return false,
        }
        self.end_of_day_runs.set(true);
        window.say(
            "eod works. Flab closes when it is done. What it asks is under “Needs you”. To close \
             now, close the window again.",
            &[],
            |_| {},
        );
        let (flab, stops) = (self.flab.clone(), self.end_of_day_stops.clone());
        let done = aside(move || flab.run_end_of_day(&stops)).await;
        if !self.end_of_day_runs.replace(false) || self.leaving.get() {
            return false;
        }
        match done.and_then(|done| done) {
            Ok(()) => {
                window.say_nothing();
                true
            }
            Err(why) => {
                let it = window.clone();
                let text = format!("eod didn’t finish: {why}");
                window.say(&text, &["OK"], move |_| it.say_nothing());
                false
            }
        }
    }

    pub fn end_of_day_runs(&self) -> bool {
        self.end_of_day_runs.get()
    }

    pub fn closed(self: &Rc<Self>, window: &Rc<Window>) {
        self.windows
            .borrow_mut()
            .retain(|one| !Rc::ptr_eq(one, window));
        if self.windows.borrow().is_empty() {
            let app = self.clone();
            spawn(async move { app.end(0).await });
        }
    }

    /// Ends the app's own Flab, and no other, and then the app.
    async fn end(&self, code: i32) {
        self.leaving.set(true);
        self.end_of_day_stops.store(true, Ordering::Relaxed);
        while self.end_of_day_runs.get() {
            glib::timeout_future(Duration::from_millis(20)).await;
        }
        let own = self.server.borrow_mut().own.take();
        if let Some(own) = own {
            let _ = aside(move || own.stop()).await;
        }
        self.claim.close();
        self.tauri.exit(code);
    }
}
