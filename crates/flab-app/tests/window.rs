//! The real window with a real Flab, on a screen of its own that nobody sees (Xvfb), and with a page
//! of the tests in place of Flab's. It tells what it saw in its title. And the real folder dialog that
//! Flab has `flab-app` show, on such a screen too.
//!
//! Each test is left out, with a message, where something that it needs is missing. What needs a
//! network of its own or ends a process that isn't a child is in
//! `docs/experiments/0083-is-a-tool-contained-in-flabs-window.md` instead.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use flab_local::app::{Place, Reply, Wish};
use tempfile::TempDir;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, ImageFormat, InputFocus,
    KEY_PRESS_EVENT, KEY_RELEASE_EVENT, MapState,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// The same `flab` with the page of the tests. A script that a test wrote would be busy for as long as
/// another test starts a program.
const WITH_PAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/flab-with-page.sh");

/// It signs in as far as the app can see, and shows where it is.
const PAGE: &str = r"
const say = () => { document.title = `${count} at ${location.hash || 'home'}` }
let count = 0
const read = () => {
  if (!location.hash.startsWith('#sign-in=')) return say()
  history.replaceState(null, '', '/')
  count++
  document.getElementById('sign-in')?.remove()
  say()
}
read()
addEventListener('hashchange', read)
if (location.port) setTimeout(async () => {
  if (location.hash.endsWith('signed-out') && count === 1) {
    document.body.append(Object.assign(document.createElement('h1'), { id: 'sign-in' }))
  }
  if (location.hash.endsWith('stranger')) await meetStranger()
  if (location.hash.endsWith('loops')) for (const end = Date.now() + 9000; Date.now() < end; );
  if (location.hash.endsWith('floods')) for (let i = 0; i < 400_000; i++) postMessage('x'.repeat(200) + i)
  if (location.hash.endsWith('looks-around')) document.title = await lookAround()
  if (location.hash.endsWith('types-in-a-frame')) typeInAFrame()
}, 1000)
// As Flab's page: it asks whoever has the port, without anything secret, and sends a pass only once
// Flab has answered. Only a stranger says 200 to such a question.
async function meetStranger() {
  let asked = 0
  let gone = 0
  for (;;) {
    const answer = await fetch('/api/here', { method: 'POST', credentials: 'omit', body: '{}' })
      .then((answer) => answer.status, () => 0)
    asked++
    if (answer === 0 || answer === 200) gone++
    else if (gone > 0) break
    document.title = gone > 9 ? 'missed Flab' : 'asks'
    await new Promise((next) => setTimeout(next, 50))
  }
  for (let i = 0; i < 5; i++) {
    const headers = { authorization: 'Bearer the-pass' }
    await fetch('/api/events?' + i, { headers }).catch(() => {})
  }
  document.title = 'sent its pass'
}
// As somebody who writes in a tool. Flab's page asks the same of its document.
function typeInAFrame() {
  const frame = document.body.appendChild(document.createElement('iframe'))
  const there = frame.contentDocument
  there.body.appendChild(there.createElement('input')).focus()
  setInterval(() => {
    const who = document.activeElement?.tagName
    document.title = `${who} ${document.hasFocus() ? 'has' : 'is without'} the keyboard`
  }, 100)
}
async function lookAround() {
  const found = []
  try { window.webkit.messageHandlers.ipc.postMessage('{}'); found.push('ipc') } catch {}
  for (const name of ['webkit', 'ipc', '__TAURI__', '__TAURI_INTERNALS__', 'RTCPeerConnection'])
    if (name in window) found.push(name)
  for (const kind of ['webgl', 'webgl2'])
    if (document.createElement('canvas').getContext(kind)) found.push(kind)
  const port = Number(location.port) + 1
  for (const to of ['tauri://localhost/', 'http://tauri.localhost/', 'ipc://localhost/x',
    'file:///etc/passwd', 'data:text/html,x', `http://localhost:${port}/`, 'http://example.invalid/',
    // WebKit takes such a name for good, and the app can't read it.
    `http://xn--0t.localhost:${port}/`]) {
    // An older WebKit can't read that name either, and throws right here.
    try { location.href = to } catch (error) { if (error.name !== 'SyntaxError') throw error }
    await new Promise((next) => setTimeout(next, 150))
  }
  if (window.open('http://example.invalid/')) found.push('a window')
  return `found ${found.join(', ') || 'nothing'}`
}
";

struct Bench {
    dir: TempDir,
    flab: PathBuf,
    _screen: Child,
    display: String,
}

/// The screen ends with the test, and every window on it.
impl Drop for Bench {
    fn drop(&mut self) {
        let _ = self._screen.kill();
        let _ = self._screen.wait();
    }
}

impl Bench {
    /// Nothing if this computer can't show a window for a test.
    fn new() -> Option<Self> {
        let flab = Path::new(env!("CARGO_BIN_EXE_flab-app")).with_file_name("flab");
        let left_out = |why: &str| {
            eprintln!("left out: {why}");
            None
        };
        if !flab.exists() {
            return left_out("`flab` isn't built. `just test` builds it");
        }
        let quiet = |command: &mut Command| {
            let command = command.stdin(Stdio::null()).stdout(Stdio::null());
            command.stderr(Stdio::null()).status()
        };
        let mut can = Command::new("bwrap");
        can.args(["--unshare-user", "--ro-bind", "/", "/", "true"]);
        if !quiet(&mut can).is_ok_and(|ended| ended.success()) {
            return left_out("`bwrap` can't make a sandbox here");
        }
        let mut screen = Command::new("Xvfb");
        // It otherwise resets when its last client goes, and whoever connects just then is cut off.
        screen.args([
            "-noreset",
            "-displayfd",
            "1",
            "-screen",
            "0",
            "1600x1000x24",
        ]);
        screen.args(["-nolisten", "tcp"]).stdin(Stdio::null());
        let screen = screen.stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let Ok(mut screen) = screen else {
            return left_out("`Xvfb` isn't here");
        };
        let mut number = String::new();
        let mut said = BufReader::new(screen.stdout.take().unwrap());
        said.read_line(&mut number).unwrap();
        let bench = Self {
            dir: tempfile::tempdir().unwrap(),
            flab,
            _screen: screen,
            display: format!(":{}", number.trim()),
        };
        for (name, text) in [
            (
                "ui/shell/dist/index.html",
                "<!doctype html><title>x</title><body style=background:#0f0><script src=page.js></script>",
            ),
            ("ui/shell/dist/page.js", PAGE),
        ] {
            let path = bench.path(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        for name in ["home", "running", "data"] {
            let mut private = fs::DirBuilder::new();
            private.mode(0o700).create(bench.path(name)).unwrap();
        }
        Some(bench)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join(name)
    }

    /// Without anything of whoever runs the tests: no desktop, no message bus and no folders.
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command.env_clear().current_dir(self.path("home"));
        for name in ["PATH", "LANG"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        // Nobody listens there. WebKit's sandbox wants the folder to exist.
        let bus = format!("unix:path={}", self.path("running/bus").display());
        command
            .env("HOME", self.path("home"))
            .env("FLAB_DATA_DIR", self.path("data"))
            .env("XDG_RUNTIME_DIR", self.path("running"))
            .env("DBUS_SESSION_BUS_ADDRESS", bus)
            .env("DISPLAY", &self.display)
            .env("GDK_BACKEND", "x11")
            .env("FLAB_APP", env!("CARGO_BIN_EXE_flab-app"))
            .env("FLAB_BROWSER", self.path("no-browser"))
            .env("FLAB_CLAUDE", "")
            .env("FLAB_TEST_UI", self.path("ui"))
            .env("FLAB_TEST_REAL", &self.flab)
            .stdin(Stdio::null());
        command
    }

    /// `flab` with these arguments. A window opens, or an open one is asked for.
    fn flab(&self, args: &[&str]) -> String {
        let output = self.command(&self.flab).args(args).output().unwrap();
        let complaints = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{complaints}");
        assert_eq!(complaints, "", "{}", self.log());
        String::from_utf8(output.stdout).unwrap()
    }

    /// The app itself, with the Flab of its own.
    fn app(&self) -> Command {
        let mut command = self.command(Path::new(env!("CARGO_BIN_EXE_flab-app")));
        command.arg("--flab").arg(WITH_PAGE);
        command.arg("--data").arg(self.path("data"));
        command.env("XDG_CACHE_HOME", self.path("data/app/cache"));
        command.stdout(Stdio::piped()).stderr(Stdio::null());
        command
    }

    fn serve(&self) -> Serve {
        self.serve_on(0)
    }

    fn serve_on(&self, port: u16) -> Serve {
        let mut command = self.command(Path::new(WITH_PAGE));
        command.args(["serve", "--until-stdin-closes", "--json"]);
        command.arg(format!("--port={port}"));
        let serve = command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = serve.spawn().unwrap();
        let said = first_line(&mut child);
        let stdin = child.stdin.take();
        let port = said.split("127.0.0.1:").nth(1);
        let port = port.and_then(|port| port.split('"').next()?.parse().ok());
        let port = port.unwrap_or_else(|| panic!("{said}"));
        Serve { child, stdin, port }
    }

    fn log(&self) -> String {
        fs::read_to_string(self.path("data/app/log")).unwrap_or_default()
    }

    /// The titles of all windows that are shown, with their numbers.
    fn windows(&self) -> Vec<(u32, String)> {
        let (x, screen) = RustConnection::connect(Some(&self.display)).unwrap();
        let root = x.setup().roots[screen].root;
        let mut found = Vec::new();
        for window in x.query_tree(root).unwrap().reply().unwrap().children {
            // One can go away in between.
            let about = x.get_window_attributes(window).unwrap().reply();
            let title = x.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 1000);
            if let (Ok(about), Ok(title)) = (about, title.unwrap().reply())
                && about.map_state == MapState::VIEWABLE
                && !about.override_redirect
            {
                found.push((window, String::from_utf8_lossy(&title.value).into_owned()));
            }
        }
        found
    }

    /// Whether the page is what is at the top of the only window, and not a bar of the app. Nothing
    /// while there isn't one window that can be looked at, so a caller waits.
    fn page_is_at_the_top(&self) -> Option<bool> {
        let (x, _) = RustConnection::connect(Some(&self.display)).unwrap();
        let [(window, _)] = self.windows()[..] else {
            return None;
        };
        let image = x.get_image(ImageFormat::Z_PIXMAP, window, 4, 4, 1, 1, !0);
        // Blue, green and red. The page of the tests is green.
        Some(image.unwrap().reply().ok()?.data[..3] == [0, 255, 0])
    }

    fn until_page(&self) {
        let what = || format!("the page: {:?}\n{}", self.windows(), self.log());
        until(|| self.page_is_at_the_top() == Some(true), what);
    }

    fn until_bar(&self) {
        let what = || format!("the bar: {:?}\n{}", self.windows(), self.log());
        until(|| self.page_is_at_the_top() == Some(false), what);
    }

    fn until_titled(&self, all: &[&str]) {
        let titled = || {
            let windows = self.windows();
            let mut titles: Vec<_> = windows.iter().map(|(_, title)| title.as_str()).collect();
            titles.sort_unstable();
            titles == all
        };
        until(titled, || {
            format!("{all:?}, not {:?}\n{}", self.windows(), self.log())
        });
    }

    /// Presses this key with the pointer on the window, as a person would.
    fn press(&self, window: u32, key: u32) {
        let (x, _) = RustConnection::connect(Some(&self.display)).unwrap();
        x.warp_pointer(x11rb::NONE, window, 0, 0, 0, 0, 600, 400)
            .unwrap();
        let (first, last) = (x.setup().min_keycode, x.setup().max_keycode);
        let map = x.get_keyboard_mapping(first, last - first + 1).unwrap();
        let map = map.reply().unwrap();
        let each = usize::from(map.keysyms_per_keycode);
        let at = map.keysyms.chunks(each).position(|of| of[0] == key);
        let code = first + u8::try_from(at.expect("a key for it")).unwrap();
        for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
            x.xtest_fake_input(kind, code, 0, x11rb::NONE, 0, 0, 0)
                .unwrap();
        }
        // Waits until the screen has all of it.
        x.get_input_focus().unwrap().reply().unwrap();
    }

    /// Gives the keyboard to this window, or takes it from all of them.
    fn focus(&self, window: Option<u32>) {
        let (x, _) = RustConnection::connect(Some(&self.display)).unwrap();
        let window = window.unwrap_or(x11rb::NONE);
        x.set_input_focus(InputFocus::NONE, window, x11rb::CURRENT_TIME)
            .unwrap();
        x.get_input_focus().unwrap().reply().unwrap();
    }

    /// Asks the running app for this conversation, as Flab does after a press on a notification.
    fn ask_for(&self, conversation: &str) -> Reply {
        let wish = Wish {
            conversation: Some(conversation.to_owned().try_into().unwrap()),
            ..Wish::default()
        };
        let place = Place::new(&self.path("data")).unwrap();
        place.ask(&wish).unwrap().expect("a running app")
    }

    /// The folder dialog, if it is shown.
    fn dialog(&self) -> Option<u32> {
        let windows = self.windows().into_iter();
        let mut dialogs = windows.filter(|(_, title)| title == "Choose a folder for Flab");
        dialogs.next().map(|(window, _)| window)
    }

    fn until_dialog(&self) -> u32 {
        let what = || format!("the dialog: {:?}", self.windows());
        until(|| self.dialog().is_some(), what);
        self.dialog().unwrap()
    }

    /// As a desktop does it when somebody presses the cross.
    fn close(&self, window: u32) {
        let (x, _) = RustConnection::connect(Some(&self.display)).unwrap();
        let atom = |name: &[u8]| x.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let (kind, delete) = (atom(b"WM_PROTOCOLS"), atom(b"WM_DELETE_WINDOW"));
        let message = ClientMessageEvent::new(32, window, kind, [delete, 0, 0, 0, 0]);
        x.send_event(false, window, EventMask::NO_EVENT, message)
            .unwrap();
        // Waits until the screen has it: a connection that closes first can take it along.
        x.get_input_focus().unwrap().reply().unwrap();
    }

    /// As a desktop does it when somebody presses the cross.
    fn close_all(&self) {
        let (x, _) = RustConnection::connect(Some(&self.display)).unwrap();
        let atom = |name: &[u8]| x.intern_atom(false, name).unwrap().reply().unwrap().atom;
        let (kind, delete) = (atom(b"WM_PROTOCOLS"), atom(b"WM_DELETE_WINDOW"));
        for (window, _) in self.windows() {
            let message = ClientMessageEvent::new(32, window, kind, [delete, 0, 0, 0, 0]);
            x.send_event(false, window, EventMask::NO_EVENT, message)
                .unwrap();
        }
        x.flush().unwrap();
        let socket = self.path("data/app/socket");
        until(
            || !socket.exists(),
            || format!("the app to end\n{}", self.log()),
        );
    }
}

/// A Flab that the app didn't start.
struct Serve {
    child: Child,
    stdin: Option<ChildStdin>,
    port: u16,
}

/// How long one read of an answer of Flab may take. An empty line comes sooner than that while a
/// dialog is open.
const TO_ANSWER: Duration = Duration::from_secs(30);

/// What Flab answers a page of its own, as the text of the answer.
fn post(port: u16, path: &str, key: &str, body: &str) -> String {
    let host = format!("localhost:{port}");
    let mut request = format!("POST {path} HTTP/1.1\r\nHost: {host}\r\nOrigin: http://{host}\r\n");
    if !key.is_empty() {
        request += &format!("Authorization: Bearer {key}\r\n");
    }
    request += "Connection: close\r\nContent-Type: application/json\r\n";
    request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.set_read_timeout(Some(TO_ANSWER)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("an answer");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    let (_, body) = answer.split_once("\r\n\r\n").unwrap();
    // One object, with what keeps the connection around it.
    let (from, to) = (body.find('{').unwrap(), body.rfind('}').unwrap());
    body[from..=to].to_owned()
}

/// Another program on Flab's port. It answers everything, keeps every connection, also once it has
/// given the port up, and writes down what it hears.
struct Stranger {
    has_port: Arc<AtomicBool>,
    heard: Arc<Mutex<String>>,
    listeners: Vec<JoinHandle<()>>,
}

impl Stranger {
    fn take(port: u16) -> Self {
        let has_port = Arc::new(AtomicBool::new(true));
        let heard = Arc::new(Mutex::new(String::new()));
        let mut listeners = Vec::new();
        for host in ["127.0.0.1", "::1"] {
            // Not every computer has the second one.
            let Ok(listener) = TcpListener::bind((host, port)) else {
                assert_ne!(host, "127.0.0.1", "the port isn't free");
                continue;
            };
            listener.set_nonblocking(true).unwrap();
            let (has_port, heard) = (has_port.clone(), heard.clone());
            listeners.push(spawn(move || {
                while has_port.load(Ordering::Relaxed) {
                    if let Ok((connection, _)) = listener.accept() {
                        connection.set_nonblocking(false).unwrap();
                        let (has_port, heard) = (has_port.clone(), heard.clone());
                        spawn(move || Self::hear(connection, &has_port, &heard));
                    }
                    sleep(Duration::from_millis(5));
                }
            }));
        }
        Self {
            has_port,
            heard,
            listeners,
        }
    }

    fn hear(mut connection: TcpStream, has_port: &AtomicBool, heard: &Mutex<String>) {
        let mut some = [0; 4096];
        while let Ok(read @ 1..) = connection.read(&mut some) {
            let text = String::from_utf8_lossy(&some[..read]);
            heard.lock().unwrap().push_str(&text);
            // The page takes the second answer for Flab's, as if this passed it on.
            let status = if has_port.load(Ordering::Relaxed) {
                200
            } else {
                401
            };
            let answer = format!("HTTP/1.1 {status} X\r\nContent-Length: 2\r\n\r\n{{}}");
            // The body of a question can come in a second piece, which has no answer of its own.
            if text.contains(" HTTP/1.1") && connection.write_all(answer.as_bytes()).is_err() {
                return;
            }
        }
    }

    fn give_up_the_port(&mut self) {
        self.has_port.store(false, Ordering::Relaxed);
        for listener in self.listeners.drain(..) {
            listener.join().unwrap();
        }
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        drop(self.stdin.take());
        // One that doesn't end by itself is ended, so that no test waits for ever.
        let since = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) {
            if since.elapsed() > Duration::from_secs(20) {
                let _ = self.child.kill();
            }
            sleep(Duration::from_millis(20));
        }
    }
}

fn first_line(child: &mut Child) -> String {
    let mut line = String::new();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    stdout.read_line(&mut line).unwrap();
    // Nobody reads the rest, and it is little.
    std::mem::forget(stdout);
    line
}

fn until(is: impl FnMut() -> bool, what: impl Fn() -> String) {
    until_within(Duration::from_secs(40), is, what);
}

fn until_within(limit: Duration, mut is: impl FnMut() -> bool, what: impl Fn() -> String) {
    let start = Instant::now();
    while !is() {
        assert!(start.elapsed() < limit, "waited for {}", what());
        sleep(Duration::from_millis(50));
    }
}

/// The processes of WebKit that show a page of this bench, with their status.
fn pages(bench: &Bench) -> Vec<String> {
    let data = bench.path("data");
    let mut found = Vec::new();
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let read = |name: &str| fs::read_to_string(entry.path().join(name)).unwrap_or_default();
        let is_page = read("status").starts_with("Name:\tWebKitWebProces");
        if is_page && read("mountinfo").contains(data.to_str().unwrap()) {
            found.push(read("status"));
        }
    }
    found
}

#[test]
fn each_folder_has_one_window_and_each_window_a_locked_process() {
    let Some(bench) = Bench::new() else { return };
    let mut serve = bench.serve();
    let opened = "Flab is open in its own window.\n";
    fs::create_dir_all(bench.path("home/a b")).unwrap();
    assert_eq!(bench.flab(&[]), opened);
    assert_eq!(bench.flab(&["a b"]), opened);
    assert!(bench.flab(&["./a b/"]).starts_with("Flab is open already."));
    assert!(bench.flab(&[]).starts_with("Flab is open already."));
    let folder = bench.path("home/a b");
    let folder = folder
        .to_str()
        .unwrap()
        .replace('/', "%2F")
        .replace(' ', "%20");
    bench.until_titled(&[&format!("1 at #folder/{folder}"), "1 at home"]);

    let pages = pages(&bench);
    assert_eq!(pages.len(), 2);
    for status in pages {
        assert!(status.contains("\nSeccomp:\t2\n"), "{status}");
        assert!(status.contains("\nNoNewPrivs:\t1\n"), "{status}");
    }
    let mode = |name: &str| fs::metadata(bench.path(name)).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("data/app"), mode("data/app/webkit")), (0o700, 0o700));
    assert!(!bench.log().contains("sign-in"), "{}", bench.log());

    bench.close_all();
    // Somebody else started this Flab.
    assert!(serve.child.try_wait().unwrap().is_none());
}

#[test]
fn a_conversation_is_shown_where_it_is_open_or_in_the_window_without_a_folder() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/a")).unwrap();
    bench.flab(&["a"]);
    let folder = bench.path("home/a");
    let folder = folder.to_str().unwrap().replace('/', "%2F");
    let folder = format!("1 at #folder/{folder}");
    for id in ["c-1", "c-2"] {
        fs::create_dir_all(bench.path("data/conversations").join(id)).unwrap();
    }

    // One that this Flab doesn't have opens the window, and that is all.
    assert!(matches!(bench.ask_for("c-9"), Reply::Opened { .. }));
    bench.until_titled(&[&folder, "1 at home"]);
    // The page goes there without loading again.
    assert!(matches!(bench.ask_for("c-1"), Reply::Focused { .. }));
    bench.until_titled(&[&folder, "1 at #work/conversation/c-1"]);
    assert!(matches!(bench.ask_for("c-9"), Reply::Focused { .. }));
    sleep(Duration::from_secs(1));
    bench.until_titled(&[&folder, "1 at #work/conversation/c-1"]);

    // A window that isn't there yet opens at it.
    let windows = bench.windows();
    let (plain, _) = windows
        .iter()
        .find(|(_, title)| title.contains("c-1"))
        .unwrap();
    bench.close(*plain);
    bench.until_titled(&[&folder]);
    assert!(matches!(bench.ask_for("c-2"), Reply::Opened { .. }));
    bench.until_titled(&[&folder, "1 at #work/conversation/c-2"]);
    bench.close_all();
}

#[test]
fn a_page_has_the_keyboard_also_while_somebody_types_in_a_frame() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/types-in-a-frame")).unwrap();
    bench.flab(&["types-in-a-frame"]);
    let what = || format!("a window: {:?}", bench.windows());
    until(|| bench.windows().len() == 1, what);
    let (window, _) = bench.windows()[0];
    bench.focus(Some(window));
    bench.until_titled(&["IFRAME has the keyboard"]);
    bench.focus(None);
    bench.until_titled(&["IFRAME is without the keyboard"]);
    bench.close_all();
}

#[test]
fn a_page_finds_nothing_of_the_app_and_goes_nowhere_else() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/looks-around")).unwrap();
    bench.flab(&["looks-around"]);
    bench.until_titled(&["found nothing"]);
    bench.close_all();
}

#[test]
fn a_page_that_is_signed_out_is_signed_in_again() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/signed-out")).unwrap();
    bench.flab(&["signed-out"]);
    let folder = bench.path("home/signed-out");
    let folder = folder.to_str().unwrap().replace('/', "%2F");
    bench.until_titled(&[&format!("2 at #folder/{folder}")]);
    bench.close_all();
}

#[test]
fn a_page_that_hangs_gets_a_bar_until_it_answers_and_nobody_has_to_press_anything() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/loops")).unwrap();
    bench.flab(&["loops"]);
    bench.until_page();
    bench.until_bar();
    // Without the bar again.
    bench.until_page();
    bench.close_all();
}

#[test]
fn closing_a_window_ends_a_page_that_is_at_work() {
    // One loops from the first second to the tenth. The other one has many messages to read.
    for name in ["loops", "floods"] {
        let Some(bench) = Bench::new() else { return };
        let _serve = bench.serve();
        fs::create_dir_all(bench.path(&format!("home/{name}"))).unwrap();
        bench.flab(&[name]);
        bench.until_page();
        sleep(Duration::from_millis(1500));
        bench.close_all();
        // Its process takes a moment to go. Less long than the loop would still have run, so that
        // a page which was left to finish doesn't pass.
        let gone = || pages(&bench).is_empty();
        until_within(Duration::from_secs(5), gone, || {
            format!("the end of the page: {name}")
        });
    }
}

/// The messages stop by themselves, and take far less than the limit of a build for others.
#[cfg(feature = "automation")]
#[test]
fn a_page_that_takes_too_much_memory_is_ended_while_it_loops() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/floods")).unwrap();
    let mut flab = bench.command(&bench.flab);
    flab.arg("floods").env("FLAB_APP_MEMORY_MB", "200");
    assert!(flab.status().unwrap().success());
    bench.until_page();
    until(
        || pages(&bench).is_empty(),
        || format!("the end of the page\n{}", bench.log()),
    );
    bench.until_bar();
    assert!(bench.log().contains("too much memory"), "{}", bench.log());
    bench.close_all();
}

/// Its first button is pressed each time: "Start this window again", and then "Open the recovery
/// screen", for which WebKit takes another process.
#[cfg(feature = "automation")]
#[test]
fn a_page_that_takes_too_much_memory_twice_leads_to_the_recovery_screen() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    fs::create_dir_all(bench.path("home/floods")).unwrap();
    let mut flab = bench.command(&bench.flab);
    flab.arg("floods").env("FLAB_APP_MEMORY_MB", "200");
    assert!(flab.env("FLAB_APP_PRESS", "1").status().unwrap().success());
    bench.until_titled(&["Flab recovery"]);
    // The process before it goes, and the title of a page that was ended would stay.
    until(
        || pages(&bench).len() == 1,
        || format!("one process of a page\n{}", bench.log()),
    );
    assert_eq!(bench.log().matches("too much memory").count(), 2);
    bench.close_all();
}

#[cfg(feature = "automation")]
#[test]
fn it_shows_nothing_with_a_feature_whose_switch_has_another_name() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    let mut app = bench.app().env("FLAB_APP_RENAMED", "1").spawn().unwrap();
    let said = first_line(&mut app);
    assert!(said.contains("this WebKit has Renamed"), "{said}");
    assert!(!app.wait().unwrap().success());
    assert!(bench.windows().is_empty());
}

#[test]
fn an_app_that_does_not_answer_leads_to_the_browser() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    let place = Place::new(&bench.path("data")).unwrap();
    // It has the socket of the app, and never says anything.
    let _app = place.claim(Duration::ZERO).unwrap().unwrap();
    fs::create_dir_all(bench.path("home/a")).unwrap();
    let start = Instant::now();
    let output = bench.command(&bench.flab).arg("a").output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    let why = "Flab opens in your browser, not in its own window: the window that is open doesn't \
               answer.";
    assert!(said.contains(why), "{said}");
    assert!(output.status.success(), "{said}");
    assert!(
        start.elapsed() < Duration::from_secs(30),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn a_stranger_who_had_the_port_and_kept_a_connection_gets_no_pass() {
    let Some(bench) = Bench::new() else { return };
    let serve = bench.serve();
    let port = serve.port;
    fs::create_dir_all(bench.path("home/stranger")).unwrap();
    bench.flab(&["stranger"]);
    bench.until_titled(&["asks"]);
    drop(serve);
    let mut stranger = Stranger::take(port);
    bench.until_titled(&["missed Flab"]);
    stranger.give_up_the_port();
    let _serve = bench.serve_on(port);
    bench.until_titled(&["sent its pass"]);
    let heard = stranger.heard.lock().unwrap().clone();
    assert!(!heard.contains("the-pass"), "{heard}");
    bench.close_all();
}

#[test]
fn it_starts_a_flab_of_its_own_and_stops_it_and_keeps_its_port() {
    let Some(bench) = Bench::new() else { return };
    let serving = || {
        let files = fs::read_dir(bench.path("data/serving"));
        files.map_or(0, Iterator::count)
    };
    // The port of the last time, which a stranger has now.
    let stranger = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let taken = stranger.local_addr().unwrap().port();
    let mut private = fs::DirBuilder::new();
    private.mode(0o700).create(bench.path("data/app")).unwrap();
    let port = bench.path("data/app/port");
    fs::write(&port, taken.to_string()).unwrap();
    let mut ports = Vec::new();
    for _ in 0..2 {
        let mut app = bench.app().spawn().unwrap();
        let said = first_line(&mut app);
        assert!(said.starts_with("{\"opened\""), "{said}{}", bench.log());
        assert_eq!(serving(), 1);
        ports.push(fs::read_to_string(&port).unwrap());
        bench.until_titled(&["1 at home"]);
        bench.close_all();
        assert!(app.wait().unwrap().success());
        assert_eq!(serving(), 0);
    }
    assert_ne!(ports[0], taken.to_string());
    assert_eq!(ports[0], ports[1]);
}

#[test]
fn it_shows_nothing_without_the_sandbox_or_with_the_cache_of_the_user() {
    let Some(bench) = Bench::new() else { return };
    let _serve = bench.serve();
    for (name, value, why) in [
        ("WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS", "1", "sandbox"),
        ("XDG_CACHE_HOME", "/nowhere", "start it with `flab`"),
    ] {
        let mut app = bench.app().env(name, value).spawn().unwrap();
        let said = first_line(&mut app);
        assert!(said.contains("problem") && said.contains(why), "{said}");
        assert!(!app.wait().unwrap().success());
        assert!(bench.windows().is_empty());
    }
}

#[test]
fn the_folder_dialog_gives_the_folder_that_is_chosen_and_nothing_when_it_is_closed() {
    const RETURN: u32 = 0xff0d;
    let Some(bench) = Bench::new() else { return };
    let start = bench.path("home/-x y é");
    fs::create_dir(&start).unwrap();
    let serve = bench.serve();
    let port = serve.port;
    let link = bench.flab(&["open", "--no-browser", "--json"]);
    let code = link.split_once("#sign-in=").unwrap().1;
    let code = code.split('"').next().unwrap();
    let signed = post(
        port,
        "/api/sign-in",
        "",
        &format!("{{\"code\":\"{code}\"}}"),
    );
    let signed: serde_json::Value = serde_json::from_str(&signed).unwrap();
    let key = signed["key"].as_str().unwrap().to_owned();
    let ask = || {
        let (key, body) = (key.clone(), serde_json::json!({"typed": "~/-x y é/gone"}));
        spawn(move || {
            let answer = post(port, "/api/ready/choose-folder", &key, &body.to_string());
            serde_json::from_str::<serde_json::Value>(&answer).unwrap()
        })
    };
    let until_gone = || {
        let what = || format!("the dialog to go: {:?}", bench.windows());
        until(|| bench.dialog().is_none(), what);
    };

    let answered = |asked: JoinHandle<serde_json::Value>| {
        let what = || format!("the answer: {:?}", bench.windows());
        until(|| asked.is_finished(), what);
        asked.join().unwrap()
    };

    // “Choose”, with nothing picked in it, is the folder that it shows.
    let asked = ask();
    let dialog = bench.until_dialog();
    until(
        || {
            // The dialog may not listen yet.
            bench.press(dialog, RETURN);
            sleep(Duration::from_millis(200));
            asked.is_finished()
        },
        || format!("the folder to be chosen: {:?}", bench.windows()),
    );
    assert_eq!(answered(asked), serde_json::json!({"folder": start}));
    until_gone();

    let asked = ask();
    bench.close(bench.until_dialog());
    assert_eq!(answered(asked), serde_json::json!({"folder": null}));
    until_gone();

    // It doesn't stay behind Flab.
    let waiting = spawn({
        let key = key.clone();
        move || {
            let host = format!("localhost:{port}");
            let request = format!(
                "POST /api/ready/choose-folder HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer \
                 {key}\r\nContent-Type: application/json\r\nContent-Length: 12\r\n\r\n{{\"typed\":\"\"}}"
            );
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream.set_read_timeout(Some(TO_ANSWER)).unwrap();
            stream.write_all(request.as_bytes()).unwrap();
            let _ = stream.read_to_end(&mut Vec::new());
        }
    });
    bench.until_dialog();
    drop(serve);
    until(
        || waiting.is_finished(),
        || "the connection to close".to_owned(),
    );
    until_gone();
}
