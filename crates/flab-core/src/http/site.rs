//! Flab's page and the tools, told apart from the API by host name.
//!
//! | Host | What it serves |
//! | --- | --- |
//! | `localhost` | The page, `/tools.json`, the API under `/api`, and under `/local-page/` the frames of [`local_pages`](super::local_pages) |
//! | `<random>.localhost` | The files of a tool that comes with Flab, and nothing else |
//! | `<random>-<key>.localhost` | The same for one of the person's own tools, and of those that they added |
//! | `127.0.0.1` | The API. Anything else goes to `localhost`, where the page's key is. |
//!
//! Flab's own files hold nothing of the user, so they need no key. The person's tools can, so only a
//! signed-in page learns the key of each. The headers are the same as in `ui/shell/server/tools.ts`.
//! `docs/decisions/0014` and `0035` say why.

use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Request, State};
use axum::http::{HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Redirect, Response};
use flab_factory::is_added_name;
use percent_encoding::percent_decode_str;

use super::local_pages::{HOLDER, LocalPages};
use super::one;
use crate::interface::{Bytes, Interface, is_tool_name};
use crate::tools::Tools;

const NO_PAGE: &str = "<!doctype html>\n<meta charset=\"utf-8\">\n<title>Flab</title>\n\
                       <p>This `flab` was built without its page. Run `pnpm install` and `pnpm build` in \
                       the `ui` folder of Flab's source, and build `flab` again with `--release`. Or \
                       choose that folder with `flab serve --ui <folder>`.</p>\n\
                       <p><a href=\"/recovery\">Your work is on the recovery screen</a>.</p>\n";

/// Runs first in the page of every tool, and says when somebody pressed something there.
const FIRST: &str = include_str!("../../../../ui/shell/server/first.js");

/// Its name in the folder of every tool. It's answered before the tool's own files, so none of them
/// can take its place.
const FIRST_FILE: &str = "flab-first.js";

pub struct Site {
    pub interface: Interface,
    pub tools: Tools,
    pub local_pages: LocalPages,
    pub port: u16,
}

/// Answers everything that isn't for the API. The API checks the host again by itself.
///
/// Each connection to the page's address is for one request. When Flab ends, a browser sends what had
/// no answer yet once more, if it was on a connection that was used before. By then another program
/// can have the port, and it would hear what the page sent.
pub async fn serve(State(site): State<Arc<Site>>, request: Request, next: Next) -> Response {
    let host = one(request.headers(), header::HOST).unwrap_or_default();
    let is_tool = is_tool_host(host, site.port);
    let mut response = answer(site, request, next).await;
    if !is_tool {
        set(&mut response, [(header::CONNECTION, "close".to_owned())]);
    }
    response
}

async fn answer(site: Arc<Site>, request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let host = one(request.headers(), header::HOST).unwrap_or_default();
    let port = site.port;
    if is_tool_host(host, port) {
        let host = host.to_owned();
        return files(request.method(), move || site.tool(&host, &path)).await;
    }
    // The recovery screen needs no file of the page, and checks each request itself.
    if path == "/api" || path.starts_with("/api/") || path == super::recovery::PATH {
        return next.run(request).await;
    }
    if host == format!("localhost:{port}") {
        return files(request.method(), move || site.page(&path)).await;
    }
    if host == format!("127.0.0.1:{port}") {
        return Redirect::temporary(&format!("http://localhost:{port}/")).into_response();
    }
    next.run(request).await
}

fn is_tool_host(host: &str, port: u16) -> bool {
    let name = host.strip_suffix(&format!(".localhost:{port}"));
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    name.is_some_and(|name| !name.is_empty() && name.chars().all(allowed))
}

/// Reads files where it doesn't hold up other requests.
async fn files(method: &Method, read: impl FnOnce() -> Response + Send + 'static) -> Response {
    if !matches!(*method, Method::GET | Method::HEAD) {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let done = tokio::task::spawn_blocking(read).await;
    done.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

impl Site {
    fn page(&self, path: &str) -> Response {
        let mut response = if let Some(id) = path.strip_prefix(HOLDER) {
            // It has a policy of its own.
            let mut holder = self.local_pages.page(id);
            set(&mut holder, [own_process()]);
            return holder;
        } else if path == "/tools.json" {
            self.interface.manifests().map(Json).into_response()
        } else {
            self.page_file(path)
        };
        let headers = [
            (header::CONTENT_SECURITY_POLICY, page_policy(self.port)),
            // Another version of Flab can be on this port tomorrow.
            (header::CACHE_CONTROL, "no-cache".to_owned()),
            own_process(),
        ];
        set(&mut response, headers);
        response
    }

    fn page_file(&self, path: &str) -> Response {
        let Some(file) = parts(path).map(|parts| file_name(&parts)) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        if let Some(bytes) = self.interface.page(&file) {
            return file_response(&file, bytes);
        }
        // Any other address is a place inside the page, which finds out itself what it means.
        if Path::new(&file).extension().is_some() && file != "index.html" && !path.ends_with('/') {
            return StatusCode::NOT_FOUND.into_response();
        }
        match self.interface.page("index.html") {
            Some(bytes) => file_response("index.html", bytes),
            None => (StatusCode::SERVICE_UNAVAILABLE, Html(NO_PAGE)).into_response(),
        }
    }

    /// A file of a tool that isn't Flab's, for a host name with its key.
    fn files_of(
        &self,
        host: &str,
        name: &str,
        version: &str,
        file: &[String],
    ) -> (String, String, Option<Bytes>) {
        let file = file_name(file);
        let key = host.split('.').next();
        let key = key.and_then(|name| name.rsplit_once('-'));
        let key = key.map_or("", |(_, key)| key);
        let bytes = self.tools.file(key, name, version, &file);
        (format!("{name}/{version}"), file, bytes)
    }

    fn tool(&self, host: &str, path: &str) -> Response {
        let parts = parts(path).unwrap_or_default();
        let named = |part: &String| is_tool_name(part);
        // The folder in the address that belongs to this tool alone, and the file.
        let (tool, file, bytes) = match parts.as_slice() {
            [local, name, version, file @ ..]
                if local == "local" && named(name) && named(version) =>
            {
                let (_, file, bytes) = self.files_of(host, name, version, file);
                (format!("local/{name}/{version}"), file, bytes)
            }
            // One of somebody else. A folder of Flab's own tools never looks like this.
            [author, name, version, file @ ..]
                if is_version(version) && is_added_name(&format!("{author}/{name}")) =>
            {
                self.files_of(host, &format!("{author}/{name}"), version, file)
            }
            [tool, file @ ..] if named(tool) => {
                let file = file_name(file);
                let bytes = self.interface.tool(tool, &file);
                (tool.clone(), file, bytes)
            }
            _ => (String::new(), String::new(), None),
        };
        let mut response = match bytes {
            _ if file == FIRST_FILE => file_response(&file, FIRST.as_bytes().into()),
            Some(bytes) if file == "index.html" => file_response(&file, with_first(&bytes)),
            Some(bytes) => file_response(&file, bytes),
            None => StatusCode::NOT_FOUND.into_response(),
        };
        let headers = [
            (
                header::CONTENT_SECURITY_POLICY,
                tool_policy(host, &tool, self.port),
            ),
            // The policy above doesn't cover WebRTC, DNS lookups or connections opened ahead of a
            // blocked navigation, and a host name alone can carry data out. This header does.
            // Chromium has it since version 152.
            (
                HeaderName::from_static("connection-allowlist"),
                "(response-origin)".to_owned(),
            ),
            (header::REFERRER_POLICY, "no-referrer".to_owned()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
            // The sandboxed page has no origin, so its own module scripts count as cross-origin.
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_owned()),
        ];
        set(&mut response, headers);
        response
    }
}

/// The page of a tool, with [`FIRST`] before all that the tool wrote.
fn with_first(page: &[u8]) -> Bytes {
    let page = page.strip_prefix("\u{feff}".as_bytes()).unwrap_or(page);
    let start = format!("<!doctype html><script src=\"{FIRST_FILE}\"></script>");
    [start.as_bytes(), page].concat().into()
}

fn is_version(part: &str) -> bool {
    part.len() == 16 && part.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn set<const N: usize>(response: &mut Response, headers: [(HeaderName, String); N]) {
    for (name, value) in headers {
        let value = HeaderValue::try_from(value).expect("hosts and tool names are plain text");
        response.headers_mut().insert(name, value);
    }
}

/// Another port of `localhost` is the same site, and Chromium gives one site one process. Then a loop
/// in a shown page would stop Flab too.
fn own_process() -> (HeaderName, String) {
    let name = HeaderName::from_static("origin-agent-cluster");
    (name, "?1".to_owned())
}

/// `frame-src` also stops a tool from navigating its own frame to another site with data in the URL.
fn page_policy(port: u16) -> String {
    [
        "default-src 'self'",
        "style-src 'self' 'unsafe-inline'",
        // `blob:` for a picture that the page fetched with its key, or that was just pasted.
        "img-src 'self' data: blob:",
        // The second is only the page around a shown page. See `docs/decisions/0111`.
        &format!("frame-src http://*.localhost:{port} http://localhost:{port}{HOLDER}"),
        "object-src 'none'",
        "base-uri 'none'",
        // Only to the recovery screen, with the page's pass. Tools have their own policy.
        &format!("form-action http://localhost:{port}/recovery"),
        "frame-ancestors 'none'",
    ]
    .join("; ")
}

/// No network at all, except loading the tool's own files.
fn tool_policy(host: &str, tool: &str, port: u16) -> String {
    let own = format!("http://{host}/{tool}/");
    [
        "sandbox allow-scripts",
        "default-src 'none'",
        &format!("script-src {own}"),
        &format!("style-src {own} 'unsafe-inline'"),
        &format!("img-src {own} data: blob:"),
        &format!("font-src {own} data:"),
        "base-uri 'none'",
        "form-action 'none'",
        &format!("frame-ancestors http://localhost:{port}"),
    ]
    .join("; ")
}

/// The parts of a path in an address, unless it could lead out of its folder. Only the last one can
/// be empty.
fn parts(path: &str) -> Option<Vec<String>> {
    let path = percent_decode_str(path.strip_prefix('/')?)
        .decode_utf8()
        .ok()?;
    let parts: Vec<_> = path.split('/').map(str::to_owned).collect();
    let (last, folders) = parts.split_last()?;
    let safe = |part: &str| part != "." && part != ".." && !part.contains(['\\', '\0']);
    let named = folders.iter().all(|part| !part.is_empty() && safe(part));
    (named && safe(last)).then_some(parts)
}

/// A folder stands for its `index.html`.
fn file_name(parts: &[String]) -> String {
    let file = parts.join("/");
    if file.is_empty() || file.ends_with('/') {
        file + "index.html"
    } else {
        file
    }
}

fn file_response(file: &str, bytes: Bytes) -> Response {
    let extension = Path::new(file).extension().and_then(|text| text.to_str());
    let content_type = match extension.unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "txt" => "text/plain; charset=utf-8",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    };
    ([(header::CONTENT_TYPE, content_type)], bytes).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_in_its_folder() {
        let file = |path| parts(path).map(|parts| file_name(&parts));
        for (path, expected) in [
            ("/", "index.html"),
            ("/raw", "raw"),
            ("/raw/", "raw/index.html"),
            ("/raw/a%20b.js", "raw/a b.js"),
            ("/raw/..b/c..", "raw/..b/c.."),
            // Decoded once, so this is a strange name and not a path.
            ("/%252e%252e/x", "%2e%2e/x"),
        ] {
            assert_eq!(file(path).as_deref(), Some(expected), "{path}");
        }
        for path in [
            "",
            "*",
            "//etc/passwd",
            "/%2Fetc/passwd",
            "/raw//etc/passwd",
            "/raw/%2Fetc/passwd",
            "/..",
            "/raw/..",
            "/raw/../x",
            "/%2e%2e/x",
            "/raw/%2E./x",
            "/raw%2F..%2Fx",
            "/raw/./x",
            "/raw/..%5Cx",
            "/raw/x%00.js",
            "/raw/%FF",
        ] {
            assert_eq!(file(path), None, "{path}");
        }
    }

    #[test]
    fn flabs_script_comes_before_all_of_a_tool() {
        let start = "<!doctype html><script src=\"flab-first.js\"></script>";
        for page in ["<!doctype html><p>", "\u{feff}<!doctype html><p>"] {
            let page = with_first(page.as_bytes()).into_owned();
            assert_eq!(
                String::from_utf8(page).unwrap(),
                format!("{start}<!doctype html><p>")
            );
        }
    }

    #[test]
    fn only_one_name_before_localhost_is_a_tool() {
        for host in ["a.localhost:7", "0b1c-2_D.localhost:7"] {
            assert!(is_tool_host(host, 7), "{host}");
        }
        for host in [
            "localhost:7",
            ".localhost:7",
            "a.localhost",
            "a.localhost:70",
            "a.localhost:7.evil.example",
            "a.b.localhost:7",
            "a;b.localhost:7",
            "a.localhost.:7",
            "evil.example:7",
            "",
        ] {
            assert!(!is_tool_host(host, 7), "{host}");
        }
    }
}
