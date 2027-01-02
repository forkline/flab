//! Behaves like Chromium towards `look_at_page`, without drawing a page: it speaks the DevTools
//! protocol over the pipes 3 and 4, and asks the server for the page itself. It follows a redirect
//! only if it is let go on. Each picture has the size that it was asked for. It ends when its pipe is
//! closed.
//!
//! A page says in its text what it does: `never loads`, `goes to <address>`, `error <words>`,
//! `<number> high`.

use std::fs::{self, File};
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

const FRAME: &str = "PAGE";

struct Fake {
    to: File,
    from: BufReader<File>,
    width: u32,
    height: u32,
    page: u32,
}

fn main() {
    let profile =
        std::env::args().find_map(|arg| arg.strip_prefix("--user-data-dir=").map(String::from));
    let profile = profile.expect("a profile of its own");
    assert_eq!(fs::read_dir(profile).unwrap().count(), 0, "it is empty");
    let pipe = |number: u32| {
        fs::OpenOptions::new()
            .read(number == 3)
            .write(number == 4)
            .open(format!("/dev/fd/{number}"))
    };
    let mut fake = Fake {
        to: pipe(4).unwrap(),
        from: BufReader::new(pipe(3).unwrap()),
        width: 0,
        height: 0,
        page: 0,
    };
    while let Some(asked) = fake.next() {
        fake.answer(&asked);
    }
}

impl Fake {
    fn next(&mut self) -> Option<Value> {
        let mut message = Vec::new();
        self.from.read_until(0, &mut message).unwrap();
        message.pop()?;
        Some(serde_json::from_slice(&message).unwrap())
    }

    fn say(&mut self, message: &Value) {
        // Nobody listens any more once the pipe is closed.
        let _ = self.to.write_all(format!("{message}\0").as_bytes());
    }

    fn event(&mut self, method: &str, params: &Value) {
        self.say(&json!({"method": method, "params": params, "sessionId": "SESSION"}));
    }

    fn answer(&mut self, asked: &Value) {
        let params = &asked["params"];
        let number = |value: &Value| u32::try_from(value.as_u64().unwrap()).unwrap();
        let result = match asked["method"].as_str().unwrap() {
            "Target.createTarget" => json!({"targetId": FRAME}),
            "Target.attachToTarget" => json!({"sessionId": "SESSION"}),
            "Emulation.setDeviceMetricsOverride" => {
                self.width = number(&params["width"]);
                self.height = number(&params["height"]);
                json!({})
            }
            "Page.navigate" => {
                self.say(&json!({"id": asked["id"], "result": {"frameId": FRAME}}));
                self.go(params["url"].as_str().unwrap());
                return;
            }
            "Page.getLayoutMetrics" => json!({
                "cssContentSize": {"height": self.page},
                "cssLayoutViewport": {"clientWidth": self.width},
            }),
            "Page.captureScreenshot" => {
                let whole = params["clip"]["height"].as_f64();
                #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let height = whole.map_or(self.height, |height| height as u32);
                json!({"data": BASE64.encode(picture(self.width, height))})
            }
            _ => json!({}),
        };
        self.say(&json!({"id": asked["id"], "result": result}));
    }

    fn go(&mut self, to: &str) {
        let mut at = to.to_owned();
        for _ in 0..10 {
            if !self.may_go(&at) {
                return;
            }
            let (head, body) = ask(&at);
            if let Some(next) = head
                .lines()
                .find_map(|line| line.strip_prefix("location: "))
            {
                // A browser says the whole address, also if the server named only a path.
                at = if next.starts_with('/') {
                    let (server, _) = at["http://".len()..].split_once('/').unwrap();
                    format!("http://{server}{next}")
                } else {
                    next.to_owned()
                };
                continue;
            }
            self.event(
                "Page.frameNavigated",
                &json!({"frame": {"id": FRAME, "url": at}}),
            );
            self.page = self.height;
            let mut ends = true;
            for line in body.lines() {
                if let Some(next) = line.strip_prefix("goes to ") {
                    self.may_go(next);
                } else if let Some(error) = line.strip_prefix("error ") {
                    let error =
                        json!({"type": "error", "args": [{"type": "string", "value": error}]});
                    self.event("Runtime.consoleAPICalled", &error);
                } else if let Some(high) = line.strip_suffix(" high") {
                    self.page = high.parse().unwrap();
                } else if line == "never loads" {
                    ends = false;
                }
            }
            for name in ["load", "networkIdle"].into_iter().filter(|_| ends) {
                self.event(
                    "Page.lifecycleEvent",
                    &json!({"frameId": FRAME, "name": name}),
                );
            }
            return;
        }
    }

    fn may_go(&mut self, to: &str) -> bool {
        let paused = json!({"requestId": "1", "frameId": FRAME, "request": {"url": to}});
        self.event("Fetch.requestPaused", &paused);
        loop {
            let Some(asked) = self.next() else {
                return false;
            };
            match asked["method"].as_str().unwrap() {
                "Fetch.continueRequest" => return true,
                "Fetch.failRequest" => return false,
                _ => self.answer(&asked),
            }
        }
    }
}

fn ask(address: &str) -> (String, String) {
    let (server, path) = address["http://".len()..].split_once('/').unwrap();
    let mut server_side = TcpStream::connect(server).unwrap();
    server_side
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    // In one piece, as the servers of the tests read it.
    let asked = format!("GET /{path} HTTP/1.1\r\nhost: {server}\r\nconnection: close\r\n\r\n");
    server_side.write_all(asked.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = server_side.read_to_string(&mut answer);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or_default();
    (head.to_lowercase(), body.to_owned())
}

/// A white PNG of this size. Nothing in it is compressed.
fn picture(width: u32, height: u32) -> Vec<u8> {
    let row = [vec![0], vec![255; width.div_ceil(8) as usize]].concat();
    let rows = row.repeat(height as usize);
    let mut data = vec![0x78, 1];
    let parts = rows.chunks(0xffff);
    let last = parts.len() - 1;
    for (number, part) in parts.enumerate() {
        let length = u16::try_from(part.len()).unwrap();
        data.push(u8::from(number == last));
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(part);
    }
    let (a, b) = rows.iter().fold((1, 0), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    data.extend((b << 16 | a).to_be_bytes());
    let size = [width.to_be_bytes(), height.to_be_bytes()].concat();
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    // One bit for each pixel, black or white.
    png.extend(chunk(*b"IHDR", &[&size[..], &[1, 0, 0, 0, 0]].concat()));
    png.extend(chunk(*b"IDAT", &data));
    png.extend(chunk(*b"IEND", &[]));
    png
}

fn chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
    let named = [&kind[..], data].concat();
    let mut check = u32::MAX;
    for byte in &named {
        check ^= u32::from(*byte);
        for _ in 0..8 {
            check = (check >> 1) ^ (0xedb8_8320 * (check & 1));
        }
    }
    let length = u32::try_from(data.len()).unwrap();
    [&length.to_be_bytes()[..], &named, &(!check).to_be_bytes()].concat()
}
