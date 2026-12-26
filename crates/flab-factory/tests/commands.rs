//! What a tool can say about its commands, and what a value can and can't do to one.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use flab_factory::{Command, Tool};

/// A tool in a folder of its own, with these files.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new(files: &[(&str, &str)]) -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        for (name, text) in files {
            let path = folder.0.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        folder
    }

    fn path(&self) -> PathBuf {
        self.0.path().join("tool")
    }

    /// Reads the tool with this command, which is on line 4.
    fn load(&self, command: &str) -> Result<Command, String> {
        fs::create_dir_all(self.path()).unwrap();
        let text = format!("kind: tool\ntitle: x\ncommands:\n  it: {command}\n");
        fs::write(self.path().join("extension.yaml"), text).unwrap();
        let tool = Tool::load(&self.path()).map_err(|problems| {
            let said = problems.iter().map(|problem| {
                assert_eq!(problem.line, Some(4), "{problem}");
                format!("{} {}", problem.message, problem.fix)
            });
            said.collect::<Vec<_>>().join("\n")
        })?;
        assert_eq!(tool.commands[0].0, "it");
        Ok(tool.commands[0].1.clone())
    }
}

fn words(command: &str) -> Command {
    Folder::new(&[]).load(command).unwrap()
}

fn mistake(command: &str) -> String {
    Folder::new(&[]).load(command).unwrap_err()
}

fn fill(command: &Command, values: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let owned = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    command.fill(&values.iter().map(owned).collect::<BTreeMap<_, _>>())
}

#[test]
fn two_ways_to_write_one() {
    let short = words("kubectl get pods -n {namespace}  -o json");
    assert_eq!(
        short.words,
        ["kubectl", "get", "pods", "-n", "{namespace}", "-o", "json"]
    );
    assert_eq!((short.seconds, short.megabytes), (30, 5));
    assert_eq!(short.values(), ["namespace"]);
    assert_eq!(
        words("[kubectl, get, pods, -n, '{namespace}', -o, json]"),
        short
    );
    assert_eq!(
        words("{ run: 'kubectl get pods -n {namespace} -o json' }"),
        short
    );

    let all = words("{ run: [a, b c], environment: [KUBECONFIG, _X], seconds: 600, megabytes: 1 }");
    assert_eq!(all.words, ["a", "b c"]);
    assert_eq!(all.environment, ["KUBECONFIG", "_X"]);
    assert_eq!((all.seconds, all.megabytes), (600, 1));
}

#[test]
fn a_value_stays_in_its_word() {
    let command = words("show {text} --title={text}/{other}");
    for hostile in [
        "two words",
        "it's \"quoted\"",
        "x; touch evil",
        "$(touch evil) `touch evil` $HOME",
        "a\nb\r\nc",
        "| > < & * ? ~ {other} {text}",
        "",
        "ü 日本 \u{202e}",
    ] {
        let filled = fill(&command, &[("text", hostile), ("other", "o")]).unwrap();
        assert_eq!(filled, ["show", hostile, &format!("--title={hostile}/o")]);
    }
}

#[test]
fn a_value_cannot_become_an_option() {
    let refused = |command: &str, value: &str| {
        fill(&words(command), &[("name", value)]).is_err_and(|why| why.contains("a dash"))
    };
    for value in ["--all", "-", "-n", "--", "-\n"] {
        assert!(refused("kubectl delete pod {name}", value), "{value}");
        assert!(refused("cat {name}.log", value), "{value}");
        assert!(!refused("kubectl delete pod --name={name}", value));
        assert!(!refused("grep -- {name} notes.txt", value));
    }
    // Two values together can't do it either.
    let two = words("cat {a}{b}");
    assert!(fill(&two, &[("a", ""), ("b", "-x")]).is_err());
    // A value isn't the `--` that the author wrote.
    assert!(fill(&words("cat {a} {b}"), &[("a", "--"), ("b", "-x")]).is_err());
}

#[test]
fn values_have_to_fit() {
    let command = words("cat {a} {b}");
    let said = |values: &[(&str, &str)]| fill(&command, values).unwrap_err();
    assert_eq!(said(&[("a", "1")]), "it needs a value for `b`");
    assert_eq!(
        said(&[("a", "1"), ("b", "2"), ("c", "3")]),
        "it has no value called `c`"
    );
    assert!(said(&[("a", "1\0"), ("b", "2")]).contains("no program can get"));
}

#[test]
fn it_is_shown_without_hiding_anything() {
    let shown = |command: &str| words(command).to_string();
    assert_eq!(shown("kubectl get -n {name}"), "kubectl get -n {name}");
    assert_eq!(
        shown(r#"[a, "b c", "", "d;e", "f\u202Eg", "h\ni"]"#),
        r#"a "b c" "" "d;e" "f\u{202e}g" "h\ni""#
    );
}

#[test]
fn what_needs_a_shell_is_a_mistake() {
    for (command, sign) in [
        ("kubectl get pods | jq", "|"),
        ("echo \"a b\"", "\""),
        ("a && b", "&"),
        ("echo $HOME", "$"),
        ("cat notes/*", "*"),
        ("a > b", ">"),
        ("a; b", ";"),
    ] {
        let said = mistake(command);
        assert!(
            said.starts_with(&format!(
                "Flab starts the command `it` without a shell, so `{sign}` does nothing special."
            )),
            "{said}"
        );
    }
    assert!(mistake("~/bin/x").contains("isn't in your home folder"));
    assert_eq!(words("[echo, 'a | b', $HOME]").words[1], "a | b");
    for command in [
        "bash -c {text}",
        "[sh, -c, 'echo {text}']",
        "[/bin/bash, -lc, x]",
        "[env, zsh, -c, x]",
        "[bash, -o, pipefail, -c, x]",
        "[fish, --command=x]",
        "[kubectl, exec, '{pod}', --, sh, -c, x]",
    ] {
        assert!(mistake(command).contains("runs text"), "{command}");
    }
    assert!(words("grep -c x /etc/hostname").files.is_empty());
}

#[test]
fn mistakes_say_what_to_do() {
    for (command, expected) in [
        ("", "the command `it` is empty. Write a value for it."),
        (
            "[]",
            "There is no program in the command `it`. Begin with one, such as `kubectl`.",
        ),
        (
            "[[a]]",
            "A word of the command `it` should be plain text. Put it in quotes.",
        ),
        (
            "'{program} x'",
            "A value can't choose the program. Name the program, and use values only after it.",
        ),
        (
            "cat {my name}",
            "`{my` has a brace that doesn't belong to a value.",
        ),
        ("{ seconds: 5 }", "`run` is missing from the command `it`."),
        (
            "{ run: a, second: 5 }",
            "`second` isn't a field of the command `it`. Did you mean `seconds`?",
        ),
        (
            "{ run: a, seconds: 0 }",
            "`seconds` can't be `0`. Write a whole number from 1 to 600.",
        ),
        (
            "{ run: a, megabytes: 17 }",
            "`megabytes` can't be `17`. Write a whole number from 1 to 16.",
        ),
        (
            "{ run: a, environment: [A=b] }",
            "`A=b` can't be the name of a variable.",
        ),
    ] {
        let said = mistake(command);
        assert!(said.contains(expected), "{command}: {said}");
    }
}

const FILES: &[(&str, &str)] = &[
    ("tool/report.sh", "echo 1"),
    ("tool/lib/more.sh", "echo 2"),
    ("tool/pods.yaml", "a: 1"),
    ("tool/.hidden.sh", ""),
    ("tool/node_modules/x.js", ""),
    ("outside.sh", "echo 3"),
];

#[test]
fn a_file_of_the_tool_is_found_wherever_a_word_names_it() {
    let folder = Folder::new(FILES);
    symlink("report.sh", folder.path().join("inside.sh")).unwrap();
    let files = |command: &str| folder.load(command).unwrap().files;
    assert_eq!(files("bash report.sh {a}"), ["report.sh"]);
    assert_eq!(files("./report.sh"), ["report.sh"]);
    assert_eq!(files("lib/more.sh"), ["lib/more.sh"]);
    assert_eq!(
        files("bash ./lib/more.sh report.sh"),
        ["lib/more.sh", "report.sh"]
    );
    assert_eq!(files("x --config=pods.yaml"), ["pods.yaml"]);
    assert_eq!(
        files("{ run: bash report.sh, files: [./lib/more.sh, report.sh] }"),
        ["lib/more.sh", "report.sh"]
    );
    assert_eq!(files("bash inside.sh"), ["inside.sh"]);
    // Not there, not a file, or a program of the computer.
    assert!(files("python3 missing.py lib . https://example.com/a/../b").is_empty());
    assert!(files("/usr/bin/env true").is_empty());
}

#[test]
fn a_file_that_flab_cannot_stand_behind_is_a_mistake() {
    let folder = Folder::new(FILES);
    for (link, target) in [
        ("out.sh", "../outside.sh"),
        ("nowhere.sh", "gone"),
        ("away", ".."),
    ] {
        symlink(target, folder.path().join(link)).unwrap();
    }
    fs::write(folder.path().join("large"), vec![b'x'; 5_000_001]).unwrap();
    let full = folder.path().canonicalize().unwrap().join("report.sh");
    let full = format!("bash {}", full.display());
    for (command, expected) in [
        ("bash out.sh", "`out.sh` is a link that leads out"),
        ("./out.sh", "`out.sh` is a link that leads out"),
        (
            "bash away/outside.sh",
            "`away/outside.sh` is a link that leads out",
        ),
        (
            "{ run: a, files: [out.sh] }",
            "`out.sh` is a link that leads out",
        ),
        ("bash nowhere.sh", "`nowhere.sh` is a link to nothing."),
        ("bash ../outside.sh", "`../outside.sh` has `..` in it."),
        (
            "lib/../../outside.sh",
            "`lib/../../outside.sh` has `..` in it.",
        ),
        (
            "bash ./gone.sh",
            "There is no file `gone.sh` in the tool's folder.",
        ),
        (
            "./gone.sh",
            "There is no file `gone.sh` in the tool's folder.",
        ),
        ("{ run: a, files: [gone.sh] }", "There is no file `gone.sh`"),
        ("{ run: a, files: [lib] }", "`lib` isn't a file."),
        (
            "report.sh",
            "`report.sh` is a file of this tool, and Flab would look for a program. Write `./report.sh`.",
        ),
        ("bash .hidden.sh", "A command can't use `.hidden.sh`"),
        (
            "node node_modules/x.js",
            "A command can't use `node_modules/x.js`",
        ),
        (
            "cat large",
            "The files of this command have more than 5 MB.",
        ),
        (full.as_str(), "is the full path of a file of this tool."),
    ] {
        let said = folder.load(command).unwrap_err();
        assert!(said.contains(expected), "{command}: {said}");
    }
    // Without the folder there is nothing to look for.
    let text = "kind: tool\ntitle: x\ncommands: { a: bash gone.sh }";
    assert!(Tool::parse(text, Path::new("x")).is_ok());
}

#[test]
fn a_command_that_follows_has_no_limits() {
    let logs = words("{ run: 'kubectl logs --follow {pod}', follows: true }");
    assert!(logs.follows);
    assert!(!words("{ run: echo, follows: false }").follows);
    for limit in ["seconds: 60", "megabytes: 1"] {
        let said = mistake(&format!("{{ run: echo, follows: true, {limit} }}"));
        assert!(said.contains("a command that follows has none"), "{said}");
    }
    assert!(mistake("{ run: echo, follows: maybe }").contains("`follows`"));
}

#[test]
fn a_command_that_follows_is_only_for_code() {
    let mistakes = |rest: &str| {
        let folder = Folder::new(&[]);
        fs::create_dir_all(folder.path()).unwrap();
        let text = format!(
            "kind: tool\ntitle: x\ncommands: {{ logs: {{ run: echo, follows: true }} }}\n{rest}\n"
        );
        fs::write(folder.path().join("extension.yaml"), text).unwrap();
        let problems = Tool::load(&folder.path()).unwrap_err();
        problems
            .into_iter()
            .map(|problem| problem.message)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        mistakes("query: { from: logs }\nshow: { list: { title: a } }"),
        ["`logs` follows its output, and a panel needs all of it."]
    );
    assert_eq!(
        mistakes("kinds: { a/b: { title: B } }\nactions: { a/b.c: { title: C, run: logs } }"),
        ["`logs` follows its output, so an action would never be done."]
    );
}
