//! Servers on this computer, and running an extension against them.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use flab_extension::{
    Change, Code, Host, How, Job, Limits, Network, Program, Programs, Reach, Secret, Sent,
    Settings, Trouble, Why,
};
use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::CryptoProvider;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

pub const TOKEN: &str = "made-up-0123456789abcdef";

/// The program from `examples/`, which `cargo test` builds before it runs this.
pub fn sandbox() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let places = test.ancestors().map(|dir| dir.join("examples/sandbox"));
    let program = places.into_iter().find(|place| place.is_file());
    program.expect("build it with: cargo build -p flab-extension --examples")
}

/// A request that arrived.
#[derive(Clone, Debug)]
pub struct Asked {
    pub method: String,
    /// With what comes after `?`.
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Asked {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut named = self.headers.iter().filter(|(it, _)| it == name);
        let first = named.next().map(|(_, value)| value.as_str());
        assert!(named.next().is_none(), "{name} is there twice");
        first
    }
}

pub enum Reply {
    /// Status, more headers, and the body.
    Say(u16, Vec<(&'static str, String)>, Vec<u8>),
    /// As it is, and then the connection is closed.
    Raw(Vec<u8>),
    HangUp,
    Never,
}

pub fn ok(body: impl Into<Vec<u8>>) -> Reply {
    Reply::Say(200, Vec::new(), body.into())
}

pub fn to(status: u16, address: &str) -> Reply {
    Reply::Say(status, vec![("location", address.to_owned())], Vec::new())
}

/// Dropping it ends it.
pub struct Server {
    pub url: String,
    pub port: u16,
    asked: Arc<Mutex<Vec<Asked>>>,
    _work: JoinSet<()>,
}

impl Server {
    pub fn forget(&self) {
        self.asked.lock().unwrap().clear();
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

type Answer = Arc<dyn Fn(&Asked) -> Reply + Send + Sync>;

pub async fn serve(answer: impl Fn(&Asked) -> Reply + Send + Sync + 'static) -> Server {
    listen(None, Arc::new(answer)).await
}

/// One with a certificate for `name`. Also gives the certificate that signed it.
pub async fn serve_tls(
    name: &str,
    answer: impl Fn(&Asked) -> Reply + Send + Sync + 'static,
) -> (Server, Vec<u8>) {
    let mut params = CertificateParams::new(Vec::new()).unwrap();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let issuer = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
    let key = KeyPair::generate().unwrap();
    let params = CertificateParams::new(vec![name.to_owned()]).unwrap();
    let certificate = params.signed_by(&key, &issuer).unwrap();
    let key = PrivateKeyDer::try_from(key.serialize_der()).unwrap();
    #[expect(deprecated, reason = "the same as in Flab")]
    let provider: CryptoProvider = tokio_rustls::rustls::crypto::ring::default_provider();
    let config = ServerConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone()], key)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let server = listen(Some(acceptor), Arc::new(answer)).await;
    (server, issuer.der().to_vec())
}

async fn listen(tls: Option<TlsAcceptor>, answer: Answer) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::default();
    let into = Arc::clone(&asked);
    let mut work = JoinSet::new();
    work.spawn(async move {
        let mut connections = JoinSet::new();
        while let Ok((stream, _)) = listener.accept().await {
            // Else each answer would wait for 40 ms, because it's written in two parts.
            stream.set_nodelay(true).unwrap();
            let (tls, answer, into) = (tls.clone(), answer.clone(), Arc::clone(&into));
            connections.spawn(async move {
                match tls {
                    None => talk(stream, answer, into).await,
                    Some(tls) => {
                        if let Ok(stream) = tls.accept(stream).await {
                            talk(stream, answer, into).await;
                        }
                    }
                }
            });
        }
    });
    Server {
        url: format!("http://127.0.0.1:{port}"),
        port,
        asked,
        _work: work,
    }
}

async fn talk(
    mut stream: impl AsyncRead + AsyncWrite + Unpin,
    answer: Answer,
    into: Arc<Mutex<Vec<Asked>>>,
) {
    let mut read = Vec::new();
    loop {
        let Some(asked) = request(&mut stream, &mut read).await else {
            return;
        };
        into.lock().unwrap().push(asked.clone());
        match answer(&asked) {
            Reply::Say(status, headers, body) => {
                let mut head = format!(
                    "HTTP/1.1 {status} Fine\r\ncontent-length: {}\r\n",
                    body.len()
                );
                for (name, value) in headers {
                    head += &format!("{name}: {value}\r\n");
                }
                head += "\r\n";
                let _ = stream.write_all(head.as_bytes()).await;
                if asked.method != "HEAD" && stream.write_all(&body).await.is_err() {
                    return;
                }
                let _ = stream.flush().await;
            }
            Reply::Raw(all) => {
                let _ = stream.write_all(&all).await;
                let _ = stream.shutdown().await;
                return;
            }
            Reply::HangUp => return,
            Reply::Never => std::future::pending::<()>().await,
        }
    }
}

async fn request(stream: &mut (impl AsyncRead + Unpin), read: &mut Vec<u8>) -> Option<Asked> {
    let end = loop {
        if let Some(end) = read.windows(4).position(|part| part == b"\r\n\r\n") {
            break end;
        }
        if stream.read_buf(read).await.ok()? == 0 {
            return None;
        }
    };
    let head = String::from_utf8(read.drain(..end + 4).collect()).unwrap();
    let mut lines = head.trim_end().split("\r\n");
    let mut words = lines.next()?.split(' ');
    let (method, path) = (words.next()?.to_owned(), words.next()?.to_owned());
    let headers = lines.map(|line| {
        let (name, value) = line.split_once(':').unwrap();
        (name.to_lowercase(), value.trim().to_owned())
    });
    let headers: Vec<_> = headers.collect();
    let length = headers.iter().find(|(name, _)| name == "content-length");
    let length = length.map_or(0, |(_, value)| value.parse().unwrap());
    while read.len() < length {
        if stream.read_buf(read).await.ok()? == 0 {
            return None;
        }
    }
    Some(Asked {
        method,
        path,
        headers,
        body: read.drain(..length).collect(),
    })
}

/// One extension, and all that a person and its file say about it.
#[derive(Clone)]
pub struct Try {
    pub job: Job,
    pub network: Option<Network>,
    named: Vec<String>,
    settings: BTreeMap<String, String>,
}

impl Try {
    /// The body of the function that yields.
    pub fn of(body: &str) -> Self {
        Self::whole(&format!(
            "export default async function* ({{ settings, signedIn, fetch }}) {{\n{body}\n}}\n"
        ))
    }

    /// A whole module.
    pub fn whole(code: &str) -> Self {
        let code = code.to_owned();
        Self::with(Code::TypeScript { code, map: None })
    }

    /// Asks one server, and gives what it says.
    pub fn get(address: &str, init: &str) -> Self {
        Self::of(&format!(
            "const answer = await fetch({address}, {init}); \
             yield {{ note: 'GOT ' + (await answer.text()).slice(0, 200) }}"
        ))
    }

    /// A component of WebAssembly.
    pub fn component(code: Vec<u8>) -> Self {
        Self::with(Code::WebAssembly(code))
    }

    /// Bash that speaks the contract.
    pub fn bash(script: &str) -> Self {
        Self::with(Code::Program(Program {
            words: ["bash", "-c", script].map(str::to_owned).into(),
            folder: std::env::temp_dir(),
            environment: vec![("PATH".into(), std::env::var_os("PATH").unwrap())],
            contract: Some(1),
        }))
    }

    /// Asks one thing with the contract itself, without what the engine does first. Gives the answer
    /// as it is.
    pub fn raw(question: &Value) -> Self {
        let script = "read -r first; printf '%s\\n' \"$ASK\"; read -r answer; \
                      printf '{\"note\": %s}\\n' \"$answer\"";
        let mut it = Self::bash(script);
        let Code::Program(program) = &mut it.job.code else {
            unreachable!()
        };
        let variable = ("ASK".into(), question.to_string().into());
        program.environment.push(variable);
        it
    }

    fn with(code: Code) -> Self {
        let job = Job {
            code,
            give: "flab/ticket".to_owned(),
            settings: Settings::default(),
            reach: Reach::default(),
            secrets: Vec::new(),
            changes: false,
            programs: Programs::default(),
            limits: Limits {
                time: Duration::from_secs(20),
                ..Limits::default()
            },
            kept: None,
            about: None,
            find: Vec::new(),
            change: None,
        };
        Self {
            job,
            network: None,
            named: Vec::new(),
            settings: BTreeMap::new(),
        }
    }

    pub fn setting(mut self, name: &str, value: &str) -> Self {
        self.settings.insert(name.to_owned(), value.to_owned());
        self.job.settings = Settings {
            by_person: self.settings.clone(),
            by_author: BTreeMap::new(),
        };
        self
    }

    /// A server in the file of the extension.
    pub fn talks_to(mut self, named: &str) -> Self {
        self.named.push(named.to_owned());
        self
    }

    /// A server that the person wrote into the connection.
    pub fn server(self, address: &str) -> Self {
        self.setting("server", address).talks_to("{server}")
    }

    /// Signs in at `{server}`.
    pub fn signed_in(mut self) -> Self {
        let how = How {
            server: "{server}".to_owned(),
            header: "authorization".to_owned(),
            form: "token {}".to_owned(),
        };
        let secret = Secret::new("token", TOKEN, &how, &self.job.settings);
        self.job.secrets.push(secret.unwrap());
        self
    }

    pub fn names(mut self, names: &[(&str, &str)], certificate: Vec<u8>) -> Self {
        let names = names
            .iter()
            .map(|(name, address)| ((*name).to_owned(), address.parse::<IpAddr>().unwrap()));
        self.network = Some(Network::made_up(names, certificate));
        self
    }

    /// A program that its file names, at a real place on this computer.
    pub fn runs(mut self, name: &str, at: &std::path::Path) -> Self {
        let found = &mut self.job.programs.found;
        found.insert(name.to_owned(), at.to_owned());
        self
    }

    /// Where its programs start, and what they get.
    pub fn starts_in(mut self, folder: &std::path::Path) -> Self {
        self.job.programs.folder = folder.to_owned();
        let variable = ("PATH".into(), std::env::var_os("PATH").unwrap_or_default());
        self.job.programs.environment = vec![variable];
        self
    }

    pub fn changes(mut self) -> Self {
        self.job.changes = true;
        self
    }

    /// A person pressed a button, which sends this.
    pub fn press(mut self, server: &str, path: &str) -> Self {
        self.job.change = Some(Change {
            told: json!({"what": "reply", "id": "a", "text": "Go on"}),
            method: "POST".to_owned(),
            server: server.to_owned(),
            path: path.to_owned(),
            body: Some(json!({"text": "Go on", "key": "k1"})),
        });
        self
    }

    pub fn limits(mut self, change: impl FnOnce(&mut Limits)) -> Self {
        change(&mut self.job.limits);
        self
    }

    pub async fn run(mut self) -> Said {
        let start = Instant::now();
        match Reach::new(&self.named, &self.job.settings) {
            Ok(reach) => self.job.reach = reach,
            Err(trouble) => {
                return Said {
                    lines: Vec::new(),
                    end: Err(trouble),
                    log: String::new(),
                    sent: Sent::No,
                    took: start.elapsed(),
                };
            }
        }
        let mut host = Host::new(vec![sandbox().into_os_string()]);
        if let Some(network) = self.network {
            host = host.with_network(network);
        }
        let mut lines = Vec::new();
        let finished = host
            .ask(&self.job, |line| {
                lines.push(String::from_utf8_lossy(line).into_owned());
            })
            .await;
        Said {
            lines,
            end: finished.end,
            log: finished.log,
            sent: finished.sent,
            took: start.elapsed(),
        }
    }
}

/// What came of it.
#[derive(Debug)]
pub struct Said {
    pub lines: Vec<String>,
    pub end: Result<(), Trouble>,
    pub log: String,
    pub sent: Sent,
    pub took: Duration,
}

impl Said {
    /// The one note that it gave.
    pub fn note(&self) -> String {
        assert_eq!(self.end, Ok(()), "{self:?}");
        assert_eq!(self.lines.len(), 1, "{self:?}");
        let line: Value = serde_json::from_str(&self.lines[0]).unwrap();
        match &line["note"] {
            Value::String(note) => note.clone(),
            other => other.to_string(),
        }
    }

    /// Why it failed.
    pub fn trouble(&self) -> &Trouble {
        self.end.as_ref().expect_err(&format!("{:?}", self.lines))
    }

    #[track_caller]
    pub fn failed(&self, why: Why, problem: &str) {
        let trouble = self.trouble();
        assert_eq!(trouble.why, why, "{self:?}");
        assert!(trouble.problem.contains(problem), "{trouble}");
    }

    pub fn hides_the_token(&self) -> bool {
        !format!("{self:?}").contains(TOKEN)
    }
}

/// Instead of Flab's own process, something that Bash does.
pub fn another(script: &str) -> Host {
    let words = ["/usr/bin/env", "bash", "-c", script];
    Host::new(words.iter().map(Into::into).collect())
}
