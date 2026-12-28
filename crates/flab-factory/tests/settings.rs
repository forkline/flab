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

#[test]
fn advice_is_one_short_line_on_a_tool_and_on_a_connector() {
    let tool =
        |advice: &str| LATELY.replace("hint: fix,", &format!("hint: fix, advice: {advice},"));
    let parsed = Tool::parse(
        &tool("\"Leave it empty for all.\""),
        Path::new("extension.yaml"),
    );
    let (_, factory) = &parsed.unwrap().settings[0];
    assert_eq!(factory.advice.as_deref(), Some("Leave it empty for all."));

    let connector = |advice: &str| {
        let folder = tempfile::tempdir().unwrap();
        let about = format!(
            "kind: connector\ntitle: A\nprovides:\n  flab/ticket: {{ run: [x, \"from={{from}}\"] }}\nsettings:\n  \
             from: {{ title: From, advice: {advice}, optional: true }}\n"
        );
        fs::write(folder.path().join("extension.yaml"), about).unwrap();
        flab_factory::Connector::load(folder.path())
            .map(|connector| connector.settings[0].1.advice.clone())
            .map_err(|problems| {
                let said: Vec<_> = problems.iter().map(|one| one.message.clone()).collect();
                said.join("\n")
            })
    };
    assert_eq!(
        connector("Choose one.").unwrap().as_deref(),
        Some("Choose one.")
    );
    // As strict as a title, with more room.
    for (advice, said) in [
        ("\"a\\nb\"".to_owned(), "a character that nobody can see"),
        (
            format!("\"{}\"", "a".repeat(301)),
            "`advice` has 301 characters",
        ),
        ("[a]".to_owned(), "should be a single value"),
    ] {
        let tool = mistakes(&tool(&advice)).join("\n");
        let connector = connector(&advice).unwrap_err();
        for found in [tool, connector] {
            assert!(found.contains(said), "{said}: {found}");
        }
    }
}

/// A connector whose code is there, with these lines after its title.
fn connector(more: &str) -> Result<flab_factory::Connector, String> {
    let folder = tempfile::tempdir().unwrap();
    let about = format!("kind: connector\ntitle: A\nprovides: {{ flab/ticket: main.ts }}\n{more}");
    fs::write(folder.path().join("extension.yaml"), about).unwrap();
    fs::write(folder.path().join("main.ts"), "").unwrap();
    flab_factory::Connector::load(folder.path()).map_err(|problems| {
        let said: Vec<_> = problems.iter().map(|one| one.message.clone()).collect();
        said.join("\n")
    })
}

#[test]
fn a_connector_offers_what_most_people_want_and_keeps_the_rest_behind_more() {
    let settings = "talks-to: [\"{server}\"]\nsettings:\n  server: { title: Server }\n  \
                    state: { title: State, choices: [open, closed], more: true }\n  \
                    who: { title: Who, optional: true, yours: true }\n";
    let with = |offers: &str| connector(&format!("{settings}offers: {offers}\n"));

    let found = with("[{ title: Open ones, settings: { state: open } }]").unwrap();
    assert_eq!(found.offers.len(), 1);
    assert_eq!(found.offers[0].title, "Open ones");
    assert_eq!(found.offers[0].settings["state"], "open");
    let (_, state) = &found.settings[1];
    assert!(state.more);
    // Without either, nothing is different from before.
    let plain = connector("settings: { state: { title: State, optional: true } }\n").unwrap();
    assert!(plain.offers.is_empty() && !plain.settings[0].1.more);

    for (offers, said) in [
        ("open", "`offers` should be a list."),
        (
            "[{ title: A, settings: { stat: open } }]",
            "no setting `stat`",
        ),
        (
            "[{ title: A, settings: { state: gone } }]",
            "`state` can't be `gone`.",
        ),
        (
            "[{ title: A, settings: { who: ana } }]",
            "`who` is about the person",
        ),
        (
            "[{ title: A, settings: { server: \"https://a.example\" } }]",
            "An offer can't choose the server.",
        ),
        ("[{ title: A }]", "An offer should give settings a value."),
    ] {
        let found = with(offers).unwrap_err();
        assert!(found.contains(said), "{said}: {found}");
    }
    let hidden = connector("settings: { from: { title: From, more: true } }\n").unwrap_err();
    assert!(hidden.contains("`from` has to be filled in"), "{hidden}");
}
