//! The address of a repository, such as `github.com/acme/shop`. This is the only place that reads
//! one, so everything compares them the same way. See
//! `docs/decisions/0103-a-repository-is-an-address.md`.

/// Longer than any that a host takes.
const LONGEST: usize = 300;

/// The address in its one form: the host, with a port if it is the one of the page, and the whole
/// path, written as it was. Nothing if it isn't the address of a repository, such as `acme/shop`
/// without a host. What has characters that are hidden or look like others isn't one either.
///
/// A user name and a password are never in what this returns.
pub fn repository_address(text: &str) -> Option<String> {
    if text.len() > LONGEST * 2 || !text.bytes().all(|byte| byte.is_ascii_graphic()) {
        return None;
    }
    let (host, port, path) = if let Some((scheme, rest)) = text.split_once("://") {
        let usual = match scheme.to_ascii_lowercase().as_str() {
            "https" => Some("443"),
            "http" => Some("80"),
            // The port of SSH or of Git isn't the one of the page.
            "ssh" | "git" | "git+ssh" | "ssh+git" => None,
            _ => return None,
        };
        let (authority, path) = rest.split_once('/')?;
        let (host, port) = host_and_port(without_user(authority))?;
        let port = port.filter(|port| usual.is_some_and(|usual| *port != usual));
        (host, port, path)
    } else {
        let (first, rest) = text.split_once('/').unwrap_or((text, ""));
        match first.split_once(':') {
            // `host:8443/acme/shop`, with no user.
            Some((host, port)) if is_port(port) && !first.contains('@') => (host, Some(port), rest),
            // The short form of SSH, `git@host:acme/shop.git`.
            Some(_) => {
                let (authority, path) = text.split_once(':')?;
                (without_user(authority), None, path.trim_start_matches('/'))
            }
            // Without a scheme, only a dot tells a host from the name of an owner.
            None => {
                let host = without_user(first);
                if !host.trim_end_matches('.').contains('.') && host != "localhost" {
                    return None;
                }
                (host, None, rest)
            }
        }
    };
    let host = host.strip_suffix('.').unwrap_or(host);
    if !is_host(host) {
        return None;
    }
    let path = path.trim_end_matches('/');
    let end = path.len().checked_sub(4);
    let path = match end.filter(|end| path[*end..].eq_ignore_ascii_case(".git")) {
        Some(end) => path[..end].trim_end_matches('/'),
        None => path,
    };
    if !path.split('/').all(is_name) {
        return None;
    }
    let port = port.map(|port| format!(":{port}")).unwrap_or_default();
    let address = format!("{host}{port}/{path}");
    (address.len() <= LONGEST).then_some(address)
}

/// Whether two addresses are one repository: without a difference between capital and small
/// letters. What isn't an address is the same as nothing.
pub fn same_repository(a: &str, b: &str) -> bool {
    let read = |text| repository_address(text).map(|it| it.to_ascii_lowercase());
    read(a).is_some_and(|a| Some(a) == read(b))
}

/// Whether there is a password, or a token in its place, in what should be an address. Then it is
/// neither kept nor shown.
pub fn has_password(text: &str) -> bool {
    let (scheme, rest) = match text.split_once("://") {
        Some((scheme, rest)) => (Some(scheme.to_ascii_lowercase()), rest),
        None => (None, text),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let user = match authority.rsplit_once('@') {
        Some((user, _)) => user,
        // A password with a `/` in it.
        None if scheme.is_some() && authority.contains(':') => {
            return rest.contains('@') && host_and_port(authority).is_none();
        }
        None => return false,
    };
    // Over the web, a name alone is often a token.
    user.contains(':') || scheme.is_some_and(|scheme| scheme.starts_with("http"))
}

fn without_user(authority: &str) -> &str {
    authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
}

fn is_port(port: &str) -> bool {
    !port.is_empty()
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok()
}

fn host_and_port(authority: &str) -> Option<(&str, Option<&str>)> {
    let end = authority.rfind(']').map_or(0, |end| end + 1);
    match authority[end..].rfind(':') {
        Some(at) => {
            let port = &authority[end + at + 1..];
            is_port(port).then(|| (&authority[..end + at], Some(port)))
        }
        None => Some((authority, None)),
    }
}

fn is_host(host: &str) -> bool {
    if let Some(inside) = host.strip_prefix('[').and_then(|it| it.strip_suffix(']')) {
        return !inside.is_empty()
            && inside
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() || byte == b':' || byte == b'.');
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    })
}

/// One name of a path. No host takes others, and some of them would mislead.
fn is_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~+".contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_form_for_every_way_of_writing_it() {
        for text in [
            "github.com/acme/shop",
            "https://github.com/acme/shop",
            "https://github.com/acme/shop.git",
            "https://github.com/acme/shop/",
            "https://github.com/acme/shop.GIT/",
            "http://github.com/acme/shop",
            "https://robin@github.com/acme/shop",
            "https://robin:hunter2@github.com/acme/shop.git",
            "https://github.com:443/acme/shop",
            "git@github.com:acme/shop.git",
            "git@github.com:/acme/shop",
            "github.com:acme/shop",
            "ssh://git@github.com/acme/shop.git",
            "ssh://git@github.com:2222/acme/shop.git",
            "git://github.com:9418/acme/shop",
            "HTTPS://github.com./acme/shop",
        ] {
            assert_eq!(
                repository_address(text).as_deref(),
                Some("github.com/acme/shop"),
                "{text}"
            );
        }
    }

    #[test]
    fn ports_deeper_paths_and_capital_letters_stay() {
        for (text, address) in [
            (
                "https://forge.test:8443/acme/shop",
                "forge.test:8443/acme/shop",
            ),
            ("forge.test:8443/acme/shop", "forge.test:8443/acme/shop"),
            ("localhost:3000/acme/shop", "localhost:3000/acme/shop"),
            (
                "http://127.0.0.1:3000/acme/shop",
                "127.0.0.1:3000/acme/shop",
            ),
            ("https://[::1]:3000/acme/shop", "[::1]:3000/acme/shop"),
            (
                "GitLab.example.com/Group/sub/Shop",
                "GitLab.example.com/Group/sub/Shop",
            ),
            ("git@forge:acme/shop", "forge/acme/shop"),
            ("example.com/shop", "example.com/shop"),
        ] {
            assert_eq!(repository_address(text).as_deref(), Some(address), "{text}");
        }
        assert!(same_repository(
            "git@GitHub.com:Acme/Shop.git",
            "github.com/acme/shop"
        ));
        assert!(!same_repository(
            "github.com/acme/shop",
            "gitlab.com/acme/shop"
        ));
        assert!(!same_repository(
            "github.com/acme/shop",
            "github.com/robin/shop"
        ));
        assert!(!same_repository("acme/shop", "acme/shop"));
    }

    #[test]
    fn what_is_no_address_is_unknown() {
        for text in [
            "",
            "shop",
            "acme/shop",
            "group/sub/shop",
            "github.com",
            "github.com/",
            "https://github.com",
            "/home/robin/shop",
            "./shop",
            "../shop.git",
            "file:///srv/shop.git",
            "ftp://example.com/shop",
            "github.com/acme/../shop",
            "github.com//shop",
            "github.com/acme/shop?token=abc",
            "github.com/acme/shop#readme",
            "github.com/acme/%73hop",
            "github.com/acme/shop name",
            "github.com/acme/sh\u{200b}op",
            "github.com/acme/shop\u{202e}",
            "g\u{456}thub.com/acme/shop",
            "github.com/acme/shop\n",
            "https://user:pa/ss@example.com/acme/shop",
            "https://user:12/34@example.com/acme/shop",
        ] {
            assert_eq!(repository_address(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_password_is_never_part_of_it() {
        for text in [
            "https://robin:hunter2@github.com/acme/shop",
            "https://hunter2@github.com/acme/shop",
            "https://robin:hun@ter2@github.com/acme/shop",
            "ssh://git:hunter2@github.com/acme/shop",
            "git:hunter2@github.com/acme/shop",
            "https://robin:hun/ter2@github.com/acme/shop",
        ] {
            assert!(has_password(text), "{text}");
            let address = repository_address(text).unwrap_or_default();
            assert!(!address.contains("hun") && !address.contains('@'), "{text}");
        }
        for text in [
            "github.com/acme/shop",
            "git@github.com:acme/shop.git",
            "ssh://git@github.com/acme/shop",
            "https://forge.test:8443/acme/shop",
            "acme/shop",
        ] {
            assert!(!has_password(text), "{text}");
        }
    }
}
