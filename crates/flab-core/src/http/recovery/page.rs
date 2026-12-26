//! Writes HTML. All text that isn't written here goes through [`text`].

use std::fmt::Write;
use std::sync::LazyLock;

use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use regex::Regex;

use super::PATH;
use crate::secret;

/// Characters that draw nothing, or that a person can't tell from a space: control and format
/// characters, line ends that only some programs know, other spaces, blanks of some scripts, and
/// what no font has to draw. The same as `exactly` in the page's `asks.ts`.
static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}\p{Co}\p{Cn}\u{a0}\u{1680}\u{2000}-\u{200a}\u{202f}\u{205f}\u{3000}\u{2800}\u{13441}\u{13442}\u{16fe4}\u{1d159}]",
    )
    .expect("it is a fixed pattern")
});

/// Every character of it is what it looks like.
pub fn is_plain(text: &str) -> bool {
    !HIDDEN.is_match(text)
}

/// Every character that counts can be seen. Line breaks and tabs stay.
pub fn visibly(text: &str) -> std::borrow::Cow<'_, str> {
    HIDDEN.replace_all(text, |found: &regex::Captures| {
        let one = found[0].chars().next().unwrap_or_default();
        match one {
            '\n' | '\t' => one.to_string(),
            _ => format!("⟨{:04X}⟩", u32::from(one)),
        }
    })
}

/// Text from anywhere, as it can stand between tags and in a quoted attribute.
pub fn text(text: &str) -> String {
    escape(&visibly(text))
}

/// The same for a value that a form sends back, which has to stay as it is.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for one in text.chars() {
        match one {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '\r' => escaped.push_str("&#13;"),
            '\n' => escaped.push_str("&#10;"),
            '\0' => {}
            _ => escaped.push(one),
        }
    }
    escaped
}

/// A block of text as it is, with its lines.
pub fn block(label: &str, content: &str) -> String {
    let content = visibly(content);
    // A line break right after the tag doesn't count, so one is written for the text to keep its.
    let escaped: Vec<_> = content.split('\n').map(escape).collect();
    format!(
        "<p class=\"label\">{}</p><pre>\n{}</pre>",
        text(label),
        escaped.join("\n")
    )
}

/// A button that sends the key and these fields.
pub struct Button<'a> {
    pub label: &'a str,
    pub action: &'a str,
    pub fields: &'a [(&'a str, &'a str)],
}

/// What can't be taken back. The second press of a double click on the screen before mustn't do it.
const DECIDES: [&str; 6] = ["allow", "deny", "skip", "answer-run", "cancel", "stop"];

/// The start of a form, with the key.
pub fn form(key: &str, action: &str, fields: &[(&str, &str)]) -> String {
    let class = if DECIDES.contains(&action) {
        " class=\"decides\""
    } else {
        ""
    };
    let mut form = format!("<form method=\"post\" action=\"{PATH}\"{class}>");
    for (name, value) in [("key", key), ("do", action)].iter().chain(fields) {
        let _ = write!(
            form,
            "<input type=\"hidden\" name=\"{name}\" value=\"{}\">",
            escape(value)
        );
    }
    form
}

pub fn button(key: &str, one: &Button) -> String {
    format!(
        "{}<button>{}</button></form>",
        form(key, one.action, one.fields),
        text(one.label)
    )
}

const STYLE: &str = "
:root { color-scheme: light dark; }
body { margin: 0 auto; max-width: 52rem; padding: 0 12px 48px; font: 16px/1.5 system-ui, sans-serif;
  background: Canvas; color: CanvasText;
  overflow-wrap: anywhere; }
h1 { font-size: 1.4rem; }
h2 { font-size: 1.15rem; margin-top: 2rem; }
h3 { font-size: 1rem; margin: 0 0 4px; }
section.card, li { border: 1px solid GrayText; border-radius: 8px; padding: 10px 12px; margin: 0 0 10px; }
ul { list-style: none; padding: 0; }
pre { white-space: pre-wrap; overflow-wrap: anywhere; direction: ltr; unicode-bidi: isolate;
  background: color-mix(in srgb, CanvasText 7%, Canvas); border-radius: 6px; padding: 8px 10px;
  margin: 0 0 8px; font-size: .875rem; }
.label, .quiet { color: color-mix(in srgb, CanvasText 70%, Canvas); margin: 6px 0 2px; font-size: .9rem; }
.notice { border: 2px solid Highlight; border-radius: 8px; padding: 8px 12px; }
.buttons { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 8px; }
form { margin: 0; }
.buttons + form, .quiet + form, .quiet + ul, .quiet + section { margin-top: 8px; }
button, input[type=text] { font: inherit; min-height: 44px; padding: 6px 14px; }
.decides button { animation: settle .7s step-end; }
@keyframes settle { from { visibility: hidden; } }
input[type=text] { width: 100%; box-sizing: border-box; margin-bottom: 8px; }
textarea { font: inherit; width: 100%; box-sizing: border-box; margin: 2px 0 8px; }
a { display: inline-block; padding: 10px 0; }
:focus-visible { outline: 3px solid Highlight; outline-offset: 2px; }
";

/// A whole page. `body` is HTML.
pub fn page(port: u16, status: StatusCode, title: &str, body: &str) -> Response {
    // Only for the one style sheet. Without random numbers there is no style, and all else works.
    let nonce = secret::new().unwrap_or_default();
    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width\">\n<title>{title}</title>\n\
         <link rel=\"icon\" href=\"data:,\">\n<style nonce=\"{nonce}\">{STYLE}</style>\n</head>\n\
         <body>\n<main>\n{body}\n</main>\n</body>\n</html>\n",
        title = text(title),
    );
    let policy = format!(
        "default-src 'none'; style-src 'nonce-{nonce}'; img-src data:; \
         form-action http://localhost:{port}{PATH}; frame-ancestors 'none'; base-uri 'none'"
    );
    let headers = [
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::REFERRER_POLICY, "same-origin".to_owned()),
    ];
    (status, headers, Html(html)).into_response()
}

pub fn sign_in(port: u16, status: StatusCode, problem: Option<&str>) -> Response {
    let problem = problem
        .map(|problem| format!("<p class=\"notice\" role=\"alert\">{}</p>", text(problem)))
        .unwrap_or_default();
    let body = format!(
        "<h1>Flab recovery screen</h1>{problem}\
         <p>Run <code>flab open --no-browser</code> in a terminal, and paste the link that it prints. \
         It works once, within two minutes.</p>\
         <form method=\"post\" action=\"{PATH}\">\
         <label for=\"code\">Link from <code>flab open</code></label>\
         <input type=\"text\" id=\"code\" name=\"code\" autocomplete=\"off\" spellcheck=\"false\" required>\
         <button>Sign in</button></form>"
    );
    page(port, status, "Flab recovery", &body)
}
