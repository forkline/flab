//! Which addresses the window goes to: Flab's own, and no others.

use tauri::Url;

fn is_on(url: &Url, port: u16) -> bool {
    // A port of 80 isn't written in an address.
    url.scheme() == "http" && url.port_or_known_default() == Some(port) && url.username().is_empty()
}

/// Flab's page, or its recovery screen.
pub fn is_page(url: &Url, port: u16) -> bool {
    is_on(url, port) && url.host_str() == Some("localhost")
}

/// What may load in the window or in one of its frames. Each opened tool has a host of its own.
pub fn may_load(url: &Url, port: u16) -> bool {
    let is_tool = |host: &str| host.ends_with(".localhost");
    is_page(url, port)
        || is_on(url, port) && url.host_str().is_some_and(is_tool)
        || matches!(url.as_str(), "about:blank" | "about:srcdoc")
}

/// The same for an address as WebKit gives it. One that can't be read is refused.
pub fn may_load_address(address: Option<&str>, port: u16) -> bool {
    let url = address.and_then(|address| Url::parse(address).ok());
    url.is_some_and(|url| may_load(&url, port))
}

/// What the system's browser may open.
pub fn is_outside(url: &Url, port: u16) -> bool {
    matches!(url.scheme(), "http" | "https") && !may_load(url, port)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(address: &str) -> (bool, bool, bool) {
        let url = Url::parse(address).unwrap();
        (
            is_page(&url, 7373),
            may_load(&url, 7373),
            is_outside(&url, 7373),
        )
    }

    #[test]
    fn only_flabs_own_addresses_load_and_only_web_links_go_out() {
        for page in [
            "http://localhost:7373/#runs",
            "http://localhost:7373/recovery",
        ] {
            assert_eq!(all(page), (true, true, false), "{page}");
        }
        assert_eq!(
            all("http://1a2b.localhost:7373/index.html"),
            (false, true, false)
        );
        assert_eq!(all("about:blank"), (false, true, false));
        for outside in [
            "https://example.com/",
            "http://localhost:8080/",
            "http://localhost/",
            "https://localhost:7373/",
            "http://localhost.example.com:7373/",
            "http://evillocalhost:7373/",
            "http://127.0.0.1:7373/",
            "http://someone@localhost:7373/",
        ] {
            assert_eq!(all(outside), (false, false, true), "{outside}");
        }
        for nowhere in [
            "tauri://localhost/",
            "ipc://localhost/",
            "asset://localhost/",
            "file:///etc/passwd",
            "data:text/html,x",
            "javascript:alert(1)",
            "mailto:a@example.com",
            "blob:http://localhost:7373/1",
            "about:config",
        ] {
            assert_eq!(all(nowhere), (false, false, false), "{nowhere}");
        }
    }

    #[test]
    fn an_address_that_cannot_be_read_does_not_load() {
        let page = Some("http://localhost:7373/");
        assert!(may_load_address(page, 7373));
        for address in [
            None,
            Some(""),
            Some("http://"),
            // WebKit reads this one.
            Some("http://xn--0t.localhost:7373/"),
        ] {
            assert!(!may_load_address(address, 7373), "{address:?}");
        }
    }
}
