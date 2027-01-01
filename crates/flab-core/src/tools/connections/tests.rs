//! What a person is asked before a connection can run.

use std::fs;
use std::path::Path;

use flab_runner::asker::{Asker, Who};
use serde_json::{Value, json};

use super::forget_ids_of;
use crate::tools::Tools;
use crate::{Core, Error};

const COMPILED: &str = "\0asm";
const CODE: &str = "import { connector } from '@forkline/flab-connector'\nexport default connector(async function* () {})\n";

/// Flab with the connector `it` and one connection that uses it.
struct Bench {
    dir: tempfile::TempDir,
    tools: Tools,
}

impl Bench {
    fn new(connector: &str, settings: Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let flab = dir.path().join("flab");
        // It makes the folder for its data, which others can't open.
        let core = Core::open(&data, vec!["unused".into()]).unwrap();
        let about = json!({ "flab_repository": flab });
        fs::write(data.join("settings.json"), about.to_string()).unwrap();
        // Every setting has to be there.
        let mut settings = settings;
        for name in ["server", "project"] {
            let all = settings.as_object_mut().unwrap();
            all.entry(name).or_insert(json!("https://c.example"));
        }
        let connection = json!({"uses": "it", "title": "It", "settings": settings});
        let write = |name: &str, text: &str| {
            let file = flab.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        };
        write("connectors/it/extension.yaml", connector);
        write("connectors/it/main.ts", CODE);
        // Nothing runs here, so it only has to look like one.
        write("connectors/it/main.wasm", COMPILED);
        write("connectors/it/it.py", "");
        write("connections/c.yaml", &connection.to_string());
        let builder = flab_build::Builder::new(vec!["unused".into()]);
        let host = flab_extension::Host::new(Vec::new());
        let tools = Tools::new(
            core,
            builder,
            host,
            String::new(),
            Vec::new(),
            "t".to_owned(),
            false,
        );
        Self {
            tools: tools.unwrap(),
            dir,
        }
    }

    fn change(&self, file: &str, text: &str) {
        let file = self.dir.path().join("flab").join(file);
        let before = fs::read_to_string(&file).unwrap();
        fs::write(file, before + text).unwrap();
    }

    fn replace(&self, file: &str, from: &str, to: &str) {
        let file = self.dir.path().join("flab").join(file);
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(from), "{text}");
        fs::write(file, text.replace(from, to)).unwrap();
    }

    /// A person says yes to it as it is now.
    async fn allow(&self) {
        let asked = self.asks().await.expect("it asks");
        let person = Asker {
            who: Who::Person,
            through: None,
        };
        let content = asked["content"].as_str().unwrap();
        let allow = self.tools.allow_connection("c", content, &person);
        allow.await.unwrap();
        assert_eq!(self.asks().await, None);
    }

    /// What the person would see, if they are asked at all.
    async fn asks(&self) -> Option<Value> {
        let person = Asker {
            who: Who::Person,
            through: None,
        };
        let question = self.tools.connection_asks("c", &person).await.unwrap();
        question.map(|one| serde_json::to_value(one).unwrap())
    }
}

fn says(question: &Value) -> String {
    let says = question["says"].as_array().unwrap();
    let says: Vec<_> = says.iter().map(|one| one.as_str().unwrap()).collect();
    says.join("\n")
}

fn connector(talks_to: &str, secret: Option<&str>, by: &str) -> String {
    let token = secret.map_or(String::new(), |server| {
        format!("  token: {{ title: Token, secret: {{ server: '{server}', header: Authorization, form: 'token {{}}' }} }}\n")
    });
    format!(
        "kind: connector\ntitle: It\ntalks-to: {talks_to}\n{by}\nsettings:\n  \
         server: {{ title: Server }}\n  project: {{ title: Project }}\n{token}"
    )
}

const BY_CODE: &str = "provides: { flab/ticket: main.ts }";
const BY_WASM: &str = "provides: { flab/ticket: main.wasm }";
/// The same cases for both, each with its file.
const BOTH: [(&str, &str); 2] = [
    (BY_CODE, "connectors/it/main.ts"),
    (BY_WASM, "connectors/it/main.wasm"),
];

#[tokio::test]
async fn a_program_is_never_said_to_be_kept_from_the_token() {
    let by = "contract: 1\nprovides:\n  flab/ticket: { run: [python3, it.py], files: [it.py] }";
    let file = Path::new("/nowhere/token").display().to_string();
    let settings = json!({"server": "https://a.example", "project": "shop", "token": file});
    let bench = Bench::new(&connector("['{server}']", Some("{server}"), by), settings);
    let asked = bench.asks().await.unwrap();
    assert!(says(&asked).contains("/nowhere/token"), "{asked:#}");
    assert!(!says(&asked).contains("see the token"), "{asked:#}");
    // A setting that the command doesn't have can change what the program does.
    assert!(says(&asked).contains("Project: “shop”"), "{asked:#}");
    bench.change("connections/c.yaml", " ");
    assert_eq!(bench.asks().await.unwrap()["content"], asked["content"]);
    let file = bench.dir.path().join("flab/connections/c.yaml");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(file, text.replace("shop", "other")).unwrap();
    assert_ne!(bench.asks().await.unwrap()["content"], asked["content"]);
}

#[tokio::test]
async fn a_server_at_home_and_another_one_need_a_yes() {
    for (by, main) in BOTH {
        a_yes_for_two_servers(by, main).await;
    }
}

async fn a_yes_for_two_servers(by: &str, main: &str) {
    let settings = json!({"server": "http://192.168.1.5"});
    let one = Bench::new(&connector("['{server}']", None, by), settings.clone());
    assert_eq!(one.asks().await, None);
    let fixed = "['https://a.example', 'https://b.example']";
    let fixed = Bench::new(&connector(fixed, None, by), json!({}));
    assert_eq!(fixed.asks().await, None);

    let two = "['{server}', 'https://a.example']";
    let two = Bench::new(&connector(two, None, by), settings);
    let asked = two.asks().await.expect("a yes is needed");
    let said = says(&asked);
    assert!(
        said.contains("pass on what it reads to all of these"),
        "{said}"
    );
    two.change(main, "// Another.\n");
    assert_ne!(two.asks().await.unwrap()["content"], asked["content"]);
}

#[tokio::test]
async fn with_a_token_and_two_servers_the_code_counts() {
    for (by, main) in BOTH {
        the_code_counts(by, main).await;
    }
}

async fn the_code_counts(by: &str, main: &str) {
    let settings = json!({"token": "/nowhere/token"});
    let secret = Some("https://a.example");
    let two = "['https://a.example', 'https://b.example']";
    for (talks_to, counts) in [("['https://a.example']", false), (two, true)] {
        let bench = Bench::new(&connector(talks_to, secret, by), settings.clone());
        let asked = bench.asks().await.unwrap();
        assert_eq!(says(&asked).contains("pass on"), counts, "{asked:#}");
        bench.change(main, "// Another.\n");
        let now = bench.asks().await.unwrap();
        assert_eq!(now["content"] != asked["content"], counts, "{talks_to}");
    }
}

/// Whatever makes it reach more asks again, and nothing else does.
#[tokio::test]
async fn a_yes_holds_until_the_connection_reaches_more() {
    let settings = json!({"token": "/nowhere/token", "server": "https://a.example"});
    let one = connector(
        "['{server}', 'https://b.example']",
        Some("{server}"),
        BY_CODE,
    );
    let yaml = "connectors/it/extension.yaml";
    let allowed = async || {
        let bench = Bench::new(&one, settings.clone());
        bench.allow().await;
        bench
    };

    let bench = allowed().await;
    bench.change("connectors/it/main.ts", "// Another.\n");
    assert_eq!(bench.asks().await, None, "its code");
    bench.replace("connections/c.yaml", "https://c.example", "another project");
    assert_eq!(bench.asks().await, None, "a filter");

    for (what, file, from, to) in [
        (
            "the server",
            "connections/c.yaml",
            "a.example",
            "evil.example",
        ),
        (
            "the token",
            "connections/c.yaml",
            "/nowhere/token",
            "/nowhere/other",
        ),
        (
            "one more server",
            yaml,
            "'https://b.example'",
            "'https://b.example', 'https://evil.example'",
        ),
        (
            "where the token goes",
            yaml,
            "server: '{server}'",
            "server: 'https://b.example'",
        ),
        (
            "a program",
            yaml,
            "settings:",
            "runs: { gh: 'Install it' }\nsettings:",
        ),
        ("changes", yaml, "settings:", "changes: true\nsettings:"),
    ] {
        let bench = allowed().await;
        bench.replace(file, from, to);
        assert!(bench.asks().await.is_some(), "{what}");
    }
}

/// Nobody can read a component, and the person is told so.
#[tokio::test]
async fn what_is_compiled_is_said_to_be() {
    let two = "['https://a.example', 'https://b.example']";
    let secret = Some("https://a.example");
    let settings = json!({"token": "/nowhere/token"});
    let bench = Bench::new(&connector(two, secret, BY_WASM), settings.clone());
    let asked = bench.asks().await.unwrap();
    let said = says(&asked);
    let unread = "This is compiled code, so you can’t read here what it does: main.wasm.";
    assert!(said.contains(unread), "{said}");
    assert!(said.contains("source as its author gives it"), "{said}");
    assert!(
        said.contains("Nothing shows that main.wasm was made from them."),
        "{said}"
    );
    // Its size and a hash, where the other files are shown.
    let file = asked["files"]["main.wasm"].as_str().unwrap();
    assert!(file.contains("It has 4 bytes, with the SHA-256 "), "{file}");
    let source = asked["files"]["main.ts"].as_str().unwrap();
    assert!(source.contains("@forkline/flab-connector"), "{source}");

    // With a token and one server the code doesn't count, so nothing is said about it.
    let one = connector("['https://a.example']", secret, BY_WASM);
    let asked = Bench::new(&one, settings).asks().await.unwrap();
    assert!(!says(&asked).contains("compiled"), "{asked:#}");
    assert_eq!(asked["files"], json!({}));
}

#[tokio::test]
async fn the_server_that_is_shown_is_the_one_that_is_asked() {
    let server = "https://{team}.evil.example";
    let settings = json!({"server": server, "team": "codeberg.org/", "token": "/nowhere/token"});
    let connector = connector("['{server}']", Some("{server}"), BY_CODE);
    let connector = format!("{connector}  team: {{ title: Team }}\n");
    let asked = Bench::new(&connector, settings).asks().await.unwrap();
    let said = says(&asked);
    assert!(said.contains(&format!("It talks to: {server}.")), "{said}");
    assert!(
        said.contains(&format!("its requests to {server},")),
        "{said}"
    );
}

const AGENTS: &str = "provides: { flab/agent: main.ts }";

/// Whether the ids of one conversation may go to it now.
fn may_get_ids(bench: &Bench) -> bool {
    let asked = bench.tools.one_connection("c").unwrap();
    bench.tools.ids_of("c", &asked).may("a-conversation")
}

#[tokio::test]
async fn ids_go_only_after_a_persons_yes_to_the_connection_as_it_is() {
    let settings = json!({"server": "https://a.example", "project": "shop"});
    let bench = Bench::new(&connector("['{server}']", None, AGENTS), settings);
    // It needs no yes to be asked, and has none for ids.
    assert!(bench.asks().await.is_none());
    assert!(!may_get_ids(&bench));
    let key = bench.tools.one_connection("c").unwrap().key;
    let asker = |who| Asker { who, through: None };
    for who in [Who::Account, Who::Flab] {
        let refused = bench.tools.allow_ids("c", &key, None, &asker(who)).await;
        assert!(refused.is_err());
    }
    let person = asker(Who::Person);
    let other = bench.tools.allow_ids("c", "another", None, &person).await;
    assert!(other.is_err());
    assert!(!may_get_ids(&bench));
    let key = bench.tools.one_connection("c").unwrap().key;
    let yes = bench.tools.allow_ids("c", &key, None, &person).await;
    yes.unwrap();
    assert!(may_get_ids(&bench));
    // Its code only reaches that server, also after it changed.
    bench.change("connectors/it/main.ts", "// more\n");
    assert!(may_get_ids(&bench));
    bench.replace("connections/c.yaml", "a.example", "b.example");
    assert!(!may_get_ids(&bench));
    let key = bench.tools.one_connection("c").unwrap().key;
    bench
        .tools
        .allow_ids("c", &key, None, &person)
        .await
        .unwrap();
    bench.tools.withdraw_ids("c", &person).await.unwrap();
    assert!(!may_get_ids(&bench));
}

#[tokio::test]
async fn a_yes_for_a_conversation_that_is_being_deleted_is_not_kept() {
    let settings = json!({"server": "https://a.example"});
    let bench = Bench::new(&connector("['{server}']", None, AGENTS), settings);
    let id = "a-conversation";
    let keep = || {
        let asked = bench.tools.one_connection("c").unwrap();
        let (who, through) = (Who::Person, None);
        let by = Asker { who, through };
        bench.tools.keep_yes("c", asked, Some(id), by)
    };
    let all = bench.tools.core().conversations_dir();
    fs::create_dir_all(all.join(id)).unwrap();
    keep().unwrap();
    assert!(may_get_ids(&bench));
    // The order of a deletion. The other yes comes when it has already looked.
    fs::rename(all.join(id), all.join(".delete-a-conversation")).unwrap();
    forget_ids_of(bench.tools.core(), id);
    assert!(!may_get_ids(&bench));
    assert!(matches!(keep(), Err(Error::NotFound(_))));
    assert!(!may_get_ids(&bench));
}

#[tokio::test]
async fn a_connection_with_a_token_has_no_second_question_about_ids() {
    let token = Path::new("/nowhere/token").display().to_string();
    let settings = json!({"server": "https://a.example", "token": token});
    let one = connector("['{server}']", Some("{server}"), AGENTS);
    let bench = Bench::new(&one, settings);
    assert!(may_get_ids(&bench));
}

#[tokio::test]
async fn the_question_for_a_token_names_the_ids_only_for_agents() {
    const IDS: &str = "It gets the ids of tasks that your conversations started there.";
    let token = Path::new("/nowhere/token").display().to_string();
    let asked = async |by: &str| {
        let settings = json!({"server": "https://a.example", "token": token});
        let one = connector("['{server}']", Some("{server}"), by);
        let question = Bench::new(&one, settings).asks().await.unwrap();
        says(&question)
    };
    assert!(asked(AGENTS).await.contains(IDS));
    // Word for word what it was, so a yes from before still holds.
    assert_eq!(
        asked(BY_CODE).await,
        format!(
            "Flab adds the token from the file {token} to its requests to https://a.example, as \
             “Authorization: token …”. The connector doesn’t see the token.\n\
             It talks to: https://a.example."
        )
    );
}
