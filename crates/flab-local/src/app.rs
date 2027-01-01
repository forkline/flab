//! The one desktop app of a data folder: its folder, its lock, and the socket that reaches it.
//!
//! The socket takes one message, "show this folder" or "show this conversation", and gives one answer.
//! No secret goes through it, and there is nothing else that it can be asked for.

use std::fs::{self, DirBuilder, File, TryLockError};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::is_id;

/// Longer than any path that the system takes, with every character escaped.
const LONGEST: u64 = 64 * 1024;
/// For all of the message of whoever connected. It is written at once.
const TO_SAY: Duration = Duration::from_secs(2);
/// For an app that has to start first.
pub const TO_START: Duration = Duration::from_secs(40);
/// For all of the answer of one that runs. It may have to open a window.
const TO_ANSWER: Duration = Duration::from_secs(15);

/// What the app is asked for.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Wish {
    /// The full path of a folder. Without one, it is the window that has none.
    pub folder: Option<String>,
    /// Whoever names a conversation gets that one, and the folder doesn't count. An app from before an
    /// update doesn't know the word, so it is only there with a conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<ConversationId>,
    /// What the desktop gave to whoever asks, so that the window may come to the front.
    pub token: Option<String>,
}

/// The id of a conversation. Nothing else fits in here, such as an address or a path.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConversationId(String);

impl ConversationId {
    /// Where the page shows it, as what follows `#` in its address.
    pub fn place(&self) -> String {
        format!("work/conversation/{}", self.0)
    }

    /// Whether the page shows it at this address. It can be in another workspace, or in Tools if it
    /// makes a tool.
    pub fn is_at(&self, place: &str) -> bool {
        let mut parts = place.split('/');
        match [parts.next(), parts.next(), parts.next()] {
            [Some("tools"), Some("make"), Some(id)] | [Some(_), Some("conversation"), Some(id)] => {
                id == self.0
            }
            _ => false,
        }
    }

    /// Whether this data folder has it.
    pub fn is_in(&self, data: &Path) -> bool {
        data.join("conversations").join(&self.0).is_dir()
    }
}

impl TryFrom<String> for ConversationId {
    type Error = &'static str;

    fn try_from(id: String) -> Result<Self, Self::Error> {
        match is_id(&id) {
            true => Ok(Self(id)),
            false => Err("this isn't the id of a conversation"),
        }
    }
}

impl From<ConversationId> for String {
    fn from(id: ConversationId) -> Self {
        id.0
    }
}

/// Where Flab's page is about a folder, as what follows `#` in its address. The page reads it with
/// `decodeURIComponent`.
pub fn place_of(folder: &str) -> String {
    let mut place = "folder/".to_owned();
    for byte in folder.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            place.push(byte.into());
        } else {
            place.push_str(&format!("%{byte:02X}"));
        }
    }
    place
}

/// What the app did.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// There is a new window, on the Flab of this port.
    Opened { port: u16 },
    /// It was open already.
    Focused { port: u16 },
    /// Neither, and why.
    Problem(String),
}

/// The switch of `flab-app` that only has the system ask for a folder, followed by the folder to
/// begin in. It prints [`CHOOSER_OPEN`] once it can show the dialog, then the bytes of the chosen path
/// and a NUL, which no file name has, or nothing more if nothing was chosen. It ends when its input
/// closes, so that it doesn't stay behind whoever asked.
pub const CHOOSE_FOLDER: &str = "--choose-folder";
/// The first line of what `flab-app` prints for [`CHOOSE_FOLDER`].
pub const CHOOSER_OPEN: &str = "open\n";

/// The variable that names the user's cache folder.
pub const CACHE: &str = "XDG_CACHE_HOME";

/// The app's folder in Flab's data folder. Only this user can look into it.
#[derive(Clone, Debug)]
pub struct Place(PathBuf);

impl Place {
    pub fn new(data: &Path) -> io::Result<Self> {
        let folder = data.join("app");
        match DirBuilder::new().mode(0o700).create(&folder) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
        let about = fs::symlink_metadata(&folder)?;
        if !about.is_dir() || about.uid() != rustix::process::geteuid().as_raw() {
            let message = format!("{} isn't a folder of yours", folder.display());
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
        }
        if about.mode() & 0o077 != 0 {
            fs::set_permissions(&folder, PermissionsExt::from_mode(0o700))?;
        }
        Ok(Self(folder))
    }

    /// What the app and the Flab that it started print.
    pub fn log(&self) -> PathBuf {
        self.0.join("log")
    }

    /// What the web engine keeps, such as the key of the signed-in page.
    pub fn storage(&self) -> PathBuf {
        self.0.join("webkit")
    }

    /// The cache folder of the app itself. WebKit's sandbox lets the process that runs the tools read
    /// and change all of the user's cache folder, where other programs keep what they later run. So
    /// `flab` gives the app this one instead.
    pub fn cache(&self) -> io::Result<PathBuf> {
        let folder = self.0.join("cache");
        match DirBuilder::new().mode(0o700).create(&folder) {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            _ => Ok(folder),
        }
    }

    /// The port that the app's own Flab had the last time. A signed-in page belongs to its port.
    pub fn port(&self) -> Option<u16> {
        let port = fs::read_to_string(self.0.join("port")).ok()?;
        port.trim().parse().ok().filter(|port| *port != 0)
    }

    pub fn keep_port(&self, port: u16) -> io::Result<()> {
        fs::write(self.0.join("port"), port.to_string())
    }

    /// Lets one program at a time find out whether the app runs, and start it.
    pub fn start_alone(&self, patience: Duration) -> io::Result<Option<File>> {
        lock(&self.0.join("starting.lock"), patience)
    }

    /// Makes this process the app of the data folder. Gives back nothing if another one still is.
    pub fn claim(&self, patience: Duration) -> io::Result<Option<Claim>> {
        let Some(lock) = lock(&self.0.join("lock"), patience)? else {
            return Ok(None);
        };
        // Whoever has the lock is the only one, so a socket that is there is a leftover.
        match fs::remove_file(self.0.join(SOCKET)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = self.with_short_path(|path| UnixListener::bind(path))?;
        fs::set_permissions(self.0.join(SOCKET), PermissionsExt::from_mode(0o600))?;
        Ok(Some(Claim {
            place: self.clone(),
            listener,
            _lock: lock,
        }))
    }

    /// Asks the running app. Gives back nothing if there is none, or if it is just ending. It is an
    /// error of the kind `TimedOut` if it doesn't answer.
    pub fn ask(&self, wish: &Wish) -> io::Result<Option<Reply>> {
        self.ask_within(wish, TO_ANSWER)
    }

    fn ask_within(&self, wish: &Wish, patience: Duration) -> io::Result<Option<Reply>> {
        use io::ErrorKind::{BrokenPipe, ConnectionRefused, ConnectionReset, NotFound};
        let gone = |error: &io::Error| {
            matches!(
                error.kind(),
                NotFound | ConnectionRefused | BrokenPipe | ConnectionReset
            )
        };
        let stream = match self.with_short_path(|path| UnixStream::connect(path)) {
            Err(error) if gone(&error) => return Ok(None),
            stream => stream?,
        };
        only_this_user(&stream)?;
        let said = write_line(&mut Until::new(&stream, TO_SAY), wish);
        match said.and_then(|()| read_line(&mut Until::new(&stream, patience))) {
            Err(error) if gone(&error) => Ok(None),
            answer => answer,
        }
    }

    /// The address of a socket has room for about 100 characters, and a data folder can be longer.
    /// So on Linux the folder is named by a file descriptor.
    fn with_short_path<T>(&self, act: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<T> {
        if !cfg!(target_os = "linux") {
            return act(&self.0.join(SOCKET));
        }
        use std::os::fd::AsRawFd as _;
        let folder = File::open(&self.0)?;
        act(&PathBuf::from(format!("/proc/self/fd/{}", folder.as_raw_fd())).join(SOCKET))
    }
}

const SOCKET: &str = "socket";

/// This process is the app of its data folder, for as long as this lives.
pub struct Claim {
    place: Place,
    listener: UnixListener,
    _lock: File,
}

impl Claim {
    /// Waits for the next one who asks. What doesn't fit gets its answer here.
    pub fn next(&self) -> io::Result<(Wish, Asked)> {
        loop {
            let (stream, _) = self.listener.accept()?;
            if let Some(asked) = hear(stream) {
                return Ok(asked);
            }
        }
    }

    /// Nobody can ask any more. The lock stays until this is dropped, or the process ends.
    pub fn close(&self) {
        // The lock is still held, so it can't be the socket of the next app.
        let _ = fs::remove_file(self.place.0.join(SOCKET));
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.close();
    }
}

/// Somebody who waits for an answer.
pub struct Asked(UnixStream);

impl Asked {
    pub fn answer(self, reply: &Reply) {
        // Whoever asked may be gone.
        let _ = write_line(&mut Until::new(&self.0, TO_SAY), reply);
    }
}

fn hear(stream: UnixStream) -> Option<(Wish, Asked)> {
    only_this_user(&stream).ok()?;
    match read_line(&mut Until::new(&stream, TO_SAY)) {
        Ok(Some(wish)) => Some((wish, Asked(stream))),
        Ok(None) => None,
        Err(error) => {
            Asked(stream).answer(&Reply::Problem(format!(
                "the app didn't understand: {error}"
            )));
            None
        }
    }
}

/// The folder is private already. This holds also where its permissions were changed.
fn only_this_user(stream: &UnixStream) -> io::Result<()> {
    #[cfg(target_os = "linux")]
    if rustix::net::sockopt::socket_peercred(stream)?.uid != rustix::process::geteuid() {
        let message = "the other end belongs to another user";
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, message));
    }
    #[cfg(not(target_os = "linux"))]
    let _ = stream;
    Ok(())
}

/// A connection with one moment by which all has to be said. A time limit of the socket itself is
/// for one read, so whoever sends a byte now and then would never reach it.
struct Until<'a> {
    stream: &'a UnixStream,
    end: Instant,
}

impl<'a> Until<'a> {
    fn new(stream: &'a UnixStream, patience: Duration) -> Self {
        let end = Instant::now() + patience;
        Self { stream, end }
    }

    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(late());
        }
        Ok(Some(left))
    }
}

fn late() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "the other end took too long")
}

/// The system calls it something else when a socket's time is over.
fn in_time<T>(done: io::Result<T>) -> io::Result<T> {
    done.map_err(|error| match error.kind() {
        io::ErrorKind::WouldBlock => late(),
        _ => error,
    })
}

impl Read for Until<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(self.left()?)?;
        in_time(self.stream.read(into))
    }
}

impl Write for Until<'_> {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(self.left()?)?;
        in_time(self.stream.write(from))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write_line(stream: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    stream.write_all(&line)
}

/// Nothing if the other end went away without a word.
fn read_line<T: for<'a> Deserialize<'a>>(stream: &mut impl Read) -> io::Result<Option<T>> {
    let mut line = Vec::new();
    BufReader::new(stream.take(LONGEST)).read_until(b'\n', &mut line)?;
    if line.is_empty() {
        return Ok(None);
    }
    if line.pop() != Some(b'\n') {
        let message = "the message has no end, or it is too long";
        return Err(io::Error::new(io::ErrorKind::InvalidData, message));
    }
    Ok(Some(serde_json::from_slice(&line)?))
}

fn lock(path: &Path, patience: Duration) -> io::Result<Option<File>> {
    let file = File::options().create(true).append(true).open(path)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::Error(error)) => return Err(error),
            Err(TryLockError::WouldBlock) if start.elapsed() >= patience => return Ok(None),
            Err(TryLockError::WouldBlock) => sleep(Duration::from_millis(20)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    /// With a path that is too long for the address of a socket.
    fn place() -> (tempfile::TempDir, Place) {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("a-long-name".repeat(15));
        fs::create_dir(&data).unwrap();
        let place = Place::new(&data).unwrap();
        (dir, place)
    }

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().mode() & 0o777
    }

    fn wish(folder: &str) -> Wish {
        Wish {
            folder: Some(folder.to_owned()),
            ..Wish::default()
        }
    }

    fn conversation(id: &str) -> ConversationId {
        id.to_owned().try_into().unwrap()
    }

    #[test]
    fn a_folder_is_written_as_the_page_reads_it() {
        assert_eq!(
            place_of("/home/you/a b/50%#ü"),
            "folder/%2Fhome%2Fyou%2Fa%20b%2F50%25%23%C3%BC"
        );
    }

    #[test]
    fn only_an_id_names_a_conversation() {
        for no in [
            "",
            "..",
            "a/b",
            "a b",
            "a%2Fb",
            "a#b",
            "a.b",
            "http://localhost:7373/",
            "javascript:x",
            "ü",
            &"x".repeat(65),
        ] {
            assert!(ConversationId::try_from(no.to_owned()).is_err(), "{no}");
        }
        assert_eq!(conversation("c-1_A").place(), "work/conversation/c-1_A");
    }

    #[test]
    fn a_page_that_has_the_conversation_open_is_known_by_its_address() {
        let it = conversation("c-1");
        for (place, is_there) in [
            ("work/conversation/c-1", true),
            ("mine/conversation/c-1", true),
            ("work/conversation/c-1/turn/2", true),
            ("tools/make/c-1", true),
            ("work/conversation/c-10", false),
            ("work/conversation", false),
            // One of another Flab.
            ("work/there/c-1", false),
            ("runs/c-1", false),
            ("", false),
        ] {
            assert_eq!(it.is_at(place), is_there, "{place}");
        }
    }

    /// An app from before an update goes on, and it refuses words that it doesn't know.
    #[test]
    fn a_wish_without_a_conversation_has_no_word_about_one() {
        let text = serde_json::to_string(&wish("/a")).unwrap();
        assert_eq!(text, r#"{"folder":"/a","token":null}"#);
        let wish = Wish {
            conversation: Some(conversation("c-1")),
            ..Wish::default()
        };
        let text = serde_json::to_string(&wish).unwrap();
        assert_eq!(text, r#"{"folder":null,"conversation":"c-1","token":null}"#);
        assert_eq!(serde_json::from_str::<Wish>(&text).unwrap(), wish);
    }

    #[test]
    fn a_wish_reaches_the_app_and_its_answer_comes_back() {
        let (_dir, place) = place();
        assert_eq!(place.ask(&wish("/a")).unwrap(), None);
        let claim = place.claim(Duration::ZERO).unwrap().unwrap();
        assert_eq!(
            (mode(&place.0), mode(&place.0.join(SOCKET))),
            (0o700, 0o600)
        );
        let app = thread::spawn(move || {
            let (wish, asked) = claim.next().unwrap();
            asked.answer(&Reply::Focused { port: 7373 });
            wish
        });
        let answer = place.ask(&wish("/a \"folder\"\n")).unwrap();
        assert_eq!(answer, Some(Reply::Focused { port: 7373 }));
        assert_eq!(app.join().unwrap(), wish("/a \"folder\"\n"));
        // It has gone, and took its socket along.
        assert!(!place.0.join(SOCKET).exists());
        assert_eq!(place.ask(&wish("/a")).unwrap(), None);
    }

    #[test]
    fn there_is_one_app_and_a_leftover_socket_is_nobody() {
        let (_dir, place) = place();
        let first = place.claim(Duration::ZERO).unwrap().unwrap();
        assert!(place.claim(Duration::from_millis(50)).unwrap().is_none());
        drop(first);
        // What an app that crashed leaves behind.
        drop(
            place
                .with_short_path(|path| UnixListener::bind(path))
                .unwrap(),
        );
        assert!(place.0.join(SOCKET).exists());
        assert_eq!(place.ask(&wish("/a")).unwrap(), None);
        assert!(place.claim(Duration::ZERO).unwrap().is_some());
    }

    #[test]
    fn what_does_not_fit_is_refused_and_holds_nobody_up() {
        let (_dir, place) = place();
        let claim = place.claim(Duration::ZERO).unwrap().unwrap();
        let app = thread::spawn(move || claim.next().unwrap().0);
        let connect = || {
            place
                .with_short_path(|path| UnixStream::connect(path))
                .unwrap()
        };
        let long = "x".repeat(usize::try_from(LONGEST).unwrap() + 10);
        for text in [
            "nonsense\n",
            "{\"folder\": \"/a\", \"run\": \"ls\"}\n",
            "{\"folder\": \"/a\"",
            "{\"conversation\": \"../c\"}\n",
            "{\"conversation\": \"c/../../runs\"}\n",
            "{\"conversation\": \"http://localhost:7373/#work\"}\n",
            "{\"conversation\": \"\"}\n",
            "{\"conversation\": [\"c\"]}\n",
            "{\"conversation\": \"c\", \"place\": \"settings\"}\n",
            &long,
        ] {
            let mut stream = connect();
            // The app may have stopped reading.
            let _ = stream.write_all(text.as_bytes());
            let _ = stream.shutdown(std::net::Shutdown::Write);
            let mut answer = String::new();
            let _ = stream.read_to_string(&mut answer);
            assert!(answer.contains("problem") || text == long, "{answer}");
        }
        // One that says nothing, and one that goes away.
        let silent = connect();
        drop(connect());
        // The one who comes next is heard all the same.
        let mut stream = connect();
        write_line(&mut stream, &wish("/b")).unwrap();
        assert_eq!(app.join().unwrap(), wish("/b"));
        drop(silent);
    }

    /// Sends a byte, again and again, for `long`.
    fn dribble(mut stream: UnixStream, long: Duration) {
        let start = Instant::now();
        while start.elapsed() < long && stream.write_all(b"{").is_ok() {
            sleep(Duration::from_millis(200));
        }
    }

    #[test]
    fn one_who_writes_slowly_holds_nobody_up_for_long() {
        let (_dir, place) = place();
        let claim = place.claim(Duration::ZERO).unwrap().unwrap();
        let app =
            thread::spawn(move || claim.next().unwrap().1.answer(&Reply::Focused { port: 1 }));
        let slow = place.with_short_path(|path| UnixStream::connect(path));
        let slow = thread::spawn(move || dribble(slow.unwrap(), Duration::from_secs(8)));
        let start = Instant::now();
        assert!(place.ask(&wish("/a")).unwrap().is_some());
        assert!(start.elapsed() < TO_SAY * 2, "{:?}", start.elapsed());
        app.join().unwrap();
        slow.join().unwrap();
    }

    #[test]
    fn an_app_that_does_not_finish_its_answer_is_given_up() {
        let (_dir, place) = place();
        let claim = place.claim(Duration::ZERO).unwrap().unwrap();
        let app = thread::spawn(move || {
            let (_, Asked(stream)) = claim.next().unwrap();
            dribble(stream, Duration::from_secs(4));
        });
        let start = Instant::now();
        let answer = place.ask_within(&wish("/a"), Duration::from_secs(1));
        assert_eq!(answer.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(2));
        app.join().unwrap();
    }

    #[test]
    fn a_folder_that_others_could_look_into_is_closed_and_a_link_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("app")).unwrap();
        fs::set_permissions(dir.path().join("app"), PermissionsExt::from_mode(0o755)).unwrap();
        assert_eq!(mode(&Place::new(dir.path()).unwrap().0), 0o700);

        let other = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(dir.path(), other.path().join("app")).unwrap();
        assert!(Place::new(other.path()).is_err());
    }
}
