//! What can be set on tools and panels: how it's declared, used and given in a workspace.

use std::fs;
use std::path::Path;

use flab_factory::{Tool, check, read_workspace};

fn mistakes(text: &str) -> Vec<String> {
    let problems = Tool::parse(text, Path::new("extension.yaml")).err();
    let problems = problems.into_iter().flatten();
    problems.map(|problem| problem.message).collect()
}

const LATELY: &str = "\
kind: tool
title: Runs lately
settings:
  factory: { title: Only this factory, hint: fix, optional: true }
  period: { title: From the last, choices: [7d, 30d] }
query: { from: flab/run, where: { factory: \"{factory}\" }, since: \"{period}\" }
show: list
";

#[test]
fn a_panel_uses_its_settings() {
    assert_eq!(mistakes(LATELY), Vec::<String>::new());
    let board = "kind: tool\ntitle: T\nsettings: { old: { title: Old, choices: [waiting, failed] } }\n\
                 query: { from: flab/run }\n\
                 show: { board: { columns: [{ title: A, where: { state: \"{old}\" } }, { title: B }] } }\n";
    assert_eq!(mistakes(board), Vec::<String>::new());
}

#[test]
fn a_mistake_in_a_setting_is_said() {
    for (from, to, said) in [
        ("[7d, 30d]", "[7d, soon]", "isn't a time"),
        (
            ", choices: [7d, 30d]",
            "",
            "`since` needs one of some choices",
        ),
        ("\"{factory}\"", "fix", "Nothing uses the setting `factory`"),
        ("optional: true", "secret: x", "secret"),
    ] {
        let found = mistakes(&LATELY.replace(from, to));
        assert!(
            found.iter().any(|one| one.contains(said)),
            "{said}: {found:?}"
        );
    }
    let command = "kind: tool\ntitle: T\nsettings: { ns: { title: N } }\n\
                   commands: { pods: \"kubectl get pods {ns}\" }\nquery: { from: pods }\nshow: list\n";
    let found = mistakes(command);
    assert!(
        found
            .iter()
            .any(|one| one.contains("no input with that name")),
        "a setting never goes into a command: {found:?}"
    );
}

#[test]
fn a_value_of_a_workspace_costs_only_itself() {
    let file = "title: X\nlayout:\n  columns:\n    - panels:\n\
                \x20       - { id: a, tool: local/a, settings: { one: [x], two: 30d } }\n\
                \x20       - id: b\n\
                \x20         settings: { period: { title: P, choices: [7d], value: 1d } }\n\
                \x20         query: { from: flab/run, since: \"{period}\" }\n\
                \x20         show: list\n";
    let (workspace, problems) = read_workspace(file, Path::new("workspaces/x.yaml"));
    let workspace = workspace.expect("it has a layout");
    let panels = workspace.panels();
    assert_eq!(panels[0].settings.keys().collect::<Vec<_>>(), ["two"]);
    assert!(panels[1].own.is_some(), "the panel is there");
    assert_eq!(panels[1].settings["period"], "1d");
    assert_eq!(problems.len(), 2, "{problems:?}");
}

#[test]
fn check_looks_at_the_values_against_the_tool() {
    let flab = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let file = flab.path().join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    };
    write("tools/lately/extension.yaml", LATELY);
    write(
        "workspaces/x.yaml",
        "title: X\nlayout:\n  columns:\n    - panels:\n\
         \x20       - { id: a, tool: local/lately, settings: { period: 1d, facotry: f, factory: ~/x } }\n",
    );
    let report = check(flab.path());
    let said: Vec<_> = report
        .problems
        .iter()
        .map(|one| one.message.clone())
        .collect();
    assert!(
        said.iter().any(|one| one == "`period` can't be `1d`."),
        "{said:?}"
    );
    assert!(
        said.iter().any(|one| one.contains("no setting `facotry`")),
        "{said:?}"
    );
    let noted: Vec<_> = report.notes.iter().map(|one| one.message.clone()).collect();
    assert!(
        noted
            .iter()
            .any(|one| one.contains("only fits one computer")),
        "{noted:?}"
    );
}
