//! A small server on this computer, and Flab's core asking it through a connection, as the page
//! makes it do. No test reaches another computer.

#![allow(dead_code, reason = "each file of tests uses a part of it")]

use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flab_build::Builder;
use flab_core::Core;
use flab_core::tools::{Agents, Tools};
use flab_extension::Host;
use flab_runner::asker::{Asker, Who};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct Asked {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
    pub authorization: Option<String>,
    /// All of them, and nothing for a text that isn't JSON.
    pub headers: BTreeMap<String, String>,
    pub body: Value,
}

#[derive(Clone, Debug)]
pub struct Said {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: String,
    /// How long it takes to answer.
    pub after: Duration,
}

pub fn ok(body: &Value) -> Said {
    said(200, body.to_string())
}

pub fn said(status: u16, body: impl Into<String>) -> Said {
    Said {
        status,
        headers: Vec::new(),
        body: body.into(),
        after: Duration::ZERO,
    }
}

pub struct Server {
    pub url: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Server {
    pub fn new(answer: impl Fn(&Asked) -> Said + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        let answer = Arc::new(answer);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (kept, answer) = (kept.clone(), answer.clone());
                thread::spawn(move || serve(stream.unwrap(), &kept, &*answer));
            }
        });
        Self { url, asked }
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

/// One request on a connection that is closed after its answer.
fn serve(
    mut stream: std::net::TcpStream,
    kept: &Mutex<Vec<Asked>>,
    answer: &(dyn Fn(&Asked) -> Said + Send + Sync),
) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut first = String::new();
    if reader.read_line(&mut first).unwrap_or(0) == 0 {
        return;
    }
    let mut words = first.split(' ');
    let method = words.next().unwrap().to_owned();
    let address = words.next().unwrap();
    let address = url::Url::parse(&format!("http://here{address}")).unwrap();
    let (mut authorization, mut length) = (None, 0);
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(": ") {
            headers.insert(name.to_owned(), value.to_owned());
            match name {
                "authorization" => authorization = Some(value.to_owned()),
                "content-length" => length = value.parse().unwrap(),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    let one = Asked {
        method,
        path: address.path().to_owned(),
        query: address.query_pairs().into_owned().collect(),
        authorization,
        headers,
        body: serde_json::from_slice(&body).unwrap_or_default(),
    };
    kept.lock().unwrap().push(one.clone());
    let said = answer(&one);
    thread::sleep(said.after);
    // Status 0 hangs up without a word.
    if said.status == 0 {
        return;
    }
    let headers: String = said
        .headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let _ = write!(
        stream,
        "HTTP/1.1 {} X\r\nconnection: close\r\ncontent-length: {}\r\n{headers}\r\n{}",
        said.status,
        said.body.len(),
        said.body
    );
}

pub fn person() -> Asker {
    Asker {
        who: Who::Person,
        through: None,
    }
}

fn start(data: &Path) -> Tools {
    let program = env!("CARGO_BIN_EXE_flab");
    let core = Core::open(data, vec!["unused".into()]).unwrap();
    let builder = Builder::new(vec![program.into(), "build-tool".into()]);
    let host = Host::new(vec![program.into(), "sandbox".into()]);
    let (library, more, token) = (String::new(), Vec::new(), "t".to_owned());
    Tools::new(core, builder, host, library, more, token, false).unwrap()
}

/// Flab with a data folder and a Flab repository of its own.
pub struct Flab {
    pub dir: tempfile::TempDir,
    pub tools: Tools,
}

impl Flab {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        // It makes the folder for its data, which others can't open.
        drop(Core::open(&data, vec!["unused".into()]).unwrap());
        let about = json!({ "flab_repository": dir.path().join("flab") });
        fs::write(data.join("settings.json"), about.to_string()).unwrap();
        let tools = start(&data);
        Self { dir, tools }
    }

    /// Flab as it is after another start, which knows only what is in its files.
    pub fn starts_again(&mut self) {
        self.tools = start(&self.dir.path().join("data"));
    }

    pub fn write(&self, file: &str, text: &str) {
        let file = self.dir.path().join("flab").join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// A file with a token, outside of the Flab repository.
    pub fn token(&self, name: &str, token: &str) -> PathBuf {
        let file = self.dir.path().join(name);
        fs::write(&file, format!("{token}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        file
    }

    /// Writes a connection, and allows it as a person who was asked.
    pub async fn connect(&self, name: &str, uses: &str, title: &str, settings: &Value) -> Value {
        let connection = json!({"uses": uses, "title": title, "settings": settings});
        self.write(&format!("connections/{name}.yaml"), &connection.to_string());
        let question = self.tools.connection_asks(name, &person()).await.unwrap();
        let Some(question) = question else {
            return Value::Null;
        };
        let question = serde_json::to_value(question).unwrap();
        let content = question["content"].as_str().unwrap();
        let by = person();
        let allow = self.tools.allow_connection(name, content, &by);
        allow.await.unwrap();
        question
    }

    /// The lines of the journal.
    pub fn journal(&self) -> Vec<Value> {
        let lines = fs::read_to_string(self.journal_file()).unwrap_or_default();
        let lines = lines
            .lines()
            .map(|line| serde_json::from_str(line).unwrap());
        lines.collect()
    }

    /// The one of this month, or one that isn't there.
    pub fn journal_file(&self) -> PathBuf {
        let folder = self.dir.path().join("data/journal");
        let files = fs::read_dir(&folder).into_iter().flatten().flatten();
        let last = files.map(|file| file.path()).max();
        last.unwrap_or_else(|| folder.join("none"))
    }

    /// What the page gets once no connection is being asked any more.
    pub async fn look(&self, again: bool) -> Agents {
        let by = person();
        let mut look = self.tools.look_at_agents(None, again, None, &by).await;
        loop {
            let now = look.unwrap();
            if now.connections.iter().all(|one| !one.asking) {
                return now;
            }
            look = self
                .tools
                .look_at_agents(Some(&now.stamp), false, None, &by)
                .await;
        }
    }
}

/// The agent with this id.
pub fn agent<'a>(look: &'a Agents, id: &str) -> &'a Value {
    let found = look.agents.iter().find(|one| one["id"] == id);
    found.unwrap_or_else(|| panic!("there is no agent {id}: {:#?}", look.agents))
}

pub fn path(path: &Path) -> String {
    path.display().to_string()
}
