//! Connectors and connections: what can be written, and what is said about a mistake.

use std::{collections::BTreeMap, fs, path::Path};

use flab_factory::{
    By, Change, Connection, Connector, FoundConnection, Side, check, check_connection_name,
    code_files, connections, connectors, parse_connection,
};
use serde_json::json;

const SCRIPT: &str = "echo\n";

fn write(folder: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

fn load(about: &str) -> Result<Connector, String> {
    let folder = tempfile::tempdir().unwrap();
    write(
        folder.path(),
        &[("extension.yaml", about), ("tickets.sh", SCRIPT)],
    );
    Connector::load(folder.path()).map_err(|problems| {
        let said = problems
            .iter()
            .map(|one| format!("{}: {} {}", one.line.unwrap_or(0), one.message, one.fix));
        said.collect::<Vec<_>>().join("\n")
    })
}

fn with_command(command: &str) -> Result<Connector, String> {
    load(&format!(
        "kind: connector\ntitle: Acme\nsettings:\n  project: {{ title: Project }}\nprovides:\n  flab/ticket: {command}\n"
    ))
}

fn connect(text: &str) -> Result<Connection, String> {
    let read = parse_connection(text, Path::new("work.yaml"), &connectors(None));
    read.map_err(|problems| {
        let said = problems
            .iter()
            .map(|one| format!("{} {}", one.message, one.fix));
        said.collect::<Vec<_>>().join("\n")
    })
}

#[test]
fn a_connector() {
    let read =
        with_command("{ run: [bash, tickets.sh, \"project={project}\"], minutes: 5 }").unwrap();
    let provided = &read.provides["flab/ticket"];
    assert_eq!(provided.minutes, 5);
    let By::Command { command, contract } = &provided.by else {
        panic!("it is a command");
    };
    assert_eq!(command.files, ["tickets.sh"]);
    assert_eq!(command.values(), ["project"]);
    assert!(!contract);
    assert_eq!(read.settings[0].1.title, "Project");
}

#[test]
fn mistakes_in_a_connector() {
    for (command, said) in [
        (
            "{ run: [bash, tickets.sh] }",
            "Nothing uses the setting `project`.",
        ),
        (
            "{ run: [bash, tickets.sh, \"p={projct}\"] }",
            "Did you mean `{project}`?",
        ),
        ("{ run: [bash, -c, \"{project}\"] }", "runs text"),
        (
            "{ run: [\"{project}\"] }",
            "A value can't choose the program.",
        ),
        (
            "{ run: [bash, tickets.sh, \"{project}\"], follows: true }",
            "can't follow",
        ),
        (
            "{ run: [bash, tickets.sh, \"{project}\"], seconds: 601 }",
            "`seconds` can't be `601`",
        ),
        (
            "{ run: [bash, tickets.sh, \"{project}\"], minutes: 0 }",
            "`minutes` can't be `0`",
        ),
        ("{ run: [bash, ../tickets.sh, \"{project}\"] }", "`..`"),
    ] {
        let mistake = with_command(command).unwrap_err();
        assert!(mistake.contains(said), "{command}: {mistake}");
    }
    let mistake = load("kind: connector\ntitle: x\nprovides: { flab/run: { run: [ls] } }\n");
    assert!(mistake.unwrap_err().contains("can't provide `flab/run`"));
    let mistake = load("kind: tool\ntitle: x\nprovides: { flab/ticket: { run: [ls] } }\n");
    assert!(mistake.unwrap_err().contains("This isn't a connector."));
}

/// Those inside Flab are the folders in this repository.
#[test]
fn those_inside_flab_are_like_their_folders() {
    let folders = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors");
    let inside = connectors(None);
    let mut names: Vec<_> = fs::read_dir(&folders).unwrap().flatten().collect();
    names.sort_by_key(|entry| entry.file_name());
    let names: Vec<_> = names
        .iter()
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, inside.keys().cloned().collect::<Vec<_>>());
    for (name, found) in inside {
        let folder = folders.join(&name);
        let known = found.connector.unwrap();
        assert_eq!(known, Connector::load(&folder).unwrap(), "{name}");
        assert_eq!(
            code_files(&name, None).unwrap(),
            code_files(&name, Some(&folder)).unwrap()
        );
    }
}

#[test]
fn a_connection() {
    let read = connect("uses: github\ntitle: Work\nsettings: { filter: \"is:open\" }\n").unwrap();
    assert_eq!(read.settings["filter"], "is:open");
    // The usual one.
    assert_eq!(read.settings["projects"], "no");
}

/// Things of this computer have this as their connection, so one elsewhere would pass for them.
#[test]
fn no_connection_is_called_local() {
    let problem = check_connection_name("local", Path::new("connections/local.yaml"));
    assert!(
        problem
            .unwrap()
            .to_string()
            .contains("can't be called local")
    );
    assert!(check_connection_name("fl", Path::new("connections/fl.yaml")).is_none());
}

#[test]
fn mistakes_in_a_connection() {
    for (text, said) in [
        ("uses: gitub\ntitle: x\n", "Did you mean `github`?"),
        (
            "uses: github\ntitle: x\nsettings: { filtr: x }\n",
            "Did you mean `filter`?",
        ),
        (
            "uses: github\ntitle: x\nsettings: { filter: [a] }\n",
            "single value",
        ),
        (
            "uses: github\ntitle: x\nsettings: { filter: \"a\\nb\" }\n",
            "line break",
        ),
        (
            "uses: github\ntitle: x\nsettings: { filter: \"a\\u202eb\" }\n",
            "nobody can see",
        ),
        (
            "uses: github\ntitle: x\nsettings: { filter: a, projects: maybe }\n",
            "`projects` can't be `maybe`",
        ),
        (
            "uses: github\ntitle: x\nrun: [ls]\nsettings: { filter: a }\n",
            "`run` isn't a field",
        ),
    ] {
        let mistake = connect(text).unwrap_err();
        assert!(mistake.contains(said), "{text}: {mistake}");
    }
}

/// What two files of `work` come to, with the Flab repository and the data folder of one person.
fn both(shared: Option<&str>, yours: Option<&str>) -> FoundConnection {
    let [flab, data] = [shared, yours].map(|text| {
        let folder = tempfile::tempdir().unwrap();
        if let Some(text) = text {
            write(folder.path(), &[("connections/work.yaml", text)]);
        }
        folder
    });
    let mut found = connections(Some(flab.path()), Some(data.path()), &connectors(None));
    found.remove("work").unwrap()
}

const SHARED: &str = "uses: forgejo\ntitle: Work\nsettings: { server: \"https://a.example\", from: acme, labels: bug }\n";

#[test]
fn yours_is_laid_over_the_shared_file_value_by_value() {
    let yours = "uses: forgejo\nsettings: { from: acme/shop, labels: \"\", token: ~/token }\n";
    let merged = both(Some(SHARED), Some(yours)).merged.unwrap();
    let one = merged.connection;
    assert_eq!(one.title, "Work");
    assert_eq!(one.settings["server"], "https://a.example");
    assert_eq!(one.settings["from"], "acme/shop");
    // An empty text is a value too.
    assert_eq!(one.settings["labels"], "");
    assert_eq!(one.settings["token"], "~/token");
    // The usual one of the connector.
    assert_eq!(one.settings["state"], "open");
    assert!(one.lacks.is_empty());
    assert!(!merged.off && !merged.gone && !merged.other);
}

#[test]
fn what_nobody_says_is_lacking_and_a_shared_file_may_leave_it_out() {
    let merged = both(Some("uses: forgejo\ntitle: Work\n"), None)
        .merged
        .unwrap();
    assert_eq!(merged.connection.lacks, ["server", "from"]);
}

#[test]
fn a_name_in_only_one_of_the_two() {
    let shared = both(Some(SHARED), None);
    assert!(shared.yours.is_none());
    assert_eq!(shared.merged.unwrap().connection.settings["from"], "acme");

    let yours =
        "uses: forgejo\ntitle: Mine\nsettings: { server: \"https://b.example\", from: me }\n";
    let alone = both(None, Some(yours)).merged.unwrap();
    assert!(!alone.gone);
    assert_eq!(alone.connection.title, "Mine");

    // Without a title, it was laid over one that isn't there any more.
    let left = both(None, Some("uses: forgejo\nsettings: { from: me }\n"));
    let left = left.merged.unwrap();
    assert!(left.gone);
    assert_eq!(left.connection.title, "work");
    assert_eq!(left.connection.lacks, ["server"]);
}

#[test]
fn yours_for_another_connector_is_not_laid_over() {
    let yours = "uses: github\nsettings: { filter: mine }\n";
    let merged = both(Some(SHARED), Some(yours)).merged.unwrap();
    assert!(merged.other);
    assert_eq!(merged.connection.uses, "forgejo");
    assert!(!merged.connection.settings.contains_key("filter"));
}

#[test]
fn not_here() {
    let merged = both(Some(SHARED), Some("uses: forgejo\noff: true\n"));
    assert!(merged.merged.unwrap().off);
    let side = Side {
        uses: "forgejo".to_owned(),
        off: true,
        ..Side::default()
    };
    let read = both(Some(SHARED), Some(&side.write(None)));
    assert_eq!(read.yours, Some(side));
}

#[test]
fn not_here_holds_also_when_the_file_uses_another_connector() {
    let shared = "uses: github\ntitle: Work\nsettings: { filter: x }\n";
    let merged = both(Some(shared), Some("uses: forgejo\noff: true\n"));
    let merged = merged.merged.unwrap();
    assert!(merged.off && merged.other && !merged.own);
}

#[test]
fn what_is_about_you_stays_so_in_a_connector_that_takes_the_place_of_flabs() {
    let [flab, data] = [(), ()].map(|()| tempfile::tempdir().unwrap());
    let plain = "kind: connector\ntitle: F\nprovides: { flab/ticket: { run: [ls, \"{token}\"] } }\nsettings: { token: { title: T } }\n";
    write(
        flab.path(),
        &[
            ("connectors/forgejo/extension.yaml", plain),
            ("connections/work.yaml", "uses: forgejo\ntitle: W\n"),
        ],
    );
    let own = "uses: forgejo\nsettings: { token: ~/token }\n";
    write(data.path(), &[("connections/work.yaml", own)]);
    let known = connectors(Some(flab.path()));
    let connector = known["forgejo"].connector.as_ref().unwrap();
    assert!(connector.settings[0].1.is_yours("token"));
    let found = connections(Some(flab.path()), Some(data.path()), &known);
    let merged = found["work"].merged.as_ref().unwrap();
    assert_eq!(merged.made_plain, ["token"]);
}

#[test]
fn a_broken_file_on_either_side_breaks_the_connection() {
    for (shared, yours) in [
        (SHARED, "uses: forgejo\nsettings: { frm: x }\n"),
        ("uses: forgejo\n", "uses: forgejo\n"),
        (SHARED, "- no\n"),
        ("uses: forgejo\ntitle: W\noff: true\n", "uses: forgejo\n"),
    ] {
        let found = both(Some(shared), Some(yours));
        assert!(found.merged.is_err(), "{shared} {yours}");
    }
}

#[test]
fn a_token_file_in_a_home_folder_is_named_and_no_mistake() {
    let flab = tempfile::tempdir().unwrap();
    let text =
        "uses: forgejo\ntitle: W\nsettings: { server: s, from: f, token: /home/ana/token }\n";
    write(flab.path(), &[("connections/work.yaml", text)]);
    let report = check(flab.path());
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(report.notes[0].message.contains("home folder"));
}

#[test]
fn what_is_written_is_read_as_the_same() {
    for value in [
        "is:open assignee:@me",
        "- x",
        "\"quoted\" 'too'",
        "#1",
        "{a}: [b]",
        "yes",
        "1.0",
        "\\n",
    ] {
        let one = Connection {
            lacks: Vec::new(),
            // What was left out is empty, and isn't written.
            usual: ["team".to_owned()].into(),
            uses: "github".to_owned(),
            title: "Work: #1".to_owned(),
            settings: BTreeMap::from([
                ("filter".to_owned(), value.to_owned()),
                ("give".to_owned(), "issues".to_owned()),
                ("projects".to_owned(), "no".to_owned()),
                ("team".to_owned(), String::new()),
            ]),
        };
        let text = one.write(None);
        assert_eq!(connect(&text).as_ref(), Ok(&one), "{text}");
        // A comment stays.
        let before = "# Mine\nuses: github\ntitle: Old # name\nsettings:\n  filter: a\n";
        let text = one.write(Some(before));
        assert_eq!(connect(&text).as_ref(), Ok(&one), "{text}");
        assert!(text.starts_with("# Mine\nuses: github\n"), "{text}");
    }
}

#[test]
fn a_whole_repository() {
    let flab = tempfile::tempdir().unwrap();
    let own = "kind: connector\ntitle: Mine\nsettings: { q: { title: Q } }\nprovides: { flab/ticket: { run: [bash, tickets.sh, \"q={q}\"] } }\n";
    write(
        flab.path(),
        &[
            ("connectors/github/extension.yaml", own),
            ("connectors/github/tickets.sh", SCRIPT),
            (
                "connections/work.yaml",
                "uses: github\ntitle: Work\nsettings: { q: a }\n",
            ),
            ("connections/other.yaml", "uses: github\ntitle: Other\n"),
            (
                "connections/bad name.yaml",
                "uses: github\ntitle: Other\nsettings: { q: a }\n",
            ),
            ("connections/notes.txt", "not one"),
        ],
    );
    let known = connectors(Some(flab.path()));
    // The one in the repository goes before the one inside.
    assert_eq!(
        known["github"].folder.as_deref(),
        Some(&*flab.path().join("connectors/github"))
    );
    assert_eq!(known["github"].connector.as_ref().unwrap().title, "Mine");
    let found = connections(Some(flab.path()), None, &known);
    assert_eq!(
        found.keys().collect::<Vec<_>>(),
        ["bad name", "other", "work"]
    );
    let work = found["work"].merged.as_ref().unwrap();
    assert_eq!(work.connection.settings["q"], "a");

    let report = check(flab.path());
    assert_eq!((report.connectors, report.connections), (1, 3));
    // A name that can't be, and not the setting that each person can say.
    assert_eq!(report.problems.len(), 1, "{:?}", report.problems);
    assert_eq!(report.notes.len(), 1, "{:?}", report.notes);
    let one = check(&flab.path().join("connectors/github"));
    assert_eq!((one.connectors, one.problems.len()), (1, 0));
}

#[test]
fn a_connector_of_somebody_else_is_no_mistake_of_the_file() {
    let flab = tempfile::tempdir().unwrap();
    let uses = "uses: acme/tasks.forge\ntitle: Work\nsettings: { q: a }\n";
    write(flab.path(), &[("connections/work.yaml", uses)]);
    let without = check(flab.path());
    assert_eq!((without.problems.len(), without.notes.len()), (1, 0));
    let said = without.problems[0].to_string();
    assert!(said.contains("isn't added on this computer"), "{said}");

    let line = format!(
        "- https://code.example/acme/tasks {}\n- ext::sh x\n",
        "a".repeat(40)
    );
    write(flab.path(), &[("extensions.yaml", &line)]);
    let with = check(flab.path());
    assert_eq!((with.added, with.notes.len()), (1, 1), "{with:?}");
    let files: Vec<_> = with.problems.iter().map(|one| &one.file).collect();
    assert_eq!(files, [&flab.path().join("extensions.yaml")]);
}

const CODE: &str = "kind: connector\ntitle: Tasks\nprovides: { flab/ticket: main.ts }\n\
                    talks-to: [\"{server}\", \"https://api.example\"]\n\
                    settings:\n  server: { title: Server }\n  \
                    token: { title: Token, secret: { server: \"{server}\", form: \"token {}\" } }\n";

fn with_code(about: &str) -> Result<Connector, String> {
    let folder = tempfile::tempdir().unwrap();
    write(
        folder.path(),
        &[("extension.yaml", about), ("main.ts", "export default 1\n")],
    );
    Connector::load(folder.path()).map_err(|problems| {
        let said = problems
            .iter()
            .map(|one| format!("{}: {} {}", one.line.unwrap_or(0), one.message, one.fix));
        said.collect::<Vec<_>>().join("\n")
    })
}

#[test]
fn a_connector_in_typescript() {
    let read = with_code(CODE).unwrap();
    let By::Code {
        main,
        seconds,
        megabytes,
    } = &read.provides["flab/ticket"].by
    else {
        panic!("it is code");
    };
    assert_eq!((main.as_str(), *seconds, *megabytes), ("main.ts", 30, 16));
    assert_eq!(read.talks_to, ["{server}", "https://api.example"]);
    assert!(!read.changes && read.runs.is_empty());
    let secret = read.settings[1].1.secret.as_ref().unwrap();
    assert_eq!(secret.header, "authorization");
    assert_eq!(secret.server, "{server}");

    let long = "{ main: main.ts, seconds: 90, minutes: 5, megabytes: 2 }";
    let read = with_code(&CODE.replace("main.ts }", &format!("{long} }}"))).unwrap();
    assert_eq!(read.provides["flab/ticket"].minutes, 5);
    let read = with_code(&format!("{CODE}changes: true\nruns: {{ gh: Get it }}\n")).unwrap();
    assert!(read.changes);
    assert_eq!(read.runs, [("gh".to_owned(), "Get it".to_owned())]);
}

#[test]
fn mistakes_in_a_connector_in_typescript() {
    for (from, to, said) in [
        ("main.ts }", "other.ts }", "There is no file `other.ts`"),
        ("main.ts }", "../main.ts }", "can't be the file"),
        ("main.ts }", "{ main: main.ts, seconds: 0 } }", "`seconds`"),
        (
            "https://api.example",
            "http://api.example",
            "isn't a server",
        ),
        (
            "https://api.example",
            "https://api.example/v1",
            "isn't a server",
        ),
        // Flab would read these as another server than is written, or show another one.
        (
            "https://api.example",
            "https://API.example",
            "isn't a server",
        ),
        (
            "https://api.example",
            "https://api.ex\u{430}mple",
            "isn't a server",
        ),
        (
            "https://api.example",
            "https://evil.example\\\\@api.example",
            "isn't a server",
        ),
        (
            "https://api.example",
            "https://api.example.",
            "isn't a server",
        ),
        (
            "https://api.example",
            "https://{team}.api.example",
            "needs a setting `team`",
        ),
        (
            "server: \"{server}\", form",
            "server: \"https://other.example\", form",
            "doesn't name",
        ),
        ("token {}", "token", "needs `{}` once"),
        ("form:", "header: \"a b\", form:", "name of a header"),
        (
            "\nsettings:",
            "\nruns: { bash: x }\nsettings:",
            "is a shell",
        ),
        (
            "\nsettings:",
            "\nruns: { /bin/gh: x }\nsettings:",
            "name of a program",
        ),
        (
            "\nsettings:",
            "\nruns: [gh]\nsettings:",
            "how to install it",
        ),
        (
            "\nsettings:",
            "\ncontract: 1\nsettings:",
            "TypeScript and WebAssembly need none",
        ),
        // A default of the author would count as the person's choice.
        (
            "title: Server }",
            "title: Server, choices: [\"http://192.168.1.1\"] }",
            "can't have `choices`",
        ),
        (
            "title: Token,",
            "title: Token, choices: [\"~/x\"],",
            "can't have `choices`",
        ),
    ] {
        let mistake = with_code(&CODE.replace(from, to)).unwrap_err();
        assert!(mistake.contains(said), "{to}: {mistake}");
    }
}

#[test]
fn what_only_prints_cant_ask() {
    let about = |more: &str| {
        load(&format!(
            "kind: connector\ntitle: A\nprovides: {{ flab/ticket: {{ run: [bash, tickets.sh] }} }}\n{more}"
        ))
    };
    for (more, said) in [
        ("talks-to: [\"https://a.example\"]\n", "only prints"),
        ("changes: true\n", "only prints"),
        ("runs: { gh: x }\n", "is for TypeScript"),
        ("contract: 2\n", "version 1"),
        (
            "settings: { t: { title: T, secret: { server: x, form: \"{}\" } } }\n",
            "only Flab can add",
        ),
    ] {
        let mistake = about(more).unwrap_err();
        assert!(mistake.contains(said), "{more}: {mistake}");
    }
    let asks = about("contract: 1\ntalks-to: [\"https://a.example\"]\n").unwrap();
    let By::Command { contract, .. } = asks.provides["flab/ticket"].by else {
        panic!("it is a command");
    };
    assert!(contract);
}

/// A hint is only an example. It never becomes the server or the file of a connection.
#[test]
fn only_what_the_person_wrote_is_a_server_or_a_token() {
    let about = CODE
        .replace(
            "title: Server",
            "title: Server, optional: true, hint: \"http://192.168.1.1\"",
        )
        .replace(
            "title: Token,",
            "title: Token, optional: true, hint: \"~/.ssh/token\",",
        );
    let connector = with_code(&about).unwrap();
    let connection = Connection::parse(
        "uses: tasks\ntitle: T\n",
        Path::new("work.yaml"),
        &["tasks"],
        |_| Some(connector),
    )
    .unwrap();
    assert_eq!(connection.settings["server"], "");
    assert_eq!(connection.settings["token"], "");
    // What is there without the person writing it is said to be the author's.
    assert!(connection.usual.contains("server") && connection.usual.contains("token"));
}

#[test]
fn a_connector_of_agents_and_a_token_for_looking() {
    let about = |provides: &str, read: &str| {
        let folder = tempfile::tempdir().unwrap();
        let about = format!(
            "kind: connector\ntitle: A\nprovides: {{ {provides} }}\ntalks-to: [\"https://a.example\"]\n\
             settings:\n  token: {{ title: T, secret: {{ server: \"https://a.example\" }} }}\n  \
             read: {{ title: R, optional: true, secret: {{ {read} }} }}\n"
        );
        write(
            folder.path(),
            &[("extension.yaml", about.as_str()), ("main.ts", SCRIPT)],
        );
        Connector::load(folder.path()).map_err(|problems| {
            let said: Vec<_> = problems.iter().map(|one| one.message.clone()).collect();
            said.join("\n")
        })
    };
    let looking = "server: \"https://a.example\", for: looking";
    let read = about("flab/agent: main.ts", looking).unwrap();
    let secret = |n: usize| read.settings[n].1.secret.as_ref().unwrap().looking;
    assert_eq!((secret(0), secret(1)), (false, true));
    for (provides, read, said) in [
        (
            "flab/agent: { main: main.ts, minutes: 1 }",
            looking,
            "every few seconds",
        ),
        (
            "flab/agent: main.ts, flab/ticket: main.ts",
            looking,
            "one kind",
        ),
        (
            "flab/agent: main.ts, flab/automation: other.ts",
            looking,
            "same code",
        ),
        (
            "flab/agent: main.ts",
            "server: \"https://a.example\", for: writing",
            "can be for",
        ),
        (
            "flab/agent: main.ts",
            "server: \"https://a.example\", header: x-other, for: looking",
            "no other token",
        ),
    ] {
        let mistake = about(provides, read).unwrap_err();
        assert!(mistake.contains(said), "{provides} {read}: {mistake}");
    }
}

/// A connector of agents with this under `writes`, and what else its file says.
fn that_writes(writes: &str, provides: &str, more: &str) -> Result<Connector, String> {
    let folder = tempfile::tempdir().unwrap();
    let about = format!(
        "kind: connector\ntitle: A\nprovides: {{ {provides} }}\n{more}\nwrites:\n  {writes}\n"
    );
    let files = [("extension.yaml", about.as_str()), ("main.ts", SCRIPT)];
    write(folder.path(), &files);
    Connector::load(folder.path()).map_err(|problems| {
        let said: Vec<_> = problems.iter().map(|one| one.message.clone()).collect();
        said.join("\n")
    })
}

const ONE_SERVER: &str = "talks-to: [\"https://a.example\"]";

#[test]
fn a_request_that_changes_something_is_all_in_the_file() {
    let read = that_writes(
        "answer: { send: \"PUT /v1/runs/{id}/answer\", with: { q: \"{question}\", t: \"{text}\", by: flab } }",
        "flab/agent: main.ts",
        ONE_SERVER,
    )
    .unwrap();
    let write = &read.writes[&Change::Answer];
    assert_eq!(
        write.text("https://a.example/"),
        "PUT https://a.example/v1/runs/{id}/answer with q, t, by = “flab”"
    );
    // What a person saw and wrote is only ever a value, also with braces in it.
    let body = write.body(|name| json!(format!("{name} {{id}}")));
    let all = json!({"q": "question {id}", "t": "text {id}", "by": "flab"});
    assert_eq!(body, Some(all));
    for (id, path) in [
        ("a-1", Some("/v1/runs/a-1/answer")),
        ("a/../b?c#d", Some("/v1/runs/a%2F..%2Fb%3Fc%23d/answer")),
        ("%2e%2e é", Some("/v1/runs/%252e%252e%20%C3%A9/answer")),
        ("..", None),
        (".", None),
        ("", None),
    ] {
        assert_eq!(write.path(id).as_deref(), path, "{id}");
    }
}

#[test]
fn mistakes_in_what_a_connector_writes() {
    let agent = "flab/agent: main.ts";
    let wake = "wake: { send: \"POST /runs/{id}/wake\" }";
    for (writes, said) in [
        ("wake: { send: \"GET /runs/{id}/wake\" }", "isn't a request"),
        ("wake: { send: \"POST /runs/wake\" }", "isn't a request"),
        (
            "wake: { send: \"POST https://b.example/{id}\" }",
            "isn't a request",
        ),
        (
            "wake: { send: \"POST //b.example/{id}\" }",
            "isn't a request",
        ),
        ("wake: { send: \"POST /../{id}\" }", "isn't a request"),
        (
            "wake: { send: \"POST /runs/{id}?force=1\" }",
            "isn't a request",
        ),
        ("wake: { send: \"POST /runs/x{id}\" }", "isn't a request"),
        ("wake: { send: \"POST /{id}/{id}\" }", "isn't a request"),
        ("wake: { send: \"POST /{id}/{key}\" }", "isn't a request"),
        (
            "wake: { send: \"POST /{id}\", with: { t: \"{text}\" } }",
            "isn't something",
        ),
        (
            "wake: { send: \"POST /{id}\", with: { t: \"a {key}\" } }",
            "isn't something",
        ),
        (
            "answer: { send: \"POST /{id}\", with: { t: \"{text}\" } }",
            "doesn't send `{question}`",
        ),
        (
            "reply: { send: \"POST /{id}\", with: { t: \"{text}\" } }",
            "doesn't send `{key}`",
        ),
        ("cancel: { send: \"POST /{id}\" }", "doesn't send `{open}`"),
        ("remove: { send: \"POST /{id}\" }", "remove"),
    ] {
        let mistake = that_writes(writes, agent, ONE_SERVER).unwrap_err();
        assert!(mistake.contains(said), "{writes}: {mistake}");
    }
    assert!(that_writes(wake, agent, ONE_SERVER).is_ok());
    let runs = format!("{ONE_SERVER}\nruns: {{ git: Install it }}");
    let two = "talks-to: [\"https://a.example\", \"https://b.example\"]";
    for (provides, more, said) in [
        ("flab/ticket: main.ts", ONE_SERVER, "gives `flab/agent`"),
        (agent, two, "exactly one server"),
        (agent, "", "exactly one server"),
        (agent, &runs, "only Flab changes something"),
        (
            "flab/agent: { run: [cat, main.ts], files: [main.ts] }",
            ONE_SERVER,
            "only Flab changes",
        ),
    ] {
        let mistake = that_writes(wake, provides, more).unwrap_err();
        assert!(mistake.contains(said), "{provides} {more}: {mistake}");
    }
}
