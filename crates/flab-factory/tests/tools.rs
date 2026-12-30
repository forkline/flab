//! What `extension.yaml` can say, and what each mistake in one looks like.

use std::fs;
use std::path::Path;

use flab_factory::{
    Action, Installed, KINDS, Kind, Problem, REQUESTS, Registry, Tool, check_tool_name,
};

fn problems(text: &str) -> Vec<(Option<usize>, String, String)> {
    let problems = Tool::parse(text, Path::new("extension.yaml")).unwrap_err();
    let parts = |Problem {
                     line, message, fix, ..
                 }| (line, message, fix);
    problems.into_iter().map(parts).collect()
}

/// The only problem of a text, as `line: message fix`.
fn problem(text: &str) -> String {
    let problems = problems(text);
    let [(Some(line), message, fix)] = problems.as_slice() else {
        panic!("expected one problem with a line in {text:?}, not {problems:#?}");
    };
    format!("{line}: {message} {fix}")
}

#[test]
fn only_a_kind_and_a_title_are_needed() {
    let tool = Tool::parse("kind: tool\ntitle: Notes\n", Path::new("x")).unwrap();
    assert_eq!(tool.title, "Notes");
    assert!(tool.inputs.is_empty() && tool.selects.is_empty());
    assert!(tool.reads.is_empty() && tool.requests.is_empty());
}

#[test]
fn a_tool_can_need_room() {
    let wide = |rest: &str| {
        let text = format!("kind: tool\ntitle: x\n{rest}");
        Tool::parse(&text, Path::new("x")).unwrap().wide
    };
    assert!(!wide(""));
    assert!(wide("wide: true"));
    let board = "query: { from: flab/work }\nshow: board\n";
    assert!(wide(board));
    assert!(!wide(&format!("{board}wide: false")));
    assert!(!wide(&board.replace("board", "list")));
    assert_eq!(
        problem("kind: tool\ntitle: x\nwide: 700"),
        "3: `wide` should be `true` or `false`. Write one of them, without quotes."
    );
}

#[test]
fn a_person_can_talk_below_a_tool_that_shows_a_conversation() {
    let parse = |text: &str| Tool::parse(text, Path::new("x")).unwrap();
    let inputs = "kind: tool\ntitle: x\ninputs: { run: flab/run, it: flab/conversation }\n";
    assert_eq!(parse(inputs).talks, None);
    let talks = parse(&format!("{inputs}talks: it\n"));
    assert_eq!(talks.talks.as_deref(), Some("it"));
    for name in ["run", "other"] {
        assert_eq!(
            problem(&format!("{inputs}talks: {name}\n")),
            format!(
                "4: `talks` names `{name}`, and that isn't an input with a conversation. Add it to \
                 the inputs, for example `inputs: {{ conversation: flab/conversation }}` and `talks: \
                 conversation`."
            )
        );
    }
    let panel = "kind: tool\ntitle: x\ninputs: { it: flab/work }\ntalks: it\n\
                 query: { from: flab/run, where: { work: \"{it}\" } }\nshow: list\n";
    assert_eq!(
        problem(panel),
        "4: `talks` is only for a tool with code, and this is a panel. Remove it, or write the \
         tool with code."
    );
}

#[test]
fn a_tool_with_everything() {
    let text = "
kind: tool
title: Failed runs
inputs: { product: flab/product }
selects: { run: flab/run }
reads: [flab/product, flab/run]
requests: [flab/run.cancel]
";
    let tool = Tool::parse(text, Path::new("x")).unwrap();
    let pair = |name: &str, kind: &str| (name.to_owned(), kind.to_owned());
    assert_eq!(tool.inputs, [pair("product", "flab/product")]);
    assert_eq!(tool.selects, [pair("run", "flab/run")]);
    assert_eq!(tool.reads, ["flab/product", "flab/run"]);
    assert_eq!(tool.requests, ["flab/run.cancel"]);
}

#[test]
fn mistakes_say_where_and_what_to_do() {
    for (text, expected) in [
        (
            "kind: tool",
            "1: `title` is missing from a tool. Add it, for example `title: Cost by factory`.",
        ),
        (
            "title: x",
            "1: `kind` is missing from a tool. Add it, for example `kind: tool`.",
        ),
        (
            "kind: panel\ntitle: x",
            "1: `panel` isn't a kind of extension. Write `kind: tool`.",
        ),
        (
            "kind: tool\ntilte: x",
            "2: `tilte` isn't a field of a tool. Did you mean `title`?",
        ),
        (
            "kind: tool\ntitle: x\nreads: [flab/runs]",
            "3: There is no kind `flab/runs`. Did you mean `flab/run`?",
        ),
        (
            "kind: tool\ntitle: x\nreads: [run]",
            "3: There is no kind `run`. Did you mean `flab/run`?",
        ),
        (
            "kind: tool\ntitle: x\nreads:\n  - flab/run\n  - migration",
            "5: There is no kind `migration`. Flab has `flab/automation`, `flab/connection`, `flab/conversation`, `flab/day`, `flab/evidence`, `flab/factory`, `flab/note`, `flab/product`, `flab/run`, `flab/stage`, `flab/ticket`, `flab/work`. One that a tool adds has an owner in front, such as `acme/migration`.",
        ),
        (
            "kind: tool\ntitle: x\ninputs: { run: flba/run }",
            "3: There is no kind `flba/run`. Did you mean `flab/run`?",
        ),
        (
            "kind: tool\ntitle: x\nwrites: [flab/run]",
            "3: A tool can't write `flab/run`. Remove it. What a tool may do to Flab's own things is in `requests`.",
        ),
        (
            "kind: tool\ntitle: x\nreads: flab/run",
            "3: `reads` should be a list. Put the values in brackets, such as `[one, two]`.",
        ),
        (
            "kind: tool\ntitle: x\ninputs: [flab/run]",
            "3: `inputs` should give each name a kind. Write it as `inputs: { run: flab/run }`.",
        ),
        (
            "kind: tool\ntitle: x\nrequests: [flab/run.delete]",
            "3: There is nothing to ask for that is called `flab/run.delete`. Did you mean `flab/run.resume`?",
        ),
        (
            "kind: tool\ntitle: x\nname: flab/run-viewer",
            "3: A tool has no `name` here. Remove it. The name of the folder is the name of the tool.",
        ),
    ] {
        assert_eq!(problem(text), expected, "{text}");
    }
}

#[test]
fn what_comes_later_is_never_ignored() {
    for kind in ["engine", "checker", "theme"] {
        let said = problem(&format!("title: x\nkind: {kind}"));
        let expected = format!("2: Flab can't load an extension of kind `{kind}` yet.");
        assert!(said.starts_with(&expected), "{said}");
    }
}

const PODS: &str = "
kind: tool
title: Pods
selects: { pod: k8s/pod }
reads: [k8s/pod]
writes: [k8s/pod]
kinds:
  k8s/pod: { title: Pod, row: [name, status.phase], page: pod }
actions:
  k8s/pod.restart: { title: Restart, run: restart, confirm: true }
  k8s/run.trace: { title: Trace, on: flab/run, run: trace }
commands:
  restart: kubectl delete pod --now {name}
  trace: bash trace.sh {id}
events: [k8s/pod.restarted]
listens: [acme/deploy.finished]
requests: [k8s/pod.restart, flab/run.cancel]
";

#[test]
fn code_can_read_what_it_follows_and_what_it_writes() {
    let reads = |text: &str| {
        let text = format!("kind: tool\ntitle: Notes\n{text}");
        Tool::parse(&text, Path::new("x")).unwrap().reads
    };
    let notes = "inputs: { run: flab/run, other: flab/run }\nwrites: [acme/note]\n\
        kinds: { acme/note: { title: Note } }\n";
    assert_eq!(reads(notes), ["flab/run", "acme/note"]);
    // Only what isn't there yet, after what the tool says itself.
    assert_eq!(
        reads(&format!("{notes}reads: [flab/work, flab/run]")),
        ["flab/work", "flab/run", "acme/note"]
    );
    // What others can follow is no reason to read it.
    assert!(reads("selects: { run: flab/run }").is_empty());
    // A panel has no code, so it reads only what its query says.
    let panel = "inputs: { product: flab/product }\nshow: list\n\
        query: { from: flab/run, where: { product: \"{product}\" } }";
    assert_eq!(reads(panel), ["flab/run"]);
}

#[test]
fn a_tool_can_add_kinds_actions_and_events() {
    let tool = Tool::parse(PODS, Path::new("x")).unwrap();
    let text = |text: &str| text.to_owned();
    assert_eq!(
        tool.kinds,
        [Kind {
            name: text("k8s/pod"),
            title: text("Pod"),
            row: vec![text("name"), text("status.phase")],
            page: Some(text("pod")),
        }]
    );
    let action = |name: &str, title: &str, on: &str, run: &str, confirm| Action {
        name: text(name),
        title: text(title),
        on: text(on),
        run: text(run),
        confirm,
    };
    assert_eq!(
        tool.actions,
        [
            action("k8s/pod.restart", "Restart", "k8s/pod", "restart", true),
            action("k8s/run.trace", "Trace", "flab/run", "trace", false),
        ]
    );
    assert_eq!(tool.selects, [(text("pod"), text("k8s/pod"))]);
    assert_eq!(
        (&tool.reads, &tool.writes),
        (&vec![text("k8s/pod")], &vec![text("k8s/pod")])
    );
    assert_eq!(tool.events, ["k8s/pod.restarted"]);
    assert_eq!(tool.listens, ["acme/deploy.finished"]);
    assert_eq!(tool.requests, ["k8s/pod.restart", "flab/run.cancel"]);
}

#[test]
fn mistakes_in_what_a_tool_adds() {
    for (text, expected) in [
        (
            "kinds: { flab/pod: { title: Pod } }",
            "3: `flab/pod` starts with `flab/`, which is for Flab alone. Give it an owner of your own, such as `acme/migration`.",
        ),
        (
            "kinds: { pod: { title: Pod } }",
            "3: `pod` can't be used as a name here. Put an owner in front, such as `acme/migration`. Use only letters, digits, `-` and `_`.",
        ),
        (
            "kinds: { a/pod: { titel: Pod } }",
            "3: `titel` isn't a field of the kind `a/pod`. Did you mean `title`?",
        ),
        (
            "kinds: [a/pod]",
            "3: `kinds` should have a name for each of them. Write it as `kinds: { acme/migration: { title: Migration } }`.",
        ),
        (
            "actions: { a/pod.stop: { title: Stop } }",
            "3: `run` is missing from the action `a/pod.stop`. Add it, for example `run: undo`.",
        ),
        (
            "actions: { a/pod.stop: { title: Stop, run: stop, confirm: always } }\ncommands: { stop: stop-pod }",
            "3: `confirm` should be `true` or `false`. Write one of them, without quotes.",
        ),
        (
            "actions: { a/pod.stop: { title: Stop, run: stop } }",
            "3: This tool has no command `stop`. Add `stop` under `commands`.",
        ),
        (
            "actions: { a/pod.stop: { title: Stop, run: stpo } }\ncommands: { stop: stop-pod }",
            "3: This tool has no command `stpo`. Did you mean `stop`?",
        ),
        (
            "actions: { a/pod: { title: Stop, run: stop } }",
            "3: `a/pod` can't be used as a name here. Put an owner in front, such as `acme/migration.undo`. Use only letters, digits, `-` and `_`.",
        ),
        (
            "actions: { flab/run.stop: { title: Stop, run: stop } }",
            "3: `flab/run.stop` starts with `flab/`, which is for Flab alone. Give it an owner of your own, such as `acme/migration.undo`.",
        ),
        (
            "events: [flab/run.finished]",
            "3: Only Flab can publish `flab/run.finished`. Give it an owner of your own, such as `acme/run.checked`.",
        ),
        (
            "listens: [flab/run.finished]",
            "3: A tool can't hear `flab/run.finished` yet. Remove it. `watch` runs again when something that the tool reads changes.",
        ),
        (
            "listens: [restarted]",
            "3: `restarted` can't be the name of an event. Write the kind it is about and what happened, such as `acme/migration.finished`.",
        ),
    ] {
        assert_eq!(
            problem(&format!("kind: tool\ntitle: x\n{text}")),
            expected,
            "{text}"
        );
    }
}

#[test]
fn a_tool_can_list_only_so_many() {
    let names = |count: usize, of: &str| {
        let names: Vec<_> = (0..count)
            .map(|n| of.replace('#', &n.to_string()))
            .collect();
        names.join(", ")
    };
    let tool = |text: &str| format!("kind: tool\ntitle: x\n{text}");
    for field in ["inputs", "selects"] {
        let with = |count| tool(&format!("{field}: {{ {} }}", names(count, "i#: flab/run")));
        assert!(Tool::parse(&with(20), Path::new("x")).is_ok(), "{field}");
        assert_eq!(
            problem(&with(60)),
            format!(
                "3: `{field}` has 60 entries. A tool can have 20 there. Remove some. To show many things, read them with one list or query."
            )
        );
    }
    for (field, of) in [
        ("listens", "a/b#.done"),
        ("events", "a/b#.done"),
        ("reads", "a/b#"),
    ] {
        let with = |count| tool(&format!("{field}: [{}]", names(count, of)));
        assert!(Tool::parse(&with(50), Path::new("x")).is_ok(), "{field}");
        assert_eq!(
            problem(&with(51)),
            format!(
                "3: `{field}` has 51 entries. A tool can have 50 there. Remove some, or make more than one tool of this one."
            )
        );
    }
    assert_eq!(
        problem(&tool(&format!(
            "commands: {{ {} }}",
            names(51, "c#: echo hello")
        ))),
        "3: `commands` has 51 entries. A tool can have 50 there. Remove some, or make more than one tool of this one."
    );
}

fn together(tools: &[(&str, &str)]) -> (Registry, Vec<String>) {
    let parsed: Vec<_> = tools
        .iter()
        .map(|(name, text)| {
            (
                name,
                Tool::parse(&format!("kind: tool\ntitle: x\n{text}"), Path::new("x")).ok(),
            )
        })
        .collect();
    let installed: Vec<_> = parsed
        .iter()
        .map(|(name, tool)| Installed {
            name: (**name).to_owned(),
            file: format!("{name}.yaml").into(),
            tool: tool.as_ref(),
        })
        .collect();
    let (registry, problems) = Registry::new(&installed);
    let said = problems
        .iter()
        .map(|problem| format!("{}: {}", problem.file.display(), problem.message));
    (registry, said.collect())
}

#[test]
fn two_tools_that_describe_the_same_name() {
    let pod = |title: &str| format!("kinds: {{ k8s/pod: {{ title: {title} }} }}");
    // The order that they are given in says nothing.
    let (registry, problems) = together(&[("local/z", &pod("Zed")), ("local/a", &pod("Pod"))]);
    let [kind] = registry.kinds.as_slice() else {
        panic!("{registry:?}")
    };
    assert_eq!(
        (kind.what.title.as_str(), kind.from.as_str()),
        ("Pod", "local/a")
    );
    assert_eq!(
        problems,
        [
            "local/z.yaml: The tool `local/a` already describes the kind `k8s/pod`, and only that counts."
        ]
    );
    // Two that agree are fine.
    assert!(
        together(&[("local/z", &pod("Pod")), ("local/a", &pod("Pod"))])
            .1
            .is_empty()
    );
    // But an action belongs to one tool, because it runs that tool's command.
    let action = "actions: { k8s/pod.restart: { title: Restart, run: restart } }\ncommands: { restart: restart-pod }";
    let (registry, problems) = together(&[("local/b", action), ("local/a", action)]);
    assert_eq!(registry.action("k8s/pod.restart").unwrap().from, "local/a");
    assert_eq!((registry.actions.len(), problems.len()), (1, 1));
    // Nobody takes the place of the author of a name, and nobody that of the person.
    let both = format!("{}\n{action}", pod("Pod"));
    let theirs = [("aaa/x.y", both.as_str()), ("k8s/all.pods", both.as_str())];
    let (registry, problems) = together(&theirs);
    assert_eq!(
        registry.action("k8s/pod.restart").unwrap().from,
        "k8s/all.pods"
    );
    assert_eq!(registry.kinds[0].from, "k8s/all.pods");
    assert_eq!((registry.actions.len(), problems.len()), (1, 1));
    let (registry, _) = together(&[theirs[0], theirs[1], ("local/z", &both)]);
    assert_eq!(registry.action("k8s/pod.restart").unwrap().from, "local/z");
}

#[test]
fn a_page_is_a_tool_that_takes_the_kind() {
    let kind = "kinds: { k8s/pod: { title: Pod, page: pod } }";
    let page = |tools: &[(&str, &str)]| {
        let (registry, problems) = together(tools);
        (registry.kinds[0].what.page.clone(), problems.len())
    };
    let with_input = ("local/pod", "inputs: { it: k8s/pod }");
    assert_eq!(
        page(&[("local/pods", kind), with_input]),
        (Some("local/pod".to_owned()), 0)
    );
    assert_eq!(page(&[("local/pods", kind)]), (None, 1));
    assert_eq!(
        page(&[
            ("local/pods", kind),
            ("local/pod", "inputs: { it: flab/run }")
        ]),
        (None, 1)
    );
    // One of Flab's own with that name isn't meant.
    assert_eq!(
        page(&[
            ("local/pods", kind),
            ("flab/pod", "inputs: { it: k8s/pod }")
        ]),
        (None, 1)
    );
    // A broken one has its own problem.
    assert_eq!(
        page(&[("local/pods", kind), ("local/pod", "nonsense: 1")]).1,
        0
    );
}

#[test]
fn hostile_texts_are_refused() {
    for title in [
        r#""a\nb""#,
        r#""a\u202Eb""#,
        r#""a\u200Bb""#,
        r#""a\u0007b""#,
        r#""\uFEFFab""#,
    ] {
        let said = problem(&format!("kind: tool\ntitle: {title}"));
        assert!(said.contains("a character that nobody can see"), "{said}");
    }
    let said = problem(&format!("kind: tool\ntitle: {}", "x".repeat(61)));
    assert!(said.starts_with("2: `title` has 61 characters."), "{said}");
    for name in ["__proto__", "a b", "../x", "<b>", "a/b", "é"] {
        let said = problem(&format!(
            "kind: tool\ntitle: x\ninputs: {{ \"{name}\": flab/run }}"
        ));
        assert!(
            said.contains("can't be used as a name in `inputs`"),
            "{said}"
        );
    }
    // It is text for people, so this is fine: whoever shows it doesn't read it as HTML.
    assert!(Tool::parse("kind: tool\ntitle: \"<img src=x>\"", Path::new("x")).is_ok());
}

#[test]
fn a_tool_cannot_ask_for_the_list_of_tools() {
    // It has the keys to the files of the others.
    let said = problem("kind: tool\ntitle: x\nreads: [flab/tool]");
    assert!(
        said.starts_with("3: There is no kind `flab/tool`."),
        "{said}"
    );
}

#[test]
fn names_of_folders() {
    let check = |name: &str| check_tool_name(name, Path::new("tools/x"));
    for name in ["notes", "Run-list_2", "7"] {
        assert_eq!(check(name), None, "{name}");
    }
    let long = "x".repeat(51);
    for name in ["my tool", "a;b", "a.b", "-x", "", "ü", &long] {
        let problem = check(name).unwrap();
        assert_eq!(problem.line, None);
        assert!(!problem.fix.is_empty());
    }
}

/// The page and the checker know the same kinds and actions.
#[test]
fn the_library_has_the_same_kinds_and_actions() {
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/tool/src/model.ts");
    let model = fs::read_to_string(model).unwrap();
    let names = |start: &str| {
        let (_, rest) = model.split_once(start).unwrap();
        let (body, _) = rest.split_once("\n}\n").unwrap();
        let lines = body.lines().filter_map(|line| line.strip_prefix("  '"));
        let mut names: Vec<_> = lines
            .filter_map(|line| Some(line.split_once("':")?.0))
            .collect();
        names.sort_unstable();
        names
    };
    assert_eq!(names("export interface Kinds {"), KINDS);
    assert_eq!(names("export interface Actions {"), REQUESTS);
}

#[test]
fn a_file_from_elsewhere_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("secret"), "SECRET: 1\n").unwrap();
    let tool = dir.path().join("tool");
    fs::create_dir(&tool).unwrap();
    std::os::unix::fs::symlink("../secret", tool.join("extension.yaml")).unwrap();
    let problems = Tool::load(&tool).unwrap_err();
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0]
            .message
            .starts_with("This is a link that leads out")
    );
}
