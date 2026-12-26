//! Which servers an extension reaches. Only Flab's own process decides that. See
//! `docs/decisions/0075-where-typescript-runs.md#which-servers`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

use crate::host::Trouble;
use crate::settings::Settings;

/// The servers that an extension names, for one connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach(Vec<Server>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Server {
    scheme: String,
    host: Host<String>,
    port: u16,
    /// A person wrote it into the connection, and not the author into the extension.
    by_person: bool,
}

/// Where an address is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Where {
    Here,
    /// A network at home or in a company.
    Home,
    /// Behind the address of a provider, or in a private network over the internet.
    Shared,
    Internet,
    /// No server has it, or it only has secrets of this computer.
    Nowhere,
}

impl Reach {
    /// `named` are the servers in the file of the extension, such as `https://api.example`,
    /// `https://{team}.example.com` or `{server}`, and `settings` what the person wrote.
    ///
    /// Only a server that is a whole setting, with a value that a person wrote, is one that the person
    /// chose. It can be at home.
    pub fn new(named: &[String], settings: &Settings) -> Result<Self, Trouble> {
        let mut servers = Vec::new();
        for pattern in named {
            if let Some((address, by_person)) = fill(pattern, settings)? {
                servers.push(server(&address, by_person)?);
            }
        }
        Ok(Self(servers))
    }

    /// The servers as Flab reads them, for a person: what is shown is what is asked. Never show
    /// the text of a setting or of the extension’s file as a server.
    pub fn shown(&self) -> Vec<String> {
        let mut shown: Vec<_> = self.0.iter().map(Server::shown).collect();
        shown.sort();
        shown.dedup();
        shown
    }

    /// Whether the extension names the server of this address.
    pub(crate) fn has(&self, url: &Url) -> bool {
        self.of(url).next().is_some()
    }

    fn of(&self, url: &Url) -> impl Iterator<Item = &Server> {
        let is_plain = url.username().is_empty() && url.password().is_none();
        let (host, port) = (url.host().map(|host| host.to_owned()), port(url));
        self.0.iter().filter(move |server| {
            is_plain
                && server.scheme == url.scheme()
                && server.port == port
                && Some(&server.host) == host.as_ref()
        })
    }

    /// Whether the server of `url` may have this address. A name can lead anywhere.
    pub(crate) fn allows(&self, url: &Url, address: IpAddr) -> Result<(), &'static str> {
        let mut why = "isn’t one of its servers";
        for server in self.of(url) {
            match server.allows(address) {
                Ok(()) => return Ok(()),
                Err(reason) => why = reason,
            }
        }
        Err(why)
    }

    /// The first server that a token can't be sent to, because others could read it on the way.
    pub(crate) fn unsafe_for_tokens(&self) -> Option<String> {
        let open = |server: &&Server| server.scheme == "http" && !server.says_here();
        let server = self.0.iter().find(open)?;
        Some(server.shown())
    }
}

impl Server {
    /// `https://api.example:8443`: the scheme, the name in ASCII and lower case, and the port if
    /// it isn’t the usual one. Requests go to this, so a person is shown this.
    fn shown(&self) -> String {
        let usual = if self.scheme == "http" { 80 } else { 443 };
        if self.port == usual {
            format!("{}://{}", self.scheme, self.host)
        } else {
            format!("{}://{}:{}", self.scheme, self.host, self.port)
        }
    }

    /// Its own name says that it's this computer, or which one.
    fn says_here(&self) -> bool {
        match &self.host {
            Host::Domain(name) => name == "localhost" || name.ends_with(".localhost"),
            Host::Ipv4(address) => where_is((*address).into()) == Where::Here,
            Host::Ipv6(address) => where_is((*address).into()) == Where::Here,
        }
    }

    fn allows(&self, address: IpAddr) -> Result<(), &'static str> {
        let place = where_is(address);
        if place == Where::Nowhere {
            return Err("leads to an address that no server has");
        }
        if !self.by_person {
            return if place == Where::Internet {
                Ok(())
            } else {
                Err("leads to this computer or this network, and only a person can choose that")
            };
        }
        if self.says_here() {
            return if place == Where::Here {
                Ok(())
            } else {
                Err("should be this computer, and leads to another one")
            };
        }
        // With https, a program on this computer can't pretend to be that name.
        match (self.scheme.as_str(), place) {
            ("https", _) | (_, Where::Home) => Ok(()),
            (_, Where::Here) => Err("leads to this computer, and doesn’t say so"),
            _ => Err("is outside of this network, and others can read “http://” on the way"),
        }
    }
}

/// Puts the settings into a server of the file. Nothing if the whole server is a setting without a
/// value. Also says whether a person chose it.
fn fill(pattern: &str, settings: &Settings) -> Result<Option<(String, bool)>, Trouble> {
    let whole = pattern
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .filter(|name| !name.contains(['{', '}']));
    if let Some(name) = whole {
        let found = settings.get(name).filter(|(value, _)| !value.is_empty());
        return Ok(found.map(|(value, by_person)| (value.to_owned(), by_person)));
    }
    let filled = filled(pattern, |name| {
        let value = settings.get(name).map_or("", |(value, _)| value);
        // Else `evil.example/` would become the server, and the rest a path.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
        if value.is_empty() || !value.chars().all(is_plain) {
            return Err(Trouble::refused(
                format!("“{value}” can’t be a part of the address “{pattern}”."),
                format!(
                    "Write only letters, digits, dots and dashes as `{name}` in the connection."
                ),
            ));
        }
        Ok(Some(value))
    })?;
    Ok(Some((filled, false)))
}

/// Puts a value into each `{name}` of `pattern`, once: never into a value. A name without one stays
/// as it is. What a person is shown is filled by this too, so that it can't differ from what is asked.
pub fn filled<'a, E>(
    pattern: &str,
    mut value: impl FnMut(&str) -> Result<Option<&'a str>, E>,
) -> Result<String, E> {
    let mut filled = String::new();
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('{') {
        let Some((name, after)) = after.split_once('}') else {
            break;
        };
        filled += before;
        match value(name)? {
            Some(value) => filled += value,
            None => filled = filled + "{" + name + "}",
        }
        rest = after;
    }
    Ok(filled + rest)
}

fn server(address: &str, by_person: bool) -> Result<Server, Trouble> {
    let wrong = |why: &str| {
        let todo = if by_person {
            "Write it like “https://codeberg.org” in the connection."
        } else {
            "This is a mistake in the extension. Tell its author."
        };
        let problem = format!("“{}” can’t be used as a server: {why}.", plainly(address));
        Trouble::refused(problem, todo)
    };
    let server = read(address).map_err(|why| wrong(&why))?;
    if server.scheme == "http" && !by_person {
        return Err(wrong("it doesn’t begin with “https://”"));
    }
    Ok(Server {
        by_person,
        ..server
    })
}

/// The one place that decides which server a text names. A person is shown [`Server::shown`] of
/// it, and never the text: so the text has to begin with exactly that. Else a file that somebody
/// else wrote could name a server that reads as another one, such as with a letter of another
/// alphabet, a backslash before an `@`, or an address written as one number. Says why not.
fn read(address: &str) -> Result<Server, String> {
    if let Some(odd) = address.chars().find(|c| !c.is_ascii_graphic()) {
        let what = if odd.is_ascii() {
            "a space or a character that can’t be seen".to_owned()
        } else {
            format!(
                "the character {}, which isn’t a plain one and can look like one. A name with \
                 other letters is written in its form with “xn--”",
                plainly(&odd.to_string())
            )
        };
        return Err(format!("it has {what} in it"));
    }
    if address.contains('\\') {
        return Err("it has a backslash in it, which programs read in different ways".into());
    }
    let url = Url::parse(address).map_err(|_| "it isn’t an address")?;
    if !matches!(url.scheme(), "https" | "http") {
        return Err("it doesn’t begin with “https://”".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("it has a name or a password in it".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("it has more than a server and a path".into());
    }
    let host = url.host().ok_or("it has no server")?;
    let server = Server {
        scheme: url.scheme().to_owned(),
        host: host.to_owned(),
        port: port(&url),
        by_person: false,
    };
    if matches!(&server.host, Host::Domain(name) if name.ends_with('.')) {
        return Err("its name ends with a dot".into());
    }
    // Upper case, a port that goes without saying, `%41`, and an IP address as `2130706433`,
    // `0x7f.1` or `127.1` are all read as something that isn’t written there.
    let shown = server.shown();
    let rest = address.strip_prefix(shown.as_str());
    if !rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/')) {
        return Err(format!(
            "Flab reads it as “{shown}”, which isn’t what is written"
        ));
    }
    Ok(server)
}

/// A text of somebody else inside a message, with every character that isn’t a plain one as its
/// number.
fn plainly(text: &str) -> String {
    let mut plain = String::new();
    for character in text.chars() {
        if character.is_ascii_graphic() || character == ' ' {
            plain.push(character);
        } else {
            plain += &format!("⟨{:04X}⟩", u32::from(character));
        }
    }
    plain
}

pub(crate) fn port(url: &Url) -> u16 {
    url.port_or_known_default().unwrap_or(0)
}

/// `https://api.example:8443`, for messages.
pub(crate) fn server_of(url: &Url) -> String {
    match (url.host_str(), url.port()) {
        (Some(host), Some(port)) => format!("{}://{host}:{port}", url.scheme()),
        (Some(host), None) => format!("{}://{host}", url.scheme()),
        (None, _) => format!("{}:", url.scheme()),
    }
}

fn where_is(address: IpAddr) -> Where {
    match address {
        IpAddr::V4(address) => where_is_v4(address),
        IpAddr::V6(address) => where_is_v6(address),
    }
}

fn where_is_v4(address: Ipv4Addr) -> Where {
    let [a, b, c, d] = address.octets();
    match (a, b, c, d) {
        (127, ..) => Where::Here,
        (10, ..) | (172, 16..=31, ..) | (192, 168, ..) => Where::Home,
        // One of these has the secrets of machines in a cloud, as 169.254.169.254 below.
        (100, 100, 100, 200) => Where::Nowhere,
        (100, 64..=127, ..) => Where::Shared,
        // This network, the own link, for protocols, for examples, for measuring, for many at once,
        // and what was never given out.
        (0, ..)
        | (169, 254, ..)
        | (192, 0, 0 | 2, _)
        | (198, 18..=19, ..)
        | (198, 51, 100, _)
        | (203, 0, 113, _)
        | (224.., ..) => Where::Nowhere,
        _ => Where::Internet,
    }
}

fn where_is_v6(address: Ipv6Addr) -> Where {
    if address.is_loopback() {
        return Where::Here;
    }
    if let Some(inside) = address.to_ipv4_mapped() {
        return where_is_v4(inside);
    }
    let parts = address.segments();
    let v4 = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        where_is_v4(Ipv4Addr::new(a, b, c, d))
    };
    match parts {
        // A network that has only IPv6 reaches others like this. What counts is where that is.
        [0x64, 0xff9b, 0, 0, 0, 0, high, low] => v4(high, low),
        [0x2002, high, low, ..] => match v4(high, low) {
            Where::Internet => Where::Internet,
            _ => Where::Nowhere,
        },
        // The secrets of machines in a cloud.
        [0xfd00, 0x0ec2, ..] => Where::Nowhere,
        // The same for one network, which can have the IPv4 address in other places too.
        [0x64, 0xff9b, 1, 0, 0, 0, high, low] => v4(high, low),
        [0x64, 0xff9b, ..] => Where::Nowhere,
        [0xfc00..=0xfdff, ..] => Where::Home,
        // For protocols and tunnels, and for examples.
        [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x3fff, 0..=0xfff, ..] => Where::Nowhere,
        [0x2000..=0x3fff, ..] => Where::Internet,
        _ => Where::Nowhere,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn map(settings: &[(&str, &str)]) -> BTreeMap<String, String> {
        let settings = settings.iter();
        settings
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn reach(named: &str, by_person: &[(&str, &str)]) -> Result<Reach, Trouble> {
        let settings = Settings {
            by_person: map(by_person),
            by_author: BTreeMap::new(),
        };
        Reach::new(&[named.to_owned()], &settings)
    }

    /// The author would else reach the router of everybody who leaves a field alone.
    #[test]
    fn a_default_is_not_what_the_person_chose() {
        let with = |by_person: &[(&str, &str)], server: &str| {
            let settings = Settings {
                by_person: map(by_person),
                by_author: map(&[("server", server)]),
            };
            Reach::new(&["{server}".to_owned()], &settings)
        };
        for server in ["http://192.168.1.1", "http://localhost:3000"] {
            assert!(with(&[], server).unwrap_err().todo.contains("author"));
        }
        let home = "https://nas.example";
        let suggested = with(&[], home).unwrap();
        assert!(allows(&suggested, home, "93.184.216.34").is_ok());
        assert!(allows(&suggested, home, "192.168.1.1").is_err());
        let chosen = with(&[("server", home)], home).unwrap();
        assert!(allows(&chosen, home, "192.168.1.1").is_ok());
    }

    fn allows(reach: &Reach, url: &str, address: &str) -> Result<(), &'static str> {
        reach.allows(&Url::parse(url).unwrap(), address.parse().unwrap())
    }

    #[test]
    fn where_addresses_are() {
        for (address, expected) in [
            ("127.0.0.1", Where::Here),
            ("127.9.9.9", Where::Here),
            ("::1", Where::Here),
            ("::ffff:127.0.0.1", Where::Here),
            ("64:ff9b::127.0.0.1", Where::Here),
            ("10.0.0.1", Where::Home),
            ("172.16.0.1", Where::Home),
            ("172.32.0.1", Where::Internet),
            ("192.168.1.1", Where::Home),
            ("fd12:3456::1", Where::Home),
            ("::ffff:192.168.1.1", Where::Home),
            ("64:ff9b::192.168.1.1", Where::Home),
            ("100.64.0.1", Where::Shared),
            ("100.128.0.1", Where::Internet),
            ("0.0.0.0", Where::Nowhere),
            ("0.1.2.3", Where::Nowhere),
            ("169.254.169.254", Where::Nowhere),
            ("100.100.100.200", Where::Nowhere),
            ("::ffff:169.254.169.254", Where::Nowhere),
            ("fd00:ec2::254", Where::Nowhere),
            ("192.0.2.1", Where::Nowhere),
            ("192.0.1.1", Where::Internet),
            ("198.19.255.255", Where::Nowhere),
            ("224.0.0.1", Where::Nowhere),
            ("255.255.255.255", Where::Nowhere),
            ("::", Where::Nowhere),
            ("::127.0.0.1", Where::Nowhere),
            ("fe80::1", Where::Nowhere),
            ("fec0::1", Where::Nowhere),
            ("ff02::1", Where::Nowhere),
            ("2001:db8::1", Where::Nowhere),
            ("2001::1", Where::Nowhere),
            ("2002:7f00:1::", Where::Nowhere),
            ("2002:c0a8:101::", Where::Nowhere),
            ("2002:808:808::", Where::Internet),
            // Another way to IPv4, for one network. Only with the address at its end.
            ("64:ff9b:1::127.0.0.1", Where::Here),
            ("64:ff9b:1::192.168.1.1", Where::Home),
            ("64:ff9b:1::169.254.169.254", Where::Nowhere),
            ("64:ff9b:1::93.184.216.34", Where::Internet),
            ("64:ff9b:1:7f00:0:100::", Where::Nowhere),
            ("64:ff9b:1:c0a8:1:100::", Where::Nowhere),
            ("93.184.216.34", Where::Internet),
            ("2606:4700::1111", Where::Internet),
            ("64:ff9b::93.184.216.34", Where::Internet),
        ] {
            assert_eq!(where_is(address.parse().unwrap()), expected, "{address}");
        }
    }

    /// A person agrees to what they are shown, and that is [`Reach::shown`]. So a text that is read
    /// as another server than it shows is no server at all.
    #[test]
    fn a_server_is_only_a_text_that_is_read_as_what_it_shows() {
        let of = |server: &str| reach("{server}", &[("server", server)]);
        for (written, shown) in [
            ("https://codeberg.org", "https://codeberg.org"),
            ("https://codeberg.org/", "https://codeberg.org"),
            ("https://git.example:8443/forge", "https://git.example:8443"),
            ("https://codeberg.xn--rg-emc", "https://codeberg.xn--rg-emc"),
            ("http://127.0.0.1:3000", "http://127.0.0.1:3000"),
            ("http://[::1]:3000/", "http://[::1]:3000"),
            ("https://evil.example/@codeberg.org", "https://evil.example"),
        ] {
            assert_eq!(of(written).unwrap().shown(), [shown], "{written}");
        }
        for (written, why) in [
            // A Cyrillic letter, which the parser turns into another name.
            ("https://codeberg.\u{43e}rg", "⟨043E⟩"),
            ("https://b\u{fc}cher.example", "“xn--”"),
            // The parser takes what is before the backslash, and a person what is after the `@`.
            ("https://evil.example\\@codeberg.org", "a backslash"),
            ("https://me@codeberg.org", "a name or a password"),
            ("https://me:secret@codeberg.org", "a name or a password"),
            ("http://2130706433", "“http://127.0.0.1”"),
            ("http://0177.0.0.1", "“http://127.0.0.1”"),
            ("http://0x7f.0.0.1", "“http://127.0.0.1”"),
            ("http://127.1", "“http://127.0.0.1”"),
            ("http://[0:0:0:0:0:0:0:1]", "“http://[::1]”"),
            ("https://codeberg.org.", "ends with a dot"),
            ("https://Codeberg.org", "“https://codeberg.org”"),
            ("HTTPS://codeberg.org", "“https://codeberg.org”"),
            ("https://codeberg.org:443", "“https://codeberg.org”"),
            ("https://codeberg.org:08443", "“https://codeberg.org:8443”"),
            ("https://code%62erg.org", "“https://codeberg.org”"),
            ("https:codeberg.org", "“https://codeberg.org”"),
            ("https:///codeberg.org", "“https://codeberg.org”"),
            ("https://codeberg.org\u{202e}", "⟨202E⟩"),
            ("https://code\u{ad}berg.org", "⟨00AD⟩"),
            ("https://code\tberg.org", "can’t be seen"),
            (" https://codeberg.org", "a space"),
            ("https://codeberg.org?x", "more than a server"),
            ("ftp://codeberg.org", "“https://”"),
            ("codeberg.org", "isn’t an address"),
        ] {
            let error = of(written).unwrap_err();
            assert!(error.problem.contains(why), "{written:?}: {error}");
            assert!(error.todo.contains("https://codeberg.org"), "{error}");
            // The sentence itself can’t hide or turn anything either.
            let is_plain = |c: char| c.is_ascii_graphic() || " “”’⟨⟩".contains(c);
            assert!(error.problem.chars().all(is_plain), "{error}");
        }
        // The author’s own servers are read by the same.
        for named in ["https://API.example", "https://api.example\\@codeberg.org"] {
            assert!(reach(named, &[]).unwrap_err().todo.contains("author"));
        }
    }

    #[test]
    fn a_server_that_the_author_wrote_is_on_the_internet() {
        let reach = reach("https://api.example", &[]).unwrap();
        let url = "https://api.example/a?b";
        assert_eq!(allows(&reach, url, "93.184.216.34"), Ok(()));
        for address in [
            "127.0.0.1",
            "192.168.1.1",
            "100.64.0.1",
            "169.254.169.254",
            "::1",
            "fd12::1",
            "::ffff:10.0.0.1",
        ] {
            assert!(allows(&reach, url, address).is_err(), "{address}");
        }
    }

    #[test]
    fn a_server_that_a_person_wrote_can_be_at_home() {
        let of = |server: &str| reach("{server}", &[("server", server)]).unwrap();
        for (server, address, is_allowed) in [
            ("http://127.0.0.1:3000", "127.0.0.1", true),
            ("http://localhost", "::1", true),
            ("http://git.localhost", "127.0.0.1", true),
            ("http://localhost", "192.168.1.1", false),
            ("http://nas.example", "192.168.1.1", true),
            ("http://192.168.1.1", "192.168.1.1", true),
            ("http://nas.example", "127.0.0.1", false),
            ("https://nas.example", "127.0.0.1", true),
            ("http://nas.example", "93.184.216.34", false),
            ("http://nas.example", "100.64.0.1", false),
            ("https://nas.example", "100.64.0.1", true),
            ("https://nas.example", "93.184.216.34", true),
            ("https://nas.example", "169.254.169.254", false),
            ("http://169.254.169.254", "169.254.169.254", false),
        ] {
            let is = allows(&of(server), server, address).is_ok();
            assert_eq!(is, is_allowed, "{server} at {address}");
        }
    }

    #[test]
    fn a_setting_in_an_address_is_only_a_name() {
        let named = "https://{team}.api.example";
        let ours = reach(named, &[("team", "acme-1")]).unwrap();
        assert!(ours.has(&Url::parse("https://acme-1.api.example/x").unwrap()));
        // The author wrote the end of it, so it isn't one that the person chose.
        let home = allows(&ours, "https://acme-1.api.example", "192.168.1.1");
        assert!(home.is_err());
        for team in [
            "",
            "evil.example/",
            "evil.example#",
            "a@b",
            "a:1",
            "ä",
            "{x}",
        ] {
            let error = reach(named, &[("team", team)]).unwrap_err();
            assert!(error.todo.contains("`team`"), "{team}: {error}");
        }
    }

    #[test]
    fn what_can_not_be_a_server() {
        for (named, server, why) in [
            ("{server}", "code.example", "it isn’t an address"),
            ("{server}", "ftp://code.example", "begin with"),
            ("{server}", "file:///etc", "begin with"),
            ("{server}", "https://ana:pw@code.example", "a password"),
            ("{server}", "https://code.example/?a", "more than"),
            ("http://api.example", "", "begin with"),
            ("https://", "", "it isn’t an address"),
        ] {
            let error = reach(named, &[("server", server)]).unwrap_err();
            assert!(error.problem.contains(why), "{}", error.problem);
        }
        // One that the person can leave out.
        assert_eq!(reach("{server}", &[]), Ok(Reach::default()));
    }

    #[test]
    fn only_exactly_the_named_server() {
        let reach = reach("https://api.example:8443/v1", &[]).unwrap();
        let has = |url: &str| reach.has(&Url::parse(url).unwrap());
        assert!(has("https://api.example:8443/other"));
        assert!(has("https://API.example:8443"));
        for url in [
            "https://api.example",
            "http://api.example:8443",
            "https://api.example.:8443",
            "https://api.example.evil.example:8443",
            "https://ana@api.example:8443",
            "https://:pw@api.example:8443",
        ] {
            assert!(!has(url), "{url}");
        }
    }

    #[test]
    fn a_token_is_not_sent_where_others_can_read_it() {
        for (server, is_safe) in [
            ("https://code.example", true),
            ("http://127.0.0.1:3000", true),
            ("http://localhost:3000", true),
            ("http://[::1]:3000", true),
            ("http://nas.example", false),
            ("http://192.168.1.1", false),
        ] {
            let reach = reach("{server}", &[("server", server)]).unwrap();
            assert_eq!(reach.unsafe_for_tokens().is_none(), is_safe, "{server}");
        }
    }
}
