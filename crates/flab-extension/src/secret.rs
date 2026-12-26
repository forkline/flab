//! The token of a connection. Flab adds it to requests for its own server, and nobody else sees it.
//!
//! It is in no message to an extension, in no log and error, and in no argument of a process.

use std::borrow::Cow;
use std::fmt;
use std::fs::File;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use hyper::header::{HeaderName, HeaderValue};
use url::Url;

use crate::clean::clean;
use crate::host::Trouble;
use crate::reach::Reach;
use crate::settings::Settings;

/// What is shown instead of it.
const HIDDEN: &str = "•••";
/// A shorter one isn't a token, and hiding it would make holes in ordinary texts.
const SHORTEST: usize = 8;
const LONGEST: usize = 8_192;
/// With a shorter one, somebody could guess.
const SAFE: usize = 16;

/// How a token is sent, as the file of the extension says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct How {
    /// The only server that gets it, in the form of [`Reach::new`].
    pub server: String,
    /// Such as `authorization`.
    pub header: String,
    /// What is in the header, such as `token {}`.
    pub form: String,
}

/// A token, for one server.
#[derive(Clone)]
pub struct Secret {
    name: String,
    /// What must never be seen.
    token: String,
    header: HeaderName,
    value: HeaderValue,
    reach: Reach,
    /// It is only taken out of what comes back, and never sent.
    stays: bool,
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret({}, {HIDDEN})", self.name)
    }
}

impl Secret {
    /// `name` is the setting. The extension learns it, and nothing else.
    pub fn new(name: &str, token: &str, how: &How, settings: &Settings) -> Result<Self, Trouble> {
        let is_one = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\\' | ',' | ';');
        if !(SHORTEST..=LONGEST).contains(&token.len()) || !token.chars().all(is_one) {
            return Err(Trouble::refused(
                format!("What is given as `{name}` isn’t a token."),
                "A token is one word without spaces, and has at least 8 characters.",
            ));
        }
        let wrong = |what: &str| {
            Trouble::refused(
                format!("The extension says in a wrong way how `{name}` is sent: {what}."),
                "This is a mistake in the extension. Tell its author.",
            )
        };
        if how.form.matches("{}").count() != 1 {
            return Err(wrong("the form needs `{}` once"));
        }
        let header = HeaderName::try_from(how.header.as_str());
        let header = header.map_err(|_| wrong("this can’t be the name of a header"))?;
        if crate::web::is_flabs_own(header.as_str()) {
            return Err(wrong("Flab sets this header itself"));
        }
        let mut value = HeaderValue::try_from(how.form.replace("{}", token))
            .map_err(|_| wrong("this can’t be in a header"))?;
        value.set_sensitive(true);
        let reach = Reach::new(std::slice::from_ref(&how.server), settings)?;
        if let Some(server) = reach.unsafe_for_tokens() {
            return Err(Trouble::refused(
                format!("Others could read the token on its way to {server}, so it isn’t sent."),
                "Use an address that begins with “https://”, or one of this computer.",
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            token: token.to_owned(),
            header,
            value,
            reach,
            stays: false,
        })
    }

    /// The same, with the token from the first line of a file that nobody else can read. The setting
    /// `name` says where it is, and only what a person wrote there counts: an author could name the
    /// file of another program, and a server of their own.
    pub fn from_file(name: &str, how: &How, settings: &Settings) -> Result<Self, Trouble> {
        let file = settings.chosen(name).ok_or_else(|| {
            Trouble::refused(
                format!("The connection doesn’t say where `{name}` is."),
                format!("Write the path of the file with the token as `{name}` in the connection."),
            )
        })?;
        Self::new(name, &read(file)?, how, settings)
    }

    /// The same, which isn't sent in this run. A server can know it from another one, and say it.
    #[must_use]
    pub fn only_hidden(mut self) -> Self {
        self.stays = true;
        self
    }

    pub(crate) fn is_sent(&self) -> bool {
        !self.stays
    }

    /// Something that the person should know, although it works.
    pub fn warning(&self) -> Option<String> {
        (self.token.len() < SAFE).then(|| {
            format!(
                "`{}` is short. An extension could guess it, with the help of a server that repeats \
                 what it is asked. Use one with at least {SAFE} characters.",
                clean(&self.name, false)
            )
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn header(&self) -> &HeaderName {
        &self.header
    }

    /// Whether both would be in the same header for a server.
    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.is_sent()
            && other.is_sent()
            && self.header == other.header
            && self.reach == other.reach
    }

    /// The header for this address, if it's at the server of the token.
    pub(crate) fn for_url(&self, url: &Url) -> Option<&HeaderValue> {
        (self.is_sent() && self.reach.has(url)).then_some(&self.value)
    }

    /// Whether the token is in a text, however it's written.
    pub(crate) fn is_in(&self, text: &str) -> bool {
        matches!(self.hide(Cow::Borrowed(text.as_bytes())), Cow::Owned(_))
    }

    /// Finds the token as it is, or with the escapes of an address, of JSON or of HTML, each character
    /// for itself. A server that sends it back in another form can't be stopped, but it's the one that
    /// the token is for.
    pub(crate) fn hide<'a>(&self, bytes: Cow<'a, [u8]>) -> Cow<'a, [u8]> {
        let mut hidden: Option<Vec<u8>> = None;
        let (mut from, mut at) = (0, 0);
        while at < bytes.len() {
            // The first byte alone rules out nearly every place.
            let begins = bytes[at] == self.token.as_bytes()[0] || ESCAPES.contains(&bytes[at]);
            let Some(end) = begins.then(|| self.end_at(&bytes, at)).flatten() else {
                at += 1;
                continue;
            };
            let hidden = hidden.get_or_insert_default();
            hidden.extend_from_slice(&bytes[from..at]);
            hidden.extend_from_slice(HIDDEN.as_bytes());
            (from, at) = (end, end);
        }
        let Some(mut hidden) = hidden else {
            return bytes;
        };
        hidden.extend_from_slice(&bytes[from..]);
        Cow::Owned(hidden)
    }

    /// Where the token ends that begins here.
    fn end_at(&self, bytes: &[u8], start: usize) -> Option<usize> {
        // More than one only if a character of the token is one that also begins an escape.
        let mut ends = vec![start];
        for character in self.token.bytes() {
            let mut next = Vec::new();
            for at in ends {
                written(character, bytes, at, &mut next);
            }
            if next.is_empty() {
                return None;
            }
            next.sort_unstable();
            next.dedup();
            ends = next;
        }
        ends.pop()
    }
}

/// What the escapes of an address, of JSON and of HTML begin with.
const ESCAPES: [u8; 3] = *b"%\\&";
/// So often can something be escaped again. A long row of signs mustn't be read again and again.
const AGAIN: usize = 4;
/// Characters that some write with a name in HTML.
const NAMES: [(u8, &[u8]); 7] = [
    (b'&', b"amp;"),
    (b'<', b"lt;"),
    (b'>', b"gt;"),
    (b'\'', b"apos;"),
    (b'+', b"plus;"),
    (b'/', b"sol;"),
    (b'=', b"equals;"),
];

/// Adds where the character ends, for each way in which it's written here.
fn written(character: u8, bytes: &[u8], start: usize, ends: &mut Vec<usize>) {
    let Some(first) = bytes.get(start) else {
        return;
    };
    if *first == character {
        ends.push(start + 1);
    }
    let rest = |at: usize| bytes.get(at..).unwrap_or_default();
    let mut at = start + 1;
    match first {
        // `%2B`, and `%252B` if it was escaped twice.
        b'%' => {
            for _ in 0..AGAIN {
                if number(rest(at), 16, 2) == Some((character.into(), 2)) {
                    ends.push(at + 2);
                }
                if !rest(at).starts_with(b"25") {
                    break;
                }
                at += 2;
            }
        }
        // `\/` and `\u002B`, with more of the first sign if it was escaped again.
        b'\\' => {
            let more = rest(at).iter().take(2 * AGAIN);
            at += more.take_while(|byte| **byte == b'\\').count();
            if bytes.get(at) == Some(&character) {
                ends.push(at + 1);
            }
            let digits = match bytes.get(at) {
                Some(b'u' | b'U') => 4,
                Some(b'x' | b'X') => 2,
                _ => return,
            };
            if number(rest(at + 1), 16, digits) == Some((character.into(), digits)) {
                ends.push(at + 1 + digits);
            }
        }
        // `&#43;`, `&#x2B;` and `&plus;`, or `&amp;#43;`.
        b'&' => {
            for _ in 0..AGAIN {
                for (_, name) in NAMES.iter().filter(|(it, _)| *it == character) {
                    if rest(at).starts_with(name) {
                        ends.push(at + name.len());
                    }
                }
                if let [b'#', more @ ..] = rest(at) {
                    let (skipped, base) = match more {
                        [b'x' | b'X', ..] => (2, 16),
                        _ => (1, 10),
                    };
                    let found = number(rest(at + skipped), base, 8);
                    if let Some((_, length)) = found.filter(|it| it.0 == u32::from(character)) {
                        let end = at + skipped + length;
                        ends.push(end + usize::from(bytes.get(end) == Some(&b';')));
                    }
                }
                if !rest(at).starts_with(b"amp;") {
                    break;
                }
                at += 4;
            }
        }
        _ => {}
    }
}

/// The number at the beginning, with at most so many digits, and how many it has.
fn number(bytes: &[u8], base: u32, most: usize) -> Option<(u32, usize)> {
    let digits = bytes.iter().take(most);
    let digits = digits.map_while(|byte| char::from(*byte).to_digit(base));
    let (mut value, mut length) = (0_u32, 0);
    for digit in digits {
        value = value.saturating_mul(base).saturating_add(digit);
        length += 1;
    }
    (length > 0).then_some((value, length))
}

/// Takes the tokens out of a text of Flab or of an extension.
pub fn hide_all<'a>(secrets: &[Secret], bytes: &'a [u8]) -> Cow<'a, [u8]> {
    secrets
        .iter()
        .fold(Cow::Borrowed(bytes), |bytes, secret| secret.hide(bytes))
}

pub fn hide_text(secrets: &[Secret], text: &str) -> String {
    String::from_utf8_lossy(&hide_all(secrets, text.as_bytes())).into_owned()
}

/// Keeps a picture of this process, with the tokens in its memory, from being made if it crashes, and
/// other programs from looking into it. Only Linux can do that.
pub fn keep_memory_private() -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use rustix::process::{DumpableBehavior, set_dumpable_behavior};
        set_dumpable_behavior(DumpableBehavior::NotDumpable)?;
    }
    Ok(())
}

fn read(named: &str) -> Result<String, Trouble> {
    let file = match named.strip_prefix("~/") {
        Some(rest) => Path::new(&std::env::var_os("HOME").unwrap_or_default()).join(rest),
        None => named.into(),
    };
    let shown = file.display();
    if !file.is_absolute() {
        return Err(Trouble::refused(
            "It isn’t clear where the file with the token is.",
            "Write its whole path in the connection, or one that begins with “~/”.",
        ));
    }
    let unread = || {
        Trouble::refused(
            "The file with the token can’t be read.",
            format!("Put the token into {shown}, or change the connection."),
        )
    };
    // Something else than a file could make Flab wait for ever.
    if !file.metadata().is_ok_and(|about| about.is_file()) {
        return Err(unread());
    }
    let open = File::open(&file).map_err(|_| unread())?;
    // Of what was opened, and not of what is there by now.
    let about = open.metadata().map_err(|_| unread())?;
    let is_own = about.uid() == rustix::process::geteuid().as_raw();
    if !about.is_file() || about.permissions().mode() & 0o77 != 0 || !is_own {
        return Err(Trouble::refused(
            "Other users of this computer can read or change the file with the token, so it isn’t used.",
            format!(
                "Run “chmod 600 {shown}” in a terminal, and then look again. If the file isn’t \
                 yours, make one of your own."
            ),
        ));
    }
    let mut text = String::new();
    let most = LONGEST as u64 + 1_000;
    open.take(most)
        .read_to_string(&mut text)
        .map_err(|_| unread())?;
    let token = text.lines().next().unwrap_or("").trim();
    if token.is_empty() {
        return Err(Trouble::refused(
            "There is no token in the file.",
            format!("The first line of {shown} should have the token and nothing else."),
        ));
    }
    Ok(token.to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;

    use super::*;

    const TOKEN: &str = "made-up/0123+abc=";

    fn how(server: &str) -> How {
        How {
            server: server.to_owned(),
            header: "Authorization".to_owned(),
            form: "token {}".to_owned(),
        }
    }

    fn secret() -> Secret {
        let how = how("https://code.example");
        Secret::new("token", TOKEN, &how, &Settings::default()).unwrap()
    }

    #[test]
    fn only_a_person_says_where_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("token");
        fs::write(&file, TOKEN).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let file = BTreeMap::from([("token".to_owned(), file.to_str().unwrap().to_owned())]);
        let from = |settings: Settings| {
            Secret::from_file("token", &how("https://code.example"), &settings)
        };
        let chosen = from(Settings {
            by_person: file.clone(),
            by_author: BTreeMap::new(),
        })
        .unwrap();
        assert_eq!(chosen.token, TOKEN);
        let error = from(Settings {
            by_person: BTreeMap::new(),
            by_author: file,
        })
        .unwrap_err();
        assert!(error.problem.contains("doesn’t say where"), "{error}");
    }

    #[test]
    fn a_short_one_has_a_warning() {
        for (token, warns) in [("123456789012345", true), ("1234567890123456", false)] {
            let how = how("https://code.example");
            let secret = Secret::new("token", token, &how, &Settings::default()).unwrap();
            assert_eq!(secret.warning().is_some(), warns);
        }
        // The author chose the name.
        let how = how("https://code.example");
        let secret = Secret::new("a\u{1b}[2J\u{202e}", "12345678", &how, &Settings::default());
        let warning = secret.unwrap().warning().unwrap();
        assert!(warning.starts_with("`a�[2J�` is short"), "{warning:?}");
    }

    #[test]
    fn only_its_own_server_gets_it() {
        let secret = secret();
        let gets = |url: &str| secret.for_url(&Url::parse(url).unwrap()).is_some();
        assert!(gets("https://code.example/api"));
        for url in [
            "http://code.example",
            "https://code.example:444",
            "https://x.code.example",
            "https://a@code.example",
        ] {
            assert!(!gets(url), "{url}");
        }
    }

    #[test]
    fn it_is_hidden() {
        let secrets = [secret()];
        let hide = |text: &str| hide_text(&secrets, text);
        assert_eq!(
            hide(&format!("a {TOKEN} b {TOKEN}{TOKEN}")),
            "a ••• b ••••••"
        );
        assert_eq!(hide(r#""made-up\/0123+abc=""#), r#""•••""#);
        assert_eq!(hide("?t=made-up%2F0123%2Babc%3D&u"), "?t=•••&u");
        assert_eq!(hide("?t=made-up%2f0123%2babc%3d&u"), "?t=•••&u");
        // TOKEN is `made-up/0123+abc=`. Each character can be written in a way of its own.
        for written in [
            r"made-up/0123\u002Babc\u003d",
            r"made-up\u002f0123\u002babc=",
            r"\u006dade-up/0123+abc=",
            r"made-up\\/0123\\u002Babc=",
            "made-up&#47;0123&#43;abc&#61;",
            "made-up&#x2F;0123&#x2b;abc&#x3D;",
            "made-up&#0047;0123&#X002B;abc=",
            "made-up&sol;0123&plus;abc&equals;",
            "made-up/0123%2Babc=",
            "%6D%61de%2dup%2f0123+abc%3D",
            "made-up%252F0123%25252Babc=",
        ] {
            assert_eq!(hide(&format!("<{written}>")), "<•••>", "{written}");
        }
        for other in [
            "made-up/0123+abd=",
            "made-up/0123%2Cabc=",
            r"made-up/0123\u002Cabc=",
            "made-up/0123&#44;abc=",
            "made-up/0123&#;abc=",
            "made-up/0123+abc",
            "%",
            "&#",
            r"\u00",
        ] {
            assert_eq!(hide(other), other);
        }
        let with = |token: &str, text: &str| {
            let how = how("https://code.example");
            let secret = Secret::new("token", token, &how, &Settings::default()).unwrap();
            hide_text(&[secret], text)
        };
        assert_eq!(with("a<b>c&d'%25", "a&lt;b&gt;c&amp;d&apos;%25"), "•••");
        assert_eq!(with("a<b>c&d'%25", "a%3Cb%3Ec%26d'%2525"), "•••");
        assert_eq!(hide("made-up"), "made-up");
        assert_eq!(hide(""), "");
        let debug = format!("{secrets:?} {:?}", secrets[0].value);
        assert!(!debug.contains("0123"), "{debug}");
    }

    #[test]
    fn what_can_not_be_a_token() {
        let how = how("https://code.example");
        for token in [
            "",
            "short",
            "two words",
            "a\nb-0123456",
            "é-01234567",
            "a,b-0123456",
        ] {
            let error = Secret::new("token", token, &how, &Settings::default()).unwrap_err();
            assert!(error.problem.contains("isn’t a token"), "{error}");
            assert!(token.is_empty() || !error.to_string().contains(token));
        }
    }

    #[test]
    fn an_extension_can_say_it_wrong() {
        for (header, form) in [
            ("host", "{}"),
            ("a b", "{}"),
            ("x-key", "key"),
            ("x-key", "{}{}"),
            ("x-key", "a\n{}"),
        ] {
            let how = How {
                header: header.to_owned(),
                form: form.to_owned(),
                ..how("https://code.example")
            };
            let error = Secret::new("token", TOKEN, &how, &Settings::default()).unwrap_err();
            assert!(error.todo.contains("author"), "{error}");
            assert!(!error.to_string().contains(TOKEN));
        }
        let open = Secret::new("t", TOKEN, &how("{server}"), &{
            let server = ("server".to_owned(), "http://nas.example".to_owned());
            Settings {
                by_person: BTreeMap::from([server]),
                by_author: BTreeMap::new(),
            }
        });
        let error = open.unwrap_err();
        assert!(error.problem.contains("Others could read"), "{error}");
    }

    #[test]
    fn a_file_that_others_can_read_is_not_used() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("token");
        let name = file.to_str().unwrap();
        let read_with = |text: &str, mode: u32| {
            fs::write(&file, text).unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
            read(name)
        };
        assert_eq!(
            read_with(&format!("{TOKEN}\nmore\n"), 0o600),
            Ok(TOKEN.to_owned())
        );
        for mode in [0o640, 0o604, 0o620, 0o666] {
            let error = read_with(TOKEN, mode).unwrap_err();
            assert!(error.todo.contains("chmod 600"), "{error}");
        }
        assert!(read_with("\n", 0o600).is_err());
        for name in [
            "token",
            "",
            "/nowhere/token",
            "/dev/zero",
            folder.path().to_str().unwrap(),
        ] {
            assert!(read(name).is_err(), "{name}");
        }
    }
}
