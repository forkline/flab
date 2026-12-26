//! Addresses, for `URL` in the code of an extension. Flab's side reads them again.

use rquickjs::prelude::Opt;
use url::Position::{
    AfterHost, AfterPath, AfterPort, AfterQuery, BeforeHost, BeforePath, BeforePort,
};
use url::Url;

/// The parts of an address in the order of `web.js`, or nothing if it isn't one. With `part` and
/// `value`, one of them is changed first.
pub fn address(
    text: String,
    base: Opt<Option<String>>,
    part: Opt<String>,
    value: Opt<String>,
) -> Option<Vec<String>> {
    let mut url = match base.0.flatten() {
        Some(base) => Url::parse(&base).ok()?.join(&text).ok()?,
        None => Url::parse(&text).ok()?,
    };
    if let (Some(part), Some(value)) = (part.0, value.0) {
        change(&mut url, &part, &value);
    }
    let some = |text: &str| {
        if text.len() > 1 {
            text.to_owned()
        } else {
            String::new()
        }
    };
    Some(vec![
        url.as_str().to_owned(),
        format!("{}:", url.scheme()),
        url.username().to_owned(),
        url.password().unwrap_or("").to_owned(),
        url[BeforeHost..AfterPort].to_owned(),
        url[BeforeHost..AfterHost].to_owned(),
        url[BeforePort..AfterPort].to_owned(),
        url[BeforePath..AfterPath].to_owned(),
        some(&url[AfterPath..AfterQuery]),
        some(&url[AfterQuery..]),
        url.origin().ascii_serialization(),
    ])
}

/// As in the web, what doesn't fit changes nothing.
fn change(url: &mut Url, part: &str, value: &str) {
    let some = (!value.is_empty()).then_some(value);
    let _: Result<(), ()> = match part {
        "protocol" => url.set_scheme(value.trim_end_matches(':')),
        "username" => url.set_username(value),
        "password" => url.set_password(some),
        "host" => {
            let (host, port) = match value.rsplit_once(':') {
                Some((host, port)) if !port.ends_with(']') => (host, port.parse().ok()),
                _ => (value, None),
            };
            match (url.set_host(Some(host)), port) {
                (Ok(()), Some(port)) => url.set_port(Some(port)),
                _ => Ok(()),
            }
        }
        "hostname" => url.set_host(some).map_err(drop),
        "port" if value.is_empty() => url.set_port(None),
        "port" => match value.parse() {
            Ok(port) => url.set_port(Some(port)),
            Err(_) => Ok(()),
        },
        "pathname" => {
            url.set_path(value);
            Ok(())
        }
        "search" => {
            url.set_query(some.map(|text| text.trim_start_matches('?')));
            Ok(())
        }
        "hash" => {
            url.set_fragment(some.map(|text| text.trim_start_matches('#')));
            Ok(())
        }
        _ => Ok(()),
    };
}
